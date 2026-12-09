import type { Address, AddressInput } from "./api";
import { parseCsv, splitTags, toCsv } from "./csv";
import { chainById, makeCustomChain, slugId, type CustomChain } from "./chains";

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

export function parseBackup(textValue: string): ParsedBackup {
  const trimmed = textValue.trim();
  if (!trimmed) return { entries: [], customChains: [], skipped: 0 };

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
    const rawAddresses = Array.isArray(parsed)
      ? parsed
      : Array.isArray(object?.addresses)
        ? (object?.addresses as unknown[])
        : null;
    if (!rawAddresses) throw new Error("No addresses were found in that JSON file.");

    const custom: CustomChain[] = [];
    const rawCustom = object?.customChains;
    if (Array.isArray(rawCustom)) {
      for (const item of rawCustom) {
        if (!item || typeof item !== "object") continue;
        const record = item as Record<string, unknown>;
        const name = text(record.name);
        if (!name) continue;
        custom.push({
          id: text(record.id) || makeCustomChain(name, text(record.symbol), text(record.network), "Memo / Tag", custom).id,
          name,
          symbol: text(record.symbol) || name.slice(0, 4).toUpperCase(),
          network: text(record.network) || name,
          memoLabel: text(record.memoLabel) || "Memo / Tag",
          color: text(record.color) || "#6B7280",
        });
      }
    }

    const entries: AddressInput[] = [];
    let skipped = 0;
    for (const item of rawAddresses) {
      if (!item || typeof item !== "object") {
        skipped += 1;
        continue;
      }
      const entry = makeInput(item as Record<string, unknown>, custom);
      if (!entry) {
        skipped += 1;
        continue;
      }
      const customChain = customFromEntry(entry, custom);
      if (customChain) custom.push(customChain);
      entries.push(entry);
    }
    return { entries, customChains: custom, skipped };
  }

  const records = parseCsv(textValue);
  if (records.length === 0) throw new Error("No rows were found in that CSV file.");
  const custom: CustomChain[] = [];
  const entries: AddressInput[] = [];
  let skipped = 0;
  for (const record of records) {
    const entry = makeInput(record, custom);
    if (!entry) {
      skipped += 1;
      continue;
    }
    const customChain = customFromEntry(entry, custom);
    if (customChain) custom.push(customChain);
    entries.push(entry);
  }
  return { entries, customChains: custom, skipped };
}

export function exportCsv(addresses: Address[]): string {
  return toCsv(addresses);
}
