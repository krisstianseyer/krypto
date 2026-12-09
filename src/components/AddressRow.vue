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
}>();

const emit = defineEmits<{
  open: [address: Address];
  copy: [address: Address];
  copyMemo: [address: Address];
  edit: [address: Address];
  favorite: [address: Address];
}>();

const shown = computed(() => truncateMiddle(props.address.address, 18, 12));
const visibleTags = computed(() => props.address.tags.slice(0, 3));
const extraTags = computed(() => Math.max(0, props.address.tags.length - 3));
const memoLabel = computed(() => memoLabelFor(props.chain));
</script>

<template>
  <article
    class="group flex cursor-default items-center gap-2.5 rounded-xl border border-line px-3 py-2.5 transition-colors duration-100 hover:border-line hover:bg-fill/35"
    @click="emit('open', address)"
  >
    <ChainBadge :chain="chain" :size="34" />

    <div class="min-w-0 flex-1">
      <div class="flex items-center gap-1.5">
        <span class="truncate text-[0.8rem] font-medium text-ink">{{ address.label }}</span>
        <button
          type="button"
          :aria-label="address.favorite ? 'Remove favorite' : 'Add favorite'"
          class="shrink-0 transition-colors duration-100"
          :class="address.favorite ? 'text-[#d9a514]' : 'text-faint/60 hover:text-ink'"
          @click.stop="emit('favorite', address)"
        >
          <Icon name="star" :filled="address.favorite" class="h-3 w-3" />
        </button>
        <span v-if="address.tags.length > 0" class="flex min-w-0 items-center gap-1">
          <span v-for="tag in visibleTags" :key="tag" class="chip !h-[1.05rem] !text-[0.58rem]">{{
            tag
          }}</span>
          <span v-if="extraTags > 0" class="text-[0.58rem] text-faint">+{{ extraTags }}</span>
        </span>
      </div>
      <p class="mt-0.5 truncate font-mono text-[0.7rem] text-muted" :title="address.address">
        {{ shown }}
      </p>
    </div>

    <div
      v-if="address.memo"
      class="hidden w-[7.5rem] shrink-0 border-l border-line pl-3 sm:block"
      :title="`${memoLabel}: ${address.memo}`"
    >
      <p class="text-[0.55rem] font-medium uppercase tracking-[0.08em] text-faint">
        {{ memoLabel }}
      </p>
      <p class="mt-0.5 truncate font-mono text-[0.68rem] text-muted">{{ address.memo }}</p>
    </div>

    <div class="flex shrink-0 items-center gap-0.5">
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
        v-if="address.memo"
        type="button"
        :aria-label="`Copy ${memoLabel} for ${address.label}`"
        :title="copiedField === 'memo' ? 'Copied' : `Copy ${memoLabel.toLowerCase()}`"
        class="grid h-7 w-7 place-items-center rounded-lg transition-colors duration-100 hover:bg-fill"
        :class="copiedField === 'memo' ? 'text-positive' : 'text-faint hover:text-ink'"
        @click.stop="emit('copyMemo', address)"
      >
        <Icon name="tag" class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        aria-label="Show QR code"
        title="Show QR code"
        class="grid h-7 w-7 place-items-center rounded-lg text-faint transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click.stop="emit('open', address)"
      >
        <Icon name="qr" class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        aria-label="Edit address"
        title="Edit"
        class="grid h-7 w-7 place-items-center rounded-lg text-faint opacity-0 transition-all duration-100 hover:bg-fill hover:text-ink group-hover:opacity-100"
        @click.stop="emit('edit', address)"
      >
        <Icon name="pencil" class="h-3.5 w-3.5" />
      </button>
    </div>
  </article>
</template>
