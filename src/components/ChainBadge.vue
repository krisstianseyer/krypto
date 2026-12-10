<script setup lang="ts">
import { computed } from "vue";
import { chainShort, type ChainDef } from "../lib/chains";
import { chainLogo, svgToDataUri } from "../lib/logos";

const props = withDefaults(defineProps<{ chain?: ChainDef; size?: number }>(), { size: 34 });
const label = computed(() => (props.chain ? chainShort(props.chain) : "?"));
const color = computed(() => props.chain?.color || "#6B7280");
const logo = computed(() => chainLogo(props.chain?.id));
const logoSrc = computed(() => (logo.value ? svgToDataUri(logo.value) : undefined));
</script>

<template>
  <span
    v-if="logoSrc"
    class="shrink-0 overflow-hidden rounded-full bg-panel"
    :style="{ width: `${size}px`, height: `${size}px` }"
    :title="chain ? `${chain.name} · ${chain.network}` : 'Unknown chain'"
  >
    <img
      :src="logoSrc"
      alt=""
      aria-hidden="true"
      draggable="false"
      class="h-full w-full object-cover"
    />
  </span>
  <span
    v-else
    class="grid shrink-0 place-items-center rounded-full border font-semibold tracking-[-0.02em]"
    :style="{
      width: `${size}px`,
      height: `${size}px`,
      fontSize: `${Math.max(8, size * 0.28)}px`,
      color: `color-mix(in oklab, ${color} 74%, var(--ink))`,
      background: `color-mix(in oklab, ${color} 13%, var(--panel))`,
      borderColor: `color-mix(in oklab, ${color} 28%, var(--panel))`,
    }"
    :title="chain ? `${chain.name} · ${chain.network}` : 'Unknown chain'"
    >{{ label }}</span
  >
</template>
