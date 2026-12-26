# Krypto — session notes

## 2026-12-25 — Sidebar drag-resize usability fix (v1.4.4)

- User reported sidebar should be adjustable by dragging.
- Finding: drag already existed since v1.4.0 (commit 3a6343b) — Settings slider,
  arrow-key nudge, and a 7px invisible-until-hover handle on the sidebar border.
  Verified working in the 1.4.3 Tauri build via background drag test, but the
  7px hover-only target made it effectively undiscoverable.
- Fix (src/App.vue):
  - Handle widened 7px → 15px, centered on the border (-right-[7px]).
  - Always-visible grip pill (3px wide, faint) centered vertically on the
    border; turns accent on hover/focus/drag; strip highlights while dragging.
  - Pointer capture on the handle so drags keep tracking outside it.
  - `user-select: none` on body during drag (cursor `col-resize` already set).
  - Double-click handle resets width to default 220px.
  - `stopSidebarResize()` now also runs on unmount.
- Width still clamped 180–420px, persisted via existing settings save.
- Verified on v1.4.4 build: drag starting 7px right of the border (outside the
  old handle) widened the sidebar; dragged back to the pre-test width after.
  ⚠️ Test drags write the real settings file — width was restored after each test.
- Version 1.4.3 → 1.4.4 (package.json, package-lock.json, Cargo.toml,
  Cargo.lock, tauri.conf.json). Build+lint+tests pass (16/16).
  Tauri build needs the signing key in env:
  `$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content .keys/krypto.key -Raw)`
  (`TAURI_SIGNING_PRIVATE_KEY_PATH` alone did not work with this CLI version).
- Release artifacts packaged in releases/1.4.4/ via scripts/package-release.ps1.
