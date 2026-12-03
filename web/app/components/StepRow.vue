<script setup lang="ts">
import { Check, Pencil } from "lucide-vue-next";

/** One stop on the checkout route: the vertical line is the journey, the square marks state. */
defineProps<{
  n: number;
  title: string;
  state: "todo" | "active" | "done" | "error";
  summary?: string | null;
  editable?: boolean;
  last?: boolean;
}>();

defineEmits<{ edit: [] }>();
</script>

<template>
  <li class="relative grid grid-cols-[38px_minmax(0,1fr)] gap-x-5">
    <div class="relative flex flex-col items-center">
      <span
        class="num z-10 grid size-[38px] place-items-center rounded-[2px] text-[15px] font-semibold"
        :class="{
          'border border-[var(--rule-strong)] bg-vat text-paper/50': state === 'todo',
          'bg-gold text-[#0b0f26]': state === 'active',
          'border border-gold bg-vat text-gold': state === 'done',
          'bg-[var(--color-bad)] text-[#0b0f26]': state === 'error',
        }"
      >
        <Check v-if="state === 'done'" class="size-4" :stroke-width="2.25" aria-label="Completed" />
        <span v-else>{{ n }}</span>
      </span>
      <span v-if="!last" class="absolute top-[38px] bottom-0 w-px" :class="state === 'done' ? 'bg-gold/60' : 'bg-[var(--rule)]'" />
    </div>

    <div class="min-w-0" :class="last ? 'pb-2' : 'pb-9'">
      <div class="flex min-h-[38px] flex-wrap items-center justify-between gap-x-4 gap-y-1">
        <h3 class="text-[19px] font-semibold" :class="state === 'todo' ? 'text-paper/50' : 'text-paper'">
          {{ title }}
        </h3>
        <div v-if="state === 'done' && (summary || editable)" class="flex items-center gap-3">
          <span v-if="summary" class="mono max-w-[260px] truncate text-[14px] text-muted">{{ summary }}</span>
          <button
            v-if="editable"
            type="button"
            class="inline-flex items-center gap-1 text-[14px] font-medium text-gold underline underline-offset-4 transition-colors duration-150 hover:text-paper"
            @click="$emit('edit')"
          >
            <Pencil class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
            <span>Edit</span>
          </button>
        </div>
      </div>

      <div v-if="state === 'active' || state === 'error'" class="mt-4 flex flex-col gap-4">
        <slot />
      </div>
    </div>
  </li>
</template>
