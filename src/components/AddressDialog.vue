<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  chainLabel,
  memoHintFor,
  memoIsNumeric,
  memoLabelFor,
  type ChainDef,
  type CustomChain,
} from "../lib/chains";
import { validateAddress, validateMemo } from "../lib/validate";
import type { Address, AddressInput } from "../lib/api";
import ChainPicker from "./ChainPicker.vue";
import Icon from "./Icon.vue";
import Toggle from "./Toggle.vue";
import jsQR from "jsqr";

const props = defineProps<{
  open: boolean;
  editing: Address | null;
  chains: ChainDef[];
  customChains: CustomChain[];
  existingTags: string[];
  saving: boolean;
  serverError: string | null;
  initialChainId?: string;
}>();

const emit = defineEmits<{
  close: [];
  save: [input: AddressInput];
  addCustom: [chain: CustomChain];
}>();

const chainId = ref("btc");
const label = ref("");
const address = ref("");
const memo = ref("");
const notes = ref("");
const tagsText = ref("");
const favorite = ref(false);
const touched = ref(false);
const scanning = ref(false);
const scanError = ref<string | null>(null);
const addressInput = ref<HTMLInputElement | null>(null);
const fileInput = ref<HTMLInputElement | null>(null);

const chain = computed(() => props.chains.find((item) => item.id === chainId.value));
const addressCheck = computed(() => validateAddress(chain.value, address.value));
const memoCheck = computed(() => validateMemo(chain.value, memo.value));
const tagList = computed(() =>
  tagsText.value
    .split(/[,;]/)
    .map((tag) => tag.trim())
    .filter(Boolean)
    .slice(0, 12),
);
const suggestions = computed(() => {
  const current = new Set(tagList.value.map((tag) => tag.toLowerCase()));
  return props.existingTags.filter((tag) => !current.has(tag.toLowerCase())).slice(0, 8);
});

const canSave = computed(
  () =>
    Boolean(chain.value) &&
    address.value.trim().length > 0 &&
    addressCheck.value.ok &&
    memoCheck.value.ok &&
    label.value.trim().length <= 80,
);

function reset(): void {
  const entry = props.editing;
  chainId.value = entry?.chainId ?? props.initialChainId ?? "btc";
  label.value = entry?.label ?? "";
  address.value = entry?.address ?? "";
  memo.value = entry?.memo ?? "";
  notes.value = entry?.notes ?? "";
  tagsText.value = entry?.tags.join(", ") ?? "";
  favorite.value = entry?.favorite ?? false;
  touched.value = false;
  scanError.value = null;
}

watch(
  () => [props.open, props.editing] as const,
  async ([open]) => {
    if (!open) return;
    reset();
    await nextTick();
    addressInput.value?.focus();
  },
  { immediate: true },
);

function addTag(tag: string): void {
  if (tagList.value.length >= 12) return;
  tagsText.value = [...tagList.value, tag].join(", ");
}

function close(): void {
  if (props.saving) return;
  emit("close");
}

function save(): void {
  touched.value = true;
  if (!canSave.value || !chain.value) return;
  emit("save", {
    id: props.editing?.id ?? null,
    label: label.value.trim() || chain.value.name,
    address: address.value.trim(),
    chainId: chain.value.id,
    chainName: chain.value.name,
    symbol: chain.value.symbol,
    network: chain.value.network,
    memo: memo.value.trim(),
    notes: notes.value.trim(),
    tags: tagList.value,
    favorite: favorite.value,
  });
}

function parseQrPayload(raw: string): { address: string; memo: string; chainId: string | null } {
  let value = raw.trim();
  let memoValue = "";
  let inferred: string | null = null;
  const scheme = /^([a-z][a-z0-9+.-]*):(.*)$/i.exec(value);
  if (scheme) {
    const name = scheme[1].toLowerCase();
    value = scheme[2];
    const map: Record<string, string> = {
      bitcoin: "btc",
      ethereum: "eth",
      ripple: "xrp",
      solana: "sol",
      stellar: "xlm",
      "web+stellar": "xlm",
      ton: "ton",
      tron: "trx",
      litecoin: "ltc",
      dogecoin: "doge",
      cardano: "ada",
      cosmos: "atom",
    };
    inferred = map[name] ?? null;
    if (name === "web+stellar" && value.startsWith("pay")) {
      value = value.replace(/^pay\??/, "");
    }
  }
  const [path, queryString] = value.split("?");
  if (queryString) {
    const params = new URLSearchParams(queryString);
    memoValue = params.get("dt") ?? params.get("tag") ?? params.get("memo") ?? params.get("message") ?? "";
    const destination = params.get("destination");
    if (destination) value = destination;
    else value = path || value;
  } else {
    value = path;
  }
  return { address: decodeURIComponent(value).trim(), memo: memoValue, chainId: inferred };
}

async function onFile(event: Event): Promise<void> {
  const file = (event.target as HTMLInputElement).files?.[0];
  if (!file) return;
  scanning.value = true;
  scanError.value = null;
  try {
    const bitmap = await createImageBitmap(file);
    const canvas = document.createElement("canvas");
    const scale = Math.min(1, 1200 / Math.max(bitmap.width, bitmap.height));
    canvas.width = Math.max(1, Math.round(bitmap.width * scale));
    canvas.height = Math.max(1, Math.round(bitmap.height * scale));
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (!context) throw new Error("Canvas is unavailable.");
    context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    const image = context.getImageData(0, 0, canvas.width, canvas.height);
    const result = jsQR(image.data, image.width, image.height);
    if (!result) {
      scanError.value = "No QR code was found in that image.";
      return;
    }
    const parsed = parseQrPayload(result.data);
    if (!parsed.address) {
      scanError.value = "The QR code did not contain an address.";
      return;
    }
    address.value = parsed.address;
    if (parsed.memo) memo.value = parsed.memo;
    if (parsed.chainId && props.chains.some((item) => item.id === parsed.chainId)) {
      chainId.value = parsed.chainId;
    }
    touched.value = true;
  } catch {
    scanError.value = "That image could not be read.";
  } finally {
    scanning.value = false;
    if (fileInput.value) fileInput.value.value = "";
  }
}
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/35 p-4"
    @mousedown.self="close"
  >
    <section
      class="flex max-h-[90%] w-[min(570px,100%)] flex-col overflow-hidden rounded-2xl border border-line bg-panel shadow-2xl"
    >
      <div class="flex items-center justify-between gap-3 border-b border-line px-5 py-3.5">
        <div>
          <p class="text-[0.6rem] font-medium uppercase tracking-[0.15em] text-faint">
            {{ editing ? "Edit address" : "New address" }}
          </p>
          <h2 class="display-title mt-0.5 text-[1.25rem] font-semibold tracking-[-0.015em] text-ink">
            {{ editing ? editing.label : "Save a receive address" }}
          </h2>
        </div>
        <button
          type="button"
          aria-label="Close"
          class="grid h-7 w-7 place-items-center rounded-lg text-faint transition-colors duration-100 hover:bg-fill hover:text-ink"
          @click="close"
        >
          <Icon name="x" class="h-3.5 w-3.5" />
        </button>
      </div>

      <div
        v-if="serverError"
        class="flex items-start gap-2 border-b border-danger/20 bg-danger/5 px-5 py-2.5"
      >
        <Icon name="alert" class="mt-px h-3.5 w-3.5 shrink-0 text-danger" />
        <p class="min-w-0 flex-1 text-[0.7rem] leading-4 text-danger">{{ serverError }}</p>
      </div>

      <div class="min-h-0 flex-1 space-y-3 overflow-y-auto px-5 py-4">
        <div>
          <label class="mb-1 block text-[0.68rem] font-medium text-muted">Chain</label>
          <ChainPicker
            v-model="chainId"
            :chains="chains"
            :custom-chains="customChains"
            :invalid="touched && !chain"
            @add-custom="(value) => emit('addCustom', value)"
          />
        </div>

        <div>
          <label for="address-value" class="mb-1 block text-[0.68rem] font-medium text-muted">
            Address
          </label>
          <div class="relative">
            <input
              id="address-value"
              ref="addressInput"
              v-model="address"
              spellcheck="false"
              autocomplete="off"
              class="field selectable pr-9 font-mono text-[0.76rem]"
              :class="
                touched && address.length > 0 && !addressCheck.ok
                  ? '!border-danger'
                  : address.length > 0 && addressCheck.ok
                    ? '!border-positive/50'
                    : ''
              "
              placeholder="Paste the public receive address"
              @blur="touched = true"
            />
            <span
              v-if="address.length > 0 && addressCheck.ok"
              class="absolute right-2.5 top-1/2 -translate-y-1/2 text-positive"
            >
              <Icon name="check" class="h-3.5 w-3.5" />
            </span>
          </div>
          <p
            v-if="touched && address.length > 0 && !addressCheck.ok"
            class="mt-1 text-[0.66rem] text-danger"
          >
            {{ addressCheck.message }}
          </p>
          <p v-else class="mt-1 text-[0.66rem] text-faint">
            {{ chain ? `Checked for ${chainLabel(chain)}.` : "Choose a chain to validate the format." }}
          </p>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label for="address-label" class="mb-1 block text-[0.68rem] font-medium text-muted"
              >Label</label
            >
            <input
              id="address-label"
              v-model="label"
              maxlength="80"
              class="field"
              placeholder="e.g. Binance deposit"
            />
          </div>
          <div>
            <label for="address-memo" class="mb-1 block text-[0.68rem] font-medium text-muted">
              {{ memoLabelFor(chain) }}
              <span class="font-normal text-faint">· optional</span>
            </label>
            <input
              id="address-memo"
              v-model="memo"
              class="field font-mono text-[0.76rem]"
              :inputmode="memoIsNumeric(chain) ? 'numeric' : 'text'"
              :placeholder="memoIsNumeric(chain) ? 'e.g. 48291033' : 'e.g. 881245'"
            />
          </div>
        </div>
        <p v-if="memo.length > 0 && !memoCheck.ok" class="text-[0.66rem] text-danger">
          {{ memoCheck.message }}
        </p>
        <p v-else class="text-[0.66rem] text-faint">{{ memoHintFor(chain) }}</p>

        <div>
          <label for="address-tags" class="mb-1 block text-[0.68rem] font-medium text-muted"
            >Tags</label
          >
          <input
            id="address-tags"
            v-model="tagsText"
            class="field"
            placeholder="Comma separated, e.g. exchange, cold"
          />
          <div v-if="suggestions.length > 0" class="mt-1.5 flex flex-wrap gap-1">
            <button
              v-for="tag in suggestions"
              :key="tag"
              type="button"
              class="rounded-full border border-line px-1.5 py-0.5 text-[0.6rem] text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
              @click="addTag(tag)"
            >
              {{ tag }}
            </button>
          </div>
        </div>

        <div>
          <label for="address-notes" class="mb-1 block text-[0.68rem] font-medium text-muted"
            >Notes</label
          >
          <textarea
            id="address-notes"
            v-model="notes"
            rows="2"
            maxlength="2000"
            class="field field-area selectable"
            placeholder="Optional details you want to remember"
          />
        </div>

        <div class="flex items-center justify-between gap-3 rounded-xl border border-line px-3 py-2">
          <div>
            <p class="text-[0.76rem] text-ink">Favorite</p>
            <p class="text-[0.64rem] text-faint">Pin this address to the Favorites tab.</p>
          </div>
          <Toggle label="Favorite" :checked="favorite" @change="favorite = $event" />
        </div>

        <div class="flex items-center justify-between gap-3">
          <div class="min-w-0">
            <p class="text-[0.66rem] text-faint">Scan a QR code from an image or screenshot.</p>
            <p v-if="scanError" class="text-[0.66rem] text-danger">{{ scanError }}</p>
          </div>
          <button
            type="button"
            class="flex h-7 shrink-0 items-center gap-1.5 rounded-lg border border-line px-2.5 text-[0.7rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink disabled:opacity-50"
            :disabled="scanning"
            @click="fileInput?.click()"
          >
            <Icon name="image" class="h-3 w-3" />
            {{ scanning ? "Reading…" : "Scan QR" }}
          </button>
          <input
            ref="fileInput"
            type="file"
            accept="image/*"
            class="hidden"
            @change="onFile"
          />
        </div>
      </div>

      <div class="flex items-center justify-between gap-3 border-t border-line px-5 py-3">
        <span class="text-[0.64rem] text-faint">Only the public address is stored.</span>
        <div class="flex items-center gap-2">
          <button
            type="button"
            class="h-8 rounded-lg border border-line px-3 text-[0.74rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
            @click="close"
          >
            Cancel
          </button>
          <button
            type="button"
            class="flex h-8 items-center gap-1.5 rounded-lg bg-accent px-3 text-[0.74rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90 disabled:opacity-50"
            :disabled="!canSave || saving"
            @click="save"
          >
            <Icon name="check" class="h-3 w-3" />
            {{ saving ? "Saving…" : editing ? "Save changes" : "Add address" }}
          </button>
        </div>
      </div>
    </section>
  </div>
</template>
