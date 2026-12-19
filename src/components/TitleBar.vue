<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "../lib/api";

const win = isTauri ? getCurrentWindow() : null;

const minimize = () => void win?.minimize();
const toggleMaximize = () => void win?.toggleMaximize();
const close = () => void win?.close();
</script>

<template>
  <header
    data-tauri-drag-region
    class="flex h-11 shrink-0 select-none items-center justify-between border-b border-line bg-shell pl-4 pr-2"
    @dblclick="toggleMaximize"
  >
    <div data-tauri-drag-region class="flex min-w-0 items-center gap-3">
      <span
        class="flex items-center gap-2"
      >
        <span
          class="grid h-6 w-6 place-items-center rounded-[7px] bg-accent text-accent-ink shadow-sm"
        >
          <svg
            viewBox="0 0 24 24"
            class="h-3.5 w-3.5"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <circle cx="8" cy="15" r="4" />
            <path d="M11 12l8-8M16.5 6.5 19 9" />
          </svg>
        </span>
        <span class="text-[0.78rem] font-semibold tracking-[-0.01em] text-ink">Krypto</span>
      </span>
      <span class="h-4 w-px bg-line"></span>
      <slot />
    </div>

    <div class="flex items-center">
      <button
        type="button"
        aria-label="Minimize"
        title="Minimize"
        class="grid h-8 w-9 place-items-center rounded-lg text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="minimize"
      >
        <svg
          viewBox="0 0 24 24"
          class="h-3.5 w-3.5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
        >
          <path d="M5 12h14" />
        </svg>
      </button>
      <button
        type="button"
        aria-label="Maximize"
        title="Maximize"
        class="grid h-8 w-9 place-items-center rounded-lg text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="toggleMaximize"
      >
        <svg
          viewBox="0 0 24 24"
          class="h-3 w-3"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
        >
          <rect x="5.5" y="5.5" width="13" height="13" rx="1.8" />
        </svg>
      </button>
      <button
        type="button"
        aria-label="Close"
        title="Close"
        class="grid h-8 w-9 place-items-center rounded-lg text-muted transition-colors duration-100 hover:bg-[#d5524b] hover:text-white"
        @click="close"
      >
        <svg
          viewBox="0 0 24 24"
          class="h-3.5 w-3.5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
        >
          <path d="M6 6l12 12M18 6L6 18" />
        </svg>
      </button>
    </div>
  </header>
</template>
