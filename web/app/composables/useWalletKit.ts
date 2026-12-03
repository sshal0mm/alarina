import type { AppKit } from "@reown/appkit";
import type { WagmiAdapter } from "@reown/appkit-adapter-wagmi";
import { normalizeWalletError } from "~/utils/errors";

/**
 * Reown AppKit (WalletConnect) for the "Standard wallet" route: MetaMask, Rabby, MiniPay,
 * Trust, Valora and 500+ wallets over QR, themed to Alárìnà's Vat Indigo palette.
 */
let kit: AppKit | null = null;
let adapter: WagmiAdapter | null = null;
let booting: Promise<AppKit> | null = null;

export function useWalletKit() {
  const config = useRuntimeConfig();
  const { network } = useAlarina();
  const address = useState<`0x${string}` | null>("wk-address", () => null);
  const walletName = useState<string | null>("wk-name", () => null);
  const projectId = String(config.public.reownProjectId || "");
  const enabled = computed(() => projectId.length > 0);

  async function init(): Promise<AppKit> {
    if (kit) return kit;
    if (booting) return booting;
    booting = (async () => {
      const [{ createAppKit }, { WagmiAdapter }, nets] = await Promise.all([
        import("@reown/appkit"),
        import("@reown/appkit-adapter-wagmi"),
        import("@reown/appkit/networks"),
      ]);
      const chain = network.value === "celo" ? nets.celo : nets.celoSepolia;
      adapter = new WagmiAdapter({ projectId, networks: [chain] });
      kit = createAppKit({
        adapters: [adapter],
        networks: [chain],
        defaultNetwork: chain,
        projectId,
        metadata: {
          name: "Alárìnà",
          description: "Subscriptions and services, cheaper for real people.",
          url: window.location.origin,
          icons: [`${window.location.origin}/favicon.svg`],
        },
        themeMode: "dark",
        themeVariables: {
          "--w3m-accent": "#f2b035",
          "--w3m-color-mix": "#0b0f26",
          "--w3m-color-mix-strength": 40,
          "--w3m-border-radius-master": "2px",
          "--w3m-font-family": "Geist, ui-sans-serif, system-ui, sans-serif",
          "--w3m-z-index": 1000,
        },
        features: { analytics: false, email: false, socials: false, swaps: false, onramp: false, send: false },
        enableNetworkSwitch: true,
      });
      kit.subscribeAccount((a) => {
        address.value = a.isConnected && a.address ? (a.address as `0x${string}`) : null;
      });
      kit.subscribeWalletInfo((w) => {
        walletName.value = w?.name ?? null;
      });
      return kit;
    })();
    return booting;
  }

  /** Opens the modal and resolves with the connected address (or throws if closed). */
  async function connect(): Promise<`0x${string}`> {
    const k = await init();
    if (address.value) return address.value;
    await k.open({ view: "Connect" });
    return new Promise((resolve, reject) => {
      let sawOpen = false;
      let stopOpen: (() => void) | undefined;
      const stopAcct = watch(address, (a) => {
        if (a) {
          stopAcct();
          if (typeof stopOpen === "function") stopOpen();
          resolve(a);
        }
      });
      const maybeUnsub = k.subscribeState((s) => {
        if (s.open) sawOpen = true;
        if (sawOpen && !s.open && !address.value) {
          stopAcct();
          if (typeof stopOpen === "function") stopOpen();
          reject({
            code: "WALLET_CLOSED",
            message: "Wallet connection was closed.",
            action: "Choose a wallet to continue.",
          });
        }
      });
      stopOpen = typeof maybeUnsub === "function" ? maybeUnsub : undefined;
    });
  }

  async function openAccount() {
    const k = await init();
    await k.open({ view: "Account" });
  }

  async function disconnect() {
    const k = await init();
    await k.disconnect();
  }

  async function ensureChain(chainId: number) {
    try {
      const { getAccount, switchChain } = await import("@wagmi/core");
      if (!adapter) await init();
      const acct = getAccount(adapter!.wagmiConfig);
      if (acct.chainId !== chainId) await switchChain(adapter!.wagmiConfig, { chainId });
    } catch (e: any) {
      throw normalizeWalletError(e, "Please switch your wallet to the Celo network.");
    }
  }

  async function signTypedData(args: {
    domain: { name: string; version: string; chainId: number; verifyingContract: `0x${string}` };
    types: Record<string, { name: string; type: string }[]>;
    primaryType: string;
    message: Record<string, unknown>;
  }): Promise<`0x${string}`> {
    try {
      const { signTypedData: sign } = await import("@wagmi/core");
      if (!adapter) await init();
      return await sign(adapter!.wagmiConfig, args as never);
    } catch (e: any) {
      throw normalizeWalletError(e, "Signature was not completed.");
    }
  }

  return { enabled, address, walletName, init, connect, openAccount, disconnect, ensureChain, signTypedData };
}
