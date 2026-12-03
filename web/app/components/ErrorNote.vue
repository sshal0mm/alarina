<script setup lang="ts">
import { AlertCircle, ExternalLink } from "lucide-vue-next";

defineProps<{ message: string; action?: string; code?: string; showSupport?: boolean }>();
</script>

<template>
  <div role="alert" class="surface flex flex-col gap-1.5 rounded-[2px] border-[var(--color-bad)]/40 bg-[var(--color-bad)]/[0.06] p-4">
    <p class="flex items-start gap-2.5 text-[15px] font-semibold text-[var(--color-bad)]">
      <AlertCircle class="mt-0.5 size-4 shrink-0" :stroke-width="2" aria-hidden="true" />
      <span>{{ message }}</span>
    </p>
    <p v-if="action" class="pl-[26px] text-[15px] text-paper/90">{{ action }}</p>
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 pl-[26px] text-[13.5px]">
      <span v-if="code" class="mono text-muted">Code: {{ code }}</span>
      <a
        v-if="showSupport"
        href="https://x.com/sshal0mm"
        target="_blank"
        rel="noopener"
        class="inline-flex items-center gap-1 text-gold underline underline-offset-4 hover:text-paper"
      >
        <span>Contact support on X</span>
        <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
      </a>
    </div>
  </div>
</template>
