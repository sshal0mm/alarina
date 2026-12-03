export interface ErrorEntry {
  code: string;
  httpStatus: string;
  plainMessage: string;
  nextAction: string;
}

/**
 * Exact error codes emitted by `crates/alarina-core/src/checkout.rs` and `crates/alarina-server/src/routes.rs`.
 */
export const ERROR_CATALOG: readonly ErrorEntry[] = [
  {
    code: "INVALID_JSON",
    httpStatus: "400",
    plainMessage: "The checkout request could not be read.",
    nextAction: "Refresh the page and try again.",
  },
  {
    code: "MISSING_RECIPIENT",
    httpStatus: "400",
    plainMessage: "Please enter the account that should receive this code.",
    nextAction: "Enter your account handle or ID.",
  },
  {
    code: "OFFER_NOT_FOUND",
    httpStatus: "404",
    plainMessage: "This plan is not available right now.",
    nextAction: "Return to the store to pick an active plan.",
  },
  {
    code: "SELF_HEADERS_REQUIRED",
    httpStatus: "401",
    plainMessage: "Your verification signature was missing from the request.",
    nextAction: "Scan again in the Self app and retry.",
  },
  {
    code: "SELF_GATE_REJECTED",
    httpStatus: "401 / 403 / 503",
    plainMessage: "We could not confirm your verification for this wallet.",
    nextAction: "Make sure you verified with this same wallet, or scan again.",
  },
  {
    code: "LAUNCH_ALREADY_CLAIMED",
    httpStatus: "403",
    plainMessage: "You have already used your launch price with this seller.",
    nextAction: "Switch to Standard wallet price to buy another pass.",
  },
  {
    code: "OUT_OF_STOCK",
    httpStatus: "503",
    plainMessage: "Sold out just now. You have not been charged.",
    nextAction: "Pick another plan or check back shortly.",
  },
  {
    code: "FULFILLMENT_ERROR",
    httpStatus: "500",
    plainMessage: "Payment went through, but we could not finish issuing the code.",
    nextAction: "Save your transaction link and contact support for manual fulfillment or refund.",
  },
] as const;

export function formatError(code?: string | null, rawError?: string | null): { message: string; action: string; code: string } {
  const c = (code || "").trim();
  const raw = (rawError || "").toLowerCase();

  if (raw.includes("does not own") || raw.includes("mismatch")) {
    return {
      code: c || "SELF_GATE_REJECTED",
      message: "This wallet is not the one you verified with.",
      action: "Sign in with the passkey wallet you scanned with, or scan again.",
    };
  }
  if (raw.includes("transfer_from_failed") || raw.includes("allowance") || raw.includes("spend")) {
    return {
      code: c || "LIMIT_EXCEEDED",
      message: "This payment is above your spending limit.",
      action: "Raise your spending limit in Account and try again.",
    };
  }
  if (raw.includes("replayed")) {
    return {
      code: c || "REPLAYED",
      message: "That payment signature was already used.",
      action: "Sign a fresh payment and try again.",
    };
  }

  const found = ERROR_CATALOG.find((e) => e.code === c);
  if (found) {
    return { code: found.code, message: found.plainMessage, action: found.nextAction };
  }
  return {
    code: c || "UNKNOWN_ERROR",
    message: "Something went wrong. You have not been charged unless you see a transaction link.",
    action: "Try again, or switch payment method.",
  };
}

/** Normalizes noisy MetaMask/viem/WebAuthn/AppKit errors into clean buyer copy. */
export function normalizeWalletError(
  err: any,
  fallbackMessage = "Wallet request did not complete.",
): { code: string; message: string; action?: string } {
  if (err && typeof err === "object" && typeof err.code === "string" && typeof err.message === "string" && err.action) {
    return { code: err.code, message: err.message, action: err.action };
  }

  const numCode = err?.code ?? err?.cause?.code;
  const name = String(err?.name || err?.cause?.name || "");
  const raw = String(err?.shortMessage || err?.message || "");
  const low = raw.toLowerCase();

  if (numCode === 4001 || name === "UserRejectedRequestError" || low.includes("user rejected") || low.includes("user denied")) {
    return {
      code: "USER_REJECTED",
      message: "Request cancelled in your wallet. Nothing was charged.",
      action: "Try again when you are ready to approve.",
    };
  }
  if (numCode === -32002) {
    return {
      code: "WALLET_PENDING",
      message: "Your wallet already has a pending prompt waiting.",
      action: "Open your wallet extension or app to approve or dismiss it.",
    };
  }
  if (name === "NotAllowedError" || low.includes("notallowederror") || low.includes("ceremony was aborted")) {
    return {
      code: "PASSKEY_CANCELLED",
      message: "Passkey prompt was cancelled or timed out.",
      action: "Try again and confirm with Face ID, Touch ID, or your device PIN.",
    };
  }
  if (err?.code === "WALLET_CLOSED") {
    return {
      code: "WALLET_CLOSED",
      message: "Wallet connection was closed.",
      action: "Select a wallet to continue.",
    };
  }

  // Strip verbose viem argument blocks if present
  const firstLine = raw.split(/\n/)[0]?.trim() || fallbackMessage;
  return {
    code: typeof err?.code === "string" ? err.code : "WALLET_ERROR",
    message: firstLine.length > 180 ? `${firstLine.slice(0, 177)}…` : firstLine,
    action: typeof err?.action === "string" ? err.action : undefined,
  };
}
