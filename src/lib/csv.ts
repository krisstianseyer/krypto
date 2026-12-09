import type { Address } from "./api";

const HEADERS = [
  "chain_id",
  "chain",
  "network",
  "symbol",
  "label",
  "address",
  "memo",
  "tags",
  "notes",
  "favorite",
  "created_at",
  "updated_at",
  "last_used_at",
  "use_count",
] as const;

function escape(value: string): string {
  return `"${value.replace(/"/g, '""')}"`;
}

export function toCsv(addresses: Address[]): string {
  const lines = [HEADERS.join(",")];
  for (const entry of addresses) {
    const row = [
      entry.chainId,
      entry.chainName,
      entry.network,
      entry.symbol,
      entry.label,
      entry.address,
      entry.memo,
      entry.tags.join("; "),
      entry.notes,
      entry.favorite ? "true" : "false",
      entry.createdAt,
      entry.updatedAt,
      entry.lastUsedAt ?? "",
      String(entry.useCount),
    ];
    lines.push(row.map(escape).join(","));
  }
  return `${lines.join("\r\n")}\r\n`;
}

export function parseCsv(text: string): Record<string, string>[] {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let quoted = false;
  const source = text.replace(/^\uFEFF/, "");

  for (let i = 0; i < source.length; i += 1) {
    const char = source[i];
    if (quoted) {
      if (char === '"') {
        if (source[i + 1] === '"') {
          field += '"';
          i += 1;
        } else {
          quoted = false;
        }
      } else {
        field += char;
      }
      continue;
    }
    if (char === '"') {
      quoted = true;
    } else if (char === ",") {
      row.push(field);
      field = "";
    } else if (char === "\n") {
      row.push(field);
      rows.push(row);
      row = [];
      field = "";
    } else if (char !== "\r") {
      field += char;
    }
  }
  row.push(field);
  if (row.some((value) => value.length > 0)) rows.push(row);
  if (rows.length === 0) return [];

  const header = rows[0].map((value) => value.trim().toLowerCase());
  return rows.slice(1).map((values) => {
    const record: Record<string, string> = {};
    header.forEach((key, index) => {
      record[key] = values[index]?.trim() ?? "";
    });
    return record;
  });
}

export function splitTags(value: string): string[] {
  return value
    .split(/[;|]/)
    .map((tag) => tag.trim())
    .filter(Boolean);
}
