<script setup lang="ts">
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  Check,
  CheckCircle2,
  Copy,
  ExternalLink,
  Fingerprint,
  HelpCircle,
  Lock,
  QrCode,
  ShieldCheck,
  Wallet,
} from "lucide-vue-next";
import { formatUnits } from "viem";
import { getOfferPerks, getSeller } from "~/data/sellers";
import type { CheckoutReceipt } from "~/composables/useCheckout";

const route = useRoute();
const {
  offers,
  chainConfig,
  passkeyAddress,
  passkeyWallet,
  walletState,
  exportedAgentKey,
  selfAgentAddress,
  activeSession,
  catalogError,
  catalogLoaded,
  isTestnet,
  loadAll,
  explorerTxUrl,
  getReceiptForOffer,
} = useAlarina();
const { createPasskeyWallet, recoverPasskeyWallet, quoteActivationCelo, grantBoundedSession } = useAltana();
const { startSmartwalletScan, waitAndExportKey } = useSelf();
const { readBalances, readHumanSelfAgents } = useChain();
const { payVerifiedLaunch, payWithDirectWallet, enableAutoRenew } = useCheckout();
const walletKit = useWalletKit();

const offerId = computed(() => String(route.params.offerId || ""));
const offer = computed(() => offers.value.find((o) => o.id === offerId.value));
const seller = computed(() => (offer.value ? getSeller(offer.value.merchant.toLowerCase()) : undefined));
const offerPerks = computed(() => (offer.value ? getOfferPerks(offer.value.id) : undefined));

// Step 1 & Method
const recipientRef = ref("");
const recipientDone = ref(false);
const method = ref<"verified" | "wallet">("verified");
const verifiedRail = ref<"wallet" | "altana">("wallet");
const injectedAddress = ref<`0x${string}` | null>(null);
const autoRenewEnabled = ref(true);
const autoRenewScheduledId = ref<string | null>(null);

// Passkey + Self + Funding state
const walletBusy = ref(false);
const existingAgentCount = ref<number>(0);
const scanUrl = ref<string | null>(null);
const deepLink = ref<string | null>(null);
const scanInstructions = ref<string[]>([]);
const scanBusy = ref(false);
const scanDeadline = ref<number | null>(null);
const scanSecsLeft = ref<number>(0);
let countdownTimer: ReturnType<typeof setInterval> | null = null;

const celoNeededWei = ref<bigint | null>(null);
const celoNeededFormatted = ref<string>("…");
const walletActivated = ref<boolean | null>(null);
const quoteError = ref<string | null>(null);
const liveBalances = ref({ celo: 0n, usdc: 0n, usdt: 0n });
const showCeloHelp = ref(false);
let pollTimer: ReturnType<typeof setInterval> | null = null;
let pollingInFlight = false;

// Direct wallet balance preview
const directBalances = ref<{ celo: bigint; usdc: bigint; usdt: bigint } | null>(null);

// Checkout execution state
const payBusy = ref(false);
const payStage = ref<"idle" | "session" | "allowance" | "settle">("idle");
const workingText = ref<string | null>(null);
const errState = ref<{ message: string; action?: string; code?: string } | null>(null);
const receipt = ref<CheckoutReceipt | null>(null);
const codeCopied = ref(false);

const recipientValid = computed(() => {
  const s = recipientRef.value.trim();
  return s.length >= 2 && s.length <= 64 && !/\s/.test(s);
});

const scanDone = computed(() => Boolean(exportedAgentKey.value));

const selectedToken = computed<`0x${string}`>(() => {
  if (!offer.value) return chainConfig.value.usdc;
  const price = BigInt(offer.value.launchPriceMicro);
  if (liveBalances.value.usdc >= price) return chainConfig.value.usdc;
  if (liveBalances.value.usdt >= price) return chainConfig.value.usdt;
  return chainConfig.value.usdc;
});

const stableOk = computed(() => {
  if (!offer.value) return false;
  const price = BigInt(offer.value.launchPriceMicro);
  return liveBalances.value.usdc >= price || liveBalances.value.usdt >= price;
});

const hasEnoughFunds = computed(() => {
  if (!offer.value) return false;
  if (walletActivated.value === null && celoNeededWei.value === null) return false;
  const celoReq = walletActivated.value ? 0n : (celoNeededWei.value ?? 0n);
  return stableOk.value && liveBalances.value.celo >= celoReq;
});

function switchMethod(next: "verified" | "wallet") {
  method.value = next;
  errState.value = null;
  workingText.value = null;
}

async function refreshFundsAndQuote() {
  if (!passkeyAddress.value || !offer.value || pollingInFlight) return;
  pollingInFlight = true;
  try {
    liveBalances.value = await readBalances(passkeyAddress.value);
    const q = await quoteActivationCelo(selectedToken.value, BigInt(offer.value.launchPriceMicro), passkeyAddress.value);
    if (q) {
      walletActivated.value = q.activated;
      celoNeededWei.value = q.wei;
      celoNeededFormatted.value = q.formatted;
      quoteError.value = null;
    }
  } catch {
    quoteError.value = "Could not check activation fee right now.";
  } finally {
    pollingInFlight = false;
  }
}

function stopPolling() {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
}

function startPolling() {
  stopPolling();
  void refreshFundsAndQuote();
  pollTimer = setInterval(() => {
    if (typeof document !== "undefined" && document.hidden) return;
    if (hasEnoughFunds.value || receipt.value || method.value !== "verified") {
      stopPolling();
      return;
    }
    void refreshFundsAndQuote();
  }, 8000);
}

watch(
  [passkeyAddress, passkeyWallet, offer, method, verifiedRail, receipt, scanDone],
  ([addr, , off, m, vr, rec, verified]) => {
    if (addr && off && m === "verified" && vr === "altana" && !rec && verified && !hasEnoughFunds.value) {
      startPolling();
    } else {
      stopPolling();
    }
  },
  { immediate: true },
);

const connectedDirectAddress = computed<`0x${string}` | null>(
  () => (walletKit.address.value as `0x${string}` | null) || injectedAddress.value,
);

const activeVerifiedOwner = computed<`0x${string}` | null>(() =>
  verifiedRail.value === "wallet" ? connectedDirectAddress.value : passkeyAddress.value,
);

watch(activeVerifiedOwner, async (addr) => {
  if (!addr) {
    existingAgentCount.value = 0;
    return;
  }
  const info = await readHumanSelfAgents(addr);
  existingAgentCount.value = Number(info?.ownedCount || info?.agents?.length || 0);
}, { immediate: true });

watch(
  connectedDirectAddress,
  async (addr) => {
    if (!addr) {
      directBalances.value = null;
      return;
    }
    directBalances.value = await readBalances(addr);
  },
  { immediate: true },
);

onMounted(async () => {
  await loadAll();

  const saved = getReceiptForOffer(offerId.value);
  if (saved) {
    receipt.value = {
      voucherCode: saved.voucherCode,
      txHash: saved.txHash,
      orderId: saved.orderId,
      offerId: saved.offerId,
      tier: saved.tier,
    };
    recipientRef.value = saved.recipientRef;
    recipientDone.value = true;
    method.value = saved.tier === "standard" ? "wallet" : "verified";
  }

  const qRec = route.query.recipient;
  if (typeof qRec === "string" && qRec.trim()) {
    recipientRef.value = qRec.trim();
    if (recipientValid.value) recipientDone.value = true;
  }

  if (walletKit.enabled.value) {
    void walletKit.init();
  }
});

onBeforeUnmount(() => {
  stopPolling();
  if (countdownTimer) clearInterval(countdownTimer);
});

async function handleCreatePasskey() {
  walletBusy.value = true;
  errState.value = null;
  workingText.value = "Creating your passkey wallet…";
  try {
    await createPasskeyWallet();
    await refreshFundsAndQuote();
  } catch (e: any) {
    errState.value = { message: e?.message || "Could not create passkey wallet.", action: e?.action, code: e?.code || "PASSKEY_ERROR" };
  } finally {
    walletBusy.value = false;
    workingText.value = null;
  }
}

async function handleRecoverPasskey() {
  walletBusy.value = true;
  errState.value = null;
  workingText.value = "Signing in with your passkey…";
  try {
    await recoverPasskeyWallet();
    await refreshFundsAndQuote();
  } catch (e: any) {
    errState.value = { message: e?.message || "Could not unlock passkey wallet.", action: e?.action, code: e?.code || "PASSKEY_ERROR" };
  } finally {
    walletBusy.value = false;
    workingText.value = null;
  }
}

function startCountdown(ms: number) {
  if (countdownTimer) clearInterval(countdownTimer);
  scanDeadline.value = Date.now() + ms;
  scanSecsLeft.value = Math.max(0, Math.floor(ms / 1000));
  countdownTimer = setInterval(() => {
    if (!scanDeadline.value) return;
    const rem = Math.max(0, Math.floor((scanDeadline.value - Date.now()) / 1000));
    scanSecsLeft.value = rem;
    if (rem <= 0 && countdownTimer) {
      clearInterval(countdownTimer);
      countdownTimer = null;
    }
  }, 1000);
}

async function handleStartScan() {
  const ownerAddr = activeVerifiedOwner.value;
  if (!ownerAddr) return;
  scanBusy.value = true;
  errState.value = null;
  workingText.value = "Preparing Self passport scan…";
  try {
    const started = await startSmartwalletScan(ownerAddr);
    scanUrl.value = started.scanUrl || null;
    deepLink.value = started.deepLink || null;
    scanInstructions.value = started.humanInstructions;
    startCountdown(started.timeRemainingMs);
    workingText.value = "Waiting for your scan in the Self app…";
    await waitAndExportKey(started.session, ownerAddr);
    workingText.value = null;
    if (verifiedRail.value === "altana") void refreshFundsAndQuote();
  } catch (e: any) {
    if (countdownTimer) clearInterval(countdownTimer);
    if (e?.name === "ExpiredSessionError") {
      scanUrl.value = null;
      deepLink.value = null;
      errState.value = {
        message: "This Self QR link expired.",
        action: "Tap Generate fresh QR below to try again.",
        code: "EXPIRED",
      };
    } else {
      errState.value = { message: e?.message || "Verification failed.", code: "SELF_SCAN_ERROR" };
    }
    workingText.value = null;
  } finally {
    scanBusy.value = false;
  }
}

async function handleApproveAndPay() {
  if (!offer.value || !recipientValid.value || !exportedAgentKey.value) return;
  payBusy.value = true;
  errState.value = null;
  autoRenewScheduledId.value = null;
  try {
    const allowanceMicro = autoRenewEnabled.value
      ? BigInt(offer.value.launchPriceMicro) + BigInt(offer.value.standardPriceMicro) * 2n
      : BigInt(offer.value.launchPriceMicro);

    if (!activeSession.value) {
      workingText.value = "Step 1 of 3: Confirm passkey to create your bounded spending session…";
      await grantBoundedSession(
        exportedAgentKey.value,
        selectedToken.value,
        allowanceMicro,
        (stage) => {
          payStage.value = stage;
          workingText.value =
            stage === "session"
              ? "Step 1 of 3: Confirm passkey to authorize your session…"
              : `Step 2 of 3: Confirm passkey to cap Permit2 spending…`;
        },
      );
    }

    payStage.value = "settle";
    workingText.value = "Step 3 of 3: Settling payment on Celo and issuing your code…";
    receipt.value = await payVerifiedLaunch(offer.value, recipientRef.value, selectedToken.value);

    if (autoRenewEnabled.value && passkeyAddress.value && selfAgentAddress.value && activeSession.value?.expiry) {
      try {
        const ren = await enableAutoRenew({
          walletAddress: passkeyAddress.value,
          agentAddress: selfAgentAddress.value,
          sessionPrivateKey: exportedAgentKey.value,
          expiry: Number(activeSession.value.expiry),
          offerId: offer.value.id,
          recipientRef: recipientRef.value,
          intervalSecs: offer.value.durationDays * 86400,
          maxRenewals: 2,
        });
        autoRenewScheduledId.value = ren.schedule.id;
      } catch {
        // Initial purchase already succeeded; auto-renew registration is optional
      }
    }
    stopPolling();
  } catch (e: any) {
    errState.value = {
      message: e?.message || "Payment did not complete.",
      action: e?.action,
      code: e?.code,
    };
  } finally {
    payBusy.value = false;
    payStage.value = "idle";
    workingText.value = null;
  }
}

async function connectWallet() {
  errState.value = null;
  try {
    if (walletKit.enabled.value) {
      await walletKit.connect();
    } else {
      const eth = (window as any).ethereum;
      if (!eth) throw { code: "NO_WALLET", message: "No browser wallet found.", action: "Open in MiniPay, MetaMask, or Rabby." };
      const accounts = (await eth.request({ method: "eth_requestAccounts" })) as `0x${string}`[];
      if (accounts[0]) injectedAddress.value = accounts[0];
    }
  } catch (e: any) {
    if (e?.code !== "WALLET_CLOSED") {
      errState.value = { message: e?.message || "Could not connect wallet.", action: e?.action, code: e?.code };
    }
  }
}

async function handlePayDirectWallet(tier: "launch" | "standard" = "standard") {
  if (!offer.value || !recipientValid.value) return;
  payBusy.value = true;
  errState.value = null;
  workingText.value = "Waiting for your wallet signature…";
  try {
    receipt.value = await payWithDirectWallet(offer.value, recipientRef.value, {
      tier,
      selfAgentKey: tier === "launch" ? exportedAgentKey.value : null,
    });
  } catch (e: any) {
    errState.value = {
      message: e?.message || "Wallet payment did not complete.",
      action: e?.action,
      code: e?.code,
    };
  } finally {
    payBusy.value = false;
    workingText.value = null;
  }
}

function resetForAnotherPurchase() {
  receipt.value = null;
  errState.value = null;
}

useHead({ title: computed(() => (offer.value ? `Buy ${offer.value.name} · Alárìnà` : "Checkout · Alárìnà")) });

const shortName = computed(() => {
  if (!offer.value) return "";
  const prefix = new RegExp(`^${offer.value.merchant}\\s+`, "i");
  return offer.value.name.replace(prefix, "").replace(/\s*\(.*\)\s*$/, "");
});
const price = computed(() =>
  offer.value ? (method.value === "verified" ? offer.value.launchPriceUsd : offer.value.standardPriceUsd) : 0,
);
const savingPct = computed(() =>
  offer.value ? Math.round((1 - offer.value.launchPriceUsd / offer.value.standardPriceUsd) * 100) : 0,
);
const fmt = (v: bigint, d: number, p = 2) => Number(formatUnits(v, d)).toFixed(p);
const stableName = computed(() =>
  selectedToken.value.toLowerCase() === chainConfig.value.usdt.toLowerCase() ? "USDT" : "USDC",
);
const directHasBalance = computed(() => {
  if (!directBalances.value || !offer.value) return true;
  const p = BigInt(method.value === "verified" ? offer.value.launchPriceMicro : offer.value.standardPriceMicro);
  return directBalances.value.usdc >= p || directBalances.value.usdt >= p;
});
const countdownLabel = computed(() => {
  const m = Math.floor(scanSecsLeft.value / 60);
  const s = scanSecsLeft.value % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
});

function copyCode() {
  if (!receipt.value) return;
  navigator.clipboard?.writeText(receipt.value.voucherCode);
  codeCopied.value = true;
  setTimeout(() => (codeCopied.value = false), 1600);
}

type S = "todo" | "active" | "done" | "error";
const vSteps = computed<[S, S, S, S]>(() => {
  const walletOk = walletState.value === "unlocked";
  const selfOk = scanDone.value;
  const fundsOk = walletOk && selfOk && hasEnoughFunds.value;
  const paidOk = Boolean(receipt.value);
  const order = [walletOk, selfOk, fundsOk, paidOk];
  const firstOpen = order.findIndex((x) => !x);
  return order.map((ok, i): S => (ok ? "done" : i === firstOpen ? (errState.value ? "error" : "active") : "todo")) as [
    S,
    S,
    S,
    S,
  ];
});
</script>

<template>
  <div class="frame pt-6 pb-16">
    <NuxtLink to="/#plans" class="inline-flex items-center gap-1.5 small-text font-medium text-muted transition-colors duration-150 hover:text-paper">
      <ArrowLeft class="size-4" :stroke-width="1.75" aria-hidden="true" />
      <span>All live passes</span>
    </NuxtLink>

    <div v-if="!offer && catalogError" class="surface mt-8 flex flex-col items-start gap-4 p-8">
      <p class="body-text font-semibold text-paper">Could not load this pass.</p>
      <p class="small-text text-muted">{{ catalogError }}</p>
      <button type="button" class="btn-primary btn-sm" @click="loadAll">Retry</button>
    </div>

    <div v-else-if="!offer && catalogLoaded" class="surface mt-8 p-8">
      <h1 class="section-heading text-paper">Pass not found</h1>
      <p class="mt-2 body-text text-muted">
        This pass is not active right now. <NuxtLink to="/#plans" class="link">Browse live passes</NuxtLink>.
      </p>
    </div>

    <div v-else-if="!offer" class="flex justify-center py-32">
      <span class="al-loader text-[56px]">Alárìnà</span>
    </div>

    <div v-else-if="offer.available === false" class="surface mt-8 p-8">
      <h1 class="section-heading text-paper">{{ offer.name }} is unavailable</h1>
      <p class="mt-2 body-text text-muted">
        Only 3-day Pro, 30-day Pro, and 30-day Max passes are open for this launch.
        <NuxtLink to="/#plans" class="link">Browse live passes</NuxtLink>.
      </p>
    </div>

    <div v-else class="mt-6 grid gap-12 lg:grid-cols-[minmax(0,1fr)_360px] lg:gap-14">
      <!-- Left: Checkout Journey -->
      <div class="min-w-0">
        <div class="flex flex-wrap items-baseline justify-between gap-4">
          <div>
            <p class="small-text font-semibold text-gold">Checkout · Sold by {{ offer.merchant }}</p>
            <h1 class="page-title mt-1 text-paper">{{ shortName }}, {{ offer.durationDays }} days</h1>
          </div>
          <span v-if="isTestnet" class="rounded-[2px] border border-gold/40 px-2.5 py-1 text-[13px] text-gold">
            Celo Sepolia testnet
          </span>
        </div>

        <!-- Compact mobile summary pill (<1024px) -->
        <div class="surface mt-5 flex items-center justify-between gap-4 px-4 py-3 lg:hidden">
          <div class="small-text">
            <span class="font-semibold text-paper">{{ offer.merchant }} {{ shortName }}</span>
            <span class="text-muted"> · {{ offer.durationDays }} days</span>
          </div>
          <span class="num text-[18px] font-bold text-gold">${{ price }}</span>
        </div>

        <!-- Paid Warm Cotton Receipt Slip -->
        <div v-if="receipt" class="print cotton-sheet mt-8 rounded-[2px] p-7 sm:p-9">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <p class="small-text font-semibold text-[var(--cotton-muted)]">Your {{ offer.merchant }} code</p>
            <span class="inline-flex items-center gap-1.5 rounded-[2px] bg-[#0d122c] px-2.5 py-1 text-[13px] font-semibold text-gold">
              <CheckCircle2 class="size-3.5" :stroke-width="2" aria-hidden="true" />
              <span>Paid &amp; issued</span>
            </span>
          </div>

          <p class="mono mt-4 text-[clamp(24px,4.5vw,44px)] font-semibold leading-none tracking-[-0.03em] break-all text-[var(--cotton-ink)]">
            {{ receipt.voucherCode }}
          </p>

          <p class="mt-3 small-text font-medium text-[var(--cotton-muted)]">
            Copy and save this code before closing this tab. Public blockchain lookups hide gift codes for your privacy.
          </p>

          <dl class="facts facts-cotton mt-6">
            <dt>Pass</dt><dd class="font-medium">{{ offer.name }}</dd>
            <dt>Recipient</dt><dd class="mono">{{ recipientRef }}</dd>
            <dt>Paid</dt><dd class="num font-semibold">${{ price }} ({{ receipt.tier === "launch" ? "Verified price" : "Standard wallet" }})</dd>
            <dt>Order ID</dt><dd class="mono">{{ receipt.orderId }}</dd>
            <dt v-if="receipt.txHash">Transaction</dt>
            <dd v-if="receipt.txHash">
              <a :href="explorerTxUrl(receipt.txHash)" target="_blank" rel="noopener" class="mono inline-flex items-center gap-1 underline underline-offset-4">
                <span>{{ receipt.txHash.slice(0, 10) }}…{{ receipt.txHash.slice(-8) }}</span>
                <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
              </a>
            </dd>
          </dl>

          <div class="mt-7 grid gap-3 sm:grid-cols-3">
            <button type="button" class="btn-cotton-dark gap-2" @click="copyCode">
              <Check v-if="codeCopied" class="size-4" :stroke-width="2" aria-hidden="true" />
              <Copy v-else class="size-4" :stroke-width="1.75" aria-hidden="true" />
              <span>{{ codeCopied ? "Copied code" : "Copy code" }}</span>
            </button>
            <a v-if="seller" :href="seller.redeemUrl" target="_blank" rel="noopener" class="btn-cotton-dark gap-1.5">
              <span>Redeem on {{ offer.merchant }}</span>
              <ExternalLink class="size-4" :stroke-width="1.75" aria-hidden="true" />
            </a>
            <NuxtLink
              :to="`/verify?tx=${receipt.txHash}`"
              target="_blank"
              rel="noopener"
              class="inline-flex min-h-[44px] items-center justify-center gap-1.5 rounded-[2px] border border-[var(--cotton-ink)]/35 px-4 text-[14px] font-semibold text-[var(--cotton-ink)] transition-colors duration-150 hover:bg-[var(--cotton-ink)]/10"
            >
              <span>Verify on Celo</span>
              <ExternalLink class="size-4" :stroke-width="1.75" aria-hidden="true" />
            </NuxtLink>
          </div>

          <div class="mt-6 flex flex-wrap items-center justify-between gap-4 border-t border-[var(--cotton-ink)]/15 pt-4 small-text text-[var(--cotton-muted)]">
            <span v-if="activeSession">
              Your assistant spending limit is still active.
              <NuxtLink to="/account" target="_blank" rel="noopener" class="inline-flex items-center gap-1 font-semibold text-[var(--cotton-ink)] underline underline-offset-4">
                <span>Manage or turn off in Account</span>
                <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
              </NuxtLink>
            </span>
            <button type="button" class="underline underline-offset-4 hover:text-[var(--cotton-ink)]" @click="resetForAnotherPurchase">
              Buy another pass
            </button>
          </div>
        </div>

        <!-- Checkout Configuration + Route -->
        <template v-else>
          <!-- Compact Mode Selector -->
          <div class="mt-8 grid gap-3 sm:grid-cols-2">
            <button
              type="button"
              class="choice-card flex flex-col gap-1.5 p-5 text-left"
              :data-active="method === 'verified'"
              @click="switchMethod('verified')"
            >
              <div class="flex items-center justify-between gap-2">
                <span class="small-text inline-flex items-center gap-1.5 font-semibold text-gold">
                  <ShieldCheck class="size-4" :stroke-width="1.75" aria-hidden="true" />
                  <span>Self-verified launch (50% off)</span>
                </span>
                <span class="num rounded-[2px] bg-gold px-2 py-0.5 text-[13px] font-semibold text-[#0b0f26]">50% off retail</span>
              </div>
              <span class="num mt-1 text-[34px] font-bold leading-none text-paper">${{ offer.launchPriceUsd }}</span>
              <span class="mt-1 small-text text-muted">
                MiniPay / any Celo wallet ($0 CELO fee) + quick Self passport scan (1 per person). Optional Altana auto-renew.
              </span>
            </button>

            <button
              type="button"
              class="choice-card flex flex-col gap-1.5 p-5 text-left"
              :data-active="method === 'wallet'"
              @click="switchMethod('wallet')"
            >
              <div class="flex items-center justify-between gap-2">
                <span class="small-text inline-flex items-center gap-1.5 font-semibold text-paper">
                  <Wallet class="size-4" :stroke-width="1.75" aria-hidden="true" />
                  <span>Standard / Altana (30% off · no passport)</span>
                </span>
                <span class="num rounded-[2px] border border-gold/40 bg-gold/15 px-2 py-0.5 text-[12px] font-semibold text-gold">30% off retail</span>
              </div>
              <span class="num mt-1 text-[34px] font-bold leading-none text-paper">${{ offer.standardPriceUsd }}</span>
              <span class="mt-1 small-text text-muted">
                MetaMask, MiniPay, Rabby, Altana, or 500+ wallets on Celo. Sign once, no passport check.
              </span>
            </button>
          </div>

          <!-- Recipient Step -->
          <ol class="mt-8">
            <StepRow
              :n="1"
              title="Recipient account"
              :state="recipientDone ? 'done' : 'active'"
              :summary="recipientRef"
              :editable="recipientDone"
              @edit="recipientDone = false"
            >
              <label for="recipient" class="small-text text-paper/90">
                {{ seller?.recipientLabel || `Your ${offer.merchant} account handle or ID to attach to the receipt:` }}
              </label>
              <div class="flex flex-col gap-3 sm:flex-row">
                <input
                  id="recipient"
                  v-model="recipientRef"
                  class="field h-12 flex-1 px-4 text-[16px]"
                  maxlength="64"
                  :placeholder="seller?.recipientPlaceholder || '@yourhandle'"
                  @keyup.enter="recipientValid && (recipientDone = true)"
                />
                <button type="button" class="btn-primary gap-1.5 sm:w-40" :disabled="!recipientValid" @click="recipientDone = true">
                  <span>Continue</span>
                  <ArrowRight class="size-4" :stroke-width="2" aria-hidden="true" />
                </button>
              </div>
              <p v-if="recipientRef && !recipientValid" class="small-text text-[var(--color-bad)]">
                Enter 2–64 characters with no spaces.
              </p>
            </StepRow>

            <!-- PATH A: Verified Launch Flow (Default 0-CELO Wallet + Self, or Opt-in Altana Auto-Renew) -->
            <template v-if="method === 'verified'">
              <!-- Compact Verified Rail Selector -->
              <StepRow
                :n="2"
                :title="verifiedRail === 'wallet' ? 'Connect your Celo wallet ($0 CELO fee)' : 'Your Altana passkey wallet'"
                :state="recipientDone ? (verifiedRail === 'wallet' ? (connectedDirectAddress ? 'done' : 'active') : vSteps[0]) : 'todo'"
                :summary="activeVerifiedOwner ? `${activeVerifiedOwner.slice(0, 6)}…${activeVerifiedOwner.slice(-4)}` : null"
              >
                <div class="grid gap-2 sm:grid-cols-2">
                  <button
                    type="button"
                    class="choice-card px-4 py-3 text-left"
                    :data-active="verifiedRail === 'wallet'"
                    @click="verifiedRail = 'wallet'"
                  >
                    <p class="small-text font-semibold text-paper">MiniPay / Celo Wallet (Recommended)</p>
                    <p class="mt-0.5 text-[12px] text-muted">$0 CELO setup · gasless USDC/USDT</p>
                  </button>
                  <button
                    type="button"
                    class="choice-card px-4 py-3 text-left"
                    :data-active="verifiedRail === 'altana'"
                    @click="verifiedRail = 'altana'"
                  >
                    <p class="small-text font-semibold text-paper">Altana Passkey Auto-Renew</p>
                    <p class="mt-0.5 text-[12px] text-muted">Bounded Permit2 cap · autonomous agent renewals</p>
                  </button>
                </div>

                <template v-if="verifiedRail === 'wallet'">
                  <div class="surface mt-3 flex flex-wrap items-center justify-between gap-4 px-5 py-4">
                    <div class="min-w-0">
                      <p class="small-text font-medium text-muted">Connected Celo wallet (receives Self Agent NFT)</p>
                      <p v-if="connectedDirectAddress" class="mono mt-1 truncate text-[15px] text-paper">
                        {{ walletKit.walletName.value || "Wallet" }} · {{ connectedDirectAddress.slice(0, 6) }}…{{ connectedDirectAddress.slice(-4) }}
                      </p>
                      <p v-else class="mt-1 small-text text-paper">Not connected</p>
                      <p v-if="directBalances" class="num mt-1 small-text text-muted">
                        Celo balance: {{ fmt(directBalances.usdc, 6) }} USDC · {{ fmt(directBalances.usdt, 6) }} USDT
                      </p>
                    </div>
                    <button
                      v-if="connectedDirectAddress && walletKit.enabled.value"
                      type="button"
                      class="small-text font-semibold text-gold underline underline-offset-4 hover:text-paper"
                      @click="walletKit.openAccount()"
                    >
                      Switch wallet
                    </button>
                    <button v-else-if="!connectedDirectAddress" type="button" class="btn-primary btn-sm gap-1.5" @click="connectWallet">
                      <Wallet class="size-4" :stroke-width="1.75" aria-hidden="true" />
                      <span>Connect wallet</span>
                    </button>
                  </div>
                </template>

                <template v-else>
                  <template v-if="walletState === 'locked'">
                    <p class="mt-3 body-text text-paper/90">
                      Welcome back. Your device already saved passkey wallet
                      <span class="mono text-gold">{{ passkeyAddress?.slice(0, 6) }}…{{ passkeyAddress?.slice(-4) }}</span>.
                      Unlock it to keep your balance and verification.
                    </p>
                    <div class="flex flex-wrap gap-3">
                      <button type="button" class="btn-primary gap-2" :aria-busy="walletBusy" :disabled="walletBusy" @click="handleRecoverPasskey">
                        <Fingerprint class="size-4" :stroke-width="1.75" aria-hidden="true" />
                        <span>Sign in with passkey</span>
                      </button>
                      <button type="button" class="btn-secondary" :disabled="walletBusy" @click="handleCreatePasskey">
                        Create a new wallet instead
                      </button>
                    </div>
                  </template>
                  <template v-else>
                    <p class="mt-3 body-text text-paper/90">
                      Create a Face ID / Touch ID passkey wallet to grant bounded Permit2 auto-renewals &amp; AI agent access.
                    </p>
                    <div class="flex flex-wrap gap-3">
                      <button type="button" class="btn-primary gap-2" :aria-busy="walletBusy" :disabled="walletBusy" @click="handleCreatePasskey">
                        <Fingerprint class="size-4" :stroke-width="1.75" aria-hidden="true" />
                        <span>Create passkey wallet</span>
                      </button>
                      <button type="button" class="btn-secondary" :disabled="walletBusy" @click="handleRecoverPasskey">
                        I already have one
                      </button>
                    </div>
                  </template>

                  <WorkingNote v-if="vSteps[0] !== 'done' && workingText" :text="workingText" />
                  <ErrorNote v-if="vSteps[0] !== 'done' && errState" :message="errState.message" :action="errState.action" :code="errState.code" show-support />
                </template>
              </StepRow>

              <!-- Stage 3: Self Passport Verification (BEFORE Funding!) -->
              <StepRow
                :n="3"
                title="Prove you're one unique person"
                :state="recipientDone ? vSteps[1] : 'todo'"
                summary="Verified with Self"
              >
                <p class="body-text text-paper/90">
                  Uses an NFC e-passport and the free Self app. Your Self Agent NFT binds directly to your connected wallet so only you can claim the launch price.
                </p>

                <p v-if="existingAgentCount > 0" class="small-text rounded-[2px] border border-gold/40 bg-gold/[0.08] px-4 py-3 text-paper">
                  This wallet already has a verified Self ID ({{ existingAgentCount }}). Scan once to issue a fresh browser session key for this checkout (Self allows up to 10 per person).
                </p>

                <div class="flex flex-wrap gap-4 small-text">
                  <a href="https://apps.apple.com/app/self-zk-passport-identity/id6478563710" target="_blank" rel="noopener" class="inline-flex items-center gap-1 text-gold underline underline-offset-4 hover:text-paper">
                    <span>Self for iOS</span>
                    <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
                  </a>
                  <a href="https://play.google.com/store/apps/details?id=com.proofofpassportapp" target="_blank" rel="noopener" class="inline-flex items-center gap-1 text-gold underline underline-offset-4 hover:text-paper">
                    <span>Self for Android</span>
                    <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
                  </a>
                </div>

                <div v-if="scanUrl || deepLink" class="surface grid gap-6 p-5 sm:grid-cols-[auto_minmax(0,1fr)]">
                  <div v-if="scanUrl" class="flex flex-col items-center gap-2">
                    <img :src="scanUrl" alt="Scan with the Self app" width="168" height="168" class="bg-paper p-2.5" />
                    <span v-if="scanSecsLeft > 0" class="num small-text text-muted">Expires in {{ countdownLabel }}</span>
                  </div>
                  <div class="flex flex-col justify-between gap-4">
                    <ol class="list-decimal space-y-1.5 pl-5 small-text text-paper/90">
                      <li v-for="l in scanInstructions" :key="l">{{ l }}</li>
                    </ol>
                    <div class="flex flex-wrap gap-3">
                      <a v-if="deepLink" :href="deepLink" class="btn-primary btn-sm">Open Self app on this device</a>
                    </div>
                  </div>
                </div>

                <button
                  v-if="!scanUrl"
                  type="button"
                  class="btn-primary gap-2 sm:w-64"
                  :aria-busy="scanBusy"
                  :disabled="scanBusy || !activeVerifiedOwner"
                  @click="handleStartScan"
                >
                  <QrCode class="size-4" :stroke-width="1.75" aria-hidden="true" />
                  <span>{{ errState?.code === "EXPIRED" ? "Generate fresh QR" : "Start passport scan" }}</span>
                </button>

                <WorkingNote v-if="vSteps[1] !== 'done' && workingText" :text="workingText" />
                <ErrorNote v-if="vSteps[1] !== 'done' && errState" :message="errState.message" :action="errState.action" :code="errState.code" show-support />
              </StepRow>

              <!-- 0-CELO Wallet Launch Pay (when verifiedRail === 'wallet') -->
              <StepRow
                v-if="verifiedRail === 'wallet'"
                :n="4"
                title="Sign gasless verified checkout ($0 CELO)"
                :state="recipientDone && scanDone ? 'active' : 'todo'"
                last
              >
                <dl class="facts surface px-5 py-2">
                  <dt>{{ shortName }}, {{ offer.durationDays }} days</dt><dd class="num font-semibold">${{ offer.launchPriceUsd }} (Verified)</dd>
                  <dt>Accepted</dt><dd>USDC or USDT on Celo</dd>
                  <dt>Network fee</dt><dd>None ($0 CELO needed)</dd>
                </dl>

                <p v-if="connectedDirectAddress && !directHasBalance" class="rounded-[2px] border border-[var(--color-bad)]/40 bg-[var(--color-bad)]/[0.07] px-4 py-3 small-text text-paper">
                  This wallet holds less than ${{ offer.launchPriceUsd }} USDC or USDT on Celo. Top up on Celo before paying.
                </p>

                <button
                  type="button"
                  class="btn-primary w-full gap-2 sm:w-80"
                  :aria-busy="payBusy"
                  :disabled="payBusy || !connectedDirectAddress || !scanDone || !directHasBalance"
                  @click="handlePayDirectWallet('launch')"
                >
                  <ShieldCheck class="size-4" :stroke-width="2" aria-hidden="true" />
                  <span>Pay ${{ offer.launchPriceUsd }} (Verified, $0 gas)</span>
                </button>

                <WorkingNote v-if="scanDone && workingText" :text="workingText" />
                <ErrorNote v-if="scanDone && errState" :message="errState.message" :action="errState.action" :code="errState.code" show-support />
              </StepRow>

              <template v-else>
              <!-- Stage 4: Fund Passkey Wallet (Altana only) -->
              <StepRow
                :n="4"
                title="Add dollars to your passkey wallet on Celo"
                :state="recipientDone ? vSteps[2] : 'todo'"
                :summary="`${fmt(liveBalances.usdc, 6)} USDC · ${fmt(liveBalances.usdt, 6)} USDT`"
              >
                <div class="flex items-start gap-2.5 rounded-[2px] border border-gold/45 bg-gold/[0.08] px-4 py-3 small-text text-paper">
                  <AlertTriangle class="mt-0.5 size-4 shrink-0 text-gold" :stroke-width="1.75" aria-hidden="true" />
                  <span><strong>Send on Celo network ONLY.</strong> Funds sent on Ethereum, Base, or Arbitrum will not arrive here.</span>
                </div>

                <div class="grid gap-6 sm:grid-cols-[auto_minmax(0,1fr)]">
                  <QrCode v-if="passkeyAddress" :value="passkeyAddress" :size="150" />
                  <div class="flex min-w-0 flex-col gap-4">
                    <CopyField v-if="passkeyAddress" label="Your Celo wallet address" :value="passkeyAddress" />
                    <dl class="facts">
                      <dt>Pass price</dt><dd class="num font-semibold">${{ offer.launchPriceUsd }} in USDC or USDT</dd>
                      <dt>USDC balance</dt><dd class="num">{{ fmt(liveBalances.usdc, 6) }} USDC</dd>
                      <dt>USDT balance</dt><dd class="num">{{ fmt(liveBalances.usdt, 6) }} USDT</dd>
                      <dt>Setup fee</dt>
                      <dd class="num">
                        <template v-if="walletActivated === true">
                          <span class="text-[var(--color-ok)]">Already activated ($0 CELO needed)</span>
                        </template>
                        <template v-else-if="celoNeededWei !== null">
                          {{ celoNeededFormatted }} CELO (~$0.60) · you have {{ fmt(liveBalances.celo, 18) }}
                        </template>
                        <template v-else>Calculating…</template>
                      </dd>
                    </dl>
                  </div>
                </div>

                <div v-if="walletActivated === false" class="border-l-2 border-gold bg-vat-raised px-4 py-3 small-text text-paper/90">
                  <strong>Why a little CELO?</strong> Brand-new passkey wallets pay a one-time setup fee (~$0.60 in CELO) to activate on Celo. After your first transaction, future actions pay fees in USDC or USDT.
                  <button type="button" class="ml-1 inline-flex items-center gap-1 text-gold underline underline-offset-4" @click="showCeloHelp = !showCeloHelp">
                    <HelpCircle class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
                    <span>How do I get CELO?</span>
                  </button>
                  <p v-if="showCeloHelp" class="mt-2 text-muted">
                    Withdraw CELO on the Celo network from any exchange or wallet (such as MiniPay or OKX) to the address above. Send slightly above the amount shown.
                  </p>
                </div>

                <p v-if="quoteError" class="small-text text-[var(--color-bad)]">{{ quoteError }}</p>
                <p class="small-text text-muted">Checking Celo balances automatically every 8 seconds.</p>

                <WorkingNote v-if="vSteps[2] !== 'done' && workingText" :text="workingText" />
                <ErrorNote v-if="vSteps[2] !== 'done' && errState" :message="errState.message" :action="errState.action" :code="errState.code" show-support />
              </StepRow>

              <!-- Stage 5 (Numbered 5, 4th verified stage): One-click Approve & Pay -->
              <StepRow :n="5" title="Set spending limit and pay" :state="recipientDone ? vSteps[3] : 'todo'" last>
                <dl class="facts surface px-5 py-2">
                  <dt>{{ shortName }}, {{ offer.durationDays }} days</dt><dd class="num font-semibold">${{ offer.launchPriceUsd }}</dd>
                  <dt>Token</dt><dd>{{ stableName }} on Celo</dd>
                  <dt>Spending limit</dt><dd class="num">Exact ${{ offer.launchPriceUsd }} (cancel anytime)</dd>
                  <dt>Network fee</dt><dd>Covered by Alárìnà</dd>
                </dl>

                <p class="small-text text-muted">
                  <template v-if="activeSession">
                    Your spending session is ready. Tap below to pay on Celo and receive your code.
                  </template>
                  <template v-else>
                    Your device will ask for two quick passkey confirmations — first to enable checkout, then to lock your spending limit at exact ${{ offer.launchPriceUsd }} — and your code appears right away.
                  </template>
                </p>

                <div v-if="payBusy" class="surface flex flex-col gap-2 px-4 py-3 small-text">
                  <span :class="payStage === 'session' ? 'text-gold font-semibold' : 'text-paper/75'">1. Enable checkout session</span>
                  <span :class="payStage === 'allowance' ? 'text-gold font-semibold' : 'text-paper/75'">2. Lock exact ${{ offer.launchPriceUsd }} {{ stableName }} limit</span>
                  <span :class="payStage === 'settle' ? 'text-gold font-semibold' : 'text-paper/75'">3. Settle on Celo and issue code</span>
                </div>

                <label class="surface flex cursor-pointer items-start gap-3 px-4 py-3 small-text text-paper/90">
                  <input v-model="autoRenewEnabled" type="checkbox" class="mt-1 size-4 accent-[var(--color-gold)]" />
                  <span>
                    <strong class="text-paper">Enable autonomous renewals every {{ offer.durationDays }} days</strong>
                    <span class="block text-muted">Caps Permit2 allowance for up to 2 standard renewals and lets Alárìnà settle automatically until revoked.</span>
                  </span>
                </label>

                <button type="button" class="btn-primary w-full gap-2 sm:w-80" :aria-busy="payBusy" :disabled="payBusy" @click="handleApproveAndPay">
                  <Lock class="size-4" :stroke-width="2" aria-hidden="true" />
                  <span>{{ activeSession ? `Pay $${offer.launchPriceUsd} and get code` : `Approve & pay $${offer.launchPriceUsd}` }}</span>
                </button>

                <WorkingNote v-if="vSteps[3] !== 'done' && workingText" :text="workingText" />
                <ErrorNote v-if="vSteps[3] !== 'done' && errState" :message="errState.message" :action="errState.action" :code="errState.code" show-support />
              </StepRow>
              </template>
            </template>

            <!-- PATH B: Direct Wallet Flow -->
            <template v-else>
              <StepRow :n="2" title="Sign and pay with your wallet" :state="recipientDone ? 'active' : 'todo'" last>
                <dl class="facts surface px-5 py-2">
                  <dt>{{ shortName }}, {{ offer.durationDays }} days</dt><dd class="num font-semibold">${{ offer.standardPriceUsd }}</dd>
                  <dt>Accepted</dt><dd>USDC or USDT on Celo</dd>
                  <dt>Network fee</dt><dd>None for you</dd>
                </dl>

                <div v-if="walletKit.enabled.value" class="surface flex flex-wrap items-center justify-between gap-4 px-5 py-4">
                  <div class="min-w-0">
                    <p class="small-text font-medium text-muted">Connected wallet</p>
                    <p v-if="walletKit.address.value" class="mono mt-1 truncate text-[15px] text-paper">
                      {{ walletKit.walletName.value || "Wallet" }} · {{ walletKit.address.value.slice(0, 6) }}…{{ walletKit.address.value.slice(-4) }}
                    </p>
                    <p v-else class="mt-1 small-text text-paper">Not connected</p>
                    <p v-if="directBalances" class="num mt-1 small-text text-muted">
                      Celo balance: {{ fmt(directBalances.usdc, 6) }} USDC · {{ fmt(directBalances.usdt, 6) }} USDT
                    </p>
                  </div>
                  <button
                    v-if="walletKit.address.value"
                    type="button"
                    class="small-text font-semibold text-gold underline underline-offset-4 hover:text-paper"
                    @click="walletKit.openAccount()"
                  >
                    Switch wallet
                  </button>
                  <button v-else type="button" class="btn-primary btn-sm gap-1.5" @click="connectWallet">
                    <Wallet class="size-4" :stroke-width="1.75" aria-hidden="true" />
                    <span>Connect wallet</span>
                  </button>
                </div>

                <p v-if="walletKit.address.value && !directHasBalance" class="rounded-[2px] border border-[var(--color-bad)]/40 bg-[var(--color-bad)]/[0.07] px-4 py-3 small-text text-paper">
                  This wallet holds less than ${{ offer.standardPriceUsd }} USDC or USDT on Celo. Top up on Celo or switch wallets before paying.
                </p>

                <p class="small-text text-muted">
                  Your wallet will ask to switch to Celo, then sign one free payment approval (no gas fee for you). Nothing moves until you confirm.
                </p>

                <button
                  type="button"
                  class="btn-primary w-full gap-2 sm:w-80"
                  :aria-busy="payBusy"
                  :disabled="payBusy || (walletKit.enabled.value && !walletKit.address.value) || !directHasBalance"
                  @click="handlePayDirectWallet('standard')"
                >
                  <Wallet class="size-4" :stroke-width="2" aria-hidden="true" />
                  <span>Pay ${{ offer.standardPriceUsd }} with wallet</span>
                </button>

                <WorkingNote v-if="workingText" :text="workingText" />
                <ErrorNote v-if="errState" :message="errState.message" :action="errState.action" :code="errState.code" show-support />
              </StepRow>
            </template>
          </ol>
        </template>
      </div>

      <!-- Right: Bearer Pass Summary + Full NullBot Perks -->
      <aside class="flex flex-col gap-5 lg:sticky lg:top-24 lg:self-start">
        <PassCard :offer="offer" :interactive="false" :tier-mode="method === 'verified' ? 'verified' : 'standard'" compact>
          <template #footer>
            <dl class="facts facts-cotton">
              <dt>You pay</dt><dd class="num text-[17px] font-bold">${{ price }}</dd>
              <dt>Price tier</dt><dd>{{ method === "verified" ? "Verified launch" : "Standard wallet" }}</dd>
              <dt>Delivery</dt><dd>Instant code</dd>
              <dt>Redeem at</dt><dd>{{ seller?.redeemUrl.replace("https://", "") ?? offer.merchant }}</dd>
            </dl>
          </template>
        </PassCard>

        <div v-if="offerPerks" class="surface rounded-[2px] p-5">
          <div class="flex items-center justify-between gap-2">
            <h2 class="text-[15px] font-semibold text-paper">Included in this plan</h2>
            <a
              v-if="seller?.pricingUrl"
              :href="seller.pricingUrl"
              target="_blank"
              rel="noopener"
              class="inline-flex items-center gap-1 text-[13px] text-gold underline underline-offset-4 hover:text-paper"
            >
              <span>Compare plans</span>
              <ExternalLink class="size-3" :stroke-width="1.75" aria-hidden="true" />
            </a>
          </div>
          <ul class="mt-3.5 space-y-2 small-text text-paper/90">
            <li v-for="perk in offerPerks.fullPerks" :key="perk" class="flex items-start gap-2">
              <Check class="mt-0.5 size-4 shrink-0 text-gold" :stroke-width="2" aria-hidden="true" />
              <span>{{ perk }}</span>
            </li>
          </ul>
        </div>

        <p class="small-text text-muted">
          Your code is reserved before any money moves. Need help?
          <a href="https://x.com/sshal0mm" target="_blank" rel="noopener" class="inline-flex items-center gap-1 text-gold underline underline-offset-4 hover:text-paper">
            <span>Reach support on X</span>
            <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
          </a>
        </p>
      </aside>
    </div>
  </div>
</template>
