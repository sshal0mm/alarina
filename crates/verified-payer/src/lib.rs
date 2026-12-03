use alloy::primitives::{keccak256, Address, FixedBytes, Signature, B256, U256};
use alloy::providers::ProviderBuilder;
use alloy::sol;
use std::future::Future;
use thiserror::Error;

/// Default Self Agent ID mainnet registry on Celo (42220).
pub const SELF_MAINNET_REGISTRY: &str = "0xaC3DF9ABf80d0F5c020C06B04Cced27763355944";
/// Timestamp validity window (±5 minutes in ms).
pub const TIMESTAMP_WINDOW_MS: i64 = 5 * 60 * 1000;

sol! {
    #[sol(rpc)]
    interface ISelfAgentRegistry {
        function isVerifiedAgent(bytes32 agentKey) external view returns (bool);
        function getAgentId(bytes32 agentKey) external view returns (uint256);
        function isProofFresh(uint256 agentId) external view returns (bool);
        function getHumanNullifier(uint256 agentId) external view returns (uint256);
        function getProofProvider(uint256 agentId) external view returns (address);
        function selfProofProvider() external view returns (address);
        function ownerOf(uint256 tokenId) external view returns (address);
    }
}

#[derive(Debug, Clone)]
pub struct SelfRequestHeaders {
    pub signature: String,
    pub timestamp_ms: i64,
    pub method: String,
    /// Exact path + optional `?query` that the agent signed (proxy-safe).
    pub signed_path_and_query: String,
    /// Exact raw HTTP request body bytes (empty slice for bodyless requests).
    pub raw_body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySnapshot {
    pub is_verified: bool,
    pub agent_id: U256,
    pub is_proof_fresh: bool,
    pub proof_provider: Address,
    pub self_proof_provider: Address,
    pub human_nullifier: U256,
    pub nft_owner: Address,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedPayer {
    pub agent_address: Address,
    pub agent_key: B256,
    pub agent_id: U256,
    pub human_nullifier: U256,
    pub payer: Address,
    pub replay_key: String,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VerifyPayerError {
    #[error("missing or malformed Self headers: {0}")]
    MalformedHeaders(String),
    #[error("Self request timestamp outside ±5 min window")]
    TimestampExpired,
    #[error("Self request signature replay detected")]
    ReplayDetected,
    #[error("invalid Self EIP-191 signature: {0}")]
    InvalidSignature(String),
    #[error("agent is not verified on the Self Registry")]
    NotVerified,
    #[error("agent's Self human proof has expired")]
    ProofExpired,
    #[error("agent proof provider {got} does not match Self provider {expected}")]
    WrongProofProvider { got: Address, expected: Address },
    #[error("x402 payer {payer} does not own Self agent NFT #{agent_id} (owned by {owner})")]
    PayerNftMismatch {
        payer: Address,
        agent_id: U256,
        owner: Address,
    },
    #[error("Self registry read failed: {0}")]
    RegistryError(String),
}

impl VerifyPayerError {
    pub fn http_status(&self) -> u16 {
        match self {
            Self::PayerNftMismatch { .. } => 403,
            Self::RegistryError(_) => 503,
            _ => 401,
        }
    }
}

/// Computes the exact 32-byte Self Agent ID signing digest:
/// `keccak256(utf8(timestamp_ms + METHOD + path_and_query + "0x" + hex(keccak256(raw_body))))`
/// matching `@selfxyz/agent-sdk` `computeSigningMessage` / `signing.js`.
pub fn compute_self_signing_hash(
    timestamp_ms: i64,
    method: &str,
    path_and_query: &str,
    raw_body: &[u8],
) -> B256 {
    let body_hash = keccak256(raw_body);
    let body_hash_hex = format!("0x{}", hex::encode(body_hash.as_slice()));
    let payload = format!(
        "{}{}{}{}",
        timestamp_ms,
        method.to_ascii_uppercase(),
        path_and_query,
        body_hash_hex
    );
    keccak256(payload.as_bytes())
}

/// Zero-pads an EVM address into a 32-byte Self registry `agentKey`.
pub fn address_to_agent_key(addr: Address) -> B256 {
    let mut buf = [0u8; 32];
    buf[12..].copy_from_slice(addr.as_slice());
    FixedBytes::from(buf)
}

/// Recovers the EVM signer from a Self EIP-191 `personal_sign` over the 32-byte digest.
pub fn recover_self_signer(digest: B256, sig_hex: &str) -> Result<Address, VerifyPayerError> {
    let cleaned = sig_hex.strip_prefix("0x").unwrap_or(sig_hex);
    let bytes = hex::decode(cleaned)
        .map_err(|e| VerifyPayerError::InvalidSignature(format!("bad hex: {e}")))?;
    let sig = Signature::try_from(bytes.as_slice())
        .map_err(|e| VerifyPayerError::InvalidSignature(format!("bad sig len: {e}")))?;
    // EIP-191 personal_sign prefix over the 32-byte hash
    let mut prefixed = Vec::with_capacity(28 + 32);
    prefixed.extend_from_slice(b"\x19Ethereum Signed Message:\n32");
    prefixed.extend_from_slice(digest.as_slice());
    let eth_hash = keccak256(&prefixed);
    sig.recover_address_from_prehash(&eth_hash)
        .map_err(|e| VerifyPayerError::InvalidSignature(format!("ecrecover failed: {e}")))
}

/// Full verification pipeline:
/// 1. Check ±5 min timestamp window & replay key.
/// 2. Recover EVM agent address from raw body + proxy-safe path.
/// 3. Read Self Registry snapshot and enforce:
///    - `isVerifiedAgent(key)`
///    - `isProofFresh(id)`
///    - `getProofProvider(id) == selfProofProvider()`
///    - `ownerOf(id) == x402_payer`
pub async fn verify_payer_owns_self_agent<F, Fut, R>(
    headers: &SelfRequestHeaders,
    x402_payer: Address,
    now_ms: i64,
    check_and_record_replay: R,
    read_registry: F,
) -> Result<VerifiedPayer, VerifyPayerError>
where
    R: FnOnce(&str) -> bool,
    F: FnOnce(B256) -> Fut,
    Fut: Future<Output = Result<RegistrySnapshot, String>>,
{
    if (now_ms - headers.timestamp_ms).abs() > TIMESTAMP_WINDOW_MS {
        return Err(VerifyPayerError::TimestampExpired);
    }

    let digest = compute_self_signing_hash(
        headers.timestamp_ms,
        &headers.method,
        &headers.signed_path_and_query,
        &headers.raw_body,
    );
    let agent_address = recover_self_signer(digest, &headers.signature)?;
    let agent_key = address_to_agent_key(agent_address);

    let replay_key = format!("{}:{}:{}", agent_address, headers.timestamp_ms, digest);
    if !check_and_record_replay(&replay_key) {
        return Err(VerifyPayerError::ReplayDetected);
    }

    let snap = read_registry(agent_key)
        .await
        .map_err(VerifyPayerError::RegistryError)?;

    if !snap.is_verified {
        return Err(VerifyPayerError::NotVerified);
    }
    if !snap.is_proof_fresh {
        return Err(VerifyPayerError::ProofExpired);
    }
    if snap.proof_provider != snap.self_proof_provider {
        return Err(VerifyPayerError::WrongProofProvider {
            got: snap.proof_provider,
            expected: snap.self_proof_provider,
        });
    }
    if snap.nft_owner != x402_payer {
        return Err(VerifyPayerError::PayerNftMismatch {
            payer: x402_payer,
            agent_id: snap.agent_id,
            owner: snap.nft_owner,
        });
    }

    Ok(VerifiedPayer {
        agent_address,
        agent_key,
        agent_id: snap.agent_id,
        human_nullifier: snap.human_nullifier,
        payer: x402_payer,
        replay_key,
    })
}

/// Live on-chain reader against the Self Agent ID Registry on Celo via Alloy.
pub async fn read_self_registry_onchain(
    rpc_url: &str,
    registry_addr: Address,
    agent_key: B256,
) -> Result<RegistrySnapshot, String> {
    let url = rpc_url.parse().map_err(|e| format!("bad rpc url: {e}"))?;
    let provider = ProviderBuilder::new().connect_http(url);
    let reg = ISelfAgentRegistry::new(registry_addr, &provider);

    let is_verified = reg
        .isVerifiedAgent(agent_key)
        .call()
        .await
        .map_err(|e| format!("isVerifiedAgent: {e}"))?;
    if !is_verified {
        return Ok(RegistrySnapshot {
            is_verified: false,
            agent_id: U256::ZERO,
            is_proof_fresh: false,
            proof_provider: Address::ZERO,
            self_proof_provider: Address::ZERO,
            human_nullifier: U256::ZERO,
            nft_owner: Address::ZERO,
        });
    }

    let agent_id = reg
        .getAgentId(agent_key)
        .call()
        .await
        .map_err(|e| format!("getAgentId: {e}"))?;
    let is_proof_fresh = reg
        .isProofFresh(agent_id)
        .call()
        .await
        .map_err(|e| format!("isProofFresh: {e}"))?;
    let proof_provider = reg
        .getProofProvider(agent_id)
        .call()
        .await
        .map_err(|e| format!("getProofProvider: {e}"))?;
    let self_proof_provider = reg
        .selfProofProvider()
        .call()
        .await
        .map_err(|e| format!("selfProofProvider: {e}"))?;
    let human_nullifier = reg
        .getHumanNullifier(agent_id)
        .call()
        .await
        .map_err(|e| format!("getHumanNullifier: {e}"))?;
    let nft_owner = reg
        .ownerOf(agent_id)
        .call()
        .await
        .map_err(|e| format!("ownerOf: {e}"))?;

    Ok(RegistrySnapshot {
        is_verified,
        agent_id,
        is_proof_fresh,
        proof_provider,
        self_proof_provider,
        human_nullifier,
        nft_owner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy::signers::local::PrivateKeySigner;
    use alloy::signers::SignerSync;

    fn sign_headers(signer: &PrivateKeySigner, ts: i64, body: &[u8]) -> SelfRequestHeaders {
        let path = "/api/checkout/launch";
        let digest = compute_self_signing_hash(ts, "POST", path, body);
        let sig = signer.sign_message_sync(digest.as_slice()).unwrap();
        SelfRequestHeaders {
            signature: format!("0x{}", hex::encode(sig.as_bytes())),
            timestamp_ms: ts,
            method: "POST".to_string(),
            signed_path_and_query: path.to_string(),
            raw_body: body.to_vec(),
        }
    }

    fn good_snap(owner: Address) -> RegistrySnapshot {
        let provider = Address::repeat_byte(0xAA);
        RegistrySnapshot {
            is_verified: true,
            agent_id: U256::from(42u64),
            is_proof_fresh: true,
            proof_provider: provider,
            self_proof_provider: provider,
            human_nullifier: U256::from(999999u64),
            nft_owner: owner,
        }
    }

    #[tokio::test]
    async fn passes_valid_fresh_self_agent_owning_payer() {
        let signer = PrivateKeySigner::random();
        let payer = Address::repeat_byte(0x11);
        let now = 1_750_000_000_000i64;
        let hdrs = sign_headers(&signer, now, br#"{"offerId":"nullbot-pro-30d"}"#);

        let res = verify_payer_owns_self_agent(&hdrs, payer, now, |_| true, |_| async {
            Ok(good_snap(payer))
        })
        .await
        .unwrap();

        assert_eq!(res.agent_address, signer.address());
        assert_eq!(res.agent_id, U256::from(42u64));
        assert_eq!(res.human_nullifier, U256::from(999999u64));
        assert_eq!(res.payer, payer);
    }

    #[tokio::test]
    async fn rejects_wrong_proof_provider() {
        let signer = PrivateKeySigner::random();
        let payer = Address::repeat_byte(0x11);
        let now = 1_750_000_000_000i64;
        let hdrs = sign_headers(&signer, now, b"{}");
        let mut snap = good_snap(payer);
        snap.proof_provider = Address::repeat_byte(0xBB);

        let err = verify_payer_owns_self_agent(&hdrs, payer, now, |_| true, |_| async { Ok(snap) })
            .await
            .unwrap_err();
        assert_eq!(err.http_status(), 401);
        assert!(matches!(err, VerifyPayerError::WrongProofProvider { .. }));
    }

    #[tokio::test]
    async fn rejects_payer_nft_mismatch_403() {
        let signer = PrivateKeySigner::random();
        let payer = Address::repeat_byte(0x11);
        let other = Address::repeat_byte(0x22);
        let now = 1_750_000_000_000i64;
        let hdrs = sign_headers(&signer, now, b"{}");

        let err = verify_payer_owns_self_agent(&hdrs, payer, now, |_| true, |_| async {
            Ok(good_snap(other))
        })
        .await
        .unwrap_err();
        assert_eq!(err.http_status(), 403);
        assert!(matches!(err, VerifyPayerError::PayerNftMismatch { .. }));
    }

    #[tokio::test]
    async fn rejects_replay_and_expired_timestamp() {
        let signer = PrivateKeySigner::random();
        let payer = Address::repeat_byte(0x11);
        let now = 1_750_000_000_000i64;
        let hdrs = sign_headers(&signer, now, b"{}");

        let err_replay =
            verify_payer_owns_self_agent(&hdrs, payer, now, |_| false, |_| async { Ok(good_snap(payer)) })
                .await
                .unwrap_err();
        assert_eq!(err_replay, VerifyPayerError::ReplayDetected);

        let err_exp = verify_payer_owns_self_agent(
            &hdrs,
            payer,
            now + TIMESTAMP_WINDOW_MS + 1,
            |_| true,
            |_| async { Ok(good_snap(payer)) },
        )
        .await
        .unwrap_err();
        assert_eq!(err_exp, VerifyPayerError::TimestampExpired);
    }

    #[test]
    fn self_signing_hash_matches_js_sdk_golden_vectors() {
        let h_empty = compute_self_signing_hash(1_764_750_000_000, "POST", "/api/checkout/launch", b"");
        assert_eq!(
            format!("{:#x}", h_empty),
            "0xc6686a9a61581cc4936ad671da0bfad676f79a88898c0d874994e8025431c1be"
        );

        let h_json = compute_self_signing_hash(
            1_764_750_000_000,
            "POST",
            "/api/checkout/launch",
            br#"{"offerId":"nullbot-pro-3d","recipientRef":"@tunde"}"#,
        );
        assert_eq!(
            format!("{:#x}", h_json),
            "0x47da71cdec301599282c2578bade2336f9366aea5817a2d0f4af40060781a9a1"
        );
    }
}
