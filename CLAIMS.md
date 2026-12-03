# Measured Claims (`CLAIMS.md`)

Every claim below was measured directly on Celo Sepolia or Celo Mainnet during development. Zero projections.

## 1. Full Physical Celo Sepolia E2E Suite (`spike/08-full-sepolia-e2e.ts`, 27 Nov 2026)
- **Live HTTP `$10` Pro checkout (`POST /api/checkout/standard`, Permit2 Witness):**
  - Buyer: Altana Smart Wallet `0xac2F3c2A2B931B16ebd7BC7567b2272B98A7a2A2` (`calls: []`, Permit2 cap `$10.00`).
  - Settlement tx: `0xb5b08cbf8416b3674b16ba7a1e4b9c738a88be10d09df79e5cbce9ac20a459e8`
  - Issued dummy voucher: `NULL-PRO-30D-F6DA7A10`
- **Live Replay Attack Refused:** Re-submitting the exact `X-PAYMENT` header returned `HTTP 402: payment rejected: replayed authorization`.
- **Live Over-Cap Attack Refused Before Broadcast:** 2nd `$10` purchase against exhausted `$10` Permit2 cap failed closed in Rust `eth_call` simulation (`HTTP 402: execution reverted: TRANSFER_FROM_FAILED`, zero gas wasted).
- **Live Self Launch Gate Refused:** Unverified request to `/api/checkout/launch` returned `HTTP 401: SELF_HEADERS_REQUIRED`.
- **Live Real Buying MCP (`POST /mcp buy_plan` → On-Chain Settlement):**
  - Registered AES-256-GCM encrypted `sessionToken`, decrypted server-side, signed Permit2 Witness with IthacaAccount's 98-byte nested ERC-1271 envelope (`innerSig || keyHash || 0x00`), simulated, and settled on Celo Sepolia.
  - Settlement tx: `0x8d2120025be953444163577685734c7c40c68485e73e48cefd2a18fa82cabd14`
  - Issued dummy voucher: `NULL-PRO-30D-1AE140CE`
  - `alarina-cli check-tx` verified on-chain ERC-8021 calldata attribution: `Some(["lh_test_code", "alarina"])` (`682` bytes).
- **Live On-Chain Revoke → Post-Revoke MCP Refusal:**
  - `revokeSession` tx: `0x85bfe60c67561e3542d91633dfec9f146ce498454d22ab428eb857d4e4666160`
  - Subsequent `POST /mcp buy_plan` immediately refused in Rust `eth_call` simulation.
- **Public `/api/runs` Ledger:** Returned both confirmed on-chain orders with `voucherCode: null` (redacted).

## 2. Pure Rust `alarina-server` Earlier Celo Sepolia Parity Proof (27 Nov 2026)
- **Live settlement by Pure Rust `alarina-server` (`permit2-exact`, B402 Witness):**
  - Settlement tx: `0xbd74dea9287480a0eff15a11d3d9b1e0a49133944070a7d8b1125d214c65d954`
  - Issued voucher code: `NULL-PRO-30D-9FF2B448`
  - Verified on-chain ERC-8021 tag (decoded by Altana's `parseAttribution`): `["lh_test_code", "alarina"]`
- **Byte-for-byte Rust ↔ Altana JS SDK golden vector parity (`tests/vectors/permit2-b402.json` + IthacaAccount ERC-1271):** `witnessHash`, EIP-712 Permit2 Witness digest, `permitWitnessTransferFrom` ABI calldata, dual-dialect `X-PAYMENT` decode, ERC-8021 schema-0 tags, and 98-byte IthacaAccount ERC-1271 signature wrapping all pass `cargo test --workspace` (13/13).

## 3. Earlier Celo Sepolia Security Proofs (26–27 Nov 2026)
- **Leaked session key blocked from raising Permit2 cap:** `grantSession({ calls: [] })` (`0x333b64a0...`) rejected `USDC.approve(PERMIT2, 1000 USDC)` (`This session key is not allowed to make this call`).

## 4. Mainnet Read-Only Measurements & Live Registrations
- Canonical Permit2 (`0x000000000022D473030F116dDEE9F6B43aC78BA3`) is deployed on Celo mainnet.
- `quoteGrantSession(register: false, agentIdentity: false)` on a brand-new Celo mainnet passkey wallet quotes `9.432844 CELO` for first-time admin key registration.
- **ERC-8004 Identity Registered on Celo Mainnet (3 Dec 2026, block `84423879`):**
  - Registry: `0x8004A169FB4a3325136EB29fA0ceB6D2e539a432`
  - Agent ID: **`10234`** (owned by `0x0a8A4A48Bc37E7b45534E7Fc567907fD3A2fcE15`)
  - Registration tx: `0xa8d84678594e0d847344c4c7b40c92bfaa60aa49292e5ee42b7488e8ab613d35`
  - Verified on-chain ERC-8021 calldata attribution suffix: `["celo_b4429cac0fa0"]`
  - `tokenURI`: `https://raw.githubusercontent.com/sshal0mm/alarina/main/web/public/agent.json`
