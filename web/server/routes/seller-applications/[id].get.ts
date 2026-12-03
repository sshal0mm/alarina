/** GET /seller-applications/:id: the applicant checks their status. Returns no contact details. */
export default defineEventHandler(async (event) => {
  const id = String(getRouterParam(event, "id") || "").toUpperCase();
  if (!/^SA-[A-Z0-9]{10}$/.test(id)) {
    setResponseStatus(event, 404);
    return { ok: false, error: "Application not found." };
  }
  const app = await useStorage("data").getItem<SellerApplication>(`seller-applications:${id}`);
  if (!app) {
    setResponseStatus(event, 404);
    return { ok: false, error: "Application not found." };
  }
  return {
    ok: true,
    id: app.id,
    business: app.business.name,
    status: app.status,
    submittedAt: app.submittedAt,
    plans: app.plans.length,
  };
});
