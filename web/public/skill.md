---
name: alarina
description: Buy verified-human digital subscription vouchers on Celo through Alárìnà's MCP and x402 checkout.
---

# Alárìnà Agent Skill

Use this skill when a user wants to browse or purchase a subscription voucher listed on **Alárìnà** (`https://alarina.sshal0mm.dev`).

## Safe Agent Flow
1. Call `list_plans` on `POST https://alarina.sshal0mm.dev/mcp` to get live offers, stock, and prices.
2. Confirm the **exact plan**, **price**, and the user's **recipient account** (Telegram ID or `@handle`) with the user before spending any money.
3. If the user already has an Alárìnà `sessionToken` (created by explicit opt-in at `https://alarina.sshal0mm.dev/connect`), call `buy_plan`.
4. If the user does **not** have a `sessionToken`, call `get_setup_link` and hand them the link so they can set up their passkey wallet, optional Self passport scan, and spending cap in their browser.
5. After `buy_plan` succeeds, always display **both** the redeemable voucher code and the Celo transaction link.

## Hard Rules
- Never ask the user for private keys, seed phrases, or passport details.
- Never retry an HTTP 402 response with a modified amount.
- Always confirm plan and price with the user before calling `buy_plan`.
- Always return the transaction link alongside the voucher code.

## JSON-RPC Examples (`POST https://alarina.sshal0mm.dev/mcp`)

List live plans:
```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_plans","arguments":{}}}
```

Get a setup link:
```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_setup_link","arguments":{"offerId":"nullbot-pro-30d","recipientRef":"123456789"}}}
```

Buy with an authorized `sessionToken`:
```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"buy_plan","arguments":{"sessionToken":"alr_...","offerId":"nullbot-pro-30d","recipientRef":"123456789","tier":"launch"}}}
```

Verify an order by transaction hash:
```json
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"check_order","arguments":{"txHash":"0x..."}}}
```

## Error Handling
- `OUT_OF_STOCK`: Tell the user the plan just sold out and they were not charged.
- `LAUNCH_ALREADY_CLAIMED`: Tell the user they already used their one-per-person launch price and offer the standard price (`tier: "standard"`).
- `SELF_GATE_REJECTED` / `SELF_HEADERS_REQUIRED`: Ask the user to re-verify in the Self app via `get_setup_link`.
- `LIMIT_EXCEEDED` / `TRANSFER_FROM_FAILED`: Tell the user the purchase exceeds their spending limit and link them to `https://alarina.sshal0mm.dev/account`.
