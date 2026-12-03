import { encodeFunctionData, formatUnits, parseAbi } from "viem";
import { normalizeWalletError } from "~/utils/errors";

const TRANSFER_ABI = parseAbi(["function transfer(address to, uint256 value) returns (bool)"]);

export function useAltana() {
  const {
    network,
    appCodes,
    chainConfig,
    passkeyAddress,
    passkeyWallet,
    activeSession,
    saveNonSecretSession,
    loadSavedSessionKey,
  } = useAlarina();
  const { readWalletActivated } = useChain();

  async function makeClient() {
    const altana = await import("@altananetwork/sdk");
    const chain = network.value === "celo" ? altana.CELO : altana.CELO_SEPOLIA;
    const code = appCodes.value.length ? appCodes.value[0] : undefined;
    const client = altana.createClient({
      chains: [chain],
      ...(code ? { appCode: code } : {}),
    });
    return { altana, chain, client };
  }

  async function createPasskeyWallet() {
    try {
      const { client } = await makeClient();
      const res = await client.createPasskeyWallet({ name: "Alárìnà" });
      passkeyWallet.value = res;
      passkeyAddress.value = res.address;
      if (import.meta.client) {
        localStorage.setItem("alarina.wallet.address", res.address);
      }
      return res;
    } catch (e: any) {
      throw normalizeWalletError(e, "Could not create passkey wallet.");
    }
  }

  async function recoverPasskeyWallet() {
    try {
      const { client } = await makeClient();
      const res = await client.recoverFromPasskey({});
      passkeyWallet.value = res;
      passkeyAddress.value = res.address;
      if (import.meta.client) {
        localStorage.setItem("alarina.wallet.address", res.address);
      }
      return res;
    } catch (e: any) {
      throw normalizeWalletError(e, "Could not sign in with passkey.");
    }
  }

  async function quoteActivationCelo(
    token: `0x${string}`,
    priceMicro: bigint,
    knownAddr?: `0x${string}` | null,
  ): Promise<{ wei: bigint; formatted: string; activated: boolean } | null> {
    const targetAddr = passkeyWallet.value?.address || knownAddr || passkeyAddress.value;
    if (!targetAddr) return null;

    const activated = await readWalletActivated(targetAddr);
    if (activated) {
      return { wei: 0n, formatted: "0.00", activated: true };
    }

    if (!passkeyWallet.value) {
      // Wallet is unactivated and locked: quote needs passkeyWallet signer; return fallback estimate indicator if unavailable
      return null;
    }

    const { altana, client } = await makeClient();
    const dummy = altana.signerFromPrivateKey(("0x" + "11".repeat(32)) as `0x${string}`);
    const q = await client.quoteGrantSession({
      wallet: passkeyWallet.value,
      signer: passkeyWallet.value.signer,
      sessionSigner: dummy,
      register: false,
      permissions: {
        calls: [],
        spend: [{ token, limit: priceMicro, period: "week" }],
      },
      expiry: Math.floor(Date.now() / 1000) + 7 * 86400,
    } as any);

    for (const line of (q as any)?.lines || []) {
      const lineValue = BigInt(line.value || "0");
      if (lineValue > 0n) {
        const needed = BigInt(line.needed || "0");
        const wei = needed > 0n ? needed : lineValue;
        return { wei, formatted: Number(formatUnits(wei, 18)).toFixed(2), activated: false };
      }
      const needed = BigInt(line.needed || "0");
      if (needed > 0n) {
        return { wei: needed, formatted: Number(formatUnits(needed, 18)).toFixed(2), activated: false };
      }
      const m = String(line.reason || "").match(/needs about ([0-9.]+)\s*(S-)?CELO/i);
      if (m) {
        const num = Number(m[1]);
        return {
          wei: BigInt(Math.ceil(num * 1e6)) * 10n ** 12n,
          formatted: num.toFixed(2),
          activated: false,
        };
      }
    }
    return { wei: 0n, formatted: "0.00", activated: false };
  }

  async function grantBoundedSession(
    exportedKey: `0x${string}`,
    token: `0x${string}`,
    priceMicro: bigint,
    onProgress?: (stage: "session" | "allowance") => void,
  ) {
    if (!passkeyWallet.value) throw new Error("Sign in with your passkey wallet first.");
    const { altana, client } = await makeClient();
    const sessionSigner = altana.signerFromPrivateKey(exportedKey);
    const expiry = Math.floor(Date.now() / 1000) + 7 * 86400;

    try {
      onProgress?.("session");
      const session = await client.grantSession({
        wallet: passkeyWallet.value,
        signer: passkeyWallet.value.signer,
        sessionSigner,
        register: false,
        x402Tokens: [token],
        permissions: {
          calls: [],
          spend: [{ token, limit: priceMicro, period: "week" }],
        },
        expiry,
      } as any);

      // Persist session immediately so even if Permit2 approval is cancelled, user can still revoke it
      activeSession.value = session;
      saveNonSecretSession(passkeyWallet.value.address, session.publicKey, expiry);

      onProgress?.("allowance");
      await client.approveTokenForPermit2({
        wallet: passkeyWallet.value,
        signer: passkeyWallet.value.signer,
        token,
        amount: priceMicro,
      });

      return session;
    } catch (e: any) {
      throw normalizeWalletError(e, "Could not set spending permission.");
    }
  }

  async function setSpendingLimit(token: `0x${string}`, amountMicro: bigint) {
    if (!passkeyWallet.value) throw new Error("Sign in with your passkey first.");
    try {
      const { client } = await makeClient();
      return await client.approveTokenForPermit2({
        wallet: passkeyWallet.value,
        signer: passkeyWallet.value.signer,
        token,
        amount: amountMicro,
      });
    } catch (e: any) {
      throw normalizeWalletError(e, "Could not update spending limit.");
    }
  }

  async function signPaymentHeader(requirement: any) {
    if (!activeSession.value) throw new Error("No active spending session.");
    const { altana, chain } = await makeClient();
    const signed = await (altana as any).signX402Payment(activeSession.value, requirement, {
      network: chain,
    });
    return typeof signed === "string" ? signed : signed.header;
  }

  async function revokeSpendingPermission() {
    if (!passkeyWallet.value) throw new Error("Sign in with your passkey first.");
    const { client } = await makeClient();
    const saved = loadSavedSessionKey(passkeyWallet.value.address);
    const sessionOrKey = activeSession.value || saved?.publicKey;
    if (!sessionOrKey) {
      throw new Error("No active spending permission found for this wallet.");
    }
    try {
      const res = await client.revokeSession({
        wallet: passkeyWallet.value,
        signer: passkeyWallet.value.signer,
        session: sessionOrKey,
      });
      activeSession.value = null;
      if (import.meta.client) {
        localStorage.removeItem(`alarina.session.${passkeyWallet.value.address.toLowerCase()}`);
      }
      return res;
    } catch (e: any) {
      throw normalizeWalletError(e, "Could not revoke spending permission.");
    }
  }

  async function zeroSpendingLimit(token?: `0x${string}`) {
    if (!passkeyWallet.value) throw new Error("Sign in with your passkey first.");
    try {
      const { client } = await makeClient();
      const target = token || chainConfig.value.usdc;
      return await client.approveTokenForPermit2({
        wallet: passkeyWallet.value,
        signer: passkeyWallet.value.signer,
        token: target,
        amount: 0n,
      });
    } catch (e: any) {
      throw normalizeWalletError(e, "Could not clear token limit.");
    }
  }

  async function zeroAllSpendingLimits(allowances: { usdc: bigint; usdt: bigint }) {
    if (!passkeyWallet.value) throw new Error("Sign in with your passkey first.");
    const targets: `0x${string}`[] = [];
    if (allowances.usdc > 0n) targets.push(chainConfig.value.usdc);
    if (allowances.usdt > 0n) targets.push(chainConfig.value.usdt);
    for (const token of targets) {
      await zeroSpendingLimit(token);
    }
    return targets.length;
  }

  function buildTransferCall(asset: "usdc" | "usdt" | "celo", to: `0x${string}`, amountRaw: bigint) {
    if (asset === "celo") {
      return { to, value: amountRaw };
    }
    const tokenAddr = asset === "usdc" ? chainConfig.value.usdc : chainConfig.value.usdt;
    return {
      to: tokenAddr,
      value: 0n,
      data: encodeFunctionData({
        abi: TRANSFER_ABI,
        functionName: "transfer",
        args: [to, amountRaw],
      }),
    };
  }

  async function quoteWithdraw(opts: { asset: "usdc" | "usdt" | "celo"; to: `0x${string}`; amountRaw: bigint }) {
    if (!passkeyWallet.value) return null;
    const { client } = await makeClient();
    const call = buildTransferCall(opts.asset, opts.to, opts.amountRaw);
    return await client.quoteExecute({
      wallet: passkeyWallet.value,
      signer: passkeyWallet.value.signer,
      calls: call,
    } as any);
  }

  async function withdrawFunds(opts: { asset: "usdc" | "usdt" | "celo"; to: `0x${string}`; amountRaw: bigint }) {
    if (!passkeyWallet.value) throw new Error("Sign in with your passkey first.");
    try {
      const { client } = await makeClient();
      const call = buildTransferCall(opts.asset, opts.to, opts.amountRaw);
      return await client.execute({
        wallet: passkeyWallet.value,
        signer: passkeyWallet.value.signer,
        calls: call,
      });
    } catch (e: any) {
      throw normalizeWalletError(e, "Withdrawal did not complete.");
    }
  }

  return {
    createPasskeyWallet,
    recoverPasskeyWallet,
    quoteActivationCelo,
    grantBoundedSession,
    setSpendingLimit,
    signPaymentHeader,
    revokeSpendingPermission,
    zeroSpendingLimit,
    zeroAllSpendingLimits,
    quoteWithdraw,
    withdrawFunds,
  };
}
