<script setup lang="ts">
import {
  ArrowRightLeft,
  CheckCircle2,
  ExternalLink,
  Search,
  ShieldAlert,
  Tag,
  XCircle,
  Zap,
} from "lucide-vue-next";
import { decodeErc8021 } from "~/utils/erc8021";

const route = useRoute();
const { apiBase, orders, appCodes, network, isTestnet, explorerTxUrl, explorerAddressUrl, loadAll } = useAlarina();
const { fetchTxAndTransfers } = useChain();

const SEPOLIA_PARITY_TX = "0xbd74dea9287480a0eff15a11d3d9b1e0a49133944070a7d8b1125d214c65d954";
const txInput = ref("");
const busy = ref(false);
const errNote = ref<string | null>(null);

const orderData = ref<any>(null);
const chainData = ref<any>(null);
const erc8021Codes = ref<string[] | null>(null);

// Live 402 probe
const probeBusy = ref(false);
const probeResult = ref<string | null>(null);

const recentSales = computed(() => orders.value.filter((o) => Boolean(o.txHash)).slice(0, 6));

async function verifyTx(overrideHash?: string) {
  const hash = (overrideHash ?? txInput.value).trim();
  if (overrideHash) txInput.value = hash;
  if (!hash) return;
  if (!hash.startsWith("0x") || hash.length !== 66) {
    errNote.value = "Enter a valid 66-character transaction hash starting with 0x.";
    return;
  }
  busy.value = true;
  errNote.value = null;
  orderData.value = null;
  chainData.value = null;
  erc8021Codes.value = null;
  try {
    const [ordRes, txInfo] = await Promise.all([
      fetch(`${apiBase.value}/api/orders/${encodeURIComponent(hash)}`).then((r) => r.json()).catch(() => null),
      fetchTxAndTransfers(hash as `0x${string}`),
    ]);
    orderData.value = ordRes?.order || null;
    chainData.value = txInfo;
    erc8021Codes.value = decodeErc8021(txInfo.input);
  } catch (e: any) {
    errNote.value = e?.message || "Could not read transaction from Celo RPC.";
  } finally {
    busy.value = false;
  }
}

async function probeLive402() {
  probeBusy.value = true;
  probeResult.value = null;
  try {
    const res = await fetch(`${apiBase.value}/api/checkout/launch`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ offerId: "nullbot-pro-30d", recipientRef: "@probe" }),
    });
    const body = await res.json().catch(() => null);
    probeResult.value = JSON.stringify({ httpStatus: res.status, ...body }, null, 2);
  } catch (e: any) {
    probeResult.value = JSON.stringify({ error: e?.message || "Probe failed" }, null, 2);
  } finally {
    probeBusy.value = false;
  }
}

onMounted(async () => {
  await loadAll();
  const qTx = typeof route.query.tx === "string" ? route.query.tx.trim() : "";
  const latestTx = recentSales.value[0]?.txHash || "";
  txInput.value = qTx || latestTx || (isTestnet.value ? SEPOLIA_PARITY_TX : "");
  if (txInput.value) {
    await verifyTx();
  }
});

const refusalChecks = [
  {
    title: "Second launch price for the same person",
    badge: "SQLite + Self nullifier",
    tried: "Two different agents backed by the same human nullifier request the launch price across different plans.",
    expected: "HTTP 403 LAUNCH_ALREADY_CLAIMED enforced by UNIQUE(nullifier, campaign_id) before settlement.",
    command: "cargo test -p alarina-core atomic_reserve",
    evidence: "db::tests::atomic_reserve_prevents_double_sale_and_enforces_single_launch_across_all_plans PASS",
  },
  {
    title: "Payment above the spending limit",
    badge: "Measured on Celo Sepolia",
    tried: "Attempt a second $10.00 purchase after a $10.00 Permit2 allowance is exhausted by tx 0xbd74dea9…d954.",
    expected: "Refused in Rust eth_call simulation (HTTP 402: execution reverted: TRANSFER_FROM_FAILED). Zero gas spent.",
    command: "npx tsx spike/07-rust-sepolia-parity.ts",
    evidence: "Settlement #1: 0xbd74dea9287480a0eff15a11d3d9b1e0a49133944070a7d8b1125d214c65d954 · #2 reverted in simulation",
  },
  {
    title: "Payer wallet does not own the Self agent",
    badge: "Verified in alarina-verified-payer",
    tried: "A Self-verified agent submits an X-PAYMENT whose payer differs from ownerOf(agentId).",
    expected: "HTTP 403 PAYER_NFT_MISMATCH rejected before settlement.",
    command: "cargo test -p alarina-verified-payer rejects_payer_nft_mismatch_403",
    evidence: "tests::rejects_payer_nft_mismatch_403 PASS",
  },
  {
    title: "Payment after revoke",
    badge: "Measured on Celo Sepolia",
    tried: "Call revokeSession on Celo Sepolia, then attempt a Permit2 x402 payment with the revoked key.",
    expected: "Refused immediately because Permit2 is removed as an ERC-1271 signature checker for that key.",
    command: "npx tsx spike/03-sepolia-e2e.ts",
    evidence: "Revoke tx: 0x20354736475f4d3b48abcb3722908e44158f87bcbbd98697906b1ada8482b526",
  },
];

useHead({ title: "Verify a sale · Alárìnà" });
</script>

<template>
  <div class="frame pt-10 pb-16">
    <h1 class="page-title text-paper">
      Don't trust us, <span class="text-gold">check Celo</span>
    </h1>
    <p class="mt-4 max-w-[56ch] body-text text-muted">
      Check any completed sale directly on the Celo blockchain, verify its Alárìnà marketplace tag (ERC-8021), or test our live payment gate.
    </p>

    <!-- Network & Attribution Identity Bar -->
    <div class="surface mt-8 flex flex-wrap items-center justify-between gap-4 px-5 py-4 small-text">
      <div class="flex flex-wrap items-center gap-x-6 gap-y-2">
        <span><span class="text-muted">Network:</span> <strong class="text-paper">{{ network }}</strong></span>
        <span><span class="text-muted">ERC-8021 tags:</span> <strong class="mono text-gold">{{ appCodes.join(", ") }}</strong></span>
        <span><span class="text-muted">Identity standard:</span> <strong class="text-paper">ERC-8004 + Self Agent ID</strong></span>
      </div>
      <a href="https://docs.celo.org/build-on-celo/build-with-ai/8004" target="_blank" rel="noopener" class="inline-flex items-center gap-1 text-gold underline underline-offset-4 hover:text-paper">
        <span>ERC-8004 on Celo</span>
        <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
      </a>
    </div>

    <!-- Search form -->
    <form class="mt-8 grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto]" @submit.prevent="verifyTx()">
      <input
        v-model="txInput"
        class="field mono h-13 w-full px-4 text-[14.5px]"
        placeholder="Paste 0x… transaction hash on Celo"
        spellcheck="false"
        aria-label="Transaction hash"
      />
      <button type="submit" class="btn-primary h-13 gap-2 whitespace-nowrap px-6" :aria-busy="busy" :disabled="busy">
        <Search class="size-4 shrink-0" :stroke-width="2" aria-hidden="true" />
        <span>{{ busy ? "Reading Celo…" : "Verify tx" }}</span>
      </button>
    </form>

    <!-- Clickable Recent Onchain Sales Picker -->
    <div v-if="recentSales.length" class="mt-4 flex flex-wrap items-center gap-2 small-text">
      <span class="text-muted">Recent sales:</span>
      <button
        v-for="s in recentSales"
        :key="s.orderId"
        type="button"
        class="mono rounded-[2px] border border-[var(--rule-strong)] bg-vat-raised px-2.5 py-1 text-[13px] text-paper transition-colors duration-150 hover:border-gold hover:text-gold"
        @click="verifyTx(s.txHash!)"
      >
        {{ s.txHash!.slice(0, 8) }}…{{ s.txHash!.slice(-6) }} ({{ s.tier }})
      </button>
    </div>

    <ErrorNote v-if="errNote" class="mt-4" :message="errNote" />

    <!-- Decoded Chain & Order Result -->
    <section v-if="chainData" class="mt-10 grid gap-5 lg:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)]">
      <div class="surface min-w-0 p-7">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <h2 class="section-heading text-paper">Transaction</h2>
          <span
            class="inline-flex items-center gap-1.5 rounded-[2px] px-2.5 py-1 small-text font-semibold"
            :class="chainData.status === 'Confirmed' ? 'bg-gold text-[#0b0f26]' : 'border border-[var(--color-bad)] text-[var(--color-bad)]'"
          >
            <CheckCircle2 v-if="chainData.status === 'Confirmed'" class="size-3.5" :stroke-width="2" aria-hidden="true" />
            <XCircle v-else class="size-3.5" :stroke-width="2" aria-hidden="true" />
            <span>{{ chainData.status }}</span>
          </span>
        </div>
        <dl class="facts mt-4">
          <dt>Hash</dt><dd><HashLink :hash="chainData.txHash" :href="explorerTxUrl(chainData.txHash)" :head="12" :tail="10" /></dd>
          <dt>Sent by</dt><dd><HashLink :hash="chainData.from" :href="explorerAddressUrl(chainData.from)" /></dd>
          <dt>Contract</dt><dd><HashLink :hash="chainData.to" :href="explorerAddressUrl(chainData.to)" /></dd>
          <dt>Block</dt><dd class="num">{{ chainData.blockNumber ?? "Pending" }}</dd>
        </dl>

        <h3 class="mt-7 flex items-center gap-2 text-[16px] font-semibold text-paper">
          <ArrowRightLeft class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
          <span>Token transfers</span>
        </h3>
        <ul class="rows mt-3">
          <li v-for="(t, i) in chainData.transfers" :key="i" class="flex flex-wrap items-center gap-x-3 gap-y-1 py-3 small-text">
            <span class="num font-semibold text-gold">{{ t.amountFormatted }}</span>
            <span class="text-muted">from</span><HashLink :hash="t.from" :href="explorerAddressUrl(t.from)" :head="6" :tail="4" />
            <span class="text-muted">to</span><HashLink :hash="t.to" :href="explorerAddressUrl(t.to)" :head="6" :tail="4" />
          </li>
          <li v-if="!chainData.transfers.length" class="py-3 small-text text-muted">No token transfers in this transaction.</li>
        </ul>
      </div>

      <div class="flex min-w-0 flex-col gap-5">
        <div class="rounded-[2px] p-7" :class="erc8021Codes ? 'cotton-sheet' : 'surface'">
          <h2 class="section-heading flex items-center gap-2" :class="erc8021Codes ? 'text-[var(--cotton-ink)]' : 'text-paper'">
            <Tag class="size-5" :class="erc8021Codes ? 'text-[var(--cotton-ink)]' : 'text-gold'" :stroke-width="1.75" aria-hidden="true" />
            <span>ERC-8021 attribution</span>
          </h2>
          <div v-if="erc8021Codes" class="mt-4 flex flex-wrap gap-2">
            <span v-for="c in erc8021Codes" :key="c" class="mono rounded-[2px] bg-[#0d122c] px-3 py-1.5 text-[15px] text-gold">
              {{ c }}
            </span>
          </div>
          <p v-else class="mt-3 body-text text-muted">No ERC-8021 attribution tag at the end of this transaction's calldata.</p>
          <p class="mt-4 small-text" :class="erc8021Codes ? 'text-[var(--cotton-muted)]' : 'text-muted'">
            Decoded locally in your browser from the calldata suffix.
          </p>
        </div>

        <div class="surface p-7">
          <h2 class="section-heading text-paper">Alárìnà order</h2>
          <dl v-if="orderData" class="facts mt-4">
            <dt>Pass</dt><dd>{{ orderData.offerId }}</dd>
            <dt>Price tier</dt><dd>{{ orderData.tier === "launch" ? "Verified launch" : "Standard" }}</dd>
            <dt>Rail</dt><dd class="mono">{{ orderData.rail }}</dd>
            <dt>Status</dt><dd>{{ orderData.status }}</dd>
            <dt v-if="orderData.selfAgentId">Self Agent ID</dt><dd v-if="orderData.selfAgentId" class="num">#{{ orderData.selfAgentId }}</dd>
          </dl>
          <p v-else class="mt-4 small-text text-muted">
            This server has no order record for that hash. The Celo RPC readout on the left still stands on its own.
          </p>
        </div>
      </div>
    </section>

    <!-- Live HTTP 402 Probe -->
    <section class="mt-16">
      <div class="rule pt-12">
        <div class="flex flex-wrap items-end justify-between gap-4">
          <div>
            <h2 class="section-heading flex items-center gap-2 text-paper">
              <Zap class="size-5 text-gold" :stroke-width="1.75" aria-hidden="true" />
              <span>Live x402 gate check</span>
            </h2>
            <p class="mt-2 max-w-[56ch] body-text text-muted">
              Send an unpaid request to <span class="mono">/api/checkout/launch</span> right now and inspect the real HTTP 402 payment challenge.
            </p>
          </div>
          <button type="button" class="btn-primary btn-sm gap-1.5" :aria-busy="probeBusy" :disabled="probeBusy" @click="probeLive402">
            <Zap class="size-3.5" :stroke-width="2" aria-hidden="true" />
            <span>{{ probeBusy ? "Probing…" : "Probe live HTTP 402" }}</span>
          </button>
        </div>
        <CodeBlock v-if="probeResult" class="mt-6" :code="probeResult" language="Live /api/checkout/launch response" />
      </div>
    </section>

    <!-- Refusal Checks -->
    <section class="mt-16">
      <div class="rule pt-12">
        <h2 class="section-heading flex items-center gap-2 text-paper">
          <ShieldAlert class="size-5 text-gold" :stroke-width="1.75" aria-hidden="true" />
          <span>What the system refuses</span>
        </h2>
        <p class="mt-2 max-w-[60ch] body-text text-muted">
          Four attack cases tested against the Rust verifier and Celo settlement path, with commands to reproduce each check.
        </p>
        <div class="mt-8 grid gap-5 md:grid-cols-2">
          <article v-for="c in refusalChecks" :key="c.title" class="surface flex min-w-0 flex-col gap-4 p-6">
            <div class="flex flex-wrap items-start justify-between gap-3">
              <h3 class="text-[20px] font-bold text-paper">{{ c.title }}</h3>
              <span class="rounded-[2px] border border-gold/40 px-2.5 py-0.5 small-text font-medium text-gold">
                {{ c.badge }}
              </span>
            </div>
            <dl class="flex flex-col gap-3 small-text">
              <div><dt class="font-semibold text-paper">Tried</dt><dd class="mt-0.5 text-muted">{{ c.tried }}</dd></div>
              <div><dt class="font-semibold text-paper">Result</dt><dd class="mt-0.5 text-paper/90">{{ c.expected }}</dd></div>
              <div><dt class="font-semibold text-paper">Evidence</dt><dd class="mono mt-0.5 break-all text-[13px] text-gold">{{ c.evidence }}</dd></div>
            </dl>
            <CodeBlock :code="c.command" language="Re-run" class="mt-auto" />
          </article>
        </div>
      </div>
    </section>
  </div>
</template>
