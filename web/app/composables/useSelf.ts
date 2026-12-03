import { privateKeyToAccount } from "viem/accounts";

export function useSelf() {
  const { chainConfig, saveTabAgentKey } = useAlarina();

  async function startSmartwalletScan(humanAddress: `0x${string}`) {
    const selfSdk = await import("@selfxyz/agent-sdk");
    const session = await selfSdk.requestRegistration({
      mode: "smartwallet",
      network: chainConfig.value.selfNetwork,
      humanAddress,
    } as any);
    return {
      session,
      scanUrl: (session as any).scanUrl as string | undefined,
      deepLink: (session as any).deepLink as string | undefined,
      humanInstructions: ((session as any).humanInstructions || []) as string[],
      timeRemainingMs: Number((session as any).timeRemainingMs || 300_000),
      agentAddress: (session as any).agentAddress as `0x${string}` | undefined,
    };
  }

  async function waitAndExportKey(session: any, walletAddress: `0x${string}`) {
    await session.waitForCompletion();
    const exported = await session.exportKey();
    const rawKey = (typeof exported === "string" ? exported : exported?.privateKey) as `0x${string}`;
    if (!rawKey || !rawKey.startsWith("0x")) {
      throw new Error("Could not export your agent key after verification.");
    }
    const acct = privateKeyToAccount(rawKey);
    saveTabAgentKey(rawKey, acct.address, walletAddress);
    return { privateKey: rawKey, agentAddress: acct.address };
  }

  /**
   * Builds fresh Self request headers right before the paid launch request.
   */
  async function buildSignedHeaders(
    privateKey: `0x${string}`,
    method: string,
    pathAndQuery: string,
    rawBody: string,
  ): Promise<Record<string, string>> {
    const selfSdk = await import("@selfxyz/agent-sdk");
    const ts = String(Date.now());
    const msgHex = selfSdk.computeSigningMessage(ts, method, pathAndQuery, rawBody) as `0x${string}`;
    const acct = privateKeyToAccount(privateKey);
    const sig = await acct.signMessage({ message: { raw: msgHex } });
    return {
      "x-self-agent-address": acct.address,
      "x-self-agent-signature": sig,
      "x-self-agent-timestamp": ts,
    };
  }

  return {
    startSmartwalletScan,
    waitAndExportKey,
    buildSignedHeaders,
  };
}
