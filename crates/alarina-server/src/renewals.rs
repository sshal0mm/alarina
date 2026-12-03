use std::sync::Arc;
use std::time::Duration;

use alloy::primitives::{Address, B256, U256};
use alloy::signers::local::PrivateKeySigner;
use alloy::signers::SignerSync;
use base64::Engine;

use alarina_core::{
    catalog::find_offer,
    checkout::{run_checkout, CheckoutConfig, CheckoutOutcome},
    crypto::decrypt_secret,
    x402::{
        check_tx_receipt_status, ithaca_erc1271_digest, permit2_witness_digest,
        simulate_and_settle_onchain, wrap_ithaca_erc1271_signature, X402Error,
    },
};
use alarina_verified_payer::{
    compute_self_signing_hash, read_self_registry_onchain, SelfRequestHeaders,
};

use crate::routes::AppState;

/// Signs a fresh B402 Permit2 Witness x402 payment + Self headers from an encrypted
/// `mcp_sessions` key and runs atomic checkout. Shared by `/mcp` and the renewal daemon.
pub async fn execute_session_purchase(
    st: &AppState,
    session_token: &str,
    offer_id: &str,
    recipient: &str,
    tier: &str,
) -> Result<CheckoutOutcome, String> {
    let row = st
        .db
        .get_mcp_session(session_token)
        .ok_or_else(|| "Invalid or unknown sessionToken. Call get_setup_link first.".to_string())?;
    let now_sec = chrono::Utc::now().timestamp();
    if row.expiry <= now_sec {
        return Err("Session expired. Re-authorize on Alárìnà web.".to_string());
    }
    let offer =
        find_offer(&st.catalog, offer_id).ok_or_else(|| format!("Unknown offer '{offer_id}'"))?;
    let pt = decrypt_secret(&st.encryption_key, &row.encrypted_key_blob)
        .map_err(|_| "Failed to decrypt session key.".to_string())?;
    let key_str = String::from_utf8_lossy(&pt);
    let signer: PrivateKeySigner = key_str
        .trim()
        .parse()
        .map_err(|_| "Stored session key malformed.".to_string())?;
    let payer: Address = row
        .wallet_address
        .parse()
        .map_err(|_| "Stored wallet address malformed.".to_string())?;

    let price_micro = if tier == "launch" {
        offer.launch_price_micro
    } else {
        offer.standard_price_micro
    };
    let tok = st
        .tokens
        .first()
        .ok_or_else(|| "No payment tokens configured.".to_string())?;

    let nonce = U256::from(rand::random::<u64>());
    let deadline = U256::from((now_sec + 300) as u64);
    let valid_after = U256::from((now_sec - 60).max(0) as u64);
    let app_digest = permit2_witness_digest(
        st.chain_id,
        tok.address,
        U256::from(price_micro),
        st.settler_address,
        nonce,
        deadline,
        st.pay_to,
        valid_after,
    );
    let final_digest = ithaca_erc1271_digest(payer, app_digest);
    let sig = signer
        .sign_hash_sync(&final_digest)
        .map(|s| {
            let wrapped = wrap_ithaca_erc1271_signature(&s.as_bytes(), signer.address());
            format!("0x{}", hex::encode(&wrapped))
        })
        .map_err(|e| format!("Permit2 signing failed: {e}"))?;

    let envelope = serde_json::json!({
        "x402Version": 2,
        "payload": {
            "from": format!("{:#x}", payer),
            "signature": sig,
            "permit": {
                "permitted": { "token": format!("{:#x}", tok.address), "amount": price_micro.to_string() },
                "spender": format!("{:#x}", st.settler_address),
                "nonce": nonce.to_string(),
                "deadline": deadline.to_string(),
                "witness": { "to": format!("{:#x}", st.pay_to), "validAfter": valid_after.to_string() }
            }
        }
    });
    let x_pay_b64 = base64::engine::general_purpose::STANDARD
        .encode(serde_json::to_vec(&envelope).unwrap());

    let signed_path = format!("/api/checkout/{tier}");
    let raw_body = serde_json::to_vec(
        &serde_json::json!({ "offerId": offer_id, "recipientRef": recipient }),
    )
    .unwrap();
    let ts_ms = now_sec * 1000;
    let self_digest = compute_self_signing_hash(ts_ms, "POST", &signed_path, &raw_body);
    let self_sig = signer
        .sign_message_sync(self_digest.as_slice())
        .map(|s| format!("0x{}", hex::encode(s.as_bytes())))
        .map_err(|e| format!("Self signing failed: {e}"))?;
    let self_hdrs = SelfRequestHeaders {
        signature: self_sig,
        timestamp_ms: ts_ms,
        method: "POST".into(),
        signed_path_and_query: signed_path.clone(),
        raw_body,
    };

    let cfg = CheckoutConfig {
        chain_id: st.chain_id,
        pay_to: st.pay_to,
        settler: st.settler_address,
        tokens: st.tokens.clone(),
        app_codes: st.app_codes.clone(),
        campaign_id: st.campaign_id.clone(),
        resource_url: format!("{}{}", st.public_base_url.trim_end_matches('/'), signed_path),
    };
    let rpc_url_reg = st.rpc_url.clone();
    let rpc_url_settle = st.rpc_url.clone();
    let self_reg = st.self_registry;
    let settler_wallet = st.settler_wallet.clone();
    let settler_addr = st.settler_address;

    Ok(run_checkout(
        &st.db,
        &st.catalog,
        &cfg,
        offer_id,
        tier,
        recipient,
        Some(&x_pay_b64),
        Some(&self_hdrs),
        now_sec,
        |agent_key| async move { read_self_registry_onchain(&rpc_url_reg, self_reg, agent_key).await },
        |target, tagged_calldata| async move {
            let wallet = settler_wallet.ok_or_else(|| {
                X402Error::SettlementFailed("SETTLER_PRIVATE_KEY not configured".into())
            })?;
            simulate_and_settle_onchain(&rpc_url_settle, wallet, settler_addr, target, tagged_calldata)
                .await
        },
    )
    .await)
}

/// Spawns the background reconciliation + autonomous Permit2 renewal worker.
pub fn spawn_background_worker(state: Arc<AppState>, poll_secs: u64) {
    tokio::spawn(async move {
        let interval = Duration::from_secs(poll_secs.max(10));
        loop {
            run_tick(&state).await;
            tokio::time::sleep(interval).await;
        }
    });
}

async fn run_tick(st: &AppState) {
    // 1. Reconcile any broadcast-pending orders
    for (order_id, tx_hex) in st.db.list_pending_orders() {
        if let Ok(hash) = tx_hex.parse::<B256>() {
            match check_tx_receipt_status(&st.rpc_url, hash).await {
                Ok(Some(succeeded)) => {
                    if let Err(e) = st.db.reconcile_pending_order(&order_id, &tx_hex, succeeded) {
                        tracing::warn!("pending reconcile DB error for {order_id}: {e}");
                    } else {
                        tracing::info!("reconciled pending order {order_id} (tx={tx_hex}, ok={succeeded})");
                    }
                }
                Ok(None) => {}
                Err(e) => tracing::debug!("pending check error for {order_id}: {e}"),
            }
        }
    }

    // 2. Execute due autonomous Permit2 renewals (standard tier)
    let now = chrono::Utc::now().timestamp();
    for sched in st.db.list_due_renewals(now) {
        let next_at = now + sched.interval_secs;
        match execute_session_purchase(
            st,
            &sched.session_token,
            &sched.offer_id,
            &sched.recipient_ref,
            "standard",
        )
        .await
        {
            Ok(CheckoutOutcome::Paid(order)) => {
                let tx_h = order.tx_hash.unwrap_or_default();
                let _ = st.db.record_renewal_success(&sched.id, &tx_h, next_at);
                tracing::info!("autonomous renewal {} settled tx={}", sched.id, tx_h);
            }
            Ok(CheckoutOutcome::Pending(order)) => {
                let tx_h = order.tx_hash.unwrap_or_default();
                let _ = st.db.record_renewal_pending(&sched.id, &tx_h, next_at);
                tracing::info!("autonomous renewal {} pending tx={}", sched.id, tx_h);
            }
            Ok(CheckoutOutcome::Challenge402(body)) => {
                let reason = body["error"].as_str().unwrap_or("payment rejected").to_string();
                let lower = reason.to_ascii_lowercase();
                let status = if lower.contains("revok") || lower.contains("signature") {
                    "revoked"
                } else if lower.contains("transfer_from_failed") || lower.contains("allowance") || lower.contains("cap") {
                    "cap_reached"
                } else {
                    "halted"
                };
                let _ = st.db.record_renewal_halt(&sched.id, status, &reason);
                tracing::info!("autonomous renewal {} halted ({status}): {reason}", sched.id);
            }
            Ok(CheckoutOutcome::Error { code, message, .. }) => {
                let _ = st
                    .db
                    .record_renewal_halt(&sched.id, "halted", &format!("{code}: {message}"));
            }
            Err(e) => {
                let status = if e.to_ascii_lowercase().contains("expired") {
                    "expired"
                } else {
                    "halted"
                };
                let _ = st.db.record_renewal_halt(&sched.id, status, &e);
            }
        }
    }
}
