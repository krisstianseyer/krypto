import { describe, expect, it } from "vitest";
import { CHAINS } from "./chains";
import { parseQrPayload, paymentUri, qrContentsNote } from "./qr";

const chain = (id: string) => CHAINS.find((item) => item.id === id)!;

describe("QR payload parsing", () => {
  it("always reports the payload memo (empty when absent) so stale memos clear", () => {
    expect(parseQrPayload("rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh").memo).toBe("");
    expect(parseQrPayload("rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh").memoMissing).toBe(true);
    const parsed = parseQrPayload("ripple:rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh?dt=48291033");
    expect(parsed).toMatchObject({
      address: "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh",
      memo: "48291033",
      chainId: "xrp",
      memoMissing: false,
    });
  });

  it("parses BIP21, Solana Pay, and Stellar payment URIs", () => {
    expect(parseQrPayload("bitcoin:1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2?amount=0.1").chainId).toBe("btc");
    const sol = parseQrPayload("solana:11111111111111111111111111111111?memo=deposit-42&label=Wallet");
    expect(sol).toMatchObject({ address: "11111111111111111111111111111111", memo: "deposit-42", chainId: "sol" });
    const xlm = parseQrPayload(
      "web+stellar:pay?destination=GBRPYHIL2CI3FNQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H&memo=invoice%2088",
    );
    expect(xlm).toMatchObject({ memo: "invoice 88", chainId: "xlm" });
  });

  it("handles malformed percent-encoding without throwing", () => {
    expect(() => parseQrPayload("solana:1111%zz?memo=%E0%A4")).not.toThrow();
    expect(parseQrPayload("ethereum:0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed").address).toBe(
      "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
    );
  });
});

describe("payment URIs", () => {
  it("includes the memo only where the format supports it", () => {
    expect(paymentUri(chain("xrp"), "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh", "48291033")).toBe(
      "ripple:rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh?dt=48291033",
    );
    expect(paymentUri(chain("sol"), "ADDR", "deposit-42")).toBe("solana:ADDR?memo=deposit-42");
    expect(paymentUri(chain("btc"), "ADDR", "")).toBe("bitcoin:ADDR");
    expect(paymentUri(chain("dot"), "ADDR", "memo")).toBeNull();
  });

  it("round-trips generated URIs through the parser", () => {
    const uri = paymentUri(chain("xrp"), "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh", "48291033")!;
    const parsed = parseQrPayload(uri);
    expect(parsed.address).toBe("rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh");
    expect(parsed.memo).toBe("48291033");
    const sol = parseQrPayload(paymentUri(chain("sol"), "ADDR1111", "tag-9")!);
    expect(sol).toMatchObject({ address: "ADDR1111", memo: "tag-9" });
  });

  it("describes address-only QR codes unmistakably", () => {
    expect(qrContentsNote(chain("xrp"), "48291033")).toContain("destination tag");
    expect(qrContentsNote(chain("dot"), "anything")).toContain("only the address");
    expect(qrContentsNote(chain("btc"), "")).toContain("only the address");
  });
});
