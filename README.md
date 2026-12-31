# Krypto

A private, local address book for dozens of crypto chains. Krypto stores public receive
addresses, memos and destination tags, labels, tags, favorites, and notes. It never stores private
keys or seed phrases.

Built with Vite, Vue 3, TypeScript, Tailwind CSS 4, and Tauri 2. Addresses live in a local SQLite
database file that you choose and can move, back up, or open on another machine.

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
- Folio workspace with a chain sidebar, a sortable and resizable ledger, and a persistent inspector
  with a scannable QR code and separate copy buttons for address and memo.
- Lossless JSON backup and spreadsheet-friendly CSV import/export, with duplicate skipping.
- Portable `.krypto` storage file: create it anywhere, open an existing one, Save As to a new
  location, and reopen recent files from the title bar.
- Light, dark (warm charcoal), and system modes with four color themes (Folio, Slate, Sage, Rose),
  accent colors, font family and text size, and Ctrl + wheel zoom.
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

- Addresses live in a single SQLite file with the `.krypto` extension. The default is
  `Documents\Krypto\Krypto.krypto`; the file chip in the title bar can create a file anywhere, open
  an existing file, Save As to a new location, and reopen recent files.
- On first launch after upgrading, an existing `%APPDATA%\com.krisstian.krypto\krypto.db` is copied
  into the default file; the old database is left untouched as a backup.
- `state.json` (settings, window state, current file, recent files) stays in
  `%APPDATA%\com.krisstian.krypto`.
- Move or back up the `.krypto` file directly; no export step is required.
- Schema v2 stores a chain-aware identity key per address (case folded only where the chain
  allows it; destination tags/memos included where they route deposits, e.g. XRP, XLM, Atom).
  Legacy conflicts are kept, never silently deleted; the unique index is created only when the
  migrated data has none. Externally opened databases are treated as untrusted (expected schema
  verified; unexpected triggers/views rejected; `trusted_schema` off).
- Save As builds and verifies the replacement beside the destination and only swaps it in after
  a verified backup of any existing destination exists — a failed Save As leaves both files intact.

## Security notes

- File access is backend-authorized: native open/save dialogs run in the Rust backend and hand the
  frontend a single-purpose, single-use grant for the picked path and operation. The webview cannot
  read or write arbitrary filesystem paths. Recent-file opens are checked against the
  backend-owned recent list.
- Imported addresses are validated in both the UI and the Rust backend (checksums where the format
  supports them; custom chains get structural checks). Imports preview valid/duplicate/invalid
  counts, run in one transaction, and never leave partial changes on failure.
- JSON backup is the lossless format: a full Krypto backup restores ids, timestamps, and usage
  counts. CSV export is spreadsheet-safe (formula-injection neutralized for Excel/LibreOffice) and
  is intended for viewing, not archival.
- Bitcoin mainnet, testnet, and regtest are separate chains ("Bitcoin", "Bitcoin Testnet",
  "Bitcoin Regtest") so networks can never be confused.
- Encryption at rest: not currently enabled. The `.krypto` file relies on operating-system file
  permissions. SQLCipher-style encryption was evaluated and deferred: for a local-first app it
  needs a documented key-management and recovery flow (password choice, forgotten-password =
  total loss, backup migration) before it can be offered safely. Treat backup files accordingly.

## Releases

Windows builds are produced with the Tauri NSIS bundler. The updater manifest and signature are
published alongside the installer on GitHub Releases.

## Support

❤️ [Give Back on Ko-fi](https://ko-fi.com/krisstian)

## Credits

Coin and network logos come from [web3icons](https://github.com/0xa3k5/web3icons) (`@web3icons/core`,
MIT).
