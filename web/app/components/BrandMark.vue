<script setup lang="ts">
/** Two intersecting circles: buyer and seller, with marigold where Alárìnà stands between them. */
withDefaults(defineProps<{ size?: number; tone?: "light" | "dark" }>(), { size: 28, tone: "light" });
const id = useId();
</script>

<template>
  <svg :width="size" :height="size" viewBox="0 0 32 32" aria-hidden="true" class="shrink-0">
    <defs>
      <clipPath :id="`al-mark-${id}`">
        <circle cx="12" cy="16" r="8.8" />
      </clipPath>
    </defs>
    <circle cx="20" cy="16" r="7.8" fill="#f2b035" :clip-path="`url(#al-mark-${id})`" />
    <circle cx="12" cy="16" r="8.8" fill="none" :stroke="tone === 'light' ? '#f5efe4' : '#0d122c'" stroke-width="2.2" />
    <circle cx="20" cy="16" r="8.8" fill="none" :stroke="tone === 'light' ? '#f5efe4' : '#0d122c'" stroke-width="2.2" />
  </svg>
</template>
