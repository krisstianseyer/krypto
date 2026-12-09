import { describe, expect, it } from "vitest";
import type { Address } from "./api";
import { parseCsv, splitTags, toCsv } from "./csv";
import { parseBackup, toJson } from "./transfer";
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
    expect(parsed.entries).toHaveLength(1);
    expect(parsed.entries[0].chainId).toBe(custom.id);
    expect(parsed.entries[0].address).toBe(entry.address);
    expect(parsed.entries[0].tags).toEqual(["custom"]);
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
});
