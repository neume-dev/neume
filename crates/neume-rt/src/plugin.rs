//! CLAP plugin discovery via `clack-host`.
//!
//! This module covers the loading + descriptor side of CLAP plugin
//! hosting: discover `.clap` dylibs on a search path, load each via
//! `clack_host::entry::PluginEntry`, read every plugin descriptor
//! the entry's factory exposes, and surface the results as typed
//! [`PluginDescriptor`] values.
//!
//! Loading a CLAP dylib runs arbitrary C-ABI code via `dlopen`; the
//! [`load_entry`] / [`scan_directory`] entry-points are accordingly
//! marked `unsafe`.
//!
//! The audio-thread integration (instance creation with a host
//! handler, audio buffer wiring, per-block process call) is its own
//! focused next step; the clack-host 0.1 API surface around
//! `PluginInstance::new`, `AudioPortBuffer`, and
//! `StartedPluginAudioProcessor::process` needs a careful pass to
//! avoid the kind of half-correct boilerplate that would silently
//! corrupt audio buffers under load.

// CLAP plugin loading is unavoidably FFI-heavy: every `load_entry`
// call crosses the safe / unsafe boundary by `dlopen`-ing arbitrary
// C code and calling its entry symbol. The workspace bans
// `unsafe_code` by default; this module opts out at the file level
// because the abstraction it provides _is_ wrapping unsafe FFI.
#![allow(unsafe_code)]

use std::ffi::CStr;
use std::path::{Path, PathBuf};

use clack_host::entry::PluginEntry;
use clack_host::factory::plugin::PluginFactory;

/// Errors raised by the plugin loader.
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    /// `dlopen` (or the platform equivalent) failed for the path.
    #[error("could not load CLAP dylib at {path}: {source}")]
    Load {
        /// Path that was attempted.
        path: PathBuf,
        /// Inner clack-host error.
        #[source]
        source: clack_host::entry::PluginEntryError,
    },
    /// Plugin descriptor field was not valid UTF-8.
    #[error("plugin descriptor field is not utf-8")]
    NonUtf8,
    /// I/O error walking a search directory.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Plugin descriptor metadata captured at load time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDescriptor {
    /// Stable plugin id (e.g. `org.surge-synth-team.surge-xt`).
    pub id: String,
    /// Human-readable plugin name.
    pub name: String,
    /// Vendor name.
    pub vendor: String,
    /// Plugin version string.
    pub version: String,
    /// Plugin description (free-form).
    pub description: String,
    /// Feature tags declared by the plugin (e.g. `synthesizer`,
    /// `stereo`, `instrument`).
    pub features: Vec<String>,
    /// Path the dylib was loaded from.
    pub path: PathBuf,
}

/// Load a CLAP entry from `path` and return descriptors for every
/// plugin the entry exposes.
///
/// # Safety
///
/// `path` must point to a trusted CLAP plugin dylib. The process
/// loads it via `dlopen` (or the platform equivalent) and calls its
/// `clap_entry` symbol; arbitrary C code runs in the host process.
pub unsafe fn load_entry(path: impl AsRef<Path>) -> Result<Vec<PluginDescriptor>, PluginError> {
    let path = path.as_ref().to_owned();
    let entry = unsafe { PluginEntry::load(&path) }.map_err(|e| PluginError::Load {
        path: path.clone(),
        source: e,
    })?;
    let Some(factory) = entry.get_factory::<PluginFactory>() else {
        return Ok(Vec::new());
    };
    let count = factory.plugin_count() as usize;
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        if let Some(raw) = factory.plugin_descriptor(index as u32) {
            out.push(PluginDescriptor {
                id: cstr_to_string(raw.id())?,
                name: cstr_to_string(raw.name())?,
                vendor: cstr_to_string(raw.vendor())?,
                version: cstr_to_string(raw.version())?,
                description: cstr_to_string(raw.description())?,
                features: raw
                    .features()
                    .filter_map(|cstr| cstr.to_str().ok().map(str::to_owned))
                    .collect(),
                path: path.clone(),
            });
        }
    }
    Ok(out)
}

/// Walk `root` recursively and load every `.clap` plugin file. Each
/// loaded entry contributes one or more descriptors to the returned
/// vec; load failures on individual files are surfaced as `Err`
/// entries so the caller can decide whether to surface or silence
/// them.
///
/// # Safety
///
/// Every `.clap` file under `root` is loaded via `dlopen`, so the
/// caller must trust the search root.
pub unsafe fn scan_directory(
    root: impl AsRef<Path>,
) -> Result<Vec<Result<PluginDescriptor, PluginError>>, PluginError> {
    let root = root.as_ref().to_owned();
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let read = std::fs::read_dir(&dir);
        let read = match read {
            Ok(r) => r,
            Err(e) => return Err(PluginError::Io(e)),
        };
        for entry in read.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().and_then(|s| s.to_str()) != Some("clap") {
                continue;
            }
            match unsafe { load_entry(&p) } {
                Ok(descs) => {
                    for d in descs {
                        out.push(Ok(d));
                    }
                }
                Err(e) => out.push(Err(e)),
            }
        }
    }
    Ok(out)
}

/// The default search paths a host should walk for CLAP plugins on
/// each platform. Order matters: per-user paths come before system
/// paths so user-installed plugins shadow system ones.
#[must_use]
pub fn default_search_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        #[cfg(target_os = "macos")]
        out.push(h.join("Library/Audio/Plug-Ins/CLAP"));
        #[cfg(target_os = "linux")]
        out.push(h.join(".clap"));
        #[cfg(target_os = "windows")]
        out.push(h.join("AppData/Local/Programs/Common/CLAP"));
        let _ = h;
    }
    #[cfg(target_os = "macos")]
    out.push(PathBuf::from("/Library/Audio/Plug-Ins/CLAP"));
    #[cfg(target_os = "linux")]
    {
        out.push(PathBuf::from("/usr/lib/clap"));
        out.push(PathBuf::from("/usr/local/lib/clap"));
    }
    #[cfg(target_os = "windows")]
    out.push(PathBuf::from("C:/Program Files/Common Files/CLAP"));
    out
}

fn cstr_to_string(c: Option<&CStr>) -> Result<String, PluginError> {
    match c {
        Some(s) => s.to_str().map(str::to_owned).map_err(|_| PluginError::NonUtf8),
        None => Ok(String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_search_paths_non_empty() {
        let paths = default_search_paths();
        assert!(!paths.is_empty(), "platform search paths are empty");
    }

    /// Load a CLAP plugin from the path given by
    /// `NEUME_TEST_CLAP_PATH`, if set. CI without a real CLAP plugin
    /// available will skip; local developers point it at e.g. a
    /// Surge XT install at
    /// `/Library/Audio/Plug-Ins/CLAP/Surge XT.clap`.
    #[test]
    fn load_entry_if_env_path_set() {
        let Ok(path) = std::env::var("NEUME_TEST_CLAP_PATH") else {
            eprintln!("skipping: NEUME_TEST_CLAP_PATH not set");
            return;
        };
        let descs = unsafe { load_entry(&path) }.expect("load CLAP plugin");
        assert!(!descs.is_empty(), "no descriptors at {path}");
        for d in descs {
            assert!(!d.id.is_empty(), "empty id for descriptor in {path}");
        }
    }

    #[test]
    fn scan_nonexistent_directory_errors_or_yields_empty() {
        let path = std::env::temp_dir().join("neume-clap-scan-nonexistent");
        let _ = std::fs::remove_dir_all(&path);
        let r = unsafe { scan_directory(&path) };
        // Either an IO error or an empty result; both are fine.
        match r {
            Ok(v) => assert!(v.is_empty()),
            Err(PluginError::Io(_)) => {}
            Err(other) => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn scan_empty_directory_returns_empty() {
        let path = std::env::temp_dir().join("neume-clap-scan-empty");
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let v = unsafe { scan_directory(&path) }.unwrap();
        assert!(v.is_empty());
        let _ = std::fs::remove_dir_all(&path);
    }
}
