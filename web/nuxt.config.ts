import tailwindcss from "@tailwindcss/vite";

export default defineNuxtConfig({
  compatibilityDate: "2026-11-27",
  telemetry: false,
  devtools: { enabled: false },
  ssr: false,
  modules: ["@nuxt/fonts"],
  fonts: {
    families: [
      { name: "Bricolage Grotesque", provider: "google", weights: [500, 600, 700, 800] },
      { name: "Geist", provider: "google", weights: [400, 500, 600, 700] },
      { name: "Geist Mono", provider: "google", weights: [400, 500] },
    ],
  },
  css: ["~/assets/css/main.css"],
  vite: {
    plugins: [tailwindcss()],
    server: {
      proxy: {
        "/api": "http://127.0.0.1:4020",
        "/mcp": "http://127.0.0.1:4020",
      },
    },
  },
  runtimeConfig: {
    public: {
      apiBase: process.env.NUXT_PUBLIC_API_BASE || "",
      network: process.env.NUXT_PUBLIC_CELO_NETWORK || "celo",
      reownProjectId: process.env.NUXT_PUBLIC_REOWN_PROJECT_ID || "",
    },
  },
  app: {
    head: {
      title: "Alárìnà",
      htmlAttrs: { lang: "en" },
      meta: [
        {
          name: "description",
          content:
            "Alárìnà is a marketplace for subscriptions and services, paid in US dollars on Celo. Verify once as one human with Self and cap what your AI agent spends with Altana.",
        },
        { name: "theme-color", content: "#0b0f26" },
      ],
      link: [{ rel: "icon", type: "image/svg+xml", href: "/favicon.svg" }],
    },
  },
});
