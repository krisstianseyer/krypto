import { describe, expect, it } from "vitest";
import type { Address } from "./api";
import { neutralizeFormula, parseCsv, splitTags, toCsv } from "./csv";
import { classifyEntries, parseBackup, toJson } from "./transfer";
import { makeCustomChain } from "./chains";

const sample: Address = {
  id: "a1",
  label: "My “quoted” address",
  address: "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh",
  chainId: "xrp",
  chainName: "XRP",
  symbol: "XRP",
  network: "XRP Ledger",
  memo: "48291033",
  notes: "line one\nline two, with comma",
  tags: ["exchange", "cold"],
  favorite: true,
  createdAt: "2026-12-09T12:00:00Z",
  updatedAt: "2026-12-09T12:00:00Z",
  lastUsedAt: null,
  useCount: 0,
};

describe("CSV transfer", () => {
  it("round-trips tags, quotes, commas, and newlines", () => {
    const csv = toCsv([sample]);
    const rows = parseCsv(csv);
    expect(rows).toHaveLength(1);
    expect(rows[0].label).toBe(sample.label);
    expect(rows[0].notes).toBe(sample.notes);
    expect(rows[0].tags).toBe("exchange; cold");
    expect(rows[0].favorite).toBe("true");
  });

  it("splits tag lists on semicolons and pipes", () => {
    expect(splitTags("a; b|c")).toEqual(["a", "b", "c"]);
  });

  it("neutralizes spreadsheet formula injection in exported cells", () => {
    const evil: Address = {
      ...sample,
      label: "=HYPERLINK(\"http://evil.example\",\"click\")",
      notes: "  +2+2+cmd|' /C calc'!A0",
      memo: "@SUM(A1:A9)",
    };
    const csv = toCsv([evil]);
    expect(csv).toContain("'=HYPERLINK");
    expect(csv).toContain("'@SUM");
    expect(neutralizeFormula("\t=2+5")).toMatch(/^'\t=/);
    expect(neutralizeFormula("normal text")).toBe("normal text");
    expect(neutralizeFormula("-5")).toBe("'-5");
    // Round-trip through our own parser restores the original text.
    const rows = parseCsv(csv);
    expect(rows[0].memo).toBe(evil.memo);
  });

  it("keeps lossless mode available for data export", () => {
    const csv = toCsv([{ ...sample, memo: "=1+1" }], false);
    expect(csv).toContain("\"=1+1\"");
  });
});

describe("JSON backup", () => {
  it("round-trips addresses and custom chains", () => {
    const custom = makeCustomChain("My Chain", "MYC", "Testnet", "Memo");
    const entry: Address = {
      ...sample,
      id: "a2",
      chainId: custom.id,
      chainName: custom.name,
      symbol: custom.symbol,
      network: custom.network,
      tags: ["custom"],
    };
    const parsed = parseBackup(toJson([entry], [custom]));
    expect(parsed.customChains).toHaveLength(1);
    expect(parsed.mode).toBe("restore");
    expect(parsed.fullAddresses).toHaveLength(1);
    expect(parsed.fullAddresses[0].chainId).toBe(custom.id);
    expect(parsed.fullAddresses[0].address).toBe(entry.address);
    expect(parsed.fullAddresses[0].tags).toEqual(["custom"]);
  });

  it("accepts a plain array of addresses", () => {
    const parsed = parseBackup(JSON.stringify([sample]));
    expect(parsed.entries).toHaveLength(1);
    expect(parsed.entries[0].label).toBe(sample.label);
  });

  it("returns no entries for an empty file", () => {
    const parsed = parseBackup("");
    expect(parsed.entries).toHaveLength(0);
  });

  it("treats a Krypto backup as a lossless restore preserving ids and usage", () => {
    const entry: Address = {
      ...sample,
      useCount: 7,
      lastUsedAt: "2026-12-20T10:00:00Z",
    };
    const parsed = parseBackup(toJson([entry], []));
    expect(parsed.mode).toBe("restore");
    expect(parsed.fullAddresses).toHaveLength(1);
    expect(parsed.fullAddresses[0].id).toBe(entry.id);
    expect(parsed.fullAddresses[0].createdAt).toBe(entry.createdAt);
    expect(parsed.fullAddresses[0].useCount).toBe(7);
    expect(parsed.fullAddresses[0].lastUsedAt).toBe(entry.lastUsedAt);
  });

  it("rejects foreign apps and unsupported schema versions", () => {
    expect(() => parseBackup(JSON.stringify({ app: "Other", addresses: [] }))).toThrow(/not a Krypto backup/);
    expect(() => parseBackup(JSON.stringify({ app: "Krypto", schema: 99, addresses: [] }))).toThrow(
      /Unsupported backup schema/,
    );
  });

  it("reports invalid entries with reasons instead of silently dropping them", () => {
    const parsed = parseBackup(
      JSON.stringify([
        { label: "Bad XRP", address: "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTg", chainId: "xrp" },
        { label: "Good", address: "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh", chainId: "xrp" },
      ]),
    );
    expect(parsed.entries).toHaveLength(1);
    expect(parsed.skipped).toBe(1);
    expect(parsed.problems[0]).toContain("Bad XRP");
  });
});

describe("import classification", () => {
  const input = (address: string, memo = "", chainId = "xrp") => ({
    id: null,
    label: "entry",
    address,
    chainId,
    chainName: "XRP",
    symbol: "XRP",
    network: "XRP Ledger",
    memo,
    notes: "",
    tags: [] as string[],
    favorite: false,
  });

  it("separates valid, duplicate, and invalid entries by chain identity", () => {
    const existing = [{ ...sample }]; // XRP address with memo 48291033
    const result = classifyEntries(
      [
        input(sample.address, "48291033"), // duplicate incl. destination tag
        input(sample.address, "111"), // different tag: distinct record
        input("not-an-xrp-address"),
        input("rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh", "222"),
      ],
      existing,
    );
    expect(result.duplicates).toBe(1);
    expect(result.invalid).toHaveLength(1);
    expect(result.valid).toHaveLength(2);
  });

  it("does not fold case for case-sensitive Solana addresses", () => {
    const sol = input("11111111111111111111111111111111", "", "sol");
    const result = classifyEntries([sol, { ...sol }], []);
    expect(result.duplicates).toBe(1);
    expect(result.valid).toHaveLength(1);
  });
});
