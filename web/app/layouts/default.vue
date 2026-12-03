<template>
  <div class="al-shell flex min-h-svh flex-col bg-vat text-paper">
    <SiteHeader />
    <main class="flex flex-1 flex-col">
      <slot />
    </main>
    <SiteFooter />
  </div>
</template>
