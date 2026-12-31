import { describe, expect, it } from "vitest";
import { chunkedDelayMs, MAX_TIMEOUT_MS, serializeSettingsSave } from "./api";
import { identityKey } from "./chains";

describe("chunked update scheduling", () => {
  it("caps delays at the JS timer limit so 30-day intervals cannot overflow", () => {
    const thirtyDaysMs = 30 * 24 * 60 * 60 * 1000;
    expect(thirtyDaysMs).toBeGreaterThan(MAX_TIMEOUT_MS);
    expect(chunkedDelayMs(thirtyDaysMs)).toBe(MAX_TIMEOUT_MS);
    expect(chunkedDelayMs(60_000)).toBe(60_000);
    expect(chunkedDelayMs(-5)).toBe(0);
  });
});

describe("serialized settings saves", () => {
  it("runs saves one at a time in order and survives failures", async () => {
    const order: string[] = [];
    const delay = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
    const first = serializeSettingsSave(async () => {
      await delay(20);
      order.push("first");
      return 1;
    });
    const second = serializeSettingsSave(async () => {
      order.push("second");
      throw new Error("boom");
    });
    const third = serializeSettingsSave(async () => {
      order.push("third");
      return 3;
    });
    await expect(first).resolves.toBe(1);
    await expect(second).rejects.toThrow("boom");
    await expect(third).resolves.toBe(3);
    expect(order).toEqual(["first", "second", "third"]);
  });
});

describe("address identity", () => {
  it("folds case only for case-insensitive chains", () => {
    expect(identityKey("eth", "0xABC", "")).toBe(identityKey("eth", "0xabc", ""));
    expect(identityKey("sol", "AbC", "")).not.toBe(identityKey("sol", "abc", ""));
    expect(identityKey("btc", "BC1QAR0SRRR7XFKVY5L643LYDNW9RE59GTZZWF5MDQ", "")).toBe(
      identityKey("btc", "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq", ""),
    );
  });

  it("keeps destination tags distinct and networks separate", () => {
    expect(identityKey("xrp", "rABC", "111")).not.toBe(identityKey("xrp", "rABC", "222"));
    expect(identityKey("eth", "0xabc", "memo1")).toBe(identityKey("eth", "0xabc", "memo2"));
    expect(identityKey("usdt-erc20", "0xabc", "")).not.toBe(identityKey("eth", "0xabc", ""));
  });
});
