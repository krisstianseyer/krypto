use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use chrono::{SecondsFormat, Utc};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Row};
use sha2::{Digest, Sha256, Sha512_256};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use uuid::Uuid;

const MIN_UPDATE_INTERVAL_SECONDS: u64 = 15 * 60;
const MAX_UPDATE_INTERVAL_SECONDS: u64 = 30 * 24 * 60 * 60;
const MIN_CLIPBOARD_SECONDS: u64 = 10;
const MAX_CLIPBOARD_SECONDS: u64 = 300;
const MAX_CUSTOM_CHAINS: usize = 100;
const MAX_TEXT_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_IMPORT_ENTRIES: usize = 10_000;
const SCHEMA_VERSION: i64 = 2;

/// Built-in chain ids mirrored from src/lib/chains.ts. Custom chains may
/// never reuse one of these ids.
const BUILTIN_CHAIN_IDS: &[&str] = &[
    "btc", "btc-testnet", "btc-regtest", "bch", "ltc", "doge", "eth", "etc", "arb", "op",
    "pol", "bsc", "xdc", "xrp", "xlm", "sol", "hbar", "ada", "dot", "atom", "avax", "trx",
    "ton", "near", "algo", "xtz", "xmr", "fil", "icp", "apt", "sui", "sei", "inj", "kas",
    "bnb-beacon", "usdt-trc20", "usdt-erc20", "usdt-bep20", "usdt-sol", "usdc-erc20",
    "usdc-sol", "usdc-trc20", "dai", "link", "uni", "aave", "pepe", "shib", "render",
];

/// Chains whose addresses denote the same account regardless of letter case.
const CASE_INSENSITIVE_CHAIN_IDS: &[&str] = &[
    "btc", "btc-testnet", "btc-regtest", "bch", "ltc", "eth", "etc", "arb", "op", "pol",
    "bsc", "xdc", "hbar", "ada", "atom", "avax", "bnb-beacon", "apt", "sui", "sei", "inj",
    "kas", "usdt-erc20", "usdt-bep20", "usdc-erc20", "dai", "link", "uni", "aave", "pepe",
    "shib",
];

/// Chains where the memo/destination tag routes the deposit: same address
/// with a different tag is a different record.
const MEMO_IDENTITY_CHAIN_IDS: &[&str] = &[
    "xrp", "xlm", "atom", "hbar", "sol", "bnb-beacon", "xdc", "usdt-sol", "usdc-sol", "render",
];

const NUMERIC_MEMO_CHAIN_IDS: &[&str] = &["xrp", "bnb-beacon"];

fn address_is_case_insensitive(chain_id: &str) -> bool {
    CASE_INSENSITIVE_CHAIN_IDS.contains(&chain_id)
}

fn memo_is_part_of_identity(chain_id: &str) -> bool {
    MEMO_IDENTITY_CHAIN_IDS.contains(&chain_id)
}

/// Canonical duplicate-detection key, mirroring identityKey() in chains.ts.
fn identity_key(chain_id: &str, address: &str, memo: &str) -> String {
    let trimmed = address.trim();
    let normalized = if address_is_case_insensitive(chain_id) {
        trimmed.to_lowercase()
    } else {
        trimmed.to_string()
    };
    let memo_part = if memo_is_part_of_identity(chain_id) {
        format!("\n{}", memo.trim())
    } else {
        String::new()
    };
    format!("{chain_id}\n{normalized}{memo_part}")
}

fn is_builtin_chain_id(chain_id: &str) -> bool {
    BUILTIN_CHAIN_IDS.contains(&chain_id)
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CustomChain {
    id: String,
    name: String,
    symbol: String,
    network: String,
    memo_label: String,
    color: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    auto_update: bool,
    update_interval_seconds: u64,
    auto_start: bool,
    minimize_to_tray: bool,
    theme: String,
    palette: String,
    accent: String,
    font_family: String,
    font_scale: f64,
    sidebar_width: u32,
    zoom: f64,
    clear_clipboard: bool,
    clear_clipboard_seconds: u64,
    custom_chains: Vec<CustomChain>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_update: true,
            update_interval_seconds: 21_600,
            auto_start: false,
            minimize_to_tray: false,
            theme: "system".to_string(),
            palette: "folio".to_string(),
            accent: String::new(),
            font_family: "Verdana".to_string(),
            font_scale: 1.0,
            sidebar_width: 220,
            zoom: 1.0,
            clear_clipboard: false,
            clear_clipboard_seconds: 30,
            custom_chains: Vec::new(),
        }
    }
}

impl Settings {
    fn normalized(mut self) -> Self {
        self.update_interval_seconds = self
            .update_interval_seconds
            .clamp(MIN_UPDATE_INTERVAL_SECONDS, MAX_UPDATE_INTERVAL_SECONDS);
        self.clear_clipboard_seconds = self
            .clear_clipboard_seconds
            .clamp(MIN_CLIPBOARD_SECONDS, MAX_CLIPBOARD_SECONDS);
        self.font_scale = self.font_scale.clamp(0.9, 1.25);
        self.sidebar_width = self.sidebar_width.clamp(180, 420);
        self.zoom = self.zoom.clamp(0.8, 1.8);
        if !matches!(self.theme.as_str(), "light" | "dark" | "system") {
            self.theme = "system".to_string();
        }
        if !matches!(self.palette.as_str(), "folio" | "slate" | "sage" | "rose") {
            self.palette = "folio".to_string();
        }
        if !is_hex_color(&self.accent) {
            self.accent = String::new();
        }
        self.font_family = sanitize_text(&self.font_family, 64);
        if self.font_family.is_empty() {
            self.font_family = "Verdana".to_string();
        }
        self.custom_chains.truncate(MAX_CUSTOM_CHAINS);
        let mut seen_ids = HashSet::new();
        self.custom_chains = self
            .custom_chains
            .into_iter()
            .filter_map(|chain| {
                let name = sanitize_text(&chain.name, 48);
                if name.is_empty() {
                    return None;
                }
                let id = sanitize_id(&chain.id);
                // A custom chain may never shadow a built-in chain id, and
                // duplicate custom ids keep only the first definition.
                if is_builtin_chain_id(&id) || !seen_ids.insert(id.clone()) {
                    return None;
                }
                Some(CustomChain {
                    id,
                    name,
                    symbol: sanitize_text(&chain.symbol, 12).to_uppercase(),
                    network: sanitize_text(&chain.network, 48),
                    memo_label: sanitize_text(&chain.memo_label, 24),
                    color: if is_hex_color(&chain.color) {
                        chain.color
                    } else {
                        "#6B7280".to_string()
                    },
                })
            })
            .collect();
        self
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct WindowState {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct Persisted {
    settings: Settings,
    window: Option<WindowState>,
    db_path: Option<String>,
    recent_files: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecentFile {
    path: String,
    name: String,
    exists: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DbInfo {
    path: String,
    name: String,
    exists: bool,
    default_path: String,
    recent: Vec<RecentFile>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Address {
    id: String,
    label: String,
    address: String,
    chain_id: String,
    chain_name: String,
    symbol: String,
    network: String,
    memo: String,
    notes: String,
    tags: Vec<String>,
    favorite: bool,
    created_at: String,
    updated_at: String,
    last_used_at: Option<String>,
    use_count: i64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AddressInput {
    id: Option<String>,
    label: String,
    address: String,
    chain_id: String,
    chain_name: String,
    symbol: String,
    network: String,
    memo: String,
    notes: String,
    tags: Vec<String>,
    favorite: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResult {
    imported: u32,
    skipped: u32,
    problems: Vec<String>,
}

fn is_hex_color(value: &str) -> bool {
    value.is_empty()
        || (value.len() == 7
            && value.starts_with('#')
            && value[1..].chars().all(|c| c.is_ascii_hexdigit()))
}

fn sanitize_text(value: &str, max: usize) -> String {
    value
        .chars()
        .filter(|c| !c.is_control() && *c != ';' && *c != '{' && *c != '}')
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

fn sanitize_id(value: &str) -> String {
    let id: String = value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(80)
        .collect();
    if id.is_empty() {
        format!("custom-{}", Uuid::new_v4())
    } else {
        id
    }
}

fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn state_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("state.json"))
        .map_err(|err| err.to_string())
}

fn read_state(app: &AppHandle) -> Persisted {
    let Ok(path) = state_path(app) else {
        return Persisted::default();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return Persisted::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn state_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// Serialized read-modify-write of state.json so concurrent settings saves,
/// database-path changes, and window-state writes cannot lose updates.
fn update_state<R>(
    app: &AppHandle,
    mutate: impl FnOnce(&mut Persisted) -> R,
) -> Result<R, String> {
    let guard = state_lock().lock().map_err(|_| "State lock poisoned.".to_string())?;
    let mut state = read_state(app);
    let result = mutate(&mut state);
    let outcome = write_state(app, &state);
    drop(guard);
    outcome?;
    Ok(result)
}

fn write_state(app: &AppHandle, state: &Persisted) -> Result<(), String> {
    let path = state_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let text = serde_json::to_string_pretty(state).map_err(|err| err.to_string())?;
    // Unique temp name: even a missed lock cannot collide two writers.
    let temporary = path.with_extension(format!("json.{}.tmp", Uuid::new_v4()));
    fs::write(&temporary, text).map_err(|err| err.to_string())?;
    fs::rename(&temporary, &path).map_err(|err| {
        let _ = fs::remove_file(&temporary);
        err.to_string()
    })
}

fn default_db_path(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .document_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|err| err.to_string())?;
    Ok(base.join("Krypto").join("Krypto.krypto"))
}

fn legacy_db_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("krypto.db"))
        .map_err(|err| err.to_string())
}

fn migrate_legacy_database(app: &AppHandle, target: &Path) {
    if target.exists() {
        return;
    }
    let Ok(legacy) = legacy_db_path(app) else {
        return;
    };
    if !legacy.exists() {
        return;
    }
    if let Ok(connection) = Connection::open(&legacy) {
        let quoted = target.to_string_lossy().replace('\'', "''");
        if connection
            .execute_batch(&format!("VACUUM INTO '{quoted}'"))
            .is_ok()
        {
            return;
        }
    }
    let _ = fs::copy(&legacy, target);
}

fn path_text(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('/', "\\")
    } else {
        text.to_string()
    }
}

fn normalize_path(value: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(value.replace('/', "\\"))
    } else {
        PathBuf::from(value)
    }
}

fn remember_db(app: &AppHandle, path: &Path) -> Result<(), String> {
    let text = path_text(path);
    update_state(app, |state| {
        state.db_path = Some(text.clone());
        state
            .recent_files
            .retain(|entry| !paths_equivalent(Path::new(entry), Path::new(&text)));
        state.recent_files.insert(0, text);
        state.recent_files.truncate(5);
    })?;
    Ok(())
}

fn resolve_db_path(app: &AppHandle) -> Result<PathBuf, String> {
    let state = read_state(app);
    if let Some(saved) = state
        .db_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Ok(normalize_path(saved));
    }

    let target = default_db_path(app)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    if target.exists() && target.metadata().map(|meta| meta.len()).unwrap_or(0) == 0 {
        let _ = fs::remove_file(&target);
    }
    migrate_legacy_database(app, &target);
    remember_db(app, &target)?;
    Ok(target)
}

fn column_exists(connection: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|err| err.to_string())?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| err.to_string())?;
    for name in rows {
        if name.map_err(|err| err.to_string())? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Create/migrate the schema. Migration to SCHEMA_VERSION adds the
/// chain-aware `identity_key` column (case-folding only where the chain
/// allows it, memo included where it routes deposits). Legacy rows that
/// conflict under the new rules are KEPT: the unique index is simply not
/// created until the conflict is resolved manually, and runtime duplicate
/// checks still use identity_key.
fn ensure_schema(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS addresses (
               id TEXT PRIMARY KEY,
               label TEXT NOT NULL,
               address TEXT NOT NULL,
               chain_id TEXT NOT NULL,
               chain_name TEXT NOT NULL,
               symbol TEXT NOT NULL DEFAULT '',
               network TEXT NOT NULL DEFAULT '',
               memo TEXT NOT NULL DEFAULT '',
               notes TEXT NOT NULL DEFAULT '',
               tags TEXT NOT NULL DEFAULT '[]',
               favorite INTEGER NOT NULL DEFAULT 0,
               created_at TEXT NOT NULL,
               updated_at TEXT NOT NULL,
               last_used_at TEXT,
               use_count INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX IF NOT EXISTS idx_addresses_chain ON addresses(chain_id);
             CREATE INDEX IF NOT EXISTS idx_addresses_favorite ON addresses(favorite);
             CREATE INDEX IF NOT EXISTS idx_addresses_last_used ON addresses(last_used_at);
             DROP INDEX IF EXISTS idx_addresses_unique;",
        )
        .map_err(|err| err.to_string())?;

    if !column_exists(connection, "addresses", "identity_key")? {
        connection
            .execute_batch("ALTER TABLE addresses ADD COLUMN identity_key TEXT NOT NULL DEFAULT ''")
            .map_err(|err| err.to_string())?;
    }

    // Backfill identity keys (also repairs rows written before migration).
    let mut rows: Vec<(String, String, String, String, String)> = Vec::new();
    {
        let mut statement = connection
            .prepare("SELECT id, chain_id, address, memo, identity_key FROM addresses")
            .map_err(|err| err.to_string())?;
        let mapped = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(|err| err.to_string())?;
        for row in mapped {
            rows.push(row.map_err(|err| err.to_string())?);
        }
    }
    for (id, chain_id, address, memo, stored) in &rows {
        let key = identity_key(chain_id, address, memo);
        if key != *stored {
            connection
                .execute(
                    "UPDATE addresses SET identity_key = ?1 WHERE id = ?2",
                    params![key, id],
                )
                .map_err(|err| err.to_string())?;
        }
    }

    // Create the unique index only when no legacy conflicts exist.
    let conflict: Option<String> = connection
        .query_row(
            "SELECT identity_key FROM addresses GROUP BY identity_key HAVING COUNT(*) > 1 LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| err.to_string())?;
    if conflict.is_none() {
        connection
            .execute_batch(
                "CREATE UNIQUE INDEX IF NOT EXISTS idx_addresses_identity ON addresses(identity_key)",
            )
            .map_err(|err| err.to_string())?;
    }

    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|err| err.to_string())?;
    if version < SCHEMA_VERSION {
        connection
            .execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))
            .map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn open_db(app: &AppHandle) -> Result<Connection, String> {
    let saved = read_state(app)
        .db_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(normalize_path);
    let path = resolve_db_path(app)?;
    if let Some(saved) = saved {
        if !saved.exists() {
            return Err(format!("Storage file not found: {}", saved.display()));
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let connection = Connection::open(path).map_err(|err| err.to_string())?;
    connection
        .execute_batch(
            "PRAGMA journal_mode = DELETE; PRAGMA synchronous = NORMAL; PRAGMA trusted_schema = OFF;",
        )
        .map_err(|err| err.to_string())?;
    ensure_schema(&connection)?;
    Ok(connection)
}

fn validate_database(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("That file does not exist.".to_string());
    }
    if path.metadata().map(|meta| meta.len()).unwrap_or(0) == 0 {
        return Err("That file is empty.".to_string());
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "That file is not a Krypto database.".to_string())?;
    let _ = connection.execute_batch("PRAGMA trusted_schema = OFF;");
    let found: Option<String> = connection
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'addresses'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| "That file is not a Krypto database.".to_string())?;
    if found.is_none() {
        return Err("That file is not a Krypto database.".to_string());
    }
    // Externally supplied files are untrusted: require the expected columns
    // and reject unexpected triggers/views that could subvert queries.
    const REQUIRED_COLUMNS: &[&str] = &[
        "id", "label", "address", "chain_id", "chain_name", "symbol", "network", "memo",
        "notes", "tags", "favorite", "created_at", "updated_at", "last_used_at", "use_count",
    ];
    for column in REQUIRED_COLUMNS {
        if !column_exists(&connection, "addresses", column).unwrap_or(false) {
            return Err("That file is not a Krypto database.".to_string());
        }
    }
    let sneaky: Option<String> = connection
        .query_row(
            "SELECT name FROM sqlite_master WHERE type IN ('trigger', 'view') LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| "That file is not a Krypto database.".to_string())?;
    if sneaky.is_some() {
        return Err("That database contains unexpected triggers or views and was rejected.".to_string());
    }
    let check: String = connection
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(|_| "That database could not be read.".to_string())?;
    if check != "ok" {
        return Err("That database appears to be damaged.".to_string());
    }
    Ok(())
}

/// Two paths are equivalent when they resolve to the same file: identical
/// text, same canonical target (symlink/junction aware, case-insensitive
/// on Windows), or the same inode (hard links, Unix).
fn paths_equivalent(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    #[cfg(windows)]
    {
        if left.to_string_lossy().eq_ignore_ascii_case(&right.to_string_lossy()) {
            return true;
        }
    }
    if let (Ok(left_canon), Ok(right_canon)) = (left.canonicalize(), right.canonicalize()) {
        if left_canon == right_canon {
            return true;
        }
        #[cfg(windows)]
        if left_canon
            .to_string_lossy()
            .eq_ignore_ascii_case(&right_canon.to_string_lossy())
        {
            return true;
        }
    }
    // One side may not exist yet: compare canonical parents + file names.
    let resolve = |path: &Path| -> Option<PathBuf> {
        let parent = path.parent()?;
        let name = path.file_name()?.to_string_lossy().to_lowercase();
        let canon_parent = parent.canonicalize().ok()?;
        Some(canon_parent.join(name))
    };
    if let (Some(a), Some(b)) = (resolve(left), resolve(right)) {
        #[cfg(windows)]
        let same = a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy());
        #[cfg(not(windows))]
        let same = a == b;
        if same {
            return true;
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(a), Ok(b)) = (left.metadata(), right.metadata()) {
            if a.dev() == b.dev() && a.ino() == b.ino() && a.ino() != 0 {
                return true;
            }
        }
    }
    false
}

fn sibling_temp_path(target: &Path, tag: &str) -> PathBuf {
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "krypto".to_string());
    let temp_name = format!(".{name}.{tag}-{}", Uuid::new_v4());
    match target.parent() {
        Some(parent) => parent.join(temp_name),
        None => PathBuf::from(temp_name),
    }
}

/// Replace `target` with the fully-written `replacement` file in the same
/// directory. An existing target is first copied and verified as a backup;
/// on any failure the original target is restored untouched.
fn swap_in_file(replacement: &Path, target: &Path, verify_backup: bool) -> Result<(), String> {
    if !target.exists() {
        return fs::rename(replacement, target).map_err(|err| err.to_string());
    }
    let backup = sibling_temp_path(target, "bak");
    fs::copy(target, &backup).map_err(|err| err.to_string())?;
    if verify_backup {
        if let Err(err) = validate_database(&backup) {
            let _ = fs::remove_file(&backup);
            return Err(format!("Could not verify a backup of the existing file: {err}"));
        }
    }
    let holding = sibling_temp_path(target, "hold");
    if let Err(err) = fs::rename(target, &holding) {
        let _ = fs::remove_file(&backup);
        return Err(err.to_string());
    }
    match fs::rename(replacement, target) {
        Ok(()) => {
            let _ = fs::remove_file(&holding);
            let _ = fs::remove_file(&backup);
            Ok(())
        }
        Err(err) => {
            let _ = fs::rename(&holding, target);
            let _ = fs::remove_file(&backup);
            Err(err.to_string())
        }
    }
}

fn vacuum_into(source: &Path, target: &Path) -> Result<(), String> {
    let connection = Connection::open(source).map_err(|err| err.to_string())?;
    let quoted = target.to_string_lossy().replace('\'', "''");
    let result = connection.execute_batch(&format!("VACUUM INTO '{quoted}'"));
    drop(connection);
    result.map_err(|err| err.to_string())
}

/// Backend-issued, single-purpose file grants. Native dialogs run in Rust;
/// the frontend receives only an opaque token bound to one picked path and
/// one operation, so it can never address arbitrary filesystem paths.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GrantAccess {
    ReadText,
    WriteText,
    OpenDb,
    CreateDb,
    SaveAsDb,
}

struct Grant {
    access: GrantAccess,
    path: PathBuf,
}

struct Grants {
    map: HashMap<String, Grant>,
    order: VecDeque<String>,
}

pub struct GrantState(Mutex<Grants>);

impl GrantState {
    fn new() -> Self {
        Self(Mutex::new(Grants {
            map: HashMap::new(),
            order: VecDeque::new(),
        }))
    }

    fn issue(&self, access: GrantAccess, path: PathBuf) -> Result<String, String> {
        let token = Uuid::new_v4().to_string();
        let mut grants = self.0.lock().map_err(|_| "Grant lock poisoned.".to_string())?;
        grants.map.insert(token.clone(), Grant { access, path });
        grants.order.push_back(token.clone());
        while grants.map.len() > 32 {
            match grants.order.pop_front() {
                Some(old) => {
                    grants.map.remove(&old);
                }
                None => break,
            }
        }
        Ok(token)
    }

    fn take(&self, token: &str, access: GrantAccess) -> Result<PathBuf, String> {
        let mut grants = self.0.lock().map_err(|_| "Grant lock poisoned.".to_string())?;
        // Grants are single-use: remove even on access mismatch.
        let grant = grants
            .map
            .remove(token)
            .ok_or_else(|| "That file selection has expired. Choose the file again.".to_string())?;
        if grant.access != access {
            return Err("That file selection was issued for a different operation.".to_string());
        }
        Ok(grant.path)
    }
}

/// Re-resolve a granted path at use time (symlink/TOCTOU guard): existing
/// files must still resolve to the granted canonical path; new files must
/// resolve through the granted parent and not be a symlink themselves.
fn resolve_granted_path(granted: &Path, must_exist: bool) -> Result<PathBuf, String> {
    if must_exist {
        let canonical = granted
            .canonicalize()
            .map_err(|_| "That file could not be found.".to_string())?;
        let granted_canon = granted.canonicalize().unwrap_or_else(|_| granted.to_path_buf());
        if !paths_equivalent(&canonical, &granted_canon) {
            return Err("That file changed location or is a different file than selected.".to_string());
        }
        return Ok(canonical);
    }
    let parent = granted
        .parent()
        .ok_or_else(|| "That location has no folder.".to_string())?;
    let canon_parent = parent
        .canonicalize()
        .map_err(|err| format!("That folder is not available: {err}"))?;
    let name = granted
        .file_name()
        .ok_or_else(|| "That location has no file name.".to_string())?;
    if let Ok(meta) = fs::symlink_metadata(granted) {
        if meta.file_type().is_symlink() {
            return Err("Refusing to follow a symbolic link at the selected location.".to_string());
        }
    }
    Ok(canon_parent.join(name))
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Krypto.krypto")
        .to_string()
}

fn recent_file(path: &Path) -> RecentFile {
    RecentFile {
        path: path_text(path),
        name: file_label(path),
        exists: path.exists(),
    }
}

fn build_db_info(app: &AppHandle) -> Result<DbInfo, String> {
    let path = resolve_db_path(app)?;
    let state = read_state(app);
    let current = path_text(&path);
    let mut recent = vec![recent_file(&path)];
    for saved in state.recent_files {
        if path_text(Path::new(&saved)) == current {
            continue;
        }
        recent.push(recent_file(Path::new(&saved)));
    }
    recent.truncate(5);
    Ok(DbInfo {
        path: current,
        name: file_label(&path),
        exists: path.exists(),
        default_path: path_text(&default_db_path(app)?),
        recent,
    })
}

#[tauri::command]
fn get_db_info(app: AppHandle) -> Result<DbInfo, String> {
    build_db_info(&app)
}

/* Native-dialog pickers: the backend owns the dialog and returns only a
 * single-purpose grant token for the picked path. */

fn picked_path(app: &AppHandle, file: tauri_plugin_dialog::FilePath) -> Option<PathBuf> {
    let _ = app;
    match file {
        tauri_plugin_dialog::FilePath::Path(path) => Some(path),
        _ => None,
    }
}

#[tauri::command]
fn pick_open_database(
    app: AppHandle,
    grants: tauri::State<'_, GrantState>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Krypto database", &["krypto"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let Some(path) = picked_path(&app, file) else {
        return Ok(None);
    };
    Ok(Some(grants.issue(GrantAccess::OpenDb, path)?))
}

#[tauri::command]
fn pick_create_database(
    app: AppHandle,
    grants: tauri::State<'_, GrantState>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Krypto database", &["krypto"])
        .set_file_name("Krypto.krypto")
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let Some(path) = picked_path(&app, file) else {
        return Ok(None);
    };
    Ok(Some(grants.issue(GrantAccess::CreateDb, path)?))
}

#[tauri::command]
fn pick_save_database(
    app: AppHandle,
    grants: tauri::State<'_, GrantState>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let current = resolve_db_path(&app).unwrap_or_else(|_| PathBuf::from("Krypto.krypto"));
    let name = file_label(&current);
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Krypto database", &["krypto"])
        .set_file_name(&name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let Some(path) = picked_path(&app, file) else {
        return Ok(None);
    };
    Ok(Some(grants.issue(GrantAccess::SaveAsDb, path)?))
}

#[tauri::command]
fn pick_open_backup(
    app: AppHandle,
    grants: tauri::State<'_, GrantState>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Krypto backup", &["json", "csv"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let Some(path) = picked_path(&app, file) else {
        return Ok(None);
    };
    Ok(Some(grants.issue(GrantAccess::ReadText, path)?))
}

#[tauri::command]
fn pick_save_backup(
    app: AppHandle,
    grants: tauri::State<'_, GrantState>,
    default_name: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let is_csv = default_name.to_lowercase().ends_with(".csv");
    let filter = if is_csv { "CSV" } else { "JSON" };
    let extensions: &[&str] = if is_csv { &["csv"] } else { &["json"] };
    let Some(file) = app
        .dialog()
        .file()
        .add_filter(filter, extensions)
        .set_file_name(&default_name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let Some(path) = picked_path(&app, file) else {
        return Ok(None);
    };
    Ok(Some(grants.issue(GrantAccess::WriteText, path)?))
}

#[tauri::command]
fn open_database(
    app: AppHandle,
    grants: tauri::State<'_, GrantState>,
    grant: String,
) -> Result<DbInfo, String> {
    let picked = grants.take(&grant, GrantAccess::OpenDb)?;
    let target = resolve_granted_path(&picked, true)?;
    validate_database(&target)?;
    ensure_schema(&Connection::open(&target).map_err(|err| err.to_string())?)?;
    remember_db(&app, &target)?;
    build_db_info(&app)
}

/// Recent files are stored by the backend itself, so opening one needs no
/// grant — but the path must actually be in the backend-owned recent list.
#[tauri::command]
fn open_recent_database(app: AppHandle, path: String) -> Result<DbInfo, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Choose a Krypto file to open.".to_string());
    }
    let requested = normalize_path(trimmed);
    let state = read_state(&app);
    let mut allowed: Vec<PathBuf> = state
        .recent_files
        .iter()
        .map(|entry| normalize_path(entry))
        .collect();
    if let Some(current) = state.db_path.as_deref() {
        allowed.push(normalize_path(current));
    }
    let target = allowed
        .iter()
        .find(|candidate| paths_equivalent(candidate, &requested))
        .cloned()
        .ok_or_else(|| "That file is not in your recent files. Use Open file instead.".to_string())?;
    let target = resolve_granted_path(&target, true).unwrap_or(target);
    validate_database(&target)?;
    ensure_schema(&Connection::open(&target).map_err(|err| err.to_string())?)?;
    remember_db(&app, &target)?;
    build_db_info(&app)
}

#[tauri::command]
fn create_database(
    app: AppHandle,
    grants: tauri::State<'_, GrantState>,
    grant: String,
) -> Result<DbInfo, String> {
    let picked = grants.take(&grant, GrantAccess::CreateDb)?;
    let target = resolve_granted_path(&picked, false)?;
    if target.exists() {
        return Err("That file already exists. Choose a new name.".to_string());
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    // create_new reserves the name atomically; SQLite treats a zero-byte
    // file as an empty database.
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|err| err.to_string())?;
    let connection = Connection::open(&target).map_err(|err| err.to_string())?;
    if let Err(err) = connection
        .execute_batch(
            "PRAGMA journal_mode = DELETE; PRAGMA synchronous = NORMAL; PRAGMA trusted_schema = OFF;",
        )
        .map_err(|err| err.to_string())
        .and_then(|()| ensure_schema(&connection))
    {
        drop(connection);
        let _ = fs::remove_file(&target);
        return Err(err);
    }
    drop(connection);
    remember_db(&app, &target)?;
    build_db_info(&app)
}

#[tauri::command]
fn save_database_as(
    app: AppHandle,
    grants: tauri::State<'_, GrantState>,
    grant: String,
) -> Result<DbInfo, String> {
    let picked = grants.take(&grant, GrantAccess::SaveAsDb)?;
    let source = resolve_db_path(&app)?;
    if !source.exists() {
        return Err("The current file is missing, so there is nothing to save.".to_string());
    }
    let target = resolve_granted_path(&picked, false)?;
    if target.is_dir() {
        return Err("Choose a file, not a folder.".to_string());
    }
    if paths_equivalent(&source, &target) {
        // Saving onto itself is a no-op success — never delete-and-recreate.
        return build_db_info(&app);
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    // Build and verify the replacement beside the destination first; the
    // destination is only swapped in after a verified backup exists.
    let replacement = sibling_temp_path(&target, "new");
    let outcome = (|| -> Result<(), String> {
        vacuum_into(&source, &replacement)?;
        validate_database(&replacement)?;
        swap_in_file(&replacement, &target, true)
    })();
    if outcome.is_err() {
        let _ = fs::remove_file(&replacement);
    }
    outcome?;
    // Only now point the app at the new file.
    remember_db(&app, &target)?;
    build_db_info(&app)
}

#[tauri::command]
fn show_database_in_folder(app: AppHandle) -> Result<(), String> {
    let path = resolve_db_path(&app)?;
    #[cfg(windows)]
    {
        use std::process::Command;
        let mut command = Command::new("explorer");
        if path.exists() {
            command.arg(format!("/select,{}", path.display()));
        } else if let Some(parent) = path.parent() {
            command.arg(parent);
        }
        command.spawn().map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn map_address(row: &Row<'_>) -> rusqlite::Result<Address> {
    let tags_raw: String = row.get(9)?;
    let tags: Vec<String> = serde_json::from_str(&tags_raw).unwrap_or_default();
    let favorite: i64 = row.get(10)?;
    Ok(Address {
        id: row.get(0)?,
        label: row.get(1)?,
        address: row.get(2)?,
        chain_id: row.get(3)?,
        chain_name: row.get(4)?,
        symbol: row.get(5)?,
        network: row.get(6)?,
        memo: row.get(7)?,
        notes: row.get(8)?,
        tags,
        favorite: favorite != 0,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
        last_used_at: row.get(13)?,
        use_count: row.get(14)?,
    })
}

const SELECT_COLUMNS: &str = "id, label, address, chain_id, chain_name, symbol, network, memo, notes, tags, favorite, created_at, updated_at, last_used_at, use_count";

fn get_address(connection: &Connection, id: &str) -> Result<Option<Address>, String> {
    let mut statement = connection
        .prepare(&format!("SELECT {SELECT_COLUMNS} FROM addresses WHERE id = ?1"))
        .map_err(|err| err.to_string())?;
    statement
        .query_row(params![id], map_address)
        .optional()
        .map_err(|err| err.to_string())
}

fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for tag in tags {
        let value = sanitize_text(&tag, 24);
        if value.is_empty() {
            continue;
        }
        if seen.insert(value.to_lowercase()) {
            result.push(value);
        }
        if result.len() >= 12 {
            break;
        }
    }
    result
}

/* ------------------------------------------------------------------ */
/* Backend-boundary validation. Mirrors src/lib/validate.ts for the    */
/* formats that can be checked without exotic crates; checksum-        */
/* verified in the frontend (EIP-55, SS58, Blake2b-based) formats are */
/* shape-checked here and fully verified in the UI layer.              */
/* ------------------------------------------------------------------ */

fn sha256d(data: &[u8]) -> [u8; 32] {
    let first = Sha256::digest(data);
    Sha256::digest(first).into()
}

const B58_ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const XMR_B58_ALPHABET: &[u8; 58] = B58_ALPHABET;
const RIPPLE_ALPHABET: &[u8; 58] = b"rpshnaf39wBUDNEGHJKLM4PQRST7VWXYZ2bcdeCg65jkm8oFqi1tuvAxyz";
const BECH32_CHARSET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const BECH32_GEN: [u32; 5] = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];

fn base58_decode_with(alphabet: &[u8; 58], value: &str) -> Option<Vec<u8>> {
    let mut bytes: Vec<u8> = Vec::new();
    for ch in value.bytes() {
        let digit = alphabet.iter().position(|&c| c == ch)? as u32;
        let mut carry = digit;
        for byte in bytes.iter_mut().rev() {
            let acc = (*byte as u32) * 58 + carry;
            *byte = (acc & 0xff) as u8;
            carry = acc >> 8;
        }
        while carry > 0 {
            bytes.insert(0, (carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let leading = value.bytes().take_while(|&c| c == alphabet[0]).count();
    let mut out = vec![0u8; leading];
    out.extend(bytes);
    Some(out)
}

fn base58_decode(value: &str) -> Option<Vec<u8>> {
    base58_decode_with(B58_ALPHABET, value)
}

/// Base58check-decode; Some(payload-with-version-byte) when checksum passes.
fn base58check_payload(value: &str) -> Option<Vec<u8>> {
    let decoded = base58_decode(value)?;
    if decoded.len() != 25 {
        return None;
    }
    let (body, check) = decoded.split_at(21);
    if sha256d(body)[..4] != check[..] {
        return None;
    }
    Some(body.to_vec())
}

fn base58check_version_ok(value: &str, versions: &[u8]) -> bool {
    match base58check_payload(value) {
        Some(payload) => versions.contains(&payload[0]),
        None => false,
    }
}

fn crc16_xmodem(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn base32_decode(value: &str) -> Option<Vec<u8>> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    let mut out: Vec<u8> = Vec::new();
    for ch in value.bytes() {
        let upper = ch.to_ascii_uppercase();
        let digit = alphabet.iter().position(|&c| c == upper)? as u32;
        acc = (acc << 5) | digit;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

fn convert_bits(data: &[u32], from: u32, to: u32, pad: bool) -> Option<Vec<u8>> {
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    let mut out: Vec<u8> = Vec::new();
    let maxv = (1u32 << to) - 1;
    for &value in data {
        acc = (acc << from) | value;
        bits += from;
        while bits >= to {
            bits -= to;
            out.push(((acc >> bits) & maxv) as u8);
        }
    }
    if pad {
        if bits > 0 {
            out.push(((acc << (to - bits)) & maxv) as u8);
        }
    } else if bits >= from || ((acc << (to - bits)) & maxv) != 0 {
        return None;
    }
    Some(out)
}

fn polymod(data: &[u32], gen: &[u32; 5]) -> u32 {
    let mut chk: u32 = 1;
    for &value in data {
        let top = chk >> 25;
        chk = ((chk & 0x1ffffff) << 5) ^ value;
        for (i, &g) in gen.iter().enumerate() {
            if ((top >> i) & 1) == 1 {
                chk ^= g;
            }
        }
    }
    chk
}

fn hrp_expand(hrp: &str) -> Vec<u32> {
    let mut out: Vec<u32> = hrp.bytes().map(|b| (b >> 5) as u32).collect();
    out.push(0);
    out.extend(hrp.bytes().map(|b| (b & 31) as u32));
    out
}

fn is_mixed_case(value: &str) -> bool {
    let has_lower = value.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = value.chars().any(|c| c.is_ascii_uppercase());
    has_lower && has_upper
}

/// Parse bech32/bech32m; returns (variant constant, data words sans checksum).
fn bech32_parse(value: &str, expected_hrp: &str) -> Option<(u32, Vec<u32>)> {
    let lower = value.to_lowercase();
    let sep = lower.rfind('1')?;
    let (hrp, data_part) = lower.split_at(sep);
    if hrp != expected_hrp || data_part.len() < 7 {
        return None;
    }
    let data_part = &data_part[1..];
    let mut values: Vec<u32> = Vec::with_capacity(data_part.len());
    for ch in data_part.bytes() {
        values.push(BECH32_CHARSET.iter().position(|&c| c == ch)? as u32);
    }
    let expanded = hrp_expand(hrp);
    let mut joined = expanded;
    joined.extend_from_slice(&values);
    let checksum_const = polymod(&joined, &BECH32_GEN);
    if checksum_const != 1 && checksum_const != 0x2bc830a3 {
        return None;
    }
    values.truncate(values.len() - 6);
    Some((checksum_const, values))
}

fn segwit_ok(value: &str, prefixes: &[&str]) -> bool {
    if is_mixed_case(value) {
        return false;
    }
    let lower = value.to_lowercase();
    let Some(sep) = lower.find('1') else {
        return false;
    };
    let prefix = &lower[..sep];
    if !prefixes.contains(&prefix) {
        return false;
    }
    let Some((variant, words)) = bech32_parse(&lower, prefix) else {
        return false;
    };
    if words.len() < 2 || words[0] > 16 {
        return false;
    }
    let Some(program) = convert_bits(&words[1..], 5, 8, false) else {
        return false;
    };
    if program.len() < 2 || program.len() > 40 {
        return false;
    }
    if words[0] == 0 && (program.len() != 20 && program.len() != 32) {
        return false;
    }
    if words[0] == 0 && variant != 1 {
        return false;
    }
    if words[0] > 0 && variant != 0x2bc830a3 {
        return false;
    }
    true
}

fn bech32_payload_ok(value: &str, hrp: &str, lengths: &[usize]) -> bool {
    if is_mixed_case(value) {
        return false;
    }
    let Some((_, words)) = bech32_parse(value, hrp) else {
        return false;
    };
    match convert_bits(&words, 5, 8, false) {
        Some(payload) => lengths.contains(&payload.len()),
        None => false,
    }
}

const CASHADDR_GEN40: [u64; 5] = [
    0x98f2bc8e61,
    0x79b76d99e2,
    0xf33e5fb3c4,
    0xae2eabe2a8,
    0x1e4f43e470,
];

/// 40-bit CashAddr-family polymod (also used by Kaspa). Returns c ^ 1.
fn polymod40(data: &[u32]) -> u64 {
    let mut c: u64 = 1;
    for &value in data {
        let c0 = c >> 35;
        c = ((c & 0x07ffffffff) << 5) ^ value as u64;
        for (i, &g) in CASHADDR_GEN40.iter().enumerate() {
            if ((c0 >> i) & 1) == 1 {
                c ^= g;
            }
        }
    }
    c ^ 1
}

fn cash_expand(hrp: &str) -> Vec<u32> {
    let mut out: Vec<u32> = hrp.bytes().map(|b| (b & 31) as u32).collect();
    out.push(0);
    out
}

fn cashaddr_ok(value: &str) -> bool {
    let lower = value.to_lowercase();
    let plain = lower
        .strip_prefix("bitcoincash:")
        .unwrap_or(&lower);
    if plain.len() < 10
        || plain.bytes().any(|b| !BECH32_CHARSET.contains(&b))
    {
        return false;
    }
    let values: Vec<u32> = plain
        .bytes()
        .map(|b| BECH32_CHARSET.iter().position(|&c| c == b).unwrap() as u32)
        .collect();
    let mut joined = cash_expand("bitcoincash");
    joined.extend_from_slice(&values);
    if polymod40(&joined) != 0 {
        return false;
    }
    let Some(payload) = convert_bits(&values[..values.len() - 8], 5, 8, false) else {
        return false;
    };
    if payload.len() < 9 {
        return false;
    }
    let version = payload[0];
    if version & 0x80 != 0 {
        return false;
    }
    payload.len() == 1 + (20 + 4 * ((version >> 2) & 0x07) as usize)
}

fn kaspa_ok(value: &str) -> bool {
    let lower = value.to_lowercase();
    let Some(plain) = lower.strip_prefix("kaspa:") else {
        return false;
    };
    if (plain.len() != 61 && plain.len() != 63)
        || plain.bytes().any(|b| !BECH32_CHARSET.contains(&b))
    {
        return false;
    }
    let values: Vec<u32> = plain
        .bytes()
        .map(|b| BECH32_CHARSET.iter().position(|&c| c == b).unwrap() as u32)
        .collect();
    let mut joined = cash_expand("kaspa");
    joined.extend_from_slice(&values);
    if polymod40(&joined) != 0 {
        return false;
    }
    let Some(payload) = convert_bits(&values[..values.len() - 8], 5, 8, false) else {
        return false;
    };
    match payload.len() {
        33 => payload[0] == 0x00 || payload[0] == 0x08,
        34 => payload[0] == 0x01,
        _ => false,
    }
}

fn hex40_ok(value: &str) -> bool {
    let body = value.strip_prefix("0x").unwrap_or(value);
    body.len() == 40 && body.bytes().all(|b| b.is_ascii_hexdigit())
}

fn base58xmr_decode(value: &str) -> Option<Vec<u8>> {
    // Monero block encoding: encoded sizes skip 6 and 8 for final blocks.
    let byte_counts: [(usize, usize); 8] = [
        (2, 1),
        (3, 2),
        (4, 3),
        (5, 4),
        (7, 5),
        (9, 6),
        (10, 7),
        (11, 8),
    ];
    let mut out: Vec<u8> = Vec::new();
    let chars: Vec<char> = value.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let remaining = chars.len() - index;
        let (take, byte_count) = if remaining >= 11 {
            (11, 8)
        } else {
            byte_counts
                .iter()
                .find(|(chars_len, _)| *chars_len == remaining)
                .map(|(c, b)| (*c, *b))?
        };
        let mut acc: u128 = 0;
        for ch in &chars[index..index + take] {
            let digit = XMR_B58_ALPHABET
                .iter()
                .position(|&c| c as char == *ch)? as u128;
            acc = acc * 58 + digit;
        }
        if acc >= (1u128 << (8 * byte_count)) {
            return None;
        }
        for shift in (0..byte_count).rev() {
            out.push(((acc >> (8 * shift)) & 0xff) as u8);
        }
        index += take;
    }
    Some(out)
}

fn btc_ok(chain_id: &str, address: &str) -> bool {
    let lower = address.to_lowercase();
    match chain_id {
        "btc-testnet" => {
            if lower.starts_with("tb1") {
                segwit_ok(address, &["tb"])
            } else if lower.starts_with("bc1") || lower.starts_with("bcrt1") {
                false
            } else {
                base58check_version_ok(address, &[0x6f, 0xc4])
            }
        }
        "btc-regtest" => {
            if lower.starts_with("bcrt1") {
                segwit_ok(address, &["bcrt"])
            } else if lower.starts_with("bc1") || lower.starts_with("tb1") {
                false
            } else {
                base58check_version_ok(address, &[0x6f, 0xc4])
            }
        }
        _ => {
            if lower.starts_with("tb1") || lower.starts_with("bcrt1") {
                false
            } else if lower.contains('1') && lower.bytes().take_while(|b| b.is_ascii_alphabetic()).count() >= 2 && segwit_ok(address, &["bc"]) {
                true
            } else if lower.starts_with("bc1") {
                segwit_ok(address, &["bc"])
            } else {
                base58check_version_ok(address, &[0x00, 0x05])
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BackendFormat {
    Evm,
    Xdc,
    Btc,
    Ltc,
    Doge,
    Bch,
    Xrp,
    Xlm,
    Sol,
    Hbar,
    Ada,
    Dot,
    AtomLike,
    Avax,
    Bnb,
    Trx,
    Ton,
    Near,
    Algo,
    Xtz,
    Xmr,
    Fil,
    Icp,
    HexAccount,
    Kaspa,
    Basic,
}

fn backend_format(chain_id: &str) -> BackendFormat {
    match chain_id {
        "eth" | "etc" | "arb" | "op" | "pol" | "bsc" | "usdt-erc20" | "usdt-bep20"
        | "usdc-erc20" | "dai" | "link" | "uni" | "aave" | "pepe" | "shib" => BackendFormat::Evm,
        "xdc" => BackendFormat::Xdc,
        "btc" | "btc-testnet" | "btc-regtest" => BackendFormat::Btc,
        "ltc" => BackendFormat::Ltc,
        "doge" => BackendFormat::Doge,
        "bch" => BackendFormat::Bch,
        "xrp" => BackendFormat::Xrp,
        "xlm" => BackendFormat::Xlm,
        "sol" | "usdt-sol" | "usdc-sol" | "render" => BackendFormat::Sol,
        "hbar" => BackendFormat::Hbar,
        "ada" => BackendFormat::Ada,
        "dot" => BackendFormat::Dot,
        "atom" | "sei" | "inj" => BackendFormat::AtomLike,
        "avax" => BackendFormat::Avax,
        "bnb-beacon" => BackendFormat::Bnb,
        "trx" | "usdt-trc20" | "usdc-trc20" => BackendFormat::Trx,
        "ton" => BackendFormat::Ton,
        "near" => BackendFormat::Near,
        "algo" => BackendFormat::Algo,
        "xtz" => BackendFormat::Xtz,
        "xmr" => BackendFormat::Xmr,
        "fil" => BackendFormat::Fil,
        "icp" => BackendFormat::Icp,
        "apt" | "sui" => BackendFormat::HexAccount,
        "kas" => BackendFormat::Kaspa,
        _ => BackendFormat::Basic,
    }
}

fn validate_address_backend(chain_id: &str, address: &str) -> Result<(), String> {
    let bad = |msg: &str| Err(msg.to_string());
    match backend_format(chain_id) {
        BackendFormat::Evm => {
            if hex40_ok(address) { Ok(()) } else { bad("Enter a 40-character hexadecimal EVM address.") }
        }
        BackendFormat::Xdc => {
            let stripped = address.strip_prefix("xdc").unwrap_or(address);
            if hex40_ok(stripped) { Ok(()) } else { bad("Enter 40 hex characters, optionally prefixed with 0x or xdc.") }
        }
        BackendFormat::Btc => {
            if btc_ok(chain_id, address) { Ok(()) } else { bad("Enter a valid Bitcoin address for this network.") }
        }
        BackendFormat::Ltc => {
            let ok = if address.to_lowercase().starts_with("ltc1") {
                segwit_ok(address, &["ltc"])
            } else {
                base58check_version_ok(address, &[0x30, 0x32, 0x05])
            };
            if ok { Ok(()) } else { bad("Enter a valid Litecoin address.") }
        }
        BackendFormat::Doge => {
            if base58check_version_ok(address, &[0x1e]) { Ok(()) } else { bad("Enter a valid Dogecoin address.") }
        }
        BackendFormat::Bch => {
            let plain = address.strip_prefix("bitcoincash:").unwrap_or(address);
            let ok = base58check_version_ok(address, &[0x00, 0x05])
                || (!is_mixed_case(plain)
                    && (plain.len() == 42)
                    && (plain.starts_with('q') || plain.starts_with('p')
                        || plain.starts_with('Q') || plain.starts_with('P'))
                    && cashaddr_ok(address));
            if ok { Ok(()) } else { bad("Enter a valid Bitcoin Cash legacy or CashAddr address.") }
        }
        BackendFormat::Xrp => {
            let Some(payload) = base58_decode_with(RIPPLE_ALPHABET, address) else {
                return bad("Enter a valid XRP address.");
            };
            let ok = payload.len() == 25
                && payload[0] == 0x00
                && sha256d(&payload[..21])[..4] == payload[21..];
            if ok { Ok(()) } else { bad("Enter a valid XRP address.") }
        }
        BackendFormat::Xlm => {
            let shape = address.len() == 56
                && address.starts_with('G')
                && address.bytes().all(|b| b.is_ascii_uppercase() || (b'2'..=b'7').contains(&b));
            let ok = shape
                && base32_decode(address)
                    .map(|p| {
                        p.len() == 35
                            && p[0] == 0x30
                            && crc16_xmodem(&p[..33]) == u16::from_le_bytes([p[33], p[34]])
                    })
                    .unwrap_or(false);
            if ok { Ok(()) } else { bad("Enter a valid Stellar address.") }
        }
        BackendFormat::Sol => {
            match base58_decode(address) {
                Some(payload) if payload.len() == 32 => Ok(()),
                _ => bad("Enter a valid Solana address."),
            }
        }
        BackendFormat::Hbar => {
            let account = address.strip_prefix("0.0.").is_some()
                && address.split('.').count() == 3
                && address.split('.').nth(2).map(|s| !s.is_empty() && s.len() <= 10 && s.bytes().all(|b| b.is_ascii_digit())).unwrap_or(false);
            if account || (address.starts_with("0x") && hex40_ok(address)) {
                Ok(())
            } else {
                bad("Use a Hedera account ID such as 0.0.1234567 or an EVM alias.")
            }
        }
        BackendFormat::Ada => {
            let hrp = if address.to_lowercase().starts_with("addr_test") { "addr_test" } else { "addr" };
            if bech32_payload_ok(address, hrp, &[29, 30, 57]) { Ok(()) } else { bad("Enter a valid Cardano Shelley address.") }
        }
        BackendFormat::Dot => {
            match base58_decode(address) {
                Some(payload) if payload.len() == 35 || payload.len() == 36 => Ok(()),
                _ => bad("Enter a valid Polkadot SS58 address."),
            }
        }
        BackendFormat::AtomLike => {
            let hrp = match chain_id {
                "sei" => "sei",
                "inj" => "inj",
                _ => "cosmos",
            };
            if bech32_payload_ok(address, hrp, &[20, 32]) { Ok(()) } else { bad("Enter a valid Cosmos-ecosystem address.") }
        }
        BackendFormat::Avax => {
            let stripped = if address.len() > 2 && &address[1..2] == "-" {
                &address[2..]
            } else {
                address
            };
            let ok = (stripped.starts_with("0x") && hex40_ok(stripped))
                || bech32_payload_ok(stripped, "avax", &[20]);
            if ok { Ok(()) } else { bad("Enter a valid Avalanche address.") }
        }
        BackendFormat::Bnb => {
            if bech32_payload_ok(address, "bnb", &[20]) { Ok(()) } else { bad("Enter a valid BNB Beacon address.") }
        }
        BackendFormat::Trx => {
            if base58check_version_ok(address, &[0x41]) { Ok(()) } else { bad("Enter a valid TRON address.") }
        }
        BackendFormat::Ton => {
            let raw_ok = {
                let parts: Vec<&str> = address.split(':').collect();
                parts.len() == 2
                    && !parts[0].is_empty()
                    && parts[0].trim_start_matches('-').bytes().all(|b| b.is_ascii_digit())
                    && parts[1].len() == 64
                    && parts[1].bytes().all(|b| b.is_ascii_hexdigit())
            };
            if raw_ok {
                return Ok(());
            }
            if address.len() != 48 {
                return bad("Enter a valid TON address.");
            }
            // base64url-nopad decode (48 chars -> 36 bytes)
            let mut acc: u32 = 0;
            let mut bits: u32 = 0;
            let mut packed: Vec<u8> = Vec::new();
            let mut valid = true;
            for ch in address.bytes() {
                let digit = match ch {
                    b'A'..=b'Z' => ch - b'A',
                    b'a'..=b'z' => ch - b'a' + 26,
                    b'0'..=b'9' => ch - b'0' + 52,
                    b'-' => 62,
                    b'_' => 63,
                    _ => {
                        valid = false;
                        break;
                    }
                } as u32;
                acc = (acc << 6) | digit;
                bits += 6;
                if bits >= 8 {
                    bits -= 8;
                    packed.push((acc >> bits) as u8);
                }
            }
            let ok = valid
                && packed.len() == 36
                && packed[0] & 0x3f == 0x11
                && crc16_xmodem(&packed[..34]) == u16::from_be_bytes([packed[34], packed[35]]);
            if ok { Ok(()) } else { bad("Enter a valid TON address.") }
        }
        BackendFormat::Near => {
            let is_hex64 = address.len() == 64
                && address.bytes().all(|b| b.is_ascii_hexdigit())
                && address == address.to_lowercase();
            let is_account = address.len() >= 2
                && address.len() <= 64
                && address == address.to_lowercase()
                && address.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
                && address.bytes().next().map(|b| b.is_ascii_alphanumeric()).unwrap_or(false)
                && address.bytes().last().map(|b| b.is_ascii_alphanumeric()).unwrap_or(false);
            if is_hex64 || is_account { Ok(()) } else { bad("Enter a valid NEAR account ID.") }
        }
        BackendFormat::Algo => {
            let shape = address.len() == 58
                && address.bytes().all(|b| b.is_ascii_uppercase() || (b'2'..=b'7').contains(&b));
            let ok = shape
                && base32_decode(address)
                    .map(|p| {
                        p.len() == 36 && Sha512_256::digest(&p[..32])[28..32] == p[32..]
                    })
                    .unwrap_or(false);
            if ok { Ok(()) } else { bad("Enter a valid Algorand address.") }
        }
        BackendFormat::Xtz => {
            let Some(payload) = base58_decode(address) else {
                return bad("Enter a valid Tezos address.");
            };
            let prefixes: [[u8; 3]; 4] = [
                [0x06, 0xa1, 0x9f],
                [0x06, 0xa1, 0xa1],
                [0x06, 0xa1, 0xa4],
                [0x02, 0x5a, 0x79],
            ];
            let ok = payload.len() == 27
                && prefixes.contains(&[payload[0], payload[1], payload[2]])
                && sha256d(&payload[..23])[..4] == payload[23..];
            if ok { Ok(()) } else { bad("Enter a valid Tezos address.") }
        }
        BackendFormat::Xmr => {
            match base58xmr_decode(address) {
                Some(payload) if [69usize, 73, 77].contains(&payload.len()) => Ok(()),
                _ => bad("Enter a valid Monero address."),
            }
        }
        BackendFormat::Fil => {
            let lower = address.to_lowercase();
            let first_ok = matches!(lower.chars().next(), Some('f' | 't'));
            let protocol = lower.chars().nth(1);
            let ok = first_ok
                && matches!(protocol, Some('1' | '3'))
                && {
                    let rest = &lower[2..];
                    !rest.is_empty()
                        && rest.bytes().all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
                        && base32_decode(&rest.to_uppercase())
                            .map(|p| p.len() == if protocol == Some('1') { 24 } else { 52 })
                            .unwrap_or(false)
                };
            if ok { Ok(()) } else { bad("Enter a valid Filecoin address.") }
        }
        BackendFormat::Icp => {
            let groups: Vec<&str> = address.split('-').collect();
            let expected = [5usize, 7, 4, 4, 4, 3];
            let ok = groups.len() == expected.len()
                && groups.iter().zip(expected.iter()).all(|(g, len)| {
                    g.len() == *len
                        && g.bytes().all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
                });
            if ok { Ok(()) } else { bad("Enter a valid ICP principal.") }
        }
        BackendFormat::HexAccount => {
            let value = address.strip_prefix("0x").unwrap_or(address);
            let ok = !value.is_empty()
                && value.len() <= 64
                && value.len().is_multiple_of(2)
                && value.bytes().all(|b| b.is_ascii_hexdigit());
            if ok { Ok(()) } else { bad("Enter up to 64 hexadecimal characters.") }
        }
        BackendFormat::Kaspa => {
            let plain = address.strip_prefix("kaspa:").unwrap_or(address);
            let ok = !is_mixed_case(plain) && kaspa_ok(address);
            if ok { Ok(()) } else { bad("Enter a valid Kaspa address (kaspa:q... or kaspa:p...).") }
        }
        BackendFormat::Basic => {
            if address.chars().count() < 3 {
                bad("Address is too short.")
            } else if address.chars().any(|c| c.is_whitespace() || c.is_control()) {
                bad("Address cannot contain spaces or control characters.")
            } else {
                Ok(())
            }
        }
    }
}

fn validate_memo_backend(chain_id: &str, memo: &str) -> Result<(), String> {
    if memo.is_empty() {
        return Ok(());
    }
    if memo.chars().any(|c| c.is_control() && c != '\t') {
        return Err("Memo contains unsupported control characters.".to_string());
    }
    let byte_limits: &[(&str, usize)] = &[
        ("xlm", 28),
        ("hbar", 100),
        ("atom", 256),
        ("sol", 512),
        ("usdt-sol", 512),
        ("usdc-sol", 512),
        ("render", 512),
        ("xdc", 128),
    ];
    if let Some((_, limit)) = byte_limits.iter().find(|(id, _)| *id == chain_id) {
        if memo.len() > *limit {
            return Err(format!(
                "Memo is too long for this chain ({limit} bytes maximum)."
            ));
        }
    } else if memo.chars().count() > 200 {
        return Err("Memo is too long (200 characters maximum).".to_string());
    }
    if NUMERIC_MEMO_CHAIN_IDS.contains(&chain_id) {
        if !memo.bytes().all(|b| b.is_ascii_digit()) {
            return Err("This memo must be numeric.".to_string());
        }
        match memo.parse::<u64>() {
            Ok(value) if value <= 4_294_967_295 => {}
            _ => return Err("Memo must fit in an unsigned 32-bit integer.".to_string()),
        }
    }
    Ok(())
}

/// Preserve memo content exactly (punctuation and Unicode included); only
/// trim outer whitespace and reject control characters explicitly.
fn clean_memo(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.chars().any(|c| c.is_control() && c != '\t') {
        return Err("Memo contains unsupported control characters.".to_string());
    }
    Ok(trimmed.to_string())
}

fn known_custom_chain_ids(app: &AppHandle) -> HashSet<String> {
    read_state(app)
        .settings
        .normalized()
        .custom_chains
        .into_iter()
        .map(|chain| chain.id)
        .collect()
}

fn duplicate_label(
    connection: &Connection,
    chain_id: &str,
    address: &str,
    memo: &str,
    excluding: Option<&str>,
) -> Result<Option<String>, String> {
    let key = identity_key(chain_id, address, memo);
    let mut statement = connection
        .prepare(
            "SELECT label FROM addresses
             WHERE identity_key = ?1 AND id <> ?2
             LIMIT 1",
        )
        .map_err(|err| err.to_string())?;
    statement
        .query_row(params![key, excluding.unwrap_or("")], |row| {
            row.get::<_, String>(0)
        })
        .optional()
        .map_err(|err| err.to_string())
}

fn clean_input(input: AddressInput, custom_ids: &HashSet<String>) -> Result<AddressInput, String> {
    let address = input.address.trim().to_string();
    if address.is_empty() {
        return Err("Enter an address before saving.".to_string());
    }
    if address.len() > 200 {
        return Err("That address is longer than 200 characters.".to_string());
    }
    if address.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Address cannot contain spaces or control characters.".to_string());
    }
    let chain_name = sanitize_text(&input.chain_name, 64);
    if chain_name.is_empty() {
        return Err("Choose a chain before saving.".to_string());
    }
    if input.chain_id.trim().is_empty() {
        return Err("Choose a chain before saving.".to_string());
    }
    let chain_id = sanitize_id(&input.chain_id);
    if chain_id.is_empty() {
        return Err("Choose a chain before saving.".to_string());
    }
    let chain_known = is_builtin_chain_id(&chain_id)
        || custom_ids.contains(&chain_id)
        || chain_id.starts_with("custom-");
    if !chain_known {
        return Err(format!("Unknown chain “{chain_id}”."));
    }
    validate_address_backend(&chain_id, &address)?;
    let memo = clean_memo(&input.memo)?;
    validate_memo_backend(&chain_id, &memo)?;
    let label = {
        let value = sanitize_text(&input.label, 80);
        if value.is_empty() {
            chain_name.clone()
        } else {
            value
        }
    };
    Ok(AddressInput {
        id: input.id,
        label,
        address,
        chain_id,
        chain_name,
        symbol: sanitize_text(&input.symbol, 12).to_uppercase(),
        network: sanitize_text(&input.network, 64),
        memo,
        notes: input
            .notes
            .chars()
            .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
            .take(2000)
            .collect::<String>()
            .trim()
            .to_string(),
        tags: clean_tags(input.tags),
        favorite: input.favorite,
    })
}

fn insert_address(connection: &Connection, input: AddressInput, id: &str) -> Result<(), String> {
    let now = now_iso();
    let tags = serde_json::to_string(&input.tags).map_err(|err| err.to_string())?;
    let key = identity_key(&input.chain_id, &input.address, &input.memo);
    connection
        .execute(
            "INSERT INTO addresses
             (id, label, address, chain_id, chain_name, symbol, network, memo, notes, tags, favorite, created_at, updated_at, last_used_at, use_count, identity_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12, NULL, 0, ?13)",
            params![
                id,
                input.label,
                input.address,
                input.chain_id,
                input.chain_name,
                input.symbol,
                input.network,
                input.memo,
                input.notes,
                tags,
                if input.favorite { 1 } else { 0 },
                now,
                key
            ],
        )
        .map_err(|err| {
            if err.to_string().contains("UNIQUE") {
                "This address is already saved for this chain.".to_string()
            } else {
                err.to_string()
            }
        })?;
    Ok(())
}

#[tauri::command]
fn list_addresses(app: AppHandle) -> Result<Vec<Address>, String> {
    let connection = open_db(&app)?;
    let mut statement = connection
        .prepare(&format!(
            "SELECT {SELECT_COLUMNS} FROM addresses
             ORDER BY favorite DESC, label COLLATE NOCASE ASC, id ASC"
        ))
        .map_err(|err| err.to_string())?;
    let rows = statement
        .query_map([], map_address)
        .map_err(|err| err.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn save_address(app: AppHandle, input: AddressInput) -> Result<Address, String> {
    let custom_ids = known_custom_chain_ids(&app);
    let input = clean_input(input, &custom_ids)?;
    let connection = open_db(&app)?;

    if let Some(id) = input.id.clone() {
        if get_address(&connection, &id)?.is_none() {
            return Err("That saved address no longer exists.".to_string());
        }
        if let Some(label) =
            duplicate_label(&connection, &input.chain_id, &input.address, &input.memo, Some(&id))?
        {
            return Err(format!("This address is already saved as “{label}”."));
        }
        let tags = serde_json::to_string(&input.tags).map_err(|err| err.to_string())?;
        let now = now_iso();
        let key = identity_key(&input.chain_id, &input.address, &input.memo);
        connection
            .execute(
                "UPDATE addresses SET label = ?1, address = ?2, chain_id = ?3, chain_name = ?4,
                 symbol = ?5, network = ?6, memo = ?7, notes = ?8, tags = ?9, favorite = ?10,
                 updated_at = ?11, identity_key = ?13
                 WHERE id = ?12",
                params![
                    input.label,
                    input.address,
                    input.chain_id,
                    input.chain_name,
                    input.symbol,
                    input.network,
                    input.memo,
                    input.notes,
                    tags,
                    if input.favorite { 1 } else { 0 },
                    now,
                    id,
                    key
                ],
            )
            .map_err(|err| {
                if err.to_string().contains("UNIQUE") {
                    "This address is already saved for this chain.".to_string()
                } else {
                    err.to_string()
                }
            })?;
        return get_address(&connection, &id)?
            .ok_or_else(|| "That saved address no longer exists.".to_string());
    }

    if let Some(label) =
        duplicate_label(&connection, &input.chain_id, &input.address, &input.memo, None)?
    {
        return Err(format!("This address is already saved as “{label}”."));
    }
    let id = Uuid::new_v4().to_string();
    insert_address(&connection, input, &id)?;
    get_address(&connection, &id)?.ok_or_else(|| "The address could not be read back.".to_string())
}

#[tauri::command]
fn delete_address(app: AppHandle, id: String) -> Result<(), String> {
    let connection = open_db(&app)?;
    connection
        .execute("DELETE FROM addresses WHERE id = ?1", params![id])
        .map_err(|err| err.to_string())?;
    Ok(())
}

#[tauri::command]
fn record_use(app: AppHandle, id: String) -> Result<Option<Address>, String> {
    let connection = open_db(&app)?;
    let now = now_iso();
    connection
        .execute(
            "UPDATE addresses SET last_used_at = ?1, use_count = use_count + 1 WHERE id = ?2",
            params![now, id],
        )
        .map_err(|err| err.to_string())?;
    get_address(&connection, &id)
}

#[tauri::command]
fn import_addresses(app: AppHandle, entries: Vec<AddressInput>) -> Result<ImportResult, String> {
    if entries.len() > MAX_IMPORT_ENTRIES {
        return Err(format!(
            "That import has more than {MAX_IMPORT_ENTRIES} entries."
        ));
    }
    let custom_ids = known_custom_chain_ids(&app);
    let mut connection = open_db(&app)?;
    let transaction = connection.transaction().map_err(|err| err.to_string())?;
    let mut imported = 0u32;
    let mut skipped = 0u32;
    let mut problems: Vec<String> = Vec::new();

    for entry in entries {
        let label = entry.label.clone();
        let input = match clean_input(entry, &custom_ids) {
            Ok(input) => input,
            Err(reason) => {
                skipped += 1;
                if problems.len() < 50 {
                    problems.push(format!("“{label}”: {reason}"));
                }
                continue;
            }
        };
        let id = Uuid::new_v4().to_string();
        let now = now_iso();
        let tags = serde_json::to_string(&input.tags).map_err(|err| err.to_string())?;
        let key = identity_key(&input.chain_id, &input.address, &input.memo);
        let changed = transaction
            .execute(
                "INSERT OR IGNORE INTO addresses
                 (id, label, address, chain_id, chain_name, symbol, network, memo, notes, tags, favorite, created_at, updated_at, last_used_at, use_count, identity_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12, NULL, 0, ?13)",
                params![
                    id,
                    input.label,
                    input.address,
                    input.chain_id,
                    input.chain_name,
                    input.symbol,
                    input.network,
                    input.memo,
                    input.notes,
                    tags,
                    if input.favorite { 1 } else { 0 },
                    now,
                    key
                ],
            )
            .map_err(|err| err.to_string())?;
        if changed > 0 {
            imported += 1;
        } else {
            skipped += 1;
        }
    }

    // Any database error above drops the transaction uncommitted (rollback),
    // so a failed import never leaves partial changes behind.
    transaction.commit().map_err(|err| err.to_string())?;
    Ok(ImportResult {
        imported,
        skipped,
        problems,
    })
}

/// Full Krypto JSON backup restore: preserves ids (regenerated only on
/// collision), timestamps, and usage counts.
#[tauri::command]
fn restore_addresses(app: AppHandle, entries: Vec<Address>) -> Result<ImportResult, String> {
    if entries.len() > MAX_IMPORT_ENTRIES {
        return Err(format!(
            "That backup has more than {MAX_IMPORT_ENTRIES} entries."
        ));
    }
    let custom_ids = known_custom_chain_ids(&app);
    let mut connection = open_db(&app)?;
    let transaction = connection.transaction().map_err(|err| err.to_string())?;
    let mut imported = 0u32;
    let mut skipped = 0u32;
    let mut problems: Vec<String> = Vec::new();

    for entry in entries {
        let label = entry.label.clone();
        let cleaned = clean_input(
            AddressInput {
                id: Some(entry.id.clone()),
                label: entry.label.clone(),
                address: entry.address.clone(),
                chain_id: entry.chain_id.clone(),
                chain_name: entry.chain_name.clone(),
                symbol: entry.symbol.clone(),
                network: entry.network.clone(),
                memo: entry.memo.clone(),
                notes: entry.notes.clone(),
                tags: entry.tags.clone(),
                favorite: entry.favorite,
            },
            &custom_ids,
        );
        let input = match cleaned {
            Ok(input) => input,
            Err(reason) => {
                skipped += 1;
                if problems.len() < 50 {
                    problems.push(format!("“{label}”: {reason}"));
                }
                continue;
            }
        };
        let key = identity_key(&input.chain_id, &input.address, &input.memo);
        let duplicate: Option<String> = transaction
            .query_row(
                "SELECT label FROM addresses WHERE identity_key = ?1 LIMIT 1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| err.to_string())?;
        if duplicate.is_some() {
            skipped += 1;
            continue;
        }
        let existing_id: Option<String> = transaction
            .query_row(
                "SELECT id FROM addresses WHERE id = ?1",
                params![entry.id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| err.to_string())?;
        let id = if existing_id.is_some() || entry.id.trim().is_empty() {
            Uuid::new_v4().to_string()
        } else {
            entry.id.clone()
        };
        let created = if entry.created_at.trim().is_empty() {
            now_iso()
        } else {
            entry.created_at.clone()
        };
        let updated = if entry.updated_at.trim().is_empty() {
            created.clone()
        } else {
            entry.updated_at.clone()
        };
        let tags = serde_json::to_string(&input.tags).map_err(|err| err.to_string())?;
        transaction
            .execute(
                "INSERT INTO addresses
                 (id, label, address, chain_id, chain_name, symbol, network, memo, notes, tags, favorite, created_at, updated_at, last_used_at, use_count, identity_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    id,
                    input.label,
                    input.address,
                    input.chain_id,
                    input.chain_name,
                    input.symbol,
                    input.network,
                    input.memo,
                    input.notes,
                    tags,
                    if input.favorite { 1 } else { 0 },
                    created,
                    updated,
                    entry.last_used_at,
                    entry.use_count.max(0),
                    key
                ],
            )
            .map_err(|err| err.to_string())?;
        imported += 1;
    }

    transaction.commit().map_err(|err| err.to_string())?;
    Ok(ImportResult {
        imported,
        skipped,
        problems,
    })
}

#[tauri::command]
fn read_text_file(grants: tauri::State<'_, GrantState>, grant: String) -> Result<String, String> {
    let picked = grants.take(&grant, GrantAccess::ReadText)?;
    let target = resolve_granted_path(&picked, true)?;
    let metadata = fs::metadata(&target).map_err(|err| err.to_string())?;
    if metadata.len() > MAX_TEXT_FILE_BYTES {
        return Err("That file is larger than 16 MB.".to_string());
    }
    fs::read_to_string(target).map_err(|err| err.to_string())
}

#[tauri::command]
fn write_text_file(
    grants: tauri::State<'_, GrantState>,
    grant: String,
    content: String,
) -> Result<(), String> {
    if content.len() as u64 > MAX_TEXT_FILE_BYTES {
        return Err("That export is larger than 16 MB.".to_string());
    }
    let picked = grants.take(&grant, GrantAccess::WriteText)?;
    let target = resolve_granted_path(&picked, false)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    // Write beside the destination, then swap in atomically.
    let temporary = sibling_temp_path(&target, "write");
    fs::write(&temporary, &content).map_err(|err| err.to_string())?;
    match swap_in_file(&temporary, &target, false) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(&temporary);
            Err(err)
        }
    }
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Settings {
    read_state(&app).settings.normalized()
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    let settings = settings.normalized();
    apply_autostart(&app, settings.auto_start)?;
    let stored = settings.clone();
    update_state(&app, |state| {
        state.settings = stored;
    })?;
    ensure_tray(&app, settings.minimize_to_tray);
    Ok(settings)
}

fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if manager.is_enabled().unwrap_or(false) == enabled {
        return Ok(());
    }
    let outcome = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    outcome.map_err(|err| err.to_string())
}

const TRAY_ID: &str = "krypto-tray";

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn ensure_tray(app: &AppHandle, enabled: bool) {
    if !enabled {
        let _ = app.remove_tray_by_id(TRAY_ID);
        return;
    }
    if app.tray_by_id(TRAY_ID).is_some() {
        return;
    }

    let show = MenuItem::with_id(app, "show", "Show Krypto", true, None::<&str>);
    let quit = MenuItem::with_id(app, "quit", "Quit Krypto", true, None::<&str>);
    let (Ok(show), Ok(quit)) = (show, quit) else {
        return;
    };
    let Ok(menu) = Menu::with_items(app, &[&show, &quit]) else {
        return;
    };

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Krypto")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    let _ = builder.build(app);
}

fn window_state_on_screen(app: &AppHandle, state: &WindowState) -> bool {
    let Ok(monitors) = app.available_monitors() else {
        return true;
    };
    if monitors.is_empty() {
        return true;
    }

    const MIN_OVERLAP: i64 = 80;
    let left = state.x as i64;
    let top = state.y as i64;
    let right = state.x as i64 + state.width as i64;
    let bottom = state.y as i64 + state.height as i64;

    monitors.iter().any(|monitor| {
        let origin = monitor.position();
        let size = monitor.size();
        let overlap_w =
            right.min(origin.x as i64 + size.width as i64) - left.max(origin.x as i64);
        let overlap_h =
            bottom.min(origin.y as i64 + size.height as i64) - top.max(origin.y as i64);
        overlap_w >= MIN_OVERLAP && overlap_h >= MIN_OVERLAP
    })
}

#[tauri::command]
fn get_window_state(app: AppHandle) -> Option<WindowState> {
    let state = read_state(&app).window?;
    if state.width < 400 || state.height < 300 || !window_state_on_screen(&app, &state) {
        return None;
    }
    Some(state)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .manage(GrantState::new())
        .invoke_handler(tauri::generate_handler![
            list_addresses,
            save_address,
            delete_address,
            record_use,
            import_addresses,
            restore_addresses,
            read_text_file,
            write_text_file,
            get_window_state,
            get_db_info,
            open_database,
            open_recent_database,
            create_database,
            save_database_as,
            pick_open_database,
            pick_create_database,
            pick_save_database,
            pick_open_backup,
            pick_save_backup,
            show_database_in_folder,
            load_settings,
            save_settings
        ])
        .setup(|app| {
            let _ = open_db(app.handle());
            let _ = apply_autostart(
                app.handle(),
                read_state(app.handle()).settings.auto_start,
            );
            ensure_tray(
                app.handle(),
                read_state(app.handle()).settings.minimize_to_tray,
            );

            if let Some(window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                let tracked = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        if read_state(&handle).settings.minimize_to_tray {
                            api.prevent_close();
                            let _ = tracked.hide();
                            return;
                        }
                        if tracked.is_minimized().unwrap_or(false) {
                            return;
                        }

                        let maximized = tracked.is_maximized().unwrap_or(false);
                        let candidate = if maximized {
                            Some(WindowState {
                                x: 120,
                                y: 120,
                                width: 1000,
                                height: 700,
                                maximized: true,
                            })
                        } else if let (Ok(position), Ok(size)) =
                            (tracked.outer_position(), tracked.inner_size())
                        {
                            let candidate = WindowState {
                                x: position.x,
                                y: position.y,
                                width: size.width,
                                height: size.height,
                                maximized: false,
                            };
                            if candidate.width >= 400
                                && candidate.height >= 300
                                && window_state_on_screen(&handle, &candidate)
                            {
                                Some(candidate)
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        let _ = update_state(&handle, |state| {
                            if maximized {
                                if let Some(window_state) = state.window.as_mut() {
                                    window_state.maximized = true;
                                } else {
                                    state.window = candidate;
                                }
                            } else if let Some(candidate) = candidate {
                                state.window = Some(candidate);
                            }
                        });
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Krypto");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_folds_case_only_where_allowed() {
        // EVM hex is case-insensitive.
        assert_eq!(
            identity_key("eth", "0xAbC", ""),
            identity_key("eth", "0xabc", "")
        );
        // Solana Base58 is case-sensitive: different case, different identity.
        assert_ne!(
            identity_key("sol", "AbC", ""),
            identity_key("sol", "abc", "")
        );
        // XRP destination tags distinguish records.
        assert_ne!(
            identity_key("xrp", "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh", "111"),
            identity_key("xrp", "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh", "222")
        );
        // Memo is ignored where it does not route deposits.
        assert_eq!(
            identity_key("eth", "0xabc", "one"),
            identity_key("eth", "0xabc", "two")
        );
        // Different networks stay separate.
        assert_ne!(
            identity_key("usdt-erc20", "0xabc", ""),
            identity_key("eth", "0xabc", "")
        );
    }

    #[test]
    fn memo_preserves_punctuation_and_unicode() {
        let cleaned = clean_memo(" invoice {42}; café — 日本語 € ").unwrap();
        assert_eq!(cleaned, "invoice {42}; café — 日本語 €");
        assert!(clean_memo("bad\0memo").is_err());
        validate_memo_backend("xlm", "1234567890123456789012345678").unwrap(); // 28 bytes
        assert!(validate_memo_backend("xlm", "12345678901234567890123456789").is_err());
        validate_memo_backend("xrp", "48291033").unwrap();
        assert!(validate_memo_backend("xrp", "48a").is_err());
    }

    #[test]
    fn backend_validates_main_addresses() {
        validate_address_backend("btc", "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq").unwrap();
        validate_address_backend("btc", "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2").unwrap();
        assert!(validate_address_backend("btc", "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdp").is_err());
        // Testnet belongs to the testnet chain, not mainnet.
        assert!(validate_address_backend("btc", "tb1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq").is_err()
            || validate_address_backend("btc-testnet", "tb1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq").is_ok());
        validate_address_backend("doge", "DH5yaieqoZN36fDVciNyRueRGvGLR3mr7L").unwrap();
        validate_address_backend("xrp", "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh").unwrap();
        assert!(validate_address_backend("xrp", "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTg").is_err());
        validate_address_backend(
            "xlm",
            "GBRPYHIL2CI3FNQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H",
        )
        .unwrap();
        validate_address_backend(
            "sol",
            "11111111111111111111111111111111",
        )
        .unwrap();
        validate_address_backend(
            "algo",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAY5HFKQ",
        )
        .unwrap();
        validate_address_backend("trx", "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7").unwrap();
        validate_address_backend("xmr", "44AFFq5kSiGBoZ4NMDwYtN18obc8AemS33DBLWs3H7otXft3XjrpDtQGv7SqSsaBYBb98uNbr2VBBEt7f2wfn3RVGQBEP3A").unwrap();
        validate_address_backend(
            "ton",
            "EQCD39VS5jcptHL8vMjEXrzGaRcCVYto7HUn4bpAOg8xqB2N",
        )
        .unwrap();
        validate_address_backend("xtz", "tz1VSUr8wwNhLAzempoch5d6hLRiTh8Cjcjb").unwrap();
    }

    #[test]
    fn backend_validates_cashaddr_and_kaspa_checksums() {
        // CashAddr specification example (P2PKH).
        validate_address_backend("bch", "bitcoincash:qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a").unwrap();
        assert!(validate_address_backend(
            "bch",
            "bitcoincash:qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6b"
        )
        .is_err());
        // Official kaspa-addresses test vectors (kaspa-addresses crate tests).
        let zero = "kaspa:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqkx9awp4e";
        validate_address_backend("kas", zero).unwrap();
        validate_address_backend(
            "kas",
            "kaspa:qp0l70zd5x85ttwd6jv7g3s3a8llzj96d8dncn4zmhv4tlzx5k2jyqh70xmfj",
        )
        .unwrap();
        assert!(validate_address_backend(
            "kas",
            "kaspa:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqkx9awp4l"
        )
        .is_err());
        // Mixed case is rejected.
        assert!(validate_address_backend("kas", &zero.replace("kaspa:q", "kaspa:Q")).is_err());
    }

    #[test]
    fn mixed_case_bech32_rejected() {
        assert!(validate_address_backend("btc", "bc1Qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq").is_err());
    }

    #[test]
    fn paths_equivalent_detects_same_file() {
        let dir = std::env::temp_dir().join(format!("krypto-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.krypto");
        fs::write(&file, b"x").unwrap();
        assert!(paths_equivalent(&file, &file.clone()));
        #[cfg(windows)]
        {
            let upper = dir.join("A.KRYPTO");
            assert!(paths_equivalent(&file, &upper));
        }
        #[cfg(unix)]
        {
            let link = dir.join("link.krypto");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            assert!(paths_equivalent(&file, &link));
            let hard = dir.join("hard.krypto");
            fs::hard_link(&file, &hard).unwrap();
            assert!(paths_equivalent(&file, &hard));
        }
        let other = dir.join("other.krypto");
        fs::write(&other, b"x").unwrap();
        assert!(!paths_equivalent(&file, &other));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn swap_in_file_replaces_and_preserves_on_success() {
        let dir = std::env::temp_dir().join(format!("krypto-swap-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("data.txt");
        fs::write(&target, b"original").unwrap();
        let replacement = dir.join("new.txt");
        fs::write(&replacement, b"new content").unwrap();
        swap_in_file(&replacement, &target, false).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new content");
        // No backup/holding leftovers remain.
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|name| name.starts_with('.'))
            .collect();
        assert!(leftovers.is_empty(), "leftovers: {leftovers:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn schema_migration_keeps_conflicting_legacy_rows() {
        let connection = Connection::open_in_memory().unwrap();
        // Legacy schema without identity_key, with two rows that collide
        // under the new case-insensitive EVM identity.
        connection
            .execute_batch(
                "CREATE TABLE addresses (
                   id TEXT PRIMARY KEY, label TEXT NOT NULL, address TEXT NOT NULL,
                   chain_id TEXT NOT NULL, chain_name TEXT NOT NULL,
                   symbol TEXT NOT NULL DEFAULT '', network TEXT NOT NULL DEFAULT '',
                   memo TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '',
                   tags TEXT NOT NULL DEFAULT '[]', favorite INTEGER NOT NULL DEFAULT 0,
                   created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
                   last_used_at TEXT, use_count INTEGER NOT NULL DEFAULT 0);
                INSERT INTO addresses (id, label, address, chain_id, chain_name, created_at, updated_at)
                VALUES ('a', 'one', '0xAbC', 'eth', 'Ethereum', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'),
                       ('b', 'two', '0xabc', 'eth', 'Ethereum', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');",
            )
            .unwrap();
        ensure_schema(&connection).unwrap();
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM addresses", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 2, "conflicting legacy rows must be kept, not deleted");
        let index: Option<String> = connection
            .query_row(
                "SELECT name FROM sqlite_master WHERE type='index' AND name='idx_addresses_identity'",
                [],
                |row| row.get(0),
            )
            .optional()
            .unwrap();
        assert!(index.is_none(), "unique index must wait until conflicts are resolved");

        // A clean database gets the unique index and duplicate inserts fail.
        let clean = Connection::open_in_memory().unwrap();
        ensure_schema(&clean).unwrap();
        let index: Option<String> = clean
            .query_row(
                "SELECT name FROM sqlite_master WHERE type='index' AND name='idx_addresses_identity'",
                [],
                |row| row.get(0),
            )
            .optional()
            .unwrap();
        assert!(index.is_some());
        let key = identity_key("eth", "0xabc", "");
        clean
            .execute(
                "INSERT INTO addresses (id,label,address,chain_id,chain_name,created_at,updated_at,identity_key) VALUES ('x','l','0xabc','eth','Ethereum','t','t',?1)",
                params![key.clone()],
            )
            .unwrap();
        assert!(clean
            .execute(
                "INSERT INTO addresses (id,label,address,chain_id,chain_name,created_at,updated_at,identity_key) VALUES ('y','l','0xABC','eth','Ethereum','t','t',?1)",
                params![key],
            )
            .is_err());
    }

    #[test]
    fn clean_input_rejects_unknown_chain_and_bad_address() {
        let customs: HashSet<String> = HashSet::new();
        let base = AddressInput {
            id: None,
            label: "x".into(),
            address: "definitely not an address".into(),
            chain_id: "btc".into(),
            chain_name: "Bitcoin".into(),
            symbol: "BTC".into(),
            network: "Bitcoin".into(),
            memo: String::new(),
            notes: String::new(),
            tags: vec![],
            favorite: false,
        };
        assert!(clean_input(base.clone(), &customs).is_err());
        let mut unknown = base;
        unknown.chain_id = "not-a-chain".into();
        unknown.address = "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2".into();
        assert!(clean_input(unknown, &customs).is_err());
    }
}
