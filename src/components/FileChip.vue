<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import Icon from "./Icon.vue";
import type { DbInfo } from "../lib/api";

const props = withDefaults(defineProps<{ info: DbInfo | null; busy?: boolean }>(), { busy: false });

const emit = defineEmits<{
  (event: "create"): void;
  (event: "open"): void;
  (event: "saveAs"): void;
  (event: "reveal"): void;
  (event: "recent", path: string): void;
}>();

const menuOpen = ref(false);
const root = ref<HTMLElement | null>(null);

const name = computed(() => props.info?.name ?? "Krypto.krypto");
const missing = computed(() => props.info !== null && !props.info.exists);
const directory = computed(() => {
  const path = props.info?.path ?? "";
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index > 0 ? path.slice(0, index) : path;
});
const recent = computed(() => props.info?.recent.slice(0, 5) ?? []);

const menuRoot = ref<HTMLElement | null>(null);

watch(menuOpen, async (open) => {
  if (!open) return;
  await nextTick();
  menuRoot.value?.querySelector<HTMLElement>("[role='menuitem']:not([disabled])")?.focus();
});

function onMenuKeydown(event: KeyboardEvent): void {
  const items = Array.from(
    menuRoot.value?.querySelectorAll<HTMLElement>("[role='menuitem']:not([disabled])") ?? [],
  );
  if (items.length === 0) return;
  const current = items.indexOf(document.activeElement as HTMLElement);
  if (event.key === "ArrowDown") {
    event.preventDefault();
    items[(current + 1) % items.length]?.focus();
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    items[(current - 1 + items.length) % items.length]?.focus();
  } else if (event.key === "Home") {
    event.preventDefault();
    items[0]?.focus();
  } else if (event.key === "End") {
    event.preventDefault();
    items[items.length - 1]?.focus();
  }
}

function toggle(): void {
  if (props.busy) return;
  menuOpen.value = !menuOpen.value;
}

function close(): void {
  menuOpen.value = false;
}

function choose(action: "create" | "open" | "saveAs" | "reveal"): void {
  close();
  if (action === "create") emit("create");
  else if (action === "open") emit("open");
  else if (action === "saveAs") emit("saveAs");
  else emit("reveal");
}

function chooseRecent(path: string, exists: boolean): void {
  if (!exists) return;
  close();
  emit("recent", path);
}

function parentOf(path: string): string {
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index > 0 ? path.slice(0, index) : "";
}

function onPointerDown(event: PointerEvent): void {
  if (!menuOpen.value) return;
  if (root.value && !root.value.contains(event.target as Node)) close();
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape" && menuOpen.value) {
    event.stopImmediatePropagation();
    close();
  }
}

onMounted(() => {
  window.addEventListener("pointerdown", onPointerDown);
  window.addEventListener("keydown", onKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("pointerdown", onPointerDown);
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div ref="root" class="relative min-w-0">
    <button
      type="button"
      class="flex h-6 max-w-[16rem] items-center gap-1 rounded-md border border-line bg-panel px-1.5 text-[0.66rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
      :class="missing ? 'border-[#b45309]/50 text-[#b45309] hover:text-[#b45309]' : ''"
      :title="info?.path ?? 'Storage file'"
      :aria-expanded="menuOpen"
      aria-haspopup="menu"
      :disabled="busy"
      @click="toggle"
    >
      <Icon
        :name="missing ? 'alert' : 'database'"
        class="h-3 w-3 shrink-0"
        :class="missing ? '' : 'text-faint'"
      />
      <span class="truncate">{{ name }}</span>
      <span v-if="missing" class="shrink-0 text-[0.68rem]">not found</span>
      <Icon name="chevron-down" class="h-2.5 w-2.5 shrink-0 opacity-70" />
    </button>

    <div
      v-if="menuOpen"
      ref="menuRoot"
      role="menu"
      aria-label="Storage file"
      @keydown="onMenuKeydown"
      class="absolute left-0 top-[calc(100%+4px)] z-50 w-[17.5rem] overflow-hidden rounded-xl border border-line bg-shell p-1 shadow-[0_12px_32px_rgba(0,0,0,0.28)]"
    >
      <p class="truncate px-2 pb-1 pt-1 text-[0.68rem] tracking-[0.03em] text-faint" :title="info?.path">
        {{ directory || "No file selected" }}
      </p>
      <button
        type="button"
        role="menuitem"
        class="flex h-7 w-full items-center gap-2 rounded-lg px-2 text-left text-[0.7rem] text-ink/85 transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="choose('create')"
      >
        <Icon name="plus" class="h-3 w-3 text-faint" />
        New file…
      </button>
      <button
        type="button"
        role="menuitem"
        class="flex h-7 w-full items-center gap-2 rounded-lg px-2 text-left text-[0.7rem] text-ink/85 transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="choose('open')"
      >
        <Icon name="inbox" class="h-3 w-3 text-faint" />
        Open file…
      </button>
      <button
        type="button"
        role="menuitem"
        class="flex h-7 w-full items-center gap-2 rounded-lg px-2 text-left text-[0.7rem] text-ink/85 transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="choose('saveAs')"
      >
        <Icon name="download" class="h-3 w-3 text-faint" />
        Save As…
      </button>
      <button
        type="button"
        role="menuitem"
        class="flex h-7 w-full items-center gap-2 rounded-lg px-2 text-left text-[0.7rem] text-ink/85 transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="choose('reveal')"
      >
        <Icon name="external" class="h-3 w-3 text-faint" />
        Show in folder
      </button>

      <div v-if="recent.length > 0" class="mt-1 border-t border-line pt-1">
        <p class="px-2 pb-0.5 text-[0.68rem] uppercase tracking-[0.06em] text-faint">Recent</p>
        <button
          v-for="file in recent"
          :key="file.path"
          type="button"
          role="menuitem"
          :disabled="!file.exists"
          :title="file.exists ? file.path : `${file.path} (missing)`"
          class="flex w-full items-center gap-2 rounded-lg px-2 py-1 text-left transition-colors duration-100"
          :class="
            file.exists
              ? 'hover:bg-fill'
              : 'cursor-default opacity-45'
          "
          @click="chooseRecent(file.path, file.exists)"
        >
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[0.68rem] text-ink/85">{{ file.name }}</span>
            <span class="block truncate text-[0.66rem] text-faint">{{ parentOf(file.path) }}</span>
          </span>
          <span class="shrink-0 text-[0.66rem] text-faint">{{ file.exists ? "" : "missing" }}</span>
        </button>
      </div>
    </div>
  </div>
</template>
