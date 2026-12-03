export interface Offer {
  id: string;
  merchant: string;
  name: string;
  durationDays: number;
  description: string;
  standardPriceUsd: number;
  launchPriceUsd: number;
  standardPriceMicro: string;
  launchPriceMicro: string;
  available?: boolean;
  highlights: string[];
  availableStock: number;
}

export interface PublicOrder {
  orderId: string;
  txHash: string | null;
  offerId: string;
  tier: string;
  status: string;
  payer: string;
  recipientRef: string;
  amountMicro: string;
  token: string;
  rail: string;
  selfAgentId: string | null;
  createdAt: number;
}

export interface StoredReceipt {
  voucherCode: string;
  txHash: string;
  orderId: string;
  offerId: string;
  offerName: string;
  merchant: string;
  recipientRef: string;
  priceUsd: number;
  tier: string;
  redeemUrl?: string;
  savedAt: number;
}

export interface NetworkTokens {
  usdc: `0x${string}`;
  usdt: `0x${string}`;
  rpcUrl: string;
  chainId: number;
  explorerBase: string;
  selfNetwork: "mainnet" | "testnet";
}

const TAB_AGENT_KEY_STORAGE = "alarina.agent.key.v1";
const TAB_RECEIPTS_STORAGE = "alarina.receipts.v1";
const AGENT_KEY_TTL_MS = 15 * 60 * 1000;

export function useAlarina() {
  const config = useRuntimeConfig();
  const apiBase = computed(() => String(config.public.apiBase || "").replace(/\/$/, ""));

  const offers = useState<Offer[]>("alarina-offers", () => []);
  const orders = useState<PublicOrder[]>("alarina-orders", () => []);
  const catalogError = useState<string | null>("alarina-catalog-err", () => null);
  const catalogLoaded = useState<boolean>("alarina-catalog-loaded", () => false);
  const network = useState<string>("alarina-network", () => String(config.public.network || "celo"));
  const appCodes = useState<string[]>("alarina-app-codes", () => ["celo_b4429cac0fa0"]);
  const mcpUrl = useState<string>("alarina-mcp-url", () => "https://alarina.sshal0mm.dev/mcp");

  // Passkey & session state (private keys never go to persistent localStorage)
  const passkeyAddress = useState<`0x${string}` | null>("alarina-passkey-addr", () => null);
  const passkeyWallet = useState<any>("alarina-passkey-wallet", () => null);
  const activeSession = useState<any>("alarina-active-session", () => null);
  const exportedAgentKey = useState<`0x${string}` | null>("alarina-agent-key-mem", () => null);
  const selfAgentAddress = useState<`0x${string}` | null>("alarina-self-agent-addr", () => null);
  const receipts = useState<StoredReceipt[]>("alarina-receipts", () => []);

  const walletState = computed<"none" | "locked" | "unlocked">(() =>
    passkeyWallet.value ? "unlocked" : passkeyAddress.value ? "locked" : "none",
  );

  const isTestnet = computed(() => network.value !== "celo");

  const chainConfig = computed<NetworkTokens>(() => {
    if (network.value === "celo") {
      return {
        usdc: "0xcebA9300f2b948710d2653dD7B07f33A8B32118C",
        usdt: "0x48065fbBE25f71C9282ddf5e1cD6D6A887483D5e",
        rpcUrl: "https://forno.celo.org",
        chainId: 42220,
        explorerBase: "https://celoscan.io",
        selfNetwork: "mainnet",
      };
    }
    return {
      usdc: "0x01C5C0122039549AD1493B8220cABEdD739BC44E",
      usdt: "0xd077A400968890Eacc75cdc901F0356c943e4fDb",
      rpcUrl: "https://forno.celo-sepolia.celo-testnet.org",
      chainId: 11142220,
      explorerBase: "https://sepolia.celoscan.io",
      selfNetwork: "testnet",
    };
  });

  function saveTabAgentKey(key: `0x${string}`, agentAddress: `0x${string}`, walletAddress: `0x${string}`) {
    exportedAgentKey.value = key;
    selfAgentAddress.value = agentAddress;
    if (!import.meta.client) return;
    try {
      localStorage.setItem("alarina.self.agent", agentAddress);
      sessionStorage.setItem(
        TAB_AGENT_KEY_STORAGE,
        JSON.stringify({
          key,
          agentAddress,
          walletAddress,
          expiresAt: Date.now() + AGENT_KEY_TTL_MS,
        }),
      );
    } catch {
      // ignore storage quota errors
    }
  }

  function clearTabAgentKey() {
    exportedAgentKey.value = null;
    if (!import.meta.client) return;
    try {
      sessionStorage.removeItem(TAB_AGENT_KEY_STORAGE);
    } catch {
      // ignore
    }
  }

  function hydrateClientState() {
    if (!import.meta.client) return;

    if (!passkeyAddress.value) {
      const saved = localStorage.getItem("alarina.wallet.address");
      if (saved && saved.startsWith("0x")) passkeyAddress.value = saved as `0x${string}`;
    }

    if (!selfAgentAddress.value) {
      const savedAgent = localStorage.getItem("alarina.self.agent");
      if (savedAgent && savedAgent.startsWith("0x")) selfAgentAddress.value = savedAgent as `0x${string}`;
    }

    if (!exportedAgentKey.value) {
      try {
        const raw = sessionStorage.getItem(TAB_AGENT_KEY_STORAGE);
        if (raw) {
          const parsed = JSON.parse(raw);
          const sameWallet =
            parsed?.walletAddress &&
            passkeyAddress.value &&
            String(parsed.walletAddress).toLowerCase() === passkeyAddress.value.toLowerCase();
          if (parsed?.key && parsed?.expiresAt > Date.now() && sameWallet) {
            exportedAgentKey.value = parsed.key as `0x${string}`;
            if (parsed.agentAddress) selfAgentAddress.value = parsed.agentAddress as `0x${string}`;
          } else {
            sessionStorage.removeItem(TAB_AGENT_KEY_STORAGE);
          }
        }
      } catch {
        sessionStorage.removeItem(TAB_AGENT_KEY_STORAGE);
      }
    }

    if (!receipts.value.length) {
      try {
        const rawReceipts = sessionStorage.getItem(TAB_RECEIPTS_STORAGE);
        if (rawReceipts) {
          const parsed = JSON.parse(rawReceipts);
          if (Array.isArray(parsed)) receipts.value = parsed;
        }
      } catch {
        // ignore
      }
    }
  }

  function saveReceipt(rec: StoredReceipt) {
    const next = [rec, ...receipts.value.filter((r) => r.orderId !== rec.orderId)].slice(0, 12);
    receipts.value = next;
    if (!import.meta.client) return;
    try {
      sessionStorage.setItem(TAB_RECEIPTS_STORAGE, JSON.stringify(next));
    } catch {
      // ignore
    }
  }

  function getReceiptForOffer(offerId: string): StoredReceipt | null {
    return receipts.value.find((r) => r.offerId === offerId) ?? null;
  }

  function forgetLocalWallet() {
    passkeyWallet.value = null;
    passkeyAddress.value = null;
    activeSession.value = null;
    exportedAgentKey.value = null;
    selfAgentAddress.value = null;
    if (!import.meta.client) return;
    localStorage.removeItem("alarina.wallet.address");
    localStorage.removeItem("alarina.self.agent");
    try {
      sessionStorage.removeItem(TAB_AGENT_KEY_STORAGE);
    } catch {
      // ignore
    }
  }

  async function loadAll() {
    hydrateClientState();
    catalogError.value = null;

    const [catRes, runRes, statusRes] = await Promise.all([
      fetch(`${apiBase.value}/api/catalog`)
        .then(async (r) => {
          if (!r.ok) throw new Error(`Catalog returned HTTP ${r.status}`);
          return r.json();
        })
        .catch((err: any) => {
          catalogError.value = err?.message || "Could not reach the Alárìnà server.";
          return null;
        }),
      fetch(`${apiBase.value}/api/runs`).then((r) => (r.ok ? r.json() : null)).catch(() => null),
      fetch(`${apiBase.value}/api/status`).then((r) => (r.ok ? r.json() : null)).catch(() => null),
    ]);

    catalogLoaded.value = true;
    if (catRes?.items) offers.value = catRes.items;
    if (catRes?.network) network.value = catRes.network;
    if (runRes?.orders) orders.value = runRes.orders;
    if (statusRes?.appCodes?.length) appCodes.value = statusRes.appCodes;
    if (statusRes?.mcpUrl) mcpUrl.value = statusRes.mcpUrl;
  }

  function explorerTxUrl(txHash: string) {
    return `${chainConfig.value.explorerBase}/tx/${txHash}`;
  }

  function explorerAddressUrl(addr: string) {
    return `${chainConfig.value.explorerBase}/address/${addr}`;
  }

  function saveNonSecretSession(walletAddr: string, publicKeyHex: string, expiry: number) {
    if (!import.meta.client) return;
    localStorage.setItem(
      `alarina.session.${walletAddr.toLowerCase()}`,
      JSON.stringify({ publicKey: publicKeyHex, expiry }),
    );
  }

  function loadSavedSessionKey(walletAddr: string): { publicKey: `0x${string}`; expiry: number } | null {
    if (!import.meta.client) return null;
    try {
      const raw = localStorage.getItem(`alarina.session.${walletAddr.toLowerCase()}`);
      if (!raw) return null;
      const parsed = JSON.parse(raw);
      if (parsed?.publicKey) return parsed;
    } catch {
      // ignore
    }
    return null;
  }

  return {
    apiBase,
    offers,
    orders,
    catalogError,
    catalogLoaded,
    network,
    isTestnet,
    appCodes,
    mcpUrl,
    chainConfig,
    passkeyAddress,
    passkeyWallet,
    walletState,
    activeSession,
    exportedAgentKey,
    selfAgentAddress,
    receipts,
    loadAll,
    explorerTxUrl,
    explorerAddressUrl,
    saveNonSecretSession,
    loadSavedSessionKey,
    saveTabAgentKey,
    clearTabAgentKey,
    saveReceipt,
    getReceiptForOffer,
    forgetLocalWallet,
  };
}
