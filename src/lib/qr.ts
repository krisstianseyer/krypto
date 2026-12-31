import type { ChainDef } from "./chains";

export interface ParsedQrPayload {
  address: string;
  memo: string;
  chainId: string | null;
  /** True when the payload carried no memo parameter at all. */
  memoMissing: boolean;
}

const SCHEME_TO_CHAIN: Record<string, string> = {
  bitcoin: "btc",
  litecoin: "ltc",
  dogecoin: "doge",
  ethereum: "eth",
  ripple: "xrp",
  xrp: "xrp",
  solana: "sol",
  stellar: "xlm",
  "web+stellar": "xlm",
  ton: "ton",
  tron: "trx",
  cardano: "ada",
  cosmos: "atom",
  kaspa: "kas",
  bitcoincash: "bch",
  bch: "bch",
  avax: "avax",
  binance: "bnb-beacon",
  bnb: "bsc",
};

function safeDecode(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

/**
 * Parse a scanned QR payload. The returned memo is ALWAYS the payload's memo
 * ("" when absent) so callers replace — never merge with — previous values.
 * Handles BIP21/EIP-681-style `scheme:address?params`, Solana Pay
 * (`solana:<recipient>?memo=…`), Stellar `web+stellar:pay?…`, and raw
 * addresses. Malformed percent-encoding falls back to the raw text.
 */
export function parseQrPayload(raw: string): ParsedQrPayload {
  let value = raw.trim();
  let memoValue = "";
  let memoMissing = true;
  let inferred: string | null = null;

  const scheme = /^([a-z][a-z0-9+.-]*):(.*)$/is.exec(value);
  if (scheme) {
    const name = scheme[1].toLowerCase();
    const rest = scheme[2];
    // Only treat it as a URI scheme when it maps to a known chain, or when
    // the payload looks like `knownprefix:…` for TON raw form (-1:hash is
    // not matched here because it starts with a digit).
    if (name in SCHEME_TO_CHAIN) {
      inferred = SCHEME_TO_CHAIN[name];
      value = rest;
      if (name === "web+stellar" && /^pay(?:\?|$)/i.test(value)) {
        value = value.replace(/^pay\??/i, "?");
        if (!value.startsWith("?")) value = `?${value}`;
      }
      if (name === "ethereum") {
        // EIP-681: ethereum:<address>[/<function>][?params]; also
        // ethereum:pay-<address>@…
        value = value.replace(/^pay-/, "");
        const slash = value.indexOf("/");
        const at = value.indexOf("@");
        const cut = [slash, at].filter((index) => index >= 0);
        if (cut.length > 0) value = value.slice(0, Math.min(...cut));
      }
    }
  }

  const queryIndex = value.indexOf("?");
  const path = queryIndex >= 0 ? value.slice(0, queryIndex) : value;
  const queryString = queryIndex >= 0 ? value.slice(queryIndex + 1) : "";
  if (queryString) {
    const params = new URLSearchParams(queryString);
    const memo =
      params.get("memo") ??
      params.get("dt") ??
      params.get("tag") ??
      params.get("destination_tag") ??
      params.get("message");
    if (memo !== null) {
      memoValue = memo;
      memoMissing = false;
    }
    const destination = params.get("destination") ?? params.get("recipient") ?? params.get("address");
    value = destination ?? path;
  } else {
    value = path;
  }

  return { address: safeDecode(value).trim(), memo: memoValue, chainId: inferred, memoMissing };
}

/**
 * Build a payment URI for a QR code, only for formats we are confident the
 * receiving wallet parses — including the memo where the format supports it.
 * Returns null when only the bare address should be encoded.
 */
export function paymentUri(chain: ChainDef | undefined, address: string, memo: string): string | null {
  const cleanMemo = memo.trim();
  const format = chain?.format;
  switch (format) {
    case "btc":
      return chain?.id === "btc" ? `bitcoin:${address}` : null;
    case "ltc":
      return `litecoin:${address}`;
    case "evm":
      return `ethereum:${address}`;
    case "xrp":
      return cleanMemo ? `ripple:${address}?dt=${encodeURIComponent(cleanMemo)}` : `ripple:${address}`;
    case "sol":
      return cleanMemo
        ? `solana:${address}?memo=${encodeURIComponent(cleanMemo)}`
        : `solana:${address}`;
    case "xlm":
      return cleanMemo
        ? `web+stellar:pay?destination=${encodeURIComponent(address)}&memo=${encodeURIComponent(cleanMemo)}`
        : `web+stellar:pay?destination=${encodeURIComponent(address)}`;
    case "trx":
      return `tron:${address}`;
    case "kaspa":
      return `kaspa:${address}`;
    case "bch":
      return address.toLowerCase().startsWith("bitcoincash:") ? address : `bitcoincash:${address}`;
    default:
      return null;
  }
}

/** Human-readable note about what a generated QR code contains. */
export function qrContentsNote(chain: ChainDef | undefined, memo: string): string {
  const clean = memo.trim();
  if (!clean) return "This QR code contains only the address.";
  const uri = paymentUri(chain, "ADDR", clean) ?? "";
  if (uri.includes("memo=")) return "This QR code includes the memo.";
  if (uri.includes("dt=")) return "This QR code includes the destination tag.";
  return "This QR code contains only the address. Send the memo separately.";
}
