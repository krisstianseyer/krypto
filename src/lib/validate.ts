import { Principal } from "@dfinity/principal";
import {
  base32nopad,
  base58,
  base58check,
  base58xmr,
  base58xrp,
  base64urlnopad,
  bech32,
  bech32m,
} from "@scure/base";
import { blake2b } from "@noble/hashes/blake2.js";
import { sha256, sha512_256 } from "@noble/hashes/sha2.js";
import { keccak_256 } from "@noble/hashes/sha3.js";
import { memoIsNumeric, type AddressFormat, type ChainDef } from "./chains";

export interface ValidationResult {
  ok: boolean;
  message?: string;
  /** True when a checksum was verified; false for basic structural checks (custom chains). */
  verified?: boolean;
}

const ok = (verified = false): ValidationResult => ({ ok: true, verified });
const bad = (message: string): ValidationResult => ({ ok: false, message });

const sha256d = (data: Uint8Array): Uint8Array => sha256(sha256(data));

function bytes(...parts: (Uint8Array | number[])[]): Uint8Array {
  const length = parts.reduce((total, part) => total + part.length, 0);
  const out = new Uint8Array(length);
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.length;
  }
  return out;
}

function equalBytes(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) if (a[i] !== b[i]) return false;
  return true;
}

function hex(data: Uint8Array): string {
  return Array.from(data, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function crc16xmodem(data: Uint8Array): number {
  let crc = 0;
  for (const byte of data) {
    crc ^= byte << 8;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = crc & 0x8000 ? ((crc << 1) ^ 0x1021) & 0xffff : (crc << 1) & 0xffff;
    }
  }
  return crc & 0xffff;
}

function evmBody(address: string): ValidationResult {
  const match = /^(?:0x)?([0-9a-fA-F]{40})$/.exec(address);
  if (!match) return bad("Enter a 40-character hexadecimal EVM address.");
  const body = match[1];
  if (body === body.toLowerCase() || body === body.toUpperCase()) return ok();
  const hash = hex(keccak_256(new TextEncoder().encode(body.toLowerCase())));
  for (let i = 0; i < 40; i += 1) {
    const nibble = parseInt(hash[i], 16);
    const char = body[i];
    const expected = nibble >= 8 ? char.toUpperCase() : char.toLowerCase();
    if (nibble >= 8 && char !== char.toUpperCase()) {
      return bad("EIP-55 checksum is wrong. Recheck the mixed-case characters.");
    }
    if (nibble < 8 && char !== char.toLowerCase()) {
      return bad("EIP-55 checksum is wrong. Recheck the mixed-case characters.");
    }
    if (char !== expected) {
      return bad("EIP-55 checksum is wrong. Recheck the mixed-case characters.");
    }
  }
  return ok();
}

function isMixedCase(value: string): boolean {
  return value !== value.toLowerCase() && value !== value.toUpperCase();
}

function segwit(address: string, prefixes: string[]): ValidationResult {
  if (isMixedCase(address)) return bad("Bech32 addresses must be all lowercase or all uppercase.");
  const lower = address.toLowerCase();
  const prefix = lower.split("1")[0];
  if (!prefixes.includes(prefix)) return bad("Unknown SegWit address prefix.");
  let decoded: { prefix: string; words: number[] } | null = null;
  let variant: "bech32" | "bech32m" = "bech32";
  try {
    decoded = bech32.decode(lower, 90);
  } catch {
    try {
      decoded = bech32m.decode(lower, 90);
      variant = "bech32m";
    } catch {
      return bad("Bech32 checksum is invalid.");
    }
  }
  if (!decoded || decoded.words.length < 2) return bad("SegWit address is too short.");
  const version = decoded.words[0];
  if (version > 16) return bad("SegWit witness version is invalid.");
  const program = bech32.fromWords(decoded.words.slice(1));
  if (program.length < 2 || program.length > 40) return bad("SegWit program length is invalid.");
  if (version === 0 && (program.length !== 20 && program.length !== 32)) {
    return bad("SegWit v0 program must be 20 or 32 bytes.");
  }
  if (version === 0 && variant !== "bech32") return bad("SegWit v0 must use bech32, not bech32m.");
  if (version > 0 && variant !== "bech32m") return bad("SegWit v1+ must use bech32m.");
  return ok(true);
}

const CASHADDR_CHARSET = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const CASHADDR_GEN: bigint[] = [
  0x98f2bc8e61n,
  0x79b76d99e2n,
  0xf33e5fb3c4n,
  0xae2eabe2a8n,
  0x1e4f43e470n,
];

/** 40-bit CashAddr-family polymod (also used by Kaspa). Returns c ^ 1. */
function polymod40(data: number[]): bigint {
  let c = 1n;
  for (const value of data) {
    const c0 = c >> 35n;
    c = ((c & 0x07ffffffffn) << 5n) ^ BigInt(value);
    for (let i = 0; i < 5; i += 1) {
      if (((c0 >> BigInt(i)) & 1n) === 1n) c ^= CASHADDR_GEN[i];
    }
  }
  return c ^ 1n;
}

function cashExpand(hrp: string): number[] {
  const out: number[] = [];
  for (const char of hrp) out.push(char.charCodeAt(0) & 31);
  out.push(0);
  return out;
}

function convertBits(data: number[], from: number, to: number, pad: boolean): number[] | null {
  let acc = 0;
  let bits = 0;
  const out: number[] = [];
  const maxv = (1 << to) - 1;
  for (const value of data) {
    acc = (acc << from) | value;
    bits += from;
    while (bits >= to) {
      bits -= to;
      out.push((acc >> bits) & maxv);
    }
  }
  if (pad) {
    if (bits > 0) out.push((acc << (to - bits)) & maxv);
  } else if (bits >= from || ((acc << (to - bits)) & maxv) !== 0) {
    return null;
  }
  return out;
}

/** Bitcoin Cash CashAddr checksum validation (40-bit polymod, 8-char checksum). */
function cashAddrOk(address: string): boolean {
  const lower = address.toLowerCase();
  const plain = lower.startsWith("bitcoincash:") ? lower.slice("bitcoincash:".length) : lower;
  if (plain.length < 10 || [...plain].some((char) => !CASHADDR_CHARSET.includes(char))) return false;
  const values = [...plain].map((char) => CASHADDR_CHARSET.indexOf(char));
  if (polymod40([...cashExpand("bitcoincash"), ...values]) !== 0n) return false;
  const payload = convertBits(values.slice(0, -8), 5, 8, false);
  if (!payload || payload.length < 9) return false;
  const version = payload[0];
  if (version & 0x80) return false; // reserved bit must be zero
  const hashLength = 20 + 4 * ((version >> 2) & 0x07);
  return payload.length === 1 + hashLength;
}

/**
 * Kaspa address checksum validation (same 40-bit CashAddr polymod over the
 * "kaspa" prefix, 8-char checksum). Payload is version byte + key/script:
 * version 0 (PubKey, 32 bytes) or 8 (ScriptHash, 32 bytes) → 33 bytes total;
 * version 1 (PubKeyECDSA, 33 bytes) → 34 bytes total.
 */
function kaspaOk(address: string): boolean {
  const lower = address.toLowerCase();
  if (!lower.startsWith("kaspa:")) return false;
  const plain = lower.slice("kaspa:".length);
  if ((plain.length !== 61 && plain.length !== 63) || [...plain].some((char) => !CASHADDR_CHARSET.includes(char))) {
    return false;
  }
  const values = [...plain].map((char) => CASHADDR_CHARSET.indexOf(char));
  if (polymod40([...cashExpand("kaspa"), ...values]) !== 0n) return false;
  const payload = convertBits(values.slice(0, -8), 5, 8, false);
  if (!payload) return false;
  if (payload.length === 33) return payload[0] === 0x00 || payload[0] === 0x08;
  if (payload.length === 34) return payload[0] === 0x01;
  return false;
}

function base58CheckVersion(address: string, versions: number[]): ValidationResult {
  try {
    const payload = base58check(sha256).decode(address);
    if (payload.length !== 21) return bad("Address payload length is invalid.");
    if (!versions.includes(payload[0])) return bad("Address version byte is not recognized.");
    return ok(true);
  } catch {
    return bad("Base58 checksum is invalid.");
  }
}

function bech32Address(address: string, prefix: string, expectedLengths: number[]): ValidationResult {
  if (isMixedCase(address)) return bad("Bech32 addresses must be all lowercase or all uppercase.");
  try {
    const decoded = bech32.decode(address.toLowerCase(), 120);
    if (decoded.prefix !== prefix) return bad(`Address must start with ${prefix}1.`);
    const payload = bech32.fromWords(decoded.words);
    if (!expectedLengths.includes(payload.length)) return bad("Address payload length is invalid.");
    return ok(true);
  } catch {
    return bad("Bech32 checksum is invalid.");
  }
}

function btcNetworkOk(chainId: string, address: string): ValidationResult {
  if (isMixedCase(address) && /^[A-Za-z]+1/.test(address)) {
    return bad("Bech32 addresses must be all lowercase or all uppercase.");
  }
  const lower = address.toLowerCase();
  const isSegwit = lower.includes("1") && /^[a-z]+1/.test(lower);
  if (chainId === "btc-testnet") {
    if (/^tb1/.test(lower)) return segwit(address, ["tb"]);
    if (/^bc1|^bcrt1/.test(lower)) return bad("That is a mainnet/regtest address. Choose the matching Bitcoin network.");
    return base58CheckVersion(address, [0x6f, 0xc4]);
  }
  if (chainId === "btc-regtest") {
    if (/^bcrt1/.test(lower)) return segwit(address, ["bcrt"]);
    if (/^bc1|^tb1/.test(lower)) return bad("That is a mainnet/testnet address. Choose the matching Bitcoin network.");
    return base58CheckVersion(address, [0x6f, 0xc4]);
  }
  // Mainnet (default "btc" chain).
  if (/^tb1|^bcrt1/.test(lower)) {
    return bad("That is a testnet/regtest address. Choose Bitcoin Testnet or Regtest to save it.");
  }
  if (isSegwit) return segwit(address, ["bc"]);
  const legacy = base58CheckVersion(address, [0x00, 0x05]);
  if (!legacy.ok) return bad("Enter a mainnet Bitcoin address (starts with 1, 3, or bc1).");
  return legacy;
}

export function validateAddress(chain: ChainDef | undefined, raw: string): ValidationResult {
  const address = raw.trim();
  if (!address) return bad("Enter an address.");
  if (address.length > 200) return bad("Address is too long.");

  const format: AddressFormat = chain?.format ?? "basic";
  try {
    switch (format) {
      case "evm":
        return evmBody(address);
      case "xdc":
        if (/^xdc[0-9a-fA-F]{40}$/.test(address)) return ok();
        if (!/^(?:0x)?[0-9a-fA-F]{40}$/.test(address)) {
          return bad("Enter 40 hex characters, optionally prefixed with 0x or xdc.");
        }
        return ok();
      case "btc":
        return btcNetworkOk(chain?.id ?? "btc", address);
      case "ltc": {
        if (/^ltc1/i.test(address)) return segwit(address, ["ltc"]);
        return base58CheckVersion(address, [0x30, 0x32, 0x05]);
      }
      case "doge":
        return base58CheckVersion(address, [0x1e]);
      case "bch": {
        const legacy = base58CheckVersion(address, [0x00, 0x05]);
        if (legacy.ok) return legacy;
        if (isMixedCase(address.replace(/^bitcoincash:/i, ""))) {
          return bad("CashAddr addresses must be all lowercase or all uppercase.");
        }
        if (!/^(bitcoincash:)?[qp][a-z0-9]{41}$/i.test(address)) {
          return bad("Enter a Bitcoin Cash legacy or CashAddr address.");
        }
        return cashAddrOk(address) ? ok(true) : bad("CashAddr checksum is invalid.");
      }
      case "xrp": {
        if (!/^r[1-9A-HJ-NP-Za-km-z]{24,34}$/.test(address)) {
          return bad("XRP addresses start with r and are 25-35 characters.");
        }
        const payload = base58xrp.decode(address);
        if (payload.length !== 25 || payload[0] !== 0x00) return bad("XRP address payload is invalid.");
        const body = payload.slice(0, 21);
        const check = payload.slice(21);
        if (!equalBytes(sha256d(body).slice(0, 4), check)) {
          return bad("XRP checksum is invalid.");
        }
        return ok();
      }
      case "xlm": {
        if (!/^G[A-Z2-7]{55}$/.test(address)) {
          return bad("Stellar addresses are 56 characters and start with G.");
        }
        const payload = base32nopad.decode(address);
        if (payload.length !== 35 || payload[0] !== 0x30) return bad("Stellar address payload is invalid.");
        const expected = crc16xmodem(payload.slice(0, 33));
        const actual = payload[33] | (payload[34] << 8);
        if (expected !== actual) return bad("Stellar checksum is invalid.");
        return ok();
      }
      case "sol": {
        const payload = base58.decode(address);
        return payload.length === 32 ? ok() : bad("Solana addresses decode to 32 bytes.");
      }
      case "hbar": {
        if (/^0x[0-9a-fA-F]{40}$/.test(address)) return evmBody(address);
        if (/^0\.0\.\d{1,10}$/.test(address)) return ok();
        return bad("Use a Hedera account ID such as 0.0.1234567 or an EVM alias.");
      }
      case "ada": {
        if (!/^(addr|addr_test)1/i.test(address)) {
          return bad("Cardano Shelley addresses start with addr1 or addr_test1.");
        }
        return bech32Address(address, address.toLowerCase().startsWith("addr_test") ? "addr_test" : "addr", [
          29, 30, 57,
        ]);
      }
      case "dot": {
        const payload = base58.decode(address);
        if (payload.length < 35 || payload.length > 36) return bad("SS58 address length is invalid.");
        const body = payload.slice(0, -2);
        const check = payload.slice(-2);
        const hash = blake2b(bytes(new TextEncoder().encode("SS58PRE"), body), { dkLen: 64 });
        return equalBytes(hash.slice(0, 2), check) ? ok() : bad("SS58 checksum is invalid.");
      }
      case "atom":
      case "sei":
      case "inj": {
        const prefix = format === "atom" ? "cosmos" : format;
        return bech32Address(address, prefix, [20, 32]);
      }
      case "avax": {
        const stripped = address.replace(/^[XP]-/i, "");
        if (/^0x[0-9a-fA-F]{40}$/.test(stripped)) return evmBody(stripped);
        if (!/^avax1/i.test(stripped)) return bad("Avalanche C-Chain addresses start with avax1.");
        return bech32Address(stripped, "avax", [20]);
      }
      case "bnb": {
        return bech32Address(address, "bnb", [20]);
      }
      case "trx": {
        const payload = base58check(sha256).decode(address);
        if (payload.length !== 21 || payload[0] !== 0x41) return bad("TRON address payload is invalid.");
        return ok();
      }
      case "ton": {
        const raw = /^(-?\d+):([0-9a-fA-F]{64})$/.exec(address);
        if (raw) return ok();
        if (!/^[A-Za-z0-9_-]{48}$/.test(address)) return bad("TON address must be 48 characters.");
        const packed = base64urlnopad.decode(address);
        if (packed.length !== 36) return bad("TON address payload is invalid.");
        const tag = packed[0] & 0x3f;
        if (tag !== 0x11) return bad("TON address tag is invalid.");
        const expected = crc16xmodem(packed.slice(0, 34));
        const actual = (packed[34] << 8) | packed[35];
        if (expected !== actual) return bad("TON checksum is invalid.");
        return ok();
      }
      case "near": {
        if (/^[0-9a-f]{64}$/.test(address)) return ok();
        if (address.length < 2 || address.length > 64 || address !== address.toLowerCase()) {
          return bad("NEAR account IDs are 2-64 lowercase characters.");
        }
        if (!/^(([a-z\d]+[-_])*[a-z\d]+\.)*([a-z\d]+[-_])*[a-z\d]+$/.test(address)) {
          return bad("NEAR account ID contains invalid characters.");
        }
        return ok();
      }
      case "algo": {
        if (!/^[A-Z2-7]{58}$/.test(address)) return bad("Algorand addresses are 58 base32 characters.");
        const payload = base32nopad.decode(address);
        if (payload.length !== 36) return bad("Algorand address payload is invalid.");
        const check = sha512_256(payload.slice(0, 32)).slice(-4);
        return equalBytes(check, payload.slice(32)) ? ok() : bad("Algorand checksum is invalid.");
      }
      case "xtz": {
        const payload = base58.decode(address);
        if (payload.length !== 27) return bad("Tezos address length is invalid.");
        const prefixes = new Set(["06a19f", "06a1a1", "06a1a4", "025a79"]);
        if (!prefixes.has(hex(payload.slice(0, 3)))) return bad("Tezos address prefix is unknown.");
        const body = payload.slice(0, 23);
        const check = payload.slice(23);
        return equalBytes(sha256d(body).slice(0, 4), check) ? ok() : bad("Tezos checksum is invalid.");
      }
      case "xmr": {
        const payload = base58xmr.decode(address);
        if (![69, 73, 77].includes(payload.length)) return bad("Monero address length is invalid.");
        const check = keccak_256(payload.slice(0, -4)).slice(0, 4);
        return equalBytes(check, payload.slice(-4)) ? ok() : bad("Monero checksum is invalid.");
      }
      case "fil": {
        const match = /^([ft])([13])([a-z0-9]+)$/.exec(address.toLowerCase());
        if (!match) return bad("Filecoin addresses look like f1… or f3….");
        const protocol = Number(match[2]);
        const payload = base32nopad.decode(match[3].toUpperCase());
        const expectedPayload = protocol === 1 ? 20 : 48;
        if (payload.length !== expectedPayload + 4) return bad("Filecoin payload length is invalid.");
        const checksum = blake2b(bytes([protocol], payload.slice(0, expectedPayload)), { dkLen: 64 }).slice(
          0,
          4,
        );
        return equalBytes(checksum, payload.slice(-4)) ? ok() : bad("Filecoin checksum is invalid.");
      }
      case "icp": {
        try {
          Principal.fromText(address);
          return ok();
        } catch {
          return bad("ICP principal text is not valid.");
        }
      }
      case "aptos":
      case "sui": {
        const value = address.replace(/^0x/, "");
        if (!/^[0-9a-fA-F]{1,64}$/.test(value)) return bad("Enter up to 64 hexadecimal characters.");
        if (value.length % 2 !== 0) return bad("Hex address must have an even number of characters.");
        return ok();
      }
      case "kaspa": {
        if (isMixedCase(address.replace(/^kaspa:/i, ""))) {
          return bad("Kaspa addresses must be all lowercase or all uppercase.");
        }
        return kaspaOk(address) ? ok(true) : bad("Enter a valid Kaspa address (kaspa:q… or kaspa:p…).");
      }
      case "basic":
      default: {
        if (address.length < 3) return bad("Address is too short.");
        if (/\s/.test(address)) return bad("Address cannot contain spaces.");
        return ok();
      }
    }
  } catch {
    return bad("Address format is not valid for this chain.");
  }
}

/** Chain-specific memo limits in UTF-8 bytes (where the protocol defines one). */
const MEMO_BYTE_LIMITS: Record<string, number> = {
  xlm: 28,
  hbar: 100,
  atom: 256,
  sol: 512,
  "usdt-sol": 512,
  "usdc-sol": 512,
  render: 512,
  xdc: 128,
};

export function validateMemo(chain: ChainDef | undefined, raw: string): ValidationResult {
  const value = raw.trim();
  if (!value) return ok();
  if (/[\u0000-\u0008\u000b-\u001f\u007f]/.test(value)) {
    return bad("Memo contains unsupported control characters.");
  }
  const byteLimit = chain ? MEMO_BYTE_LIMITS[chain.id] : undefined;
  const byteLength = new TextEncoder().encode(value).length;
  if (byteLimit && byteLength > byteLimit) {
    return bad(`Memo is too long for this chain (${byteLimit} bytes maximum; ${byteLength} given).`);
  }
  if (!byteLimit && value.length > 200) return bad("Memo is too long (200 characters maximum).");
  if (memoIsNumeric(chain)) {
    if (!/^\d+$/.test(value)) return bad("This memo must be numeric.");
    if (Number(value) > 4294967295) return bad("Memo must fit in an unsigned 32-bit integer.");
  }
  return ok();
}

export function normalizeAddress(raw: string): string {
  return raw.trim();
}

export { identityKey } from "./chains";

export function truncateMiddle(value: string, head = 12, tail = 10): string {
  if (value.length <= head + tail + 1) return value;
  return `${value.slice(0, head)}…${value.slice(-tail)}`;
}
