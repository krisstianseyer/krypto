<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { fullDate, relativeTime, type Address } from "../lib/api";
import { chainLabel, memoLabelFor, type ChainDef } from "../lib/chains";
import { paymentUri, qrContentsNote } from "../lib/qr";
import { useFocusTrap } from "../lib/focus";
import ChainBadge from "./ChainBadge.vue";
import Icon from "./Icon.vue";
import QrCode from "./QrCode.vue";

const props = defineProps<{
  address: Address | null;
  chain?: ChainDef;
  copiedField: "address" | "memo" | null;
}>();

const emit = defineEmits<{
  close: [];
  edit: [address: Address];
  delete: [address: Address];
  copy: [address: Address];
  copyMemo: [address: Address];
  favorite: [address: Address];
}>();

const confirming = ref(false);
const dialogRoot = ref<HTMLElement | null>(null);
useFocusTrap(dialogRoot, computed(() => props.address !== null));

const qrValue = computed(() =>
  props.address ? paymentUri(props.chain, props.address.address, props.address.memo) ?? props.address.address : "",
);
const qrNote = computed(() => (props.address ? qrContentsNote(props.chain, props.address.memo) : ""));
const qrLabel = computed(() =>
  props.address
    ? `QR code to receive ${props.chain?.symbol ?? props.address.symbol}: ${qrNote.value}`
    : "QR code",
);

watch(
  () => props.address?.id,
  () => {
    confirming.value = false;
  },
);

const memoLabel = computed(() => memoLabelFor(props.chain));

function remove(): void {
  if (!props.address) return;
  if (!confirming.value) {
    confirming.value = true;
    return;
  }
  emit("delete", props.address);
}
</script>

<template>
  <div
    v-if="address"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/35 p-4"
    @mousedown.self="emit('close')"
  >
    <section
      ref="dialogRoot"
      role="dialog"
      aria-modal="true"
      aria-labelledby="detail-dialog-title"
      class="flex max-h-[90%] w-[min(660px,100%)] flex-col overflow-hidden rounded-2xl border border-line bg-panel shadow-2xl"
    >
      <div class="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
        <div class="flex min-w-0 items-center gap-3">
          <ChainBadge :chain="chain" :size="38" />
          <div class="min-w-0">
            <p class="truncate text-[0.64rem] font-semibold uppercase tracking-[0.14em] text-accent">
              {{
                chain
                  ? `${chain.symbol} · ${chain.network}`
                  : `${address.chainName} · ${address.network}`
              }}
            </p>
            <div class="flex items-center gap-1.5">
              <h2
                id="detail-dialog-title"
                class="display-title truncate text-[1.25rem] font-semibold tracking-[-0.015em] text-ink"
              >
                {{ address.label }}
              </h2>
              <button
                type="button"
                :aria-label="address.favorite ? 'Remove favorite' : 'Add favorite'"
                class="shrink-0 transition-colors duration-100"
                :class="address.favorite ? 'text-star' : 'text-faint hover:text-ink'"
                @click="emit('favorite', address)"
              >
                <Icon name="star" :filled="address.favorite" class="h-3.5 w-3.5" />
              </button>
            </div>
            <p class="truncate text-[0.64rem] text-faint">
              {{ chain ? chainLabel(chain) : `${address.chainName} · ${address.network}` }}
            </p>
          </div>
        </div>
        <button
          type="button"
          aria-label="Close"
          class="grid h-7 w-7 place-items-center rounded-lg text-faint transition-colors duration-100 hover:bg-fill hover:text-ink"
          @click="emit('close')"
        >
          <Icon name="x" class="h-3.5 w-3.5" />
        </button>
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4">
        <div class="flex gap-4">
          <div class="min-w-0 flex-1 space-y-3">
            <div class="rounded-xl border border-line px-3.5 py-2.5">
              <div class="flex items-center justify-between gap-2">
                <span class="text-[0.68rem] font-medium uppercase tracking-[0.11em] text-faint"
                  >Address</span
                >
                <button
                  type="button"
                  class="flex h-6 items-center gap-1 rounded-md px-1.5 text-[0.64rem] font-medium transition-colors duration-100"
                  :class="
                    copiedField === 'address'
                      ? 'text-positive'
                      : 'text-muted hover:bg-fill hover:text-ink'
                  "
                  @click="emit('copy', address)"
                >
                  <Icon :name="copiedField === 'address' ? 'check' : 'copy'" class="h-3 w-3" />
                  {{ copiedField === "address" ? "Copied" : "Copy" }}
                </button>
              </div>
              <p class="selectable mt-1 break-all font-mono text-[0.78rem] leading-5 text-ink">
                {{ address.address }}
              </p>
            </div>

            <div v-if="address.memo" class="rounded-xl border border-line px-3.5 py-2.5">
              <div class="flex items-center justify-between gap-2">
                <span class="text-[0.68rem] font-medium uppercase tracking-[0.11em] text-faint">
                  {{ memoLabel }}
                </span>
                <button
                  type="button"
                  class="flex h-6 items-center gap-1 rounded-md px-1.5 text-[0.64rem] font-medium transition-colors duration-100"
                  :class="
                    copiedField === 'memo' ? 'text-positive' : 'text-muted hover:bg-fill hover:text-ink'
                  "
                  @click="emit('copyMemo', address)"
                >
                  <Icon :name="copiedField === 'memo' ? 'check' : 'copy'" class="h-3 w-3" />
                  {{ copiedField === "memo" ? "Copied" : "Copy" }}
                </button>
              </div>
              <p class="selectable mt-1 break-all font-mono text-[0.78rem] leading-5 text-ink">
                {{ address.memo }}
              </p>
            </div>

            <div v-if="address.tags.length > 0" class="flex flex-wrap gap-1">
              <span v-for="tag in address.tags" :key="tag" class="chip">{{ tag }}</span>
            </div>

            <div v-if="address.notes" class="rounded-xl border border-line px-3.5 py-2.5">
              <span class="text-[0.68rem] font-medium uppercase tracking-[0.11em] text-faint"
                >Notes</span
              >
              <p class="selectable mt-1 whitespace-pre-wrap text-[0.74rem] leading-5 text-muted">
                {{ address.notes }}
              </p>
            </div>

            <div class="grid grid-cols-2 gap-x-3 gap-y-1.5 text-[0.64rem]">
              <div>
                <p class="text-faint">Added</p>
                <p class="text-muted">{{ fullDate(address.createdAt) }}</p>
              </div>
              <div>
                <p class="text-faint">Updated</p>
                <p class="text-muted">{{ fullDate(address.updatedAt) }}</p>
              </div>
              <div>
                <p class="text-faint">Last used</p>
                <p class="text-muted">{{ relativeTime(address.lastUsedAt) }}</p>
              </div>
              <div>
                <p class="text-faint">Times used</p>
                <p class="tabnum text-muted">{{ address.useCount }}</p>
              </div>
            </div>
          </div>

          <div class="flex w-[216px] shrink-0 flex-col items-center gap-2">
            <QrCode :value="qrValue" :size="188" :label="qrLabel" />
            <p
              class="rounded-lg px-2 py-1 text-center text-[0.66rem] font-medium leading-4"
              :class="
                address.memo && qrNote.includes('separately')
                  ? 'border border-danger/30 bg-danger/5 text-danger'
                  : 'text-faint'
              "
            >
              {{ qrNote }}
            </p>
          </div>
        </div>
      </div>

      <div class="flex items-center justify-between gap-3 border-t border-line px-5 py-3">
        <button
          type="button"
          class="flex h-8 items-center gap-1.5 rounded-lg border px-2.5 text-[0.7rem] font-medium transition-colors duration-100"
          :class="
            confirming
              ? 'border-danger/40 bg-danger/5 text-danger'
              : 'border-line text-muted hover:bg-fill hover:text-ink'
          "
          @click="remove"
        >
          <Icon name="trash" class="h-3 w-3" />
          {{ confirming ? "Confirm delete" : "Delete" }}
        </button>
        <div class="flex items-center gap-2">
          <button
            type="button"
            class="h-8 rounded-lg border border-line px-3 text-[0.74rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
            @click="emit('close')"
          >
            Close
          </button>
          <button
            type="button"
            class="flex h-8 items-center gap-1.5 rounded-lg bg-accent px-3 text-[0.74rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90"
            @click="emit('edit', address)"
          >
            <Icon name="pencil" class="h-3 w-3" />
            Edit
          </button>
        </div>
      </div>
    </section>
  </div>
</template>
