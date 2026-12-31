<script setup lang="ts">
import {
  ACCENT_OPTIONS,
  FONT_OPTIONS,
  FONT_SCALE_OPTIONS,
  THEME_OPTIONS,
  MIN_CLIPBOARD_SECONDS,
  MAX_CLIPBOARD_SECONDS,
  MAX_SIDEBAR_WIDTH,
  MIN_UPDATE_INTERVAL_SECONDS,
  MIN_SIDEBAR_WIDTH,
  REPO_LABEL,
  clampSidebarWidth,
  describeInterval,
  openKoFi,
  openRepo,
  plural,
  updateLabel,
  type Settings,
  type ThemeMode,
} from "../lib/api";
import type { UpdateStatus } from "../lib/updater";
import { computed, ref } from "vue";
import { useFocusTrap } from "../lib/focus";
import Icon from "./Icon.vue";
import IntervalInput from "./IntervalInput.vue";
import Toggle from "./Toggle.vue";

const props = defineProps<{
  settings: Settings;
  saving: boolean;
  version: string;
  addressCount: number;
  updateStatus: UpdateStatus;
  updateVersion: string;
  updateProgress: number;
  notice: string | null;
}>();

const emit = defineEmits<{
  close: [];
  update: [patch: Partial<Settings>];
  checkUpdate: [];
  installUpdate: [];
  restart: [];
  exportData: [format: "json" | "csv"];
  importData: [];
}>();

const themes: { key: ThemeMode; label: string }[] = [
  { key: "light", label: "Light" },
  { key: "dark", label: "Dark" },
  { key: "system", label: "System" },
];

function onUpdateInterval(value: number): void {
  emit("update", { updateIntervalSeconds: value });
}

function onClipboardSeconds(event: Event): void {
  const input = event.target as HTMLInputElement;
  const raw = Number(input.value);
  const value = Math.min(
    MAX_CLIPBOARD_SECONDS,
    Math.max(MIN_CLIPBOARD_SECONDS, Math.round(raw) || MIN_CLIPBOARD_SECONDS),
  );
  input.value = String(value);
  emit("update", { clearClipboardSeconds: value });
}

function onFont(event: Event): void {
  emit("update", { fontFamily: (event.target as HTMLSelectElement).value });
}

function onZoom(event: Event): void {
  emit("update", { zoom: Number((event.target as HTMLInputElement).value) / 100 });
}

function onSidebarWidth(event: Event): void {
  emit("update", {
    sidebarWidth: clampSidebarWidth(Number((event.target as HTMLInputElement).value)),
  });
}

function busy(): boolean {
  return props.updateStatus === "checking" || props.updateStatus === "downloading";
}

const panelRoot = ref<HTMLElement | null>(null);
useFocusTrap(panelRoot, computed(() => true));
</script>

<template>
  <section
    ref="panelRoot"
    role="dialog"
    aria-modal="true"
    aria-label="Settings"
    class="flex min-h-0 flex-1 flex-col"
  >
    <div class="flex items-start justify-between gap-3">
      <div>
        <p class="text-[0.66rem] font-bold uppercase tracking-[0.16em] text-faint">Preferences</p>
        <h2 class="display-title mt-0.5 text-[1.45rem] font-semibold tracking-[-0.02em] text-ink">
          Settings
        </h2>
      </div>
      <button
        type="button"
        aria-label="Close settings"
        title="Close settings"
        class="grid h-7 w-7 place-items-center rounded-lg text-faint transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="emit('close')"
      >
        <Icon name="x" class="h-3.5 w-3.5" />
      </button>
    </div>

    <div class="mt-3 min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
      <div class="rounded-2xl border border-line px-3.5 py-3">
        <p class="text-[0.66rem] font-medium uppercase tracking-[0.12em] text-faint">Appearance</p>

        <div class="mt-2.5 flex items-center justify-between gap-3">
          <span class="text-[0.8rem] text-ink">Mode</span>
          <div class="flex rounded-lg bg-fill p-0.5">
            <button
              v-for="theme in themes"
              :key="theme.key"
              type="button"
              class="rounded-[0.4rem] px-2.5 py-1 text-[0.72rem] font-medium transition-colors duration-100"
              :class="
                settings.theme === theme.key ? 'bg-panel text-ink shadow-sm' : 'text-faint hover:text-ink'
              "
              @click="emit('update', { theme: theme.key })"
            >
              {{ theme.label }}
            </button>
          </div>
        </div>

        <div class="mt-2.5 border-t border-line pt-2.5">
          <div class="flex items-center justify-between gap-3">
            <span class="text-[0.8rem] text-ink">Theme</span>
            <span class="text-[0.68rem] text-faint">Light and dark variants</span>
          </div>
          <div class="mt-2 grid grid-cols-2 gap-1.5">
            <button
              v-for="option in THEME_OPTIONS"
              :key="option.value"
              type="button"
              :aria-pressed="settings.palette === option.value"
              class="flex items-center gap-2 rounded-xl border px-2.5 py-2 text-left transition-colors duration-100"
              :class="
                settings.palette === option.value
                  ? 'border-accent-line bg-accent-soft text-ink'
                  : 'border-line text-muted hover:bg-fill hover:text-ink'
              "
              @click="emit('update', { palette: option.value })"
            >
              <span
                class="flex h-5 w-8 shrink-0 overflow-hidden rounded-[5px] border border-line shadow-sm"
              >
                <span class="flex-1" :style="{ background: option.light }" />
                <span class="flex-1" :style="{ background: option.dark }" />
                <span class="w-2" :style="{ background: option.accent }" />
              </span>
              <span class="flex-1 text-[0.7rem] font-medium">{{ option.label }}</span>
              <Icon
                v-if="settings.palette === option.value"
                name="check"
                class="h-3 w-3 text-accent"
              />
            </button>
          </div>
        </div>

        <div class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5">
          <span class="text-[0.8rem] text-ink">Accent</span>
          <div class="flex items-center gap-1.5">
            <button
              v-for="accent in ACCENT_OPTIONS"
              :key="accent.label"
              type="button"
              :aria-label="accent.label"
              :title="accent.label"
              class="h-5 w-5 rounded-full border transition-transform duration-100 hover:scale-110"
              :class="
                settings.accent === accent.value
                  ? 'ring-2 ring-accent ring-offset-2 ring-offset-panel'
                  : 'border-line'
              "
              :style="{
                background: accent.value || 'linear-gradient(135deg,#0f1117 50%,#ecedef 50%)',
              }"
              @click="emit('update', { accent: accent.value })"
            />
          </div>
        </div>

        <div class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5">
          <label for="font-family" class="text-[0.8rem] text-ink">Font</label>
          <select
            id="font-family"
            :value="settings.fontFamily"
            class="h-7 max-w-[11rem] rounded-lg border border-line bg-panel px-2 pr-6 text-[0.74rem] text-ink"
            @change="onFont"
          >
            <option v-for="font in FONT_OPTIONS" :key="font" :value="font">{{ font }}</option>
          </select>
        </div>

        <div class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5">
          <span class="text-[0.8rem] text-ink">Text size</span>
          <div class="flex rounded-lg bg-fill p-0.5">
            <button
              v-for="size in FONT_SCALE_OPTIONS"
              :key="size.label"
              type="button"
              class="rounded-[0.4rem] px-2 py-1 text-[0.7rem] font-medium transition-colors duration-100"
              :class="
                settings.fontScale === size.value
                  ? 'bg-panel text-ink shadow-sm'
                  : 'text-faint hover:text-ink'
              "
              @click="emit('update', { fontScale: size.value })"
            >
              {{ size.label }}
            </button>
          </div>
        </div>

        <div class="mt-2.5 border-t border-line pt-2.5">
          <div class="flex items-center justify-between gap-3">
            <label for="sidebar-width" class="text-[0.8rem] text-ink">Sidebar width</label>
            <span class="w-12 text-right text-[0.72rem] tabnum text-muted"
              >{{ settings.sidebarWidth }} px</span
            >
          </div>
          <input
            id="sidebar-width"
            type="range"
            :min="MIN_SIDEBAR_WIDTH"
            :max="MAX_SIDEBAR_WIDTH"
            step="10"
            :value="clampSidebarWidth(settings.sidebarWidth)"
            aria-label="Sidebar width in pixels"
            class="mt-2 w-full accent-[var(--accent)]"
            @input="onSidebarWidth"
          />
          <p class="text-[0.66rem] text-faint">You can also drag the sidebar border.</p>
        </div>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">Start on sign-in</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              Open Krypto automatically when you sign in to this device.
            </p>
          </div>
          <Toggle
            label="Start on sign-in"
            :checked="settings.autoStart"
            @change="(value) => emit('update', { autoStart: value })"
          />
        </div>

        <div class="mt-2.5 flex items-start justify-between gap-3 border-t border-line pt-2.5">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">Minimize to system tray</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              Closing the window hides Krypto to the tray instead of quitting. Reopen or quit from
              the tray icon.
            </p>
          </div>
          <Toggle
            label="Minimize to system tray"
            :checked="settings.minimizeToTray"
            @change="(value) => emit('update', { minimizeToTray: value })"
          />
        </div>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">Clear clipboard after copy</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              After copying an address, clear it from the clipboard so it does not linger. Only
              clears when the clipboard still holds the copied address.
            </p>
          </div>
          <Toggle
            label="Clear clipboard after copy"
            :checked="settings.clearClipboard"
            @change="(value) => emit('update', { clearClipboard: value })"
          />
        </div>

        <div
          class="mt-2 flex items-center justify-between gap-3 border-t border-line pt-2 transition-opacity duration-150"
          :class="{ 'opacity-45': !settings.clearClipboard }"
        >
          <span class="text-[0.77rem] text-muted">After</span>
          <div class="flex items-center gap-1.5">
            <input
              :value="settings.clearClipboardSeconds"
              type="number"
              :min="MIN_CLIPBOARD_SECONDS"
              :max="MAX_CLIPBOARD_SECONDS"
              :disabled="!settings.clearClipboard"
              aria-label="Clipboard clear delay in seconds"
              class="h-7 w-16 rounded-lg border border-line bg-panel px-1.5 text-right text-[0.74rem] tabnum text-ink disabled:bg-fill disabled:text-faint"
              @change="onClipboardSeconds"
            />
            <span class="text-[0.7rem] text-faint">seconds</span>
          </div>
        </div>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-center justify-between gap-3">
          <span class="text-[0.8rem] font-medium text-ink">Data</span>
          <span class="text-[0.7rem] tabnum text-faint"
            >{{ addressCount }} {{ plural(addressCount, "address", "addresses") }}</span
          >
        </div>
        <p class="mt-1 text-[0.68rem] leading-4 text-faint">
          Unlimited addresses stored locally in SQLite. Export a lossless JSON backup or a
          spreadsheet-friendly CSV.
        </p>
        <div class="mt-2 flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            class="flex h-7 items-center gap-1.5 rounded-lg border border-line px-2.5 text-[0.7rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
            @click="emit('exportData', 'json')"
          >
            <Icon name="download" class="h-3 w-3" />
            Export JSON
          </button>
          <button
            type="button"
            class="flex h-7 items-center gap-1.5 rounded-lg border border-line px-2.5 text-[0.7rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
            @click="emit('exportData', 'csv')"
          >
            <Icon name="download" class="h-3 w-3" />
            Export CSV
          </button>
          <button
            type="button"
            class="flex h-7 items-center gap-1.5 rounded-lg border border-line px-2.5 text-[0.7rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
            @click="emit('importData')"
          >
            <Icon name="upload" class="h-3 w-3" />
            Import
          </button>
        </div>
        <p v-if="notice" role="status" aria-live="polite" class="mt-1.5 text-[0.66rem] leading-4 text-muted">{{ notice }}</p>
        <p v-if="settings.customChains.length > 0" class="mt-1 text-[0.64rem] text-faint">
          {{ settings.customChains.length }}
          {{ plural(settings.customChains.length, "custom chain", "custom chains") }} defined.
        </p>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">Auto-update</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              Check GitHub Releases for a newer Krypto and install it in the background.
            </p>
          </div>
          <Toggle
            label="Auto-update"
            :checked="settings.autoUpdate"
            @change="(value) => emit('update', { autoUpdate: value })"
          />
        </div>

        <div
          class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5 transition-opacity duration-150"
          :class="{ 'opacity-45': !settings.autoUpdate }"
        >
          <span class="text-[0.77rem] text-muted">Check every</span>
          <IntervalInput
            id="update-interval"
            :model-value="settings.updateIntervalSeconds"
            :min="MIN_UPDATE_INTERVAL_SECONDS"
            :disabled="!settings.autoUpdate"
            @update:model-value="onUpdateInterval"
          />
        </div>
        <p v-if="settings.autoUpdate" class="mt-1 text-[0.64rem] text-faint">
          Checks {{ describeInterval(settings.updateIntervalSeconds) }} apart.
        </p>

        <div class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5">
          <p class="min-w-0 flex-1 text-[0.68rem] leading-4 text-faint">
            {{ updateLabel(updateStatus, updateVersion, updateProgress) }}
          </p>
          <button
            v-if="updateStatus === 'available'"
            type="button"
            class="h-7 rounded-lg bg-accent px-2.5 text-[0.72rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90"
            @click="emit('installUpdate')"
          >
            Install
          </button>
          <button
            v-else-if="updateStatus === 'ready'"
            type="button"
            class="h-7 rounded-lg bg-accent px-2.5 text-[0.72rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90"
            @click="emit('restart')"
          >
            Restart
          </button>
          <button
            v-else
            type="button"
            :disabled="busy()"
            class="h-7 rounded-lg border border-line px-2.5 text-[0.72rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink disabled:opacity-50"
            @click="emit('checkUpdate')"
          >
            Check now
          </button>
        </div>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-center justify-between gap-3">
          <span class="text-[0.8rem] text-ink">Zoom</span>
          <div class="flex items-center gap-2">
            <span class="w-10 text-right text-[0.72rem] tabnum text-muted"
              >{{ Math.round(settings.zoom * 100) }}%</span
            >
            <button
              type="button"
              class="h-6 rounded-md border border-line px-2 text-[0.66rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
              @click="emit('update', { zoom: 1 })"
            >
              Reset
            </button>
          </div>
        </div>
        <input
          type="range"
          min="80"
          max="180"
          step="5"
          :value="Math.round(settings.zoom * 100)"
          aria-label="Interface zoom"
          class="mt-2 w-full accent-[var(--accent)]"
          @input="onZoom"
        />
        <p class="text-[0.66rem] text-faint">Ctrl + mouse wheel zooms the interface at any time.</p>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-center justify-between gap-3">
          <span class="text-[0.8rem] text-ink">Krypto</span>
          <span class="text-[0.7rem] tabnum text-faint">v{{ version }}</span>
        </div>
        <p class="mt-1 text-[0.68rem] leading-4 text-faint">
          A local address book for dozens of chains. Only public receive addresses are stored; no
          private keys or seed phrases.
        </p>
        <div class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1">
          <button
            type="button"
            class="flex items-center gap-1 truncate text-left text-[0.66rem] text-faint transition-colors duration-100 hover:text-accent"
            @click="openRepo"
          >
            {{ REPO_LABEL }}
            <Icon name="external" class="h-2.5 w-2.5" />
          </button>
          <button
            type="button"
            class="flex items-center gap-1 text-[0.68rem] font-medium text-heart transition-opacity duration-100 hover:opacity-80"
            title="Support development on Ko-fi"
            @click="openKoFi"
          >
            ❤️ Give Back
          </button>
        </div>
      </div>
    </div>

    <div class="mt-auto flex items-center justify-between border-t border-line pt-2.5">
      <span class="inline-flex items-center gap-1 text-[0.64rem] text-faint">
        <Icon name="lock" class="h-3 w-3 text-muted" />
        {{ saving ? "Saving…" : "Saved on this device" }}
      </span>
      <button
        type="button"
        class="h-7 rounded-lg bg-accent px-3 text-[0.74rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90"
        @click="emit('close')"
      >
        Done
      </button>
    </div>
  </section>
</template>
