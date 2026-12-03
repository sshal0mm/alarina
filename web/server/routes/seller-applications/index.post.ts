/** POST /seller-applications: save a seller's application for review. Never auto-approves. */
const recent = new Map<string, number[]>();

export default defineEventHandler(async (event) => {
  const ip = getRequestIP(event, { xForwardedFor: true }) || "unknown";
  const now = Date.now();
  const hits = (recent.get(ip) || []).filter((t) => now - t < 60 * 60 * 1000);
  if (hits.length >= 5) {
    setResponseStatus(event, 429);
    return { ok: false, errors: ["Too many applications from this connection. Try again in an hour."] };
  }

  const body = await readBody(event).catch(() => null);
  // Honeypot: real people never fill this hidden field.
  if (body?.website_confirm) return { ok: true, id: "SA-RECEIVED" };

  const parsed = parseApplication(body);
  if (!parsed.ok) {
    setResponseStatus(event, 400);
    return { ok: false, errors: parsed.errors };
  }

  hits.push(now);
  recent.set(ip, hits);

  const id = newApplicationId();
  const record: SellerApplication = {
    id,
    status: "submitted",
    submittedAt: new Date().toISOString(),
    ...parsed.app,
    review: { notes: [] },
  };
  await useStorage("data").setItem(`seller-applications:${id}`, record);
  return { ok: true, id };
});
