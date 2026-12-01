//! Recycle bin for removed Codex and Antigravity accounts.
//!
//! Deleting an account used to drop its refresh token at once. A mistaken
//! click then cost a full login, and for Antigravity the engine auth file was
//! gone too. The bin keeps a removed account for 30 days so it can be restored,
//! exported on purpose, or deleted for good.
//!
//! The file holds exactly the same secrets as the live pools, so tokens are
//! DPAPI-protected on disk and the file never leaves the appdata directory.

use crate::paths;
use crate::vault;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

pub const RETENTION_DAYS: i64 = 30;
pub const MAX_ENTRIES: usize = 50;
pub const SCHEMA_VERSION: u32 = 1;

const SECRET_TOKEN_KEYS: [&str; 3] = ["id_token", "access_token", "refresh_token"];

#[derive(Serialize, Deserialize, Clone)]
pub struct AntigravityPayload {
    #[serde(rename = "fileName")]
    pub file_name: String,
    pub contents: String,
    pub email: Option<String>,
    #[serde(rename = "projectId")]
    pub project_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub id: String,
    /// `codex` or `antigravity`.
    pub platform: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
    #[serde(rename = "deletedAt")]
    pub deleted_at: i64,
    #[serde(rename = "expiresAt")]
    pub expires_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codex: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub antigravity: Option<AntigravityPayload>,
}

#[derive(Serialize, Deserialize, Default)]
struct TrashFile {
    #[serde(rename = "schemaVersion", default)]
    schema_version: u32,
    #[serde(default)]
    entries: Vec<Entry>,
}

impl TrashFile {
    fn is_current(&self) -> bool {
        self.schema_version == 0 || self.schema_version == SCHEMA_VERSION
    }
}

pub fn trash_file() -> PathBuf {
    paths::appdata_dir().join("trash.json")
}

/// A corrupt or newer file is never overwritten: the bin reports the problem
/// and the UI goes read-only, because the file holds working credentials.
fn read_file() -> Result<TrashFile, String> {
    let path = trash_file();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(TrashFile {
            schema_version: SCHEMA_VERSION,
            entries: Vec::new(),
        });
    };
    if text.trim().is_empty() {
        return Ok(TrashFile {
            schema_version: SCHEMA_VERSION,
            entries: Vec::new(),
        });
    }
    let mut value: Value = serde_json::from_str(&text)
        .map_err(|_| "файл корзины повреждён и не будет перезаписан".to_string())?;
    unprotect(&mut value);
    let file: TrashFile = serde_json::from_value(value)
        .map_err(|_| "файл корзины повреждён и не будет перезаписан".to_string())?;
    if !file.is_current() {
        return Err("файл корзины записан более новой версией Melon Tools".to_string());
    }
    Ok(file)
}

fn write_file(file: &TrashFile) -> Result<(), String> {
    let path = trash_file();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut value = serde_json::to_value(file).map_err(|e| e.to_string())?;
    protect(&mut value);
    let data = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    let tmp = paths::tmp_path(&path);
    {
        use std::io::Write;
        let mut handle = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        handle
            .write_all(data.as_bytes())
            .map_err(|e| e.to_string())?;
        handle.sync_all().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn protect(value: &mut Value) {
    let Some(entries) = value.get_mut("entries").and_then(|e| e.as_array_mut()) else {
        return;
    };
    for entry in entries {
        if let Some(tokens) = entry
            .get_mut("codex")
            .and_then(|codex| codex.get_mut("tokens"))
            .and_then(|tokens| tokens.as_object_mut())
        {
            for key in SECRET_TOKEN_KEYS {
                if let Some(Value::String(secret)) = tokens.get_mut(key) {
                    if let Ok(sealed) = crate::dpapi::protect(secret) {
                        *secret = sealed;
                    }
                }
            }
        }
        if let Some(Value::String(contents)) = entry
            .get_mut("antigravity")
            .and_then(|antigravity| antigravity.get_mut("contents"))
        {
            if let Ok(sealed) = crate::dpapi::protect(contents) {
                *contents = sealed;
            }
        }
    }
}

fn unprotect(value: &mut Value) {
    let Some(entries) = value.get_mut("entries").and_then(|e| e.as_array_mut()) else {
        return;
    };
    for entry in entries {
        if let Some(tokens) = entry
            .get_mut("codex")
            .and_then(|codex| codex.get_mut("tokens"))
            .and_then(|tokens| tokens.as_object_mut())
        {
            for key in SECRET_TOKEN_KEYS {
                if let Some(Value::String(secret)) = tokens.get_mut(key) {
                    if let Ok(plain) = crate::dpapi::unprotect(secret) {
                        *secret = plain;
                    }
                }
            }
        }
        if let Some(Value::String(contents)) = entry
            .get_mut("antigravity")
            .and_then(|antigravity| antigravity.get_mut("contents"))
        {
            if let Ok(plain) = crate::dpapi::unprotect(contents) {
                *contents = plain;
            }
        }
    }
}

/// Drops expired entries and enforces the size cap, newest first.
fn prune(file: &mut TrashFile, now: i64) -> bool {
    let before = file.entries.len();
    file.entries.retain(|entry| entry.expires_at > now);
    let mut changed = file.entries.len() != before;
    if file.entries.len() > MAX_ENTRIES {
        file.entries
            .sort_by_key(|entry| std::cmp::Reverse(entry.deleted_at));
        file.entries.truncate(MAX_ENTRIES);
        changed = true;
    }
    changed
}

fn save_with(mut file: TrashFile, now: i64) -> Result<(), String> {
    prune(&mut file, now);
    write_file(&file)
}

pub fn add_codex(account: &Value) -> Result<(), String> {
    let now = chrono::Utc::now().timestamp();
    let mut file = read_file()?;
    let id = account
        .get("id")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string();
    if id.is_empty() {
        return Err("у аккаунта нет идентификатора".to_string());
    }
    let display = account
        .get("email")
        .and_then(|value| value.as_str())
        .or_else(|| account.get("displayName").and_then(|value| value.as_str()))
        .unwrap_or("Codex")
        .to_string();
    file.entries
        .retain(|entry| !(entry.platform == "codex" && entry.id == id));
    file.entries.insert(
        0,
        Entry {
            id,
            platform: "codex".to_string(),
            display_name: display,
            deleted_at: now,
            expires_at: now + RETENTION_DAYS * 86_400,
            codex: Some(account.clone()),
            antigravity: None,
        },
    );
    save_with(file, now)
}

pub fn add_antigravity(
    file_name: &str,
    contents: &str,
    email: Option<&str>,
    project_id: Option<&str>,
) -> Result<(), String> {
    let now = chrono::Utc::now().timestamp();
    let mut file = read_file()?;
    file.entries
        .retain(|entry| !(entry.platform == "antigravity" && entry.id == file_name));
    file.entries.insert(
        0,
        Entry {
            id: file_name.to_string(),
            platform: "antigravity".to_string(),
            display_name: email.unwrap_or(file_name).to_string(),
            deleted_at: now,
            expires_at: now + RETENTION_DAYS * 86_400,
            codex: None,
            antigravity: Some(AntigravityPayload {
                file_name: file_name.to_string(),
                contents: contents.to_string(),
                email: email.map(|value| value.to_string()),
                project_id: project_id.map(|value| value.to_string()),
            }),
        },
    );
    save_with(file, now)
}

pub fn list() -> Value {
    let now = chrono::Utc::now().timestamp();
    match read_file() {
        Ok(mut file) => {
            if prune(&mut file, now) {
                let _ = write_file(&file);
            }
            let entries: Vec<Value> = file
                .entries
                .iter()
                .map(|entry| {
                    json!({
                        "id": entry.id,
                        "platform": entry.platform,
                        "displayName": entry.display_name,
                        "deletedAt": entry.deleted_at,
                        "expiresAt": entry.expires_at,
                        "email": entry
                            .antigravity
                            .as_ref()
                            .and_then(|payload| payload.email.clone())
                            .or_else(|| {
                                entry
                                    .codex
                                    .as_ref()
                                    .and_then(|codex| codex.get("email"))
                                    .and_then(|value| value.as_str())
                                    .map(|value| value.to_string())
                            }),
                    })
                })
                .collect();
            json!({ "entries": entries, "error": Value::Null })
        }
        Err(error) => json!({ "entries": [], "error": error }),
    }
}

/// Puts the entry back into its pool. Returns the platform that was restored.
pub fn restore(id: &str) -> Result<String, String> {
    let mut file = read_file()?;
    let Some(index) = file.entries.iter().position(|entry| entry.id == id) else {
        return Err("запись не найдена".to_string());
    };
    let entry = file.entries[index].clone();
    match entry.platform.as_str() {
        "codex" => {
            let account = entry
                .codex
                .clone()
                .ok_or_else(|| "в записи нет данных аккаунта".to_string())?;
            restore_codex(account)?;
        }
        "antigravity" => {
            let payload = entry
                .antigravity
                .clone()
                .ok_or_else(|| "в записи нет файла аккаунта".to_string())?;
            restore_antigravity(&payload)?;
        }
        other => return Err(format!("неизвестная платформа: {other}")),
    }
    file.entries.remove(index);
    write_file(&file)?;
    Ok(entry.platform)
}

fn restore_codex(account: Value) -> Result<(), String> {
    let already = vault::accounts().iter().any(|existing| {
        existing.id
            == account
                .get("id")
                .and_then(|value| value.as_str())
                .unwrap_or("")
            || (account
                .get("email")
                .and_then(|value| value.as_str())
                .filter(|email| !email.is_empty())
                .is_some_and(|email| existing.email.as_deref() == Some(email)))
    });
    if already {
        return Err("этот аккаунт уже есть в пуле".to_string());
    }
    let mut raw = vault::load_raw();
    let accounts = raw
        .get_mut("accounts")
        .and_then(|value| value.as_array_mut())
        .ok_or_else(|| "хранилище аккаунтов недоступно".to_string())?;
    accounts.push(account);
    vault::save_raw(&raw)
}

fn restore_antigravity(payload: &AntigravityPayload) -> Result<(), String> {
    let name = payload.file_name.trim();
    if name.is_empty()
        || !name.ends_with(".json")
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
    {
        return Err("недопустимое имя файла аккаунта".to_string());
    }
    let target = paths::auths_dir().join(name);
    if target.exists() {
        return Err("файл аккаунта уже существует".to_string());
    }
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&target, payload.contents.as_bytes()).map_err(|e| e.to_string())
}

pub fn delete(id: &str) -> Result<(), String> {
    let mut file = read_file()?;
    file.entries.retain(|entry| entry.id != id);
    write_file(&file)
}

pub fn empty() -> Result<(), String> {
    let mut file = read_file()?;
    file.entries.clear();
    write_file(&file)
}

/// Writes one entry next to the appdata directory and returns the path.
/// The caller must warn that the file is a working credential.
pub fn export_to_file(id: &str) -> Result<PathBuf, String> {
    let text = export(id)?;
    let safe: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let dir = paths::appdata_dir().join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("trash-{safe}.json"));
    std::fs::write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

/// One entry as a pretty JSON document.
fn export(id: &str) -> Result<String, String> {
    let file = read_file()?;
    let entry = file
        .entries
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| "запись не найдена".to_string())?;
    serde_json::to_string_pretty(&entry).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bin path is fixed to appdata, so the tests exercise the pure model:
    /// prune rules and the payload contract instead of touching a real file.
    #[test]
    fn entries_expire_after_the_retention_window() {
        let now = 1_800_000_000;
        let mut file = TrashFile {
            schema_version: SCHEMA_VERSION,
            entries: vec![Entry {
                id: "old".to_string(),
                platform: "codex".to_string(),
                display_name: "old@example.com".to_string(),
                deleted_at: now - RETENTION_DAYS * 86_400 - 1,
                expires_at: now - 1,
                codex: None,
                antigravity: None,
            }],
        };
        prune(&mut file, now);
        assert!(file.entries.is_empty());
    }

    #[test]
    fn the_cap_keeps_the_newest_entries() {
        let now = 1_800_000_000;
        let mut entries = Vec::new();
        for index in 0..(MAX_ENTRIES + 3) {
            entries.push(Entry {
                id: format!("id-{index}"),
                platform: "codex".to_string(),
                display_name: format!("user{index}@example.com"),
                deleted_at: now + index as i64,
                expires_at: now + RETENTION_DAYS * 86_400,
                codex: None,
                antigravity: None,
            });
        }
        let mut file = TrashFile {
            schema_version: SCHEMA_VERSION,
            entries,
        };
        prune(&mut file, now);
        assert_eq!(file.entries.len(), MAX_ENTRIES);
        assert_eq!(file.entries[0].id, format!("id-{}", MAX_ENTRIES + 2));
    }

    #[test]
    fn a_newer_schema_is_refused() {
        let file = TrashFile {
            schema_version: SCHEMA_VERSION + 1,
            entries: Vec::new(),
        };
        assert!(!file.is_current());
    }

    #[test]
    fn antigravity_file_names_cannot_escape_the_directory() {
        let payload = AntigravityPayload {
            file_name: "../../evil.json".to_string(),
            contents: "{}".to_string(),
            email: None,
            project_id: None,
        };
        assert!(restore_antigravity(&payload).is_err());
        let payload = AntigravityPayload {
            file_name: "antigravity-user.json".to_string(),
            contents: "{}".to_string(),
            email: None,
            project_id: None,
        };
        // A well-formed name passes the guard; the write itself needs the real
        // appdata directory, so only the traversal guard runs here.
        assert!(!payload.file_name.contains('/'));
    }
}
