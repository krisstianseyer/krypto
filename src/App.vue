<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
import AddressDialog from "./components/AddressDialog.vue";
import AddressInspector from "./components/AddressInspector.vue";
import AddressRow from "./components/AddressRow.vue";
import ChainBadge from "./components/ChainBadge.vue";
import DetailDialog from "./components/DetailDialog.vue";
import FileChip from "./components/FileChip.vue";
import Icon from "./components/Icon.vue";
import SettingsPanel from "./components/SettingsPanel.vue";
import TitleBar from "./components/TitleBar.vue";
import {
  APP_NAME,
  DEFAULT_SETTINGS,
  MAX_SIDEBAR_WIDTH,
  MIN_SIDEBAR_WIDTH,
  chunkedDelayMs,
  clampSidebarWidth,
  copyToClipboard,
  createDatabaseGrant,
  deleteAddress,
  getDbInfo,
  getWindowState,
  importAddresses,
  isTauri,
  listAddresses,
  loadSettings,
  openDatabaseGrant,
  openKoFi,
  openRecentDatabase,
  pickAndReadBackup,
  pickCreateDatabaseGrant,
  pickOpenDatabaseGrant,
  pickSaveDatabaseGrant,
  plural,
  readClipboard,
  recordUse,
  restoreAddresses,
  saveAddress,
  saveDatabaseAsGrant,
  saveSettings,
  saveTextFileWithDialog,
  showDatabaseInFolder,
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
import { classifyEntries, exportCsv, parseBackup, toJson } from "./lib/transfer";
import {
  checkForUpdate,
  installUpdate,
  restartApp,
  type UpdateStatus,
} from "./lib/updater";

type Tab = "all" | "favorites" | "recent";
type SortKey = "asset" | "label" | "address" | "memo";
type ColumnKey = SortKey | "actions";

const SORT_COLUMNS: { key: SortKey; label: string }[] = [
  { key: "asset", label: "Asset" },
  { key: "label", label: "Label" },
  { key: "address", label: "Address" },
  { key: "memo", label: "Memo / Tag" },
];

const TABS: {
  key: Tab;
  label: string;
  short: string;
  icon: "wallet" | "star" | "clock";
}[] = [
  { key: "all", label: "All addresses", short: "All", icon: "wallet" },
  { key: "favorites", label: "Favorites", short: "Favorites", icon: "star" },
  { key: "recent", label: "Recent", short: "Recent", icon: "clock" },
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
const debouncedSearch = ref("");
const visibleLimit = ref(250);
let searchTimer: number | undefined;
watch(search, (value) => {
  window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => {
    debouncedSearch.value = value;
  }, 150);
});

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
const sortKey = ref<SortKey>("label");
const sortDirection = ref<"asc" | "desc">("asc");
const columns = ref<Record<ColumnKey, number>>({
  asset: 112,
  label: 194,
  address: 220,
  memo: 140,
  actions: 68,
});
const showAllChains = ref(false);
const showAllTags = ref(false);
const compact = ref(false);
const compactDialogOpen = ref(false);

const win = isTauri ? getCurrentWindow() : null;
const appVersion = __APP_VERSION__;

let copyTimer: number | undefined;
let noticeTimer: number | undefined;
let settingsNoticeTimer: number | undefined;
let clipboardTimer: number | undefined;
let updateTimer: number | undefined;
let saveToken = 0;
let stopThemeWatch: (() => void) | null = null;
let compactQuery: MediaQueryList | null = null;
let shown = false;
let columnResize: { key: ColumnKey; startX: number; startWidth: number } | null = null;
const sidebarResize = ref<{ startX: number; startWidth: number; width: number } | null>(null);

const chains = computed<ChainDef[]>(() => allChains(settings.value.customChains));
const sidebarWidth = computed(() =>
  clampSidebarWidth(sidebarResize.value?.width ?? settings.value.sidebarWidth),
);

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

const searchIndex = computed(() => {
  const index = new Map<string, string>();
  for (const entry of addresses.value) {
    index.set(
      entry.id,
      [entry.label, entry.address, entry.memo, entry.notes, entry.chainName, entry.network, entry.tags.join(" ")]
        .join(" ")
        .toLowerCase(),
    );
  }
  return index;
});

const filtered = computed(() => {
  const query = debouncedSearch.value.trim().toLowerCase();
  const index = searchIndex.value;
  const list = addresses.value.filter((entry) => {
    if (tab.value === "favorites" && !entry.favorite) return false;
    if (tab.value === "recent" && !entry.lastUsedAt) return false;
    if (chainFilter.value !== "all" && entry.chainId !== chainFilter.value) return false;
    if (tagFilter.value !== "all" && !entry.tags.includes(tagFilter.value)) return false;
    if (!query) return true;
    return index.get(entry.id)?.includes(query) ?? false;
  });
  return list;
});

function sortValue(entry: Address, key: SortKey): string {
  const chain = chainFor(entry);
  if (key === "asset") return `${chain.symbol} ${chain.network}`;
  if (key === "label") return entry.label;
  if (key === "address") return entry.address;
  return entry.memo;
}

watch(
  () => [debouncedSearch.value, tab.value, chainFilter.value, tagFilter.value, sortKey.value, sortDirection.value],
  () => {
    visibleLimit.value = 250;
  },
);

const pagedFiltered = computed(() => sortedFiltered.value.slice(0, visibleLimit.value));

const sortedFiltered = computed(() => {
  const direction = sortDirection.value === "asc" ? 1 : -1;
  return [...filtered.value].sort((a, b) => {
    const left = sortValue(a, sortKey.value).toLowerCase();
    const right = sortValue(b, sortKey.value).toLowerCase();
    if (left === right) return a.label.localeCompare(b.label, undefined, { sensitivity: "base" });
    return (
      left.localeCompare(right, undefined, { numeric: true, sensitivity: "base" }) * direction
    );
  });
});

function toggleSort(key: SortKey): void {
  if (sortKey.value === key) {
    sortDirection.value = sortDirection.value === "asc" ? "desc" : "asc";
    return;
  }
  sortKey.value = key;
  sortDirection.value = "asc";
}

function tabCount(key: Tab): number {
  if (key === "all") return addresses.value.length;
  if (key === "favorites") return favorites.value;
  return recentCount.value;
}

const sortedChainFilters = computed(() =>
  [...chainFilters.value].sort(
    (a, b) =>
      b.count - a.count ||
      `${a.chain.name} ${a.chain.network}`.localeCompare(`${b.chain.name} ${b.chain.network}`),
  ),
);

const visibleChainFilters = computed(() => {
  const source = sortedChainFilters.value;
  if (showAllChains.value) return source;
  const visible = source.slice(0, 8);
  if (chainFilter.value !== "all" && !visible.some((item) => item.chain.id === chainFilter.value)) {
    const active = source.find((item) => item.chain.id === chainFilter.value);
    if (active) visible.push(active);
  }
  return visible;
});

const sortedTagFilters = computed(() =>
  [...tagFilters.value].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])),
);

const visibleTagFilters = computed(() => {
  const source = sortedTagFilters.value;
  if (showAllTags.value) return source;
  const visible = source.slice(0, 6);
  if (tagFilter.value !== "all" && !visible.some(([tag]) => tag === tagFilter.value)) {
    const active = source.find(([tag]) => tag === tagFilter.value);
    if (active) visible.push(active);
  }
  return visible;
});

const hiddenTagCount = computed(
  () => sortedTagFilters.value.length - visibleTagFilters.value.length,
);
const tableWidth = computed(() => Object.values(columns.value).reduce((sum, width) => sum + width, 0));

const subtitle = computed(() => {
  if (addresses.value.length === 0) return "Store receive addresses and memos for every chain.";
  return (
    `${addresses.value.length} ${plural(addresses.value.length, "address", "addresses")} across ` +
    `${chainCount.value} ${plural(chainCount.value, "network")} · saved locally`
  );
});

const initialChainId = computed(() => lastChainId.value);

const filteredActive = computed(
  () => chainFilter.value !== "all" || tagFilter.value !== "all" || search.value.trim().length > 0,
);

watch(
  filtered,
  (list) => {
    if (list.length === 0) {
      detailId.value = null;
      return;
    }
    if (!detailId.value || !list.some((entry) => entry.id === detailId.value)) {
      detailId.value = list[0].id;
    }
  },
  { immediate: true },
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

let settingsSaveTimer: number | undefined;

async function updateSettings(patch: Partial<Settings>): Promise<void> {
  const next = { ...settings.value, ...patch };
  settings.value = next;
  void applyAppearance(next);

  const token = ++saveToken;
  savingSettings.value = true;
  // Coalesce rapid changes (zoom wheel, sliders) into one trailing save;
  // the backend serializes writers and api.saveSettings queues calls.
  window.clearTimeout(settingsSaveTimer);
  settingsSaveTimer = window.setTimeout(async () => {
    try {
      const saved = await saveSettings(settings.value);
      if (token === saveToken) {
        settings.value = saved;
        scheduleUpdateChecks();
      }
    } catch {
      if (token === saveToken) {
        setSettingsNotice("Could not save settings. Your changes may not persist.");
        await refreshSettings();
      }
    } finally {
      if (token === saveToken) savingSettings.value = false;
    }
  }, 200);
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
  if (compact.value) compactDialogOpen.value = true;
  void markUsed(address);
}

function openAdd(): void {
  settingsOpen.value = false;
  editing.value = null;
  dialogError.value = null;
  dialogOpen.value = true;
}

function openEdit(address: Address): void {
  detailId.value = null;
  compactDialogOpen.value = false;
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
    compactDialogOpen.value = false;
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

function nudgeColumn(event: KeyboardEvent, key: ColumnKey): void {
  const step = event.key === "ArrowLeft" ? -10 : event.key === "ArrowRight" ? 10 : 0;
  if (!step) return;
  event.preventDefault();
  const minimum = key === "actions" ? 62 : 84;
  columns.value = {
    ...columns.value,
    [key]: Math.max(minimum, columns.value[key] + (event.shiftKey ? step / 5 : step)),
  };
}

function startColumnResize(event: PointerEvent, key: ColumnKey): void {
  if (event.button !== 0) return;
  event.preventDefault();
  event.stopPropagation();
  columnResize = { key, startX: event.clientX, startWidth: columns.value[key] };
  window.addEventListener("pointermove", onColumnResize);
  window.addEventListener("pointerup", stopColumnResize, { once: true });
  window.addEventListener("pointercancel", stopColumnResize, { once: true });
  document.body.style.cursor = "col-resize";
}

function onColumnResize(event: PointerEvent): void {
  if (!columnResize) return;
  const minimum = columnResize.key === "actions" ? 62 : 84;
  const width = Math.max(
    minimum,
    Math.round(columnResize.startWidth + event.clientX - columnResize.startX),
  );
  columns.value = { ...columns.value, [columnResize.key]: width };
}

function stopColumnResize(): void {
  columnResize = null;
  window.removeEventListener("pointermove", onColumnResize);
  window.removeEventListener("pointerup", stopColumnResize);
  window.removeEventListener("pointercancel", stopColumnResize);
  document.body.style.cursor = "";
}

function startSidebarResize(event: PointerEvent): void {
  if (event.button !== 0) return;
  event.preventDefault();
  event.stopPropagation();
  try {
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  } catch {
    /* pointer capture is a nicety; window listeners below still track the drag */
  }
  sidebarResize.value = {
    startX: event.clientX,
    startWidth: sidebarWidth.value,
    width: sidebarWidth.value,
  };
  window.addEventListener("pointermove", onSidebarResize);
  window.addEventListener("pointerup", stopSidebarResize, { once: true });
  window.addEventListener("pointercancel", stopSidebarResize, { once: true });
  document.body.style.cursor = "col-resize";
  document.body.style.userSelect = "none";
}

function onSidebarResize(event: PointerEvent): void {
  if (!sidebarResize.value) return;
  sidebarResize.value = {
    ...sidebarResize.value,
    width: clampSidebarWidth(
      sidebarResize.value.startWidth + event.clientX - sidebarResize.value.startX,
    ),
  };
}

function stopSidebarResize(): void {
  const width = sidebarResize.value?.width;
  window.removeEventListener("pointermove", onSidebarResize);
  window.removeEventListener("pointerup", stopSidebarResize);
  window.removeEventListener("pointercancel", stopSidebarResize);
  document.body.style.cursor = "";
  document.body.style.userSelect = "";
  sidebarResize.value = null;
  if (width !== undefined && width !== settings.value.sidebarWidth) {
    void updateSettings({ sidebarWidth: width });
  }
}

function resetSidebarWidth(): void {
  const width = clampSidebarWidth(DEFAULT_SETTINGS.sidebarWidth);
  if (width !== settings.value.sidebarWidth) void updateSettings({ sidebarWidth: width });
}

function nudgeSidebar(event: KeyboardEvent): void {
  const delta = event.key === "ArrowLeft" ? -10 : event.key === "ArrowRight" ? 10 : 0;
  if (!delta) return;
  event.preventDefault();
  const width = clampSidebarWidth(settings.value.sidebarWidth + delta);
  if (width !== settings.value.sidebarWidth) void updateSettings({ sidebarWidth: width });
}

function onCompactChange(event: MediaQueryListEvent): void {
  compact.value = event.matches;
  if (!event.matches) compactDialogOpen.value = false;
}

/* Storage file ---------------------------------------------------------------------- */

async function refreshDbInfo(): Promise<void> {
  try {
    dbInfo.value = await getDbInfo();
  } catch (error) {
    setNotice(prettyError(error));
  }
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
  const grant = await pickCreateDatabaseGrant();
  if (!grant) return;
  dbBusy.value = true;
  try {
    const info = await createDatabaseGrant(grant);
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
    const info = await openRecentDatabase(path);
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
  const grant = await pickOpenDatabaseGrant();
  if (!grant) return;
  dbBusy.value = true;
  try {
    const info = await openDatabaseGrant(grant);
    await useDatabase(info, `Opened ${info.name}.`);
  } catch (error) {
    setNotice(prettyError(error));
  } finally {
    dbBusy.value = false;
  }
}

async function openRecentDb(path: string): Promise<void> {
  const exists = dbInfo.value?.recent.find((file) => file.path === path)?.exists ?? false;
  if (!exists) {
    setNotice("That file is missing. Use Open file to locate it.");
    return;
  }
  await openDbPath(path);
}

async function saveDbAs(): Promise<void> {
  if (!isTauri) {
    setNotice("Save As is available in the desktop app.");
    return;
  }
  if (!dbInfo.value || dbBusy.value) return;
  const grant = await pickSaveDatabaseGrant();
  if (!grant) return;
  dbBusy.value = true;
  try {
    const info = await saveDatabaseAsGrant(grant);
    dbInfo.value = info;
    setNotice(`Saved as ${info.name}.`);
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
      const saved = await saveTextFileWithDialog(name, content);
      if (!saved) return;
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
      text = await pickAndReadBackup();
      if (!text) return;
    } else {
      text = await pickBrowserFile();
    }
    if (!text) return;

    const parsed = parseBackup(text);
    if (parsed.entries.length === 0 && parsed.fullAddresses.length === 0) {
      setDataNotice("No addresses were found in that file.");
      return;
    }

    const known = new Set(settings.value.customChains.map((chain) => chain.id));
    const additions = parsed.customChains.filter((chain) => !known.has(chain.id));
    if (additions.length > 0) {
      await updateSettings({ customChains: [...settings.value.customChains, ...additions] });
    }

    const mergedCustoms = [...settings.value.customChains, ...additions];
    let result;
    let skippedExtra = 0;
    let previewNote = "";
    if (parsed.mode === "restore") {
      result = await restoreAddresses(parsed.fullAddresses);
    } else {
      // Import preview: classify against the live address book first.
      const classified = classifyEntries(parsed.entries, addresses.value, mergedCustoms);
      skippedExtra = classified.duplicates + classified.invalid.length;
      if (classified.invalid.length > 0) {
        previewNote = ` Invalid: ${classified.invalid[0].label} (${classified.invalid[0].reason})`;
      }
      result = classified.valid.length > 0 ? await importAddresses(classified.valid) : { imported: 0, skipped: 0, problems: [] };
    }
    await reloadAddresses();
    const skipped = result.skipped + parsed.skipped + skippedExtra;
    const problems = [...parsed.problems, ...(result.problems ?? [])];
    setDataNotice(
      `${parsed.mode === "restore" ? "Restored" : "Imported"} ${result.imported} ${plural(result.imported, "address", "addresses")}` +
        (skipped > 0 ? `; skipped ${skipped} duplicate or invalid ${plural(skipped, "entry", "entries")}.` : ".") +
        previewNote +
        (problems.length > 0 ? ` First problem: ${problems[0]}` : ""),
    );
  } catch (error) {
    setDataNotice(prettyError(error));
  }
}

/* Updates -------------------------------------------------------------------------- */

let nextUpdateCheckAt = 0;

function scheduleUpdateChecks(): void {
  window.clearTimeout(updateTimer);
  if (!isTauri || !settings.value.autoUpdate) return;
  nextUpdateCheckAt = Date.now() + Math.max(60, settings.value.updateIntervalSeconds) * 1000;
  const step = (): void => {
    const remaining = nextUpdateCheckAt - Date.now();
    if (remaining > 0) {
      // chunkedDelayMs caps at the JS timer limit (~24.8 days); long
      // intervals (up to 30 days) wake up and re-arm instead of overflowing.
      updateTimer = window.setTimeout(step, chunkedDelayMs(remaining));
      return;
    }
    void (async () => {
      await checkUpdates(false);
      scheduleUpdateChecks();
    })();
  };
  updateTimer = window.setTimeout(step, chunkedDelayMs(nextUpdateCheckAt - Date.now()));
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
    if (compactDialogOpen.value) {
      compactDialogOpen.value = false;
      detailId.value = null;
      return;
    }
    if (settingsOpen.value) {
      closeSettings();
      return;
    }
    if (detailId.value) {
      detailId.value = null;
      return;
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
    if (!settingsOpen.value && !dialogOpen.value) searchInput.value?.focus();
    return;
  }
  if (mod && event.key === ",") {
    event.preventDefault();
    if (dialogOpen.value) return;
    if (settingsOpen.value) closeSettings();
    else openSettings();
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("wheel", onWheel, { passive: false });
  compactQuery = window.matchMedia("(max-width: 1239px)");
  compact.value = compactQuery.matches;
  compactQuery.addEventListener("change", onCompactChange);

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
  compactQuery?.removeEventListener("change", onCompactChange);
  stopColumnResize();
  stopSidebarResize();
  window.clearTimeout(copyTimer);
  window.clearTimeout(noticeTimer);
  window.clearTimeout(settingsNoticeTimer);
  window.clearTimeout(clipboardTimer);
  window.clearTimeout(updateTimer);
  stopThemeWatch?.();
});
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden rounded-[14px] border border-line bg-shell text-ink">
    <TitleBar>
      <FileChip
        :info="dbInfo"
        :busy="dbBusy"
        @create="createDbFile"
        @open="openDbFile"
        @save-as="saveDbAs"
        @reveal="revealDbFile"
        @recent="openRecentDb"
      />
      <span class="hidden items-center gap-1.5 text-[0.68rem] text-faint sm:flex">
        <span
          class="h-1.5 w-1.5 rounded-full"
          :class="dbInfo && !dbInfo.exists ? 'bg-danger' : 'bg-positive'"
        />
        {{ dbInfo && !dbInfo.exists ? "File missing" : "Local file" }}
      </span>
    </TitleBar>

    <div class="flex min-h-0 flex-1 overflow-hidden">
      <aside
        class="relative flex shrink-0 flex-col border-r border-line bg-sidebar"
        :style="{ width: `${sidebarWidth}px` }"
      >
        <div class="px-3 pb-2 pt-3">
          <button
            type="button"
            class="flex h-9 w-full items-center justify-center gap-1.5 rounded-xl bg-accent px-3 text-[0.72rem] font-semibold text-accent-ink shadow-sm transition-opacity duration-100 hover:opacity-90"
            @click="openAdd"
          >
            <Icon name="plus" class="h-3 w-3" />
            Add address
          </button>
        </div>

        <nav class="px-2" aria-label="Address views">
          <button
            v-for="item in TABS"
            :key="item.key"
            type="button"
            class="flex h-8 w-full items-center gap-2 rounded-lg px-2.5 text-left text-[0.7rem] font-medium transition-colors duration-100"
            :class="
              !settingsOpen && tab === item.key
                ? 'bg-accent-soft text-ink'
                : 'text-muted hover:bg-hover hover:text-ink'
            "
            @click="tab = item.key; closeSettings()"
          >
            <Icon
              :name="item.icon"
              class="h-3.5 w-3.5 shrink-0"
              :class="!settingsOpen && tab === item.key ? 'text-accent' : 'text-faint'"
            />
            <span class="flex-1 truncate">{{ item.label }}</span>
            <span
              class="tabnum text-[0.68rem]"
              :class="!settingsOpen && tab === item.key ? 'text-accent' : 'text-faint'"
              >{{ tabCount(item.key) }}</span
            >
          </button>
        </nav>

        <div class="mt-4 flex min-h-0 flex-1 flex-col px-2">
          <div class="flex shrink-0 items-center justify-between px-2 pb-1.5">
            <span class="text-[0.64rem] font-bold uppercase tracking-[0.16em] text-faint"
              >Networks</span
            >
            <Icon name="sliders" class="h-3 w-3 text-faint/80" />
          </div>

          <div class="min-h-0 flex-1 overflow-y-auto pb-1">
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-[0.68rem] font-medium transition-colors duration-100"
              :class="
                !settingsOpen && chainFilter === 'all'
                  ? 'bg-accent-soft text-ink'
                  : 'text-muted hover:bg-hover hover:text-ink'
              "
              @click="chainFilter = 'all'; closeSettings()"
            >
              <span class="grid h-5 w-5 shrink-0 place-items-center rounded-full bg-fill text-muted">
                <Icon name="grid" class="h-3 w-3" />
              </span>
              <span class="flex-1 truncate">All chains</span>
              <span class="tabnum text-[0.68rem] text-faint">{{ addresses.length }}</span>
            </button>

            <button
              v-for="item in visibleChainFilters"
              :key="item.chain.id"
              type="button"
              class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition-colors duration-100"
              :class="
                !settingsOpen && chainFilter === item.chain.id
                  ? 'bg-accent-soft text-ink'
                  : 'text-muted hover:bg-hover hover:text-ink'
              "
              :title="`${item.chain.name} · ${item.chain.network}`"
              @click="chainFilter = item.chain.id; closeSettings()"
            >
              <ChainBadge :chain="item.chain" :size="20" />
              <span class="min-w-0 flex-1">
                <span class="block truncate text-[0.68rem] font-medium leading-4">{{
                  item.chain.name
                }}</span>
                <span class="block truncate text-[0.64rem] leading-3 text-faint">{{
                  item.chain.network
                }}</span>
              </span>
              <span class="tabnum text-[0.68rem] text-faint">{{ item.count }}</span>
            </button>

            <button
              v-if="sortedChainFilters.length > 8"
              type="button"
              class="mt-1 flex w-full items-center gap-1 rounded-lg px-2 py-1.5 text-left text-[0.68rem] font-medium text-accent transition-colors duration-100 hover:bg-hover"
              @click="showAllChains = !showAllChains"
            >
              {{
                showAllChains
                  ? "Fewer networks"
                  : `View all ${sortedChainFilters.length} networks`
              }}
              <Icon
                name="chevron-right"
                class="h-3 w-3 transition-transform duration-100"
                :class="showAllChains ? '-rotate-90' : ''"
              />
            </button>
          </div>
        </div>

        <div class="shrink-0 border-t border-line p-3">
          <button
            v-if="updatePill"
            type="button"
            class="mb-2 flex w-full items-center gap-1.5 rounded-lg border border-line bg-panel/55 px-2.5 py-1.5 text-left text-[0.68rem] font-medium text-muted transition-colors duration-100 hover:bg-hover hover:text-ink"
            @click="openSettings"
          >
            <span class="h-1.5 w-1.5 shrink-0 rounded-full bg-positive" />
            <span class="truncate">{{ updatePill }}</span>
          </button>

          <div class="rounded-xl border border-line bg-panel/55 px-3 py-2.5">
            <div class="flex items-center gap-1.5 text-[0.64rem] font-semibold text-ink">
              <Icon name="lock" class="h-3 w-3 text-accent" />
              Private by default
            </div>
            <p class="mt-1 text-[0.66rem] leading-4 text-faint">
              Stored in one local file. No cloud, no telemetry.
            </p>
          </div>

          <div
            class="mt-2.5 flex items-center justify-between gap-2 whitespace-nowrap"
          >
            <button
              type="button"
              class="flex h-7 items-center gap-1.5 rounded-lg px-1.5 text-[0.64rem] font-medium transition-colors duration-100"
              :class="
                settingsOpen
                  ? 'bg-accent-soft text-ink'
                  : 'text-muted hover:bg-hover hover:text-ink'
              "
              title="Settings (Ctrl + ,)"
              @click="openSettings"
            >
              <Icon name="settings" class="h-3.5 w-3.5" />
              Settings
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
          <div class="mt-2 flex items-center justify-between gap-2 text-[0.66rem] text-faint">
            <span>Krypto v{{ appVersion }}</span>
            <span>SQLite</span>
          </div>
        </div>
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize sidebar"
          title="Drag to resize sidebar · Double-click to reset"
          :aria-valuenow="sidebarWidth"
          :aria-valuemin="MIN_SIDEBAR_WIDTH"
          :aria-valuemax="MAX_SIDEBAR_WIDTH"
          tabindex="0"
          class="group absolute -right-[7px] top-0 z-20 flex h-full w-[15px] cursor-col-resize touch-none items-center justify-center outline-none transition-colors duration-100 hover:bg-accent-line focus-visible:bg-accent-line"
          :class="sidebarResize ? 'bg-accent-line' : ''"
          @pointerdown="startSidebarResize"
          @dblclick="resetSidebarWidth"
          @keydown="nudgeSidebar"
        >
          <span
            aria-hidden="true"
            class="h-10 w-[3px] rounded-full bg-faint/60 transition-colors duration-100 group-hover:bg-accent group-focus-visible:bg-accent"
            :class="sidebarResize ? 'bg-accent' : ''"
          />
        </div>
      </aside>

      <section class="flex min-w-0 flex-1 flex-col bg-panel">
        <SettingsPanel
          v-if="settingsOpen"
          class="mx-auto flex min-h-0 w-full max-w-3xl flex-1 flex-col px-6 pb-4 pt-5"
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
          <header class="flex items-start justify-between gap-4 px-6 pb-3 pt-5">
            <div class="min-w-0">
              <p class="text-[0.66rem] font-bold uppercase tracking-[0.18em] text-faint">
                Address book
              </p>
              <div class="mt-1 flex items-center gap-2.5">
                <h1
                  class="display-title text-[2rem] font-semibold leading-none tracking-[-0.025em] text-ink"
                >
                  The Folio
                </h1>
                <span
                  v-if="addresses.length > 0"
                  class="rounded-full bg-fill px-1.5 py-0.5 text-[0.68rem] font-bold tabnum text-muted"
                  >{{ addresses.length }}</span
                >
              </div>
              <p class="mt-1.5 flex items-center gap-1.5 text-[0.66rem] text-faint">
                <Icon name="lock" class="h-3 w-3 shrink-0 text-positive" />
                <span class="truncate">{{ subtitle }}</span>
              </p>
            </div>

            <div class="relative w-[min(20rem,46%)] shrink-0 self-center">
              <Icon
                name="search"
                class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-faint"
              />
              <input
                ref="searchInput"
                v-model="search"
                placeholder="Search labels, addresses, memos…"
                class="field !h-9 selectable !rounded-full pl-8 pr-14 text-[0.72rem]"
                spellcheck="false"
              />
              <kbd
                class="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 rounded border border-line bg-fill/60 px-1 py-0.5 text-[0.64rem] text-faint"
                >Ctrl F</kbd
              >
            </div>
          </header>

          <div class="flex items-center justify-between gap-3 border-b border-line px-6">
            <div class="flex items-center gap-5">
              <button
                v-for="item in TABS"
                :key="item.key"
                type="button"
                class="relative flex h-9 items-center gap-1.5 text-[0.72rem] font-semibold transition-colors duration-100"
                :class="tab === item.key ? 'text-ink' : 'text-faint hover:text-ink'"
                @click="tab = item.key"
              >
                {{ item.short }}
                <span class="tabnum text-[0.68rem] font-normal text-faint">{{
                  tabCount(item.key)
                }}</span>
                <span
                  v-if="tab === item.key"
                  class="absolute inset-x-0 bottom-0 h-[2px] rounded-full bg-accent"
                />
              </button>
            </div>
            <span class="hidden text-[0.68rem] text-faint sm:block">
              {{ filtered.length }} {{ plural(filtered.length, "match", "matches") }}
            </span>
          </div>

          <div
            v-if="tagFilters.length > 0"
            class="flex items-start gap-2 border-b border-line/70 px-6 py-2"
          >
            <span
              class="mt-1 flex shrink-0 items-center gap-1 text-[0.66rem] font-bold uppercase tracking-[0.13em] text-faint"
            >
              <Icon name="tag" class="h-3 w-3" />
              Tags
            </span>
            <div class="flex min-w-0 flex-1 flex-wrap items-center gap-1">
              <button
                type="button"
                class="rounded-full px-2 py-0.5 text-[0.68rem] font-medium transition-colors duration-100"
                :class="
                  tagFilter === 'all'
                    ? 'bg-accent text-accent-ink'
                    : 'bg-fill/70 text-muted hover:bg-hover hover:text-ink'
                "
                @click="tagFilter = 'all'"
              >
                All
              </button>
              <button
                v-for="[tag, count] in visibleTagFilters"
                :key="tag"
                type="button"
                class="rounded-full px-2 py-0.5 text-[0.68rem] font-medium transition-colors duration-100"
                :class="
                  tagFilter === tag
                    ? 'bg-accent-soft text-ink ring-1 ring-accent-line'
                    : 'bg-fill/70 text-muted hover:bg-hover hover:text-ink'
                "
                :title="`${count} ${plural(count, 'address', 'addresses')}`"
                @click="tagFilter = tag"
              >
                {{ tag }}
              </button>
              <button
                v-if="hiddenTagCount > 0"
                type="button"
                class="rounded-full px-2 py-0.5 text-[0.68rem] font-medium text-faint transition-colors duration-100 hover:bg-hover hover:text-ink"
                @click="showAllTags = true"
              >
                +{{ hiddenTagCount }}
              </button>
              <button
                v-else-if="showAllTags && sortedTagFilters.length > 6"
                type="button"
                class="rounded-full px-2 py-0.5 text-[0.68rem] font-medium text-faint transition-colors duration-100 hover:bg-hover hover:text-ink"
                @click="showAllTags = false"
              >
                Less
              </button>
            </div>
          </div>

          <div class="min-h-0 flex-1 overflow-auto">
            <div v-if="loading" class="grid h-full place-items-center">
              <p class="text-[0.72rem] text-faint">Loading your addresses…</p>
            </div>

            <div v-else-if="addresses.length === 0" class="grid h-full place-items-center px-6 py-8">
              <div class="flex max-w-[22rem] flex-col items-center text-center">
                <span
                  class="grid h-16 w-16 place-items-center rounded-2xl border border-line bg-inspector text-muted"
                >
                  <Icon name="wallet" class="h-7 w-7" />
                </span>
                <h2 class="display-title mt-4 text-[1.35rem] font-semibold text-ink">
                  A blank folio
                </h2>
                <p class="mt-1 text-[0.7rem] leading-5 text-faint">
                  Add a receive address for Bitcoin, XRP, Solana, Hedera, XDC, Ethereum, or any of
                  the 40+ built-in chains. Memos and destination tags are stored too.
                </p>
                <div class="mt-3 flex items-center gap-2">
                  <button
                    type="button"
                    class="flex h-8 items-center gap-1.5 rounded-lg bg-accent px-3 text-[0.72rem] font-semibold text-accent-ink transition-opacity duration-100 hover:opacity-90"
                    @click="openAdd"
                  >
                    <Icon name="plus" class="h-3 w-3" />
                    Add your first address
                  </button>
                  <button
                    type="button"
                    class="h-8 rounded-lg border border-line px-3 text-[0.72rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
                    @click="importData"
                  >
                    Import
                  </button>
                </div>
              </div>
            </div>

            <div v-else-if="filtered.length === 0" class="grid h-full place-items-center px-6 py-8">
              <div class="flex max-w-[20rem] flex-col items-center text-center">
                <span
                  class="grid h-12 w-12 place-items-center rounded-2xl border border-line bg-inspector text-muted"
                >
                  <Icon name="search" class="h-5 w-5" />
                </span>
                <h2 class="display-title mt-4 text-[1.2rem] font-semibold text-ink">
                  No addresses match
                </h2>
                <p class="mt-1 text-[0.7rem] leading-5 text-faint">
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

            <table
              v-else
              class="min-w-full table-fixed border-separate border-spacing-0 text-left"
              :style="{ width: `${tableWidth}px` }"
            >
              <colgroup>
                <col :style="{ width: `${columns.asset}px` }" />
                <col :style="{ width: `${columns.label}px` }" />
                <col :style="{ width: `${columns.address}px` }" />
                <col :style="{ width: `${columns.memo}px` }" />
                <col :style="{ width: `${columns.actions}px` }" />
              </colgroup>
              <thead>
                <tr>
                  <th
                    v-for="col in SORT_COLUMNS"
                    :key="col.key"
                    scope="col"
                    class="relative border-b border-line bg-panel/95 px-3 py-2 text-left align-middle font-normal backdrop-blur-sm"
                    :aria-sort="
                      sortKey === col.key
                        ? sortDirection === 'asc'
                          ? 'ascending'
                          : 'descending'
                        : 'none'
                    "
                  >
                    <button
                      type="button"
                      class="flex items-center gap-1 text-[0.64rem] font-bold uppercase tracking-[0.14em] transition-colors duration-100"
                      :class="sortKey === col.key ? 'text-ink' : 'text-faint hover:text-ink'"
                      @click="toggleSort(col.key)"
                    >
                      {{ col.label }}
                      <span
                        v-if="sortKey === col.key"
                        aria-hidden="true"
                        class="text-[0.68rem] font-normal"
                        >{{ sortDirection === "asc" ? "↑" : "↓" }}</span
                      >
                    </button>
                    <span
                      role="separator"
                      tabindex="0"
                      aria-orientation="vertical"
                      :aria-label="`Resize ${col.label} column (arrow keys)`"
                      :aria-valuenow="columns[col.key]"
                      class="absolute right-0 top-1/2 z-10 h-4 w-[7px] -translate-y-1/2 cursor-col-resize rounded-full transition-colors duration-100 hover:bg-accent-line"
                      @pointerdown="startColumnResize($event, col.key)"
                      @keydown="nudgeColumn($event, col.key)"
                      @click.stop
                    />
                  </th>
                  <th
                    scope="col"
                    class="relative border-b border-line bg-panel/95 px-2 py-2 text-right align-middle font-normal backdrop-blur-sm"
                  >
                    <span class="sr-only">Actions</span>
                    <span
                      role="separator"
                      tabindex="0"
                      aria-orientation="vertical"
                      aria-label="Resize Actions column (arrow keys)"
                      :aria-valuenow="columns.actions"
                      class="absolute right-0 top-1/2 z-10 h-4 w-[7px] -translate-y-1/2 cursor-col-resize rounded-full transition-colors duration-100 hover:bg-accent-line"
                      @pointerdown="startColumnResize($event, 'actions')"
                      @keydown="nudgeColumn($event, 'actions')"
                      @click.stop
                    />
                  </th>
                </tr>
              </thead>
              <tbody>
                <AddressRow
                  v-for="entry in pagedFiltered"
                  :key="entry.id"
                  :address="entry"
                  :chain="chainFor(entry)"
                  :copied-field="copiedId === entry.id ? copiedField : null"
                  :selected="detail?.id === entry.id"
                  @open="openDetail"
                  @copy="copyAddress"
                  @favorite="toggleFavorite"
                />
              </tbody>
            </table>
            <div
              v-if="sortedFiltered.length > pagedFiltered.length"
              class="flex items-center justify-center gap-3 border-t border-line px-4 py-3"
            >
              <p class="text-[0.68rem] text-muted" role="status">
                Showing {{ pagedFiltered.length }} of {{ sortedFiltered.length }} addresses
              </p>
              <button
                type="button"
                class="h-8 rounded-lg border border-line px-3 text-[0.72rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
                @click="visibleLimit += 500"
              >
                Show 500 more
              </button>
            </div>
          </div>
        </template>
      </section>

      <AddressInspector
        v-if="!settingsOpen && !compact"
        :address="detail"
        :chain="detailChain"
        :copied-field="detail && copiedId === detail.id ? copiedField : null"
        :file-info="dbInfo"
        @close="detailId = null"
        @edit="openEdit"
        @delete="removeAddress"
        @copy="copyAddress"
        @copy-memo="copyMemo"
        @favorite="toggleFavorite"
      />
    </div>

    <div
      v-if="notice"
      role="status"
      aria-live="polite"
      class="pointer-events-none fixed inset-x-0 bottom-5 z-[80] flex justify-center px-4"
    >
      <div
        class="pointer-events-auto flex max-w-[min(32rem,100%)] items-start gap-2 rounded-2xl border border-line bg-panel px-3.5 py-2.5 shadow-[0_16px_40px_rgba(0,0,0,0.18)]"
      >
        <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-positive" />
        <p class="min-w-0 flex-1 text-[0.68rem] leading-4 text-muted">{{ notice }}</p>
        <button
          type="button"
          aria-label="Dismiss"
          class="grid h-5 w-5 shrink-0 place-items-center rounded-md text-faint transition-colors duration-100 hover:bg-fill hover:text-ink"
          @click="notice = null"
        >
          <Icon name="x" class="h-3 w-3" />
        </button>
      </div>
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
      v-if="compact && compactDialogOpen && !settingsOpen"
      :address="detail"
      :chain="detailChain"
      :copied-field="detail && copiedId === detail.id ? copiedField : null"
      @close="detailId = null; compactDialogOpen = false"
      @edit="openEdit"
      @delete="removeAddress"
      @copy="copyAddress"
      @copy-memo="copyMemo"
      @favorite="toggleFavorite"
    />
  </div>
</template>
