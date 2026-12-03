# Alárìnà

**One verified human, one launch discount — bought by you in any Celo wallet (`$0` CELO) or auto-renewed by an Altana smart-wallet agent inside a Permit2 cap.**

> **Tracks:** **Self Agent ID: Verified Agent Payments** (Primary) · **Altana Smart Agentic Wallets** (Secondary)
> **Network:** Celo Mainnet (`42220`) · **Built from:** 20 Nov 2026 (new standalone Rust + Nuxt 4 codebase)
> **Live App:** `https://alarina.sshal0mm.dev` *(pending mainnet deploy — Sepolia baseline & byte-parity vectors verified in [CLAIMS.md](./CLAIMS.md))*

---

## Judge Quick Card

| Item | Value / Status | Where to Verify |
|---|---|---|
| **Offline Verification (0 keys)** | `make test` (**13/13 Rust tests pass offline**) | [crates/](./crates/) |
| **Live Health / Catalog** | `GET /` & `GET /api/catalog` (`HTTP 200` JSON) | [routes.rs](./crates/alarina-server/src/routes.rs#L43-L108) |
| **ERC-8004 Agent Identity** | **`10234`** (Celo Mainnet · ERC-8021 tagged) | [8004scan #10234](https://www.8004scan.io/agents/celo/10234) · [Mint tx](https://celoscan.io/tx/0xa8d84678594e0d847344c4c7b40c92bfaa60aa49292e5ee42b7488e8ab613d35) · [agent.json](./web/public/agent.json) |
| **Self Agent ID (Mainnet 42220)** | *Pending Celo Mainnet deploy* | `agent-api.self.xyz/api/agent/info/42220/<id>` |
| **Loops `ERC-8021` Tag & `PayTo`** | `celo_b4429cac0fa0` · Agent `0x0a8A4A48Bc37E7b45534E7Fc567907fD3A2fcE15` · PayTo `0x8b6eCD7285Fcc6078445a8b5C31f9dcb78db7Ff9` | [erc8021.rs](./crates/alarina-core/src/erc8021.rs) · [agent.json](./web/public/agent.json) |
| **Mainnet Settlements & Refusals** | *Pending mainnet deploy* (Sepolia txs in [CLAIMS.md](./CLAIMS.md)) | `make judge-check` |

---

## Named User, Real Job & Why This Exists

- **Founding Merchant:** **NullBot** (`app.nullbot.io`) — a live Telegram & web automation bot for NFT minting, wallet tracking, and OpenSea tools with existing Nigerian & global users.
- **The Problem:** When digital products offer launch discounts, a single buyer spins up 20 wallets and drains stock in minutes. Meanwhile, recurring crypto subscriptions stall because standard wallets require manual signatures every cycle, while handing a bot raw keys risks draining the user's wallet.
- **The Real Job Alárìnà Completes:**
  1. **Zero-CELO Self-Verified Launch Checkout (50% Off):** A NullBot user connects MiniPay or any Celo wallet, proves human uniqueness once with the Self app (ZK NFC passport proof, zero PII stored), pays **`$0.50` USDC/USD₮** (`$0` CELO gas) for a **3-day NullBot Pro pass** (or **`$5.00` / `$12.50`** for 30-day Pro/Max — 50% off NullBot retail), and immediately receives a `NULL-*` code redeemed on `app.nullbot.io` or Telegram `/redeem`. A second wallet or second Self agent from the same person is blocked (`403 LAUNCH_ALREADY_CLAIMED`).
  2. **Standard & Altana Smart-Wallet Path (30% Off, No Passport) + Auto-Renew:** Users without a passport (and AI assistants via `/mcp`) get **30% off** NullBot retail (`$1.00` 3-day Pro, `$7.00` 30-day Pro, `$17.50` 30-day Max) with any Celo wallet — or connect an **Altana Passkey** wallet, grant a non-custodial session key (`calls: []`), and approve a bounded **Permit2** allowance so [renewals.rs](./crates/alarina-server/src/renewals.rs) automatically settles renewals until the cap is reached or **Revoke** is called on-chain.
- **User & Volume Accounting:** Revenue settles straight to NullBot's cold `PayTo` address. Team test transactions and independent outside-team buyer transactions will be reported separately once live on mainnet; **no team funds are sent to user wallets**.

---

## How Both Flows Work

```mermaid
flowchart LR
  U["Buyer"] --> M{"Choose Verified Path"}
  M -- "Default ($0 CELO)" --> W["MiniPay / Celo Wallet + Self QR"]
  W --> S1["EIP-3009 USDC/USDT + Self EIP-191 Headers"]
  M -- "Opt-in Auto-Renew / MCP" --> A["Altana Passkey + Self smartwallet"]
  A --> S2["grantSession(calls: []) + Permit2 Cap"]
  S1 --> G["Rust Self Gate: ownerOf(agentId) == payer & 1-per-nullifier"]
  S2 --> G
  G -- "Pass" --> T["Simulate eth_call -> Settle + ERC-8021 Tag -> Issue NULL-* Code"]
  G -- "Mismatch / Replay" --> R["HTTP 403 Blocked ($0 spent)"]
  S2 -. "Every 3 days (renewals.rs)" .-> T
  S2 -. "Revoke / Cap Exhausted" .-> H["Pre-broadcast eth_call reverts -> Daemon Halts"]
```

---

## Track Alignment & Code Map

| Track | Requirement | Exact Implementation |
|---|---|---|
| **Self Agent ID** | On-chain human proof + `ownerOf(agentId) == x402Payer` + 1-per-human dedup | [verified-payer/src/lib.rs#L96-L207](./crates/verified-payer/src/lib.rs#L96-L207) · [checkout.rs#L135-L163](./crates/alarina-core/src/checkout.rs#L135-L163) · [db.rs#L238-L250](./crates/alarina-core/src/db.rs#L238-L250) |
| **Altana Smart Wallets** | Non-custodial passkey session (`calls: []`), bounded Permit2 cap, autonomous renewals, 1-tx revoke stop | [useAltana.ts#L116-L158](./web/app/composables/useAltana.ts#L116-L158) · [x402.rs#L179-L240](./crates/alarina-core/src/x402.rs#L179-L240) · [renewals.rs](./crates/alarina-server/src/renewals.rs) |
| **Attribution & Safety** | ERC-8021 calldata suffix, `eth_call` simulation before broadcast, `pending` tx lock | [erc8021.rs](./crates/alarina-core/src/erc8021.rs) · [x402.rs#L564-L625](./crates/alarina-core/src/x402.rs#L564-L625) |
| **Storefront & MCP** | Nuxt 4 storefront UI + JSON-RPC 2.0 `/mcp` (`buy_plan`, `check_order`) | [web/](./web/) · [mcp.rs](./crates/alarina-server/src/mcp.rs) |

---

## Live Catalog (NullBot)

| Offer ID | Duration | NullBot Retail | Standard / Altana (30% off, no passport) | Self-Verified Launch (50% off, 1/human) | Status |
|---|---|---:|---:|---:|---|
| `nullbot-pro-3d` | 3 days | — | $1.00 | **$0.50** | **Available** |
| `nullbot-pro-30d` | 30 days | $10.00 | $7.00 | **$5.00** | **Available** |
| `nullbot-max-30d` | 30 days | $25.00 | $17.50 | **$12.50** | **Available** |
| `nullbot-elite-30d` | 30 days | $40.00 | $28.00 | $20.00 | Unavailable (greyed out) |
| `nullbot-prime-30d` | 30 days | $60.00 | $42.00 | $30.00 | Unavailable (greyed out) |

---

## Quickstart & Zero-Key Verification

### 1. Run Offline Tests & Build (No `.env` or Keys Required)
```bash
# Run all 13 Rust unit & SDK golden-vector parity tests offline
make test

# Build Rust workspace (server + CLI) and Nuxt 4 web UI
make build
make web-build
```

### 2. Run Locally (Backend + Web UI)
```bash
cp .env.example .env
# Seed launch voucher inventory (10x 3-day Pro, 3x 30-day Pro, 1x 30-day Max)
make seed

# Terminal 1: Rust API + MCP + background renewal worker (http://127.0.0.1:4020)
cargo run -p alarina-server

# Terminal 2: Nuxt 4 web UI (http://127.0.0.1:3000)
cd web && pnpm dev
```

### 3. Zero-Key Judge Probe (Against Local or Live Server)
```bash
cargo run -q -p alarina-cli -- judge-check --base-url http://127.0.0.1:4020
# Inspect ERC-8021 attribution tags on any Celo tx:
cargo run -q -p alarina-cli -- check-tx --tx 0x... --rpc https://forno.celo.org
```

---

## Honesty Boundary, Security & Gas Disclosure

1. **Solving Altana Issue #164 On-Chain:** Altana smart accounts enforce EIP-3009 spend caps inside the SDK rather than on-chain in `execute()`. Alárìnà sets `calls: []` on the session key and settles Altana sessions strictly via `approveTokenForPermit2` + `PermitWitnessTransferFrom` (B402 witness), so **Permit2 itself** reverts `TRANSFER_FROM_FAILED` once the approved cap is spent.
2. **Checked vs. Trusted:**
   - **Checked cryptographically / on-chain:** Raw-body Self EIP-191 signature (`@selfxyz/agent-sdk` golden parity), `isVerifiedAgent`, `isProofFresh`, `getProofProvider`, `ownerOf(agentId) == payer`, atomic 1-per-`humanNullifier` DB lock, Permit2 cap & revocation via pre-broadcast `eth_call` (`from: settler`), and ERC-8021 calldata suffixes.
   - **Trusted today:** Self's registration service generates the `smartwallet` key during the 30-minute export window; opt-in `/mcp` & auto-renew sessions store that capped `sessionSigner` AES-256-GCM encrypted in SQLite until revoked on-chain; NullBot code redemption runs on `app.nullbot.io`.
3. **Gas & Relayers Disclosure:** Regular wallet checkout gas is paid by Alárìnà's gas-only settler EOA (or Celo x402 facilitator) with ERC-8021 attribution; sponsored gas is never claimed as user volume. Altana account legs (`grantSession`, `revokeSession`, `approveTokenForPermit2`) are relayed by `relay.altana.network` (`register: false`); first-time passkey activation on Celo Mainnet requires ~9.43 CELO for KeyStore registration, funded by the user.
