<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { relativeTime, type Address, type DbInfo } from "../lib/api";
import { chainLabel, memoLabelFor, type ChainDef } from "../lib/chains";
import { paymentUri, qrContentsNote } from "../lib/qr";
import ChainBadge from "./ChainBadge.vue";
import Icon from "./Icon.vue";
import QrCode from "./QrCode.vue";

const props = defineProps<{
  address: Address | null;
  chain?: ChainDef;
  copiedField: "address" | "memo" | null;
  fileInfo: DbInfo | null;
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

watch(
  () => props.address?.id,
  () => {
    confirming.value = false;
  },
);

const memoLabel = computed(() => memoLabelFor(props.chain));
const qrValue = computed(() =>
  props.address ? paymentUri(props.chain, props.address.address, props.address.memo) ?? props.address.address : "",
);
const qrNote = computed(() =>
  props.address ? qrContentsNote(props.chain, props.address.memo) : "",
);
const qrLabel = computed(() =>
  props.address
    ? `QR code to receive ${props.chain?.symbol ?? props.address.symbol}: ${qrNote.value}`
    : "QR code",
);
const addedLabel = computed(() => {
  if (!props.address) return "—";
  const date = new Date(props.address.createdAt);
  if (Number.isNaN(date.getTime())) return "—";
  return date.toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" });
});
const fileFolder = computed(() => {
  const path = props.fileInfo?.path ?? "";
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index > 0 ? path.slice(0, index) : "Stored on this device";
});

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
  <aside
    class="flex h-full w-[clamp(304px,23vw,336px)] shrink-0 flex-col border-l border-line bg-inspector"
  >
    <template v-if="address">
      <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 pt-5">
        <div class="flex items-start justify-between gap-2">
          <div class="flex min-w-0 items-start gap-2.5">
            <ChainBadge :chain="chain" :size="34" />
            <div class="min-w-0">
              <p class="truncate text-[0.66rem] font-semibold uppercase tracking-[0.15em] text-accent">
                {{
                  chain
                    ? `${chain.symbol} · ${chain.network}`
                    : `${address.chainName} · ${address.network}`
                }}
              </p>
              <h2
                class="display-title mt-0.5 line-clamp-2 break-words text-[1.18rem] font-semibold leading-[1.15] tracking-[-0.015em] text-ink"
                :title="address.label"
              >
                {{ address.label }}
              </h2>
            </div>
          </div>
          <div class="flex shrink-0 items-center gap-0.5">
            <button
              type="button"
              :aria-label="address.favorite ? 'Remove favorite' : 'Add favorite'"
              :title="address.favorite ? 'Remove favorite' : 'Add favorite'"
              class="grid h-6 w-6 place-items-center rounded-lg border transition-colors duration-100"
              :class="
                address.favorite
                  ? 'border-[#c69b31]/40 bg-[#c69b31]/10 text-star'
                  : 'border-line text-faint hover:bg-fill hover:text-ink'
              "
              @click="emit('favorite', address)"
            >
              <Icon name="star" :filled="address.favorite" class="h-3 w-3" />
            </button>
            <button
              type="button"
              aria-label="Close details"
              title="Close details"
              class="grid h-6 w-6 place-items-center rounded-lg text-faint transition-colors duration-100 hover:bg-fill hover:text-ink"
              @click="emit('close')"
            >
              <Icon name="x" class="h-3 w-3" />
            </button>
          </div>
        </div>

        <p class="mt-2 truncate text-[0.64rem] text-faint">
          {{ chain ? chainLabel(chain) : `${address.chainName} · ${address.network}` }}
        </p>

        <div v-if="address.tags.length > 0" class="mt-2.5 flex flex-wrap gap-1">
          <span v-for="tag in address.tags" :key="tag" class="chip">{{ tag }}</span>
        </div>

        <div class="mt-3.5 rounded-xl border border-line bg-panel/75 px-3 py-2.5">
          <div class="flex items-center justify-between gap-2">
            <span class="text-[0.66rem] font-semibold uppercase tracking-[0.13em] text-faint"
              >Address</span
            >
            <button
              type="button"
              class="flex h-5 items-center gap-1 rounded-md px-1.5 text-[0.68rem] font-medium transition-colors duration-100"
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
          <p class="selectable mt-1.5 break-all font-mono text-[0.68rem] leading-4 text-ink">
            {{ address.address }}
          </p>
        </div>

        <div
          v-if="address.memo"
          class="mt-2 rounded-xl border border-accent-line bg-accent-soft px-3 py-2.5"
        >
          <div class="flex items-center justify-between gap-2">
            <span class="text-[0.66rem] font-semibold uppercase tracking-[0.13em] text-faint">
              {{ memoLabel }}
            </span>
            <button
              type="button"
              class="flex h-5 items-center gap-1 rounded-md px-1.5 text-[0.68rem] font-medium transition-colors duration-100"
              :class="
                copiedField === 'memo' ? 'text-positive' : 'text-muted hover:bg-fill hover:text-ink'
              "
              @click="emit('copyMemo', address)"
            >
              <Icon :name="copiedField === 'memo' ? 'check' : 'copy'" class="h-3 w-3" />
              {{ copiedField === "memo" ? "Copied" : "Copy" }}
            </button>
          </div>
          <p class="selectable mt-1 break-all font-mono text-[0.92rem] font-semibold tracking-[-0.01em] text-ink">
            {{ address.memo }}
          </p>
        </div>

        <div class="mt-3 rounded-2xl border border-line bg-panel/75 p-3">
          <div class="flex items-start gap-3">
            <QrCode :value="qrValue" :size="118" :label="qrLabel" />
            <div class="min-w-0 flex-1 pt-1">
              <p class="text-[0.66rem] font-semibold uppercase tracking-[0.13em] text-accent">
                Receive
              </p>
              <p class="display-title mt-0.5 text-[0.95rem] font-semibold leading-tight text-ink">
                Scan to receive
              </p>
              <p
                class="mt-1 rounded-lg px-2 py-1 text-[0.66rem] font-medium leading-4"
                :class="
                  address.memo && qrNote.includes('separately')
                    ? 'border border-danger/30 bg-danger/5 text-danger'
                    : 'text-muted'
                "
              >
                {{ qrNote }}
              </p>
              <p class="mt-2 flex items-start gap-1 text-[0.68rem] leading-4 text-muted">
                <Icon name="shield" class="mt-0.5 h-2.5 w-2.5 shrink-0 text-positive" />
                Test scan before sharing.
              </p>
            </div>
          </div>
        </div>

        <div v-if="address.notes" class="mt-2.5 rounded-xl border border-line px-3 py-2.5">
          <p class="text-[0.66rem] font-semibold uppercase tracking-[0.13em] text-faint">Note</p>
          <p class="selectable mt-1 whitespace-pre-wrap text-[0.66rem] leading-4 text-muted">
            {{ address.notes }}
          </p>
        </div>

        <div class="mt-3.5 grid grid-cols-3 gap-2 border-t border-line pt-3">
          <div>
            <p class="text-[0.66rem] font-semibold uppercase tracking-[0.11em] text-faint">Added</p>
            <p class="mt-0.5 text-[0.64rem] text-muted">{{ addedLabel }}</p>
          </div>
          <div>
            <p class="text-[0.66rem] font-semibold uppercase tracking-[0.11em] text-faint">
              Last used
            </p>
            <p class="mt-0.5 text-[0.64rem] text-muted">{{ relativeTime(address.lastUsedAt) }}</p>
          </div>
          <div>
            <p class="text-[0.66rem] font-semibold uppercase tracking-[0.11em] text-faint">Uses</p>
            <p class="tabnum mt-0.5 text-[0.64rem] text-muted">{{ address.useCount }}</p>
          </div>
        </div>

        <div
          class="mt-3.5 flex items-center gap-2.5 rounded-xl border border-line bg-panel/60 px-3 py-2.5"
          :title="fileInfo?.path ?? 'Local storage file'"
        >
          <span class="grid h-7 w-7 shrink-0 place-items-center rounded-lg bg-fill text-muted">
            <Icon name="database" class="h-3.5 w-3.5" />
          </span>
          <div class="min-w-0 flex-1">
            <p class="truncate text-[0.68rem] font-medium text-ink">
              {{ fileInfo?.name ?? "Krypto.krypto" }}
            </p>
            <p class="truncate text-[0.68rem] text-faint">
              {{ fileFolder }} · stored locally
            </p>
          </div>
          <span
            class="h-1.5 w-1.5 shrink-0 rounded-full"
            :class="fileInfo && !fileInfo.exists ? 'bg-danger' : 'bg-positive'"
          />
        </div>

        <p class="mt-3 flex items-start gap-1.5 text-[0.68rem] leading-4 text-faint">
          <Icon name="lock" class="mt-0.5 h-3 w-3 shrink-0 text-muted" />
          Only public addresses are stored. Krypto never asks for private keys or seed phrases.
        </p>
      </div>

      <div class="flex shrink-0 items-center gap-2 border-t border-line bg-inspector px-4 py-3">
        <button
          type="button"
          class="flex h-9 flex-1 items-center justify-center gap-1.5 rounded-xl bg-accent px-3 text-[0.72rem] font-semibold text-accent-ink shadow-sm transition-opacity duration-100 hover:opacity-90"
          @click="emit('edit', address)"
        >
          <Icon name="pencil" class="h-3 w-3" />
          Edit address
        </button>
        <button
          v-if="!confirming"
          type="button"
          aria-label="Delete address"
          title="Delete address"
          class="grid h-9 w-9 shrink-0 place-items-center rounded-xl border border-line text-faint transition-colors duration-100 hover:border-danger/40 hover:bg-danger/5 hover:text-danger"
          @click="remove"
        >
          <Icon name="trash" class="h-3.5 w-3.5" />
        </button>
        <button
          v-else
          type="button"
          class="h-9 shrink-0 rounded-xl border border-danger/40 bg-danger/10 px-3 text-[0.68rem] font-semibold text-danger"
          @click="remove"
        >
          Confirm delete
        </button>
      </div>
    </template>

    <div v-else class="flex h-full flex-col items-center justify-center px-8 text-center">
      <span class="grid h-14 w-14 place-items-center rounded-2xl border border-line bg-panel text-muted">
        <Icon name="qr" class="h-5 w-5" />
      </span>
      <p class="display-title mt-3 text-[1.05rem] font-semibold text-ink">Nothing selected</p>
      <p class="mt-1 text-[0.68rem] leading-4 text-faint">
        Choose an address from the ledger to see its QR code, memo, tags, and notes.
      </p>
    </div>
  </aside>
</template>
