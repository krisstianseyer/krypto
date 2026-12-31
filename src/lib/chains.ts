export type AddressFormat =
  | "evm"
  | "btc"
  | "ltc"
  | "doge"
  | "bch"
  | "xrp"
  | "xlm"
  | "sol"
  | "hbar"
  | "xdc"
  | "ada"
  | "dot"
  | "atom"
  | "avax"
  | "bnb"
  | "trx"
  | "ton"
  | "near"
  | "algo"
  | "xtz"
  | "xmr"
  | "fil"
  | "icp"
  | "aptos"
  | "sui"
  | "sei"
  | "inj"
  | "kaspa"
  | "basic";

export interface ChainDef {
  id: string;
  name: string;
  symbol: string;
  network: string;
  category: string;
  format: AddressFormat;
  memoLabel?: string;
  memoNumeric?: boolean;
  memoHint?: string;
  color: string;
}

export interface CustomChain {
  id: string;
  name: string;
  symbol: string;
  network: string;
  memoLabel: string;
  color: string;
}

export const DEFAULT_CHAIN_ID = "btc";

const memo = (label: string, hint: string, numeric = false) => ({
  memoLabel: label,
  memoNumeric: numeric,
  memoHint: hint,
});

export const CHAINS: ChainDef[] = [
  {
    id: "btc",
    name: "Bitcoin",
    symbol: "BTC",
    network: "Bitcoin",
    category: "Bitcoin & forks",
    format: "btc",
    color: "#F7931A",
  },
  {
    id: "btc-testnet",
    name: "Bitcoin",
    symbol: "BTC",
    network: "Bitcoin Testnet",
    category: "Bitcoin & forks",
    format: "btc",
    color: "#F7931A",
  },
  {
    id: "btc-regtest",
    name: "Bitcoin",
    symbol: "BTC",
    network: "Bitcoin Regtest",
    category: "Bitcoin & forks",
    format: "btc",
    color: "#F7931A",
  },
  {
    id: "bch",
    name: "Bitcoin Cash",
    symbol: "BCH",
    network: "Bitcoin Cash",
    category: "Bitcoin & forks",
    format: "bch",
    color: "#8DC351",
  },
  {
    id: "ltc",
    name: "Litecoin",
    symbol: "LTC",
    network: "Litecoin",
    category: "Bitcoin & forks",
    format: "ltc",
    color: "#345D9D",
  },
  {
    id: "doge",
    name: "Dogecoin",
    symbol: "DOGE",
    network: "Dogecoin",
    category: "Bitcoin & forks",
    format: "doge",
    color: "#C2A633",
  },
  {
    id: "eth",
    name: "Ethereum",
    symbol: "ETH",
    network: "Ethereum",
    category: "EVM networks",
    format: "evm",
    color: "#627EEA",
  },
  {
    id: "etc",
    name: "Ethereum Classic",
    symbol: "ETC",
    network: "Ethereum Classic",
    category: "EVM networks",
    format: "evm",
    color: "#3AB83A",
  },
  {
    id: "arb",
    name: "Arbitrum",
    symbol: "ARB",
    network: "Arbitrum One",
    category: "EVM networks",
    format: "evm",
    color: "#12AAFF",
  },
  {
    id: "op",
    name: "Optimism",
    symbol: "OP",
    network: "OP Mainnet",
    category: "EVM networks",
    format: "evm",
    color: "#FF0420",
  },
  {
    id: "pol",
    name: "Polygon",
    symbol: "POL",
    network: "Polygon PoS",
    category: "EVM networks",
    format: "evm",
    color: "#8247E5",
  },
  {
    id: "bsc",
    name: "BNB",
    symbol: "BNB",
    network: "BNB Smart Chain",
    category: "EVM networks",
    format: "evm",
    color: "#F0B90B",
  },
  {
    id: "xdc",
    name: "XDC Network",
    symbol: "XDC",
    network: "XDC Network",
    category: "EVM networks",
    format: "xdc",
    memoLabel: "Memo",
    memoHint: "Optional memo or tag required by the receiving service.",
    color: "#1C6B48",
  },
  {
    id: "xrp",
    name: "XRP",
    symbol: "XRP",
    network: "XRP Ledger",
    category: "XRP Ledger",
    format: "xrp",
    ...memo(
      "Destination tag",
      "Up to 10 digits. Leave blank when the receiving service does not require a tag.",
      true,
    ),
    color: "#4B5563",
  },
  {
    id: "xlm",
    name: "Stellar",
    symbol: "XLM",
    network: "Stellar",
    category: "Stellar",
    format: "xlm",
    ...memo("Memo", "Exchanges often require a text or numeric memo."),
    color: "#7D00FF",
  },
  {
    id: "sol",
    name: "Solana",
    symbol: "SOL",
    network: "Solana",
    category: "Solana",
    format: "sol",
    ...memo("Memo", "Optional SPL memo used by some services."),
    color: "#0F9D76",
  },
  {
    id: "hbar",
    name: "Hedera",
    symbol: "HBAR",
    network: "Hedera",
    category: "Hedera",
    format: "hbar",
    ...memo("Memo", "Up to 100 characters. Exchanges usually require a memo."),
    color: "#3B3B3B",
  },
  {
    id: "ada",
    name: "Cardano",
    symbol: "ADA",
    network: "Cardano",
    category: "Other networks",
    format: "ada",
    color: "#0033AD",
  },
  {
    id: "dot",
    name: "Polkadot",
    symbol: "DOT",
    network: "Polkadot",
    category: "Other networks",
    format: "dot",
    color: "#E6007A",
  },
  {
    id: "atom",
    name: "Cosmos",
    symbol: "ATOM",
    network: "Cosmos Hub",
    category: "Other networks",
    format: "atom",
    ...memo("Memo", "Required by many exchanges for Cosmos deposits."),
    color: "#2E3148",
  },
  {
    id: "avax",
    name: "Avalanche",
    symbol: "AVAX",
    network: "C-Chain",
    category: "Other networks",
    format: "avax",
    color: "#E84142",
  },
  {
    id: "trx",
    name: "TRON",
    symbol: "TRX",
    network: "TRON",
    category: "Other networks",
    format: "trx",
    memoLabel: "Memo",
    memoHint: "Optional memo or tag required by the receiving service.",
    color: "#FF060A",
  },
  {
    id: "ton",
    name: "Toncoin",
    symbol: "TON",
    network: "TON",
    category: "Other networks",
    format: "ton",
    ...memo("Comment", "Optional comment required by some exchanges."),
    color: "#0098EA",
  },
  {
    id: "near",
    name: "NEAR",
    symbol: "NEAR",
    network: "NEAR Protocol",
    category: "Other networks",
    format: "near",
    color: "#0B8F6A",
  },
  {
    id: "algo",
    name: "Algorand",
    symbol: "ALGO",
    network: "Algorand",
    category: "Other networks",
    format: "algo",
    color: "#1F2937",
  },
  {
    id: "xtz",
    name: "Tezos",
    symbol: "XTZ",
    network: "Tezos",
    category: "Other networks",
    format: "xtz",
    memoLabel: "Memo",
    memoHint: "Optional memo or tag required by the receiving service.",
    color: "#2C7DF7",
  },
  {
    id: "xmr",
    name: "Monero",
    symbol: "XMR",
    network: "Monero",
    category: "Other networks",
    format: "xmr",
    color: "#FF6600",
  },
  {
    id: "fil",
    name: "Filecoin",
    symbol: "FIL",
    network: "Filecoin",
    category: "Other networks",
    format: "fil",
    color: "#0090FF",
  },
  {
    id: "icp",
    name: "Internet Computer",
    symbol: "ICP",
    network: "ICP",
    category: "Other networks",
    format: "icp",
    color: "#29ABE2",
  },
  {
    id: "apt",
    name: "Aptos",
    symbol: "APT",
    network: "Aptos",
    category: "Other networks",
    format: "aptos",
    color: "#111827",
  },
  {
    id: "sui",
    name: "Sui",
    symbol: "SUI",
    network: "Sui",
    category: "Other networks",
    format: "sui",
    color: "#4DA2FF",
  },
  {
    id: "sei",
    name: "Sei",
    symbol: "SEI",
    network: "Sei",
    category: "Other networks",
    format: "sei",
    color: "#9E1F19",
  },
  {
    id: "inj",
    name: "Injective",
    symbol: "INJ",
    network: "Injective",
    category: "Other networks",
    format: "inj",
    color: "#00A3FF",
  },
  {
    id: "kas",
    name: "Kaspa",
    symbol: "KAS",
    network: "Kaspa",
    category: "Other networks",
    format: "kaspa",
    color: "#70C7BA",
  },
  {
    id: "bnb-beacon",
    name: "BNB",
    symbol: "BNB",
    network: "BNB Beacon Chain",
    category: "Other networks",
    format: "bnb",
    ...memo("Memo", "Numeric memo used by the BNB Beacon Chain.", true),
    color: "#F0B90B",
  },
  {
    id: "usdt-trc20",
    name: "USDT",
    symbol: "USDT",
    network: "TRC-20",
    category: "Tokens",
    format: "trx",
    memoLabel: "Memo",
    memoHint: "Optional memo or tag required by the receiving service.",
    color: "#26A17B",
  },
  {
    id: "usdt-erc20",
    name: "USDT",
    symbol: "USDT",
    network: "ERC-20",
    category: "Tokens",
    format: "evm",
    color: "#26A17B",
  },
  {
    id: "usdt-bep20",
    name: "USDT",
    symbol: "USDT",
    network: "BEP-20",
    category: "Tokens",
    format: "evm",
    color: "#26A17B",
  },
  {
    id: "usdt-sol",
    name: "USDT",
    symbol: "USDT",
    network: "Solana",
    category: "Tokens",
    format: "sol",
    memoLabel: "Memo",
    memoHint: "Optional SPL memo used by some services.",
    color: "#26A17B",
  },
  {
    id: "usdc-erc20",
    name: "USDC",
    symbol: "USDC",
    network: "ERC-20",
    category: "Tokens",
    format: "evm",
    color: "#2775CA",
  },
  {
    id: "usdc-sol",
    name: "USDC",
    symbol: "USDC",
    network: "Solana",
    category: "Tokens",
    format: "sol",
    memoLabel: "Memo",
    memoHint: "Optional SPL memo used by some services.",
    color: "#2775CA",
  },
  {
    id: "usdc-trc20",
    name: "USDC",
    symbol: "USDC",
    network: "TRC-20",
    category: "Tokens",
    format: "trx",
    memoLabel: "Memo",
    memoHint: "Optional memo or tag required by the receiving service.",
    color: "#2775CA",
  },
  {
    id: "dai",
    name: "DAI",
    symbol: "DAI",
    network: "Ethereum",
    category: "Tokens",
    format: "evm",
    color: "#F5AC37",
  },
  {
    id: "link",
    name: "Chainlink",
    symbol: "LINK",
    network: "Ethereum",
    category: "Tokens",
    format: "evm",
    color: "#2A5ADA",
  },
  {
    id: "uni",
    name: "Uniswap",
    symbol: "UNI",
    network: "Ethereum",
    category: "Tokens",
    format: "evm",
    color: "#FF007A",
  },
  {
    id: "aave",
    name: "Aave",
    symbol: "AAVE",
    network: "Ethereum",
    category: "Tokens",
    format: "evm",
    color: "#B6509E",
  },
  {
    id: "pepe",
    name: "PEPE",
    symbol: "PEPE",
    network: "Ethereum",
    category: "Tokens",
    format: "evm",
    color: "#3D8130",
  },
  {
    id: "shib",
    name: "SHIB",
    symbol: "SHIB",
    network: "Ethereum",
    category: "Tokens",
    format: "evm",
    color: "#F00500",
  },
  {
    id: "render",
    name: "Render",
    symbol: "RENDER",
    network: "Solana",
    category: "Tokens",
    format: "sol",
    memoLabel: "Memo",
    memoHint: "Optional SPL memo used by some services.",
    color: "#FF4D00",
  },
];

export function chainFromCustom(chain: CustomChain): ChainDef {
  return {
    id: chain.id,
    name: chain.name,
    symbol: chain.symbol || chain.name.slice(0, 4).toUpperCase(),
    network: chain.network || chain.name,
    category: "Custom chains",
    format: "basic",
    memoLabel: chain.memoLabel || "Memo / Tag",
    memoHint: "Stored with this address.",
    color: chain.color || "#6B7280",
  };
}

const BUILTIN_BY_ID = new Map(CHAINS.map((chain) => [chain.id, chain]));
const CUSTOM_MAPS = new WeakMap<CustomChain[], Map<string, ChainDef>>();
const ALL_CHAINS_CACHE = new WeakMap<CustomChain[], ChainDef[]>();

function customChainMap(custom: CustomChain[]): Map<string, ChainDef> {
  let map = CUSTOM_MAPS.get(custom);
  if (!map) {
    map = new Map(custom.map((chain) => [chain.id, chainFromCustom(chain)]));
    CUSTOM_MAPS.set(custom, map);
  }
  return map;
}

export function allChains(custom: CustomChain[] = []): ChainDef[] {
  if (custom.length === 0) return CHAINS;
  let all = ALL_CHAINS_CACHE.get(custom);
  if (!all) {
    all = [...CHAINS, ...customChainMap(custom).values()];
    ALL_CHAINS_CACHE.set(custom, all);
  }
  return all;
}

export function chainById(id: string, custom: CustomChain[] = []): ChainDef | undefined {
  return BUILTIN_BY_ID.get(id) ?? (custom.length > 0 ? customChainMap(custom).get(id) : undefined);
}

export function isBuiltinChainId(id: string): boolean {
  return BUILTIN_BY_ID.has(id);
}

/** Formats whose addresses denote the same account regardless of letter case. */
const CASE_INSENSITIVE_FORMATS = new Set<AddressFormat>([
  "evm",
  "xdc",
  "btc",
  "ltc",
  "ada",
  "atom",
  "sei",
  "inj",
  "avax",
  "bnb",
  "bch",
  "kaspa",
  "aptos",
  "sui",
  "hbar",
]);

export function addressIsCaseInsensitive(chainId: string): boolean {
  const chain = BUILTIN_BY_ID.get(chainId);
  return chain ? CASE_INSENSITIVE_FORMATS.has(chain.format) : false;
}

/**
 * Chains where the memo / destination tag routes the deposit to a specific
 * account, so the same address with a different tag is a different record.
 */
const MEMO_IDENTITY_CHAIN_IDS = new Set([
  "xrp",
  "xlm",
  "atom",
  "hbar",
  "sol",
  "bnb-beacon",
  "xdc",
  "usdt-sol",
  "usdc-sol",
  "render",
]);

export function memoIsPartOfIdentity(chainId: string): boolean {
  return MEMO_IDENTITY_CHAIN_IDS.has(chainId);
}

/**
 * Canonical identity used for duplicate detection. Case is folded only for
 * case-insensitive formats; case-sensitive addresses (Base58, etc.) keep
 * their exact spelling. Browser preview and the desktop backend share this.
 */
export function identityKey(chainId: string, address: string, memo = ""): string {
  const trimmed = address.trim();
  const normalized = addressIsCaseInsensitive(chainId) ? trimmed.toLowerCase() : trimmed;
  const memoPart = memoIsPartOfIdentity(chainId) ? `\n${memo.trim()}` : "";
  return `${chainId}\n${normalized}${memoPart}`;
}

export function chainLabel(chain: ChainDef): string {
  return chain.network && chain.network !== chain.name
    ? `${chain.name} · ${chain.network}`
    : chain.name;
}

export function chainShort(chain: ChainDef): string {
  return chain.symbol || chain.name.slice(0, 3).toUpperCase();
}

export function slugId(value: string): string {
  const slug = value
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return slug || "custom";
}

export function makeCustomChain(
  name: string,
  symbol: string,
  network: string,
  memoLabel: string,
  custom: CustomChain[] = [],
): CustomChain {
  const base = `custom-${slugId(name)}${network ? `-${slugId(network)}` : ""}`;
  let id = base;
  let suffix = 2;
  const taken = new Set(allChains(custom).map((chain) => chain.id));
  while (taken.has(id)) {
    id = `${base}-${suffix}`;
    suffix += 1;
  }
  return {
    id,
    name: name.trim(),
    symbol: symbol.trim().toUpperCase(),
    network: network.trim() || name.trim(),
    memoLabel: memoLabel.trim() || "Memo / Tag",
    color: "#6B7280",
  };
}

export function memoLabelFor(chain: ChainDef | undefined): string {
  return chain?.memoLabel || "Memo / Tag";
}

export function memoHintFor(chain: ChainDef | undefined): string {
  return chain?.memoHint || "Optional. Stored alongside this address.";
}

export function memoIsNumeric(chain: ChainDef | undefined): boolean {
  return Boolean(chain?.memoNumeric);
}
