//! Device-profile registry.
//!
//! Holds named [`DeviceProfile`]s; supports registering profiles,
//! listing them, and walking the `refines` transitive closure to
//! produce a flattened profile. A registry is an ordinary owned value
//! so each runtime and test gets isolated profile state.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::profile::{DeviceProfile, ProfileError, compose_profiles, profile_from_toml};

/// Errors raised while interacting with a registry.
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

/// Runtime-owned collection of named device profiles.
#[derive(Clone, Debug, Default)]
pub struct DeviceRegistry {
    profiles: HashMap<String, DeviceProfile>,
}

impl DeviceRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a device profile under its `name`, replacing any
    /// existing entry with the same name.
    pub fn register(&mut self, profile: DeviceProfile) {
        self.profiles.insert(profile.name.clone(), profile);
    }

    /// Return every registered device name in sorted order.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.profiles.keys().cloned().collect();
        names.sort();
        names
    }

    /// Look up a single uncomposed profile by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&DeviceProfile> {
        self.profiles.get(name)
    }

    fn flatten_refines(
        &self,
        name: &str,
        out: &mut Vec<String>,
        seen: &mut HashSet<String>,
    ) -> Result<(), RegistryError> {
        if seen.contains(name) {
            return Err(RegistryError::RefinesCycle(name.to_owned()));
        }
        seen.insert(name.to_owned());
        let profile = self
            .get(name)
            .ok_or_else(|| RegistryError::Unknown(name.to_owned()))?;
        for parent in &profile.refines {
            self.flatten_refines(parent, out, seen)?;
        }
        seen.remove(name);
        if !out.iter().any(|entry| entry == name) {
            out.push(name.to_owned());
        }
        Ok(())
    }

    /// Resolve a profile by composing its transitive `refines` chain
    /// from ancestors to leaf under the right-takes-precedence rule.
    pub fn compose(&self, name: &str) -> Result<DeviceProfile, RegistryError> {
        let mut chain = Vec::new();
        self.flatten_refines(name, &mut chain, &mut HashSet::new())?;

        let mut composed = self
            .get(&chain[0])
            .cloned()
            .ok_or_else(|| RegistryError::Unknown(chain[0].clone()))?;
        for entry in chain.iter().skip(1) {
            let next = self
                .get(entry)
                .ok_or_else(|| RegistryError::Unknown(entry.clone()))?;
            composed = compose_profiles(&composed, next, name, None)?;
        }
        name.clone_into(&mut composed.name);
        composed.refines.clear();
        Ok(composed)
    }

    /// Walk `root` recursively, load every `*.toml` file, and register
    /// it under the slash-separated name derived from its relative
    /// path. Returns the count of profiles loaded.
    pub fn load_dir(&mut self, root: &Path) -> Result<usize, RegistryError> {
        let mut count = 0;
        self.visit_dir(root, root, &mut count)?;
        Ok(count)
    }

    fn visit_dir(
        &mut self,
        root: &Path,
        dir: &Path,
        count: &mut usize,
    ) -> Result<(), RegistryError> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|entry| entry.ok().map(|item| item.path()))
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                self.visit_dir(root, &path, count)?;
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("toml") {
                let name = profile_name_from_path(root, &path);
                let body = std::fs::read_to_string(&path)?;
                let profile = profile_from_toml(&name, &body)?;
                self.register(profile);
                *count += 1;
            }
        }
        Ok(())
    }
}

/// Derive a slash-separated registry name from a TOML file path
/// rooted at `root_dir`. The `.toml` extension is stripped.
#[must_use]
pub fn profile_name_from_path(root_dir: &Path, file_path: &Path) -> String {
    let rel = file_path
        .strip_prefix(root_dir)
        .unwrap_or(file_path)
        .with_extension("");
    rel.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn populated_registry() -> DeviceRegistry {
        let mut registry = DeviceRegistry::new();
        registry.register(DeviceProfile {
            name: "vendor/_base".into(),
            description: "base profile".into(),
            ..Default::default()
        });
        registry.register(DeviceProfile {
            name: "vendor/leaf".into(),
            description: "leaf profile".into(),
            refines: vec!["vendor/_base".into()],
            ..Default::default()
        });
        registry
    }

    #[test]
    fn register_and_list_round_trips() {
        let registry = populated_registry();
        let names = registry.names();
        assert!(names.contains(&"vendor/_base".to_string()));
        assert!(names.contains(&"vendor/leaf".to_string()));
    }

    #[test]
    fn compose_walks_refines_chain() {
        let registry = populated_registry();
        let composed = registry.compose("vendor/leaf").unwrap();
        assert_eq!(composed.name, "vendor/leaf");
        assert!(composed.refines.is_empty());
        assert_eq!(composed.description, "leaf profile");
    }

    #[test]
    fn unknown_device_errors_during_compose() {
        let registry = DeviceRegistry::new();
        let err = registry.compose("does-not-exist").unwrap_err();
        assert!(matches!(err, RegistryError::Unknown(_)));
    }

    #[test]
    fn cycle_detection_fires_on_self_loop() {
        let mut registry = DeviceRegistry::new();
        registry.register(DeviceProfile {
            name: "a".into(),
            refines: vec!["a".into()],
            ..Default::default()
        });
        let err = registry.compose("a").unwrap_err();
        assert!(matches!(err, RegistryError::RefinesCycle(_)));
    }

    #[test]
    fn profile_name_from_path_strips_root_and_extension() {
        let root = Path::new("/profiles");
        let path = Path::new("/profiles/elektron/digitakt_ii.toml");
        assert_eq!(profile_name_from_path(root, path), "elektron/digitakt_ii");
    }
}
