<script setup lang="ts">
import { ArrowRight, Check, Clock, PackageCheck, Sparkles } from "lucide-vue-next";
import type { Offer } from "~/composables/useAlarina";
import { getOfferPerks, getSeller } from "~/data/sellers";

/**
 * Tactile two-stock Bearer Pass:
 * Top half = deep-indigo cloth with subtle geometric pattern.
 * Perforation = true transparent CSS radial-gradient masks (zero opaque edge dots).
 * Bottom half = Warm Cotton voucher stub with tabular-nums price and dark-indigo CTA.
 */
const props = withDefaults(
  defineProps<{
    offer: Offer;
    interactive?: boolean;
    compact?: boolean;
    tierMode?: "verified" | "standard";
  }>(),
  {
    interactive: true,
    compact: false,
    tierMode: "verified",
  },
);

const seller = computed(() => getSeller(props.offer.merchant));
const perks = computed(() => getOfferPerks(props.offer.id));
const highlights = computed(() => perks.value?.highlights ?? props.offer.highlights);
const shortName = computed(() => {
  const prefix = new RegExp(`^${props.offer.merchant}\\s+`, "i");
  return props.offer.name.replace(prefix, "").replace(/\s*\(.*\)\s*$/, "");
});
const isUnavailable = computed(
  () => props.offer.available === false || props.offer.id === "nullbot-elite-30d" || props.offer.id === "nullbot-prime-30d",
);
const soldOut = computed(() => !isUnavailable.value && props.offer.availableStock <= 0);
const disabledCard = computed(() => isUnavailable.value || soldOut.value);
const saving = computed(() => Math.round((1 - props.offer.launchPriceUsd / props.offer.standardPriceUsd) * 100));
const displayPrice = computed(() =>
  props.tierMode === "standard" ? props.offer.standardPriceUsd : props.offer.launchPriceUsd,
);
const fmtUsd = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(2));
</script>

<template>
  <article
    class="group flex flex-col transition-transform duration-200 ease-out"
    :class="[
      interactive && !disabledCard ? 'hover:-translate-y-1' : '',
      isUnavailable ? 'opacity-50 grayscale select-none' : '',
    ]"
  >
    <!-- Indigo cloth upper face -->
    <div
      class="pass-top relative flex flex-col gap-3 overflow-hidden bg-vat-cloth px-6 pt-6 pb-7"
      :class="compact ? 'min-h-[164px]' : 'min-h-[280px]'"
    >
      <AdirePattern :opacity="0.14" />

      <div class="relative flex items-center justify-between gap-2">
        <NuxtLink
          :to="`/sellers/${offer.merchant.toLowerCase()}`"
          class="relative z-10 inline-flex min-w-0 items-center gap-2 whitespace-nowrap text-[13.5px] text-paper transition-colors duration-150 hover:text-gold"
        >
          <span
            v-if="seller?.logo"
            class="inline-flex h-6 w-9 shrink-0 items-center justify-center rounded-[3px] bg-black px-1 ring-1 ring-paper/30"
          >
            <img :src="seller.logo" :alt="`${offer.merchant} logo`" class="max-h-4 w-full object-contain" />
          </span>
          <span class="truncate">By <strong class="font-semibold">{{ offer.merchant }}</strong></span>
        </NuxtLink>
        <span class="num inline-flex shrink-0 items-center gap-1 whitespace-nowrap text-[13.5px] font-medium text-gold">
          <Clock class="size-3.5 shrink-0" :stroke-width="1.75" aria-hidden="true" />
          <span>{{ offer.durationDays }} days</span>
        </span>
      </div>

      <div class="relative mt-1">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3
            class="font-display font-extrabold leading-[0.94] tracking-[-0.035em] text-paper"
            :class="compact ? 'text-[38px]' : 'text-[42px]'"
          >
            {{ shortName }}
          </h3>
          <span
            v-if="perks?.badge && !compact"
            class="inline-flex items-center gap-1 rounded-[2px] border border-gold/50 bg-gold/15 px-2 py-0.5 text-[12px] font-semibold text-gold"
          >
            <Sparkles class="size-3" :stroke-width="2" aria-hidden="true" />
            <span>{{ perks.badge }}</span>
          </span>
        </div>
        <p v-if="perks?.subtitle && !compact" class="mt-1.5 text-[14px] text-paper/75">
          {{ perks.subtitle }}
        </p>
      </div>

      <ul v-if="!compact" class="relative mt-auto space-y-2 pt-2 text-[13.5px] leading-snug text-paper/90">
        <li v-for="h in highlights" :key="h" class="flex items-start gap-2">
          <Check class="mt-0.5 size-4 shrink-0 text-gold" :stroke-width="2" aria-hidden="true" />
          <span>{{ h }}</span>
        </li>
      </ul>
    </div>

    <!-- Perforation dashed seam -->
    <div class="relative mx-5 h-0 border-t border-dashed border-[var(--cotton-ink)]/25" aria-hidden="true" />

    <!-- Warm Cotton lower voucher stub -->
    <div class="pass-stub cotton-sheet relative flex flex-1 flex-col gap-4 overflow-hidden px-6 pt-6 pb-6">
      <!-- Subtle circular Self press-stamp watermark -->
      <svg
        v-if="tierMode === 'verified' && !compact"
        viewBox="0 0 88 88"
        class="pointer-events-none absolute bottom-14 right-4 size-16 text-[var(--cotton-ink)]/[0.06]"
        aria-hidden="true"
      >
        <circle cx="44" cy="44" r="39" fill="none" stroke="currentColor" stroke-width="2" stroke-dasharray="3 2" />
        <circle cx="44" cy="44" r="28" fill="none" stroke="currentColor" stroke-width="1.2" />
        <text x="44" y="42" text-anchor="middle" fill="currentColor" font-size="9.5" font-weight="700">1 PER HUMAN</text>
        <text x="44" y="53" text-anchor="middle" fill="currentColor" font-size="8" font-weight="600">SELF PROOF</text>
      </svg>

      <div class="relative flex items-end justify-between gap-3">
        <div>
          <p class="text-[14px] font-medium text-[var(--cotton-muted)]">
            {{ tierMode === "standard" ? "Standard / Altana (30% off)" : "Self-verified (50% off)" }}
          </p>
          <p class="num mt-1 text-[40px] font-bold leading-none tracking-[-0.035em] text-[var(--cotton-ink)]">
            ${{ fmtUsd(displayPrice) }}
          </p>
        </div>
        <div v-if="tierMode === 'verified'" class="text-right">
          <p class="num text-[14px] text-[var(--cotton-muted)]">
            Standard <span class="line-through">${{ fmtUsd(offer.standardPriceUsd) }}</span>
          </p>
          <p class="num mt-1 inline-block rounded-[2px] bg-[#0d122c] px-2 py-0.5 text-[13px] font-semibold text-gold">
            50% off retail
          </p>
        </div>
        <div v-else class="text-right">
          <p class="num mt-1 inline-block rounded-[2px] bg-[#0d122c] px-2 py-0.5 text-[13px] font-semibold text-gold">
            30% off retail
          </p>
        </div>
      </div>

      <p
        class="num relative inline-flex items-center gap-1.5 text-[14px] font-medium"
        :class="
          isUnavailable
            ? 'text-[var(--cotton-muted)]'
            : soldOut
              ? 'text-[#a32217]'
              : offer.availableStock <= 2
                ? 'text-[#8a5800]'
                : 'text-[var(--cotton-muted)]'
        "
      >
        <PackageCheck class="size-4 shrink-0" :stroke-width="1.75" aria-hidden="true" />
        <span>{{ isUnavailable ? "Unavailable" : soldOut ? "Sold out" : `${offer.availableStock} left` }}</span>
      </p>

      <slot name="footer">
        <NuxtLink
          v-if="interactive && !disabledCard"
          :to="`/buy/${offer.id}`"
          class="btn-cotton-dark mt-auto w-full gap-2"
        >
          <span>Buy {{ shortName }}</span>
          <ArrowRight class="size-4" :stroke-width="2" aria-hidden="true" />
        </NuxtLink>
        <button v-else-if="interactive" type="button" class="btn-cotton-dark mt-auto w-full cursor-not-allowed" disabled>
          {{ isUnavailable ? "Unavailable" : "Sold out" }}
        </button>
      </slot>
    </div>
  </article>
</template>

<style scoped>
/* True transparent semicircular die-cut notches along the card seam */
.pass-top {
  -webkit-mask-image:
    radial-gradient(circle 10px at 0 100%, transparent 10px, #000 10.5px),
    radial-gradient(circle 10px at 100% 100%, transparent 10px, #000 10.5px);
  -webkit-mask-composite: source-in;
  mask-image:
    radial-gradient(circle 10px at 0 100%, transparent 10px, #000 10.5px),
    radial-gradient(circle 10px at 100% 100%, transparent 10px, #000 10.5px);
  mask-composite: intersect;
}
.pass-stub {
  -webkit-mask-image:
    radial-gradient(circle 10px at 0 0, transparent 10px, #000 10.5px),
    radial-gradient(circle 10px at 100% 0, transparent 10px, #000 10.5px);
  -webkit-mask-composite: source-in;
  mask-image:
    radial-gradient(circle 10px at 0 0, transparent 10px, #000 10.5px),
    radial-gradient(circle 10px at 100% 0, transparent 10px, #000 10.5px);
  mask-composite: intersect;
}
</style>
