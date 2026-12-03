<script setup lang="ts">
/**
 * Fine-stroke geometric Adire-Eleko resist-dye motif: cassava-starch concentric rings,
 * diamond lattice, and combed linework for deep-indigo cloth pass faces.
 */
withDefaults(defineProps<{ opacity?: number; color?: string; scale?: number }>(), {
  opacity: 0.13,
  color: "#f5efe4",
  scale: 1,
});
const id = useId();
</script>

<template>
  <svg class="pointer-events-none absolute inset-0 h-full w-full" aria-hidden="true" :style="{ opacity }">
    <defs>
      <pattern :id="`adire-eleko-${id}`" :width="80 * scale" :height="80 * scale" patternUnits="userSpaceOnUse">
        <g :transform="`scale(${scale})`" fill="none" :stroke="color" stroke-width="0.95">
          <!-- Outer resist frame -->
          <path d="M0 40 H80 M40 0 V80" stroke-opacity="0.35" stroke-dasharray="2 4" />
          <!-- Concentric starch-resist rings (top-left quadrant) -->
          <circle cx="20" cy="20" r="13" />
          <circle cx="20" cy="20" r="8" />
          <circle cx="20" cy="20" r="3" />
          <circle cx="20" cy="20" r="1" :fill="color" stroke="none" />
          <!-- Combed resist lines (top-right quadrant) -->
          <path d="M48 10 H72 M48 15 H72 M48 20 H72 M48 25 H72 M48 30 H72" />
          <!-- Diamond cross-stitch (bottom-left quadrant) -->
          <path d="M8 48 L32 72 M32 48 L8 72" />
          <polygon points="20,48 32,60 20,72 8,60" />
          <circle cx="20" cy="60" r="2.2" :fill="color" stroke="none" />
          <!-- Seed matrix (bottom-right quadrant) -->
          <circle cx="60" cy="60" r="9" />
          <circle cx="51" cy="51" r="1.3" :fill="color" stroke="none" />
          <circle cx="69" cy="51" r="1.3" :fill="color" stroke="none" />
          <circle cx="51" cy="69" r="1.3" :fill="color" stroke="none" />
          <circle cx="69" cy="69" r="1.3" :fill="color" stroke="none" />
          <circle cx="60" cy="60" r="1.8" :fill="color" stroke="none" />
        </g>
      </pattern>
    </defs>
    <rect width="100%" height="100%" :fill="`url(#adire-eleko-${id})`" />
  </svg>
</template>
