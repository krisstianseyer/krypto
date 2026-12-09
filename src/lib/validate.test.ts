import { describe, expect, it } from "vitest";
import { CHAINS } from "./chains";
import { validateAddress, validateMemo, truncateMiddle } from "./validate";

const chain = (id: string) => CHAINS.find((item) => item.id === id)!;

describe("address validation", () => {
  it("accepts a bech32 Bitcoin address and rejects a broken checksum", () => {
    expect(validateAddress(chain("btc"), "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq").ok).toBe(true);
    expect(validateAddress(chain("btc"), "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdp").ok).toBe(false);
  });

  it("accepts legacy Bitcoin and Dogecoin addresses", () => {
    expect(validateAddress(chain("btc"), "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2").ok).toBe(true);
    expect(validateAddress(chain("doge"), "DH5yaieqoZN36fDVciNyRueRGvGLR3mr7L").ok).toBe(true);
  });

  it("checks EVM hex length and EIP-55 mixed-case checksums", () => {
    expect(validateAddress(chain("eth"), "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed").ok).toBe(true);
    expect(validateAddress(chain("eth"), "0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed").ok).toBe(true);
    expect(validateAddress(chain("eth"), "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD").ok).toBe(false);
    expect(validateAddress(chain("eth"), "0x123").ok).toBe(false);
  });

  it("validates XRP, Stellar, and Solana addresses", () => {
    expect(validateAddress(chain("xrp"), "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh").ok).toBe(true);
    expect(validateAddress(chain("xrp"), "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTg").ok).toBe(false);
    expect(
      validateAddress(chain("xlm"), "GBRPYHIL2CI3FNQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H").ok,
    ).toBe(true);
    expect(validateAddress(chain("sol"), "11111111111111111111111111111111").ok).toBe(true);
  });

  it("validates Hedera, XDC, TRON, and Tezos", () => {
    expect(validateAddress(chain("hbar"), "0.0.1234567").ok).toBe(true);
    expect(validateAddress(chain("hbar"), "0.0.").ok).toBe(false);
    expect(validateAddress(chain("xdc"), "xdc0000000000000000000000000000000000000000").ok).toBe(true);
    expect(validateAddress(chain("trx"), "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7").ok).toBe(true);
    expect(validateAddress(chain("xtz"), "tz1VSUr8wwNhLAzempoch5d6hLRiTh8Cjcjb").ok).toBe(true);
  });

  it("accepts known TON, NEAR, Algorand, and ICP addresses", () => {
    expect(validateAddress(chain("ton"), "EQCD39VS5jcptHL8vMjEXrzGaRcCVYto7HUn4bpAOg8xqB2N").ok).toBe(true);
    expect(validateAddress(chain("near"), "alice.near").ok).toBe(true);
    expect(
      validateAddress(chain("algo"), "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAY5HFKQ").ok,
    ).toBe(true);
    expect(validateAddress(chain("icp"), "rrkah-fqaaa-aaaaa-aaaaq-cai").ok).toBe(true);
  });

  it("accepts Monero and Polkadot", () => {
    expect(
      validateAddress(
        chain("xmr"),
        "44AFFq5kSiGBoZ4NMDwYtN18obc8AemS33DBLWs3H7otXft3XjrpDtQGv7SqSsaBYBb98uNbr2VBBEt7f2wfn3RVGQBEP3A",
      ).ok,
    ).toBe(true);
    expect(validateAddress(chain("dot"), "15oF4uVJwmo4TdGW7VfQxNLavjCXviqxT9S1MgbjMNHr6Sp5").ok).toBe(true);
  });

  it("uses basic checks for custom chains", () => {
    const custom = {
      id: "custom-demo",
      name: "Demo",
      symbol: "DEMO",
      network: "Demo",
      category: "Custom chains",
      format: "basic" as const,
      color: "#000000",
    };
    expect(validateAddress(custom, "demo-address-123").ok).toBe(true);
    expect(validateAddress(custom, "has space").ok).toBe(false);
  });
});

describe("memo validation", () => {
  it("requires numeric XRP destination tags", () => {
    expect(validateMemo(chain("xrp"), "123456").ok).toBe(true);
    expect(validateMemo(chain("xrp"), "abc").ok).toBe(false);
    expect(validateMemo(chain("xrp"), "").ok).toBe(true);
  });

  it("allows text memos for Stellar and Hedera", () => {
    expect(validateMemo(chain("xlm"), "invoice 88").ok).toBe(true);
    expect(validateMemo(chain("hbar"), "deposit").ok).toBe(true);
  });
});

describe("display helpers", () => {
  it("truncates in the middle", () => {
    expect(truncateMiddle("1234567890abcdefghij", 4, 4)).toBe("1234…ghij");
    expect(truncateMiddle("short", 4, 4)).toBe("short");
  });
});
