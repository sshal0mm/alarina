use std::sync::Arc;
use alloy::network::EthereumWallet;
use alloy::primitives::Address;
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;

use alarina_core::{
    catalog::{find_offer, StorefrontOffer},
    checkout::{run_checkout, CheckoutConfig, CheckoutOutcome},
    crypto::encrypt_secret,
    db::{AlarinaDb, McpSessionRow, RenewalScheduleRow},
    x402::{simulate_and_settle_onchain, TokenConfig, X402Error},
};
use alarina_verified_payer::{read_self_registry_onchain, SelfRequestHeaders};

use crate::mcp::handle_mcp_rpc;

pub struct AppState {
    pub db: AlarinaDb,
    pub catalog: Vec<StorefrontOffer>,
    pub public_base_url: String,
    pub network_name: String,
    pub chain_id: u64,
    pub rpc_url: String,
    pub erc8004_agent_id: Option<String>,
    pub pay_to: Address,
    pub settler_address: Address,
    pub settler_wallet: Option<EthereumWallet>,
    pub self_registry: Address,
    pub tokens: Vec<TokenConfig>,
    pub app_codes: Vec<String>,
    pub campaign_id: String,
    pub encryption_key: [u8; 32],
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(get_status))
        .route("/api/status", get(get_status))
        .route("/api/catalog", get(get_catalog))
        .route("/api/runs", get(get_runs))
        .route("/api/orders/{tx_hash}", get(get_order_by_tx))
        .route("/api/orders/id/{order_id}", get(get_order_by_id))
        .route("/api/sessions", post(register_mcp_session))
        .route("/api/renewals", get(list_renewals).post(create_renewal))
        .route("/api/renewals/{id}/cancel", post(cancel_renewal))
        .route("/api/checkout/launch", post(checkout_launch))
        .route("/api/checkout/standard", post(checkout_standard))
        .route("/mcp", post(mcp_endpoint))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn get_status(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    let now = chrono::Utc::now().timestamp();
    let stock: serde_json::Map<String, serde_json::Value> = st
        .catalog
        .iter()
        .map(|o| (o.id.clone(), serde_json::json!(st.db.available_stock(&o.id, now))))
        .collect();
    Json(serde_json::json!({
        "ok": true,
        "name": "Alárìnà",
        "backend": "rust",
        "network": st.network_name,
        "chainId": st.chain_id,
        "erc8004AgentId": st.erc8004_agent_id,
        "appCodes": st.app_codes,
        "campaignId": st.campaign_id,
        "mcpUrl": format!("{}/mcp", st.public_base_url.trim_end_matches('/')),
        "stock": stock,
    }))
}

async fn get_catalog(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    let now = chrono::Utc::now().timestamp();
    let items: Vec<serde_json::Value> = st
        .catalog
        .iter()
        .map(|o| {
            serde_json::json!({
                "id": o.id,
                "merchant": o.merchant,
                "name": o.name,
                "durationDays": o.duration_days,
                "description": o.description,
                "standardPriceMicro": o.standard_price_micro.to_string(),
                "launchPriceMicro": o.launch_price_micro.to_string(),
                "standardPriceUsd": (o.standard_price_micro as f64) / 1_000_000.0,
                "launchPriceUsd": (o.launch_price_micro as f64) / 1_000_000.0,
                "available": o.available,
                "highlights": o.highlights,
                "availableStock": if o.available { st.db.available_stock(&o.id, now) } else { 0 },
            })
        })
        .collect();
    Json(serde_json::json!({
        "storefront": st.public_base_url,
        "network": st.network_name,
        "chainId": st.chain_id,
        "campaignId": st.campaign_id,
        "items": items,
    }))
}

async fn get_runs(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    Json(serde_json::json!({ "orders": st.db.list_public_orders(50) }))
}

async fn get_order_by_tx(
    State(st): State<Arc<AppState>>,
    Path(tx_hash): Path<String>,
) -> impl IntoResponse {
    match st.db.get_order_by_tx_redacted(&tx_hash) {
        Some(order) => (StatusCode::OK, Json(serde_json::json!({ "ok": true, "order": order }))),
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "ok": false, "error": "Order not found" })),
        ),
    }
}

async fn get_order_by_id(
    State(st): State<Arc<AppState>>,
    Path(order_id): Path<String>,
) -> impl IntoResponse {
    match st.db.get_order_by_id(&order_id) {
        Some(order) => (StatusCode::OK, Json(serde_json::json!({ "ok": true, "order": order }))),
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "ok": false, "error": "Order not found" })),
        ),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateRenewalReq {
    session_token: String,
    offer_id: String,
    recipient_ref: String,
    interval_secs: i64,
    max_renewals: Option<i64>,
    first_run_delay_secs: Option<i64>,
}

async fn list_renewals(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    Json(serde_json::json!({ "renewals": st.db.list_public_renewals(50) }))
}

async fn create_renewal(
    State(st): State<Arc<AppState>>,
    Json(req): Json<CreateRenewalReq>,
) -> impl IntoResponse {
    let sess = match st.db.get_mcp_session(&req.session_token) {
        Some(s) => s,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "ok": false, "error": "Unknown sessionToken" })),
            )
        }
    };
    let now = chrono::Utc::now().timestamp();
    if sess.expiry <= now {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Session expired" })),
        );
    }
    if find_offer(&st.catalog, &req.offer_id).is_none() {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "ok": false, "error": "Unknown offerId" })),
        );
    }
    if req.recipient_ref.trim().is_empty() || req.interval_secs < 60 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Provide recipientRef and intervalSecs >= 60" })),
        );
    }
    let max_ren = req.max_renewals.unwrap_or(3).clamp(1, 12);
    let delay = req.first_run_delay_secs.unwrap_or(req.interval_secs).max(15);
    let row = RenewalScheduleRow {
        id: format!("ren-{}-{:08x}", now, rand::random::<u32>()),
        session_token: req.session_token,
        wallet_address: sess.wallet_address,
        offer_id: req.offer_id,
        recipient_ref: req.recipient_ref.trim().to_string(),
        interval_secs: req.interval_secs,
        next_run_at: now + delay,
        max_renewals: max_ren,
        completed_renewals: 0,
        status: "active".into(),
        last_tx_hash: None,
        last_error: None,
        created_at: now,
    };
    if let Err(e) = st.db.create_renewal_schedule(&row) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        );
    }
    (StatusCode::OK, Json(serde_json::json!({ "ok": true, "schedule": row })))
}

async fn cancel_renewal(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match st.db.cancel_renewal_schedule(&id) {
        Ok(true) => (StatusCode::OK, Json(serde_json::json!({ "ok": true }))),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "ok": false, "error": "Active schedule not found" })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        ),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterSessionReq {
    wallet_address: String,
    agent_address: String,
    session_private_key: String,
    expiry: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisterSessionResp {
    ok: bool,
    session_token: String,
    mcp_url: String,
}

/// Stores the buyer's capped Altana/Self session key encrypted at rest (AES-256-GCM)
/// so their Claude/ChatGPT/Grok assistant can execute real purchases via `/mcp`.
async fn register_mcp_session(
    State(st): State<Arc<AppState>>,
    Json(req): Json<RegisterSessionReq>,
) -> impl IntoResponse {
    if req.wallet_address.parse::<Address>().is_err() || req.agent_address.parse::<Address>().is_err() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Invalid wallet or agent address" })),
        );
    }
    let encrypted = match encrypt_secret(&st.encryption_key, req.session_private_key.as_bytes()) {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
            )
        }
    };
    let token = format!("alr_{:016x}{:016x}", rand::random::<u64>(), rand::random::<u64>());
    let now = chrono::Utc::now().timestamp();
    let row = McpSessionRow {
        session_token: token.clone(),
        wallet_address: req.wallet_address,
        agent_address: req.agent_address,
        encrypted_key_blob: encrypted,
        expiry: req.expiry,
    };
    if let Err(e) = st.db.save_mcp_session(&row, now) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        );
    }
    (
        StatusCode::OK,
        Json(serde_json::to_value(RegisterSessionResp {
            ok: true,
            session_token: token,
            mcp_url: format!("{}/mcp", st.public_base_url.trim_end_matches('/')),
        })
        .unwrap()),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckoutBody {
    offer_id: String,
    recipient_ref: String,
}

async fn checkout_launch(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> impl IntoResponse {
    handle_checkout(st, "launch", "/api/checkout/launch", headers, raw_body).await
}

async fn checkout_standard(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> impl IntoResponse {
    handle_checkout(st, "standard", "/api/checkout/standard", headers, raw_body).await
}

async fn handle_checkout(
    st: Arc<AppState>,
    tier: &str,
    signed_path: &str,
    headers: HeaderMap,
    raw_body: Bytes,
) -> (StatusCode, Json<serde_json::Value>) {
    let parsed: CheckoutBody = match serde_json::from_slice(&raw_body) {
        Ok(b) => b,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "ok": false, "code": "INVALID_JSON", "error": "Expected { offerId, recipientRef }" })),
            )
        }
    };

    // Accept both X-PAYMENT and PAYMENT-SIGNATURE headers (PLAN-REVIEW §2)
    let x_pay = headers
        .get("x-payment")
        .or_else(|| headers.get("payment-signature"))
        .and_then(|v| v.to_str().ok());

    let self_headers = match (
        headers.get("x-self-agent-signature").and_then(|v| v.to_str().ok()),
        headers
            .get("x-self-agent-timestamp")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i64>().ok()),
    ) {
        (Some(sig), Some(ts)) => Some(SelfRequestHeaders {
            signature: sig.to_string(),
            timestamp_ms: ts,
            method: "POST".to_string(),
            signed_path_and_query: signed_path.to_string(),
            raw_body: raw_body.to_vec(),
        }),
        _ => None,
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
    let now_sec = chrono::Utc::now().timestamp();
    let rpc_url_reg = st.rpc_url.clone();
    let rpc_url_settle = st.rpc_url.clone();
    let self_reg = st.self_registry;
    let settler_wallet = st.settler_wallet.clone();
    let settler_addr = st.settler_address;

    let outcome = run_checkout(
        &st.db,
        &st.catalog,
        &cfg,
        &parsed.offer_id,
        tier,
        &parsed.recipient_ref,
        x_pay,
        self_headers.as_ref(),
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
    .await;

    match outcome {
        CheckoutOutcome::Paid(order) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "order": order })),
        ),
        CheckoutOutcome::Pending(order) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({ "ok": true, "pending": true, "order": order })),
        ),
        CheckoutOutcome::Challenge402(body) => (StatusCode::PAYMENT_REQUIRED, Json(body)),
        CheckoutOutcome::Error {
            status,
            code,
            message,
        } => (
            StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
            Json(serde_json::json!({ "ok": false, "code": code, "error": message })),
        ),
    }
}

async fn mcp_endpoint(
    State(st): State<Arc<AppState>>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let resp = handle_mcp_rpc(&body, &st).await;
    Json(resp)
}
