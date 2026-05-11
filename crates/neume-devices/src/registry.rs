//! Device-profile registry.
//!
//! Holds named [`DeviceProfile`]s; supports registering new profiles
//! at runtime, listing what's registered, and walking the `refines`
//! transitive closure to produce a flattened profile via
//! [`compose_profile`].
//!
//! Profiles are loaded from TOML strings via
//! [`profile_from_toml`](crate::profile::profile_from_toml); a
//! directory-tree loader is exposed as [`load_profiles_from_dir`]
//! when the `std::fs` filesystem is available.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};

use crate::profile::{DeviceProfile, ProfileError, compose_profiles, profile_from_toml};

/// Errors raised while interacting with the registry.
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    /// The requested device name isn't registered.
    #[error("unknown device `{0}`")]
    Unknown(String),
    /// A `refines` cycle was detected.
    #[error("device refines-cycle including `{0}`")]
    RefinesCycle(String),
    /// Underlying profile-compose failure.
    #[error(transparent)]
    Profile(#[from] ProfileError),
    /// I/O error while reading a TOML file.
    #[error("device-registry I/O error: {0}")]
    Io(#[from] std::io::Error),
}

static REGISTRY: LazyLock<RwLock<HashMap<String, DeviceProfile>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Register a device profile under its `name` (replacing any
/// previously-registered entry with the same name).
pub fn register_device(profile: DeviceProfile) {
    REGISTRY
        .write()
        .expect("device registry poisoned")
        .insert(profile.name.clone(), profile);
}

/// Return every registered device name in sorted order.
pub fn list_devices() -> Vec<String> {
    let mut names: Vec<String> = REGISTRY
        .read()
        .expect("device registry poisoned")
        .keys()
        .cloned()
        .collect();
    names.sort();
    names
}

/// Look up a single profile by name (uncomposed; refines not
/// resolved). Returns `None` when nothing is registered.
pub fn device(name: &str) -> Option<DeviceProfile> {
    REGISTRY
        .read()
        .expect("device registry poisoned")
        .get(name)
        .cloned()
}

/// Reset the registry to empty. Intended for tests that want
/// isolation; otherwise registrations accumulate across calls.
pub fn clear_registry() {
    REGISTRY.write().expect("device registry poisoned").clear();
}

fn flatten_refines(
    name: &str,
    out: &mut Vec<String>,
    seen: &mut HashSet<String>,
) -> Result<(), RegistryError> {
    if seen.contains(name) {
        return Err(RegistryError::RefinesCycle(name.to_owned()));
    }
    seen.insert(name.to_owned());
    let profile = device(name).ok_or_else(|| RegistryError::Unknown(name.to_owned()))?;
    let parents = profile.refines.clone();
    for parent in &parents {
        flatten_refines(parent, out, seen)?;
    }
    seen.remove(name);
    if !out.iter().any(|n| n == name) {
        out.push(name.to_owned());
    }
    Ok(())
}

/// Resolve a profile by walking its transitive `refines` chain and
/// pushing the chain out left to right under the right-takes-
/// precedence rule. The result inherits each refined ancestor's
/// fields and the leaf wins on per-field conflicts.
pub fn compose_profile(name: &str) -> Result<DeviceProfile, RegistryError> {
    let mut chain: Vec<String> = Vec::new();
    flatten_refines(name, &mut chain, &mut HashSet::new())?;

    let mut composed = device(&chain[0]).ok_or_else(|| RegistryError::Unknown(chain[0].clone()))?;
    for entry in chain.iter().skip(1) {
        let next = device(entry).ok_or_else(|| RegistryError::Unknown(entry.clone()))?;
        composed = compose_profiles(&composed, &next, name, None)?;
    }
    name.clone_into(&mut composed.name);
    composed.refines = Vec::new();
    Ok(composed)
}

/// Derive a slash-separated registry name from a TOML file path
/// rooted at `root_dir`. `_base.toml` segments are kept as-is; the
/// `.toml` extension is stripped.
pub fn profile_name_from_path(root_dir: &Path, file_path: &Path) -> String {
    let rel = file_path
        .strip_prefix(root_dir)
        .unwrap_or(file_path)
        .with_extension("");
    rel.to_string_lossy().replace('\\', "/")
}

/// Walk `root` recursively, load every `*.toml` file, and register
/// it under the slash-separated name derived from its path relative
/// to `root`. Returns the count of profiles loaded.
pub fn load_profiles_from_dir(root: &Path) -> Result<usize, RegistryError> {
    let mut count = 0;
    visit_dir(root, root, &mut count)?;
    Ok(count)
}

fn visit_dir(root: &Path, dir: &Path, count: &mut usize) -> Result<(), RegistryError> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|d| d.path()))
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            visit_dir(root, &path, count)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("toml") {
            let name = profile_name_from_path(root, &path);
            let body = std::fs::read_to_string(&path)?;
            let profile = profile_from_toml(&name, &body)?;
            register_device(profile);
            *count += 1;
        }
    }
    Ok(())
}

/// Serialise registry-mutating tests across the crate so the
/// process-global `REGISTRY` doesn't race between parallel
/// integration test runs.
#[doc(hidden)]
pub fn test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn register_chain() {
        clear_registry();
        register_device(DeviceProfile {
            name: "vendor/_base".into(),
            description: "base profile".into(),
            ..Default::default()
        });
        register_device(DeviceProfile {
            name: "vendor/leaf".into(),
            description: "leaf profile".into(),
            refines: vec!["vendor/_base".into()],
            ..Default::default()
        });
    }

    #[test]
    fn register_and_list_round_trips() {
        let _g = test_lock();
        register_chain();
        let names = list_devices();
        assert!(names.contains(&"vendor/_base".to_string()));
        assert!(names.contains(&"vendor/leaf".to_string()));
    }

    #[test]
    fn compose_profile_walks_refines_chain() {
        let _g = test_lock();
        register_chain();
        let composed = compose_profile("vendor/leaf").unwrap();
        assert_eq!(composed.name, "vendor/leaf");
        assert!(composed.refines.is_empty());
        // The leaf's description wins under take_right semantics.
        assert_eq!(composed.description, "leaf profile");
    }

    #[test]
    fn unknown_device_errors_during_compose() {
        let _g = test_lock();
        clear_registry();
        let err = compose_profile("does-not-exist").unwrap_err();
        assert!(matches!(err, RegistryError::Unknown(_)));
    }

    #[test]
    fn cycle_detection_fires_on_self_loop() {
        let _g = test_lock();
        clear_registry();
        register_device(DeviceProfile {
            name: "a".into(),
            refines: vec!["a".into()],
            ..Default::default()
        });
        let err = compose_profile("a").unwrap_err();
        assert!(matches!(err, RegistryError::RefinesCycle(_)));
    }

    #[test]
    fn profile_name_from_path_strips_root_and_extension() {
        let root = Path::new("/profiles");
        let p = Path::new("/profiles/elektron/digitakt_ii.toml");
        assert_eq!(profile_name_from_path(root, p), "elektron/digitakt_ii");
    }
}
