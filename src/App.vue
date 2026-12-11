<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
import AddressDialog from "./components/AddressDialog.vue";
import AddressRow from "./components/AddressRow.vue";
import DetailDialog from "./components/DetailDialog.vue";
import FileChip from "./components/FileChip.vue";
import Icon from "./components/Icon.vue";
import SettingsPanel from "./components/SettingsPanel.vue";
import TitleBar from "./components/TitleBar.vue";
import {
  APP_NAME,
  DEFAULT_SETTINGS,
  copyToClipboard,
  createDatabase,
  deleteAddress,
  getDbInfo,
  getWindowState,
  importAddresses,
  isTauri,
  listAddresses,
  loadSettings,
  openDatabase,
  openKoFi,
  pickKryptoCreatePath,
  pickKryptoOpenPath,
  pickOpenPath,
  pickSavePath,
  plural,
  readClipboard,
  readTextFile,
  recordUse,
  saveAddress,
  saveDatabaseCopy,
  saveSettings,
  showDatabaseInFolder,
  writeTextFile,
  type Address,
  type AddressInput,
  type DbInfo,
  type Settings,
} from "./lib/api";
import {
  allChains,
  chainById,
  type ChainDef,
  type CustomChain,
} from "./lib/chains";
import { applyAppearance, clampZoom, watchSystemTheme } from "./lib/theme";
import { exportCsv, parseBackup, toJson } from "./lib/transfer";
import {
  checkForUpdate,
  installUpdate,
  restartApp,
  type UpdateStatus,
} from "./lib/updater";

type Tab = "all" | "favorites" | "recent";

const TABS: { key: Tab; label: string }[] = [
  { key: "all", label: "All" },
  { key: "favorites", label: "Favorites" },
  { key: "recent", label: "Recent" },
];

const addresses = ref<Address[]>([]);
const settings = ref<Settings>({ ...DEFAULT_SETTINGS });
const dbInfo = ref<DbInfo | null>(null);
const dbBusy = ref(false);
const loading = ref(true);
const settingsOpen = ref(false);
const savingSettings = ref(false);
const dialogOpen = ref(false);
const editing = ref<Address | null>(null);
const dialogError = ref<string | null>(null);
const savingAddress = ref(false);
const detailId = ref<string | null>(null);
const copiedId = ref<string | null>(null);
const copiedField = ref<"address" | "memo" | null>(null);
const search = ref("");
const tab = ref<Tab>("all");
const chainFilter = ref("all");
const tagFilter = ref("all");
const notice = ref<string | null>(null);
const settingsNotice = ref<string | null>(null);
const updateStatus = ref<UpdateStatus>("idle");
const updateVersion = ref("");
const updateProgress = ref(0);
const searchInput = ref<HTMLInputElement | null>(null);
const lastChainId = ref("btc");

const win = isTauri ? getCurrentWindow() : null;
const appVersion = __APP_VERSION__;

let copyTimer: number | undefined;
let noticeTimer: number | undefined;
let settingsNoticeTimer: number | undefined;
let clipboardTimer: number | undefined;
let updateTimer: number | undefined;
let saveToken = 0;
let stopThemeWatch: (() => void) | null = null;
let shown = false;

const chains = computed<ChainDef[]>(() => allChains(settings.value.customChains));

function chainFor(address: Address): ChainDef {
  return (
    chainById(address.chainId, settings.value.customChains) ?? {
      id: address.chainId,
      name: address.chainName,
      symbol: address.symbol || address.chainName.slice(0, 4).toUpperCase(),
      network: address.network || address.chainName,
      category: "Imported",
      format: "basic",
      color: "#6B7280",
    }
  );
}

const detail = computed(() => addresses.value.find((entry) => entry.id === detailId.value) ?? null);
const detailChain = computed(() => (detail.value ? chainFor(detail.value) : undefined));

const favorites = computed(() => addresses.value.filter((entry) => entry.favorite).length);
const recentCount = computed(() => addresses.value.filter((entry) => entry.lastUsedAt).length);
const chainCount = computed(() => new Set(addresses.value.map((entry) => entry.chainId)).size);

const chainFilters = computed(() => {
  const map = new Map<string, { chain: ChainDef; count: number }>();
  for (const entry of addresses.value) {
    const chain = chainFor(entry);
    const current = map.get(entry.chainId);
    if (current) current.count += 1;
    else map.set(entry.chainId, { chain, count: 1 });
  }
  return Array.from(map.values()).sort((a, b) =>
    `${a.chain.name} ${a.chain.network}`.localeCompare(`${b.chain.name} ${b.chain.network}`),
  );
});

const tagFilters = computed(() => {
  const map = new Map<string, number>();
  for (const entry of addresses.value) {
    for (const tag of entry.tags) map.set(tag, (map.get(tag) ?? 0) + 1);
  }
  return Array.from(map.entries()).sort((a, b) => a[0].localeCompare(b[0]));
});

const allTags = computed(() => tagFilters.value.map(([tag]) => tag));

const filtered = computed(() => {
  const query = search.value.trim().toLowerCase();
  const list = addresses.value.filter((entry) => {
    if (tab.value === "favorites" && !entry.favorite) return false;
    if (tab.value === "recent" && !entry.lastUsedAt) return false;
    if (chainFilter.value !== "all" && entry.chainId !== chainFilter.value) return false;
    if (tagFilter.value !== "all" && !entry.tags.includes(tagFilter.value)) return false;
    if (!query) return true;
    return [
      entry.label,
      entry.address,
      entry.memo,
      entry.notes,
      entry.chainName,
      entry.network,
      entry.tags.join(" "),
    ]
      .join(" ")
      .toLowerCase()
      .includes(query);
  });

  return list.sort((a, b) => {
    if (tab.value === "recent") {
      return (b.lastUsedAt ?? "").localeCompare(a.lastUsedAt ?? "");
    }
    return a.label.localeCompare(b.label, undefined, { sensitivity: "base" });
  });
});

const subtitle = computed(() => {
  if (addresses.value.length === 0) return "Store receive addresses and memos for every chain.";
  const parts = [
    `${addresses.value.length} ${plural(addresses.value.length, "address", "addresses")}`,
    `${chainCount.value} ${plural(chainCount.value, "chain")}`,
    `${favorites.value} ${plural(favorites.value, "favorite")}`,
  ];
  return parts.join(" · ");
});

const initialChainId = computed(() => lastChainId.value);

const filteredActive = computed(
  () => chainFilter.value !== "all" || tagFilter.value !== "all" || search.value.trim().length > 0,
);

const updatePill = computed(() => {
  if (updateStatus.value === "available") return `v${updateVersion.value} available`;
  if (updateStatus.value === "downloading") return `Downloading ${updateProgress.value}%`;
  if (updateStatus.value === "ready") return `Restart to update`;
  return null;
});

function prettyError(message: unknown): string {
  const text = String(message ?? "Something went wrong.").replace(/^Error:\s*/, "");
  return text.split("\n")[0] || "Something went wrong.";
}

function setNotice(message: string): void {
  notice.value = message;
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => (notice.value = null), 6500);
}

function setSettingsNotice(message: string): void {
  settingsNotice.value = message;
  window.clearTimeout(settingsNoticeTimer);
  settingsNoticeTimer = window.setTimeout(() => (settingsNotice.value = null), 9000);
}

function setDataNotice(message: string): void {
  setSettingsNotice(message);
  setNotice(message);
}

async function reloadAddresses(): Promise<void> {
  try {
    addresses.value = await listAddresses();
    if (detailId.value && !addresses.value.some((entry) => entry.id === detailId.value)) {
      detailId.value = null;
    }
    if (chainFilter.value !== "all" && !chainFilters.value.some((item) => item.chain.id === chainFilter.value)) {
      chainFilter.value = "all";
    }
    if (tagFilter.value !== "all" && !tagFilters.value.some(([tag]) => tag === tagFilter.value)) {
      tagFilter.value = "all";
    }
  } catch (error) {
    setNotice(prettyError(error));
  }
}

async function refreshSettings(): Promise<void> {
  try {
    settings.value = await loadSettings();
    await applyAppearance(settings.value);
  } catch {
    /* keep defaults */
  }
}

async function updateSettings(patch: Partial<Settings>): Promise<void> {
  const next = { ...settings.value, ...patch };
  settings.value = next;
  void applyAppearance(next);

  const token = ++saveToken;
  savingSettings.value = true;
  try {
    const saved = await saveSettings(next);
    if (token === saveToken) {
      settings.value = saved;
      scheduleUpdateChecks();
    }
  } catch {
    if (token === saveToken) await refreshSettings();
  } finally {
    if (token === saveToken) savingSettings.value = false;
  }
}

function addCustomChain(chain: CustomChain): void {
  if (settings.value.customChains.some((item) => item.id === chain.id)) return;
  void updateSettings({ customChains: [...settings.value.customChains, chain] });
}

function setCopied(address: Address, field: "address" | "memo"): void {
  copiedId.value = address.id;
  copiedField.value = field;
  window.clearTimeout(copyTimer);
  copyTimer = window.setTimeout(() => {
    copiedId.value = null;
    copiedField.value = null;
  }, 1600);
}

function scheduleClipboardClear(value: string): void {
  window.clearTimeout(clipboardTimer);
  if (!settings.value.clearClipboard || !value) return;
  const seconds = Math.max(10, settings.value.clearClipboardSeconds);
  clipboardTimer = window.setTimeout(async () => {
    const current = await readClipboard();
    if (current === value) await copyToClipboard("");
  }, seconds * 1000);
}

async function markUsed(address: Address): Promise<void> {
  try {
    const updated = await recordUse(address.id);
    if (!updated) return;
    const index = addresses.value.findIndex((entry) => entry.id === updated.id);
    if (index >= 0) addresses.value[index] = updated;
  } catch {
    /* recency is best effort */
  }
}

async function copyAddress(address: Address): Promise<void> {
  if (!(await copyToClipboard(address.address))) return;
  setCopied(address, "address");
  scheduleClipboardClear(address.address);
  void markUsed(address);
}

async function copyMemo(address: Address): Promise<void> {
  if (!address.memo) return;
  if (!(await copyToClipboard(address.memo))) return;
  setCopied(address, "memo");
  scheduleClipboardClear(address.memo);
  void markUsed(address);
}

function openDetail(address: Address): void {
  detailId.value = address.id;
  void markUsed(address);
}

function openAdd(): void {
  editing.value = null;
  dialogError.value = null;
  dialogOpen.value = true;
}

function openEdit(address: Address): void {
  detailId.value = null;
  editing.value = address;
  dialogError.value = null;
  dialogOpen.value = true;
}

function closeDialog(): void {
  if (savingAddress.value) return;
  dialogOpen.value = false;
  editing.value = null;
  dialogError.value = null;
}

async function submitAddress(input: AddressInput): Promise<void> {
  savingAddress.value = true;
  dialogError.value = null;
  try {
    await saveAddress(input);
    lastChainId.value = input.chainId;
    await reloadAddresses();
    dialogOpen.value = false;
    editing.value = null;
    setNotice(input.id ? "Address updated." : "Address saved.");
  } catch (error) {
    dialogError.value = prettyError(error);
  } finally {
    savingAddress.value = false;
  }
}

async function removeAddress(address: Address): Promise<void> {
  try {
    await deleteAddress(address.id);
    detailId.value = null;
    await reloadAddresses();
    setNotice("Address deleted.");
  } catch (error) {
    setNotice(prettyError(error));
  }
}

async function toggleFavorite(address: Address): Promise<void> {
  const next = { ...address, favorite: !address.favorite };
  const index = addresses.value.findIndex((entry) => entry.id === address.id);
  if (index >= 0) addresses.value[index] = next;
  try {
    await saveAddress({
      id: address.id,
      label: address.label,
      address: address.address,
      chainId: address.chainId,
      chainName: address.chainName,
      symbol: address.symbol,
      network: address.network,
      memo: address.memo,
      notes: address.notes,
      tags: address.tags,
      favorite: next.favorite,
    });
  } catch (error) {
    if (index >= 0) addresses.value[index] = address;
    setNotice(prettyError(error));
  }
}

function openSettings(): void {
  settingsOpen.value = true;
}

function closeSettings(): void {
  settingsOpen.value = false;
}

function clearFilters(): void {
  search.value = "";
  chainFilter.value = "all";
  tagFilter.value = "all";
  tab.value = "all";
}

/* Storage file ---------------------------------------------------------------------- */

async function refreshDbInfo(): Promise<void> {
  try {
    dbInfo.value = await getDbInfo();
  } catch (error) {
    setNotice(prettyError(error));
  }
}

function directoryOf(path: string): string {
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index > 0 ? path.slice(0, index) : "";
}

function baseName(path: string): string {
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index >= 0 ? path.slice(index + 1) : path;
}

async function useDatabase(info: DbInfo, message: string): Promise<void> {
  dbInfo.value = info;
  search.value = "";
  tab.value = "all";
  chainFilter.value = "all";
  tagFilter.value = "all";
  detailId.value = null;
  await reloadAddresses();
  lastChainId.value = addresses.value[0]?.chainId ?? "btc";
  setNotice(message);
}

async function createDbFile(): Promise<void> {
  if (!isTauri) {
    setNotice("Choosing the storage file is available in the desktop app.");
    return;
  }
  if (!dbInfo.value || dbBusy.value) return;
  const folder = directoryOf(dbInfo.value.defaultPath);
  const preferred =
    dbInfo.value.defaultPath === dbInfo.value.path
      ? "Krypto-2.krypto"
      : baseName(dbInfo.value.defaultPath);
  const suggested = folder ? `${folder}\\${preferred}` : preferred;
  const path = await pickKryptoCreatePath(suggested);
  if (!path) return;
  dbBusy.value = true;
  try {
    const info = await createDatabase(path);
    await useDatabase(info, `Created ${info.name}.`);
  } catch (error) {
    setNotice(prettyError(error));
  } finally {
    dbBusy.value = false;
  }
}

async function openDbPath(path: string): Promise<void> {
  if (dbBusy.value) return;
  dbBusy.value = true;
  try {
    const info = await openDatabase(path);
    await useDatabase(info, `Opened ${info.name}.`);
  } catch (error) {
    setNotice(prettyError(error));
  } finally {
    dbBusy.value = false;
  }
}

async function openDbFile(): Promise<void> {
  if (!isTauri) {
    setNotice("Opening a storage file is available in the desktop app.");
    return;
  }
  if (dbBusy.value) return;
  const path = await pickKryptoOpenPath();
  if (!path) return;
  await openDbPath(path);
}

async function openRecentDb(path: string): Promise<void> {
  const exists = dbInfo.value?.recent.find((file) => file.path === path)?.exists ?? false;
  if (!exists) {
    setNotice("That file is missing. Use Open file to locate it.");
    return;
  }
  await openDbPath(path);
}

async function saveDbCopy(): Promise<void> {
  if (!isTauri) {
    setNotice("Saving a copy is available in the desktop app.");
    return;
  }
  if (!dbInfo.value || dbBusy.value) return;
  const stem = dbInfo.value.name.replace(/\.krypto$/i, "");
  const folder = directoryOf(dbInfo.value.path);
  const suggested = folder ? `${folder}\\${stem}-copy.krypto` : `${stem}-copy.krypto`;
  const path = await pickKryptoCreatePath(suggested);
  if (!path) return;
  dbBusy.value = true;
  try {
    await saveDatabaseCopy(path);
    setNotice(`Saved a copy as ${baseName(path)}.`);
  } catch (error) {
    setNotice(prettyError(error));
  } finally {
    dbBusy.value = false;
  }
}

async function revealDbFile(): Promise<void> {
  if (!isTauri) {
    setNotice("Showing the file is available in the desktop app.");
    return;
  }
  try {
    await showDatabaseInFolder();
  } catch (error) {
    setNotice(prettyError(error));
  }
}


/* Import / export ------------------------------------------------------------------ */

function backupName(extension: "json" | "csv"): string {
  return `Krypto-backup-${new Date().toISOString().slice(0, 10)}.${extension}`;
}

async function exportData(format: "json" | "csv"): Promise<void> {
  const content = format === "json" ? toJson(addresses.value, settings.value.customChains) : exportCsv(addresses.value);
  const name = backupName(format);
  try {
    if (isTauri) {
      const path = await pickSavePath(name);
      if (!path) return;
      await writeTextFile(path, content);
    } else {
      const blob = new Blob([content], { type: format === "json" ? "application/json" : "text/csv" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = name;
      link.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 2000);
    }
    setDataNotice(
      `Exported ${addresses.value.length} ${plural(addresses.value.length, "address", "addresses")} as ${format.toUpperCase()}.`,
    );
  } catch (error) {
    setDataNotice(prettyError(error));
  }
}

function pickBrowserFile(): Promise<string | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".json,.csv,application/json,text/csv";
    let settled = false;
    const finish = (value: string | null) => {
      if (settled) return;
      settled = true;
      resolve(value);
    };
    input.onchange = async () => {
      const file = input.files?.[0];
      if (!file) return finish(null);
      finish(await file.text());
    };
    input.addEventListener("cancel", () => finish(null), { once: true });
    input.click();
  });
}

async function importData(): Promise<void> {
  try {
    let text: string | null = null;
    if (isTauri) {
      const path = await pickOpenPath();
      if (!path) return;
      text = await readTextFile(path);
    } else {
      text = await pickBrowserFile();
    }
    if (!text) return;

    const parsed = parseBackup(text);
    if (parsed.entries.length === 0) {
      setDataNotice("No addresses were found in that file.");
      return;
    }

    const known = new Set(settings.value.customChains.map((chain) => chain.id));
    const additions = parsed.customChains.filter((chain) => !known.has(chain.id));
    if (additions.length > 0) {
      await updateSettings({ customChains: [...settings.value.customChains, ...additions] });
    }

    const result = await importAddresses(parsed.entries);
    await reloadAddresses();
    const skipped = result.skipped + parsed.skipped;
    setDataNotice(
      `Imported ${result.imported} ${plural(result.imported, "address", "addresses")}` +
        (skipped > 0 ? `; skipped ${skipped} duplicate or invalid ${plural(skipped, "entry", "entries")}.` : "."),
    );
  } catch (error) {
    setDataNotice(prettyError(error));
  }
}

/* Updates -------------------------------------------------------------------------- */

function scheduleUpdateChecks(): void {
  window.clearTimeout(updateTimer);
  if (!isTauri || !settings.value.autoUpdate) return;
  const delay = Math.max(60, settings.value.updateIntervalSeconds) * 1000;
  updateTimer = window.setTimeout(async () => {
    await checkUpdates(false);
    scheduleUpdateChecks();
  }, delay);
}

async function checkUpdates(manual: boolean): Promise<void> {
  if (!isTauri) {
    updateStatus.value = manual ? "current" : "idle";
    return;
  }
  if (updateStatus.value === "checking" || updateStatus.value === "downloading") return;

  updateStatus.value = "checking";
  try {
    const version = await checkForUpdate(isTauri);
    if (version) {
      updateVersion.value = version;
      updateStatus.value = "available";
      setNotice(`${APP_NAME} ${version} is available in Settings → Auto-update.`);
    } else {
      updateStatus.value = "current";
    }
  } catch {
    updateStatus.value = manual ? "error" : "idle";
  }
}

async function installUpdateNow(): Promise<void> {
  if (updateStatus.value !== "available") return;
  updateStatus.value = "downloading";
  updateProgress.value = 0;
  try {
    await installUpdate((percent) => {
      updateProgress.value = percent;
    });
    updateStatus.value = "ready";
    setNotice(`${APP_NAME} ${updateVersion.value} is ready. Restart to finish updating.`);
  } catch {
    updateStatus.value = "error";
  }
}

async function restartNow(): Promise<void> {
  try {
    await restartApp(isTauri);
  } catch {
    /* applied on next launch */
  }
}

/* Window and shortcuts ------------------------------------------------------------- */

function onWheel(event: WheelEvent): void {
  if (!event.ctrlKey && !event.metaKey) return;
  event.preventDefault();
  const next = clampZoom(settings.value.zoom + (event.deltaY > 0 ? -0.05 : 0.05));
  if (next !== settings.value.zoom) void updateSettings({ zoom: next });
}

function onKeydown(event: KeyboardEvent): void {
  const mod = event.ctrlKey || event.metaKey;
  if (event.key === "Escape") {
    if (dialogOpen.value) {
      closeDialog();
      return;
    }
    if (detailId.value) {
      detailId.value = null;
      return;
    }
    if (settingsOpen.value) {
      closeSettings();
    }
    return;
  }
  if (mod && event.key.toLowerCase() === "n") {
    event.preventDefault();
    if (!settingsOpen.value && !dialogOpen.value) openAdd();
    return;
  }
  if (mod && event.key.toLowerCase() === "f") {
    event.preventDefault();
    if (!settingsOpen.value) searchInput.value?.focus();
    return;
  }
  if (mod && event.key === ",") {
    event.preventDefault();
    if (settingsOpen.value) closeSettings();
    else openSettings();
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("wheel", onWheel, { passive: false });

  await refreshSettings();

  stopThemeWatch = watchSystemTheme(() => {
    if (settings.value.theme === "system") void applyAppearance(settings.value);
  });

  await refreshDbInfo();
  await reloadAddresses();
  lastChainId.value = addresses.value[0]?.chainId ?? "btc";
  loading.value = false;

  if (win) {
    try {
      const saved = await getWindowState();
      if (saved) {
        await win.setSize(new PhysicalSize(saved.width, saved.height));
        await win.setPosition(new PhysicalPosition(saved.x, saved.y));
        if (saved.maximized) await win.maximize();
      }
    } catch {
      /* fall back to the centered default size */
    } finally {
      if (!shown) {
        shown = true;
        await win.show();
      }
    }
  }

  scheduleUpdateChecks();
  if (settings.value.autoUpdate) void checkUpdates(false);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("wheel", onWheel);
  window.clearTimeout(copyTimer);
  window.clearTimeout(noticeTimer);
  window.clearTimeout(settingsNoticeTimer);
  window.clearTimeout(clipboardTimer);
  window.clearTimeout(updateTimer);
  stopThemeWatch?.();
});
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden rounded-[12px] border border-line bg-shell">
    <TitleBar>
      <FileChip
        :info="dbInfo"
        :busy="dbBusy"
        @create="createDbFile"
        @open="openDbFile"
        @copy="saveDbCopy"
        @reveal="revealDbFile"
        @recent="openRecentDb"
      />
    </TitleBar>

    <div class="flex min-h-0 flex-1 px-2 pb-2">
      <main
        class="flex min-h-0 flex-1 flex-col rounded-[20px] rounded-tl-[24px] border border-line bg-panel px-5 pb-2.5 pt-4"
      >
        <SettingsPanel
          v-if="settingsOpen"
          class="mx-auto w-full max-w-3xl"
          :settings="settings"
          :saving="savingSettings"
          :version="appVersion"
          :address-count="addresses.length"
          :update-status="updateStatus"
          :update-version="updateVersion"
          :update-progress="updateProgress"
          :notice="settingsNotice"
          @close="closeSettings"
          @update="updateSettings"
          @check-update="checkUpdates(true)"
          @install-update="installUpdateNow"
          @restart="restartNow"
          @export-data="exportData"
          @import-data="importData"
        />

        <template v-else>
          <header class="flex items-start justify-between gap-4">
            <div class="min-w-0">
              <div class="flex items-center gap-2">
                <h1 class="text-[1.5rem] font-semibold leading-tight tracking-[-0.02em] text-ink">
                  Addresses
                </h1>
                <span
                  v-if="addresses.length > 0"
                  class="rounded-full bg-fill px-1.5 py-0.5 text-[0.6rem] font-medium tabnum text-muted"
                  >{{ addresses.length }}</span
                >
              </div>
              <p class="mt-0.5 truncate text-[0.72rem] text-faint">{{ subtitle }}</p>
            </div>

            <div class="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                class="flex h-8 items-center gap-1.5 rounded-xl bg-accent px-3 text-[0.76rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90"
                @click="openAdd"
              >
                <Icon name="plus" class="h-3 w-3" />
                Add address
              </button>
              <button
                type="button"
                aria-label="Settings"
                title="Settings (Ctrl + ,)"
                class="grid h-8 w-8 place-items-center rounded-xl border border-line text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
                @click="openSettings"
              >
                <Icon name="settings" class="h-3.5 w-3.5" />
              </button>
            </div>
          </header>

          <div
            v-if="notice"
            class="mt-3 flex items-start gap-2 rounded-xl border border-line bg-fill/60 px-3 py-2"
          >
            <span class="mt-1 h-1.5 w-1.5 shrink-0 rounded-full bg-positive" />
            <p class="min-w-0 flex-1 text-[0.7rem] leading-4 text-muted">{{ notice }}</p>
            <button
              type="button"
              aria-label="Dismiss"
              class="grid h-5 w-5 shrink-0 place-items-center rounded-md text-faint transition-colors duration-100 hover:bg-panel hover:text-ink"
              @click="notice = null"
            >
              <Icon name="x" class="h-3 w-3" />
            </button>
          </div>

          <div class="mt-3 flex items-center gap-2">
            <div class="relative min-w-0 flex-1">
              <Icon
                name="search"
                class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-faint"
              />
              <input
                ref="searchInput"
                v-model="search"
                placeholder="Search label, address, memo, tag, or notes"
                class="field !h-9 selectable pl-8 pr-14 text-[0.76rem]"
                spellcheck="false"
              />
              <kbd
                class="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 rounded border border-line bg-fill/60 px-1 py-0.5 text-[0.55rem] text-faint"
                >Ctrl F</kbd
              >
            </div>
            <select
              v-model="chainFilter"
              aria-label="Filter by chain"
              class="h-9 max-w-[11rem] rounded-xl border border-line bg-panel px-2.5 text-[0.72rem] text-ink outline-none focus:border-accent-line"
            >
              <option value="all">All chains</option>
              <option v-for="item in chainFilters" :key="item.chain.id" :value="item.chain.id">
                {{ item.chain.name }} · {{ item.count }}
              </option>
            </select>
            <select
              v-model="tagFilter"
              aria-label="Filter by tag"
              class="h-9 max-w-[9rem] rounded-xl border border-line bg-panel px-2.5 text-[0.72rem] text-ink outline-none focus:border-accent-line"
              :disabled="tagFilters.length === 0"
            >
              <option value="all">All tags</option>
              <option v-for="[tag, count] in tagFilters" :key="tag" :value="tag">
                {{ tag }} · {{ count }}
              </option>
            </select>
          </div>

          <div class="mt-2.5 flex items-center justify-between gap-3">
            <div class="flex items-center gap-0.5 rounded-lg bg-fill/60 p-0.5">
              <button
                v-for="item in TABS"
                :key="item.key"
                type="button"
                class="flex h-7 items-center gap-1.5 rounded-md px-2.5 text-[0.72rem] font-medium transition-colors duration-100"
                :class="
                  tab === item.key ? 'bg-panel text-ink shadow-sm' : 'text-faint hover:text-ink'
                "
                @click="tab = item.key"
              >
                {{ item.label }}
                <span class="tabnum text-[0.6rem] text-faint">{{
                  item.key === "all" ? addresses.length : item.key === "favorites" ? favorites : recentCount
                }}</span>
              </button>
            </div>
            <span class="text-[0.64rem] text-faint">
              {{ filtered.length }} {{ plural(filtered.length, "match", "matches") }}
            </span>
          </div>

          <div class="mt-2 min-h-0 flex-1 overflow-y-auto scroll-fade pr-1">
            <div v-if="loading" class="grid h-full place-items-center">
              <p class="text-[0.74rem] text-faint">Loading your addresses…</p>
            </div>

            <div v-else-if="addresses.length === 0" class="grid h-full place-items-center px-6">
              <div class="flex max-w-[22rem] flex-col items-center text-center">
                <span
                  class="grid h-14 w-14 place-items-center rounded-2xl border border-line bg-fill/40 text-muted"
                >
                  <Icon name="wallet" class="h-6 w-6" />
                </span>
                <h2 class="mt-3 text-[1rem] font-semibold tracking-[-0.015em] text-ink">
                  Your address book is empty
                </h2>
                <p class="mt-1 text-[0.72rem] leading-5 text-faint">
                  Add a receive address for Bitcoin, XRP, Solana, Hedera, XDC, Ethereum, or any of
                  the 40+ built-in chains. Memos and destination tags are stored too.
                </p>
                <div class="mt-3 flex items-center gap-2">
                  <button
                    type="button"
                    class="flex h-8 items-center gap-1.5 rounded-lg bg-accent px-3 text-[0.74rem] font-medium text-accent-ink"
                    @click="openAdd"
                  >
                    <Icon name="plus" class="h-3 w-3" />
                    Add your first address
                  </button>
                  <button
                    type="button"
                    class="h-8 rounded-lg border border-line px-3 text-[0.74rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
                    @click="importData"
                  >
                    Import
                  </button>
                </div>
              </div>
            </div>

            <div v-else-if="filtered.length === 0" class="grid h-full place-items-center px-6">
              <div class="flex max-w-[20rem] flex-col items-center text-center">
                <span
                  class="grid h-12 w-12 place-items-center rounded-2xl border border-line bg-fill/40 text-muted"
                >
                  <Icon name="search" class="h-5 w-5" />
                </span>
                <h2 class="mt-4 text-[0.95rem] font-semibold text-ink">No addresses match</h2>
                <p class="mt-1 text-[0.72rem] leading-5 text-faint">
                  Try a different search, chain, or tag.
                </p>
                <button
                  v-if="filteredActive"
                  type="button"
                  class="mt-4 h-8 rounded-lg border border-line px-3 text-[0.72rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
                  @click="clearFilters"
                >
                  Clear filters
                </button>
              </div>
            </div>

            <div v-else class="space-y-1.5 pb-2">
              <AddressRow
                v-for="entry in filtered"
                :key="entry.id"
                :address="entry"
                :chain="chainFor(entry)"
                :copied-field="copiedId === entry.id ? copiedField : null"
                @open="openDetail"
                @copy="copyAddress"
                @copy-memo="copyMemo"
                @edit="openEdit"
                @favorite="toggleFavorite"
              />
            </div>
          </div>

          <footer
            class="mt-1 flex shrink-0 items-center justify-between gap-3 border-t border-line pt-2 text-[0.62rem] text-faint"
          >
            <div class="flex min-w-0 items-center gap-3">
              <span class="inline-flex items-center gap-1">
                <Icon name="lock" class="h-3 w-3 text-muted" />
                Stored locally
              </span>
              <span class="hidden truncate sm:inline">
                {{ addresses.length }}
                {{ plural(addresses.length, "address", "addresses") }}
                · {{ chainCount }} {{ plural(chainCount, "chain") }}
              </span>
            </div>
            <div class="flex shrink-0 items-center gap-2.5">
              <button
                v-if="updatePill"
                type="button"
                class="flex items-center gap-1 rounded-full border border-line px-2 py-0.5 text-[0.6rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
                @click="openSettings"
              >
                <span class="h-1.5 w-1.5 rounded-full bg-positive" />
                {{ updatePill }}
              </button>
              <button
                type="button"
                class="flex items-center gap-1 text-[0.62rem] font-medium text-[#e11d48] transition-colors duration-100 hover:text-[#be123c]"
                title="Support development on Ko-fi"
                @click="openKoFi"
              >
                ❤️ Give Back
              </button>
            </div>
          </footer>
        </template>
      </main>
    </div>

    <AddressDialog
      :open="dialogOpen"
      :editing="editing"
      :chains="chains"
      :custom-chains="settings.customChains"
      :existing-tags="allTags"
      :saving="savingAddress"
      :server-error="dialogError"
      :initial-chain-id="initialChainId"
      @close="closeDialog"
      @save="submitAddress"
      @add-custom="addCustomChain"
    />

    <DetailDialog
      :address="detail"
      :chain="detailChain"
      :copied-field="detail && copiedId === detail.id ? copiedField : null"
      @close="detailId = null"
      @edit="openEdit"
      @delete="removeAddress"
      @copy="copyAddress"
      @copy-memo="copyMemo"
      @favorite="toggleFavorite"
    />
  </div>
</template>
