import btc from "@web3icons/core/svgs/tokens/background/BTC.svg.js";
import bch from "@web3icons/core/svgs/tokens/background/BCH.svg.js";
import ltc from "@web3icons/core/svgs/tokens/background/LTC.svg.js";
import doge from "@web3icons/core/svgs/tokens/background/DOGE.svg.js";
import eth from "@web3icons/core/svgs/tokens/background/ETH.svg.js";
import etc from "@web3icons/core/svgs/tokens/background/ETC.svg.js";
import arb from "@web3icons/core/svgs/tokens/background/ARB.svg.js";
import op from "@web3icons/core/svgs/tokens/background/OP.svg.js";
import pol from "@web3icons/core/svgs/tokens/background/POL.svg.js";
import bnb from "@web3icons/core/svgs/tokens/background/BNB.svg.js";
import xdc from "@web3icons/core/svgs/tokens/background/XDC.svg.js";
import xrp from "@web3icons/core/svgs/tokens/background/XRP.svg.js";
import xlm from "@web3icons/core/svgs/tokens/background/XLM.svg.js";
import sol from "@web3icons/core/svgs/tokens/background/SOL.svg.js";
import hbar from "@web3icons/core/svgs/tokens/background/HBAR.svg.js";
import ada from "@web3icons/core/svgs/tokens/background/ADA.svg.js";
import dot from "@web3icons/core/svgs/tokens/background/DOT.svg.js";
import atom from "@web3icons/core/svgs/tokens/background/ATOM.svg.js";
import avax from "@web3icons/core/svgs/tokens/background/AVAX.svg.js";
import trx from "@web3icons/core/svgs/tokens/background/TRX.svg.js";
import ton from "@web3icons/core/svgs/networks/background/ton.svg.js";
import near from "@web3icons/core/svgs/tokens/background/NEAR.svg.js";
import algo from "@web3icons/core/svgs/tokens/background/ALGO.svg.js";
import xtz from "@web3icons/core/svgs/tokens/background/XTZ.svg.js";
import xmr from "@web3icons/core/svgs/tokens/background/XMR.svg.js";
import fil from "@web3icons/core/svgs/tokens/background/FIL.svg.js";
import icp from "@web3icons/core/svgs/tokens/background/ICP.svg.js";
import apt from "@web3icons/core/svgs/tokens/background/APT.svg.js";
import sui from "@web3icons/core/svgs/tokens/background/SUI.svg.js";
import sei from "@web3icons/core/svgs/tokens/background/SEI.svg.js";
import inj from "@web3icons/core/svgs/networks/background/injective.svg.js";
import kas from "@web3icons/core/svgs/tokens/background/KAS.svg.js";
import usdt from "@web3icons/core/svgs/tokens/background/USDT.svg.js";
import usdc from "@web3icons/core/svgs/tokens/background/USDC.svg.js";
import dai from "@web3icons/core/svgs/tokens/background/DAI.svg.js";
import link from "@web3icons/core/svgs/tokens/background/LINK.svg.js";
import uni from "@web3icons/core/svgs/tokens/background/UNI.svg.js";
import aave from "@web3icons/core/svgs/tokens/background/AAVE.svg.js";
import pepe from "@web3icons/core/svgs/tokens/background/PEPE.svg.js";
import shib from "@web3icons/core/svgs/tokens/background/SHIB.svg.js";
import rndr from "@web3icons/core/svgs/tokens/background/RNDR.svg.js";

const LOGOS: Record<string, string> = {
  btc,
  bch,
  ltc,
  doge,
  eth,
  etc,
  arb,
  op,
  pol,
  bsc: bnb,
  "bnb-beacon": bnb,
  xdc,
  xrp,
  xlm,
  sol,
  hbar,
  ada,
  dot,
  atom,
  avax,
  trx,
  ton,
  near,
  algo,
  xtz,
  xmr,
  fil,
  icp,
  apt,
  sui,
  sei,
  inj,
  kas,
  "usdt-trc20": usdt,
  "usdt-erc20": usdt,
  "usdt-bep20": usdt,
  "usdt-sol": usdt,
  "usdc-erc20": usdc,
  "usdc-sol": usdc,
  "usdc-trc20": usdc,
  dai,
  link,
  uni,
  aave,
  pepe,
  shib,
  render: rndr,
};

export function chainLogo(chainId: string | undefined): string | undefined {
  return chainId ? LOGOS[chainId] : undefined;
}

export function svgToDataUri(svg: string): string {
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
