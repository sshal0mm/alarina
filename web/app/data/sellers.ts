export interface SellerProfile {
  id: string;
  name: string;
  initials: string;
  logo: string;
  tagline: string;
  description: string;
  recipientLabel: string;
  recipientPlaceholder: string;
  redemptionSteps: string[];
  redeemUrl: string;
  pricingUrl?: string;
  websiteUrl: string;
  offerIds: string[];
  telegramUrl?: string;
}

export interface OfferPerks {
  subtitle: string;
  badge?: string;
  highlights: string[];
  fullPerks: string[];
}

export const SELLERS: readonly SellerProfile[] = [
  {
    id: "nullbot",
    name: "NullBot",
    initials: "NB",
    logo: "/sellers/nullbot.png",
    tagline: "Automated NFT minting, wallet tracking, and OpenSea tools on Telegram and web.",
    description:
      "NullBot lets you schedule NFT mints, mirror whale wallets, track collections, and manage multiple wallets across Ethereum, Base, and more. Buy a 30-day pass here in USDC or USDT on Celo, get a gift code instantly, and redeem it on app.nullbot.io.",
    recipientLabel: "Your NullBot account (Telegram @handle or numeric ID) to attach to the receipt:",
    recipientPlaceholder: "@yourhandle or 123456789",
    redemptionSteps: [
      "Copy the gift code from your Alárìnà receipt.",
      "Open the NullBot dashboard at app.nullbot.io and sign in.",
      "Choose Redeem code and paste it.",
      "Your 30-day plan starts right away.",
    ],
    redeemUrl: "https://app.nullbot.io",
    pricingUrl: "https://app.nullbot.io/pricing",
    websiteUrl: "https://nullbot.io",
    telegramUrl: "https://t.me/nullnft_bot",
    offerIds: [
      "nullbot-pro-3d",
      "nullbot-pro-30d",
      "nullbot-max-30d",
      "nullbot-elite-30d",
      "nullbot-prime-30d",
    ],
  },
] as const;

/**
 * Exact plan limits and tools from app.nullbot.io/pricing.
 */
export const OFFER_PERKS: Record<string, OfferPerks> = {
  "nullbot-pro-3d": {
    subtitle: "Fast 3-day launch pass",
    badge: "Auto-renew ready",
    highlights: [
      "Full NullBot Pro limits for 3 days",
      "0-CELO gasless wallet or Altana auto-renew",
      "2 scheduled mint jobs · 5 copy-mint mirrors",
      "Instant redeemable gift code on app.nullbot.io",
    ],
    fullPerks: [
      "3-day full NullBot Pro activation",
      "2 scheduled mint jobs",
      "5 copy mint mirrors",
      "5 collection & 5 whale trackers",
      "5 wallets (2 per job)",
      "OpenSea tools + disperse, consolidate & sweep",
    ],
  },
  "nullbot-pro-30d": {
    subtitle: "Best for getting started",
    highlights: [
      "2 scheduled mint jobs · 5 copy-mint mirrors",
      "5 collection trackers · 5 whale trackers",
      "5 wallets (2 per job)",
      "OpenSea tools + disperse, consolidate & sweep",
    ],
    fullPerks: [
      "2 scheduled mint jobs",
      "5 copy mint mirrors",
      "5 collection trackers",
      "5 whale trackers",
      "5 wallets",
      "2 wallets per job",
      "OpenSea marketplace",
      "Disperse, consolidate, and sweep",
    ],
  },
  "nullbot-max-30d": {
    subtitle: "For regular minters",
    badge: "Most used",
    highlights: [
      "5 scheduled mint jobs · 10 copy-mint mirrors",
      "10 collection trackers · 10 whale trackers",
      "20 wallets (5 per job)",
      "OpenSea tools + disperse, consolidate & sweep",
    ],
    fullPerks: [
      "5 scheduled mint jobs",
      "10 copy mint mirrors",
      "10 collection trackers",
      "10 whale trackers",
      "20 wallets",
      "5 wallets per job",
      "OpenSea marketplace",
      "Disperse, consolidate, and sweep",
    ],
  },
  "nullbot-elite-30d": {
    subtitle: "For larger operations",
    highlights: [
      "15 scheduled mint jobs · 25 copy-mint mirrors",
      "20 collection trackers · 25 whale trackers",
      "50 wallets (10 per job)",
      "OpenSea tools + disperse, consolidate & sweep",
    ],
    fullPerks: [
      "15 scheduled mint jobs",
      "25 copy mint mirrors",
      "20 collection trackers",
      "25 whale trackers",
      "50 wallets",
      "10 wallets per job",
      "OpenSea marketplace",
      "Disperse, consolidate, and sweep",
    ],
  },
  "nullbot-prime-30d": {
    subtitle: "For high-volume operations",
    highlights: [
      "25 scheduled mint jobs · 40 copy-mint mirrors",
      "30 collection trackers · 40 whale trackers",
      "100 wallets (20 per job)",
      "OpenSea tools + disperse, consolidate & sweep",
    ],
    fullPerks: [
      "25 scheduled mint jobs",
      "40 copy mint mirrors",
      "30 collection trackers",
      "40 whale trackers",
      "100 wallets",
      "20 wallets per job",
      "OpenSea marketplace",
      "Disperse, consolidate, and sweep",
    ],
  },
};

export function getSeller(id: string): SellerProfile | undefined {
  return SELLERS.find((s) => s.id === id.toLowerCase());
}

export function getOfferPerks(offerId: string): OfferPerks | undefined {
  return OFFER_PERKS[offerId];
}
