# Krypto — session notes

## 2026-12-31 — Full audit remediation (v1.5.0, uncommitted working tree)

Scope: security P0/P1, validation correctness, persistence, WCAG 2.2 AA,
performance, visual polish. Existing data compatible; design-previews/ untouched.

Security/data:
- Save As no longer deletes destination first: VACUUM INTO a temp sibling, verify,
  swap in only after a verified backup copy exists; equivalent source/destination
  (case/symlink/canonical, Unix inode) is a no-op. Active path changes only on success.
- Filesystem access is grant-based: Rust owns native dialogs, returns single-use
  single-operation tokens (read text / write text / open DB / create DB / save-as DB).
  Frontend cannot address arbitrary paths. Recent opens validated against backend list.
  resolve_granted_path re-canonicalizes at use (symlink/TOCTOU guard). Capabilities:
  removed dialog + event permissions (unused by frontend now).
- Backend validation in src-tauri/src/lib.rs (base58check, bech32/bech32m, CashAddr and
  Kaspa 40-bit polymod, XRP, XLM crc16, Algo sha512/256, XTZ, TON crc16, XMR block decode,
  BTC mainnet/testnet/regtest separation). EIP-55/SS58/Blake2b formats are frontend-verified,
  backend shape-checked (documented limitation).
- Identity: new identity_key column (schema v2). Case folded only for case-insensitive
  chains; case preserved for Base58 etc.; memo/tag part of identity for xrp, xlm, atom,
  hbar, sol(+sol tokens), bnb-beacon, xdc. Migration backfills; conflicts kept (no unique
  index until resolved), never deleted. Browser preview uses same identityKey().

Bugs:
- validate.ts: CashAddr checksum (spec vector bitcoincash:qpm2...gdx6a), Kaspa checksum
  (official kaspa-addresses vectors; versions 0/8 = 33-byte, 1 = 34-byte payload),
  mixed-case Bech32 rejected, BTC networks split (new btc-testnet/btc-regtest chains),
  memo byte limits (XLM 28B UTF-8 etc.). Rust mirrors.
- QR scan: memo always replaced (no stale memo), safe URI decode, bitmap.close(),
  10 MB image cap, lazy jsQR. New src/lib/qr.ts (parser + paymentUri round-trip tests).
- Memos preserved verbatim (no ;{} stripping); controls rejected explicitly.
- JSON: Krypto backups restore losslessly (ids/timestamps/use counts; new restore_addresses
  command); foreign JSON/CSV import as new. Schema/app checks, 10k-entry / 10 MB limits,
  problems[] reasons, classifyEntries preview (valid/duplicate/invalid) before import.
- CSV export neutralizes formula prefixes (= + - @ | %, leading ws/control), round-trips
  via parser unescape; JSON remains lossless.
- Settings: Rust state mutex + unique temp files + update_state RMW; frontend debounced
  trailing save + serialized queue; failures surfaced via settings notice.
- Updates: chunked timers (MAX_TIMEOUT_MS) with next-check timestamp; 30-day interval safe.

A11y/perf/visual:
- Dialogs: role/aria-modal/labelledby, focus trap (src/lib/focus.ts), restore focus,
  Escape preserved. Row keyboard no longer hijacks nested buttons. Column resize by
  arrow keys. ChainPicker listbox arrows; FileChip menu arrows + initial focus.
  Live regions on toasts/notices; QR canvases labelled; memo boxes highlighted.
- Small text raised (>=0.64rem), focus ring 2px, reduced-motion media query,
  light-theme muted/faint darkened for contrast.
- Perf: chain lookup caches (WeakMap), cached search index + 150ms debounce,
  table pagination (250 + show-more). Bench 50k: filter 11.1ms -> 5.9ms per pass.
  jsQR/qrcode lazy chunks (main 365.8kB / gzip 122.7kB).

Verification: npm test 39/39, lint clean, build OK; cargo test 9/9, clippy -D warnings
clean; tauri release exe built to temp target (--no-bundle) because a running instance
locks src-tauri/target/release/krypto.exe; npm audit --omit=dev --audit-level=high: 0.
CI (.github/workflows/ci.yml) + dependabot added (advisory checks in CI, not run locally
for cargo-audit). Release script now refuses version-manifest mismatches/stale installers.

Remaining limitations:
- Encryption at rest evaluated and deferred (documented in README): needs key-management/
  recovery design; rely on OS file permissions meanwhile.
- Windows hard-link equivalence not detectable via std (canonical + case handled; Unix inode handled).
- Backend does not verify EIP-55/SS58/Blake2b checksums (frontend does).
- Stored testnet BTC addresses under old "btc" chain fail validation on edit until the
  chain is switched to Bitcoin Testnet/Regtest (records untouched by migration).
- Screen-reader pass not executed in a real SR; semantics implemented and keyboard paths coded.
- Opener capability kept at default scope (scoped-url syntax risk); only hardcoded URLs used.

Version: 1.4.4 -> 1.5.0 (package.json, package-lock, Cargo.toml/lock, tauri.conf.json).
Not committed/pushed/released: audit request did not include release steps; tree left for review.
