<script setup lang="ts">
import QRCode from "qrcode";

const props = defineProps<{ value: string; size?: number }>();
const dataUrl = ref<string>("");

watchEffect(async () => {
  if (!props.value) {
    dataUrl.value = "";
    return;
  }
  try {
    dataUrl.value = await QRCode.toDataURL(props.value, {
      width: props.size ?? 180,
      margin: 1,
      color: { dark: "#0f1230", light: "#FFFFFF" },
    });
  } catch {
    dataUrl.value = "";
  }
});
</script>

<template>
  <div v-if="dataUrl" class="inline-block bg-paper p-2.5">
    <img :src="dataUrl" :width="size ?? 180" :height="size ?? 180" alt="Wallet address QR code" class="block" />
  </div>
</template>
