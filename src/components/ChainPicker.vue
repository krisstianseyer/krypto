<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { chainLabel, makeCustomChain, type ChainDef, type CustomChain } from "../lib/chains";
import ChainBadge from "./ChainBadge.vue";
import Icon from "./Icon.vue";

const props = defineProps<{
  modelValue: string;
  chains: ChainDef[];
  customChains: CustomChain[];
  invalid?: boolean;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string];
  addCustom: [chain: CustomChain];
}>();

const open = ref(false);
const query = ref("");
const adding = ref(false);
const searchInput = ref<HTMLInputElement | null>(null);
const custom = ref({ name: "", symbol: "", network: "", memoLabel: "Memo / Tag" });

const trigger = ref<HTMLElement | null>(null);
const listRoot = ref<HTMLElement | null>(null);

function onOptionsKeydown(event: KeyboardEvent): void {
  const items = Array.from(
    listRoot.value?.querySelectorAll<HTMLElement>("[data-chain-option]") ?? [],
  );
  if (items.length === 0) return;
  const current = items.indexOf(document.activeElement as HTMLElement);
  let next = current;
  if (event.key === "ArrowDown") next = Math.min(items.length - 1, current + 1);
  else if (event.key === "ArrowUp") next = Math.max(0, current - 1);
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = items.length - 1;
  else if (event.key === "Escape") {
    event.preventDefault();
    close();
    trigger.value?.focus();
    return;
  } else return;
  event.preventDefault();
  items[next]?.focus();
}

const selected = computed(() => props.chains.find((chain) => chain.id === props.modelValue));

const filtered = computed(() => {
  const search = query.value.trim().toLowerCase();
  const source = search
    ? props.chains.filter((chain) =>
        `${chain.name} ${chain.symbol} ${chain.network} ${chain.category}`
          .toLowerCase()
          .includes(search),
      )
    : props.chains;
  const groups = new Map<string, ChainDef[]>();
  for (const chain of source) {
    const list = groups.get(chain.category) ?? [];
    list.push(chain);
    groups.set(chain.category, list);
  }
  return Array.from(groups.entries());
});

async function toggle(): Promise<void> {
  open.value = !open.value;
  if (open.value) {
    query.value = "";
    adding.value = false;
    await nextTick();
    searchInput.value?.focus();
  }
}

function close(): void {
  open.value = false;
}

function choose(chain: ChainDef): void {
  emit("update:modelValue", chain.id);
  open.value = false;
}

function addCustom(): void {
  if (!custom.value.name.trim()) return;
  const chain = makeCustomChain(
    custom.value.name,
    custom.value.symbol,
    custom.value.network,
    custom.value.memoLabel,
    props.customChains,
  );
  emit("addCustom", chain);
  emit("update:modelValue", chain.id);
  custom.value = { name: "", symbol: "", network: "", memoLabel: "Memo / Tag" };
  adding.value = false;
  open.value = false;
}

watch(
  () => props.modelValue,
  () => {
    if (props.modelValue) open.value = false;
  },
);
</script>

<template>
  <div class="relative">
    <button
      ref="trigger"
      type="button"
      aria-haspopup="listbox"
      :aria-expanded="open"
      data-testid="chain-trigger"
      class="flex h-[2.15rem] w-full items-center gap-2 rounded-[0.65rem] border bg-panel px-2 text-left transition-colors duration-100 hover:bg-fill/40"
      :class="invalid ? 'border-danger' : 'border-line'"
      @click="toggle"
    >
      <ChainBadge :chain="selected" :size="22" />
      <span class="min-w-0 flex-1 truncate text-[0.78rem] text-ink">
        {{ selected ? chainLabel(selected) : "Choose a chain" }}
      </span>
      <Icon name="chevron-down" class="h-3 w-3 shrink-0 text-faint" />
    </button>

    <div v-if="open" class="fixed inset-0 z-30" @click="close" />
    <div
      v-if="open"
      class="absolute left-0 right-0 z-40 mt-1 overflow-hidden rounded-xl border border-line bg-panel shadow-xl"
    >
      <div class="border-b border-line p-2">
        <div class="flex h-8 items-center gap-1.5 rounded-lg border border-line px-2">
          <Icon name="search" class="h-3 w-3 text-faint" />
          <input
            ref="searchInput"
            v-model="query"
            placeholder="Search chains…"
            class="min-w-0 flex-1 bg-transparent text-[0.74rem] text-ink outline-none placeholder:text-faint"
            @keydown.esc.stop="close"
          />
        </div>
      </div>

      <div
        ref="listRoot"
        role="listbox"
        aria-label="Chains"
        class="max-h-64 overflow-y-auto p-1.5"
        @keydown="onOptionsKeydown"
      >
        <template v-for="[category, group] in filtered" :key="category">
          <p class="px-2 pb-1 pt-2 text-[0.66rem] font-medium uppercase tracking-[0.12em] text-faint">
            {{ category }}
          </p>
          <button
            v-for="chain in group"
            :key="chain.id"
            type="button"
            role="option"
            data-chain-option
            :aria-selected="chain.id === modelValue"
            class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition-colors duration-100 hover:bg-fill"
            :class="{ 'bg-fill/60': chain.id === modelValue }"
            @click="choose(chain)"
          >
            <ChainBadge :chain="chain" :size="24" />
            <span class="min-w-0 flex-1">
              <span class="block truncate text-[0.74rem] text-ink">{{ chain.name }}</span>
              <span class="block truncate text-[0.68rem] text-faint">{{ chain.network }}</span>
            </span>
            <Icon v-if="chain.id === modelValue" name="check" class="h-3.5 w-3.5 text-accent" />
          </button>
        </template>
        <p v-if="filtered.length === 0" class="px-2 py-6 text-center text-[0.7rem] text-faint">
          No chain matches “{{ query }}”.
        </p>
      </div>

      <div class="border-t border-line p-2">
        <button
          v-if="!adding"
          type="button"
          class="flex h-7 w-full items-center gap-1.5 rounded-lg px-2 text-[0.7rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
          @click="adding = true"
        >
          <Icon name="plus" class="h-3 w-3" />
          Add a custom chain
        </button>
        <div v-else class="space-y-1.5">
          <input
            v-model="custom.name"
            placeholder="Chain name, e.g. My Chain"
            class="field !h-7 text-[0.72rem]"
          />
          <div class="grid grid-cols-2 gap-1.5">
            <input v-model="custom.symbol" placeholder="Symbol" class="field !h-7 text-[0.72rem]" />
            <input v-model="custom.network" placeholder="Network" class="field !h-7 text-[0.72rem]" />
          </div>
          <input
            v-model="custom.memoLabel"
            placeholder="Memo field label"
            class="field !h-7 text-[0.72rem]"
          />
          <div class="flex justify-end gap-1.5 pt-0.5">
            <button
              type="button"
              class="h-6 rounded-md px-2 text-[0.66rem] text-muted hover:bg-fill"
              @click="adding = false"
            >
              Cancel
            </button>
            <button
              type="button"
              class="h-6 rounded-md bg-accent px-2 text-[0.66rem] font-medium text-accent-ink disabled:opacity-50"
              :disabled="!custom.name.trim()"
              @click="addCustom"
            >
              Add chain
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
