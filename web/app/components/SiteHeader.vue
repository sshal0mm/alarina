<script setup lang="ts">
import { BookOpen, Bot, ShieldCheck, Store, Tag, UserCheck, Wallet } from "lucide-vue-next";

const route = useRoute();
const { passkeyAddress } = useAlarina();

const scrolled = ref(false);
function onScroll() {
  scrolled.value = window.scrollY > 12;
}
onMounted(() => {
  onScroll();
  window.addEventListener("scroll", onScroll, { passive: true });
});
onBeforeUnmount(() => {
  window.removeEventListener("scroll", onScroll);
});

const links = [
  { label: "Store", to: "/", icon: Store },
  { label: "Sell", to: "/sell", icon: Tag },
  { label: "Verify", to: "/verify", icon: ShieldCheck },
  { label: "Connect", to: "/connect", icon: Bot },
  { label: "Docs", to: "/docs", icon: BookOpen },
];
const here = (to: string) =>
  to === "/"
    ? route.path === "/" || route.path.startsWith("/buy") || route.path.startsWith("/sellers")
    : route.path.startsWith(to);
</script>

<template>
  <header
    class="sticky top-0 z-40 transition-[background-color,border-color] duration-200 ease-out"
    :class="scrolled ? 'bg-[#0b0f26]/92 backdrop-blur-md border-b border-[var(--rule)]' : 'border-b border-transparent'"
  >
    <div class="frame flex items-center justify-between gap-4 py-4 md:py-5">
      <NuxtLink to="/" class="flex shrink-0 items-center gap-2.5" aria-label="Alárìnà home">
        <BrandMark :size="28" />
        <span class="font-display text-[26px] leading-none font-extrabold tracking-[-0.035em] text-paper">Alárìnà</span>
      </NuxtLink>

      <nav aria-label="Main" class="hidden items-center gap-6 md:flex lg:gap-7">
        <NuxtLink
          v-for="l in links"
          :key="l.to"
          :to="l.to"
          :aria-current="here(l.to) ? 'page' : undefined"
          class="inline-flex items-center gap-1.5 whitespace-nowrap text-[15px] font-medium transition-colors duration-150"
          :class="here(l.to) ? 'text-gold' : 'text-paper/80 hover:text-paper'"
        >
          <component :is="l.icon" class="size-4" :stroke-width="1.75" aria-hidden="true" />
          <span>{{ l.label }}</span>
        </NuxtLink>
      </nav>

      <NuxtLink
        to="/account"
        class="inline-flex h-10 shrink-0 items-center gap-2 rounded-[2px] border border-[var(--rule-strong)] px-4 text-[14px] font-medium text-paper transition-[background-color,border-color] duration-150 hover:border-paper hover:bg-paper/10"
        :aria-current="route.path.startsWith('/account') ? 'page' : undefined"
      >
        <UserCheck v-if="passkeyAddress" class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
        <Wallet v-else class="size-4 text-gold" :stroke-width="1.75" aria-hidden="true" />
        <span>{{ passkeyAddress ? `${passkeyAddress.slice(0, 6)}…${passkeyAddress.slice(-4)}` : "Account" }}</span>
      </NuxtLink>
    </div>

    <nav aria-label="Mobile navigation" class="frame flex items-center justify-between gap-2 pb-3 md:hidden">
      <NuxtLink
        v-for="l in links"
        :key="l.to"
        :to="l.to"
        :aria-current="here(l.to) ? 'page' : undefined"
        class="inline-flex items-center gap-1 whitespace-nowrap text-[13px] font-medium transition-colors duration-150"
        :class="here(l.to) ? 'text-gold' : 'text-paper/80 hover:text-paper'"
      >
        <component :is="l.icon" class="size-3.5 shrink-0" :stroke-width="1.75" aria-hidden="true" />
        <span>{{ l.label }}</span>
      </NuxtLink>
    </nav>
  </header>
</template>
