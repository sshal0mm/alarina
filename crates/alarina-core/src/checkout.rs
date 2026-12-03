//! Deterministic 8-step checkout orchestrator (PLAN-REVIEW.md §7):
//! 1. Stock pre-check -> 2. 402 quote if unpaid (no replay recorded) ->
//! 3. Self check + ownerOf==payer (launch only) -> 4. Decode + rule checks ->
//! 5. Atomic DB reserve (voucher + launch_claim + nonce) -> 6. Simulate + broadcast ->
//! 7. Confirmed: sell code | Failed: release reservation.

use alloy::primitives::{Address, B256, U256};
use std::future::Future;

use alarina_verified_payer::{
    verify_payer_owns_self_agent, RegistrySnapshot, SelfRequestHeaders,
};

use crate::catalog::{find_offer, StorefrontOffer};
use crate::db::{AlarinaDb, OrderRecord, ReserveError};
use crate::x402::{
    build_challenge_body, build_tagged_settlement_tx, decode_x_payment, validate_payment_rules,
    TokenConfig, X402Error,
};

#[derive(Debug)]
pub enum CheckoutOutcome {
    Paid(OrderRecord),
    Pending(OrderRecord),
    Challenge402(serde_json::Value),
    Error { status: u16, code: &'static str, message: String },
}

pub struct CheckoutConfig {
    pub chain_id: u64,
    pub pay_to: Address,
    pub settler: Address,
    pub tokens: Vec<TokenConfig>,
    pub app_codes: Vec<String>,
    pub campaign_id: String,
    pub resource_url: String,
}

#[allow(clippy::too_many_arguments)]
pub async fn run_checkout<FReg, FutReg, FSettle, FutSettle>(
    db: &AlarinaDb,
    catalog: &[StorefrontOffer],
    cfg: &CheckoutConfig,
    offer_id: &str,
    tier: &str, // "launch" | "standard"
    recipient_ref: &str,
    x_payment_header: Option<&str>,
    self_headers: Option<&SelfRequestHeaders>,
    now_sec: i64,
    read_self_registry: FReg,
    settle_tx: FSettle,
) -> CheckoutOutcome
where
    FReg: FnOnce(B256) -> FutReg,
    FutReg: Future<Output = Result<RegistrySnapshot, String>>,
    FSettle: FnOnce(Address, Vec<u8>) -> FutSettle,
    FutSettle: Future<Output = Result<B256, X402Error>>,
{
    let offer = match find_offer(catalog, offer_id) {
        Some(o) => o,
        None => {
            return CheckoutOutcome::Error {
                status: 404,
                code: "OFFER_NOT_FOUND",
                message: format!("Unknown offer '{offer_id}'"),
            };
        }
    };
    if !offer.available {
        return CheckoutOutcome::Error {
            status: 400,
            code: "OFFER_UNAVAILABLE",
            message: format!("{} is currently unavailable.", offer.name),
        };
    }
    if recipient_ref.trim().is_empty() {
        return CheckoutOutcome::Error {
            status: 400,
            code: "MISSING_RECIPIENT",
            message: "Provide your Telegram ID, @handle, or Web ID.".into(),
        };
    }

    // 1. Pre-check stock before returning a quote or touching chain
    if db.available_stock(&offer.id, now_sec) == 0 {
        return CheckoutOutcome::Error {
            status: 503,
            code: "OUT_OF_STOCK",
            message: format!("No voucher codes available for {}.", offer.name),
        };
    }

    let price_micro = if tier == "launch" {
        offer.launch_price_micro
    } else {
        offer.standard_price_micro
    };
    let challenge = |err: Option<&str>| {
        build_challenge_body(
            cfg.chain_id,
            cfg.pay_to,
            cfg.settler,
            price_micro,
            &cfg.tokens,
            &cfg.resource_url,
            &format!("{} ({})", offer.name, tier),
            err,
        )
    };

    // 2. Unpaid request -> return 402 challenge WITHOUT touching Self replay cache (Blocker B2 fix!)
    let x_pay = match x_payment_header {
        Some(h) if !h.trim().is_empty() => h,
        _ => return CheckoutOutcome::Challenge402(challenge(None)),
    };

    // 3. Decode X-PAYMENT & validate rules
    let decoded = match decode_x_payment(x_pay) {
        Ok(d) => d,
        Err(e) => return CheckoutOutcome::Challenge402(challenge(Some(&e.to_string()))),
    };
    let token_addrs: Vec<Address> = cfg.tokens.iter().map(|t| t.address).collect();
    if let Err(e) = validate_payment_rules(
        &decoded,
        U256::from(price_micro),
        &token_addrs,
        cfg.pay_to,
        cfg.settler,
        now_sec as u64,
    ) {
        return CheckoutOutcome::Challenge402(challenge(Some(&e.to_string())));
    }

    // 4. For launch tier: verify Self Agent ID + getProofProvider + ownerOf(agentId) == payer
    let launch_verified = if tier == "launch" {
        let hdrs = match self_headers {
            Some(h) => h,
            None => {
                return CheckoutOutcome::Error {
                    status: 401,
                    code: "SELF_HEADERS_REQUIRED",
                    message: "Launch price requires Self Agent ID headers (x-self-agent-signature, x-self-agent-timestamp).".into(),
                };
            }
        };
        match verify_payer_owns_self_agent(
            hdrs,
            decoded.payer,
            now_sec * 1000,
            |rk| db.check_and_record_self_replay(rk, now_sec),
            read_self_registry,
        )
        .await
        {
            Ok(v) => Some(v),
            Err(e) => {
                return CheckoutOutcome::Error {
                    status: e.http_status(),
                    code: "SELF_GATE_REJECTED",
                    message: e.to_string(),
                };
            }
        }
    } else {
        None
    };

    // 5. Atomic reservation BEFORE settlement (S1/S2/S3)
    let order_id = format!("ord-{}-{:016x}", now_sec, rand::random::<u64>());
    let nullifier_str = launch_verified.as_ref().map(|v| v.human_nullifier.to_string());
    let agent_id_str = launch_verified.as_ref().map(|v| v.agent_id.to_string());
    let launch_ctx = match (&nullifier_str, &agent_id_str) {
        (Some(n), Some(a)) => Some((n.as_str(), cfg.campaign_id.as_str(), a.as_str())),
        _ => None,
    };

    let reservation = match db.reserve_for_checkout(
        &order_id,
        &offer.id,
        tier,
        &format!("{:#x}", decoded.payer),
        recipient_ref.trim(),
        &decoded.amount.to_string(),
        &format!("{:#x}", decoded.token),
        decoded.rail.as_str(),
        &decoded.nonce_key,
        launch_ctx,
        now_sec,
    ) {
        Ok(r) => r,
        Err(ReserveError::OutOfStock) => {
            return CheckoutOutcome::Error {
                status: 503,
                code: "OUT_OF_STOCK",
                message: "Last voucher code was just reserved by another buyer. Payment was not settled.".into(),
            };
        }
        Err(ReserveError::LaunchAlreadyClaimed) => {
            return CheckoutOutcome::Error {
                status: 403,
                code: "LAUNCH_ALREADY_CLAIMED",
                message: "This verified human has already claimed the 1-per-human launch price. Use standard checkout instead.".into(),
            };
        }
        Err(ReserveError::NonceReplayed) => {
            return CheckoutOutcome::Challenge402(challenge(Some("payment rejected: replayed authorization")));
        }
    };

    // 6. Build ERC-8021 tagged settlement calldata, simulate & broadcast
    let code_refs: Vec<&str> = cfg.app_codes.iter().map(|s| s.as_str()).collect();
    let (target, tagged_calldata) = match build_tagged_settlement_tx(&decoded, cfg.pay_to, &code_refs) {
        Ok(x) => x,
        Err(e) => {
            db.release_reservation(&reservation);
            return CheckoutOutcome::Challenge402(challenge(Some(&e.to_string())));
        }
    };

    match settle_tx(target, tagged_calldata).await {
        Ok(tx_hash) => match db.confirm_order(&reservation, &format!("{:#x}", tx_hash)) {
            Ok(order) => CheckoutOutcome::Paid(order),
            Err(e) => CheckoutOutcome::Error {
                status: 500,
                code: "FULFILLMENT_ERROR",
                message: format!("Settled {:#x} but DB confirm failed: {e}", tx_hash),
            },
        },
        Err(X402Error::BroadcastPending { tx_hash, .. }) => {
            match db.mark_order_pending(&reservation, &format!("{:#x}", tx_hash), now_sec) {
                Ok(order) => CheckoutOutcome::Pending(order),
                Err(e) => CheckoutOutcome::Error {
                    status: 500,
                    code: "PENDING_PERSIST_ERROR",
                    message: format!("Tx {:#x} broadcast but pending mark failed: {e}", tx_hash),
                },
            }
        }
        Err(e) => {
            db.release_reservation(&reservation);
            CheckoutOutcome::Challenge402(challenge(Some(&e.to_string())))
        }
    }
}
