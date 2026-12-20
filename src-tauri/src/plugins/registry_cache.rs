use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::registry::RegistryPlugin;

const REGISTRY_CACHE_FILE: &str = "plugin_registry_cache.json";
const REGISTRY_CACHE_TTL_SECS: u64 = 12 * 60 * 60;
static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Deserialize)]
struct DiskRegistryCache {
    fetched_at: u64,
    registry_key: String,
    plugins: Vec<RegistryPlugin>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn cache_path(config_dir: &Path) -> PathBuf {
    config_dir.join(REGISTRY_CACHE_FILE)
}

pub fn registry_key(base_url: &str, legacy_url: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("{base_url}\n{legacy_url}").as_bytes())
    )
}

fn is_fresh(fetched_at: u64, now: u64) -> bool {
    now.saturating_sub(fetched_at) <= REGISTRY_CACHE_TTL_SECS
}

fn read_cache(path: &Path) -> Option<DiskRegistryCache> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            log::warn!(
                "Plugin registry cache: failed to read {}: {error}",
                path.display()
            );
            return None;
        }
    };
    match serde_json::from_str(&contents) {
        Ok(cache) => Some(cache),
        Err(error) => {
            log::warn!(
                "Plugin registry cache: invalid cache file {}: {error}",
                path.display()
            );
            None
        }
    }
}

fn write_cache(path: &Path, cache: &DiskRegistryCache) {
    let Some(parent) = path.parent() else {
        return;
    };
    if let Err(error) = fs::create_dir_all(parent) {
        log::warn!(
            "Plugin registry cache: failed to create {}: {error}",
            parent.display()
        );
        return;
    }
    let contents = match serde_json::to_vec(cache) {
        Ok(contents) => contents,
        Err(error) => {
            log::warn!("Plugin registry cache: failed to serialize: {error}");
            return;
        }
    };
    let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary_path =
        path.with_extension(format!("json.{}.{}.tmp", std::process::id(), sequence));
    if let Err(error) = fs::write(&temporary_path, contents) {
        log::warn!(
            "Plugin registry cache: failed to write {}: {error}",
            temporary_path.display()
        );
        return;
    }
    if let Err(error) = fs::rename(&temporary_path, path) {
        // Windows does not replace an existing destination on rename.
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        if let Err(retry_error) = fs::rename(&temporary_path, path) {
            let _ = fs::remove_file(&temporary_path);
            log::warn!(
                "Plugin registry cache: failed to replace {}: {error}; retry failed: {retry_error}",
                path.display()
            );
        }
    }
}

pub fn get_registry(config_dir: &Path, registry_key: &str) -> Option<Vec<RegistryPlugin>> {
    let cache = read_cache(&cache_path(config_dir))?;
    if cache.registry_key != registry_key || !is_fresh(cache.fetched_at, now_unix()) {
        return None;
    }
    Some(cache.plugins)
}

pub fn set_registry(config_dir: &Path, registry_key: &str, plugins: Vec<RegistryPlugin>) {
    write_cache(
        &cache_path(config_dir),
        &DiskRegistryCache {
            fetched_at: now_unix(),
            registry_key: registry_key.to_string(),
            plugins,
        },
    );
}

#[cfg(test)]
#[path = "registry_cache_tests.rs"]
mod tests;
