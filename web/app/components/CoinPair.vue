<script setup lang="ts">
/** "USDC or USDT on Celo", with each token and network mark cleanly aligned. */
withDefaults(defineProps<{ size?: number; on?: boolean; tone?: "light" | "dark" }>(), {
  size: 20,
  on: true,
  tone: "light",
});
</script>

<template>
  <span
    class="inline-flex flex-wrap items-center gap-x-2 gap-y-1 align-middle"
    :class="tone === 'dark' ? 'text-[var(--cotton-ink)]' : 'text-paper'"
  >
    <span class="inline-flex items-center gap-1.5 font-semibold"><TokenIcon name="usdc" :size="size" />USDC</span>
    <span :class="tone === 'dark' ? 'text-[var(--cotton-muted)]' : 'text-muted'">or</span>
    <span class="inline-flex items-center gap-1.5 font-semibold"><TokenIcon name="usdt" :size="size" />USDT</span>
    <span v-if="on" class="inline-flex items-center gap-1.5">
      <span :class="tone === 'dark' ? 'text-[var(--cotton-muted)]' : 'text-muted'">on</span>
      <TokenIcon name="celo" :size="size" />
      <span class="font-semibold">Celo</span>
    </span>
  </span>
</template>
