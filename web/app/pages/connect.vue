<script setup lang="ts">
import {
  CheckCircle2,
  Fingerprint,
  KeyRound,
  Play,
  Plus,
  QrCode,
  ShieldCheck,
  SlidersHorizontal,
} from "lucide-vue-next";
import { formatUnits, parseUnits } from "viem";
import { privateKeyToAccount } from "viem/accounts";

const {
  apiBase,
  mcpUrl,
  chainConfig,
  passkeyAddress,
  passkeyWallet,
  walletState,
  exportedAgentKey,
  loadAll,
} = useAlarina();
const { createPasskeyWallet, recoverPasskeyWallet, grantBoundedSession, setSpendingLimit } = useAltana();
const { startSmartwalletScan, waitAndExportKey } = useSelf();
const { readAllowances } = useChain();

const consented = ref(false);
const allowances = ref({ usdc: 0n, usdt: 0n });
const sessionToken = ref<string | null>(null);
const busy = ref(false);
const setupBusy = ref(false);
const scanUrl = ref<string | null>(null);
const deepLink = ref<string | null>(null);
const capAmount = ref("15");
const errNote = ref<{ message: string; action?: string; code?: string } | null>(null);
const setupStatus = ref<string | null>(null);

const activeTab = ref<"claude" | "chatgpt" | "grok" | "curl" | "node">("claude");
const liveTools = ref<Array<{ name: string; description: string; inputSchema: unknown }>>([]);
const testToolOutput = ref<string | null>(null);
const testToolBusy = ref(false);

const limitLeftUsd = computed(() => Number(formatUnits(allowances.value.usdc + allowances.value.usdt, 6)).toFixed(2));
const hasCap = computed(() => allowances.value.usdc + allowances.value.usdt > 0n);

async function refreshStatus() {
  if (passkeyAddress.value) {
    allowances.value = await readAllowances(passkeyAddress.value);
  }
}

onMounted(async () => {
  await loadAll();
  await refreshStatus();
  try {
    const res = await fetch(`${apiBase.value}/mcp`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list" }),
    });
    const data = await res.json();
    liveTools.value = data?.result?.tools || [];
  } catch {
    // ignore
  }
});

async function inlineUnlockOrCreate(create: boolean) {
  setupBusy.value = true;
  errNote.value = null;
  setupStatus.value = create ? "Creating passkey wallet…" : "Unlocking passkey wallet…";
  try {
    if (create) await createPasskeyWallet();
    else await recoverPasskeyWallet();
    await refreshStatus();
    setupStatus.value = null;
  } catch (e: any) {
    errNote.value = { message: e?.message || "Wallet prompt failed.", action: e?.action, code: e?.code };
    setupStatus.value = null;
  } finally {
    setupBusy.value = false;
  }
}

async function inlineSelfScan() {
  if (!passkeyAddress.value) return;
  setupBusy.value = true;
  errNote.value = null;
  setupStatus.value = "Preparing Self passport scan…";
  try {
    const started = await startSmartwalletScan(passkeyAddress.value);
    scanUrl.value = started.scanUrl || null;
    deepLink.value = started.deepLink || null;
    setupStatus.value = "Scan with the Self app to issue your assistant key…";
    await waitAndExportKey(started.session, passkeyAddress.value);
    scanUrl.value = null;
    deepLink.value = null;
    setupStatus.value = null;
  } catch (e: any) {
    scanUrl.value = null;
    deepLink.value = null;
    errNote.value = { message: e?.message || "Self verification failed.", code: "SELF_SCAN_ERROR" };
    setupStatus.value = null;
  } finally {
    setupBusy.value = false;
  }
}

async function inlineSetCap() {
  if (!passkeyWallet.value) {
    await inlineUnlockOrCreate(false);
    if (!passkeyWallet.value) return;
  }
  const usd = Number(capAmount.value);
  if (!Number.isFinite(usd) || usd <= 0) return;
  setupBusy.value = true;
  errNote.value = null;
  setupStatus.value = `Confirm passkey prompts to set $${usd.toFixed(2)} USDC cap…`;
  try {
    const micro = parseUnits(usd.toFixed(2), 6);
    if (exportedAgentKey.value) {
      await grantBoundedSession(exportedAgentKey.value, chainConfig.value.usdc, micro);
    } else {
      await setSpendingLimit(chainConfig.value.usdc, micro);
    }
    await refreshStatus();
    setupStatus.value = null;
  } catch (e: any) {
    errNote.value = { message: e?.message || "Could not set spending limit.", action: e?.action, code: e?.code };
    setupStatus.value = null;
  } finally {
    setupBusy.value = false;
  }
}

async function createAssistantToken() {
  if (!consented.value) return;
  if (!passkeyAddress.value || !exportedAgentKey.value) {
    errNote.value = {
      message: "Finish passkey sign-in and Self scan in the readiness checklist first.",
      code: "NO_KEY_IN_MEMORY",
    };
    return;
  }
  busy.value = true;
  errNote.value = null;
  try {
    const derivedAgentAddress = privateKeyToAccount(exportedAgentKey.value).address;
    const res = await fetch(`${apiBase.value}/api/sessions`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        walletAddress: passkeyAddress.value,
        agentAddress: derivedAgentAddress,
        sessionPrivateKey: exportedAgentKey.value,
        expiry: Math.floor(Date.now() / 1000) + 7 * 86400,
      }),
    });
    const data = await res.json();
    if (!res.ok || !data?.sessionToken) {
      throw new Error(data?.error || "Could not create session token.");
    }
    sessionToken.value = data.sessionToken;
  } catch (e: any) {
    errNote.value = { message: e?.message || "Failed to connect assistant.", code: "SESSION_ERROR" };
  } finally {
    busy.value = false;
  }
}

async function runListPlans() {
  testToolBusy.value = true;
  testToolOutput.value = null;
  try {
    const res = await fetch(`${apiBase.value}/mcp`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 99, method: "tools/call", params: { name: "list_plans", arguments: {} } }),
    });
    const data = await res.json();
    testToolOutput.value = JSON.stringify(data, null, 2);
  } catch (e: any) {
    testToolOutput.value = JSON.stringify({ error: e?.message || "Could not reach MCP server" }, null, 2);
  } finally {
    testToolBusy.value = false;
  }
}

const curlSnippet = computed(
  () => `# 1. Initialize
curl -s -X POST ${mcpUrl.value} \\
  -H "Content-Type: application/json" \\
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize"}'

# 2. List live plans
curl -s -X POST ${mcpUrl.value} \\
  -H "Content-Type: application/json" \\
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_plans","arguments":{}}}'

# 3. Buy a plan with your sessionToken (tier: "launch" or "standard")
curl -s -X POST ${mcpUrl.value} \\
  -H "Content-Type: application/json" \\
  -d '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"buy_plan","arguments":{"sessionToken":"alr_...","offerId":"nullbot-pro-30d","recipientRef":"@yourhandle","tier":"launch"}}}'`,
);

const nodeSnippet = computed(() => {
  const base = apiBase.value || "https://alarina.sshal0mm.dev";
  return `import { createClient, CELO, CELO_SEPOLIA, signX402Payment } from "@altananetwork/sdk";
import { computeSigningMessage } from "@selfxyz/agent-sdk";
import { privateKeyToAccount } from "viem/accounts";

// Assumes you already unlocked your Altana passkey wallet and granted a session
const chain = CELO; // or CELO_SEPOLIA
const client = createClient({ chains: [chain], appCode: "alarina" });
const wallet = await client.recoverFromPasskey({});
const acct = privateKeyToAccount(exportedAgentKey);
const session = await client.grantSession({
  wallet, signer: wallet.signer, sessionSigner: acct,
  register: false, x402Tokens: ["0xcebA9300f2b948710d2653dD7B07f33A8B32118C"],
  permissions: { calls: [], spend: [{ token: "0xcebA9300f2b948710d2653dD7B07f33A8B32118C", limit: 10_000000n, period: "week" }] },
  expiry: Math.floor(Date.now() / 1000) + 7 * 86400,
});

const path = "/api/checkout/launch";
const rawBody = JSON.stringify({ offerId: "nullbot-pro-30d", recipientRef: "@yourhandle" });

// 1. Plain POST -> HTTP 402 challenge (no Self headers yet)
const r402 = await fetch("${base}" + path, { method: "POST", headers: { "Content-Type": "application/json" }, body: rawBody });
const challenge = await r402.json();
const req = challenge.accepts.find((a) => a.extra?.assetTransferMethod === "permit2-exact");

// 2. Sign Permit2 x402 payment with your Altana session
const signed = await signX402Payment(session, req, { network: chain });
const xPayment = typeof signed === "string" ? signed : signed.header;

// 3. Build fresh Self EIP-191 headers over the exact rawBody and send once
const ts = String(Date.now());
const msg = computeSigningMessage(ts, "POST", path, rawBody);
const sig = await acct.signMessage({ message: { raw: msg } });

const rPaid = await fetch("${base}" + path, {
  method: "POST",
  headers: {
    "Content-Type": "application/json",
    "X-PAYMENT": xPayment,
    "x-self-agent-address": acct.address,
    "x-self-agent-signature": sig,
    "x-self-agent-timestamp": ts,
  },
  body: rawBody,
});
console.log(await rPaid.json());`;
});

useHead({ title: "Connect an assistant · Alárìnà" });
const tabs = [
  { id: "claude", label: "Claude" },
  { id: "chatgpt", label: "ChatGPT" },
  { id: "grok", label: "Grok" },
  { id: "curl", label: "cURL" },
  { id: "node", label: "Node" },
] as const;
const guides: Record<string, string[]> = {
  claude: [
    "Open Claude, then go to Settings → Connectors.",
    "Choose Add custom connector and paste the MCP address above.",
    "In a chat, ask: \"Show me Alárìnà plans\". Claude calls list_plans.",
    "To buy, paste your session token from this page (keep it out of shared chats). Claude calls buy_plan and displays your code.",
  ],
  chatgpt: [
    "In ChatGPT, enable developer mode under Settings → Apps & Connectors → Advanced.",
    "Create a connector with the MCP address above.",
    "Ask: \"List Alárìnà plans\", then share your session token when ready to buy.",
  ],
  grok: [
    "If your Grok client supports remote MCP servers, add the MCP address above.",
    "Otherwise use the cURL or Node tabs: any assistant that makes HTTP requests can settle over x402.",
  ],
};
</script>

<template>
  <div class="frame pt-10 pb-16">
    <section class="grid gap-10 lg:grid-cols-[minmax(0,1fr)_420px] lg:items-end">
      <div>
        <h1 class="page-title text-paper">
          Let your assistant <span class="text-gold">buy for you</span>
        </h1>
        <p class="mt-4 max-w-[48ch] body-text text-muted">
          Claude, ChatGPT, or any MCP client can list passes and settle purchases on Celo strictly inside the spending limit you approve.
        </p>
      </div>
      <CopyField label="MCP endpoint" :value="mcpUrl" />
    </section>

    <!-- Self-contained setup readiness checklist + Session token -->
    <section class="mt-14 grid gap-10 lg:grid-cols-[minmax(0,1fr)_420px]">
      <div class="flex flex-col gap-6">
        <h2 class="section-heading text-paper">Assistant readiness</h2>

        <!-- Inline 3-step readiness panel -->
        <ol class="surface divide-y divide-[var(--rule)]">
          <li class="flex flex-wrap items-center justify-between gap-4 p-5">
            <div>
              <p class="flex items-center gap-2 font-semibold text-paper">
                <Fingerprint class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
                <span>1. Passkey wallet</span>
              </p>
              <p class="small-text text-muted">
                <template v-if="walletState === 'unlocked'">Unlocked ({{ passkeyAddress?.slice(0, 6) }}…{{ passkeyAddress?.slice(-4) }})</template>
                <template v-else-if="walletState === 'locked'">Saved ({{ passkeyAddress?.slice(0, 6) }}…{{ passkeyAddress?.slice(-4) }}) · unlock to approve caps</template>
                <template v-else>Create or unlock a passkey wallet</template>
              </p>
            </div>
            <div v-if="walletState !== 'unlocked'" class="flex gap-2">
              <button v-if="walletState === 'locked'" type="button" class="btn-primary btn-sm" :disabled="setupBusy" @click="inlineUnlockOrCreate(false)">Unlock</button>
              <template v-else>
                <button type="button" class="btn-primary btn-sm" :disabled="setupBusy" @click="inlineUnlockOrCreate(true)">Create wallet</button>
                <button type="button" class="btn-secondary btn-sm" :disabled="setupBusy" @click="inlineUnlockOrCreate(false)">Sign in</button>
              </template>
            </div>
            <span v-else class="small-text inline-flex items-center gap-1 font-semibold text-[var(--color-ok)]">
              <CheckCircle2 class="size-4" :stroke-width="2" aria-hidden="true" />
              <span>Ready</span>
            </span>
          </li>

          <li class="flex flex-col gap-4 p-5">
            <div class="flex flex-wrap items-center justify-between gap-4">
              <div>
                <p class="flex items-center gap-2 font-semibold text-paper">
                  <QrCode class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
                  <span>2. Self human check</span>
                </p>
                <p class="small-text text-muted">
                  {{ exportedAgentKey ? "Ready in this tab (15-min window)" : "Scan once with Self so your assistant can unlock verified launch prices" }}
                </p>
              </div>
              <button
                v-if="!exportedAgentKey && !scanUrl"
                type="button"
                class="btn-primary btn-sm gap-1.5"
                :disabled="setupBusy || !passkeyAddress"
                @click="inlineSelfScan"
              >
                <QrCode class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
                <span>Scan Self QR</span>
              </button>
              <span v-else-if="exportedAgentKey" class="small-text inline-flex items-center gap-1 font-semibold text-[var(--color-ok)]">
                <CheckCircle2 class="size-4" :stroke-width="2" aria-hidden="true" />
                <span>Ready</span>
              </span>
            </div>

            <div v-if="scanUrl || deepLink" class="flex flex-wrap items-center gap-5 border-t border-[var(--rule)] pt-4">
              <img v-if="scanUrl" :src="scanUrl" alt="Self QR" width="140" height="140" class="bg-paper p-2" />
              <div class="flex flex-col gap-3">
                <p class="small-text text-muted">Scan with the Self app on your phone.</p>
                <a v-if="deepLink" :href="deepLink" class="btn-primary btn-sm self-start">Open Self app</a>
              </div>
            </div>
          </li>

          <li class="flex flex-wrap items-center justify-between gap-4 p-5">
            <div>
              <p class="flex items-center gap-2 font-semibold text-paper">
                <SlidersHorizontal class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
                <span>3. Spending limit on Celo</span>
              </p>
              <p class="num small-text text-muted">
                Current limit: ${{ limitLeftUsd }} ({{ Number(formatUnits(allowances.usdc, 6)).toFixed(2) }} USDC · {{ Number(formatUnits(allowances.usdt, 6)).toFixed(2) }} USDT)
              </p>
            </div>
            <div class="flex flex-wrap items-center gap-2">
              <div class="segmented" role="group" aria-label="USDC spending cap">
                <button
                  v-for="amt in ['10', '15', '25', '50']"
                  :key="amt"
                  type="button"
                  :data-active="capAmount === amt"
                  class="segmented-item num !py-1.5 !px-3"
                  @click="capAmount = amt"
                >
                  ${{ amt }}
                </button>
              </div>
              <button type="button" class="btn-secondary btn-sm" :disabled="setupBusy || !passkeyAddress" @click="inlineSetCap">
                {{ hasCap ? "Update cap" : "Set cap" }}
              </button>
            </div>
          </li>
        </ol>

        <WorkingNote v-if="setupBusy && setupStatus" :text="setupStatus" />

        <div class="border-l-2 border-gold bg-vat-raised px-5 py-4 small-text text-paper/90">
          <span class="inline-flex items-center gap-1.5 font-semibold text-paper">
            <ShieldCheck class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
            <span>How safety works:</span>
          </span>
          Alárìnà stores an encrypted copy (AES-256-GCM) of your <strong>limited assistant key</strong> for 7 days so Claude or ChatGPT can pay up to
          <span class="num font-semibold text-gold">${{ limitLeftUsd }}</span> without asking for your passkey every time. Your main wallet key never leaves your device, and you can turn off access anytime in <NuxtLink to="/account" class="link">Account</NuxtLink>.
        </div>

        <label class="flex cursor-pointer items-start gap-3 body-text">
          <input v-model="consented" type="checkbox" class="mt-1 size-5 accent-[#f2b035]" />
          <span>I understand. Let my assistant spend up to my Celo limit (valid 7 days or until I revoke).</span>
        </label>
      </div>

      <div class="flex flex-col gap-4 lg:pt-12">
        <button
          v-if="!sessionToken"
          type="button"
          class="btn-primary w-full gap-2"
          :aria-busy="busy"
          :disabled="!consented || busy || !exportedAgentKey"
          @click="createAssistantToken"
        >
          <KeyRound class="size-4" :stroke-width="2" aria-hidden="true" />
          <span>Create 7-day session token</span>
        </button>
        <template v-else>
          <CopyField label="Your session token (shown once)" :value="sessionToken" />
          <p class="small-text text-muted">
            Paste this into Claude or ChatGPT when buying. To cut access immediately, <NuxtLink to="/account" class="link">revoke permissions in Account</NuxtLink>.
          </p>
        </template>
        <p v-if="!hasCap && exportedAgentKey" class="small-text text-gold">
          Tip: Your current spending cap is $0.00 — choose a limit in step 3 above before asking your assistant to buy.
        </p>
        <ErrorNote v-if="errNote" :message="errNote.message" :action="errNote.action" :code="errNote.code" />
      </div>
    </section>

    <!-- Guides -->
    <section class="mt-20">
      <div class="rule pt-12">
        <h2 class="section-heading text-paper">Set up your client</h2>
        <div class="segmented mt-6" role="tablist">
          <button
            v-for="t in tabs"
            :key="t.id"
            type="button"
            role="tab"
            :aria-selected="activeTab === t.id"
            :data-active="activeTab === t.id"
            class="segmented-item"
            @click="activeTab = t.id"
          >
            {{ t.label }}
          </button>
        </div>

        <div class="mt-6">
          <ol v-if="guides[activeTab]" class="rows max-w-3xl">
            <li v-for="(g, i) in guides[activeTab]" :key="g" class="grid grid-cols-[2.5rem_minmax(0,1fr)] items-baseline gap-2 py-4">
              <span class="num text-[18px] font-bold text-gold">{{ i + 1 }}.</span>
              <span class="body-text text-paper/90">{{ g }}</span>
            </li>
          </ol>
          <CodeBlock v-else-if="activeTab === 'curl'" :code="curlSnippet" language="bash" />
          <CodeBlock v-else :code="nodeSnippet" language="TypeScript · 3-step verified checkout" />
        </div>
      </div>
    </section>

    <!-- Live MCP Tools & Interactive Tester -->
    <section class="mt-20">
      <div class="rule pt-12">
        <div class="flex flex-wrap items-end justify-between gap-4">
          <div>
            <h2 class="section-heading text-paper">Live MCP tools</h2>
            <p class="mt-2 body-text text-muted">Read live from <span class="mono">tools/list</span> on our MCP endpoint.</p>
          </div>
          <button type="button" class="btn-primary btn-sm gap-1.5" :aria-busy="testToolBusy" :disabled="testToolBusy" @click="runListPlans">
            <Play class="size-3.5" :stroke-width="2" aria-hidden="true" />
            <span>{{ testToolBusy ? "Calling MCP…" : "Run live list_plans" }}</span>
          </button>
        </div>

        <CodeBlock v-if="testToolOutput" class="mt-6" :code="testToolOutput" language="Live JSON-RPC response · list_plans" />

        <div class="mt-8 grid gap-4 md:grid-cols-2">
          <details v-for="t in liveTools" :key="t.name" class="surface group rounded-[2px] p-6 [&_summary::-webkit-details-marker]:hidden">
            <summary class="flex list-none items-start justify-between gap-4">
              <span>
                <span class="mono text-[16px] font-semibold text-gold">{{ t.name }}</span>
                <span class="mt-1.5 block small-text text-paper/85">{{ t.description }}</span>
              </span>
              <Plus class="size-5 shrink-0 text-gold transition-transform duration-150 group-open:rotate-45" :stroke-width="1.75" aria-hidden="true" />
            </summary>
            <pre class="mono mt-4 max-h-72 overflow-auto bg-[#070a1b] p-3 text-[12.5px] leading-relaxed text-paper">{{ JSON.stringify(t.inputSchema, null, 2) }}</pre>
          </details>
          <p v-if="!liveTools.length" class="body-text text-muted">MCP server offline in this environment.</p>
        </div>
      </div>
    </section>
  </div>
</template>
