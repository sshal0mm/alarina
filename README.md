# Alárìnà

**One human, one launch price. One dollar cap, enforced by Celo — not by trust.**

Crypto subscriptions have two opposite failure modes. When a real product drops a 50% launch discount, one person spins up twenty fresh wallets and drains the whole batch before normal customers wake up. When a power user wants an AI assistant or recurring worker to renew their subscription without signing every few days, handing over a raw private key means one bug or prompt injection can empty the wallet.

**Alárìnà** (*Yorùbá for the trusted go-between who introduces buyer and seller and stands behind the deal*) is the missing commerce layer on **Celo Mainnet (`42220`)**: a verified-human launch storefront and an autonomous **Permit2** renewal broker written from scratch in Rust + Nuxt 4 for the *Agents Open for Business* hackathon (code written from 20 Nov 2026).

Our founding merchant is **NullBot** ([`app.nullbot.io`](https://app.nullbot.io)), a live NFT-minting and wallet-automation product on Telegram and web with existing Nigerian and global users. Instead of letting sybil farmers drain launch codes or forcing every casual customer to scan a passport, Alárìnà splits the market cleanly:
- **Self-Verified Launch (50% off, `$0` CELO):** Connect MiniPay or any Celo wallet, scan your NFC passport once inside the Self app (zero PII leaves your phone), and buy a **3-day NullBot Pro pass for `$0.50`** or **30-day Pro / Max for `$5.00` / `$12.50`**. A second wallet or second Self agent from the same person hits `HTTP 403` before any money moves.
- **Standard & Altana Smart Wallets (30% off, no passport):** Buyers without a passport still save **30% off** NullBot retail (`$1.00` 3-day Pro, `$7.00` Pro, `$17.50` Max) using any wallet — or connect an **Altana Passkey** wallet, approve an on-chain **Permit2** cap, and let Alárìnà's background worker ([`renewals.rs`](./crates/alarina-server/src/renewals.rs)) or any `/mcp` assistant renew every cycle until the cap runs out or **Revoke** is called on-chain.

**It is live on Celo Mainnet now** at [`https://alarina.sshal0mm.dev`](https://alarina.sshal0mm.dev), registered on **ERC-8004** as agent [**`#10234`**](https://www.8004scan.io/agents/celo/10234) with Loops attribution code `celo_b4429cac0fa0`, backed by **14 seeded voucher codes** (`10×` 3-day Pro, `3×` 30-day Pro, `1×` 30-day Max) synced into NullBot's production PostgreSQL `voucher_codes` table for instant web or Telegram `/redeem` activation.

| In one line | |
|---|---|
| **What a buyer gets** | Instant redeemable `NULL-*` NullBot pass (`50% off` once per human with Self, or `30% off` with no passport), paying `$0` CELO on gasless wallets |
| **What a merchant gets** | Stablecoin revenue settled directly to a cold `PayTo` address (`0x8b6e...7Ff9`), zero multi-wallet discount leakage, and automatic 3-day renewals |
| **What enforces the rules** | Rust `SelfAgentVerifier` + `ownerOf(agentId) == payer` + atomic `humanNullifier` lock on launch passes; on-chain `Permit2` allowance + pre-broadcast `eth_call` on Altana sessions |
| **What is still trusted** | Alárìnà's server swaps the reserved `NULL-*` code on settlement and encrypts opt-in MCP session signers (capped by `calls: []` + Permit2) until revoked ([all of it](#what-is-still-trusted)) |

---

## Check it in five commands

No `.env` or private keys needed for any of these:

| Claim | Run | You see |
|---|---|---|
| Every cryptographic check matches `@selfxyz/agent-sdk`, `@altananetwork/sdk`, IthacaAccount ERC-1271, and atomic SQLite reservation offline | `make test` | `13 passed; 0 failed` (`8` in `alarina-core`, `5` in `alarina-verified-payer`) |
| The live Celo Mainnet deployment is up, serving catalog stock, and gating unpaid requests with HTTP `402` | `cargo run -q -p alarina-cli -- judge-check --base-url https://alarina.sshal0mm.dev` | `[OK]` on `/api/status`, `/api/catalog`, unpaid `402` challenge, and `/api/renewals` |
| Our ERC-8004 registration tx on Celo Mainnet carries the exact Loops ERC-8021 calldata tag | `cargo run -q -p alarina-cli -- check-tx --tx 0xa8d84678594e0d847344c4c7b40c92bfaa60aa49292e5ee42b7488e8ab613d35 --rpc https://forno.celo.org` | `erc8021 codes: Some(["celo_b4429cac0fa0"])` (`199 bytes`) |
| AI assistants can inspect live NullBot prices and remaining voucher stock directly over `/mcp` | `curl -s -X POST https://alarina.sshal0mm.dev/mcp -H "Content-Type: application/json" -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_plans","arguments":{}}}'` | Live JSON for `nullbot-pro-3d` (`$0.50`/`$1.00`, `10` left), `pro-30d` (`3`), `max-30d` (`1`) |
| The Nuxt 4 web storefront compiles cleanly from source | `make web-build` | `.output/server/index.mjs` built cleanly |

To connect from an AI assistant, add `https://alarina.sshal0mm.dev/mcp` as a custom MCP server in Claude, ChatGPT, or Grok and ask *"list the NullBot plans on Alárìnà"*.

**Tracks.** **Self Agent ID: Verified Agent Payments** (Primary — on-chain proof freshness, `ownerOf(agentId) == x402Payer`, raw-body EIP-191 parity, and 1-per-`humanNullifier` launch locking in [`verified-payer/src/lib.rs#L96-L207`](./crates/verified-payer/src/lib.rs#L96-L207), [`checkout.rs#L135-L163`](./crates/alarina-core/src/checkout.rs#L135-L163), and [`db.rs#L238-L250`](./crates/alarina-core/src/db.rs#L238-L250)) · **Altana Smart Agentic Wallets** (Secondary — non-custodial passkey sessions with `calls: []`, bounded Permit2 allowance, autonomous renewals, and 1-tx revoke stop in [`useAltana.ts#L116-L158`](./web/app/composables/useAltana.ts#L116-L158), [`x402.rs#L179-L240`](./crates/alarina-core/src/x402.rs#L179-L240), and [`renewals.rs`](./crates/alarina-server/src/renewals.rs)).

---

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/how-it-works-dark.svg">
    <img alt="Two verified checkout paths on Celo Mainnet: Self-verified buyers pay 50% off with $0 CELO gas and get blocked on duplicate nullifiers (HTTP 403); Standard and Altana buyers pay 30% off with no passport and optional capped Permit2 auto-renewals." src="docs/img/how-it-works-light.svg" width="900">
  </picture>
</p>

1. **Reserve before moving money.** Every checkout reserves an unused `NULL-*` code in SQLite (`status = 'reserved'`) before simulation or broadcast so two concurrent buyers can never race on the last voucher.
2. **Verify identity & simulate before gas.** Self launch headers are verified over the exact raw request bytes and checked against Celo's Self Registry (`isVerifiedAgent`, `isProofFresh`, `getProofProvider`, `ownerOf(agentId) == payer`). Then Rust runs `eth_call` (`from: settler`) on the settlement calldata. If any check fails, zero CELO and zero stablecoins move.
3. **Settle to cold `PayTo` with ERC-8021 attribution.** Valid transfers carry the ERC-8021 Schema-0 suffix (`celo_b4429cac0fa0`, [`erc8021.rs`](./crates/alarina-core/src/erc8021.rs)) and deliver USDC/USD₮ straight to NullBot's cold `PayTo` address. Uncertain RPC receipts record a `pending` state (`HTTP 202`) polled by [`renewals.rs`](./crates/alarina-server/src/renewals.rs) instead of dropping a paid buyer's code.
4. **Redeem immediately.** The revealed `NULL-*` code activates or extends the buyer's subscription in one step on [`app.nullbot.io`](https://app.nullbot.io) or directly in NullBot Telegram via `/redeem`.

### Live NullBot Catalog

| Offer ID | Duration | NullBot Retail | Standard / Altana (**30% off**, no passport) | Self-Verified Launch (**50% off**, 1 per human) | Seeded Stock |
|---|---|---:|---:|---:|---|
| `nullbot-pro-3d` | 3 days | — | `$1.00` | **`$0.50`** | **10** (live) |
| `nullbot-pro-30d` | 30 days | `$10.00` | `$7.00` | **`$5.00`** | **3** (live) |
| `nullbot-max-30d` | 30 days | `$25.00` | `$17.50` | **`$12.50`** | **1** (live) |
| `nullbot-elite-30d` | 30 days | `$40.00` | `$28.00` | `$20.00` | `0` (Unavailable) |
| `nullbot-prime-30d` | 30 days | `$60.00` | `$42.00` | `$30.00` | `0` (Unavailable) |

---

## A capped connector for your AI assistant (and solving Altana #164)

While building against `@altananetwork/sdk` on Celo, we hit a real protocol nuance documented in **Altana Issue #164**: standard EIP-3009 spend caps are checked in Altana's SDK layer rather than enforced inside the smart account's `execute()` when a delegated session key signs `USDC.transferWithAuthorization`.

Alárìnà enforces the spending cap **on-chain in Celo bytecode**:

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/permit2-cap-dark.svg">
    <img alt="Your Altana passkey grants a calls-empty session key and approves a dollar cap on Permit2. Your AI assistant calls /mcp, signs a B402 PermitWitnessTransferFrom wrapped in 98-byte ERC-1271, and Permit2 reverts once the allowance is spent or the session key is revoked." src="docs/img/permit2-cap-light.svg" width="900">
  </picture>
</p>

- **Zero arbitrary call authority:** [`useAltana.ts`](./web/app/composables/useAltana.ts#L116-L158) issues the session key with **`calls: []`**, so the session key can never invoke `USDC.transfer()`, `approve()`, or any external contract directly. On Celo Sepolia (`0x333b64a0...`), attempting `USDC.approve(PERMIT2, 1000 USDC)` with that session key reverted as expected.
- **Permit2 enforces the ceiling:** Your passkey signs one `approveTokenForPermit2` call setting the exact dollar budget (e.g. `$4.00`). Both `/mcp` purchases and [`renewals.rs`](./crates/alarina-server/src/renewals.rs) settle strictly through **B402 `PermitWitnessTransferFrom`** wrapped in IthacaAccount's 98-byte ERC-1271 envelope (`innerSig || keyHash || 0x00`), matching Altana's JS SDK bit-for-bit ([`tests/vectors/permit2-b402.json`](./tests/vectors/permit2-b402.json)).
- **One transaction stops everything:** Calling `revokeSession` on-chain or zeroing the Permit2 allowance causes the next pre-broadcast `eth_call` in [`x402.rs`](./crates/alarina-core/src/x402.rs#L564-L625) to revert immediately — halting the renewal daemon with zero gas wasted.

---

## Proof on Celo mainnet

| Artifact | Value / Status | Link |
|---|---|---|
| **Live Storefront, API & `/mcp`** | Up behind Cloudflare Tunnel (`42220`) | [`alarina.sshal0mm.dev`](https://alarina.sshal0mm.dev) · [`/api/status`](https://alarina.sshal0mm.dev/api/status) · [`/agent.json`](./web/public/agent.json) |
| **ERC-8004 Agent Identity** | **`#10234`** (block `84423879`, tagged `celo_b4429cac0fa0`) | [`8004scan #10234`](https://www.8004scan.io/agents/celo/10234) · [`0xa8d8...3d35`](https://celoscan.io/tx/0xa8d84678594e0d847344c4c7b40c92bfaa60aa49292e5ee42b7488e8ab613d35) |
| **Hot Agent Settler (gas-only)** | `0x0a8A4A48Bc37E7b45534E7Fc567907fD3A2fcE15` | [`Celoscan`](https://celoscan.io/address/0x0a8A4A48Bc37E7b45534E7Fc567907fD3A2fcE15) |
| **Cold Merchant `PayTo` Address** | `0x8b6eCD7285Fcc6078445a8b5C31f9dcb78db7Ff9` | [`Celoscan`](https://celoscan.io/address/0x8b6eCD7285Fcc6078445a8b5C31f9dcb78db7Ff9) |
| **Loops `ERC-8021` Tag** | `celo_b4429cac0fa0` | [`erc8021.rs`](./crates/alarina-core/src/erc8021.rs) |
| **Full Sepolia E2E & Refusal Proofs** | Live HTTP 402 settle, replay refusal, over-cap refusal, MCP buy, & `revokeSession` stop | [`CLAIMS.md`](./CLAIMS.md) |
| **Mainnet Self Agent ID & Live Orders** | Queued on deployed mainnet stack (public ledger at `/api/runs`) | [`/api/runs`](https://alarina.sshal0mm.dev/api/runs) |

---

## Run it yourself

```bash
# 1. Zero-key offline tests and release build
make test
make build && make web-build

# 2. Local backend + Nuxt dev UI
cp .env.example .env
make seed
cargo run -p alarina-server        # http://127.0.0.1:4020
cd web && pnpm dev                 # http://127.0.0.1:3000
```

Production runs cleanly in isolated containers via [`deploy/compose.yml`](./deploy/compose.yml) (`api`, `web`, single-origin Nginx `edge`, and `cloudflared`).

---

## What is still trusted

- **Voucher fulfillment:** Alárìnà's SQLite inventory holds pre-seeded `NULL-*` codes imported into NullBot PostgreSQL (`public.voucher_codes`) rather than minting voucher NFTs inside a custom Solidity contract. A server bug could fail to reveal a code even after an on-chain transfer; `GET /api/orders/{tx_hash}` lets buyers recover an issued code idempotently, and uncertain RPC receipts go through `pending` reconciliation before closing.
- **Opt-in connector storage:** Standard and Self direct-wallet checkouts never send any key to Alárìnà. Only buyers who explicitly enable `/mcp` or autonomous renewals on `/connect` delegate an already-capped (`calls: []`) `sessionSigner` key encrypted with AES-256-GCM at rest until revoked on-chain.
- **Gas & relayers disclosure:** Regular checkout gas is paid by Alárìnà's gas-only settler EOA (or Celo's hosted facilitator) with ERC-8021 attribution; sponsored gas is never counted as user volume. Altana passkey legs (`grantSession`, `revokeSession`, `approveTokenForPermit2`) are relayed via `relay.altana.network`; first-time KeyStore activation on Celo Mainnet costs `~9.43 CELO` paid by the wallet owner. Team test transactions and outside-team buyer transactions will always be itemized separately, with zero team funds sent to buyer wallets.
