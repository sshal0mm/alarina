import type { Offer } from "./useAlarina";
import { getSeller } from "~/data/sellers";
import { formatError, normalizeWalletError } from "~/utils/errors";

export interface CheckoutReceipt {
  voucherCode: string;
  txHash: string;
  orderId: string;
  offerId: string;
  tier: string;
}

async function safeJson(res: Response) {
  try {
    return await res.json();
  } catch {
    return null;
  }
}

export function useCheckout() {
  const { apiBase, chainConfig, exportedAgentKey, loadAll, saveReceipt } = useAlarina();
  const { signPaymentHeader } = useAltana();
  const { buildSignedHeaders } = useSelf();
  const { readBalances } = useChain();
  const walletKit = useWalletKit();

  function persistPaidOrder(offer: Offer, recipientRef: string, order: any, tier: "launch" | "standard"): CheckoutReceipt {
    const seller = getSeller(offer.merchant);
    const receipt: CheckoutReceipt = {
      voucherCode: order.voucherCode || (order.status === "pending" ? "PENDING_CONFIRMATION" : ""),
      txHash: order.txHash,
      orderId: order.orderId,
      offerId: order.offerId,
      tier: order.tier,
    };
    saveReceipt({
      ...receipt,
      offerName: offer.name,
      merchant: offer.merchant,
      recipientRef: recipientRef.trim(),
      priceUsd: tier === "launch" ? offer.launchPriceUsd : offer.standardPriceUsd,
      redeemUrl: seller?.redeemUrl,
      savedAt: Date.now(),
    });
    return receipt;
  }

  async function pollPendingOrder(orderId: string, fallbackOrder: any) {
    for (let i = 0; i < 10; i++) {
      await new Promise((r) => setTimeout(r, 2000));
      const res = await safeJson(await fetch(`${apiBase.value}/api/orders/id/${orderId}`));
      const ord = res?.order;
      if (ord?.status === "confirmed" && ord?.voucherCode) return ord;
      if (ord?.status === "failed") {
        throw formatError("SETTLEMENT_REVERTED", "Transaction reverted on Celo. No funds were taken.");
      }
    }
    return fallbackOrder;
  }

  async function payVerifiedLaunch(
    offer: Offer,
    recipientRef: string,
    selectedToken: `0x${string}`,
  ): Promise<CheckoutReceipt> {
    if (!exportedAgentKey.value) {
      throw {
        code: "SELF_HEADERS_REQUIRED",
        message: "Complete the Self passport scan first.",
        action: "Scan with the Self app in Stage 2 to continue.",
      };
    }
    const path = "/api/checkout/launch";
    const url = `${apiBase.value}${path}`;
    const rawBody = JSON.stringify({ offerId: offer.id, recipientRef: recipientRef.trim() });

    // 1. Plain POST -> HTTP 402 challenge (no Self headers yet, so replay cache stays untouched)
    const r402 = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: rawBody,
    });
    const challenge = await safeJson(r402);
    if (r402.status !== 402 || !challenge) {
      throw formatError(challenge?.code, challenge?.error);
    }

    const req =
      (challenge.accepts || []).find(
        (a: any) =>
          a.extra?.assetTransferMethod === "permit2-exact" &&
          String(a.asset).toLowerCase() === selectedToken.toLowerCase(),
      ) || (challenge.accepts || []).find((a: any) => a.extra?.assetTransferMethod === "permit2-exact");
    if (!req) {
      throw formatError("NO_PAYMENT_OPTION", "No compatible payment option returned.");
    }

    // 2. Sign payment with active session
    const xPayHeader = await signPaymentHeader(req);

    // 3. Build fresh Self headers over the EXACT rawBody string
    const selfHeaders = await buildSignedHeaders(exportedAgentKey.value, "POST", path, rawBody);

    // 4. Send single paid request with X-PAYMENT + fresh Self headers
    const rPaid = await fetch(url, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-PAYMENT": xPayHeader,
        ...selfHeaders,
      },
      body: rawBody,
    });
    const paid = await safeJson(rPaid);
    if ((rPaid.status !== 200 && rPaid.status !== 202) || !paid?.order) {
      throw formatError(paid?.code, paid?.error);
    }

    const finalOrder =
      rPaid.status === 202 ? await pollPendingOrder(paid.order.orderId, paid.order) : paid.order;
    const receipt = persistPaidOrder(offer, recipientRef, finalOrder, "launch");
    void loadAll();
    return receipt;
  }

  async function payWithDirectWallet(
    offer: Offer,
    recipientRef: string,
    opts?: { tier?: "launch" | "standard"; selfAgentKey?: `0x${string}` | null },
  ): Promise<CheckoutReceipt> {
    const tier = opts?.tier ?? "standard";
    const selfKey = opts?.selfAgentKey ?? null;
    if (tier === "launch" && !selfKey) {
      throw {
        code: "SELF_HEADERS_REQUIRED",
        message: "Complete the Self passport scan first.",
        action: "Scan with the Self app to unlock the verified launch price.",
      };
    }

    const eth = (window as any).ethereum;
    const useKit = walletKit.enabled.value;
    if (!useKit && !eth) {
      throw {
        code: "NO_WALLET",
        message: "No wallet found in this browser.",
        action: "Open this page in MetaMask, Rabby, or MiniPay.",
      };
    }

    let acct: `0x${string}`;
    try {
      if (useKit) {
        acct = await walletKit.connect();
        await walletKit.ensureChain(chainConfig.value.chainId);
      } else {
        const accounts = (await eth.request({ method: "eth_requestAccounts" })) as `0x${string}`[];
        if (!accounts[0]) throw { code: "NO_ACCOUNT", message: "No wallet account selected." };
        acct = accounts[0];
        const targetHex = `0x${chainConfig.value.chainId.toString(16)}`;
        try {
          await eth.request({ method: "wallet_switchEthereumChain", params: [{ chainId: targetHex }] });
        } catch (swErr: any) {
          if (swErr?.code === 4902) {
            await eth.request({
              method: "wallet_addEthereumChain",
              params: [
                {
                  chainId: targetHex,
                  chainName: chainConfig.value.chainId === 42220 ? "Celo Mainnet" : "Celo Sepolia",
                  nativeCurrency: { name: "CELO", symbol: "CELO", decimals: 18 },
                  rpcUrls: [chainConfig.value.rpcUrl],
                  blockExplorerUrls: [chainConfig.value.explorerBase],
                },
              ],
            });
          } else {
            throw swErr;
          }
        }
      }
    } catch (e: any) {
      throw normalizeWalletError(e, "Could not connect your wallet on Celo.");
    }

    // Pre-sign balance check before asking for an EIP-712 signature
    const bals = await readBalances(acct);
    const price = BigInt(tier === "launch" ? offer.launchPriceMicro : offer.standardPriceMicro);
    const priceUsd = tier === "launch" ? offer.launchPriceUsd : offer.standardPriceUsd;
    if (bals.usdc < price && bals.usdt < price) {
      throw {
        code: "INSUFFICIENT_BALANCE",
        message: `Not enough USDC or USDT on Celo in ${acct.slice(0, 6)}…${acct.slice(-4)}.`,
        action: `Add at least $${priceUsd} USDC or USDT on Celo and try again.`,
      };
    }

    const preferredToken = bals.usdc >= price ? chainConfig.value.usdc : chainConfig.value.usdt;

    const path = tier === "launch" ? "/api/checkout/launch" : "/api/checkout/standard";
    const url = `${apiBase.value}${path}`;
    const rawBody = JSON.stringify({ offerId: offer.id, recipientRef: recipientRef.trim() });

    const r402 = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: rawBody,
    });
    const challenge = await safeJson(r402);
    if (r402.status !== 402 || !challenge) {
      throw formatError(challenge?.code, challenge?.error);
    }

    const accepted =
      (challenge.accepts || []).find(
        (a: any) =>
          a.extra?.assetTransferMethod === "eip3009" &&
          String(a.asset).toLowerCase() === preferredToken.toLowerCase(),
      ) || (challenge.accepts || []).find((a: any) => a.extra?.assetTransferMethod === "eip3009");

    if (!accepted) {
      throw formatError("NO_WALLET_OPTION", "Direct wallet payment option unavailable.");
    }

    const nowSec = Math.floor(Date.now() / 1000);
    const nonceBytes = crypto.getRandomValues(new Uint8Array(32));
    const nonceHex = "0x" + Array.from(nonceBytes).map((b) => b.toString(16).padStart(2, "0")).join("");

    const typed = {
      types: {
        EIP712Domain: [
          { name: "name", type: "string" },
          { name: "version", type: "string" },
          { name: "chainId", type: "uint256" },
          { name: "verifyingContract", type: "address" },
        ],
        TransferWithAuthorization: [
          { name: "from", type: "address" },
          { name: "to", type: "address" },
          { name: "value", type: "uint256" },
          { name: "validAfter", type: "uint256" },
          { name: "validBefore", type: "uint256" },
          { name: "nonce", type: "bytes32" },
        ],
      },
      primaryType: "TransferWithAuthorization",
      domain: {
        name: accepted.extra.name,
        version: accepted.extra.version,
        chainId: Number(String(accepted.network).split(":")[1]),
        verifyingContract: accepted.asset,
      },
      message: {
        from: acct,
        to: accepted.payTo,
        value: accepted.amount,
        validAfter: String(nowSec - 60),
        validBefore: String(nowSec + 300),
        nonce: nonceHex,
      },
    };

    let signature: `0x${string}`;
    try {
      signature = useKit
        ? await walletKit.signTypedData({
            domain: typed.domain as never,
            types: { TransferWithAuthorization: typed.types.TransferWithAuthorization },
            primaryType: "TransferWithAuthorization",
            message: {
              from: acct,
              to: typed.message.to,
              value: BigInt(typed.message.value),
              validAfter: BigInt(typed.message.validAfter),
              validBefore: BigInt(typed.message.validBefore),
              nonce: typed.message.nonce,
            },
          })
        : await eth.request({ method: "eth_signTypedData_v4", params: [acct, JSON.stringify(typed)] });
    } catch (e: any) {
      throw normalizeWalletError(e, "Wallet signature was not completed.");
    }

    const xPay = btoa(
      JSON.stringify({
        x402Version: 2,
        scheme: "exact",
        network: accepted.network,
        payload: { from: acct, signature, authorization: typed.message },
        accepted,
      }),
    );

    const selfHeaders =
      tier === "launch" && selfKey ? await buildSignedHeaders(selfKey, "POST", path, rawBody) : {};

    const rPaid = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-PAYMENT": xPay, ...selfHeaders },
      body: rawBody,
    });
    const paid = await safeJson(rPaid);
    if ((rPaid.status !== 200 && rPaid.status !== 202) || !paid?.order) {
      throw formatError(paid?.code, paid?.error);
    }

    const finalOrder =
      rPaid.status === 202 ? await pollPendingOrder(paid.order.orderId, paid.order) : paid.order;
    const receipt = persistPaidOrder(offer, recipientRef, finalOrder, tier);
    void loadAll();
    return receipt;
  }

  async function enableAutoRenew(opts: {
    walletAddress: string;
    agentAddress: string;
    sessionPrivateKey: string;
    expiry: number;
    offerId: string;
    recipientRef: string;
    intervalSecs?: number;
    maxRenewals?: number;
  }) {
    const sessRes = await safeJson(
      await fetch(`${apiBase.value}/api/sessions`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          walletAddress: opts.walletAddress,
          agentAddress: opts.agentAddress,
          sessionPrivateKey: opts.sessionPrivateKey,
          expiry: opts.expiry,
        }),
      }),
    );
    if (!sessRes?.ok || !sessRes?.sessionToken) {
      throw formatError("SESSION_REGISTER_FAILED", sessRes?.error || "Could not register auto-renew session.");
    }
    const renRes = await safeJson(
      await fetch(`${apiBase.value}/api/renewals`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          sessionToken: sessRes.sessionToken,
          offerId: opts.offerId,
          recipientRef: opts.recipientRef.trim(),
          intervalSecs: opts.intervalSecs ?? 259200,
          maxRenewals: opts.maxRenewals ?? 3,
        }),
      }),
    );
    if (!renRes?.ok || !renRes?.schedule) {
      throw formatError("RENEWAL_SCHEDULE_FAILED", renRes?.error || "Could not schedule auto-renewal.");
    }
    return { sessionToken: sessRes.sessionToken as string, schedule: renRes.schedule };
  }

  return {
    payVerifiedLaunch,
    payWithDirectWallet,
    enableAutoRenew,
  };
}
