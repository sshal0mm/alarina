<script setup lang="ts">
import { ChevronDown, List } from "lucide-vue-next";
import { ERROR_CATALOG } from "~/utils/errors";

useHead({ title: "Docs · Alárìnà" });
const { mcpUrl, appCodes, network, loadAll } = useAlarina();
onMounted(() => loadAll());

const toc = [
  { id: "overview", label: "Overview" },
  { id: "api", label: "HTTP API" },
  { id: "x402", label: "Paying over x402" },
  { id: "self", label: "Self request signing" },
  { id: "mcp", label: "MCP server" },
  { id: "errors", label: "Error codes" },
  { id: "threats", label: "Threat model" },
  { id: "trust", label: "Checked, and trusted" },
  { id: "gas", label: "Gas and relayers" },
  { id: "sellers", label: "For sellers" },
];
const current = ref("overview");
let io: IntersectionObserver | undefined;
onMounted(() => {
  io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) if (e.isIntersecting) current.value = e.target.id;
    },
    { rootMargin: "-20% 0px -70% 0px" },
  );
  for (const t of toc) {
    const el = document.getElementById(t.id);
    if (el) io.observe(el);
  }
});
onBeforeUnmount(() => io?.disconnect());

const challenge = `HTTP/1.1 402 Payment Required
{
  "x402Version": 2,
  "error": "payment required",
  "resource": { "url": "https://alarina.sshal0mm.dev/api/checkout/launch" },
  "accepts": [
    {
      "scheme": "exact",
      "network": "eip155:42220",
      "asset": "0xcebA9300f2b948710d2653dD7B07f33A8B32118C",
      "payTo": "<seller payTo address>",
      "amount": "6000000",
      "maxTimeoutSeconds": 300,
      "extra": {
        "name": "USDC", "version": "2",
        "assetTransferMethod": "permit2-exact",
        "spenderAddress": "<settler address>"
      }
    },
    { "...": "same offer on the eip3009 rail per token" }
  ]
}`;
const paid = `{
  "ok": true,
  "order": {
    "orderId": "…",
    "offerId": "nullbot-pro-30d",
    "tier": "launch",
    "status": "confirmed",
    "txHash": "0x…",
    "voucherCode": "NULL-PRO-30D-XXXXXXXX"
  }
}`;
const err = `{ "ok": false, "code": "LAUNCH_ALREADY_CLAIMED", "error": "…" }`;
const selfMsg = `message = keccak256(utf8(
  timestamp_ms + "POST" + "/api/checkout/launch" + keccak256(utf8(raw_body))
))
signature = personal_sign(message)   // EIP-191 over the 32 bytes

x-self-agent-address:   0x<agent address>
x-self-agent-signature: 0x<65-byte signature>
x-self-agent-timestamp: <unix ms>`;
const mcpCall = `curl -s -X POST <mcp address> -H "Content-Type: application/json" -d '{
  "jsonrpc": "2.0", "id": 1, "method": "tools/call",
  "params": {
    "name": "buy_plan",
    "arguments": {
      "sessionToken": "alr_…",
      "offerId": "nullbot-pro-30d",
      "recipientRef": "@yourhandle",
      "tier": "launch"
    }
  }
}'`;
const webhookSpec = `POST https://api.yoursite.com/alarina/issue
Headers:
  X-Alarina-Signature: hmac-sha256(body, shared_secret)

Body:
  { "orderId": "…", "offerId": "…", "recipientRef": "…", "txHash": "0x…" }

Response (200 OK):
  { "voucherCode": "NULL-PRO-30D-XXXXXXXX" }`;
</script>

<template>
  <div class="frame pb-16">
    <div class="docs-layout pt-8">
      <nav class="docs-sidebar hidden lg:block" aria-label="Docs">
        <p class="mb-2 block font-semibold text-paper">On this page</p>
        <a v-for="t in toc" :key="t.id" :href="`#${t.id}`" :aria-current="current === t.id ? 'true' : undefined">
          {{ t.label }}
        </a>
        <p class="mt-6 mb-2 block font-semibold text-paper">For agents</p>
        <a href="/llms.txt">llms.txt</a>
        <a href="/skill.md">skill.md</a>
      </nav>

      <article class="doc">
        <details class="surface group mb-6 rounded-[2px] px-4 py-3 lg:hidden [&_summary::-webkit-details-marker]:hidden">
          <summary class="flex list-none items-center justify-between gap-3 small-text font-semibold text-paper">
            <span class="inline-flex items-center gap-2">
              <List class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
              <span>On this page</span>
            </span>
            <ChevronDown class="size-4 text-muted transition-transform duration-150 group-open:rotate-180" :stroke-width="1.75" aria-hidden="true" />
          </summary>
          <nav aria-label="Mobile table of contents" class="mt-3 grid grid-cols-2 gap-x-4 gap-y-2 border-t border-[var(--rule)] pt-3 small-text">
            <a
              v-for="t in toc"
              :key="`m-${t.id}`"
              :href="`#${t.id}`"
              class="!no-underline"
              :class="current === t.id ? '!text-gold font-semibold' : '!text-muted hover:!text-paper'"
            >
              {{ t.label }}
            </a>
            <a href="/llms.txt" class="!text-gold">llms.txt</a>
            <a href="/skill.md" class="!text-gold">skill.md</a>
          </nav>
        </details>

        <h1 class="page-title mb-10 text-paper">Documentation</h1>

        <section id="overview">
          <h2>Overview</h2>
          <p>
            Alárìnà is a marketplace for subscriptions and digital services. Buyers settle in USDC or USDT on Celo and receive an instant redeemable code. People who verify once with Self unlock launch pricing, <strong>once per unique human per campaign</strong>.
          </p>
          <h3>Two ways to pay</h3>
          <ul>
            <li>
              <strong>Verified launch price</strong> (<code>POST /api/checkout/launch</code>): an Altana passkey smart wallet that owns a Self Agent ID (<code>smartwallet</code> mode). Payment rail: <code>permit2-exact</code>, capped by a Permit2 allowance equal to the price.
            </li>
            <li>
              <strong>Standard wallet price</strong> (<code>POST /api/checkout/standard</code>): any Celo wallet. Payment rail: <code>eip3009</code>. The buyer signs once and pays no gas.
            </li>
          </ul>
          <h3>Roles and standards</h3>
          <ul>
            <li><strong>Buyer</strong>: owns the passkey wallet and holds their passport locally in the Self app.</li>
            <li><strong>Buyer's agent</strong>: the Self-registered key, also registered as an Altana session key with a strict spend cap.</li>
            <li><strong>Seller</strong>: supplies codes (or an issuance webhook) redeemed on the seller's site.</li>
            <li><strong>Settler & identity</strong>: our settler simulates and submits Celo transactions with ERC-8021 attribution, alongside Celo <a href="https://docs.celo.org/build-on-celo/build-with-ai/8004" target="_blank" rel="noopener">ERC-8004</a> agent identity registration.</li>
          </ul>
          <p>Deployment network: <code>{{ network }}</code>. Attribution codes: <code>{{ appCodes.join(", ") }}</code>.</p>
        </section>

        <section id="api">
          <h2>HTTP API</h2>
          <h3><span class="doc-method">GET</span><code>/api/status</code></h3>
          <p>Network, chain ID, attribution codes, campaign ID, MCP address, and live stock per plan.</p>
          <h3><span class="doc-method">GET</span><code>/api/catalog</code></h3>
          <p>Every plan, with its <code>id</code>, <code>merchant</code>, <code>name</code>, <code>durationDays</code>, <code>standardPriceMicro</code> / <code>launchPriceMicro</code> (6 decimals), <code>highlights</code>, and <code>availableStock</code>.</p>
          <h3><span class="doc-method">GET</span><code>/api/runs</code></h3>
          <p>The last 50 confirmed orders. Voucher codes are redacted, and raw nullifiers are never exposed.</p>
          <h3><span class="doc-method">GET</span><code>/api/orders/{txHash}</code></h3>
          <p>One redacted order by settlement transaction hash. Returns <code>404</code> if unknown.</p>
          <h3><span class="doc-method">POST</span><code>/api/checkout/launch</code> · <code>/api/checkout/standard</code></h3>
          <p>Body: <code>{"offerId": "…", "recipientRef": "…"}</code>. Without payment headers, returns <code>402</code> with payment requirements. With <code>X-PAYMENT</code> (or <code>PAYMENT-SIGNATURE</code>), reserves, verifies, simulates, settles, and returns the order and code.</p>
          <pre><code>{{ paid }}</code></pre>
          <p>Errors use a consistent JSON envelope:</p>
          <pre><code>{{ err }}</code></pre>
          <h3><span class="doc-method">POST</span><code>/api/sessions</code></h3>
          <p>Opt-in only. Stores a buyer's bounded session key encrypted with AES-256-GCM so an MCP assistant can call <code>buy_plan</code>. Body: <code>{walletAddress, agentAddress, sessionPrivateKey, expiry}</code>. Returns <code>{sessionToken, mcpUrl}</code>. Revoking on Celo disables the token immediately.</p>
        </section>

        <section id="x402">
          <h2>Paying over x402</h2>
          <pre><code>{{ challenge }}</code></pre>
          <h3>Rails</h3>
          <ul>
            <li><code>permit2-exact</code>: buyer signs Permit2 <code>PermitWitnessTransferFrom</code> with B402 witness <code>Witness(address to,uint256 validAfter)</code>. Domain is <code>{name: "Permit2", chainId, verifyingContract}</code> with <strong>no version</strong>.</li>
            <li><code>eip3009</code>: <code>TransferWithAuthorization</code> directly on the token contract using its EIP-712 name and version from <code>extra</code>.</li>
          </ul>
          <h3>Verified checkout sequence</h3>
          <ol>
            <li>POST with no payment header and no Self headers to receive the <code>402</code> challenge.</li>
            <li>Sign the <code>permit2-exact</code> requirement with the Altana session key.</li>
            <li>Build fresh Self headers over the exact raw body, then send one request with <code>X-PAYMENT</code> plus the Self headers.</li>
          </ol>
          <div class="callout">
            <p>Do not wrap the launch route in a blind retry-on-402 helper. Reusing the first request's Self timestamp and signature fails the Self replay check.</p>
          </div>
          <h3>Pre-settlement checks</h3>
          <ol>
            <li>Reserve the code and launch claim inside one SQLite <code>BEGIN IMMEDIATE</code> transaction.</li>
            <li>Verify Self signature, freshness, provider, and <code>ownerOf(agentId) == payer</code>.</li>
            <li>Validate chain, rail, token, amount, spender, deadline, and witness <code>to == payTo</code>.</li>
            <li>Run <code>eth_call</code> on the settlement calldata from the settler address so Permit2 exercises ERC-1271 at zero gas.</li>
            <li>Broadcast with ERC-8021 suffix appended, confirm receipt, and deliver the code (or release reservation on revert).</li>
          </ol>
        </section>

        <section id="self">
          <h2>Self request signing</h2>
          <pre><code>{{ selfMsg }}</code></pre>
          <p>The server hashes raw request body bytes, accepts timestamps within 5 minutes, enforces a persisted replay cache, and checks Self's onchain registry: <code>isVerifiedAgent</code>, <code>getAgentId</code>, <code>isProofFresh</code>, <code>getHumanNullifier</code>, <code>getProofProvider == selfProofProvider()</code>, and <code>ownerOf</code>. Launch claims enforce <code>UNIQUE(nullifier, campaign_id)</code> across all plans.</p>
        </section>

        <section id="mcp">
          <h2>MCP server</h2>
          <p>Endpoint: <code>{{ mcpUrl }}</code>. Speaks JSON-RPC 2.0 over HTTP POST (<code>initialize</code>, <code>tools/list</code>, <code>tools/call</code>). Tools: <code>list_plans</code>, <code>get_setup_link</code>, <code>buy_plan</code> (pass <code>tier: "launch"</code> or <code>"standard"</code>, defaults to <code>"launch"</code>), and <code>check_order</code>.</p>
          <pre><code>{{ mcpCall }}</code></pre>
          <p>See <NuxtLink to="/connect">Connect</NuxtLink> for assistant guides, and <a href="/skill.md">skill.md</a> for agent rules.</p>
        </section>

        <section id="errors">
          <h2>Error codes</h2>
          <table class="doc-codes">
            <thead><tr><th>Code</th><th>HTTP</th><th>Meaning</th><th>What to do</th></tr></thead>
            <tbody>
              <tr v-for="e in ERROR_CATALOG" :key="e.code">
                <td><code>{{ e.code }}</code></td>
                <td>{{ e.httpStatus }}</td>
                <td>{{ e.plainMessage }}</td>
                <td>{{ e.nextAction }}</td>
              </tr>
              <tr>
                <td><code>402</code> + <code>error</code></td>
                <td>402</td>
                <td>Payment rejected before settlement (below price, wrong spender, expired, replayed, or simulation revert such as <code>TRANSFER_FROM_FAILED</code>).</td>
                <td>Sign a fresh payment within your spending limit.</td>
              </tr>
            </tbody>
          </table>
        </section>

        <section id="threats">
          <h2>Threat model</h2>
          <ul>
            <li><strong>Leaked session key:</strong> can only sign permits up to the Permit2 allowance and until revoked. Session call allowlist is empty, so it cannot raise its own cap.</li>
            <li><strong>Server breach:</strong> the settler holds gas only; revenue goes to a separate cold <code>payTo</code> address. Stored assistant keys are encrypted, capped by buyer allowance, and revocable onchain.</li>
            <li><strong>Replay:</strong> every <code>(payer, rail, nonce)</code> is persisted before broadcast, and spent nonces revert during pre-flight simulation.</li>
            <li><strong>Double launch claim:</strong> reserved under <code>UNIQUE(nullifier, campaign_id)</code> before funds move.</li>
            <li><strong>Out of stock:</strong> code is reserved prior to settlement so buyers are never charged for sold-out inventory.</li>
            <li><strong>Paid but no code:</strong> if an RPC timeout drops receipt confirmation after broadcast, keep your transaction link and contact <a href="https://x.com/sshal0mm" target="_blank" rel="noopener">@sshal0mm on X</a> for manual resolution.</li>
          </ul>
        </section>

        <section id="trust">
          <h2>Checked, and trusted</h2>
          <table>
            <thead><tr><th>Verified onchain</th><th>Trusted external components</th></tr></thead>
            <tbody>
              <tr><td>Settlement simulation from the settler</td><td>Self passport proof & registry</td></tr>
              <tr><td>Payment signature & rules</td><td>Altana smart-account contract & relay</td></tr>
              <tr><td><code>ownerOf(agentId) == payer</code></td><td>Canonical Permit2 contract</td></tr>
              <tr><td>Proof freshness & provider</td><td>Celo RPC endpoint</td></tr>
              <tr><td>One launch claim per nullifier</td><td>Seller honoring issued codes</td></tr>
            </tbody>
          </table>
        </section>

        <section id="gas">
          <h2>Gas and relayers</h2>
          <ul>
            <li><strong>Settlement gas</strong> is paid in CELO by Alárìnà's settler.</li>
            <li><strong>Buyer wallet actions</strong> (granting limits, approvals, revokes, withdrawals) run through Altana's relay, which takes gas in USDC or USDT from the buyer's wallet.</li>
            <li><strong>One-time activation:</strong> a new passkey wallet's first onchain action registers its admin key in Celo's KeyStore in CELO. Checkout shows whether your wallet is already activated before asking for funds.</li>
          </ul>
          <p>Sponsored settlement gas is disclosed here and is not counted as builder volume.</p>
          <div class="callout">
            <p><strong>Known SDK constraint:</strong> Altana's session spend limit is enforced in the SDK rather than inside the smart-account contract for offchain x402 signatures (Altana #164). Alárìnà adds a canonical Permit2 allowance as the hard onchain bound.</p>
          </div>
        </section>

        <section id="sellers">
          <h2>For sellers</h2>
          <p>
            A seller integration needs a catalog definition (plans, prices, durations), a pool of pre-seeded codes or an issuance webhook, and a redemption URL. Codes are reserved per checkout and released only after Celo settlement confirms. Platform fee during launch is 0%.
          </p>
          <pre><code>{{ webhookSpec }}</code></pre>
          <p><NuxtLink to="/sell">Apply to sell on Alárìnà</NuxtLink></p>
        </section>
      </article>
    </div>
  </div>
</template>
