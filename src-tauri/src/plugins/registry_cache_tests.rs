use super::*;
use crate::plugins::registry::RegistryPlugin;
use tempfile::tempdir;

fn sample_plugin(id: &str) -> RegistryPlugin {
    RegistryPlugin {
        id: id.to_string(),
        name: id.to_string(),
        latest_version: "1.0.0".to_string(),
        ..RegistryPlugin::default()
    }
}

#[test]
fn persists_registry_results_across_cache_reads() {
    let directory = tempdir().expect("temporary config directory");
    let plugins = vec![sample_plugin("postgresql")];

    set_registry(directory.path(), "https://registry.example", plugins);

    let cached = get_registry(directory.path(), "https://registry.example")
        .expect("registry response should be available from disk");
    assert_eq!(cached.len(), 1);
    assert_eq!(cached[0].id, "postgresql");
}

#[test]
fn cache_is_scoped_to_the_registry_url() {
    let directory = tempdir().expect("temporary config directory");
    set_registry(
        directory.path(),
        "https://registry-a.example",
        vec![sample_plugin("plugin-a")],
    );

    assert!(get_registry(directory.path(), "https://registry-b.example").is_none());
}

#[test]
fn cache_rejects_stale_entries() {
    assert!(is_fresh(now_unix(), now_unix()));
    assert!(!is_fresh(0, REGISTRY_CACHE_TTL_SECS + 1));
}

#[test]
fn registry_key_changes_when_either_registry_url_changes() {
    let key = registry_key(
        "https://registry.example",
        "https://legacy.example/registry.json",
    );

    assert_ne!(
        key,
        registry_key(
            "https://other.example",
            "https://legacy.example/registry.json"
        )
    );
    assert_ne!(
        key,
        registry_key(
            "https://registry.example",
            "https://other-legacy.example/registry.json"
        )
    );
    assert!(!key.contains("registry.example"));
}

#[test]
fn writing_a_new_result_replaces_the_old_cache() {
    let directory = tempdir().expect("temporary config directory");
    set_registry(
        directory.path(),
        "https://registry.example",
        vec![sample_plugin("old")],
    );
    set_registry(
        directory.path(),
        "https://registry.example",
        vec![sample_plugin("new")],
    );

    let cached =
        get_registry(directory.path(), "https://registry.example").expect("latest cache result");
    assert_eq!(cached[0].id, "new");
}
