<script setup lang="ts">
import {
  ArrowLeftRight,
  Check,
  Coins,
  Copy,
  ExternalLink,
  Fingerprint,
  Fuel,
  Receipt,
  Send,
  ShieldCheck,
  ShieldOff,
  SlidersHorizontal,
  Ticket,
} from "lucide-vue-next";
import { formatUnits, isAddress, parseUnits } from "viem";

const {
  offers,
  orders,
  chainConfig,
  passkeyAddress,
  passkeyWallet,
  walletState,
  selfAgentAddress,
  receipts,
  loadAll,
  explorerTxUrl,
  forgetLocalWallet,
} = useAlarina();
const {
  recoverPasskeyWallet,
  revokeSpendingPermission,
  zeroAllSpendingLimits,
  setSpendingLimit,
  withdrawFunds,
} = useAltana();
const { readBalances, readAllowances, readSelfStatus, readWalletActivated, readHumanSelfAgents } = useChain();

const balances = ref({ celo: 0n, usdc: 0n, usdt: 0n });
const allowances = ref({ usdc: 0n, usdt: 0n });
const selfInfo = ref<{ registered: boolean; fresh: boolean; expiresAt: bigint } | null>(null);
const ownedAgentsCount = ref<number>(0);
const walletActivated = ref<boolean | null>(null);

const busy = ref(false);
const statusNote = ref<string | null>(null);
const errNote = ref<{ message: string; action?: string; code?: string } | null>(null);

// Spending cap editor
const capToken = ref<"usdc" | "usdt">("usdc");
const capPreset = ref<string>("10");
const capCustom = ref<string>("25");

// Withdraw panel
const showWithdraw = ref(false);
const withdrawAsset = ref<"usdc" | "usdt" | "celo">("usdc");
const withdrawTo = ref("");
const withdrawAmount = ref("");
const copiedOrderId = ref<string | null>(null);

const myOrders = computed(() =>
  passkeyAddress.value
    ? orders.value.filter((o) => o.payer.toLowerCase() === passkeyAddress.value!.toLowerCase())
    : [],
);

async function refreshAccount() {
  await loadAll();
  if (!passkeyAddress.value) return;
  const [b, a, act, humanInfo] = await Promise.all([
    readBalances(passkeyAddress.value),
    readAllowances(passkeyAddress.value),
    readWalletActivated(passkeyAddress.value),
    readHumanSelfAgents(passkeyAddress.value),
  ]);
  balances.value = b;
  allowances.value = a;
  walletActivated.value = act;
  ownedAgentsCount.value = Number(humanInfo?.ownedCount || humanInfo?.agents?.length || 0);
  if (selfAgentAddress.value) {
    selfInfo.value = await readSelfStatus(selfAgentAddress.value).catch(() => null);
  }
}

onMounted(() => refreshAccount());

async function ensureUnlocked(): Promise<boolean> {
  if (passkeyWallet.value) return true;
  statusNote.value = "Confirm passkey to unlock your wallet…";
  await recoverPasskeyWallet();
  await refreshAccount();
  return Boolean(passkeyWallet.value);
}

async function signIn() {
  busy.value = true;
  errNote.value = null;
  statusNote.value = "Signing in with your passkey…";
  try {
    await recoverPasskeyWallet();
    await refreshAccount();
    statusNote.value = "Wallet unlocked.";
  } catch (e: any) {
    errNote.value = { message: e?.message || "Passkey sign-in failed.", action: e?.action, code: e?.code || "PASSKEY_ERROR" };
    statusNote.value = null;
  } finally {
    busy.value = false;
  }
}

async function handleSetLimit() {
  const rawAmt = capPreset.value === "custom" ? Number(capCustom.value) : Number(capPreset.value);
  if (!Number.isFinite(rawAmt) || rawAmt <= 0 || rawAmt > 10000) {
    errNote.value = { message: "Enter a spending limit between $0.01 and $10,000.", code: "INVALID_AMOUNT" };
    return;
  }
  busy.value = true;
  errNote.value = null;
  try {
    await ensureUnlocked();
    const token = capToken.value === "usdt" ? chainConfig.value.usdt : chainConfig.value.usdc;
    const amountMicro = parseUnits(rawAmt.toFixed(2), 6);
    statusNote.value = `Setting ${capToken.value.toUpperCase()} spending cap to $${rawAmt.toFixed(2)} on Celo…`;
    await setSpendingLimit(token, amountMicro);
    await refreshAccount();
    statusNote.value = `Spending cap set to $${rawAmt.toFixed(2)} ${capToken.value.toUpperCase()}.`;
  } catch (e: any) {
    errNote.value = { message: e?.message || "Could not update spending limit.", action: e?.action, code: e?.code || "LIMIT_ERROR" };
    statusNote.value = null;
  } finally {
    busy.value = false;
  }
}

async function handleRevokeAll() {
  busy.value = true;
  errNote.value = null;
  try {
    await ensureUnlocked();
    if (allowances.value.usdc > 0n || allowances.value.usdt > 0n) {
      statusNote.value = "Clearing your USDC and USDT spending caps on Celo…";
      await zeroAllSpendingLimits(allowances.value);
    }
    try {
      statusNote.value = "Revoking session key on Celo…";
      await revokeSpendingPermission();
    } catch (revErr: any) {
      // If no local session key was stored, zeroing allowances already blocked spending
      if (!String(revErr?.message || "").includes("No active spending permission")) {
        throw revErr;
      }
    }
    await refreshAccount();
    statusNote.value = "All spending permissions revoked on Celo.";
  } catch (e: any) {
    errNote.value = { message: e?.message || "Could not revoke spending permission.", action: e?.action, code: e?.code || "REVOKE_ERROR" };
    statusNote.value = null;
  } finally {
    busy.value = false;
  }
}

function fillMaxWithdraw() {
  if (withdrawAsset.value === "celo") {
    withdrawAmount.value = formatUnits(balances.value.celo, 18);
  } else if (withdrawAsset.value === "usdt") {
    withdrawAmount.value = formatUnits(balances.value.usdt, 6);
  } else {
    withdrawAmount.value = formatUnits(balances.value.usdc, 6);
  }
}

async function handleWithdraw() {
  const to = withdrawTo.value.trim();
  if (!isAddress(to)) {
    errNote.value = { message: "Enter a valid 0x destination address.", code: "INVALID_ADDRESS" };
    return;
  }
  const decimals = withdrawAsset.value === "celo" ? 18 : 6;
  let amountRaw = 0n;
  try {
    amountRaw = parseUnits(withdrawAmount.value.trim(), decimals);
  } catch {
    amountRaw = 0n;
  }
  if (amountRaw <= 0n) {
    errNote.value = { message: "Enter an amount greater than 0.", code: "INVALID_AMOUNT" };
    return;
  }

  busy.value = true;
  errNote.value = null;
  try {
    await ensureUnlocked();
    statusNote.value = `Sending ${withdrawAmount.value} ${withdrawAsset.value.toUpperCase()} on Celo…`;
    await withdrawFunds({ asset: withdrawAsset.value, to: to as `0x${string}`, amountRaw });
    await refreshAccount();
    withdrawAmount.value = "";
    statusNote.value = "Transfer confirmed on Celo.";
  } catch (e: any) {
    errNote.value = { message: e?.message || "Withdrawal failed.", action: e?.action, code: e?.code || "WITHDRAW_ERROR" };
    statusNote.value = null;
  } finally {
    busy.value = false;
  }
}

function copySavedCode(orderId: string, code: string) {
  navigator.clipboard?.writeText(code);
  copiedOrderId.value = orderId;
  setTimeout(() => (copiedOrderId.value = null), 1600);
}

function formatExpiry(sec: bigint) {
  if (!sec) return "";
  return new Date(Number(sec) * 1000).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

useHead({ title: "Your account · Alárìnà" });
const usd = (v: bigint) => Number(formatUnits(v, 6)).toFixed(2);
const offerName = (id: string) => offers.value.find((o) => o.id === id)?.name.replace(/\s*\(.*\)/, "") ?? id;
const limitLeft = computed(() => usd(allowances.value.usdc + allowances.value.usdt));
const hasAnyAllowance = computed(() => allowances.value.usdc > 0n || allowances.value.usdt > 0n);
</script>

<template>
  <div class="frame pt-10 pb-16">
    <h1 class="page-title text-paper">Your account</h1>

    <!-- No saved passkey wallet -->
    <section v-if="walletState === 'none'" class="mt-10 grid gap-10 lg:grid-cols-[minmax(0,1fr)_380px]">
      <p class="body-text max-w-[48ch] text-muted">
        Sign in with the passkey wallet you created at checkout to check your USDC, USDT, and CELO balances, adjust assistant spending limits, withdraw funds, or view your orders.
      </p>
      <div class="flex flex-col gap-3">
        <button type="button" class="btn-primary gap-2" :aria-busy="busy" :disabled="busy" @click="signIn">
          <Fingerprint class="size-4" :stroke-width="1.75" aria-hidden="true" />
          <span>Sign in with passkey</span>
        </button>
        <NuxtLink to="/#plans" class="btn-secondary">No wallet yet? Browse passes</NuxtLink>
        <WorkingNote v-if="busy && statusNote" :text="statusNote" />
        <ErrorNote v-if="errNote" :message="errNote.message" :action="errNote.action" :code="errNote.code" />
      </div>
    </section>

    <!-- Remembered or Unlocked Wallet -->
    <template v-else>
      <div class="mt-6 flex flex-wrap items-center justify-between gap-4">
        <CopyField class="min-w-0 flex-1 max-w-2xl" label="Passkey wallet address on Celo" :value="passkeyAddress!" />
        <div class="flex flex-wrap items-center gap-3 self-end">
          <button
            v-if="walletState === 'locked'"
            type="button"
            class="btn-primary btn-sm gap-1.5"
            :aria-busy="busy"
            :disabled="busy"
            @click="signIn"
          >
            <Fingerprint class="size-4" :stroke-width="1.75" aria-hidden="true" />
            <span>Unlock with passkey</span>
          </button>
          <span v-else class="rounded-[2px] border border-[var(--color-ok)]/40 px-3 py-1.5 small-text font-medium text-[var(--color-ok)]">
            Unlocked in this tab
          </span>
          <button
            type="button"
            class="btn-secondary btn-sm gap-1.5"
            @click="forgetLocalWallet"
          >
            <ArrowLeftRight class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
            <span>Switch wallet</span>
          </button>
        </div>
      </div>

      <!-- Balances & Cap Cards -->
      <section class="mt-10 grid gap-4 md:grid-cols-3">
        <div class="surface p-6">
          <p class="small-text flex items-center gap-1.5 font-medium text-muted">
            <Coins class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
            <span>Stablecoins</span>
          </p>
          <p class="num mt-3 text-[38px] font-bold leading-none tracking-[-0.03em] text-paper">
            ${{ usd(balances.usdc + balances.usdt) }}
          </p>
          <p class="num mt-3 small-text text-muted">{{ usd(balances.usdc) }} USDC · {{ usd(balances.usdt) }} USDT</p>
        </div>

        <div class="surface p-6">
          <p class="small-text flex items-center gap-1.5 font-medium text-muted">
            <Fuel class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
            <span>CELO for setup</span>
          </p>
          <p class="num mt-3 text-[38px] font-bold leading-none tracking-[-0.03em] text-paper">
            {{ Number(formatUnits(balances.celo, 18)).toFixed(2) }}
          </p>
          <p class="mt-3 small-text text-muted">
            {{ walletActivated ? "Wallet active (fees paid in USDC/USDT)" : "First-time setup (~9.43 CELO on 1st tx)" }}
          </p>
        </div>

        <div class="cotton-sheet rounded-[2px] p-6">
          <p class="small-text flex items-center gap-1.5 font-semibold text-[var(--cotton-muted)]">
            <ShieldCheck class="size-4 text-[var(--cotton-ink)]" :stroke-width="1.75" aria-hidden="true" />
            <span>Assistant spending limit left</span>
          </p>
          <p class="num mt-3 text-[38px] font-bold leading-none tracking-[-0.03em] text-[var(--cotton-ink)]">
            ${{ limitLeft }}
          </p>
          <p class="num mt-3 small-text text-[var(--cotton-muted)]">
            {{ usd(allowances.usdc) }} USDC · {{ usd(allowances.usdt) }} USDT
          </p>
        </div>
      </section>

      <!-- Tab-saved voucher codes -->
      <section v-if="receipts.length" class="mt-12">
        <h2 class="section-heading flex items-center gap-2 text-paper">
          <Ticket class="size-5 text-gold" :stroke-width="1.75" aria-hidden="true" />
          <span>Codes bought in this tab</span>
        </h2>
        <div class="mt-4 grid gap-4 md:grid-cols-2">
          <div v-for="r in receipts" :key="r.orderId" class="cotton-sheet flex flex-col justify-between gap-4 rounded-[2px] p-5">
            <div class="flex items-start justify-between gap-3">
              <div>
                <p class="small-text font-semibold text-[var(--cotton-muted)]">{{ r.offerName }}</p>
                <p class="mono mt-1 text-[22px] font-semibold text-[var(--cotton-ink)]">{{ r.voucherCode }}</p>
              </div>
              <button type="button" class="btn-cotton-dark btn-sm gap-1.5" @click="copySavedCode(r.orderId, r.voucherCode)">
                <Check v-if="copiedOrderId === r.orderId" class="size-3.5" :stroke-width="2" aria-hidden="true" />
                <Copy v-else class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
                <span>{{ copiedOrderId === r.orderId ? "Copied" : "Copy" }}</span>
              </button>
            </div>
            <div class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--cotton-ink)]/15 pt-3 small-text text-[var(--cotton-muted)]">
              <span class="mono">{{ r.recipientRef }}</span>
              <div class="flex gap-4">
                <a v-if="r.redeemUrl" :href="r.redeemUrl" target="_blank" rel="noopener" class="inline-flex items-center gap-1 font-semibold text-[var(--cotton-ink)] underline underline-offset-4">
                  <span>Redeem</span>
                  <ExternalLink class="size-3" :stroke-width="1.75" aria-hidden="true" />
                </a>
                <NuxtLink v-if="r.txHash" :to="`/verify?tx=${r.txHash}`" class="inline-flex items-center gap-1 underline underline-offset-4">
                  <span>Verify</span>
                  <ExternalLink class="size-3" :stroke-width="1.75" aria-hidden="true" />
                </NuxtLink>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- Manage Assistant Spending Limit & Revoke -->
      <section class="mt-14 grid gap-10 lg:grid-cols-[minmax(0,1fr)_400px]">
        <div>
          <h2 class="section-heading text-paper">Spending permission &amp; Self proof</h2>
          <p class="mt-3 max-w-[54ch] body-text text-muted">
            Set a dollar limit for your AI assistant, or turn off access anytime in one passkey confirmation. Revoking resets both your USDC and USDT limits to $0 and disables your assistant key.
          </p>
          <dl class="facts mt-6 max-w-xl">
            <dt>Self verification</dt>
            <dd>
              <template v-if="selfInfo?.registered">
                {{ selfInfo.fresh ? `Verified until ${formatExpiry(selfInfo.expiresAt)}` : "Expired, scan again" }}
              </template>
              <template v-else-if="ownedAgentsCount > 0">
                {{ ownedAgentsCount }} Self Agent ID owned on Celo
              </template>
              <template v-else>Not verified yet</template>
            </dd>
            <dt>USDC cap left</dt><dd class="num">${{ usd(allowances.usdc) }}</dd>
            <dt>USDT cap left</dt><dd class="num">${{ usd(allowances.usdt) }}</dd>
          </dl>
        </div>

        <div class="surface flex flex-col gap-4 p-6">
          <div class="flex items-center justify-between gap-2">
            <span class="small-text flex items-center gap-1.5 font-semibold text-paper">
              <SlidersHorizontal class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
              <span>Set or top up spending cap</span>
            </span>
            <div class="segmented">
              <button type="button" :data-active="capToken === 'usdc'" class="segmented-item !py-1 !px-2.5" @click="capToken = 'usdc'">USDC</button>
              <button type="button" :data-active="capToken === 'usdt'" class="segmented-item !py-1 !px-2.5" @click="capToken = 'usdt'">USDT</button>
            </div>
          </div>

          <div class="segmented w-full">
            <button v-for="p in ['10', '25', '50', 'custom']" :key="p" type="button" :data-active="capPreset === p" class="segmented-item flex-1" @click="capPreset = p">
              {{ p === "custom" ? "Custom" : `$${p}` }}
            </button>
          </div>

          <input
            v-if="capPreset === 'custom'"
            v-model="capCustom"
            type="number"
            min="1"
            step="1"
            class="field num h-11 px-3 text-[15px]"
            placeholder="Amount in USD"
          />

          <button type="button" class="btn-primary w-full gap-2" :aria-busy="busy" :disabled="busy" @click="handleSetLimit">
            <SlidersHorizontal class="size-4" :stroke-width="2" aria-hidden="true" />
            <span>Set ${{ capPreset === "custom" ? capCustom : capPreset }} {{ capToken.toUpperCase() }} cap</span>
          </button>

          <button
            type="button"
            class="btn-secondary w-full gap-2"
            :disabled="busy || (!hasAnyAllowance && !selfInfo?.registered)"
            @click="handleRevokeAll"
          >
            <ShieldOff class="size-4" :stroke-width="1.75" aria-hidden="true" />
            <span>Revoke all spending permissions</span>
          </button>

          <WorkingNote v-if="busy && statusNote" :text="statusNote" />
          <p v-else-if="statusNote" class="small-text font-medium text-[var(--color-ok)]">{{ statusNote }}</p>
          <ErrorNote v-if="errNote" :message="errNote.message" :action="errNote.action" :code="errNote.code" />
        </div>
      </section>

      <!-- Withdraw Funds Panel -->
      <section class="mt-14">
        <div class="rule pt-10">
          <div class="flex flex-wrap items-center justify-between gap-4">
            <div>
              <h2 class="section-heading flex items-center gap-2 text-paper">
                <Send class="size-5 text-gold" :stroke-width="1.75" aria-hidden="true" />
                <span>Withdraw funds</span>
              </h2>
              <p class="mt-1 small-text text-muted">
                Send USDC, USDT, or CELO from your passkey wallet to any Celo address.
              </p>
            </div>
            <button type="button" class="btn-secondary btn-sm" @click="showWithdraw = !showWithdraw">
              {{ showWithdraw ? "Hide withdraw" : "Withdraw funds" }}
            </button>
          </div>

          <div v-if="showWithdraw" class="surface mt-6 grid gap-5 p-6 lg:grid-cols-[minmax(0,1fr)_320px]">
            <div class="flex flex-col gap-4">
              <div class="segmented self-start">
                <button v-for="a in (['usdc', 'usdt', 'celo'] as const)" :key="a" type="button" :data-active="withdrawAsset === a" class="segmented-item uppercase" @click="withdrawAsset = a">
                  {{ a }}
                </button>
              </div>
              <label class="flex flex-col gap-1.5">
                <span class="small-text font-medium text-paper">Destination Celo address</span>
                <input v-model="withdrawTo" class="field mono h-11 px-3 text-[14px]" placeholder="0x…" spellcheck="false" />
              </label>
              <label class="flex flex-col gap-1.5">
                <span class="flex items-center justify-between small-text font-medium text-paper">
                  <span>Amount ({{ withdrawAsset.toUpperCase() }})</span>
                  <button type="button" class="text-gold underline underline-offset-4" @click="fillMaxWithdraw">Use max</button>
                </span>
                <input v-model="withdrawAmount" class="field num h-11 px-3 text-[15px]" placeholder="0.00" inputmode="decimal" />
              </label>
            </div>
            <div class="flex flex-col justify-between gap-4 border-t border-[var(--rule)] pt-4 lg:border-t-0 lg:border-l lg:pt-0 lg:pl-6">
              <p class="small-text text-muted">
                <template v-if="walletActivated === false">
                  New passkey wallets need ~9.43 CELO on their very first transaction to activate on Celo.
                </template>
                <template v-else>
                  Your wallet is active — network fees are paid automatically in USDC or USDT.
                </template>
              </p>
              <button type="button" class="btn-primary w-full gap-2" :aria-busy="busy" :disabled="busy" @click="handleWithdraw">
                <Send class="size-4" :stroke-width="2" aria-hidden="true" />
                <span>Send {{ withdrawAsset.toUpperCase() }}</span>
              </button>
            </div>
          </div>
        </div>
      </section>

      <!-- Order History -->
      <section class="mt-14">
        <div class="rule pt-10">
          <h2 class="section-heading flex items-center gap-2 text-paper">
            <Receipt class="size-5 text-gold" :stroke-width="1.75" aria-hidden="true" />
            <span>Onchain orders from this wallet</span>
          </h2>
          <ul v-if="myOrders.length" class="rows mt-6">
            <li
              v-for="o in myOrders"
              :key="o.orderId"
              class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-4 py-4 sm:grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)_auto]"
            >
              <span class="font-semibold text-paper">{{ offerName(o.offerId) }}</span>
              <span class="num hidden small-text text-muted sm:block">
                {{ o.tier === "launch" ? "Verified launch" : "Standard" }} · ${{ (Number(o.amountMicro) / 1e6).toFixed(2) }}
              </span>
              <HashLink v-if="o.txHash" :hash="o.txHash" :href="explorerTxUrl(o.txHash)" />
            </li>
          </ul>
          <p v-else class="mt-4 body-text text-muted">No settled orders from this wallet yet.</p>
        </div>
      </section>
    </template>
  </div>
</template>
