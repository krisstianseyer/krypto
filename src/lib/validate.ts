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
}

const ok = (): ValidationResult => ({ ok: true });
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

function segwit(address: string, prefixes: string[]): ValidationResult {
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
  return ok();
}

function base58CheckVersion(address: string, versions: number[]): ValidationResult {
  try {
    const payload = base58check(sha256).decode(address);
    if (payload.length !== 21) return bad("Address payload length is invalid.");
    if (!versions.includes(payload[0])) return bad("Address version byte is not recognized.");
    return ok();
  } catch {
    return bad("Base58 checksum is invalid.");
  }
}

function bech32Address(address: string, prefix: string, expectedLengths: number[]): ValidationResult {
  try {
    const decoded = bech32.decode(address.toLowerCase(), 120);
    if (decoded.prefix !== prefix) return bad(`Address must start with ${prefix}1.`);
    const payload = bech32.fromWords(decoded.words);
    if (!expectedLengths.includes(payload.length)) return bad("Address payload length is invalid.");
    return ok();
  } catch {
    return bad("Bech32 checksum is invalid.");
  }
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
      case "btc": {
        if (/^(bc|tb|bcrt)1/i.test(address)) return segwit(address, ["bc", "tb", "bcrt"]);
        return base58CheckVersion(address, [0x00, 0x05]);
      }
      case "ltc": {
        if (/^ltc1/i.test(address)) return segwit(address, ["ltc"]);
        return base58CheckVersion(address, [0x30, 0x32, 0x05]);
      }
      case "doge":
        return base58CheckVersion(address, [0x1e]);
      case "bch": {
        const legacy = base58CheckVersion(address, [0x00, 0x05]);
        if (legacy.ok) return legacy;
        const plain = address.replace(/^bitcoincash:/i, "");
        if (/^[qp][a-z0-9]{41}$/i.test(plain)) return ok();
        return bad("Enter a Bitcoin Cash legacy or CashAddr address.");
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
        const plain = address.replace(/^kaspa:/i, "");
        return /^[a-z0-9]{40,90}$/i.test(plain) ? ok() : bad("Enter a Kaspa address (kaspa:…).");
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

export function validateMemo(chain: ChainDef | undefined, raw: string): ValidationResult {
  const value = raw.trim();
  if (!value) return ok();
  if (value.length > 200) return bad("Memo is too long (200 characters maximum).");
  if (memoIsNumeric(chain)) {
    if (!/^\d+$/.test(value)) return bad("This memo must be numeric.");
    if (Number(value) > 4294967295) return bad("Memo must fit in an unsigned 32-bit integer.");
  }
  return ok();
}

export function normalizeAddress(raw: string): string {
  return raw.trim();
}

export function truncateMiddle(value: string, head = 12, tail = 10): string {
  if (value.length <= head + tail + 1) return value;
  return `${value.slice(0, head)}…${value.slice(-tail)}`;
}
