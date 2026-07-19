//! CLAP and VST3 plugin discovery.
//!
//! This module enumerates plugin descriptors from both major
//! cross-platform audio plugin formats:
//!
//! * **CLAP** via `clack-host`. Each `.clap` dylib is opened with
//!   `PluginEntry::load`; every descriptor the entry's factory
//!   exposes becomes a [`PluginDescriptor`] with [`PluginFormat::Clap`].
//! * **VST3** via the `vst3` raw bindings + `libloading`. Each
//!   `.vst3` bundle is opened via the platform dlopen equivalent;
//!   the `GetPluginFactory` C-ABI symbol returns an `IPluginFactory`
//!   whose `countClasses` / `getClassInfo` methods walk every plugin
//!   class in the file. Audio-module classes become
//!   [`PluginDescriptor`]s with [`PluginFormat::Vst3`].
//!
//! Loading any plugin dylib runs arbitrary C-ABI code via dlopen;
//! the [`clap_load_entry`] / [`vst3_load_entry`] / `scan_*`
//! entry-points are accordingly marked `unsafe`.
//!
//! The audio-thread integration (instance creation with a host
//! handler, audio buffer wiring, per-block process call) is its own
//! focused next step. Both clack-host 0.1 and the vst3 0.3 bindings
//! expose enough surface to wire it up; doing so before the audio
//! thread refactor lands risks half-correct boilerplate that would
//! silently corrupt audio buffers under load.

// Plugin loading is unavoidably FFI-heavy: every `*_load_entry`
// call crosses the safe / unsafe boundary by dlopen-ing arbitrary
// C code and calling its entry symbol. The workspace bans
// `unsafe_code` by default; this module opts out at the file level
// because the abstraction it provides _is_ wrapping unsafe FFI.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};

use clack_host::entry::PluginEntry;
use clack_host::factory::plugin::PluginFactory;
use vst3::ComPtr;
use vst3::Steinberg::{IPluginFactory, IPluginFactoryTrait, PClassInfo, PFactoryInfo, kResultOk};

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
    /// Loading a VST3 bundle failed.
    #[error("could not load VST3 bundle at {path}: {message}")]
    Vst3Load {
        /// Path that was attempted.
        path: PathBuf,
        /// Free-form reason.
        message: String,
    },
    /// Plugin descriptor field was not valid UTF-8.
    #[error("plugin descriptor field is not utf-8")]
    NonUtf8,
    /// I/O error walking a search directory.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Which plugin format the descriptor describes.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum PluginFormat {
    /// CLAP plugin format.
    Clap,
    /// VST3 plugin format.
    Vst3,
}

/// Plugin descriptor metadata captured at load time. The same struct
/// type is produced for both CLAP and VST3 plugins; the `format`
/// field distinguishes them and `features` / `category` carry
/// format-specific tag strings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDescriptor {
    /// Format the descriptor came from.
    pub format: PluginFormat,
    /// Stable plugin id. For CLAP this is the `id` field (e.g.
    /// `org.surge-synth-team.surge-xt`); for VST3 the printable
    /// hex of the 16-byte class UID.
    pub id: String,
    /// Human-readable plugin name.
    pub name: String,
    /// Vendor name.
    pub vendor: String,
    /// Plugin version string. VST3 1.0 doesn't carry a version on
    /// `PClassInfo` so this is empty for VST3 plugins.
    pub version: String,
    /// Free-form description. For CLAP this is the `description`
    /// field; for VST3 it is the `category` (e.g. `Audio Module
    /// Class`, `Fx|Delay`).
    pub description: String,
    /// Feature tags declared by the plugin (e.g. `synthesizer`,
    /// `stereo`, `instrument`). CLAP only.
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
pub unsafe fn clap_load_entry(
    path: impl AsRef<Path>,
) -> Result<Vec<PluginDescriptor>, PluginError> {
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
                format: PluginFormat::Clap,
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

/// Load a VST3 bundle (a directory whose name ends in `.vst3` on
/// macOS / Linux, a `.vst3` dylib on Windows) and return descriptors
/// for every plugin class the bundle exposes.
///
/// # Safety
///
/// `path` must point to a trusted VST3 bundle. The process loads the
/// inner dylib via `libloading::Library::new` and calls its
/// `GetPluginFactory` C-ABI symbol; arbitrary C++ code runs in the
/// host process.
pub unsafe fn vst3_load_entry(
    path: impl AsRef<Path>,
) -> Result<Vec<PluginDescriptor>, PluginError> {
    let path = path.as_ref().to_owned();
    let dylib_path = vst3_bundle_binary(&path).ok_or_else(|| PluginError::Vst3Load {
        path: path.clone(),
        message: "no executable found inside bundle".to_owned(),
    })?;
    let lib =
        unsafe { libloading::Library::new(&dylib_path) }.map_err(|e| PluginError::Vst3Load {
            path: path.clone(),
            message: format!("dlopen: {e}"),
        })?;
    // VST3 module lifecycle: optional `ModuleEntry` / `initDll`
    // (Windows / Linux) followed by `GetPluginFactory`. macOS uses
    // `bundleEntry`. We try the relevant init symbols and ignore
    // absence (the spec allows them to be optional).
    #[cfg(target_os = "macos")]
    {
        let init: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void) -> bool> =
            match unsafe { lib.get(b"bundleEntry") } {
                Ok(s) => s,
                Err(_) => {
                    return Err(PluginError::Vst3Load {
                        path,
                        message: "missing bundleEntry".to_owned(),
                    });
                }
            };
        unsafe { init(std::ptr::null_mut()) };
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(init) = unsafe {
            lib.get::<unsafe extern "C" fn(*mut std::ffi::c_void) -> bool>(b"ModuleEntry")
        } {
            unsafe { init(std::ptr::null_mut()) };
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(init) = unsafe { lib.get::<unsafe extern "C" fn() -> bool>(b"InitDll") } {
            unsafe { init() };
        }
    }
    let get_factory: libloading::Symbol<unsafe extern "system" fn() -> *mut IPluginFactory> =
        unsafe { lib.get(b"GetPluginFactory") }.map_err(|e| PluginError::Vst3Load {
            path: path.clone(),
            message: format!("GetPluginFactory missing: {e}"),
        })?;
    let factory_raw = unsafe { get_factory() };
    let factory = unsafe { ComPtr::<IPluginFactory>::from_raw(factory_raw) }.ok_or_else(|| {
        PluginError::Vst3Load {
            path: path.clone(),
            message: "GetPluginFactory returned null".to_owned(),
        }
    })?;

    // factory_info covers vendor strings shared across every class
    // exposed by the bundle.
    let mut finfo = PFactoryInfo {
        vendor: [0; 64],
        url: [0; 256],
        email: [0; 128],
        flags: 0,
    };
    let _ = unsafe { factory.getFactoryInfo(std::ptr::addr_of_mut!(finfo)) };
    let vendor = fixed_to_string(&finfo.vendor);

    let count = unsafe { factory.countClasses() };
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let mut info = PClassInfo {
            cid: [0; 16],
            cardinality: 0,
            category: [0; 32],
            name: [0; 64],
        };
        let r = unsafe { factory.getClassInfo(i, std::ptr::addr_of_mut!(info)) };
        if r != kResultOk {
            continue;
        }
        let category = fixed_to_string(&info.category);
        // Only surface plugin classes; ignore controller / proxy /
        // factory classes.
        if !category.contains("Audio Module Class") {
            continue;
        }
        out.push(PluginDescriptor {
            format: PluginFormat::Vst3,
            id: tuid_hex(&info.cid),
            name: fixed_to_string(&info.name),
            vendor: vendor.clone(),
            version: String::new(),
            description: category,
            features: Vec::new(),
            path: path.clone(),
        });
    }
    Ok(out)
}

/// Walk `root` recursively, opening every CLAP and VST3 plugin
/// file. Each loaded entry contributes one or more descriptors to
/// the returned vec; load failures on individual files are surfaced
/// as `Err` entries so the caller can decide whether to surface or
/// silence them.
///
/// # Safety
///
/// Every `.clap` and `.vst3` artifact under `root` is loaded via
/// `dlopen`, so the caller must trust the search root.
pub unsafe fn scan_directory(
    root: impl AsRef<Path>,
) -> Result<Vec<Result<PluginDescriptor, PluginError>>, PluginError> {
    let root = root.as_ref().to_owned();
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let read = std::fs::read_dir(&dir)?;
        for entry in read.flatten() {
            let p = entry.path();
            // VST3 bundles are directories on macOS / Linux; treat
            // them as plugins rather than descending into them.
            if p.is_dir() {
                if p.extension().and_then(|s| s.to_str()) == Some("vst3") {
                    match unsafe { vst3_load_entry(&p) } {
                        Ok(descs) => out.extend(descs.into_iter().map(Ok)),
                        Err(e) => out.push(Err(e)),
                    }
                    continue;
                }
                stack.push(p);
                continue;
            }
            match p.extension().and_then(|s| s.to_str()) {
                Some("clap") => match unsafe { clap_load_entry(&p) } {
                    Ok(descs) => out.extend(descs.into_iter().map(Ok)),
                    Err(e) => out.push(Err(e)),
                },
                Some("vst3") => match unsafe { vst3_load_entry(&p) } {
                    Ok(descs) => out.extend(descs.into_iter().map(Ok)),
                    Err(e) => out.push(Err(e)),
                },
                _ => {}
            }
        }
    }
    Ok(out)
}

/// Default platform search paths for CLAP plugins. Order matters:
/// per-user paths come before system paths so user-installed plugins
/// shadow system ones.
#[must_use]
pub fn default_clap_search_paths() -> Vec<PathBuf> {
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

/// Default platform search paths for VST3 plugins.
#[must_use]
pub fn default_vst3_search_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        #[cfg(target_os = "macos")]
        out.push(h.join("Library/Audio/Plug-Ins/VST3"));
        #[cfg(target_os = "linux")]
        out.push(h.join(".vst3"));
        #[cfg(target_os = "windows")]
        out.push(h.join("AppData/Local/Programs/Common/VST3"));
        let _ = h;
    }
    #[cfg(target_os = "macos")]
    out.push(PathBuf::from("/Library/Audio/Plug-Ins/VST3"));
    #[cfg(target_os = "linux")]
    {
        out.push(PathBuf::from("/usr/lib/vst3"));
        out.push(PathBuf::from("/usr/local/lib/vst3"));
    }
    #[cfg(target_os = "windows")]
    out.push(PathBuf::from("C:/Program Files/Common Files/VST3"));
    out
}

/// Union of CLAP and VST3 search paths.
#[must_use]
pub fn default_search_paths() -> Vec<PathBuf> {
    let mut all = default_clap_search_paths();
    all.extend(default_vst3_search_paths());
    all
}

/// Convenience: scan every default search path for both formats and
/// return one flat list of descriptors. Load failures on individual
/// plugins are silently dropped; use [`scan_directory`] if you need
/// per-file errors.
///
/// # Safety
///
/// Every plugin file under any default path is loaded via dlopen.
/// The caller takes responsibility for the trust boundary; in
/// practice this means treating the host process as having the same
/// blast radius as any of the installed plugins.
pub unsafe fn discover_plugins() -> Vec<PluginDescriptor> {
    let mut out = Vec::new();
    for root in default_search_paths() {
        if let Ok(items) = unsafe { scan_directory(&root) } {
            for descriptor in items.into_iter().flatten() {
                out.push(descriptor);
            }
        }
    }
    out
}

/// Resolve a `.vst3` bundle path to the inner dylib that exports
/// `GetPluginFactory`. On macOS the bundle is a folder with the
/// binary at `Contents/MacOS/<name>`. On Linux the binary lives at
/// `Contents/<arch>-linux/<name>.so`. On Windows the `.vst3` file
/// is the binary itself.
pub(crate) fn vst3_bundle_binary(path: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        if !path.is_dir() {
            return Some(path.to_owned());
        }
        let macos_dir = path.join("Contents/MacOS");
        let read = std::fs::read_dir(&macos_dir).ok()?;
        for entry in read.flatten() {
            let p = entry.path();
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }
    #[cfg(target_os = "linux")]
    {
        if path.is_file() {
            return Some(path.to_owned());
        }
        let arch_dir = if cfg!(target_arch = "x86_64") {
            "x86_64-linux"
        } else if cfg!(target_arch = "aarch64") {
            "aarch64-linux"
        } else {
            "i686-linux"
        };
        let contents = path.join("Contents").join(arch_dir);
        let read = std::fs::read_dir(&contents).ok()?;
        for entry in read.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("so") {
                return Some(p);
            }
        }
        None
    }
    #[cfg(target_os = "windows")]
    {
        Some(path.to_owned())
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = path;
        None
    }
}

fn cstr_to_string(c: Option<&CStr>) -> Result<String, PluginError> {
    match c {
        Some(s) => s
            .to_str()
            .map(str::to_owned)
            .map_err(|_| PluginError::NonUtf8),
        None => Ok(String::new()),
    }
}

fn fixed_to_string(bytes: &[i8]) -> String {
    let mut v = Vec::with_capacity(bytes.len());
    for &b in bytes {
        if b == 0 {
            break;
        }
        v.push(b as u8);
    }
    CString::new(v)
        .ok()
        .and_then(|c| c.into_string().ok())
        .unwrap_or_default()
}

fn tuid_hex(cid: &[i8; 16]) -> String {
    let mut s = String::with_capacity(36);
    for (i, b) in cid.iter().enumerate() {
        if i == 4 || i == 6 || i == 8 || i == 10 {
            s.push('-');
        }
        let byte = *b as u8;
        s.push_str(&format!("{byte:02X}"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_search_paths_non_empty() {
        assert!(!default_clap_search_paths().is_empty());
        assert!(!default_vst3_search_paths().is_empty());
        assert!(!default_search_paths().is_empty());
    }

    /// Load a CLAP plugin from the path given by
    /// `NEUME_TEST_CLAP_PATH`, if set. CI without a real CLAP plugin
    /// available will skip; local developers point it at e.g. a
    /// Surge XT install at
    /// `/Library/Audio/Plug-Ins/CLAP/Surge XT.clap`.
    #[test]
    fn load_clap_entry_if_env_path_set() {
        let Ok(path) = std::env::var("NEUME_TEST_CLAP_PATH") else {
            eprintln!("skipping: NEUME_TEST_CLAP_PATH not set");
            return;
        };
        let descs = unsafe { clap_load_entry(&path) }.expect("load CLAP plugin");
        assert!(!descs.is_empty(), "no descriptors at {path}");
        for d in descs {
            assert_eq!(d.format, PluginFormat::Clap);
            assert!(!d.id.is_empty(), "empty id for descriptor in {path}");
        }
    }

    /// Load a VST3 bundle from the path given by
    /// `NEUME_TEST_VST3_PATH`, if set.
    #[test]
    fn load_vst3_entry_if_env_path_set() {
        let Ok(path) = std::env::var("NEUME_TEST_VST3_PATH") else {
            eprintln!("skipping: NEUME_TEST_VST3_PATH not set");
            return;
        };
        let descs = unsafe { vst3_load_entry(&path) }.expect("load VST3 plugin");
        assert!(!descs.is_empty(), "no descriptors at {path}");
        for d in descs {
            assert_eq!(d.format, PluginFormat::Vst3);
            assert!(!d.id.is_empty(), "empty id for descriptor in {path}");
        }
    }

    #[test]
    fn scan_nonexistent_directory_errors_or_yields_empty() {
        let path = std::env::temp_dir().join("neume-plugin-scan-nonexistent");
        let _ = std::fs::remove_dir_all(&path);
        let r = unsafe { scan_directory(&path) };
        match r {
            Ok(v) => assert!(v.is_empty()),
            Err(PluginError::Io(_)) => {}
            Err(other) => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn scan_empty_directory_returns_empty() {
        let path = std::env::temp_dir().join("neume-plugin-scan-empty");
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let v = unsafe { scan_directory(&path) }.unwrap();
        assert!(v.is_empty());
        let _ = std::fs::remove_dir_all(&path);
    }

    #[test]
    fn tuid_hex_is_stable() {
        let cid: [i8; 16] = [
            -0x55, -0x33, 0x01, 0x23, 0x45, 0x67, -0x55, -0x55, -0x33, -0x11, 0x12, 0x34, 0x56,
            0x78, -0x66, -0x44,
        ];
        // The first byte 0xAB == -0x55 as i8. Decode is independent
        // of sign so the upper-case hex output is stable.
        assert_eq!(tuid_hex(&cid), "ABCD0123-4567-ABAB-CDEF-123456789ABC");
    }
}
