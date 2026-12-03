<script setup lang="ts">
import { Check, Copy } from "lucide-vue-next";

const props = defineProps<{ code: string; language?: string }>();
const copied = ref(false);
function copy() {
  navigator.clipboard?.writeText(props.code);
  copied.value = true;
  setTimeout(() => (copied.value = false), 1600);
}
</script>

<template>
  <div class="surface-deep min-w-0 max-w-full overflow-hidden rounded-[2px]">
    <div class="flex items-center justify-between border-b border-[var(--rule)] px-4 py-2.5">
      <span class="small-text font-medium text-muted">{{ language || "Code" }}</span>
      <button
        type="button"
        class="inline-flex items-center gap-1.5 text-[14px] font-semibold text-gold transition-colors duration-150 hover:text-paper"
        @click="copy"
      >
        <Check v-if="copied" class="size-3.5" :stroke-width="2" aria-hidden="true" />
        <Copy v-else class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
        <span>{{ copied ? "Copied" : "Copy" }}</span>
      </button>
    </div>
    <pre class="mono max-h-[520px] overflow-auto p-4 text-[13.5px] leading-[1.65] text-paper"><code>{{ code }}</code></pre>
  </div>
</template>
