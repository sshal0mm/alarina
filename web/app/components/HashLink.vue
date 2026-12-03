<script setup lang="ts">
const props = defineProps<{ hash: string; href?: string; head?: number; tail?: number }>();
const short = computed(() => {
  const h = props.head ?? 8;
  const t = props.tail ?? 6;
  return props.hash.length > h + t + 3 ? `${props.hash.slice(0, h)}…${props.hash.slice(-t)}` : props.hash;
});
</script>

<template>
  <a v-if="href" :href="href" target="_blank" rel="noopener" class="mono text-gold hover:text-paper" :title="hash">{{ short }} <span aria-hidden="true">↗</span></a>
  <span v-else class="mono" :title="hash">{{ short }}</span>
</template>
