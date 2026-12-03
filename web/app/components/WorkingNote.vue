<script setup lang="ts">
import { Loader2 } from "lucide-vue-next";

defineProps<{ text: string }>();
</script>

<template>
  <p role="status" class="flex items-center gap-2.5 text-[15px] font-medium text-gold">
    <Loader2 class="size-4 shrink-0 animate-spin" :stroke-width="2" aria-hidden="true" />
    <span>{{ text }}</span>
  </p>
</template>
