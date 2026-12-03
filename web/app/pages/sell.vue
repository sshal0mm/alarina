<script setup lang="ts">
import {
  ArrowRight,
  BadgePercent,
  Bot,
  Coins,
  Plus,
  Search,
  ShieldCheck,
  Store,
  Trash2,
  UserCheck,
  Webhook,
  Zap,
} from "lucide-vue-next";

useHead({ title: "Sell on Alárìnà" });

const DRAFT_KEY = "alarina.seller.draft.v1";

const gets = [
  {
    icon: UserCheck,
    t: "Buyers who are real people",
    b: "Privacy-first NFC passport verification via Self (100+ supported countries) ensures one launch discount per real human across wallets and AI agents.",
  },
  {
    icon: Zap,
    t: "Dollars, settled in seconds",
    b: "Paid in USDC or USDT on Celo with 0% platform fee during launch. No chargebacks, no card rejections, and easy off-ramps via MiniPay or exchanges.",
  },
  {
    icon: Bot,
    t: "AI assistants that can buy",
    b: "Claude, ChatGPT, and any MCP client can discover and buy your plans automatically inside spending limits set by their users.",
  },
  {
    icon: ShieldCheck,
    t: "Public proof for every sale",
    b: "Every order carries an ERC-8021 marketplace tag and settles on Celo with a verifiable transaction link.",
  },
];

const review = [
  { t: "You apply", b: "Five minutes. Share what you sell, your plans, and how buyers redeem." },
  { t: "AI + human check", b: "We screen your site, socials, and plans for red flags, then a human reviews every application within 2 working days." },
  { t: "Test listing", b: "We list one plan on Celo Sepolia and run a test checkout together to verify code delivery." },
  { t: "Go live", b: "Your seller page and passes go live on Celo mainnet. Run launch campaigns whenever you choose." },
];

const categories = [
  { v: "software", l: "Software or apps" },
  { v: "bots-and-tools", l: "Bots and tools" },
  { v: "streaming", l: "Streaming or media" },
  { v: "education", l: "Courses or education" },
  { v: "utilities", l: "Utilities (power, data, airtime)" },
  { v: "gaming", l: "Gaming" },
  { v: "telecom", l: "Telecom" },
  { v: "other", l: "Something else" },
];

const form = reactive({
  business: { name: "", category: "", country: "", description: "", website: "", socials: "" },
  contact: { name: "", email: "", telegram: "" },
  plans: [{ name: "", priceUsd: "" as number | string, durationDays: 30 as number | string }],
  fulfilment: { method: "codes" as "codes" | "api", redemptionUrl: "", webhookUrl: "" },
  payout: { address: "" },
  launchDiscountPercent: 30,
  website_confirm: "",
  agree: false,
});

const busy = ref(false);
const errors = ref<string[]>([]);
const submittedId = ref<string | null>(null);

// Draft persistence in sessionStorage
onMounted(() => {
  if (!import.meta.client) return;
  try {
    const raw = sessionStorage.getItem(DRAFT_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (parsed?.business) Object.assign(form.business, parsed.business);
      if (parsed?.contact) Object.assign(form.contact, parsed.contact);
      if (Array.isArray(parsed?.plans) && parsed.plans.length) form.plans = parsed.plans;
      if (parsed?.fulfilment) Object.assign(form.fulfilment, parsed.fulfilment);
      if (parsed?.payout) Object.assign(form.payout, parsed.payout);
      if (typeof parsed?.launchDiscountPercent === "number") form.launchDiscountPercent = parsed.launchDiscountPercent;
    }
  } catch {
    // ignore
  }
});

watch(
  form,
  () => {
    if (!import.meta.client || submittedId.value) return;
    try {
      sessionStorage.setItem(DRAFT_KEY, JSON.stringify(form));
    } catch {
      // ignore
    }
  },
  { deep: true },
);

const previewPlan = computed(() => {
  const first = form.plans.find((p) => Number(p.priceUsd) > 0);
  if (!first) return null;
  const std = Number(first.priceUsd);
  const disc = std * (1 - form.launchDiscountPercent / 100);
  return {
    name: first.name.trim() || "Plan",
    standard: std.toFixed(2),
    launch: disc.toFixed(2),
  };
});

function addPlan() {
  if (form.plans.length < 8) form.plans.push({ name: "", priceUsd: "", durationDays: 30 });
}
function removePlan(i: number) {
  if (form.plans.length > 1) form.plans.splice(i, 1);
}

async function submit() {
  errors.value = [];
  if (!form.agree) {
    errors.value = ["Tick the box to confirm you are authorized to sell these plans."];
    return;
  }
  busy.value = true;
  try {
    // Only send plan rows the user actually started filling (plus row 0) so empty extra rows don't fail server validation
    const filteredPlans = form.plans.filter((p, idx) => idx === 0 || p.name.trim() || Number(p.priceUsd) > 0);
    const res = await fetch("/seller-applications", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        ...form,
        plans: filteredPlans.map((p) => ({
          name: p.name,
          priceUsd: Number(p.priceUsd),
          durationDays: Number(p.durationDays),
        })),
      }),
    });
    const data = await res.json();
    if (!res.ok || !data?.ok) {
      errors.value = data?.errors || ["We couldn't save your application. Check all required fields and try again."];
      return;
    }
    submittedId.value = data.id;
    lookupId.value = data.id;
    if (import.meta.client) sessionStorage.removeItem(DRAFT_KEY);
    nextTick(() => document.getElementById("apply")?.scrollIntoView({ behavior: "smooth" }));
  } catch {
    errors.value = ["We couldn't reach the server. Check your connection and try again."];
  } finally {
    busy.value = false;
  }
}

// Status lookup
const lookupId = ref("");
const lookup = ref<{ id: string; business: string; status: string; submittedAt: string } | null>(null);
const lookupErr = ref<string | null>(null);
const statusText: Record<string, string> = {
  submitted: "Received. Waiting for review.",
  in_review: "Under review now.",
  approved: "Approved. We'll reach out to set up your test listing.",
  rejected: "Not approved this time. Check your email for details.",
};
async function checkStatus() {
  lookupErr.value = null;
  lookup.value = null;
  const id = lookupId.value.trim().toUpperCase();
  if (!id) return;
  const res = await fetch(`/seller-applications/${encodeURIComponent(id)}`).catch(() => null);
  const data = await res?.json().catch(() => null);
  if (!res?.ok || !data?.ok) {
    lookupErr.value = "No application found with that reference.";
    return;
  }
  lookup.value = data;
}
</script>

<template>
  <div class="frame pt-10 pb-16">
    <!-- Hero -->
    <section class="grid gap-10 lg:grid-cols-[minmax(0,1fr)_320px] lg:items-end">
      <div>
        <h1 class="hero-display text-paper">
          Sell to real people, <span class="text-gold">get paid in dollars</span>
        </h1>
        <p class="mt-5 max-w-[52ch] body-text text-muted">
          Alárìnà lists subscriptions, bots, and digital services from anywhere in the world. You bring the product. We bring Self-verified buyers, AI agent demand, and instant USDC/USDT settlement on Celo.
        </p>
      </div>
      <div class="flex flex-col gap-3 sm:flex-row lg:flex-col">
        <a href="#apply" class="btn-primary w-full gap-1.5 sm:w-auto lg:w-full">
          <span>Apply to sell</span>
          <ArrowRight class="size-4" :stroke-width="2" aria-hidden="true" />
        </a>
        <a href="#status" class="btn-secondary w-full gap-1.5 sm:w-auto lg:w-full">
          <Search class="size-4" :stroke-width="1.75" aria-hidden="true" />
          <span>Check application status</span>
        </a>
      </div>
    </section>

    <!-- Transparent Fees & Payouts Bar -->
    <section class="surface mt-12 grid gap-6 p-6 sm:grid-cols-2 lg:grid-cols-4">
      <div>
        <p class="small-text flex items-center gap-1.5 font-semibold text-gold">
          <BadgePercent class="size-4" :stroke-width="1.75" aria-hidden="true" />
          <span>Platform fee</span>
        </p>
        <p class="mt-1 body-text font-semibold text-paper">0% during launch</p>
        <p class="mt-1 small-text text-muted">Keep 100% of every sale.</p>
      </div>
      <div>
        <p class="small-text flex items-center gap-1.5 font-semibold text-gold">
          <Coins class="size-4" :stroke-width="1.75" aria-hidden="true" />
          <span>Settlement</span>
        </p>
        <p class="mt-1 body-text font-semibold text-paper">USDC or USDT on Celo</p>
        <p class="mt-1 small-text text-muted">Settled straight to your address.</p>
      </div>
      <div>
        <p class="small-text flex items-center gap-1.5 font-semibold text-gold">
          <Store class="size-4" :stroke-width="1.75" aria-hidden="true" />
          <span>Live example</span>
        </p>
        <p class="mt-1 body-text font-semibold text-paper">
          <NuxtLink to="/sellers/nullbot" class="link inline-flex items-center gap-1 whitespace-nowrap">
            <span>NullBot (4 passes)</span>
            <ArrowRight class="size-4" :stroke-width="1.75" aria-hidden="true" />
          </NuxtLink>
        </p>
        <p class="mt-1 small-text text-muted">Our founding merchant.</p>
      </div>
      <div>
        <p class="small-text flex items-center gap-1.5 font-semibold text-gold">
          <Webhook class="size-4" :stroke-width="1.75" aria-hidden="true" />
          <span>Fulfillment</span>
        </p>
        <p class="mt-1 body-text font-semibold text-paper">Code pool or webhook</p>
        <p class="mt-1 small-text text-muted">
          <NuxtLink to="/docs#sellers" class="link inline-flex items-center gap-1 whitespace-nowrap">
            <span>Read integration spec</span>
            <ArrowRight class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
          </NuxtLink>
        </p>
      </div>
    </section>

    <!-- What you get -->
    <section class="pt-16">
      <h2 class="page-title text-paper">What you get</h2>
      <div class="mt-8 grid gap-5 md:grid-cols-2">
        <div v-for="g in gets" :key="g.t" class="surface p-7">
          <h3 class="section-heading flex items-center gap-2.5 text-paper">
            <component :is="g.icon" class="size-5 shrink-0 text-gold" :stroke-width="1.75" aria-hidden="true" />
            <span>{{ g.t }}</span>
          </h3>
          <p class="mt-3 body-text text-muted">{{ g.b }}</p>
        </div>
      </div>
    </section>

    <!-- Process -->
    <section class="pt-16">
      <div class="rule pt-12">
        <h2 class="page-title text-paper">From application to live</h2>
        <ol class="mt-10 grid gap-8 md:grid-cols-4 md:gap-6">
          <li v-for="(r, i) in review" :key="r.t" class="border-t border-[var(--rule-strong)] pt-5">
            <span class="num text-[32px] font-bold leading-none" :class="i === 1 ? 'text-gold' : 'text-paper'">{{ i + 1 }}</span>
            <h3 class="mt-3 text-[20px] font-bold text-paper">{{ r.t }}</h3>
            <p class="mt-2 small-text text-muted">{{ r.b }}</p>
          </li>
        </ol>
      </div>
    </section>

    <!-- Application Form -->
    <section id="apply" class="scroll-mt-24 pt-20">
      <div v-if="submittedId" class="print cotton-sheet rounded-[2px] p-8 sm:p-10">
        <p class="small-text font-semibold text-[var(--cotton-muted)]">Application received</p>
        <p class="mono mt-3 text-[clamp(30px,5vw,52px)] font-bold leading-none tracking-[-0.03em] text-[var(--cotton-ink)]">
          {{ submittedId }}
        </p>
        <p class="mt-4 max-w-[56ch] body-text text-[var(--cotton-ink)]">
          Keep this reference. We review applications within 2 working days and email you next steps. Your reference has been filled in below so you can check status anytime.
        </p>
        <CopyField class="mt-6 max-w-sm" :value="submittedId" />
      </div>

      <form v-else class="rule grid gap-12 pt-12 lg:grid-cols-[300px_minmax(0,1fr)]" novalidate @submit.prevent="submit">
        <div class="lg:sticky lg:top-24 lg:self-start">
          <h2 class="page-title text-paper">Apply to sell</h2>
          <p class="mt-4 body-text text-muted">
            Fields marked * are required. Drafts stay saved in this tab while you fill them in.
          </p>
        </div>

        <div class="flex flex-col gap-10">
          <!-- Business -->
          <fieldset class="flex flex-col gap-5">
            <legend class="section-heading mb-4 text-paper">Your business</legend>
            <div class="grid gap-5 sm:grid-cols-2">
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Business name *</span>
                <input v-model="form.business.name" class="field h-12 px-4 text-[16px]" maxlength="80" autocomplete="organization" />
              </label>
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Country *</span>
                <input v-model="form.business.country" class="field h-12 px-4 text-[16px]" maxlength="60" placeholder="e.g. Nigeria, Kenya, United Kingdom" autocomplete="country-name" />
              </label>
            </div>
            <label class="flex flex-col gap-2">
              <span class="small-text font-semibold text-paper">Category *</span>
              <select v-model="form.business.category" class="field h-12 px-4 text-[16px]">
                <option value="" disabled>Pick one</option>
                <option v-for="c in categories" :key="c.v" :value="c.v">{{ c.l }}</option>
              </select>
            </label>
            <label class="flex flex-col gap-2">
              <span class="small-text font-semibold text-paper">Describe what you sell * <span class="font-normal text-muted">(minimum 40 characters)</span></span>
              <textarea
                v-model="form.business.description"
                class="field min-h-32 p-4 text-[16px] leading-relaxed"
                maxlength="1200"
                placeholder="What buyers receive, who it serves, and how long you have been operating."
              />
              <span class="num small-text" :class="form.business.description.trim().length >= 40 ? 'text-[var(--color-ok)]' : 'text-muted'">
                {{ form.business.description.trim().length }} / 1200 (min 40)
              </span>
            </label>
            <div class="grid gap-5 sm:grid-cols-2">
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Website *</span>
                <input v-model="form.business.website" class="field h-12 px-4 text-[16px]" type="url" placeholder="https://" />
              </label>
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">X, Telegram, or Instagram</span>
                <input v-model="form.business.socials" class="field h-12 px-4 text-[16px]" placeholder="@yourbusiness" />
              </label>
            </div>
          </fieldset>

          <!-- Plans -->
          <fieldset class="flex flex-col gap-4 border-t border-[var(--rule)] pt-8">
            <legend class="section-heading mb-4 text-paper">Plans to list</legend>
            <div v-for="(p, i) in form.plans" :key="i" class="grid items-end gap-3 sm:grid-cols-[minmax(0,1fr)_130px_130px_auto]">
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Plan name *</span>
                <input v-model="p.name" class="field h-12 px-4 text-[16px]" placeholder="Pro" maxlength="60" />
              </label>
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Price (USD) *</span>
                <input v-model="p.priceUsd" class="field num h-12 px-4 text-[16px]" type="number" min="0.01" step="0.01" inputmode="decimal" />
              </label>
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Length (days) *</span>
                <input v-model="p.durationDays" class="field num h-12 px-4 text-[16px]" type="number" min="1" step="1" />
              </label>
              <button type="button" class="btn-secondary btn-sm h-12 gap-1.5" :disabled="form.plans.length === 1" :aria-label="`Remove plan ${i + 1}`" @click="removePlan(i)">
                <Trash2 class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
                <span>Remove</span>
              </button>
            </div>

            <button type="button" class="inline-flex items-center gap-1.5 self-start small-text font-semibold text-gold underline underline-offset-4 hover:text-paper" :disabled="form.plans.length >= 8" @click="addPlan">
              <Plus class="size-4" :stroke-width="2" aria-hidden="true" />
              <span>Add another plan</span>
            </button>

            <div class="surface mt-2 flex flex-col gap-3 p-5">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="small-text font-semibold text-paper">
                  Verified launch discount: <span class="num text-gold">{{ form.launchDiscountPercent }}%</span>
                  <span class="font-normal text-muted">(0% = no launch discount)</span>
                </span>
                <span v-if="previewPlan" class="num small-text text-gold">
                  {{ previewPlan.name }}: ${{ previewPlan.standard }} standard → ${{ previewPlan.launch }} verified
                </span>
              </div>
              <input v-model.number="form.launchDiscountPercent" type="range" min="0" max="80" step="5" class="accent-[#f2b035]" />
            </div>
          </fieldset>

          <!-- Fulfilment -->
          <fieldset class="flex flex-col gap-5 border-t border-[var(--rule)] pt-8">
            <legend class="section-heading mb-4 text-paper">How buyers receive codes</legend>
            <div class="grid gap-3 sm:grid-cols-2">
              <button
                type="button"
                class="choice-card flex flex-col gap-1.5 p-5 text-left"
                :data-active="form.fulfilment.method === 'codes'"
                @click="form.fulfilment.method = 'codes'"
              >
                <span class="text-[17px] font-semibold text-paper">Batch of codes</span>
                <span class="small-text text-muted">Upload redeemable codes. Alárìnà reserves and releases one per settled order.</span>
              </button>
              <button
                type="button"
                class="choice-card flex flex-col gap-1.5 p-5 text-left"
                :data-active="form.fulfilment.method === 'api'"
                @click="form.fulfilment.method = 'api'"
              >
                <span class="text-[17px] font-semibold text-paper">Your API webhook</span>
                <span class="small-text text-muted">Alárìnà calls your HTTPS endpoint after Celo settlement and returns your issued code.</span>
              </button>
            </div>

            <label v-if="form.fulfilment.method === 'api'" class="flex flex-col gap-2">
              <span class="small-text font-semibold text-paper">Fulfillment webhook URL (optional now)</span>
              <input v-model="form.fulfilment.webhookUrl" class="field h-12 px-4 text-[16px]" type="url" placeholder="https://api.yoursite.com/alarina/issue" />
            </label>

            <label class="flex flex-col gap-2">
              <span class="small-text font-semibold text-paper">Where buyers redeem</span>
              <input v-model="form.fulfilment.redemptionUrl" class="field h-12 px-4 text-[16px]" type="url" placeholder="https://yoursite.com/redeem" />
            </label>

            <label class="flex flex-col gap-2">
              <span class="small-text font-semibold text-paper">Payout address on Celo</span>
              <input v-model="form.payout.address" class="field mono h-12 px-4 text-[15px]" placeholder="0x…" maxlength="42" spellcheck="false" />
              <span class="small-text text-muted">Optional now. Where USDC and USDT settlements land.</span>
            </label>
          </fieldset>

          <!-- Contact -->
          <fieldset class="flex flex-col gap-5 border-t border-[var(--rule)] pt-8">
            <legend class="section-heading mb-4 text-paper">Contact</legend>
            <div class="grid gap-5 sm:grid-cols-3">
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Your name *</span>
                <input v-model="form.contact.name" class="field h-12 px-4 text-[16px]" autocomplete="name" />
              </label>
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Email *</span>
                <input v-model="form.contact.email" class="field h-12 px-4 text-[16px]" type="email" autocomplete="email" />
              </label>
              <label class="flex flex-col gap-2">
                <span class="small-text font-semibold text-paper">Telegram</span>
                <input v-model="form.contact.telegram" class="field h-12 px-4 text-[16px]" placeholder="@you" />
              </label>
            </div>
          </fieldset>

          <!-- Honeypot -->
          <input v-model="form.website_confirm" type="text" name="website_confirm" tabindex="-1" autocomplete="off" aria-hidden="true" class="absolute -left-[9999px] h-0 w-0 opacity-0" />

          <label class="flex cursor-pointer items-start gap-3 body-text">
            <input v-model="form.agree" type="checkbox" class="mt-1 size-5 accent-[#f2b035]" />
            <span>I run this business or am authorized to sell these plans, and confirm these details are accurate.</span>
          </label>

          <div class="flex flex-col gap-4">
            <ul v-if="errors.length" class="surface flex flex-col gap-2 border-[var(--color-bad)]/40 bg-[var(--color-bad)]/[0.06] p-4" role="alert">
              <li v-for="e in errors" :key="e" class="form-error">{{ e }}</li>
            </ul>
            <button type="submit" class="btn-primary sm:w-72" :aria-busy="busy" :disabled="busy">
              {{ busy ? "Submitting…" : "Submit application" }}
            </button>
          </div>
        </div>
      </form>
    </section>

    <!-- Status Lookup -->
    <section id="status" class="scroll-mt-24 pt-20">
      <div class="rule grid gap-8 pt-12 lg:grid-cols-[300px_minmax(0,1fr)]">
        <h2 class="section-heading text-paper">Check application status</h2>
        <div class="flex flex-col gap-4">
          <form class="grid gap-3 sm:grid-cols-[minmax(0,1fr)_180px]" @submit.prevent="checkStatus">
            <input v-model="lookupId" class="field mono h-13 px-4 text-[15px] uppercase" placeholder="SA-XXXXXXXXXX" spellcheck="false" aria-label="Application reference" />
            <button type="submit" class="btn-primary h-13">Check</button>
          </form>
          <p v-if="lookupErr" class="form-error">{{ lookupErr }}</p>
          <dl v-if="lookup" class="facts surface px-6 py-3">
            <dt>Business</dt><dd class="font-semibold">{{ lookup.business }}</dd>
            <dt>Submitted</dt><dd>{{ new Date(lookup.submittedAt).toLocaleDateString() }}</dd>
            <dt>Status</dt><dd class="font-semibold text-gold">{{ statusText[lookup.status] || lookup.status }}</dd>
          </dl>
        </div>
      </div>
    </section>
  </div>
</template>
