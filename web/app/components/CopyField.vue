<script setup lang="ts">
import { Check, Copy } from "lucide-vue-next";

const props = defineProps<{ label?: string; value: string; mono?: boolean }>();
const copied = ref(false);
function copy() {
  navigator.clipboard?.writeText(props.value);
  copied.value = true;
  setTimeout(() => (copied.value = false), 1600);
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <span v-if="label" class="small-text font-medium text-muted">{{ label }}</span>
    <div class="surface-deep flex items-center justify-between gap-3 rounded-[2px] py-2.5 pl-4 pr-2.5">
      <span class="wrap-anywhere text-[14px]" :class="mono !== false ? 'mono' : ''">{{ value }}</span>
      <button
        type="button"
        class="inline-flex shrink-0 items-center gap-1.5 rounded-[2px] px-3 py-1.5 text-[14px] font-semibold text-gold transition-colors duration-150 hover:bg-paper/10 hover:text-paper"
        @click="copy"
      >
        <Check v-if="copied" class="size-4" :stroke-width="2" aria-hidden="true" />
        <Copy v-else class="size-4" :stroke-width="1.75" aria-hidden="true" />
        <span>{{ copied ? "Copied" : "Copy" }}</span>
      </button>
    </div>
  </div>
</template>
