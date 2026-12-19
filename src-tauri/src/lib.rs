use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Row};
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
        self.custom_chains = self
            .custom_chains
            .into_iter()
            .filter_map(|chain| {
                let name = sanitize_text(&chain.name, 48);
                if name.is_empty() {
                    return None;
                }
                Some(CustomChain {
                    id: sanitize_id(&chain.id),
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

fn write_state(app: &AppHandle, state: &Persisted) -> Result<(), String> {
    let path = state_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let text = serde_json::to_string_pretty(state).map_err(|err| err.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text).map_err(|err| err.to_string())?;
    fs::rename(temporary, path).map_err(|err| err.to_string())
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
    let mut state = read_state(app);
    state.db_path = Some(text.clone());
    state
        .recent_files
        .retain(|entry| path_text(Path::new(entry)) != text);
    state.recent_files.insert(0, text);
    state.recent_files.truncate(5);
    write_state(app, &state)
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
             CREATE UNIQUE INDEX IF NOT EXISTS idx_addresses_unique
               ON addresses(chain_id, lower(address));",
        )
        .map_err(|err| err.to_string())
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
        .execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = NORMAL;")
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
    let check: String = connection
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(|_| "That database could not be read.".to_string())?;
    if check != "ok" {
        return Err("That database appears to be damaged.".to_string());
    }
    Ok(())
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

#[tauri::command]
fn open_database(app: AppHandle, path: String) -> Result<DbInfo, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Choose a Krypto file to open.".to_string());
    }
    let target = PathBuf::from(trimmed);
    validate_database(&target)?;
    remember_db(&app, &target)?;
    build_db_info(&app)
}

#[tauri::command]
fn create_database(app: AppHandle, path: String) -> Result<DbInfo, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Choose where to create the file.".to_string());
    }
    let target = PathBuf::from(trimmed);
    if target.exists() {
        return Err("That file already exists. Choose a new name.".to_string());
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let connection = Connection::open(&target).map_err(|err| err.to_string())?;
    connection
        .execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = NORMAL;")
        .map_err(|err| err.to_string())?;
    ensure_schema(&connection)?;
    drop(connection);
    remember_db(&app, &target)?;
    build_db_info(&app)
}

#[tauri::command]
fn save_database_as(app: AppHandle, path: String) -> Result<DbInfo, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Choose where to save the file.".to_string());
    }
    let source = resolve_db_path(&app)?;
    if !source.exists() {
        return Err("The current file is missing, so there is nothing to save.".to_string());
    }
    let target = PathBuf::from(trimmed);
    if target == source {
        return build_db_info(&app);
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    if target.exists() {
        fs::remove_file(&target).map_err(|err| err.to_string())?;
    }
    let connection = Connection::open(&source).map_err(|err| err.to_string())?;
    let quoted = target.to_string_lossy().replace('\'', "''");
    connection
        .execute_batch(&format!("VACUUM INTO '{quoted}'"))
        .map_err(|err| err.to_string())?;
    drop(connection);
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

fn duplicate_label(
    connection: &Connection,
    chain_id: &str,
    address: &str,
    excluding: Option<&str>,
) -> Result<Option<String>, String> {
    let mut statement = connection
        .prepare(
            "SELECT label FROM addresses
             WHERE chain_id = ?1 AND lower(address) = lower(?2) AND id <> ?3
             LIMIT 1",
        )
        .map_err(|err| err.to_string())?;
    statement
        .query_row(params![chain_id, address, excluding.unwrap_or("")], |row| {
            row.get::<_, String>(0)
        })
        .optional()
        .map_err(|err| err.to_string())
}

fn clean_input(input: AddressInput) -> Result<AddressInput, String> {
    let address = input.address.trim().to_string();
    if address.is_empty() {
        return Err("Enter an address before saving.".to_string());
    }
    if address.len() > 200 {
        return Err("That address is longer than 200 characters.".to_string());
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
        memo: sanitize_text(&input.memo, 200),
        notes: input.notes.chars().take(2000).collect::<String>().trim().to_string(),
        tags: clean_tags(input.tags),
        favorite: input.favorite,
    })
}

fn insert_address(connection: &Connection, input: AddressInput, id: &str) -> Result<(), String> {
    let now = now_iso();
    let tags = serde_json::to_string(&input.tags).map_err(|err| err.to_string())?;
    connection
        .execute(
            "INSERT INTO addresses
             (id, label, address, chain_id, chain_name, symbol, network, memo, notes, tags, favorite, created_at, updated_at, last_used_at, use_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12, NULL, 0)",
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
                now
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
    let input = clean_input(input)?;
    let connection = open_db(&app)?;

    if let Some(id) = input.id.clone() {
        if get_address(&connection, &id)?.is_none() {
            return Err("That saved address no longer exists.".to_string());
        }
        if let Some(label) = duplicate_label(&connection, &input.chain_id, &input.address, Some(&id))? {
            return Err(format!("This address is already saved as “{label}”."));
        }
        let tags = serde_json::to_string(&input.tags).map_err(|err| err.to_string())?;
        let now = now_iso();
        connection
            .execute(
                "UPDATE addresses SET label = ?1, address = ?2, chain_id = ?3, chain_name = ?4,
                 symbol = ?5, network = ?6, memo = ?7, notes = ?8, tags = ?9, favorite = ?10,
                 updated_at = ?11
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
                    id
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

    if let Some(label) = duplicate_label(&connection, &input.chain_id, &input.address, None)? {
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
    let mut connection = open_db(&app)?;
    let transaction = connection.transaction().map_err(|err| err.to_string())?;
    let mut imported = 0u32;
    let mut skipped = 0u32;

    for entry in entries {
        let input = match clean_input(entry) {
            Ok(input) => input,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let id = Uuid::new_v4().to_string();
        let now = now_iso();
        let tags = serde_json::to_string(&input.tags).map_err(|err| err.to_string())?;
        let changed = transaction
            .execute(
                "INSERT OR IGNORE INTO addresses
                 (id, label, address, chain_id, chain_name, symbol, network, memo, notes, tags, favorite, created_at, updated_at, last_used_at, use_count)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12, NULL, 0)",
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
                    now
                ],
            )
            .map_err(|err| err.to_string())?;
        if changed > 0 {
            imported += 1;
        } else {
            skipped += 1;
        }
    }

    transaction.commit().map_err(|err| err.to_string())?;
    Ok(ImportResult { imported, skipped })
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    let metadata = fs::metadata(&path).map_err(|err| err.to_string())?;
    if metadata.len() > 32 * 1024 * 1024 {
        return Err("That file is larger than 32 MB.".to_string());
    }
    fs::read_to_string(path).map_err(|err| err.to_string())
}

#[tauri::command]
fn write_text_file(path: String, content: String) -> Result<(), String> {
    let target = PathBuf::from(path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    fs::write(target, content).map_err(|err| err.to_string())
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Settings {
    read_state(&app).settings.normalized()
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    let settings = settings.normalized();
    apply_autostart(&app, settings.auto_start)?;
    let mut state = read_state(&app);
    state.settings = settings.clone();
    write_state(&app, &state)?;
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
        .invoke_handler(tauri::generate_handler![
            list_addresses,
            save_address,
            delete_address,
            record_use,
            import_addresses,
            read_text_file,
            write_text_file,
            get_window_state,
            get_db_info,
            open_database,
            create_database,
            save_database_as,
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
                        let mut state = read_state(&handle);
                        if maximized {
                            if let Some(window_state) = state.window.as_mut() {
                                window_state.maximized = true;
                            } else {
                                state.window = Some(WindowState {
                                    x: 120,
                                    y: 120,
                                    width: 1000,
                                    height: 700,
                                    maximized: true,
                                });
                            }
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
                                state.window = Some(candidate);
                            }
                        }
                        let _ = write_state(&handle, &state);
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Krypto");
}
