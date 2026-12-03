use alarina_core::{catalog::find_offer, checkout::CheckoutOutcome};

use crate::renewals::execute_session_purchase;
use crate::routes::AppState;

pub async fn handle_mcp_rpc(body: &serde_json::Value, st: &AppState) -> serde_json::Value {
    let id = body.get("id").cloned().unwrap_or(serde_json::Value::Null);
    let method = body.get("method").and_then(|m| m.as_str()).unwrap_or("");

    match method {
        "initialize" => serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "serverInfo": { "name": "alarina-mcp", "version": "0.1.0" },
                "capabilities": { "tools": {} },
                "instructions": "Alárìnà is a verified-human digital voucher storefront on Celo. Call list_plans first. If the user has an Alárìnà sessionToken, call buy_plan to complete the purchase directly over x402 and return their gift code. Otherwise call get_setup_link."
            }
        }),
        "tools/list" => serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "tools": [
                    {
                        "name": "list_plans",
                        "description": "List all live 30-day NullBot plans with standard and Self-verified launch prices and live stock.",
                        "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
                    },
                    {
                        "name": "get_setup_link",
                        "description": "Return a 1-click Alárìnà setup link where the user creates an Altana Passkey wallet, scans Self QR, approves a bounded Permit2 cap, and receives their sessionToken.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "offerId": { "type": "string" },
                                "recipientRef": { "type": "string", "description": "Telegram ID, @handle, or Web ID" }
                            },
                            "required": ["offerId", "recipientRef"]
                        }
                    },
                    {
                        "name": "buy_plan",
                        "description": "Execute a real on-chain x402 purchase using the user's capped Alárìnà sessionToken and return their NullBot gift code.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "sessionToken": { "type": "string" },
                                "offerId": { "type": "string" },
                                "recipientRef": { "type": "string" },
                                "tier": { "type": "string", "enum": ["launch", "standard"] }
                            },
                            "required": ["sessionToken", "offerId", "recipientRef"]
                        }
                    },
                    {
                        "name": "check_order",
                        "description": "Verify an Alárìnà order receipt by Celo transaction hash.",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "txHash": { "type": "string" } },
                            "required": ["txHash"]
                        }
                    }
                ]
            }
        }),
        "tools/call" => {
            let tool = body
                .pointer("/params/name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = body
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}));

            match tool {
                "list_plans" => {
                    let now = chrono::Utc::now().timestamp();
                    let items: Vec<_> = st
                        .catalog
                        .iter()
                        .map(|o| {
                            serde_json::json!({
                                "id": o.id,
                                "name": o.name,
                                "standardUsd": (o.standard_price_micro as f64) / 1e6,
                                "launchUsd": (o.launch_price_micro as f64) / 1e6,
                                "stock": st.db.available_stock(&o.id, now),
                            })
                        })
                        .collect();
                    ok_text(id, serde_json::json!({ "storefront": st.public_base_url, "plans": items }).to_string())
                }
                "get_setup_link" => {
                    let offer_id = args.get("offerId").and_then(|v| v.as_str()).unwrap_or("");
                    let rec = args.get("recipientRef").and_then(|v| v.as_str()).unwrap_or("");
                    if find_offer(&st.catalog, offer_id).is_none() {
                        return err_text(id, format!("Unknown offer '{offer_id}'"));
                    }
                    let url = format!(
                        "{}/?offer={}&recipient={}",
                        st.public_base_url.trim_end_matches('/'),
                        offer_id,
                        rec
                    );
                    ok_text(id, serde_json::json!({ "setupUrl": url }).to_string())
                }
                "check_order" => {
                    let tx = args.get("txHash").and_then(|v| v.as_str()).unwrap_or("");
                    match st.db.get_order_by_tx_redacted(tx) {
                        Some(o) => ok_text(id, serde_json::to_string(&o).unwrap()),
                        None => err_text(id, "Order not found for that txHash.".into()),
                    }
                }
                "buy_plan" => execute_mcp_buy(id, &args, st).await,
                _ => serde_json::json!({
                    "jsonrpc": "2.0", "id": id,
                    "error": { "code": -32601, "message": format!("Unknown tool: {tool}") }
                }),
            }
        }
        _ => serde_json::json!({
            "jsonrpc": "2.0", "id": id,
            "error": { "code": -32601, "message": format!("Unknown method: {method}") }
        }),
    }
}

/// Real buying MCP tool: decrypts the buyer's capped sessionSigner, signs both a fresh
/// Permit2 Witness x402 payment AND fresh Self EIP-191 headers, and runs the atomic checkout.
async fn execute_mcp_buy(
    id: serde_json::Value,
    args: &serde_json::Value,
    st: &AppState,
) -> serde_json::Value {
    let token = args.get("sessionToken").and_then(|v| v.as_str()).unwrap_or("");
    let offer_id = args.get("offerId").and_then(|v| v.as_str()).unwrap_or("");
    let recipient = args.get("recipientRef").and_then(|v| v.as_str()).unwrap_or("");
    let tier = args.get("tier").and_then(|v| v.as_str()).unwrap_or("launch");

    match execute_session_purchase(st, token, offer_id, recipient, tier).await {
        Ok(CheckoutOutcome::Paid(order)) => ok_text(
            id,
            serde_json::json!({
                "ok": true,
                "voucherCode": order.voucher_code,
                "txHash": order.tx_hash,
                "offerId": order.offer_id,
                "tier": order.tier,
            })
            .to_string(),
        ),
        Ok(CheckoutOutcome::Pending(order)) => ok_text(
            id,
            serde_json::json!({
                "ok": true,
                "pending": true,
                "orderId": order.order_id,
                "txHash": order.tx_hash,
            })
            .to_string(),
        ),
        Ok(CheckoutOutcome::Challenge402(b)) => {
            err_text(id, format!("Payment required / rejected: {}", b["error"]))
        }
        Ok(CheckoutOutcome::Error { code, message, .. }) => err_text(id, format!("{code}: {message}")),
        Err(e) => err_text(id, e),
    }
}

fn ok_text(id: serde_json::Value, text: String) -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": { "content": [{ "type": "text", "text": text }] }
    })
}

fn err_text(id: serde_json::Value, text: String) -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": { "isError": true, "content": [{ "type": "text", "text": text }] }
    })
}
