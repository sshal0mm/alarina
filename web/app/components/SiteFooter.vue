<script setup lang="ts">
import { ExternalLink } from "lucide-vue-next";

const { isTestnet } = useAlarina();
</script>

<template>
  <footer class="frame pt-16 pb-10">
    <div class="rule flex flex-col gap-4 pt-6 small-text sm:flex-row sm:items-center sm:justify-between">
      <div class="flex items-center gap-3">
        <BrandMark :size="20" />
        <span class="font-medium text-paper">Alárìnà</span>
        <span class="num muted">© 2026</span>
        <span v-if="isTestnet" class="rounded-[2px] border border-gold/40 px-2 py-0.5 text-[12px] text-gold">Testnet</span>
      </div>
      <nav aria-label="Footer" class="flex flex-wrap items-center gap-x-5 gap-y-2 text-gold">
        <NuxtLink to="/sell" class="transition-colors duration-150 hover:text-paper">Sell</NuxtLink>
        <NuxtLink to="/verify" class="transition-colors duration-150 hover:text-paper">Verify</NuxtLink>
        <NuxtLink to="/docs" class="transition-colors duration-150 hover:text-paper">Docs</NuxtLink>
        <a href="https://x.com/sshal0mm" target="_blank" rel="noopener" class="inline-flex items-center gap-1 transition-colors duration-150 hover:text-paper">
          <span>Support</span>
          <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
        </a>
      </nav>
    </div>
  </footer>
</template>
