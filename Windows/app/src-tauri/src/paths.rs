//! Filesystem layout for Melon Tools on Windows.
//!
//! The account vault and gateway directory follow the macOS app's layout under
//! `%APPDATA%\MelonTools` so a vault copied from macOS keeps working.

use std::env;
use std::path::PathBuf;

pub fn appdata_dir() -> PathBuf {
    if let Ok(appdata) = env::var("APPDATA") {
        return PathBuf::from(appdata).join("MelonTools");
    }
    // Development fallback (running the check/build on macOS or Linux).
    PathBuf::from(env::var("HOME").unwrap_or_default())
        .join("Library/Application Support/MelonTools")
}

pub fn gateway_dir() -> PathBuf {
    appdata_dir().join("gateway")
}

pub fn auths_dir() -> PathBuf {
    gateway_dir().join("auths")
}

pub fn config_path() -> PathBuf {
    gateway_dir().join("config.yaml")
}

pub fn log_path() -> PathBuf {
    gateway_dir().join("gateway.log")
}

pub fn pid_path() -> PathBuf {
    gateway_dir().join("gateway.pid")
}

pub fn vault_path() -> PathBuf {
    appdata_dir().join("codex").join("accounts.json")
}

pub fn settings_path() -> PathBuf {
    appdata_dir().join("settings.json")
}

/// Portable model-source definitions (shared with the macOS layout).
#[allow(dead_code)]
pub fn model_sources_path() -> PathBuf {
    appdata_dir().join("model-sources.json")
}

/// Timestamp of the last successful backup export.
#[allow(dead_code)]
pub fn backup_state_path() -> PathBuf {
    appdata_dir().join("backup-state.json")
}

/// Default export directory: `%USERPROFILE%\Downloads`, with the appdata
/// directory as the last-resort fallback when the profile is unknown.
pub fn downloads_dir() -> PathBuf {
    if let Ok(profile) = env::var("USERPROFILE") {
        if !profile.trim().is_empty() {
            return PathBuf::from(profile).join("Downloads");
        }
    }
    if let Ok(home) = env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join("Downloads");
        }
    }
    appdata_dir()
}

pub fn codex_home() -> PathBuf {
    if let Ok(profile) = env::var("USERPROFILE") {
        return PathBuf::from(profile).join(".codex");
    }
    PathBuf::from(env::var("HOME").unwrap_or_default()).join(".codex")
}

pub fn codex_auth_path() -> PathBuf {
    codex_home().join("auth.json")
}

// MARK: - Local AI Storage Paths (%LOCALAPPDATA%\MelonTools or fallback)

/// Root directory for Local AI models and runtime: `%LOCALAPPDATA%\MelonTools` on Windows,
/// or `~/Library/Application Support/MelonTools` on macOS/fallback.
pub fn local_ai_root_dir() -> PathBuf {
    if let Ok(local_appdata) = env::var("LOCALAPPDATA") {
        if !local_appdata.trim().is_empty() {
            return PathBuf::from(local_appdata).join("MelonTools");
        }
    }
    appdata_dir()
}

pub fn local_models_dir() -> PathBuf {
    local_ai_root_dir().join("models")
}

pub fn local_downloads_dir() -> PathBuf {
    local_ai_root_dir().join("downloads")
}

pub fn local_runtime_dir() -> PathBuf {
    local_ai_root_dir().join("runtime")
}

pub fn local_metadata_dir() -> PathBuf {
    local_ai_root_dir().join("metadata")
}

pub fn local_logs_dir() -> PathBuf {
    local_ai_root_dir().join("logs")
}

pub fn models_registry_path() -> PathBuf {
    local_metadata_dir().join("models.json")
}

pub fn storage_settings_path() -> PathBuf {
    local_metadata_dir().join("storage_settings.json")
}

pub fn llama_server_exe_path() -> PathBuf {
    if cfg!(windows) {
        local_runtime_dir().join("llama-server.exe")
    } else {
        local_runtime_dir().join("llama-server")
    }
}

/// YAML wants forward slashes: backslashes are escape characters.
pub fn yaml_path(p: &std::path::Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// A unique temporary sibling for atomic writes: two concurrent writers of
/// the same file must not share one tmp path — the rename would publish the
/// wrong content and the other writer would fail on a missing file.
/// Move an unreadable store aside instead of letting the next save overwrite
/// it. Returns the quarantined path when a file was moved.
pub fn quarantine(path: &std::path::Path) -> Option<PathBuf> {
    if !path.exists() {
        return None;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = path
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| "store".to_string());
    let dir = path
        .parent()
        .map(|parent| parent.to_path_buf())
        .unwrap_or_default();
    prune_quarantine(&dir, &name);
    // The same broken bytes are quarantined once: an app that cannot read its
    // store must not stack identical credential copies on every launch.
    if let Ok(data) = std::fs::read(path) {
        if let Some(existing) = quarantine_siblings(&dir, &name)
            .into_iter()
            .find(|candidate| {
                std::fs::read(candidate)
                    .map(|other| other == data)
                    .unwrap_or(false)
            })
        {
            // A locked file must not hide the copy that already exists.
            let _ = std::fs::remove_file(path);
            return Some(existing);
        }
    }
    let target = path.with_file_name(format!("{name}.corrupt-{stamp}"));
    std::fs::rename(path, &target).ok()?;
    Some(target)
}

/// Quarantined copies of one store, newest first.
fn quarantine_siblings(dir: &std::path::Path, name: &str) -> Vec<PathBuf> {
    let prefix = format!("{name}.corrupt-");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<(PathBuf, std::time::SystemTime)> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.starts_with(&prefix) {
                return None;
            }
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((entry.path(), modified))
        })
        .collect();
    found.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    found.into_iter().map(|(path, _)| path).collect()
}

/// Quarantines hold every account token, so unbounded growth is a
/// data-retention problem, not just disk usage: keep five copies and drop
/// anything older than 30 days.
fn prune_quarantine(dir: &std::path::Path, name: &str) {
    let cutoff = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(30 * 24 * 3600))
        .unwrap_or(std::time::UNIX_EPOCH);
    for (index, path) in quarantine_siblings(dir, name).into_iter().enumerate() {
        let stale = std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .map(|modified| modified < cutoff)
            .unwrap_or(false);
        if index >= 5 || stale {
            std::fs::remove_file(path).ok();
        }
    }
}

pub fn tmp_path(path: &std::path::Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let tick = COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = path
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| "tmp".to_string());
    path.with_file_name(format!(".{}.{}.{}.tmp", name, std::process::id(), tick))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "melon-paths-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &std::path::Path, contents: &str, modified: std::time::SystemTime) {
        std::fs::write(path, contents).unwrap();
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }

    #[test]
    fn quarantine_keeps_one_copy_of_identical_bytes() {
        let dir = temp_dir();
        let store = dir.join("accounts.json");
        touch(&store, "{\"broken\":true}", std::time::SystemTime::now());
        let first = quarantine(&store).unwrap();

        touch(&store, "{\"broken\":true}", std::time::SystemTime::now());
        let second = quarantine(&store).unwrap();

        assert_eq!(first, second);
        assert!(first.exists());
        assert!(!store.exists());
        let copies = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .count();
        assert_eq!(copies, 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn quarantine_keeps_five_newest_copies() {
        let dir = temp_dir();
        let now = std::time::SystemTime::now();
        for index in 0..7u64 {
            let path = dir.join(format!("accounts.json.corrupt-{index}"));
            touch(
                &path,
                &format!("{{\"copy\":{index}}}"),
                now - std::time::Duration::from_secs((7 - index) * 60),
            );
        }

        prune_quarantine(&dir, "accounts.json");

        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        left.sort();
        assert_eq!(
            left,
            vec![
                "accounts.json.corrupt-2",
                "accounts.json.corrupt-3",
                "accounts.json.corrupt-4",
                "accounts.json.corrupt-5",
                "accounts.json.corrupt-6",
            ]
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn quarantine_drops_copies_older_than_thirty_days() {
        let dir = temp_dir();
        let old = dir.join("accounts.json.corrupt-1");
        let fresh = dir.join("accounts.json.corrupt-2");
        let now = std::time::SystemTime::now();
        touch(
            &old,
            "{}",
            now - std::time::Duration::from_secs(31 * 24 * 3600),
        );
        touch(&fresh, "{}", now);

        prune_quarantine(&dir, "accounts.json");

        assert!(!old.exists());
        assert!(fresh.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn quarantine_of_a_missing_file_is_a_noop() {
        let dir = temp_dir();
        assert!(quarantine(&dir.join("accounts.json")).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
