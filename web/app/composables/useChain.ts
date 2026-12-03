import { createPublicClient, http, parseAbi, decodeEventLog, padHex } from "viem";

const ERC20_ABI = parseAbi([
  "function allowance(address owner, address spender) view returns (uint256)",
  "function balanceOf(address owner) view returns (uint256)",
  "event Transfer(address indexed from, address indexed to, uint256 value)",
]);

const KEYSTORE_ABI = parseAbi([
  "function getKeys(address user) view returns (bytes32[])",
]);

const CANONICAL_SPENDER = "0x000000000022D473030F116dDEE9F6B43aC78BA3" as const;

export function useChain() {
  const { chainConfig, network } = useAlarina();

  function getClient() {
    return createPublicClient({
      transport: http(chainConfig.value.rpcUrl),
    });
  }

  async function readAllowances(owner: `0x${string}`) {
    const client = getClient();
    const [usdc, usdt] = await Promise.all([
      client
        .readContract({
          address: chainConfig.value.usdc,
          abi: ERC20_ABI,
          functionName: "allowance",
          args: [owner, CANONICAL_SPENDER],
        })
        .catch(() => 0n),
      client
        .readContract({
          address: chainConfig.value.usdt,
          abi: ERC20_ABI,
          functionName: "allowance",
          args: [owner, CANONICAL_SPENDER],
        })
        .catch(() => 0n),
    ]);
    return { usdc, usdt };
  }

  async function readBalances(owner: `0x${string}`) {
    const client = getClient();
    const [celo, usdc, usdt] = await Promise.all([
      client.getBalance({ address: owner }).catch(() => 0n),
      client
        .readContract({
          address: chainConfig.value.usdc,
          abi: ERC20_ABI,
          functionName: "balanceOf",
          args: [owner],
        })
        .catch(() => 0n),
      client
        .readContract({
          address: chainConfig.value.usdt,
          abi: ERC20_ABI,
          functionName: "balanceOf",
          args: [owner],
        })
        .catch(() => 0n),
    ]);
    return { celo, usdc, usdt };
  }

  /**
   * True when the Altana KeyStore already holds an admin key for this wallet address.
   * When true, actions can pay gas in USDC/USDT without the one-time CELO setup fee.
   */
  async function readWalletActivated(walletAddr: `0x${string}`): Promise<boolean> {
    try {
      const altana = await import("@altananetwork/sdk");
      const net = network.value === "celo" ? altana.CELO : altana.CELO_SEPOLIA;
      const client = getClient();
      const keys = (await client.readContract({
        address: net.keyStore as `0x${string}`,
        abi: KEYSTORE_ABI,
        functionName: "getKeys",
        args: [walletAddr],
      })) as readonly `0x${string}`[];
      return Array.isArray(keys) && keys.length > 0;
    } catch {
      return false;
    }
  }

  async function readSelfStatus(agentAddr: `0x${string}`) {
    const selfSdk = await import("@selfxyz/agent-sdk");
    const net = selfSdk.NETWORKS[chainConfig.value.selfNetwork];
    const client = getClient();
    const keyBytes32 = padHex(agentAddr, { size: 32 });
    const abi = parseAbi(selfSdk.REGISTRY_ABI as unknown as string[]);

    const agentId = (await client.readContract({
      address: net.registryAddress as `0x${string}`,
      abi,
      functionName: "getAgentId",
      args: [keyBytes32],
    })) as bigint;

    if (!agentId || agentId === 0n) {
      return { registered: false as const, agentId: 0n, fresh: false, expiresAt: 0n };
    }

    const [fresh, expiresAt] = (await Promise.all([
      client.readContract({
        address: net.registryAddress as `0x${string}`,
        abi,
        functionName: "isProofFresh",
        args: [agentId],
      }),
      client.readContract({
        address: net.registryAddress as `0x${string}`,
        abi,
        functionName: "proofExpiresAt",
        args: [agentId],
      }),
    ])) as [boolean, bigint];

    return {
      registered: true as const,
      agentId,
      fresh,
      expiresAt,
      registryAddress: net.registryAddress,
    };
  }

  async function readHumanSelfAgents(humanAddr: `0x${string}`) {
    try {
      const selfSdk = await import("@selfxyz/agent-sdk");
      if (typeof (selfSdk as any).getAgentsForHuman !== "function") return null;
      return await (selfSdk as any).getAgentsForHuman(humanAddr, {
        network: chainConfig.value.selfNetwork,
      });
    } catch {
      return null;
    }
  }

  async function fetchTxAndTransfers(txHash: `0x${string}`) {
    const client = getClient();
    let input = "0x";
    let from = "";
    let to = "";

    // Celo blocks can carry CIP-64 (0x7b) or OP deposit (0x7e) txs; fall back to raw RPC if viem decode fails
    try {
      const tx = await client.getTransaction({ hash: txHash });
      input = tx.input;
      from = tx.from;
      to = tx.to || "";
    } catch {
      const rawTx = (await client.request({
        method: "eth_getTransactionByHash",
        params: [txHash],
      })) as any;
      if (!rawTx) throw new Error("Transaction not found on this network.");
      input = rawTx.input || "0x";
      from = rawTx.from || "";
      to = rawTx.to || "";
    }

    const receipt = (await client.request({
      method: "eth_getTransactionReceipt",
      params: [txHash],
    })) as any;

    const transfers: Array<{ token: string; symbol: string; from: string; to: string; amountFormatted: string }> = [];
    for (const log of receipt?.logs || []) {
      try {
        const decoded = decodeEventLog({
          abi: ERC20_ABI,
          data: log.data,
          topics: log.topics,
        });
        if (decoded.eventName === "Transfer") {
          const addrLower = String(log.address).toLowerCase();
          const symbol =
            addrLower === chainConfig.value.usdc.toLowerCase()
              ? "USDC"
              : addrLower === chainConfig.value.usdt.toLowerCase()
                ? "USDT"
                : "Token";
          const val = Number(decoded.args.value) / 1_000_000;
          transfers.push({
            token: log.address,
            symbol,
            from: decoded.args.from,
            to: decoded.args.to,
            amountFormatted: `${val.toFixed(2)} ${symbol}`,
          });
        }
      } catch {
        // non-Transfer log
      }
    }

    return {
      txHash,
      from,
      to,
      input,
      status: receipt?.status === "0x1" ? "Confirmed" : receipt ? "Reverted" : "Pending",
      blockNumber: receipt?.blockNumber ? parseInt(receipt.blockNumber, 16) : null,
      transfers,
    };
  }

  return {
    readAllowances,
    readBalances,
    readWalletActivated,
    readSelfStatus,
    readHumanSelfAgents,
    fetchTxAndTransfers,
  };
}
