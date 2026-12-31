<script setup lang="ts">
import { computed } from "vue";
import type { Address } from "../lib/api";
import { memoLabelFor, type ChainDef } from "../lib/chains";
import { truncateMiddle } from "../lib/validate";
import ChainBadge from "./ChainBadge.vue";
import Icon from "./Icon.vue";

const props = defineProps<{
  address: Address;
  chain?: ChainDef;
  copiedField: "address" | "memo" | null;
  selected?: boolean;
}>();

const emit = defineEmits<{
  open: [address: Address];
  copy: [address: Address];
  edit: [address: Address];
  favorite: [address: Address];
}>();

function onRowKeydown(event: KeyboardEvent): void {
  // Nested controls (copy/favorite/QR buttons) handle their own activation;
  // the row must not intercept Enter/Space targeted at them.
  const target = event.target as HTMLElement;
  if (target.closest("button, a, input, select, textarea, [role='button']")) return;
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    emit("open", props.address);
  }
}

const shown = computed(() => truncateMiddle(props.address.address, 17, 11));
const visibleTags = computed(() => props.address.tags.slice(0, 2));
const extraTags = computed(() => Math.max(0, props.address.tags.length - 2));
const memoLabel = computed(() => memoLabelFor(props.chain));
const symbol = computed(() => props.chain?.symbol || props.address.symbol || "—");
const network = computed(() => props.chain?.network || props.address.network || props.address.chainName);
</script>

<template>
  <tr
    tabindex="0"
    :aria-selected="selected ? 'true' : 'false'"
    class="group cursor-default border-b border-line/70 transition-colors duration-100 focus-visible:outline-offset-[-2px]"
    :class="selected ? 'bg-accent-soft' : 'hover:bg-hover/60'"
    :style="selected ? { boxShadow: 'inset 2px 0 0 var(--accent)' } : undefined"
    @click="emit('open', address)"
    @keydown="onRowKeydown"
  >
    <td class="px-3 py-2.5 align-middle">
      <div class="flex min-w-0 items-center gap-2">
        <ChainBadge :chain="chain" :size="27" />
        <span class="min-w-0">
          <span class="block truncate text-[0.7rem] font-semibold leading-4 text-ink">{{
            symbol
          }}</span>
          <span class="block truncate text-[0.68rem] leading-3 text-faint">{{ network }}</span>
        </span>
      </div>
    </td>

    <td class="px-3 py-2.5 align-middle">
      <div class="flex min-w-0 items-center gap-1.5">
        <span class="truncate text-[0.76rem] font-medium leading-4 text-ink" :title="address.label">
          {{ address.label }}
        </span>
        <button
          type="button"
          :aria-label="address.favorite ? 'Remove favorite' : 'Add favorite'"
          :title="address.favorite ? 'Remove favorite' : 'Add favorite'"
          class="shrink-0 transition-colors duration-100"
          :class="
            address.favorite
              ? 'text-star'
              : 'text-faint/60 opacity-0 group-hover:opacity-100 hover:text-ink focus-visible:opacity-100'
          "
          @click.stop="emit('favorite', address)"
        >
          <Icon name="star" :filled="address.favorite" class="h-3 w-3" />
        </button>
      </div>
      <div v-if="address.tags.length > 0" class="mt-1 flex min-w-0 items-center gap-1">
        <span
          v-for="tag in visibleTags"
          :key="tag"
          class="chip !h-[1.02rem] !px-1.5 !text-[0.66rem]"
          >{{ tag }}</span
        >
        <span v-if="extraTags > 0" class="text-[0.66rem] text-faint">+{{ extraTags }}</span>
      </div>
    </td>

    <td class="px-3 py-2.5 align-middle">
      <span
        class="block truncate font-mono text-[0.66rem] leading-4 text-muted"
        :title="address.address"
        >{{ shown }}</span
      >
    </td>

    <td class="px-3 py-2.5 align-middle">
      <template v-if="address.memo">
        <span class="block text-[0.64rem] font-semibold uppercase tracking-[0.09em] leading-3 text-faint">
          {{ memoLabel }}
        </span>
        <span class="mt-0.5 block truncate font-mono text-[0.65rem] leading-4 text-muted">{{
          address.memo
        }}</span>
      </template>
      <span v-else class="text-faint">—</span>
    </td>

    <td class="px-2 py-2.5 align-middle">
      <div class="flex items-center justify-end gap-0.5">
        <button
          type="button"
          :aria-label="`Copy address for ${address.label}`"
          :title="copiedField === 'address' ? 'Copied' : 'Copy address'"
          class="grid h-7 w-7 place-items-center rounded-lg transition-colors duration-100 hover:bg-fill"
          :class="copiedField === 'address' ? 'text-positive' : 'text-faint hover:text-ink'"
          @click.stop="emit('copy', address)"
        >
          <Icon :name="copiedField === 'address' ? 'check' : 'copy'" class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          aria-label="Show QR code"
          title="Show in inspector"
          class="grid h-7 w-7 place-items-center rounded-lg text-faint transition-colors duration-100 hover:bg-fill hover:text-ink"
          @click.stop="emit('open', address)"
        >
          <Icon name="qr" class="h-3.5 w-3.5" />
        </button>
      </div>
    </td>
  </tr>
</template>
