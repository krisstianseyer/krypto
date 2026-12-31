<script setup lang="ts">
import { onMounted, ref, watch } from "vue";

const props = withDefaults(
  defineProps<{ value: string; size?: number; label?: string }>(),
  { size: 200, label: "QR code" },
);
const canvas = ref<HTMLCanvasElement | null>(null);
const failed = ref(false);

async function draw(): Promise<void> {
  if (!canvas.value || !props.value) return;
  try {
    const { default: QRCode } = await import("qrcode");
    await QRCode.toCanvas(canvas.value, props.value, {
      width: props.size,
      margin: 1,
      errorCorrectionLevel: "M",
      color: { dark: "#141518", light: "#FFFFFF" },
    });
    failed.value = false;
  } catch {
    failed.value = true;
  }
}

onMounted(draw);
watch(() => [props.value, props.size], draw);
</script>

<template>
  <div
    class="grid place-items-center overflow-hidden rounded-xl border border-line bg-white p-2"
    :style="{ width: `${size + 18}px`, height: `${size + 18}px` }"
  >
    <canvas
      v-show="!failed"
      ref="canvas"
      role="img"
      :aria-label="label"
      :width="size"
      :height="size"
      :style="{ width: `${size}px`, height: `${size}px` }"
    />
    <span v-if="failed" class="px-4 text-center text-[0.66rem] text-[#6b7280]">QR unavailable</span>
  </div>
</template>
