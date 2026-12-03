<script setup lang="ts">
import { ArrowLeft, ExternalLink, Globe, ListChecks, Send } from "lucide-vue-next";
import { getSeller } from "~/data/sellers";

const route = useRoute();
const { offers, loadAll } = useAlarina();
onMounted(() => loadAll());

const seller = computed(() => getSeller(String(route.params.id || "")));
const plans = computed(() => offers.value.filter((o) => seller.value?.offerIds.includes(o.id)));
useHead({ title: computed(() => (seller.value ? `${seller.value.name} on Alárìnà` : "Seller · Alárìnà")) });
</script>

<template>
  <div class="frame pt-8 pb-16">
    <NuxtLink to="/" class="inline-flex items-center gap-1.5 small-text font-medium text-muted transition-colors duration-150 hover:text-paper">
      <ArrowLeft class="size-4" :stroke-width="1.75" aria-hidden="true" />
      <span>Back to store</span>
    </NuxtLink>

    <div v-if="!seller" class="surface mt-8 p-8">
      <h1 class="section-heading text-paper">Seller not found</h1>
      <p class="mt-2 body-text text-muted">
        This seller is not listed on Alárìnà. <NuxtLink to="/" class="link">Return to live passes</NuxtLink>.
      </p>
    </div>

    <template v-else>
      <section class="mt-8 grid gap-10 lg:grid-cols-[minmax(0,1fr)_400px] lg:gap-14">
        <div>
          <div class="flex flex-wrap items-center gap-5">
            <div class="flex h-20 w-32 shrink-0 items-center justify-center rounded-[3px] bg-black p-3 ring-1 ring-gold/60">
              <img :src="seller.logo" :alt="`${seller.name} logo`" class="max-h-full w-full object-contain" />
            </div>
            <div>
              <p class="small-text font-semibold text-gold">Founding seller</p>
              <h1 class="page-title mt-1 text-paper">{{ seller.name }}</h1>
            </div>
          </div>
          <p class="mt-6 max-w-[46ch] body-text text-paper/90">{{ seller.description }}</p>
          <div class="mt-7 flex flex-wrap gap-x-6 gap-y-2 small-text font-semibold text-gold">
            <a :href="seller.websiteUrl" target="_blank" rel="noopener" class="inline-flex items-center gap-1.5 underline underline-offset-4 hover:text-paper">
              <Globe class="size-4" :stroke-width="1.75" aria-hidden="true" />
              <span>{{ seller.websiteUrl.replace("https://", "") }}</span>
              <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
            </a>
            <a v-if="seller.pricingUrl" :href="seller.pricingUrl" target="_blank" rel="noopener" class="inline-flex items-center gap-1.5 underline underline-offset-4 hover:text-paper">
              <span>Compare full pricing</span>
              <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
            </a>
            <a :href="seller.redeemUrl" target="_blank" rel="noopener" class="inline-flex items-center gap-1.5 underline underline-offset-4 hover:text-paper">
              <span>Redeem dashboard</span>
              <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
            </a>
            <a v-if="seller.telegramUrl" :href="seller.telegramUrl" target="_blank" rel="noopener" class="inline-flex items-center gap-1.5 underline underline-offset-4 hover:text-paper">
              <Send class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
              <span>Telegram bot</span>
              <ExternalLink class="size-3.5" :stroke-width="1.75" aria-hidden="true" />
            </a>
          </div>
        </div>

        <div class="surface p-7">
          <h2 class="section-heading flex items-center gap-2 text-paper">
            <ListChecks class="size-5 text-gold" :stroke-width="1.75" aria-hidden="true" />
            <span>How to redeem</span>
          </h2>
          <ol class="rows mt-5">
            <li v-for="(step, i) in seller.redemptionSteps" :key="step" class="grid grid-cols-[2rem_minmax(0,1fr)] items-baseline gap-2 py-3.5">
              <span class="num font-bold text-gold">{{ i + 1 }}.</span>
              <span class="small-text text-paper/90">{{ step }}</span>
            </li>
          </ol>
        </div>
      </section>

      <section class="pt-16">
        <div class="rule pt-12">
          <h2 class="page-title text-paper">Live passes from {{ seller.name }}</h2>
          <div v-if="plans.length" class="mt-8 grid gap-6 sm:grid-cols-2 xl:grid-cols-4">
            <PassCard v-for="o in plans" :key="o.id" :offer="o" />
          </div>
          <div v-else class="mt-10 flex justify-center py-20">
            <span class="al-loader text-[48px]">Alárìnà</span>
          </div>
        </div>
      </section>
    </template>
  </div>
</template>
