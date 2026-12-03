<script setup lang="ts">
import {
  ArrowDown,
  ArrowRight,
  BadgePercent,
  Bot,
  Check,
  Copy,
  ExternalLink,
  FileText,
  Fingerprint,
  Lock,
  LockKeyhole,
  Plus,
  Shield,
  ShieldCheck,
  SlidersHorizontal,
  Store,
  UserCheck,
  Wallet,
  Wrench,
  Zap,
} from "lucide-vue-next";
import { SELLERS } from "~/data/sellers";

useHead({ title: "Alárìnà: Launch-price passes, bought by you or your agent" });

const {
  offers,
  orders,
  mcpUrl,
  apiBase,
  catalogError,
  catalogLoaded,
  loadAll,
} = useAlarina();

const benchMode = ref<"passkey" | "mcp">("passkey");
const benchTier = ref<"verified" | "standard">("verified");
const liveToolNames = ref<string[]>(["list_plans", "get_setup_link", "buy_plan", "check_order"]);
const mcpCopied = ref(false);

async function fetchLiveTools() {
  try {
    const res = await fetch(`${apiBase.value}/mcp`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list" }),
    });
    const data = await res.json();
    const names = (data?.result?.tools || []).map((t: any) => String(t.name)).filter(Boolean);
    if (names.length) liveToolNames.value = names;
  } catch {
    // fallback tool list already populated
  }
}

onMounted(async () => {
  await Promise.all([loadAll(), fetchLiveTools()]);
});

const featured = computed(() => offers.value[0] ?? null);
const latestOrder = computed(() => orders.value.find((o) => Boolean(o.txHash)) ?? null);
const foundingSeller = SELLERS[0]!;

function offerLabel(id: string) {
  return offers.value.find((o) => o.id === id)?.name.replace(/\s*\(.*\)\s*$/, "") ?? id;
}

function copyMcp() {
  navigator.clipboard?.writeText(mcpUrl.value);
  mcpCopied.value = true;
  setTimeout(() => (mcpCopied.value = false), 1600);
}

const parties = [
  {
    who: "You or your assistant",
    icon: UserCheck,
    title: "Verify once, set your own spending cap",
    body: "Scan your passport chip in the Self app to prove you're a real person and unlock your Altana passkey wallet. You set the exact USDC or USDT limit, and can turn it off anytime.",
  },
  {
    who: "Alárìnà",
    icon: Shield,
    title: "Hold your code and keep launch prices fair",
    body: "Every code is reserved before any money moves. Self blocks duplicate accounts so each person claims one launch discount per campaign, and every Celo receipt carries a public ERC-8021 tag.",
  },
  {
    who: "The seller",
    icon: Store,
    title: "Paid in digital dollars, codes delivered right away",
    body: "Sellers receive USDC or USDT on Celo right away with zero card fees or bot farming, and buyers get their redeemable code the second payment settles.",
  },
];

const toolLabels: Record<string, string> = {
  list_plans: "Browse passes & prices",
  get_setup_link: "Open wallet setup",
  buy_plan: "Pay & receive code",
  check_order: "Look up a receipt",
};

const faqs = [
  {
    q: "Wait, you want my passport?",
    short: "No. You keep it. We only learn you are one unique real person.",
    a: "The Self app reads your NFC passport chip on your own phone and sends a zero-knowledge yes/no proof. Your name, birthday, nationality, and passport number never reach Alárìnà. Rather not scan? Switch to Standard price and pay with any wallet.",
  },
  {
    q: "Why is the verified price so much cheaper?",
    short: "Because bots and duplicate accounts cannot drain it.",
    a: "Launch discounts normally get wiped out by duplicate accounts within hours. Here each real person can claim the Self-verified 50% off launch price once per seller campaign, while Standard and Altana smart-wallet buyers still get 30% off retail with no passport scan.",
  },
  {
    q: "What do I pay with?",
    short: "USDC or USDT on Celo.",
    a: "Prices stay fixed in US dollars with zero card conversions. Top up from an exchange, MiniPay, Valora, or any WalletConnect wallet on Celo.",
  },
  {
    q: "Why does a brand-new passkey wallet ask for a little CELO?",
    short: "A one-time setup fee to register your passkey on Celo, never to us.",
    a: "The very first transaction from a brand-new passkey wallet pays a one-time setup fee (~$0.60 in CELO) to register your passkey on Celo. Once activated, future sessions and withdrawals pay network fees in USDC or USDT.",
  },
  {
    q: "What if I pay and something goes wrong?",
    short: "Codes are reserved before payment settles.",
    a: "Codes are locked in for you before any money moves, so sold-out payments cannot slip through. If your browser drops right after payment, keep your transaction link and reach us on X (@sshal0mm) for instant help.",
  },
  {
    q: "Can Claude or ChatGPT actually buy plans for me?",
    short: "Yes, strictly inside the dollar cap you approve.",
    a: "Connect your assistant on the Connect page. It reads live passes over MCP and buys strictly up to the dollar cap you approve — and you can turn off access in one tap from Account.",
  },
];
</script>

<template>
  <div class="relative overflow-x-clip">
    <!-- Subtle architectural Adire arc watermark on top-right indigo vat -->
    <svg
      viewBox="0 0 640 640"
      aria-hidden="true"
      class="pointer-events-none absolute -top-24 -right-28 size-[540px] text-paper/[0.06]"
    >
      <circle cx="320" cy="320" r="280" fill="none" stroke="currentColor" stroke-width="1" stroke-dasharray="4 6" />
      <circle cx="320" cy="320" r="210" fill="none" stroke="currentColor" stroke-width="1" />
      <circle cx="320" cy="320" r="140" fill="none" stroke="currentColor" stroke-width="1" stroke-dasharray="2 5" />
      <path d="M40 320 H600 M320 40 V600" stroke="currentColor" stroke-width="0.8" stroke-opacity="0.6" />
    </svg>

    <!-- Hero: non-split monumental headline + 1 CTA + wide interactive Deal Bench -->
    <section class="frame relative pt-10 pb-16 md:pt-14 md:pb-24">
      <div class="mx-auto max-w-[980px] text-center">
        <h1 class="hero-display text-paper">
          Launch-price passes, bought by <span class="text-gold">you or your agent.</span>
        </h1>
        <p class="mx-auto mt-6 max-w-[56ch] body-text text-paper/90">
          Buy digital passes at launch prices — yourself or through your AI assistant. Verify you're a real person once with Self, set a strict dollar cap with Altana, and get your code the moment Celo settles.
        </p>
        <div class="mt-8 flex flex-col items-center gap-4">
          <a href="#plans" class="btn-primary min-w-[210px] gap-2">
            <span>Browse passes</span>
            <ArrowDown class="size-4" :stroke-width="2" aria-hidden="true" />
          </a>
          <p class="small-text flex flex-wrap items-center justify-center gap-2 text-muted">
            <span>Pay with</span>
            <CoinPair :size="18" />
          </p>
        </div>
      </div>

      <!-- Wide Interactive Deal Bench (above the fold) -->
      <div class="mt-12 md:mt-14">
        <div class="flex flex-wrap items-center justify-between gap-3 pb-4">
          <div class="segmented segmented-pair" role="tablist" aria-label="Checkout mode preview">
            <button
              type="button"
              role="tab"
              :aria-selected="benchMode === 'passkey'"
              :data-active="benchMode === 'passkey'"
              class="segmented-item inline-flex items-center justify-center gap-1 whitespace-nowrap px-2 text-[12px] sm:gap-1.5 sm:px-4 sm:text-[14px]"
              @click="benchMode = 'passkey'"
            >
              <Fingerprint class="size-3.5 shrink-0 sm:size-4" :stroke-width="1.75" aria-hidden="true" />
              <span>Buy with passkey</span>
            </button>
            <button
              type="button"
              role="tab"
              :aria-selected="benchMode === 'mcp'"
              :data-active="benchMode === 'mcp'"
              class="segmented-item inline-flex items-center justify-center gap-1 whitespace-nowrap px-2 text-[12px] sm:gap-1.5 sm:px-4 sm:text-[14px]"
              @click="benchMode = 'mcp'"
            >
              <Bot class="size-3.5 shrink-0 sm:size-4" :stroke-width="1.75" aria-hidden="true" />
              <span>AI agent (MCP)</span>
            </button>
          </div>

          <div v-if="benchMode === 'passkey'" class="segmented segmented-pair" role="group" aria-label="Price tier preview">
            <button
              type="button"
              :data-active="benchTier === 'verified'"
              class="segmented-item inline-flex items-center justify-center gap-1 whitespace-nowrap px-2 text-[12px] sm:gap-1.5 sm:px-4 sm:text-[14px]"
              @click="benchTier = 'verified'"
            >
              <ShieldCheck class="size-3.5 shrink-0 sm:size-4" :stroke-width="1.75" aria-hidden="true" />
              <span>Verified price</span>
            </button>
            <button
              type="button"
              :data-active="benchTier === 'standard'"
              class="segmented-item inline-flex items-center justify-center gap-1 whitespace-nowrap px-2 text-[12px] sm:gap-1.5 sm:px-4 sm:text-[14px]"
              @click="benchTier = 'standard'"
            >
              <Wallet class="size-3.5 shrink-0 sm:size-4" :stroke-width="1.75" aria-hidden="true" />
              <span>Standard wallet</span>
            </button>
          </div>
        </div>

        <!-- Mode A: Live Bearer Pass + How Every Deal Stays Safe -->
        <div v-if="benchMode === 'passkey'" class="surface grid gap-8 p-6 md:grid-cols-[300px_minmax(0,1fr)] lg:grid-cols-[360px_minmax(0,1fr)] md:p-8">
          <div v-if="featured">
            <PassCard :offer="featured" :tier-mode="benchTier" compact />
          </div>
          <div v-else class="flex min-h-[260px] items-center justify-center bg-vat-cloth/60 p-6">
            <span v-if="!catalogError" class="al-loader text-[40px]">Alárìnà</span>
            <p v-else class="small-text text-muted">{{ catalogError }}</p>
          </div>

          <div class="flex flex-col justify-between gap-6">
            <div>
              <h2 class="section-heading text-paper">How every deal stays safe</h2>
              <p class="mt-2 max-w-[54ch] body-text text-muted">
                Every purchase combines a one-person check, a strict spending limit, and instant dollar settlement — verifiable on Celo.
              </p>
            </div>

            <dl class="rows">
              <div class="grid gap-1 py-3.5 sm:grid-cols-[180px_minmax(0,1fr)] sm:gap-4">
                <dt class="small-text flex items-center gap-2 font-semibold text-gold">
                  <UserCheck class="size-4 shrink-0" :stroke-width="1.75" aria-hidden="true" />
                  <span>Human check</span>
                </dt>
                <dd class="small-text text-paper/90">
                  Self passport check — one launch discount per real person, with zero personal data saved (<span class="mono">Self Agent ID</span>).
                </dd>
              </div>
              <div class="grid gap-1 py-3.5 sm:grid-cols-[180px_minmax(0,1fr)] sm:gap-4">
                <dt class="small-text flex items-center gap-2 font-semibold text-gold">
                  <SlidersHorizontal class="size-4 shrink-0" :stroke-width="1.75" aria-hidden="true" />
                  <span>Spending cap</span>
                </dt>
                <dd class="small-text text-paper/90">
                  Altana passkey wallet — you pick the exact USDC or USDT limit and can cancel it anytime.
                </dd>
              </div>
              <div class="grid gap-1 py-3.5 sm:grid-cols-[180px_minmax(0,1fr)] sm:gap-4">
                <dt class="small-text flex items-center gap-2 font-semibold text-gold">
                  <Zap class="size-4 shrink-0" :stroke-width="1.75" aria-hidden="true" />
                  <span>Instant settlement</span>
                </dt>
                <dd class="small-text text-paper/90">
                  Paid in USDC or USDT on Celo with public proof on every receipt (<span class="mono">x402</span> + <span class="mono">ERC-8021</span>).
                </dd>
              </div>
            </dl>

            <div class="flex flex-wrap items-center justify-between gap-4 small-text">
              <NuxtLink to="/verify" class="inline-flex items-center gap-1.5 text-gold underline underline-offset-4 hover:text-paper">
                <span>Inspect live Celo proofs</span>
                <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
              </NuxtLink>
              <span class="inline-flex items-center gap-1.5 text-muted">
                <Lock class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
                <span>Your wallet stays on your device — only your passkey can unlock it</span>
              </span>
            </div>
          </div>
        </div>

        <!-- Mode B: AI Agent (MCP) Counterfoil -->
        <div v-else class="surface grid gap-8 p-6 md:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)] md:p-8">
          <div class="flex flex-col justify-between gap-6">
            <div>
              <h2 class="section-heading text-paper">Your assistant buys inside your cap</h2>
              <p class="mt-2 max-w-[54ch] body-text text-muted">
                Connect Claude, ChatGPT, or any compatible AI assistant. It can browse live passes, check stock, and buy for you — never above the dollar limit you set.
              </p>
            </div>

            <div class="surface-deep flex items-center justify-between gap-3 rounded-[2px] px-4 py-3">
              <span class="mono wrap-anywhere text-[14px] text-paper">{{ mcpUrl }}</span>
              <button
                type="button"
                class="inline-flex shrink-0 items-center gap-1.5 text-[14px] font-semibold text-gold transition-colors duration-150 hover:text-paper"
                @click="copyMcp"
              >
                <Check v-if="mcpCopied" class="size-4" :stroke-width="2" aria-hidden="true" />
                <Copy v-else class="size-4" :stroke-width="1.75" aria-hidden="true" />
                <span>{{ mcpCopied ? "Copied" : "Copy MCP" }}</span>
              </button>
            </div>

            <div class="flex flex-wrap items-center gap-5">
              <NuxtLink to="/connect" class="btn-primary gap-2">
                <span>Set up your assistant</span>
                <ArrowRight class="size-4" :stroke-width="2" aria-hidden="true" />
              </NuxtLink>
              <a href="/skill.md" class="inline-flex items-center gap-1.5 small-text text-gold underline underline-offset-4 hover:text-paper">
                <FileText class="size-4" :stroke-width="1.75" aria-hidden="true" />
                <span>Read skill.md</span>
              </a>
            </div>
          </div>

          <div class="flex flex-col justify-between gap-4 border-t border-[var(--rule)] pt-6 md:border-t-0 md:border-l md:pt-0 md:pl-8">
            <p class="small-text flex items-center gap-2 font-semibold text-gold">
              <Wrench class="size-4 shrink-0" :stroke-width="1.75" aria-hidden="true" />
              <span>What your assistant can do ({{ liveToolNames.length }} live MCP tools)</span>
            </p>
            <ul class="rows">
              <li v-for="t in liveToolNames" :key="t" class="flex items-center justify-between gap-3 py-2.5 small-text">
                <span class="mono text-paper">{{ t }}</span>
                <span class="text-muted">{{ toolLabels[t] || "Live MCP tool" }}</span>
              </li>
            </ul>
            <p class="small-text text-muted">
              Turn off access anytime from <NuxtLink to="/account" class="link">Account</NuxtLink> to reset both USDC and USDT limits to $0.
            </p>
          </div>
        </div>
      </div>
    </section>

    <!-- Live Passes Multi-Seller Exchange Shelf -->
    <section id="plans" class="frame scroll-mt-24 pt-12 pb-20">
      <div class="flex flex-wrap items-end justify-between gap-6 border-b border-[var(--rule)] pb-6">
        <div>
          <h2 class="page-title text-paper">Live passes</h2>
          <p class="mt-2 max-w-[52ch] body-text text-muted">
            Instant redeemable passes settled on Celo. One verified launch price per person per campaign.
          </p>
        </div>
        <div class="flex flex-wrap items-center gap-5 small-text">
          <NuxtLink
            :to="`/sellers/${foundingSeller.id}`"
            class="inline-flex items-center gap-2.5 rounded-[2px] border border-[var(--rule-strong)] bg-vat-raised px-3.5 py-2 text-paper transition-colors duration-150 hover:border-gold"
          >
            <span class="inline-flex h-5 w-8 items-center justify-center rounded-[2px] bg-black px-1">
              <img :src="foundingSeller.logo" :alt="foundingSeller.name" class="max-h-3.5 w-full object-contain" />
            </span>
            <span><strong>{{ foundingSeller.name }}</strong> · Founding seller ({{ offers.length }})</span>
          </NuxtLink>
          <NuxtLink to="/sell" class="inline-flex items-center gap-1 font-medium text-gold underline underline-offset-4 hover:text-paper">
            <span>List your product</span>
            <ArrowRight class="size-4" :stroke-width="1.75" aria-hidden="true" />
          </NuxtLink>
        </div>
      </div>

      <div v-if="offers.length" class="mt-10 grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
        <PassCard v-for="o in offers" :key="o.id" :offer="o" />
      </div>

      <div v-else-if="catalogError" class="surface mt-10 flex flex-col items-start gap-4 p-8">
        <p class="body-text font-semibold text-paper">Could not load live passes right now.</p>
        <p class="small-text text-muted">{{ catalogError }}</p>
        <button type="button" class="btn-primary btn-sm" @click="loadAll">Retry</button>
      </div>

      <div v-else-if="catalogLoaded" class="surface mt-10 p-8">
        <p class="body-text text-muted">No passes are active right now. Check back shortly.</p>
      </div>

      <div v-else class="mt-10 flex justify-center py-24">
        <span class="al-loader text-[56px]">Alárìnà</span>
      </div>
    </section>

    <!-- Three Parties + Live Onchain Proof -->
    <section id="how" class="frame scroll-mt-24 pt-12 pb-20">
      <div class="rule pt-12">
        <h2 class="page-title text-paper">Three parties, one simple deal</h2>
        <ol class="mt-10 grid gap-8 md:grid-cols-3">
          <li v-for="p in parties" :key="p.who" class="border-t border-[var(--rule-strong)] pt-6">
            <p class="small-text flex items-center gap-2 font-semibold text-gold">
              <component :is="p.icon" class="size-4 shrink-0" :stroke-width="1.75" aria-hidden="true" />
              <span>{{ p.who }}</span>
            </p>
            <h3 class="section-heading mt-3 text-paper">{{ p.title }}</h3>
            <p class="mt-3 body-text text-muted">{{ p.body }}</p>
          </li>
        </ol>

        <!-- Live Latest Settled Sale Proof -->
        <div v-if="latestOrder" class="surface mt-12 flex flex-wrap items-center justify-between gap-4 px-6 py-5">
          <div class="flex flex-wrap items-center gap-x-5 gap-y-2 small-text">
            <span class="font-semibold text-gold">Latest settled sale on Celo</span>
            <span class="text-paper font-medium">{{ offerLabel(latestOrder.offerId) }}</span>
            <span class="num text-muted">
              ${{ (Number(latestOrder.amountMicro) / 1e6).toFixed(2) }} · {{ latestOrder.tier === "launch" ? "Verified price" : "Standard" }}
            </span>
            <span v-if="latestOrder.selfAgentId" class="mono text-muted">Self #{{ latestOrder.selfAgentId }}</span>
          </div>
          <NuxtLink
            v-if="latestOrder.txHash"
            :to="`/verify?tx=${latestOrder.txHash}`"
            class="mono inline-flex items-center gap-1.5 small-text text-gold underline underline-offset-4 hover:text-paper"
          >
            <span>{{ latestOrder.txHash.slice(0, 10) }}…{{ latestOrder.txHash.slice(-6) }} · Verify proof</span>
            <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
          </NuxtLink>
        </div>
      </div>
    </section>

    <!-- Founding Seller & Open Marketplace Split -->
    <section class="frame pt-8 pb-20">
      <div class="grid gap-6 lg:grid-cols-[1.25fr_1fr]">
        <div class="surface flex flex-col justify-between gap-6 p-7 md:p-9">
          <div class="flex flex-wrap items-center gap-5">
            <div class="flex h-16 w-28 shrink-0 items-center justify-center rounded-[3px] bg-black p-2.5 ring-1 ring-gold/60">
              <img :src="foundingSeller.logo" :alt="`${foundingSeller.name} logo`" class="max-h-full w-full object-contain" />
            </div>
            <div>
              <p class="small-text font-semibold text-gold">Founding seller</p>
              <h2 class="section-heading mt-1 text-paper">{{ foundingSeller.name }}</h2>
            </div>
          </div>
          <p class="max-w-[54ch] body-text text-paper/90">
            {{ foundingSeller.description }}
          </p>
          <div class="flex flex-wrap items-center justify-between gap-4 border-t border-[var(--rule)] pt-5 small-text">
            <span class="num text-muted">{{ offers.length || foundingSeller.offerIds.length }} active passes · Redeem at app.nullbot.io</span>
            <NuxtLink :to="`/sellers/${foundingSeller.id}`" class="inline-flex items-center gap-1 font-semibold text-gold underline underline-offset-4 hover:text-paper">
              <span>View seller page</span>
              <ArrowRight class="size-4" :stroke-width="1.75" aria-hidden="true" />
            </NuxtLink>
          </div>
        </div>

        <div class="surface flex flex-col justify-between gap-6 p-7 md:p-9">
          <div>
            <p class="small-text font-semibold text-gold">For sellers</p>
            <h2 class="section-heading mt-2 text-paper">Run real launch discounts without bot farming</h2>
            <p class="mt-3 body-text text-muted">
              List subscriptions, bots, or APIs from anywhere in the world. Self keeps launch discounts fair (one per real person), Celo settles USDC or USDT straight to you, and AI assistants can buy via MCP.
            </p>
          </div>
          <div class="flex flex-wrap items-center justify-between gap-4 border-t border-[var(--rule)] pt-5">
            <span class="small-text inline-flex items-center gap-1.5 text-muted">
              <BadgePercent class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
              <span>0% platform fee during launch</span>
            </span>
            <NuxtLink to="/sell" class="btn-primary btn-sm gap-1.5">
              <span>Apply to sell</span>
              <ArrowRight class="size-4" :stroke-width="2" aria-hidden="true" />
            </NuxtLink>
          </div>
        </div>
      </div>
    </section>

    <!-- Privacy Guarantee + Hairline FAQ -->
    <section class="frame pt-8 pb-12">
      <div class="rule grid gap-12 pt-14 lg:grid-cols-[360px_minmax(0,1fr)] lg:gap-16">
        <div class="lg:sticky lg:top-28 lg:self-start">
          <div class="flex items-center gap-4">
            <p class="num font-display text-[96px] font-extrabold leading-none tracking-[-0.05em] text-gold">0</p>
            <LockKeyhole class="size-10 text-gold/80" :stroke-width="1.5" aria-hidden="true" />
          </div>
          <h2 class="section-heading mt-3 text-paper">Passport details we ever receive</h2>
          <p class="mt-4 body-text text-muted">
            Your passport stays on your phone inside the Self app. Alárìnà only receives an anonymous yes/no proof that you haven't claimed this launch offer before.
          </p>
        </div>

        <div class="rows">
          <details v-for="f in faqs" :key="f.q" class="group py-5 [&_summary::-webkit-details-marker]:hidden">
            <summary class="flex list-none items-start justify-between gap-6">
              <div>
                <h3 class="text-[19px] font-semibold text-paper transition-colors duration-150 group-hover:text-gold">
                  {{ f.q }}
                </h3>
                <p class="mt-1 small-text font-medium text-gold">{{ f.short }}</p>
              </div>
              <Plus class="size-5 shrink-0 text-muted transition-transform duration-200 group-open:rotate-45" :stroke-width="1.75" aria-hidden="true" />
            </summary>
            <p class="mt-4 max-w-[62ch] body-text text-paper/85">{{ f.a }}</p>
          </details>
        </div>
      </div>
    </section>
  </div>
</template>
