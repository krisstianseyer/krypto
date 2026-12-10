# Krypto

A private, local address book for dozens of crypto chains. Krypto stores public receive
addresses, memos and destination tags, labels, tags, favorites, and notes. It never stores private
keys or seed phrases.

Built with Vite, Vue 3, TypeScript, Tailwind CSS 4, and Tauri 2. Addresses live in a local SQLite
database in the app data folder.

## Features

- 45+ built-in coins, networks, and tokens (BTC, ETH, XRP, XLM, SOL, HBAR, XDC, ADA, DOT, ATOM,
  AVAX, BNB, TRX, TON, NEAR, ALGO, XTZ, XMR, and more), plus custom chains.
- Networks handled explicitly: USDT on TRC-20, ERC-20, BEP-20, and Solana; USDC on ERC-20, TRC-20,
  and Solana; PEPE, SHIB, and other tokens on Ethereum.
- Chain-aware memo, destination tag, and comment fields with per-chain hints and numeric checks.
- Strict address validation with checksums where the chain supports them.
- Circular coin and network logos for every built-in asset, with a color-initial fallback for custom
  chains.
- Unlimited addresses with search, chain filter, tag filter, Favorites, and Recent.
- Add/edit dialog with live validation and QR scanning from an image.
- Address detail view with a scannable QR code and separate copy buttons for address and memo.
- Lossless JSON backup and spreadsheet-friendly CSV import/export, with duplicate skipping.
- Light, dark, and system themes, accent colors, font family and text size, and Ctrl + wheel zoom.
- Optional clipboard clearing after copying.
- Start on sign-in and minimize-to-system-tray settings.
- Signed GitHub Releases auto-update with a configurable check interval.
- No telemetry. Everything stays on the device.

## Development

```powershell
npm install
npm run dev        # browser preview on http://127.0.0.1:41000
npm run tauri dev  # desktop app
```

Validation, typecheck, lint, and build:

```powershell
npm run test
npm run build
npm run lint
npm run tauri build
```

## Data

- `krypto.db` (SQLite) and `state.json` (settings and window state) are stored in the Tauri app
  data folder, normally `%APPDATA%\com.krisstian.krypto`.
- Export a JSON backup from Settings → Data before moving to another machine.

## Releases

Windows builds are produced with the Tauri NSIS bundler. The updater manifest and signature are
published alongside the installer on GitHub Releases.

## Support

❤️ [Give Back on Ko-fi](https://ko-fi.com/krisstian)

## Credits

Coin and network logos come from [web3icons](https://github.com/0xa3k5/web3icons) (`@web3icons/core`,
MIT).
