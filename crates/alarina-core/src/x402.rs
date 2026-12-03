//! Pure Rust x402 v2 / Altana Permit2-Witness & EIP-3009 decoder, verifier, simulator & settler.
//! Byte-for-byte pinned against `@altananetwork/sdk` + `@altananetwork/x402-server` golden vectors.

use alloy::network::{AnyNetwork, EthereumWallet};
use alloy::primitives::{keccak256, Address, Bytes, B256, U256};
use alloy::providers::{Provider, ProviderBuilder};
use alloy::rpc::types::TransactionRequest;
use alloy::sol;
use alloy::sol_types::{eip712_domain, SolCall, SolStruct, SolValue};
use base64::Engine;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::erc8021::append_erc8021;

pub const PERMIT2_ADDRESS: Address =
    alloy::primitives::address!("000000000022D473030F116dDEE9F6B43aC78BA3");

/// Exact B402 witness type string passed on-chain to Permit2 `permitWitnessTransferFrom`.
pub const B402_WITNESS_TYPE_STRING: &str =
    "Witness witness)TokenPermissions(address token,uint256 amount)Witness(address to,uint256 validAfter)";

sol! {
    #[derive(Debug, PartialEq, Eq)]
    struct TokenPermissions {
        address token;
        uint256 amount;
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Witness {
        address to;
        uint256 validAfter;
    }

    #[derive(Debug, PartialEq, Eq)]
    struct PermitWitnessTransferFrom {
        TokenPermissions permitted;
        address spender;
        uint256 nonce;
        uint256 deadline;
        Witness witness;
    }

    #[derive(Debug)]
    struct PermitTransferFromSol {
        TokenPermissions permitted;
        uint256 nonce;
        uint256 deadline;
    }

    #[derive(Debug)]
    struct SignatureTransferDetails {
        address to;
        uint256 requestedAmount;
    }

    interface IPermit2 {
        function permitWitnessTransferFrom(
            PermitTransferFromSol memory permit,
            SignatureTransferDetails calldata transferDetails,
            address owner,
            bytes32 witness,
            string calldata witnessTypeString,
            bytes calldata signature
        ) external;

        function nonceBitmap(address owner, uint256 wordPos) external view returns (uint256);
    }

    interface IERC20TransferWithAuth {
        function transferWithAuthorization(
            address from,
            address to,
            uint256 value,
            uint256 validAfter,
            uint256 validBefore,
            bytes32 nonce,
            bytes calldata signature
        ) external;

        function authorizationState(address authorizer, bytes32 nonce) external view returns (bool);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenConfig {
    pub address: Address,
    pub name: String,
    pub version: String,
    pub symbol: String,
    pub decimals: u8,
}

pub fn usdc_celo() -> TokenConfig {
    TokenConfig {
        address: alloy::primitives::address!("cebA9300f2b948710d2653dD7B07f33A8B32118C"),
        name: "USDC".into(),
        version: "2".into(),
        symbol: "USDC".into(),
        decimals: 6,
    }
}

pub fn usdt_celo() -> TokenConfig {
    TokenConfig {
        address: alloy::primitives::address!("48065fbBE25f71C9282ddf5e1cD6D6A887483D5e"),
        name: "Tether USD".into(),
        version: "1".into(),
        symbol: "USD₮".into(),
        decimals: 6,
    }
}

pub fn usdc_celo_sepolia() -> TokenConfig {
    TokenConfig {
        address: alloy::primitives::address!("01C5C0122039549AD1493B8220cABEdD739BC44E"),
        name: "USDC".into(),
        version: "2".into(),
        symbol: "USDC".into(),
        decimals: 6,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentRail {
    Permit2Witness,
    Eip3009,
}

impl PaymentRail {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Permit2Witness => "permit2-witness",
            Self::Eip3009 => "eip3009",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DecodedPayment {
    pub rail: PaymentRail,
    pub payer: Address,
    pub token: Address,
    pub amount: U256,
    pub signature: Bytes,
    /// Permit2 fields
    pub spender: Option<Address>,
    pub permit_nonce: Option<U256>,
    pub deadline: Option<U256>,
    pub witness_to: Option<Address>,
    pub valid_after: Option<U256>,
    /// EIP-3009 fields
    pub auth_to: Option<Address>,
    pub auth_valid_before: Option<U256>,
    pub auth_nonce: Option<B256>,
    /// Canonical string nonce for DB replay protection
    pub nonce_key: String,
}

#[derive(Debug, Error)]
pub enum X402Error {
    #[error("invalid X-PAYMENT: {0}")]
    InvalidHeader(String),
    #[error("payment rejected: {0}")]
    RuleViolation(String),
    #[error("settlement simulation reverted: {0}")]
    SimulationReverted(String),
    #[error("settlement broadcast ({tx_hash:#x}) pending confirmation: {reason}")]
    BroadcastPending { tx_hash: B256, reason: String },
    #[error("settlement failed: {0}")]
    SettlementFailed(String),
}

/// Computes exact B402 `witnessHash = keccak256(abi.encode(WITNESS_TYPEHASH, to, validAfter))`.
pub fn b402_witness_hash(to: Address, valid_after: U256) -> B256 {
    let witness_typehash = keccak256(b"Witness(address to,uint256 validAfter)");
    keccak256((witness_typehash, to, valid_after).abi_encode())
}

/// Computes exact Altana/Permit2 EIP-712 digest (Permit2 domain has NO `version` field!).
pub fn permit2_witness_digest(
    chain_id: u64,
    token: Address,
    amount: U256,
    spender: Address,
    nonce: U256,
    deadline: U256,
    to: Address,
    valid_after: U256,
) -> B256 {
    let domain = eip712_domain! {
        name: "Permit2",
        chain_id: chain_id,
        verifying_contract: PERMIT2_ADDRESS,
    };
    let msg = PermitWitnessTransferFrom {
        permitted: TokenPermissions { token, amount },
        spender,
        nonce,
        deadline,
        witness: Witness {
            to,
            validAfter: valid_after,
        },
    };
    msg.eip712_signing_hash(&domain)
}

/// Computes the nested EIP-712 digest that Altana's IthacaAccount verifies in
/// `isValidSignature(appDigest, signature)`.
/// Domain is intentionally stripped to `verifyingContract = wallet` only.
pub fn ithaca_erc1271_digest(wallet: Address, app_digest: B256) -> B256 {
    let domain_typehash = keccak256(b"EIP712Domain(address verifyingContract)");
    let domain_separator = keccak256((domain_typehash, wallet).abi_encode());
    let sign_typehash = keccak256(b"ERC1271Sign(bytes32 digest)");
    let struct_hash = keccak256((sign_typehash, app_digest).abi_encode());
    let mut buf = [0u8; 66];
    buf[0] = 0x19;
    buf[1] = 0x01;
    buf[2..34].copy_from_slice(domain_separator.as_slice());
    buf[34..66].copy_from_slice(struct_hash.as_slice());
    keccak256(buf)
}

/// Computes the Secp256k1 keyHash stored on-chain by IthacaAccount:
/// `keccak256(abi.encode(uint256(2), keccak256(abi.encode(signer_address))))`.
pub fn ithaca_secp256k1_key_hash(signer_address: Address) -> B256 {
    let pubkey_hash = keccak256(signer_address.abi_encode());
    keccak256((U256::from(2u64), pubkey_hash).abi_encode())
}

/// Wraps a 65-byte raw secp256k1 signature into IthacaAccount's 98-byte ERC-1271 format:
/// `innerSig (65B) || keyHash (32B) || prehash (1B = 0x00)`.
pub fn wrap_ithaca_erc1271_signature(inner_sig_65: &[u8; 65], signer_address: Address) -> Vec<u8> {
    let key_hash = ithaca_secp256k1_key_hash(signer_address);
    let mut out = Vec::with_capacity(98);
    out.extend_from_slice(inner_sig_65);
    out.extend_from_slice(key_hash.as_slice());
    out.push(0x00);
    out
}

/// Encodes Permit2 `permitWitnessTransferFrom` calldata (without ERC-8021 suffix).
pub fn encode_permit2_witness_calldata(
    payer: Address,
    pay_to: Address,
    token: Address,
    amount: U256,
    nonce: U256,
    deadline: U256,
    valid_after: U256,
    signature: Bytes,
) -> Vec<u8> {
    let w_hash = b402_witness_hash(pay_to, valid_after);
    let call = IPermit2::permitWitnessTransferFromCall {
        permit: PermitTransferFromSol {
            permitted: TokenPermissions { token, amount },
            nonce,
            deadline,
        },
        transferDetails: SignatureTransferDetails {
            to: pay_to,
            requestedAmount: amount,
        },
        owner: payer,
        witness: w_hash,
        witnessTypeString: B402_WITNESS_TYPE_STRING.to_string(),
        signature,
    };
    call.abi_encode()
}

/// Builds an x402 v2 challenge body matching `@altananetwork/x402-server` `challenge.js`.
pub fn build_challenge_body(
    chain_id: u64,
    pay_to: Address,
    settler: Address,
    price_micro: u64,
    tokens: &[TokenConfig],
    resource_url: &str,
    description: &str,
    error_msg: Option<&str>,
) -> serde_json::Value {
    let network = format!("eip155:{chain_id}");
    let mut accepts = Vec::new();
    for tok in tokens {
        accepts.push(serde_json::json!({
            "scheme": "exact",
            "network": network,
            "asset": format!("{:#x}", tok.address),
            "payTo": format!("{:#x}", pay_to),
            "amount": price_micro.to_string(),
            "maxTimeoutSeconds": 300,
            "extra": {
                "name": tok.name,
                "version": tok.version,
                "assetTransferMethod": "permit2-exact",
                "spenderAddress": format!("{:#x}", settler),
            }
        }));
        accepts.push(serde_json::json!({
            "scheme": "exact",
            "network": network,
            "asset": format!("{:#x}", tok.address),
            "payTo": format!("{:#x}", pay_to),
            "amount": price_micro.to_string(),
            "maxTimeoutSeconds": 300,
            "extra": {
                "name": tok.name,
                "version": tok.version,
                "assetTransferMethod": "eip3009",
            }
        }));
    }
    serde_json::json!({
        "x402Version": 2,
        "error": error_msg.unwrap_or("Payment required"),
        "resource": { "url": resource_url },
        "description": description,
        "accepts": accepts,
    })
}

fn parse_addr(v: Option<&serde_json::Value>, field: &str) -> Result<Address, X402Error> {
    let s = v
        .and_then(|x| x.as_str())
        .ok_or_else(|| X402Error::InvalidHeader(format!("missing {field}")))?;
    s.parse::<Address>()
        .map_err(|_| X402Error::InvalidHeader(format!("bad address {field}: {s}")))
}

fn parse_u256(v: Option<&serde_json::Value>, field: &str) -> Result<U256, X402Error> {
    let val = v.ok_or_else(|| X402Error::InvalidHeader(format!("missing {field}")))?;
    if let Some(s) = val.as_str() {
        U256::from_str_radix(s.strip_prefix("0x").unwrap_or(s), if s.starts_with("0x") { 16 } else { 10 })
            .map_err(|_| X402Error::InvalidHeader(format!("bad uint {field}: {s}")))
    } else if let Some(n) = val.as_u64() {
        Ok(U256::from(n))
    } else {
        Err(X402Error::InvalidHeader(format!("bad uint type {field}")))
    }
}

/// Decodes base64 `X-PAYMENT` / `PAYMENT-SIGNATURE` header across both Altana (`payload.permit`)
/// and B402 (`payload.permit2Authorization`) dialects — refusing if both are present and disagree.
pub fn decode_x_payment(header_b64: &str) -> Result<DecodedPayment, X402Error> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(header_b64.trim())
        .map_err(|_| X402Error::InvalidHeader("X-PAYMENT is not valid base64".into()))?;
    let json: serde_json::Value = serde_json::from_slice(&raw)
        .map_err(|_| X402Error::InvalidHeader("X-PAYMENT is not valid JSON".into()))?;
    let payload = json
        .get("payload")
        .ok_or_else(|| X402Error::InvalidHeader("missing payload".into()))?;

    let sig_hex = payload
        .get("signature")
        .and_then(|s| s.as_str())
        .ok_or_else(|| X402Error::InvalidHeader("missing payload.signature".into()))?;
    let sig_bytes = hex::decode(sig_hex.strip_prefix("0x").unwrap_or(sig_hex))
        .map_err(|_| X402Error::InvalidHeader("bad signature hex".into()))?;
    let signature = Bytes::from(sig_bytes);

    // Permit2 path (supports both payload.permit and payload.permit2Authorization)
    let p_altana = payload.get("permit");
    let p_b402 = payload.get("permit2Authorization");
    if p_altana.is_some() || p_b402.is_some() {
        let p = p_altana.or(p_b402).unwrap();
        let from_top = payload.get("from").and_then(|x| x.as_str()).map(|s| {
            s.parse::<Address>()
                .map_err(|_| X402Error::InvalidHeader("bad payload.from".into()))
        }).transpose()?;
        let from_b402 = p_b402
            .and_then(|x| x.get("from"))
            .and_then(|x| x.as_str())
            .map(|s| {
                s.parse::<Address>()
                    .map_err(|_| X402Error::InvalidHeader("bad permit2Authorization.from".into()))
            })
            .transpose()?;
        if let (Some(a), Some(b)) = (from_top, from_b402) {
            if a != b {
                return Err(X402Error::InvalidHeader(
                    "payload.from and permit2Authorization.from disagree".into(),
                ));
            }
        }
        let payer = from_top
            .or(from_b402)
            .ok_or_else(|| X402Error::InvalidHeader("missing payer from address".into()))?;

        let token = parse_addr(p.pointer("/permitted/token"), "permitted.token")?;
        let amount = parse_u256(p.pointer("/permitted/amount"), "permitted.amount")?;
        let spender = parse_addr(p.get("spender"), "permit.spender")?;
        let nonce = parse_u256(p.get("nonce"), "permit.nonce")?;
        let deadline = parse_u256(p.get("deadline"), "permit.deadline")?;
        let witness_to = parse_addr(p.pointer("/witness/to"), "permit.witness.to")?;
        let valid_after = parse_u256(p.pointer("/witness/validAfter"), "permit.witness.validAfter")?;

        // If both dialects are present, verify core fields agree
        if let (Some(_), Some(b)) = (p_altana, p_b402) {
            let b_token = parse_addr(b.pointer("/permitted/token"), "b402.token")?;
            let b_amount = parse_u256(b.pointer("/permitted/amount"), "b402.amount")?;
            let b_nonce = parse_u256(b.get("nonce"), "b402.nonce")?;
            if b_token != token || b_amount != amount || b_nonce != nonce {
                return Err(X402Error::InvalidHeader(
                    "permit and permit2Authorization disagree".into(),
                ));
            }
        }

        return Ok(DecodedPayment {
            rail: PaymentRail::Permit2Witness,
            payer,
            token,
            amount,
            signature,
            spender: Some(spender),
            permit_nonce: Some(nonce),
            deadline: Some(deadline),
            witness_to: Some(witness_to),
            valid_after: Some(valid_after),
            auth_to: None,
            auth_valid_before: None,
            auth_nonce: None,
            nonce_key: nonce.to_string(),
        });
    }

    // EIP-3009 path (Tier 0 standard EOA / facilitator)
    if let Some(auth) = payload.get("authorization") {
        let payer = parse_addr(auth.get("from"), "authorization.from")?;
        let to = parse_addr(auth.get("to"), "authorization.to")?;
        let amount = parse_u256(auth.get("value"), "authorization.value")?;
        let valid_after = parse_u256(auth.get("validAfter"), "authorization.validAfter")?;
        let valid_before = parse_u256(auth.get("validBefore"), "authorization.validBefore")?;
        let nonce_hex = auth
            .get("nonce")
            .and_then(|x| x.as_str())
            .ok_or_else(|| X402Error::InvalidHeader("missing authorization.nonce".into()))?;
        let auth_nonce: B256 = nonce_hex
            .parse()
            .map_err(|_| X402Error::InvalidHeader("bad authorization.nonce bytes32".into()))?;
        let token = parse_addr(json.pointer("/accepted/asset"), "accepted.asset")?;

        return Ok(DecodedPayment {
            rail: PaymentRail::Eip3009,
            payer,
            token,
            amount,
            signature,
            spender: None,
            permit_nonce: None,
            deadline: None,
            witness_to: None,
            valid_after: Some(valid_after),
            auth_to: Some(to),
            auth_valid_before: Some(valid_before),
            auth_nonce: Some(auth_nonce),
            nonce_key: format!("{:#x}", auth_nonce),
        });
    }

    Err(X402Error::InvalidHeader(
        "payload has neither permit/permit2Authorization nor authorization".into(),
    ))
}

/// Rule checks run BEFORE simulation and broadcast.
pub fn validate_payment_rules(
    p: &DecodedPayment,
    expected_price: U256,
    accepted_tokens: &[Address],
    pay_to: Address,
    settler: Address,
    now_sec: u64,
) -> Result<(), X402Error> {
    if !accepted_tokens.contains(&p.token) {
        return Err(X402Error::RuleViolation(format!(
            "unsupported token {:#x}",
            p.token
        )));
    }
    if p.amount < expected_price {
        return Err(X402Error::RuleViolation(format!(
            "amount {} below quoted price {}",
            p.amount, expected_price
        )));
    }
    let now = U256::from(now_sec);
    match p.rail {
        PaymentRail::Permit2Witness => {
            if p.spender != Some(settler) {
                return Err(X402Error::RuleViolation("permit spender != merchant settler".into()));
            }
            if p.witness_to != Some(pay_to) {
                return Err(X402Error::RuleViolation("witness.to != merchant payTo".into()));
            }
            if p.deadline.unwrap_or(U256::ZERO) <= now {
                return Err(X402Error::RuleViolation("permit deadline expired".into()));
            }
            if p.valid_after.unwrap_or(U256::MAX) >= now {
                return Err(X402Error::RuleViolation("permit validAfter is in the future".into()));
            }
        }
        PaymentRail::Eip3009 => {
            if p.auth_to != Some(pay_to) {
                return Err(X402Error::RuleViolation("authorization.to != merchant payTo".into()));
            }
            if p.auth_valid_before.unwrap_or(U256::ZERO) <= now {
                return Err(X402Error::RuleViolation("authorization expired".into()));
            }
            if p.valid_after.unwrap_or(U256::MAX) >= now {
                return Err(X402Error::RuleViolation("authorization validAfter is in the future".into()));
            }
        }
    }
    Ok(())
}

/// Builds the exact settlement `(to, tagged_calldata)` for Permit2 or EIP-3009,
/// appending the ERC-8021 schema-0 attribution suffix directly to calldata.
pub fn build_tagged_settlement_tx(
    p: &DecodedPayment,
    pay_to: Address,
    app_codes: &[&str],
) -> Result<(Address, Vec<u8>), X402Error> {
    let raw_calldata = match p.rail {
        PaymentRail::Permit2Witness => encode_permit2_witness_calldata(
            p.payer,
            pay_to,
            p.token,
            p.amount,
            p.permit_nonce.ok_or_else(|| X402Error::InvalidHeader("missing nonce".into()))?,
            p.deadline.ok_or_else(|| X402Error::InvalidHeader("missing deadline".into()))?,
            p.valid_after.ok_or_else(|| X402Error::InvalidHeader("missing validAfter".into()))?,
            p.signature.clone(),
        ),
        PaymentRail::Eip3009 => IERC20TransferWithAuth::transferWithAuthorizationCall {
            from: p.payer,
            to: pay_to,
            value: p.amount,
            validAfter: p.valid_after.unwrap_or(U256::ZERO),
            validBefore: p.auth_valid_before.unwrap_or(U256::ZERO),
            nonce: p.auth_nonce.ok_or_else(|| X402Error::InvalidHeader("missing auth nonce".into()))?,
            signature: p.signature.clone(),
        }
        .abi_encode(),
    };
    let target = match p.rail {
        PaymentRail::Permit2Witness => PERMIT2_ADDRESS,
        PaymentRail::Eip3009 => p.token,
    };
    let tagged = if app_codes.is_empty() {
        raw_calldata
    } else {
        append_erc8021(&raw_calldata, app_codes)
    };
    Ok((target, tagged))
}

/// Blocker B1 fix: simulates the exact settlement call via `eth_call` FROM `settler`,
/// so Permit2 (or the token) is `msg.sender` to Altana's `isValidSignature`.
/// One call checks: signature, checker approval, nonce, Permit2 cap, balance, and deadline.
pub async fn simulate_and_settle_onchain(
    rpc_url: &str,
    settler_wallet: EthereumWallet,
    settler_address: Address,
    target: Address,
    tagged_calldata: Vec<u8>,
) -> Result<B256, X402Error> {
    let url = rpc_url
        .parse()
        .map_err(|e| X402Error::SettlementFailed(format!("bad rpc url: {e}")))?;
    let provider = ProviderBuilder::new()
        .network::<AnyNetwork>()
        .wallet(settler_wallet)
        .connect_http(url);

    let tx_req = TransactionRequest::default()
        .from(settler_address)
        .to(target)
        .input(Bytes::from(tagged_calldata).into());

    // 1. Simulate first (B1) — fails closed without spending gas if invalid/over-cap/revoked!
    provider
        .call(tx_req.clone().into())
        .await
        .map_err(|e| X402Error::SimulationReverted(format!("{e}")))?;

    // 2. Broadcast with ERC-8021 suffix & wait for receipt
    let pending = provider
        .send_transaction(tx_req.into())
        .await
        .map_err(|e| X402Error::SettlementFailed(format!("broadcast failed: {e}")))?;
    let tx_hash = *pending.tx_hash();
    let receipt = pending
        .get_receipt()
        .await
        .map_err(|e| X402Error::BroadcastPending {
            tx_hash,
            reason: format!("receipt wait failed: {e}"),
        })?;

    if !receipt.inner.inner.status() {
        return Err(X402Error::SettlementFailed("tx reverted on-chain".into()));
    }
    Ok(receipt.transaction_hash)
}

/// Checks whether a previously broadcast transaction has finalized on-chain.
/// Returns `Ok(None)` if still pending, `Ok(Some(true))` if mined & succeeded,
/// or `Ok(Some(false))` if mined & reverted.
pub async fn check_tx_receipt_status(rpc_url: &str, tx_hash: B256) -> Result<Option<bool>, String> {
    let url = rpc_url.parse().map_err(|e| format!("bad rpc url: {e}"))?;
    let provider = ProviderBuilder::new().network::<AnyNetwork>().connect_http(url);
    let receipt = provider
        .get_transaction_receipt(tx_hash)
        .await
        .map_err(|e| format!("get_transaction_receipt: {e}"))?;
    Ok(receipt.map(|r| r.inner.inner.status()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_vector_byte_for_byte_parity_with_altana_sdk() {
        let raw = include_str!("../../../tests/vectors/permit2-b402.json");
        let v: serde_json::Value = serde_json::from_str(raw).unwrap();

        let payer: Address = v["payer"].as_str().unwrap().parse().unwrap();
        let pay_to: Address = v["payTo"].as_str().unwrap().parse().unwrap();
        let spender: Address = v["spender"].as_str().unwrap().parse().unwrap();
        let token: Address = v["token"].as_str().unwrap().parse().unwrap();
        let amount = U256::from_str_radix(v["amount"].as_str().unwrap(), 10).unwrap();
        let nonce = U256::from_str_radix(v["nonce"].as_str().unwrap(), 10).unwrap();
        let deadline = U256::from_str_radix(v["deadline"].as_str().unwrap(), 10).unwrap();
        let valid_after = U256::from_str_radix(v["validAfter"].as_str().unwrap(), 10).unwrap();
        let sig_bytes = hex::decode(v["dummySig"].as_str().unwrap().strip_prefix("0x").unwrap()).unwrap();

        // 1. B402 witnessHash byte-for-byte match
        let w_hash = b402_witness_hash(pay_to, valid_after);
        assert_eq!(format!("{:#x}", w_hash), v["witnessHash"].as_str().unwrap());

        // 2. EIP-712 Permit2 Witness digest byte-for-byte match
        let digest = permit2_witness_digest(
            v["chainId"].as_u64().unwrap(),
            token,
            amount,
            spender,
            nonce,
            deadline,
            pay_to,
            valid_after,
        );
        assert_eq!(format!("{:#x}", digest), v["eip712Digest"].as_str().unwrap());

        // 3. Permit2 permitWitnessTransferFrom calldata byte-for-byte match
        let calldata = encode_permit2_witness_calldata(
            payer,
            pay_to,
            token,
            amount,
            nonce,
            deadline,
            valid_after,
            Bytes::from(sig_bytes),
        );
        assert_eq!(
            format!("0x{}", hex::encode(&calldata)),
            v["permit2Calldata"].as_str().unwrap()
        );

        // 4. Dual-dialect X-PAYMENT header decode match
        let decoded = decode_x_payment(v["xPaymentHeader"].as_str().unwrap()).unwrap();
        assert_eq!(decoded.rail, PaymentRail::Permit2Witness);
        assert_eq!(decoded.payer, payer);
        assert_eq!(decoded.token, token);
        assert_eq!(decoded.amount, amount);
        assert_eq!(decoded.spender, Some(spender));
        assert_eq!(decoded.witness_to, Some(pay_to));
    }

    #[test]
    fn rejects_underpayment_and_expired_deadline() {
        let raw = include_str!("../../../tests/vectors/permit2-b402.json");
        let v: serde_json::Value = serde_json::from_str(raw).unwrap();
        let decoded = decode_x_payment(v["xPaymentHeader"].as_str().unwrap()).unwrap();
        let pay_to: Address = v["payTo"].as_str().unwrap().parse().unwrap();
        let spender: Address = v["spender"].as_str().unwrap().parse().unwrap();
        let token: Address = v["token"].as_str().unwrap().parse().unwrap();

        // Valid within window
        assert!(validate_payment_rules(&decoded, U256::from(6_000_000u64), &[token], pay_to, spender, 1_750_000_000).is_ok());
        // Underpayment ($6.00 < $10.00)
        assert!(validate_payment_rules(&decoded, U256::from(10_000_000u64), &[token], pay_to, spender, 1_750_000_000).is_err());
        // Expired deadline
        assert!(validate_payment_rules(&decoded, U256::from(6_000_000u64), &[token], pay_to, spender, 1_900_000_000).is_err());
    }

    #[test]
    fn ithaca_erc1271_matches_altana_sdk_golden_vector() {
        use alloy::signers::local::PrivateKeySigner;
        use alloy::signers::SignerSync;

        let signer: PrivateKeySigner =
            "0x1111111111111111111111111111111111111111111111111111111111111111"
                .parse()
                .unwrap();
        let wallet: Address = "0xac2F3c2A2B931B16ebd7BC7567b2272B98A7a2A2"
            .parse()
            .unwrap();
        let app_digest: B256 =
            "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                .parse()
                .unwrap();

        let final_digest = ithaca_erc1271_digest(wallet, app_digest);
        assert_eq!(
            format!("{:#x}", final_digest),
            "0xfb46db83c0327106697e3f9fcd9e1e0a74e7e613681ff3fcf521634ff3e3e3ed"
        );

        let key_hash = ithaca_secp256k1_key_hash(signer.address());
        assert_eq!(
            format!("{:#x}", key_hash),
            "0x82e083acc986de53abe4150b2229d52bd8f317583d17937dea452e0edf8f95af"
        );

        let raw_sig = signer.sign_hash_sync(&final_digest).unwrap();
        let wrapped = wrap_ithaca_erc1271_signature(&raw_sig.as_bytes(), signer.address());
        assert_eq!(wrapped.len(), 98);
        assert_eq!(
            format!("0x{}", hex::encode(&wrapped)),
            "0x80ae8152eb296942cf6280c5882ad65bf9a259595a961c83979a82ed12b431d066b91ffd62859b6eee99717bff87bc6cdb5d07c8a5076ea315b56f1448ccaa661b82e083acc986de53abe4150b2229d52bd8f317583d17937dea452e0edf8f95af00"
        );
    }
}
