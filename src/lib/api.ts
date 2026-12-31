import { invoke } from "@tauri-apps/api/core";
import { identityKey, isBuiltinChainId, type CustomChain } from "./chains";
import type { UpdateStatus } from "./updater";

export interface Address {
  id: string;
  label: string;
  address: string;
  chainId: string;
  chainName: string;
  symbol: string;
  network: string;
  memo: string;
  notes: string;
  tags: string[];
  favorite: boolean;
  createdAt: string;
  updatedAt: string;
  lastUsedAt: string | null;
  useCount: number;
}

export interface AddressInput {
  id?: string | null;
  label: string;
  address: string;
  chainId: string;
  chainName: string;
  symbol: string;
  network: string;
  memo: string;
  notes: string;
  tags: string[];
  favorite: boolean;
}

export interface ImportResult {
  imported: number;
  skipped: number;
  problems?: string[];
}

export interface RecentFile {
  path: string;
  name: string;
  exists: boolean;
}

export interface DbInfo {
  path: string;
  name: string;
  exists: boolean;
  defaultPath: string;
  recent: RecentFile[];
}

export interface WindowState {
  x: number;
  y: number;
  width: number;
  height: number;
  maximized: boolean;
}

export type ThemeMode = "light" | "dark" | "system";
export type ThemePalette = "folio" | "slate" | "sage" | "rose";

export interface Settings {
  autoUpdate: boolean;
  updateIntervalSeconds: number;
  autoStart: boolean;
  minimizeToTray: boolean;
  theme: ThemeMode;
  palette: ThemePalette;
  accent: string;
  fontFamily: string;
  fontScale: number;
  sidebarWidth: number;
  zoom: number;
  clearClipboard: boolean;
  clearClipboardSeconds: number;
  customChains: CustomChain[];
}

export const DEFAULT_SETTINGS: Settings = {
  autoUpdate: true,
  updateIntervalSeconds: 21600,
  autoStart: false,
  minimizeToTray: false,
  theme: "system",
  palette: "folio",
  accent: "",
  fontFamily: "Verdana",
  fontScale: 1,
  sidebarWidth: 220,
  zoom: 1,
  clearClipboard: false,
  clearClipboardSeconds: 30,
  customChains: [],
};

export const MIN_UPDATE_INTERVAL_SECONDS = 15 * 60;
export const MAX_UPDATE_INTERVAL_SECONDS = 30 * 24 * 60 * 60;
export const MIN_CLIPBOARD_SECONDS = 10;
export const MAX_CLIPBOARD_SECONDS = 300;
export const MIN_SIDEBAR_WIDTH = 180;
export const MAX_SIDEBAR_WIDTH = 420;

export function clampSidebarWidth(value: number): number {
  return Math.min(MAX_SIDEBAR_WIDTH, Math.max(MIN_SIDEBAR_WIDTH, Math.round(value || 220)));
}

export const UNIT_OPTIONS = [
  { label: "minutes", seconds: 60 },
  { label: "hours", seconds: 3600 },
  { label: "days", seconds: 86400 },
] as const;

export function splitInterval(totalSeconds: number): { value: number; unit: number } {
  const seconds = Math.max(1, Math.round(totalSeconds));
  for (const unit of [86400, 3600, 60]) {
    if (seconds % unit === 0) return { value: seconds / unit, unit };
  }
  return { value: seconds, unit: 1 };
}

export function unitLabel(unit: number): string {
  return UNIT_OPTIONS.find((option) => option.seconds === unit)?.label ?? "seconds";
}

export function describeInterval(totalSeconds: number): string {
  const { value, unit } = splitInterval(totalSeconds);
  const label = unitLabel(unit);
  return `${value} ${value === 1 ? label.slice(0, -1) : label}`;
}

export const APP_NAME = "Krypto";
export const REPO_URL = "https://github.com/krisstianseyer/krypto";
export const REPO_LABEL = "github.com/krisstianseyer/krypto";
export const KO_FI_URL = "https://ko-fi.com/krisstian";

export const FONT_OPTIONS = [
  "Verdana",
  "Inter",
  "Segoe UI",
  "Tahoma",
  "Trebuchet MS",
  "Georgia",
  "Consolas",
  "Cascadia Mono",
] as const;

export const ACCENT_OPTIONS: { label: string; value: string }[] = [
  { label: "Default", value: "" },
  { label: "Blue", value: "#2f6fed" },
  { label: "Teal", value: "#0d9488" },
  { label: "Green", value: "#15803d" },
  { label: "Violet", value: "#7c3aed" },
  { label: "Rose", value: "#e11d48" },
  { label: "Amber", value: "#b45309" },
];

export const THEME_OPTIONS: {
  value: ThemePalette;
  label: string;
  light: string;
  dark: string;
  accent: string;
}[] = [
  { value: "folio", label: "Folio", light: "#f1ece2", dark: "#22201c", accent: "#0f5e46" },
  { value: "slate", label: "Slate", light: "#eef1f6", dark: "#1d2128", accent: "#2f5d9e" },
  { value: "sage", label: "Sage", light: "#eff2e8", dark: "#1f241e", accent: "#4f6b3a" },
  { value: "rose", label: "Rose", light: "#f5eceb", dark: "#262020", accent: "#a33b56" },
];

export const FONT_SCALE_OPTIONS = [
  { label: "Small", value: 0.9 },
  { label: "Normal", value: 1 },
  { label: "Large", value: 1.12 },
  { label: "X-Large", value: 1.25 },
] as const;

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function listAddresses(): Promise<Address[]> {
  if (isTauri) return invoke<Address[]>("list_addresses");
  return previewAddresses();
}

export async function saveAddress(input: AddressInput): Promise<Address> {
  if (isTauri) return invoke<Address>("save_address", { input });
  return previewSave(input);
}

export async function deleteAddress(id: string): Promise<void> {
  if (isTauri) return invoke("delete_address", { id });
  previewDelete(id);
}

export async function recordUse(id: string): Promise<Address | null> {
  if (isTauri) return invoke<Address | null>("record_use", { id });
  return previewUse(id);
}

export async function importAddresses(entries: AddressInput[]): Promise<ImportResult> {
  if (isTauri) return invoke<ImportResult>("import_addresses", { entries });
  return previewImport(entries);
}

/** Lossless full-backup restore: preserves ids, timestamps, and usage counts. */
export async function restoreAddresses(entries: Address[]): Promise<ImportResult> {
  if (isTauri) return invoke<ImportResult>("restore_addresses", { entries });
  return previewRestore(entries);
}

/** JavaScript timers overflow above 2^31-1 ms (~24.8 days); schedule in chunks. */
export const MAX_TIMEOUT_MS = 2_147_483_647;

export function chunkedDelayMs(totalMs: number): number {
  return Math.min(Math.max(Math.round(totalMs), 0), MAX_TIMEOUT_MS);
}

let settingsSaveChain: Promise<unknown> = Promise.resolve();

export function serializeSettingsSave<T>(operation: () => Promise<T>): Promise<T> {
  const run = settingsSaveChain.then(operation, operation);
  settingsSaveChain = run.then(
    () => undefined,
    () => undefined,
  );
  return run;
}

export async function loadSettings(): Promise<Settings> {
  if (isTauri) {
    const stored = await invoke<Partial<Settings>>("load_settings");
    return normalizeSettings({ ...DEFAULT_SETTINGS, ...stored });
  }
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (raw) return normalizeSettings({ ...DEFAULT_SETTINGS, ...(JSON.parse(raw) as Partial<Settings>) });
  } catch {
    /* fall back to defaults */
  }
  return { ...DEFAULT_SETTINGS };
}

export async function saveSettings(settings: Settings): Promise<Settings> {
  const normalized = normalizeSettings(settings);
  return serializeSettingsSave(async () => {
    if (isTauri) return invoke<Settings>("save_settings", { settings: normalized });
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(normalized));
    return normalized;
  });
}

function normalizeSettings(settings: Settings): Settings {
  return {
    ...settings,
    updateIntervalSeconds: Math.min(
      MAX_UPDATE_INTERVAL_SECONDS,
      Math.max(MIN_UPDATE_INTERVAL_SECONDS, Math.round(settings.updateIntervalSeconds || 21600)),
    ),
    clearClipboardSeconds: Math.min(
      MAX_CLIPBOARD_SECONDS,
      Math.max(MIN_CLIPBOARD_SECONDS, Math.round(settings.clearClipboardSeconds || 30)),
    ),
    fontScale: Math.min(1.25, Math.max(0.9, settings.fontScale || 1)),
    sidebarWidth: clampSidebarWidth(settings.sidebarWidth),
    zoom: Math.min(1.8, Math.max(0.8, settings.zoom || 1)),
    palette: THEME_OPTIONS.some((option) => option.value === settings.palette)
      ? settings.palette
      : "folio",
    customChains: (Array.isArray(settings.customChains) ? settings.customChains : []).filter(
      (chain) => chain && typeof chain.id === "string" && !isBuiltinChainId(chain.id),
    ),
  };
}

export async function getWindowState(): Promise<WindowState | null> {
  if (!isTauri) return null;
  return invoke<WindowState | null>("get_window_state");
}

export async function getDbInfo(): Promise<DbInfo> {
  if (isTauri) return invoke<DbInfo>("get_db_info");
  return {
    path: "Browser preview",
    name: "Preview (localStorage)",
    exists: true,
    defaultPath: "Krypto.krypto",
    recent: [],
  };
}

/*
 * File access model: native dialogs run in the Rust backend, which returns
 * an opaque single-purpose grant token instead of a raw path. The frontend
 * can never ask the backend to read or write an arbitrary path.
 */
export async function pickOpenDatabaseGrant(): Promise<string | null> {
  if (!isTauri) return null;
  return invoke<string | null>("pick_open_database");
}

export async function pickCreateDatabaseGrant(): Promise<string | null> {
  if (!isTauri) return null;
  return invoke<string | null>("pick_create_database");
}

export async function pickSaveDatabaseGrant(): Promise<string | null> {
  if (!isTauri) return null;
  return invoke<string | null>("pick_save_database");
}

export async function openDatabaseGrant(grant: string): Promise<DbInfo> {
  return invoke<DbInfo>("open_database", { grant });
}

export async function openRecentDatabase(path: string): Promise<DbInfo> {
  return invoke<DbInfo>("open_recent_database", { path });
}

export async function createDatabaseGrant(grant: string): Promise<DbInfo> {
  return invoke<DbInfo>("create_database", { grant });
}

export async function saveDatabaseAsGrant(grant: string): Promise<DbInfo> {
  return invoke<DbInfo>("save_database_as", { grant });
}

export async function showDatabaseInFolder(): Promise<void> {
  return invoke("show_database_in_folder");
}

/** Pick a backup file and return its contents (desktop). Null = cancelled. */
export async function pickAndReadBackup(): Promise<string | null> {
  if (!isTauri) return null;
  const grant = await invoke<string | null>("pick_open_backup");
  if (!grant) return null;
  return invoke<string>("read_text_file", { grant });
}

/** Save-dialog + write in one backend-authorized step. False = cancelled. */
export async function saveTextFileWithDialog(defaultName: string, content: string): Promise<boolean> {
  if (!isTauri) return false;
  const grant = await invoke<string | null>("pick_save_backup", { defaultName });
  if (!grant) return false;
  await invoke("write_text_file", { grant, content });
  return true;
}

export async function copyToClipboard(text: string): Promise<boolean> {
  try {
    if (isTauri) {
      const { writeText } = await import("@tauri-apps/plugin-clipboard-manager");
      await writeText(text);
    } else {
      await navigator.clipboard.writeText(text);
    }
    return true;
  } catch {
    return false;
  }
}

export async function readClipboard(): Promise<string | null> {
  try {
    if (isTauri) {
      const { readText } = await import("@tauri-apps/plugin-clipboard-manager");
      return await readText();
    }
    return await navigator.clipboard.readText();
  } catch {
    return null;
  }
}

export async function openExternal(url: string): Promise<void> {
  if (isTauri) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
    return;
  }
  window.open(url, "_blank", "noopener");
}

export async function openRepo(): Promise<void> {
  await openExternal(REPO_URL);
}

export async function openKoFi(): Promise<void> {
  await openExternal(KO_FI_URL);
}



export function relativeTime(iso: string | null): string {
  if (!iso) return "never";
  const then = new Date(iso).getTime();
  if (Number.isNaN(then)) return "never";
  const seconds = Math.max(0, Math.round((Date.now() - then) / 1000));
  if (seconds < 45) return "just now";
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} hr ago`;
  const days = Math.round(hours / 24);
  if (days < 7) return `${days} d ago`;
  return new Date(then).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function fullDate(iso: string | null): string {
  if (!iso) return "—";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "—";
  return date.toLocaleString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function plural(count: number, singular: string, pluralForm = `${singular}s`): string {
  return count === 1 ? singular : pluralForm;
}

export function updateLabel(status: UpdateStatus, version: string, progress: number): string {
  switch (status) {
    case "checking":
      return "Checking for updates…";
    case "current":
      return "You are on the latest version.";
    case "available":
      return `Version ${version} is available.`;
    case "downloading":
      return `Downloading version ${version}… ${progress}%`;
    case "ready":
      return `Version ${version} is downloaded. Restart to apply it.`;
    case "error":
      return "Could not check for updates. Try again later.";
    default:
      return "Krypto checks GitHub Releases for new versions.";
  }
}

/* Browser-only preview storage so the interface can be reviewed without Tauri. */

const ADDRESS_KEY = "krypto:addresses";
const SETTINGS_KEY = "krypto:settings";

function readPreview(): Address[] {
  try {
    const raw = localStorage.getItem(ADDRESS_KEY);
    return raw ? (JSON.parse(raw) as Address[]) : [];
  } catch {
    return [];
  }
}

function writePreview(entries: Address[]): void {
  localStorage.setItem(ADDRESS_KEY, JSON.stringify(entries));
}

function previewAddresses(): Address[] {
  return readPreview();
}

function previewSave(input: AddressInput): Address {
  const entries = readPreview();
  const now = new Date().toISOString();
  const key = identityKey(input.chainId, input.address, input.memo);
  const clash = entries.find(
    (entry) =>
      entry.id !== input.id &&
      identityKey(entry.chainId, entry.address, entry.memo) === key,
  );
  if (clash) throw new Error(`This address is already saved as “${clash.label}”.`);
  if (input.id) {
    const index = entries.findIndex((entry) => entry.id === input.id);
    if (index < 0) throw new Error("Address not found.");
    const next: Address = { ...entries[index], ...input, id: input.id, updatedAt: now };
    entries[index] = next;
    writePreview(entries);
    return next;
  }
  const next: Address = {
    ...input,
    id: crypto.randomUUID(),
    createdAt: now,
    updatedAt: now,
    lastUsedAt: null,
    useCount: 0,
  };
  entries.unshift(next);
  writePreview(entries);
  return next;
}

function previewDelete(id: string): void {
  writePreview(readPreview().filter((entry) => entry.id !== id));
}

function previewUse(id: string): Address | null {
  const entries = readPreview();
  const entry = entries.find((item) => item.id === id);
  if (!entry) return null;
  entry.lastUsedAt = new Date().toISOString();
  entry.useCount += 1;
  writePreview(entries);
  return entry;
}

function previewImport(entries: AddressInput[]): ImportResult {
  const existing = readPreview();
  const keys = new Set(
    existing.map((entry) => identityKey(entry.chainId, entry.address, entry.memo)),
  );
  let imported = 0;
  let skipped = 0;
  for (const entry of entries) {
    const key = identityKey(entry.chainId, entry.address, entry.memo);
    if (keys.has(key)) {
      skipped += 1;
      continue;
    }
    keys.add(key);
    imported += 1;
    existing.unshift({
      ...entry,
      id: crypto.randomUUID(),
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      lastUsedAt: null,
      useCount: 0,
    });
  }
  writePreview(existing);
  return { imported, skipped };
}

function previewRestore(entries: Address[]): ImportResult {
  const existing = readPreview();
  const ids = new Set(existing.map((entry) => entry.id));
  const keys = new Set(
    existing.map((entry) => identityKey(entry.chainId, entry.address, entry.memo)),
  );
  let imported = 0;
  let skipped = 0;
  for (const entry of entries) {
    const key = identityKey(entry.chainId, entry.address, entry.memo);
    if (keys.has(key)) {
      skipped += 1;
      continue;
    }
    keys.add(key);
    const restored: Address = { ...entry, id: ids.has(entry.id) ? crypto.randomUUID() : entry.id };
    ids.add(restored.id);
    imported += 1;
    existing.unshift(restored);
  }
  writePreview(existing);
  return { imported, skipped };
}
