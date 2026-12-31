import type { Address, AddressInput } from "./api";
import { parseCsv, splitTags, toCsv } from "./csv";
import {
  chainById,
  identityKey,
  makeCustomChain,
  slugId,
  type CustomChain,
} from "./chains";
import { validateAddress, validateMemo } from "./validate";

export const MAX_BACKUP_ENTRIES = 10_000;
export const MAX_BACKUP_BYTES = 10 * 1024 * 1024;

export interface BackupFile {
  app: "Krypto";
  schema: 1;
  exportedAt: string;
  customChains: CustomChain[];
  addresses: Address[];
}

export function toJson(addresses: Address[], customChains: CustomChain[]): string {
  const backup: BackupFile = {
    app: "Krypto",
    schema: 1,
    exportedAt: new Date().toISOString(),
    customChains,
    addresses,
  };
  return `${JSON.stringify(backup, null, 2)}\n`;
}

function text(value: unknown): string {
  return typeof value === "string" ? value.trim() : "";
}

function truthy(value: unknown): boolean {
  if (typeof value === "boolean") return value;
  const normalized = String(value ?? "").trim().toLowerCase();
  return normalized === "true" || normalized === "1" || normalized === "yes";
}

function tags(value: unknown): string[] {
  if (Array.isArray(value)) return value.map((item) => String(item).trim()).filter(Boolean);
  return splitTags(String(value ?? ""));
}

export interface ParsedBackup {
  entries: AddressInput[];
  customChains: CustomChain[];
  skipped: number;
  /** Human-readable reasons for skipped entries (capped). */
  problems: string[];
  /**
   * "restore" = a full Krypto JSON backup: restore ids, timestamps, usage
   * counts losslessly. "import" = foreign JSON/CSV: import as new addresses.
   */
  mode: "import" | "restore";
  fullAddresses: Address[];
}

export interface ClassifiedEntry extends AddressInput {
  reason?: string;
}

export interface EntryClassification {
  valid: AddressInput[];
  duplicates: number;
  invalid: { label: string; address: string; reason: string }[];
}

/** Preview classification: valid vs duplicate (by chain identity) vs invalid. */
export function classifyEntries(
  entries: AddressInput[],
  existing: Address[],
  customChains: CustomChain[] = [],
): EntryClassification {
  const seen = new Set(existing.map((entry) => identityKey(entry.chainId, entry.address, entry.memo)));
  const valid: AddressInput[] = [];
  const invalid: EntryClassification["invalid"] = [];
  let duplicates = 0;
  for (const entry of entries) {
    const chain = chainById(entry.chainId, customChains);
    const addressCheck = validateAddress(chain, entry.address);
    if (!addressCheck.ok) {
      invalid.push({ label: entry.label, address: entry.address, reason: addressCheck.message ?? "Invalid address." });
      continue;
    }
    const memoCheck = validateMemo(chain, entry.memo);
    if (!memoCheck.ok) {
      invalid.push({ label: entry.label, address: entry.address, reason: memoCheck.message ?? "Invalid memo." });
      continue;
    }
    const key = identityKey(entry.chainId, entry.address, entry.memo);
    if (seen.has(key)) {
      duplicates += 1;
      continue;
    }
    seen.add(key);
    valid.push(entry);
  }
  return { valid, duplicates, invalid };
}

function parseFullAddress(raw: Record<string, unknown>, custom: CustomChain[]): Address | null {
  const input = makeInput(raw, custom);
  if (!input) return null;
  const id = text(raw.id);
  const createdAt = text(raw.createdAt ?? raw.created_at);
  const updatedAt = text(raw.updatedAt ?? raw.updated_at);
  const lastUsed = text(raw.lastUsedAt ?? raw.last_used_at);
  const useCount = Number(raw.useCount ?? raw.use_count ?? 0);
  return {
    id: id || crypto.randomUUID(),
    label: input.label,
    address: input.address,
    chainId: input.chainId,
    chainName: input.chainName,
    symbol: input.symbol,
    network: input.network,
    memo: input.memo,
    notes: input.notes,
    tags: input.tags,
    favorite: input.favorite,
    createdAt: createdAt && !Number.isNaN(Date.parse(createdAt)) ? createdAt : new Date().toISOString(),
    updatedAt: updatedAt && !Number.isNaN(Date.parse(updatedAt)) ? updatedAt : createdAt || new Date().toISOString(),
    lastUsedAt: lastUsed && !Number.isNaN(Date.parse(lastUsed)) ? lastUsed : null,
    useCount: Number.isFinite(useCount) && useCount > 0 ? Math.floor(useCount) : 0,
  };
}

function makeInput(
  raw: Record<string, unknown>,
  custom: CustomChain[],
): AddressInput | null {
  const address = text(raw.address ?? raw.wallet ?? raw.value);
  if (!address) return null;

  let chainId = text(raw.chainId ?? raw.chain_id ?? raw.chainID);
  let chainName = text(raw.chainName ?? raw.chain_name ?? raw.chain);
  let network = text(raw.network ?? raw.net ?? "");
  let symbol = text(raw.symbol ?? raw.ticker ?? "");
  const memo = text(raw.memo ?? raw.tag ?? raw.destinationTag ?? raw.memo_tag);
  const notes = text(raw.notes ?? raw.note ?? raw.comment);
  const label = text(raw.label ?? raw.name ?? raw.title) || chainName || "Imported address";
  const favorite = truthy(raw.favorite ?? raw.favourite);

  if (!chainId && chainName) {
    const matched = chainById(slugId(chainName), custom);
    chainId = matched?.id ?? `custom-${slugId(chainName)}`;
  }
  if (!chainId) {
    chainId = "custom-imported";
    chainName = chainName || "Custom chain";
  }

  const chain = chainById(chainId, custom);
  if (chain) {
    chainName = chain.name;
    network = chain.network;
    symbol = chain.symbol;
  } else {
    chainName = chainName || chainId.replace(/^custom-/, "").replace(/-/g, " ");
    network = network || chainName;
    symbol = symbol || chainName.slice(0, 4).toUpperCase();
  }

  return {
    id: null,
    label,
    address,
    chainId,
    chainName,
    symbol,
    network,
    memo,
    notes,
    tags: tags(raw.tags),
    favorite,
  };
}

function customFromEntry(entry: AddressInput, existing: CustomChain[]): CustomChain | null {
  if (chainById(entry.chainId, existing)) return null;
  if (entry.chainId.startsWith("custom-imported")) return null;
  return {
    id: entry.chainId,
    name: entry.chainName,
    symbol: entry.symbol,
    network: entry.network,
    memoLabel: "Memo / Tag",
    color: "#6B7280",
  };
}

const MAX_PROBLEMS = 50;

export function parseBackup(textValue: string): ParsedBackup {
  const trimmed = textValue.trim();
  const empty: ParsedBackup = {
    entries: [],
    customChains: [],
    skipped: 0,
    problems: [],
    mode: "import",
    fullAddresses: [],
  };
  if (!trimmed) return empty;
  if (new TextEncoder().encode(trimmed).length > MAX_BACKUP_BYTES) {
    throw new Error("That backup file is larger than 10 MB.");
  }

  const finish = (
    entries: AddressInput[],
    custom: CustomChain[],
    skipped: number,
    problems: string[],
    mode: "import" | "restore",
    fullAddresses: Address[],
  ): ParsedBackup => ({ entries, customChains: custom, skipped, problems, mode, fullAddresses });

  const checked = (entry: AddressInput, custom: CustomChain[]): string | null => {
    const chain = chainById(entry.chainId, custom);
    const addressCheck = validateAddress(chain, entry.address);
    if (!addressCheck.ok) return addressCheck.message ?? "Invalid address.";
    const memoCheck = validateMemo(chain, entry.memo);
    if (!memoCheck.ok) return memoCheck.message ?? "Invalid memo.";
    return null;
  };

  if (trimmed.startsWith("[") || trimmed.startsWith("{")) {
    let parsed: unknown;
    try {
      parsed = JSON.parse(trimmed);
    } catch {
      throw new Error("That file is not valid JSON.");
    }
    const object =
      parsed && !Array.isArray(parsed) && typeof parsed === "object"
        ? (parsed as Record<string, unknown>)
        : null;
    if (object && object.app !== undefined && object.app !== "Krypto") {
      throw new Error("That JSON file is not a Krypto backup.");
    }
    const schema = object?.schema;
    if (typeof schema === "number" && schema > 1) {
      throw new Error(`Unsupported backup schema ${schema}. Update Krypto and try again.`);
    }
    const rawAddresses = Array.isArray(parsed)
      ? parsed
      : Array.isArray(object?.addresses)
        ? (object?.addresses as unknown[])
        : null;
    if (!rawAddresses) throw new Error("No addresses were found in that JSON file.");
    if (rawAddresses.length > MAX_BACKUP_ENTRIES) {
      throw new Error(`That backup has more than ${MAX_BACKUP_ENTRIES.toLocaleString()} entries.`);
    }

    const custom: CustomChain[] = [];
    const rawCustom = object?.customChains;
    if (Array.isArray(rawCustom)) {
      for (const item of rawCustom) {
        if (!item || typeof item !== "object") continue;
        const record = item as Record<string, unknown>;
        const name = text(record.name);
        if (!name) continue;
        const id =
          text(record.id) ||
          makeCustomChain(name, text(record.symbol), text(record.network), "Memo / Tag", custom).id;
        if (chainById(id) && !id.startsWith("custom-")) continue; // never shadow a built-in chain
        if (custom.some((chain) => chain.id === id)) continue;
        custom.push({
          id,
          name,
          symbol: text(record.symbol) || name.slice(0, 4).toUpperCase(),
          network: text(record.network) || name,
          memoLabel: text(record.memoLabel) || "Memo / Tag",
          color: text(record.color) || "#6B7280",
        });
      }
    }

    const isRestore = object?.app === "Krypto";
    const entries: AddressInput[] = [];
    const fullAddresses: Address[] = [];
    const problems: string[] = [];
    let skipped = 0;
    for (const item of rawAddresses) {
      if (!item || typeof item !== "object") {
        skipped += 1;
        continue;
      }
      const record = item as Record<string, unknown>;
      const entry = makeInput(record, custom);
      if (!entry) {
        skipped += 1;
        continue;
      }
      const problem = checked(entry, custom);
      if (problem) {
        skipped += 1;
        if (problems.length < MAX_PROBLEMS) problems.push(`“${entry.label}”: ${problem}`);
        continue;
      }
      const customChain = customFromEntry(entry, custom);
      if (customChain) custom.push(customChain);
      if (isRestore) {
        const full = parseFullAddress(record, custom);
        if (full) fullAddresses.push(full);
        else skipped += 1;
      } else {
        entries.push(entry);
      }
    }
    return finish(entries, custom, skipped, problems, isRestore ? "restore" : "import", fullAddresses);
  }

  const records = parseCsv(textValue);
  if (records.length === 0) throw new Error("No rows were found in that CSV file.");
  if (records.length > MAX_BACKUP_ENTRIES) {
    throw new Error(`That backup has more than ${MAX_BACKUP_ENTRIES.toLocaleString()} rows.`);
  }
  const custom: CustomChain[] = [];
  const entries: AddressInput[] = [];
  const problems: string[] = [];
  let skipped = 0;
  for (const record of records) {
    const entry = makeInput(record, custom);
    if (!entry) {
      skipped += 1;
      continue;
    }
    const problem = checked(entry, custom);
    if (problem) {
      skipped += 1;
      if (problems.length < MAX_PROBLEMS) problems.push(`“${entry.label}”: ${problem}`);
      continue;
    }
    const customChain = customFromEntry(entry, custom);
    if (customChain) custom.push(customChain);
    entries.push(entry);
  }
  return finish(entries, custom, skipped, problems, "import", []);
}

export function exportCsv(addresses: Address[]): string {
  return toCsv(addresses);
}
