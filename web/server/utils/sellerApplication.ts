export interface SellerPlanInput {
  name: string;
  priceUsd: number;
  durationDays: number;
}

export interface SellerApplication {
  id: string;
  status: "submitted" | "in_review" | "approved" | "rejected";
  submittedAt: string;
  business: {
    name: string;
    category: string;
    country: string;
    description: string;
    website: string;
    socials: string;
  };
  contact: { name: string; email: string; telegram: string };
  plans: SellerPlanInput[];
  fulfilment: { method: "codes" | "api"; redemptionUrl: string };
  payout: { address: string };
  launchDiscountPercent: number;
  review: { notes: string[] };
}

const CATEGORIES = ["software", "bots-and-tools", "streaming", "education", "utilities", "gaming", "telecom", "other"];

const str = (v: unknown, max: number) => (typeof v === "string" ? v.trim().slice(0, max) : "");

/** Validate untrusted form input. Returns a clean application or a list of plain-English problems. */
export function parseApplication(body: any): { ok: true; app: Omit<SellerApplication, "id" | "status" | "submittedAt" | "review"> } | { ok: false; errors: string[] } {
  const errors: string[] = [];
  const name = str(body?.business?.name, 80);
  const category = str(body?.business?.category, 40);
  const country = str(body?.business?.country, 60);
  const description = str(body?.business?.description, 1200);
  const website = str(body?.business?.website, 200);
  const socials = str(body?.business?.socials, 300);
  const contactName = str(body?.contact?.name, 80);
  const email = str(body?.contact?.email, 120);
  const telegram = str(body?.contact?.telegram, 60);
  const method = body?.fulfilment?.method === "api" ? "api" : "codes";
  const redemptionUrl = str(body?.fulfilment?.redemptionUrl, 200);
  const address = str(body?.payout?.address, 42);
  const discount = Number(body?.launchDiscountPercent);

  if (name.length < 2) errors.push("Add your business name.");
  if (!CATEGORIES.includes(category)) errors.push("Pick what you sell.");
  if (country.length < 2) errors.push("Add the country you operate from.");
  if (description.length < 40) errors.push("Tell us a little more about what you sell (at least 40 characters).");
  if (!/^https?:\/\/[^\s.]+\.[^\s]+$/i.test(website)) errors.push("Add your website or main product page, starting with https://.");
  if (contactName.length < 2) errors.push("Add a contact name.");
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) errors.push("Add an email we can reach you on.");
  if (redemptionUrl && !/^https?:\/\//i.test(redemptionUrl)) errors.push("The redemption link should start with https://.");
  if (address && !/^0x[0-9a-fA-F]{40}$/.test(address)) errors.push("The payout address should be a 0x… address on Celo.");
  if (!Number.isFinite(discount) || discount < 0 || discount > 80) errors.push("Launch discount should be between 0% and 80%.");

  const rawPlans = Array.isArray(body?.plans) ? body.plans.slice(0, 8) : [];
  const plans: SellerPlanInput[] = rawPlans
    .map((p: any) => ({ name: str(p?.name, 60), priceUsd: Number(p?.priceUsd), durationDays: Number(p?.durationDays) }))
    .filter((p: SellerPlanInput) => p.name || p.priceUsd || p.durationDays);
  if (!plans.length) errors.push("Add at least one plan.");
  plans.forEach((p, i) => {
    if (!p.name) errors.push(`Plan ${i + 1}: add a name.`);
    if (!Number.isFinite(p.priceUsd) || p.priceUsd <= 0 || p.priceUsd > 10_000) errors.push(`Plan ${i + 1}: price should be between $0.01 and $10,000.`);
    if (!Number.isInteger(p.durationDays) || p.durationDays < 1 || p.durationDays > 3650) errors.push(`Plan ${i + 1}: length should be a whole number of days.`);
  });

  if (errors.length) return { ok: false, errors };
  return {
    ok: true,
    app: {
      business: { name, category, country, description, website, socials },
      contact: { name: contactName, email, telegram },
      plans,
      fulfilment: { method, redemptionUrl },
      payout: { address },
      launchDiscountPercent: Math.round(discount),
    },
  };
}

export function newApplicationId() {
  const alphabet = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
  const bytes = crypto.getRandomValues(new Uint8Array(10));
  return "SA-" + Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}
