<script setup lang="ts">
import { computed } from "vue";
import { chainShort, type ChainDef } from "../lib/chains";

const props = withDefaults(defineProps<{ chain?: ChainDef; size?: number }>(), { size: 34 });
const label = computed(() => (props.chain ? chainShort(props.chain) : "?"));
const color = computed(() => props.chain?.color || "#6B7280");
</script>

<template>
  <span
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
