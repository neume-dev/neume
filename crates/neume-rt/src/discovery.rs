//! Plugin and preset discovery backend.
//!
//! This module enumerates every installed VST3 and CLAP plugin from
//! the standard install paths on macOS, Linux and Windows, and indexes
//! every `.vstpreset` file under the standard preset search paths.
//!
//! It is the backing data source for the TUI pickers (instrument /
//! preset / effect). It deliberately produces a flat list of
//! descriptors so the UI layer can group them into Ableton-style
//! category trees however it likes.
//!
//! VST3 discovery uses the `IPluginFactory2` interface where the
//! plugin exposes it (so we capture version + Steinberg subcategory
//! chain); otherwise it falls back to the base `IPluginFactory` so
//! older plugins still surface. CLAP discovery rides on the existing
//! [`crate::plugin::clap_load_entry`] helper.
//!
//! Loading a plugin dylib runs arbitrary C-ABI code via `dlopen`. The
//! public entry points here are safe because they consult fixed
//! system search paths (or paths the caller provides); each per-file
//! load is wrapped in an internal `unsafe` block whose trust boundary
//! is the same as any installed plugin's.
#![allow(unsafe_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use vst3::ComPtr;
use vst3::Steinberg::{
    IPluginFactory, IPluginFactory2, IPluginFactory2Trait, IPluginFactoryTrait, PClassInfo,
    PClassInfo2, PFactoryInfo, kResultOk,
};

use crate::plugin::{PluginFormat as RtPluginFormat, clap_load_entry, vst3_bundle_binary};

/// Coarse instrument / effect classification.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum PluginCategory {
    /// A note-driven sound generator (synth, sampler, drum machine).
    Instrument,
    /// A signal processor that operates on an audio input.
    Effect,
    /// A plugin advertised as both an instrument and an effect.
    Both,
    /// Neither tag was found; the host should treat the plugin as
    /// unclassified.
    Other,
}

/// Which plugin format the descriptor describes. Mirrors
/// [`crate::plugin::PluginFormat`] so the discovery API can be used
/// without pulling in the lower-level loader's name.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum PluginFormat {
    /// CLAP plugin format.
    Clap,
    /// VST3 plugin format.
    Vst3,
}

impl From<RtPluginFormat> for PluginFormat {
    fn from(value: RtPluginFormat) -> Self {
        match value {
            RtPluginFormat::Clap => Self::Clap,
            RtPluginFormat::Vst3 => Self::Vst3,
        }
    }
}

/// One plugin class advertised by an installed plugin file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDescriptor {
    /// Path to the `.vst3` bundle or `.clap` dylib.
    pub path: PathBuf,
    /// Which plugin format this descriptor came from.
    pub format: PluginFormat,
    /// Stable plugin identity. For VST3 this is the printable TUID
    /// hex (32 upper-case hex chars, no dashes, suitable for matching
    /// against a `.vstpreset` header). For CLAP this is the plugin's
    /// `id` string.
    pub class_id: String,
    /// Human-readable plugin name.
    pub name: String,
    /// Vendor name.
    pub vendor: String,
    /// Plugin version string. Empty when the plugin doesn't advertise
    /// one through the discoverable interfaces.
    pub version: String,
    /// Coarse instrument-vs-effect classification derived from
    /// [`Self::subcategories`].
    pub category: PluginCategory,
    /// Steinberg-style subcategory chain (e.g. `["Fx", "Filter",
    /// "Distortion"]` or `["Instrument", "Synth"]`). For CLAP this is
    /// the descriptor's feature list.
    pub subcategories: Vec<String>,
}

/// One `.vstpreset` file found under a preset search root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetDescriptor {
    /// Absolute path to the preset file.
    pub path: PathBuf,
    /// 32-char upper-case hex class id read from the preset header.
    /// Matches [`PluginDescriptor::class_id`] when the preset
    /// originated from a VST3 plugin discovered on the same machine.
    pub class_id_hex: String,
    /// Preset name (file stem, dropping the `.vstpreset` extension).
    pub name: String,
    /// Path components between the preset's base search root and the
    /// preset file. Ableton-style trees render this directly. E.g.
    /// for `~/Library/Audio/Presets/Arturia/Prophet-5 V/Bass/MyBass.vstpreset`
    /// under base `~/Library/Audio/Presets` the value is
    /// `["Arturia", "Prophet-5 V", "Bass"]`.
    pub category_path: Vec<String>,
}

/// Derive a coarse [`PluginCategory`] from a Steinberg subcategory
/// list. The Steinberg convention is the pipe-delimited string carried
/// in `PClassInfo2::subCategories`; we accept the already-split form
/// so CLAP descriptors (which carry a structured feature list) and
/// VST3 descriptors share one classifier.
#[must_use]
pub fn category_from_subcategories(subcategories: &[String]) -> PluginCategory {
    let mut has_instrument = false;
    let mut has_effect = false;
    for tag in subcategories {
        let lowered = tag.to_ascii_lowercase();
        // VST3: "Instrument" / "Fx" tags. CLAP: "instrument" /
        // "audio-effect" / "synthesizer" features.
        if lowered == "instrument" || lowered == "synthesizer" || lowered.starts_with("instrument|")
        {
            has_instrument = true;
        }
        if lowered == "fx" || lowered == "audio-effect" || lowered == "effect" {
            has_effect = true;
        }
    }
    match (has_instrument, has_effect) {
        (true, true) => PluginCategory::Both,
        (true, false) => PluginCategory::Instrument,
        (false, true) => PluginCategory::Effect,
        (false, false) => PluginCategory::Other,
    }
}

/// Enumerate every plugin under the default system search paths.
#[must_use]
pub fn enumerate_plugins() -> Vec<PluginDescriptor> {
    enumerate_plugins_in(&default_plugin_dirs())
}

/// Enumerate plugins with the process-wide `stderr` redirected to
/// `/dev/null` for the duration of the scan. Commercial plugin
/// bundles (iLok / PACE-licensed iZotope, Arturia license probes, etc.)
/// spray Objective-C class-collision warnings and Thrift connect
/// errors to `stderr` during `dlopen`; in the TUI those bytes corrupt
/// the alternate-screen buffer. Use this entry point from any UI
/// caller; non-UI callers can use [`enumerate_plugins`].
///
/// Implementation: opens `/dev/null` and `dup2`s it onto fd 2 before
/// the scan, then restores the original fd from a saved duplicate
/// when the scan returns. The redirect is process-wide for the call's
/// duration; messages written to `stderr` from other threads during
/// the scan are discarded. The redirect is `#[cfg(unix)]`-gated; on
/// other platforms the function falls back to [`enumerate_plugins`].
#[must_use]
pub fn enumerate_plugins_silenced() -> Vec<PluginDescriptor> {
    enumerate_plugins_in_silenced(&default_plugin_dirs())
}

/// Like [`enumerate_plugins_in`] but with `stderr` silenced for the
/// duration of the scan. See [`enumerate_plugins_silenced`].
#[must_use]
pub fn enumerate_plugins_in_silenced(dirs: &[PathBuf]) -> Vec<PluginDescriptor> {
    #[cfg(unix)]
    {
        let guard = silence_stderr();
        let out = enumerate_plugins_in(dirs);
        drop(guard);
        out
    }
    #[cfg(not(unix))]
    {
        enumerate_plugins_in(dirs)
    }
}

#[cfg(unix)]
struct StderrSilencer {
    saved_fd: libc::c_int,
}

#[cfg(unix)]
impl Drop for StderrSilencer {
    fn drop(&mut self) {
        // Restore the original fd 2.
        // SAFETY: `saved_fd` is a valid duplicate of fd 2 produced
        // by `dup` in `silence_stderr`; `dup2`-ing it back onto fd 2
        // and then `close`-ing the duplicate is the documented
        // reverse of the redirect.
        unsafe {
            libc::dup2(self.saved_fd, libc::STDERR_FILENO);
            libc::close(self.saved_fd);
        }
    }
}

#[cfg(unix)]
fn silence_stderr() -> Option<StderrSilencer> {
    // SAFETY: `dup`, `open`, `dup2`, `close` are POSIX calls accepting
    // raw fds and a NUL-terminated path; we check return values and
    // fall back to no-silencing if any step fails.
    unsafe {
        let saved = libc::dup(libc::STDERR_FILENO);
        if saved < 0 {
            return None;
        }
        let devnull = libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY);
        if devnull < 0 {
            libc::close(saved);
            return None;
        }
        if libc::dup2(devnull, libc::STDERR_FILENO) < 0 {
            libc::close(devnull);
            libc::close(saved);
            return None;
        }
        libc::close(devnull);
        Some(StderrSilencer { saved_fd: saved })
    }
}

/// Enumerate every plugin under each of `dirs` that exists on disk.
/// Failures on individual files (load error, malformed factory, etc.)
/// are silently dropped; the goal is a best-effort catalogue for the
/// picker UI.
#[must_use]
pub fn enumerate_plugins_in(dirs: &[PathBuf]) -> Vec<PluginDescriptor> {
    let mut out = Vec::new();
    for dir in dirs {
        if !dir.exists() {
            continue;
        }
        walk_plugin_dir(dir, &mut out);
    }
    out
}

/// Enumerate every `.vstpreset` under the default preset search paths.
#[must_use]
pub fn enumerate_presets() -> Vec<PresetDescriptor> {
    let mut out = Vec::new();
    for base in default_preset_dirs() {
        if !base.exists() {
            continue;
        }
        walk_preset_dir(&base, &base, &mut out);
    }
    out
}

/// Filter [`enumerate_presets`] to the presets whose `class_id_hex`
/// matches `class_id_hex` (case-insensitive comparison).
#[must_use]
pub fn enumerate_presets_for(class_id_hex: &str) -> Vec<PresetDescriptor> {
    let needle = normalise_class_id(class_id_hex);
    enumerate_presets()
        .into_iter()
        .filter(|p| normalise_class_id(&p.class_id_hex) == needle)
        .collect()
}

fn normalise_class_id(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

// ---------------------------------------------------------------------
// Search paths
// ---------------------------------------------------------------------

/// Default plugin search directories for the current platform. Each
/// path is included only once; callers may add their own roots and
/// pass the union to [`enumerate_plugins_in`].
#[must_use]
pub fn default_plugin_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    {
        out.push(PathBuf::from("/Library/Audio/Plug-Ins/VST3"));
        out.push(PathBuf::from("/Library/Audio/Plug-Ins/CLAP"));
        if let Some(h) = &home {
            out.push(h.join("Library/Audio/Plug-Ins/VST3"));
            out.push(h.join("Library/Audio/Plug-Ins/CLAP"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        out.push(PathBuf::from("/usr/lib/vst3"));
        out.push(PathBuf::from("/usr/local/lib/vst3"));
        out.push(PathBuf::from("/usr/lib/clap"));
        out.push(PathBuf::from("/usr/local/lib/clap"));
        if let Some(h) = &home {
            out.push(h.join(".vst3"));
            out.push(h.join(".clap"));
        }
    }
    #[cfg(target_os = "windows")]
    {
        out.push(PathBuf::from("C:/Program Files/Common Files/VST3"));
        out.push(PathBuf::from("C:/Program Files/Common Files/CLAP"));
    }
    let _ = home;
    out
}

/// Default preset search directories for the current platform.
#[must_use]
pub fn default_preset_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    {
        out.push(PathBuf::from("/Library/Audio/Presets"));
        if let Some(h) = &home {
            out.push(h.join("Library/Audio/Presets"));
            out.push(h.join("Music/Ableton/User Library/Presets/Instruments"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        out.push(PathBuf::from("/usr/share/vst3/presets"));
        if let Some(h) = &home {
            out.push(h.join(".vst3/presets"));
        }
    }
    #[cfg(target_os = "windows")]
    {
        out.push(PathBuf::from("C:/Program Files/Common Files/VST3 Presets"));
        if let Some(h) = &home {
            out.push(h.join("Documents/VST3 Presets"));
        }
    }
    let _ = home;
    out
}

// ---------------------------------------------------------------------
// Plugin enumeration
// ---------------------------------------------------------------------

fn walk_plugin_dir(dir: &Path, out: &mut Vec<PluginDescriptor>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|s| s.to_str());
        // VST3 bundles are directories whose name ends in `.vst3`
        // (macOS / Linux) or a single `.vst3` file on Windows. CLAP
        // plugins are always single `.clap` files.
        match ext {
            Some("vst3") => {
                load_vst3_cached(&path, out);
            }
            Some("clap") if path.is_file() => {
                load_clap_cached(&path, out);
            }
            _ => {
                if path.is_dir() {
                    walk_plugin_dir(&path, out);
                }
            }
        }
    }
}

fn load_vst3_cached(path: &Path, out: &mut Vec<PluginDescriptor>) {
    let mtime = file_mtime(path);
    if let Some(cached) = cache_lookup(path, mtime) {
        out.extend(cached);
        return;
    }
    let loaded = unsafe { load_vst3_descriptors(path) }.unwrap_or_default();
    cache_insert(path.to_owned(), mtime, loaded.clone());
    out.extend(loaded);
}

fn load_clap_cached(path: &Path, out: &mut Vec<PluginDescriptor>) {
    let mtime = file_mtime(path);
    if let Some(cached) = cache_lookup(path, mtime) {
        out.extend(cached);
        return;
    }
    let loaded = unsafe { load_clap_descriptors(path) }.unwrap_or_default();
    cache_insert(path.to_owned(), mtime, loaded.clone());
    out.extend(loaded);
}

/// SAFETY: dlopens `path` and runs its CLAP entry point.
unsafe fn load_clap_descriptors(path: &Path) -> Option<Vec<PluginDescriptor>> {
    let descs = unsafe { clap_load_entry(path) }.ok()?;
    let mut out = Vec::with_capacity(descs.len());
    for d in descs {
        let category = category_from_subcategories(&d.features);
        out.push(PluginDescriptor {
            path: d.path,
            format: PluginFormat::Clap,
            class_id: d.id,
            name: d.name,
            vendor: d.vendor,
            version: d.version,
            category,
            subcategories: d.features,
        });
    }
    Some(out)
}

/// SAFETY: dlopens the bundle binary inside `path` and calls its
/// `GetPluginFactory` entry point.
unsafe fn load_vst3_descriptors(path: &Path) -> Option<Vec<PluginDescriptor>> {
    let dylib_path = vst3_bundle_binary(path)?;
    let lib = unsafe { libloading::Library::new(&dylib_path) }.ok()?;

    // Module init per platform. macOS bundles must call `bundleEntry`
    // before `GetPluginFactory`; Linux/Windows have optional entry
    // points we attempt and ignore if absent.
    #[cfg(target_os = "macos")]
    {
        let init: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void) -> bool> =
            unsafe { lib.get(b"bundleEntry") }.ok()?;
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
        unsafe { lib.get(b"GetPluginFactory") }.ok()?;
    let factory_raw = unsafe { get_factory() };
    let factory = unsafe { ComPtr::<IPluginFactory>::from_raw(factory_raw) }?;

    let mut finfo = PFactoryInfo {
        vendor: [0; 64],
        url: [0; 256],
        email: [0; 128],
        flags: 0,
    };
    let _ = unsafe { factory.getFactoryInfo(std::ptr::addr_of_mut!(finfo)) };
    let factory_vendor = fixed_to_string(&finfo.vendor);

    // Prefer IPluginFactory2 (PClassInfo2 carries subcategories + version
    // + per-class vendor). Fall back to base IPluginFactory if the
    // plugin doesn't expose v2.
    let factory2: Option<ComPtr<IPluginFactory2>> = factory.cast::<IPluginFactory2>();

    let count = unsafe { factory.countClasses() };
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let descriptor = if let Some(f2) = factory2.as_ref() {
            unsafe { class_info2(f2, i, &factory_vendor, path) }
        } else {
            unsafe { class_info1(&factory, i, &factory_vendor, path) }
        };
        if let Some(d) = descriptor {
            out.push(d);
        }
    }
    Some(out)
}

unsafe fn class_info1(
    factory: &ComPtr<IPluginFactory>,
    index: i32,
    vendor: &str,
    path: &Path,
) -> Option<PluginDescriptor> {
    let mut info = PClassInfo {
        cid: [0; 16],
        cardinality: 0,
        category: [0; 32],
        name: [0; 64],
    };
    let r = unsafe { factory.getClassInfo(index, std::ptr::addr_of_mut!(info)) };
    if r != kResultOk {
        return None;
    }
    let category = fixed_to_string(&info.category);
    if !category.contains("Audio Module Class") {
        return None;
    }
    // No subcategories available on PClassInfo; classification falls
    // back to Other.
    Some(PluginDescriptor {
        path: path.to_owned(),
        format: PluginFormat::Vst3,
        class_id: tuid_hex(&info.cid),
        name: fixed_to_string(&info.name),
        vendor: vendor.to_owned(),
        version: String::new(),
        category: PluginCategory::Other,
        subcategories: Vec::new(),
    })
}

unsafe fn class_info2(
    factory2: &ComPtr<IPluginFactory2>,
    index: i32,
    factory_vendor: &str,
    path: &Path,
) -> Option<PluginDescriptor> {
    let mut info = PClassInfo2 {
        cid: [0; 16],
        cardinality: 0,
        category: [0; 32],
        name: [0; 64],
        classFlags: 0,
        subCategories: [0; 128],
        vendor: [0; 64],
        version: [0; 64],
        sdkVersion: [0; 64],
    };
    let r = unsafe { factory2.getClassInfo2(index, std::ptr::addr_of_mut!(info)) };
    if r != kResultOk {
        return None;
    }
    let category = fixed_to_string(&info.category);
    if !category.contains("Audio Module Class") {
        return None;
    }
    let subcat_raw = fixed_to_string(&info.subCategories);
    let subcategories: Vec<String> = subcat_raw
        .split('|')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let cat = category_from_subcategories(&subcategories);
    let per_class_vendor = fixed_to_string(&info.vendor);
    let vendor = if per_class_vendor.is_empty() {
        factory_vendor.to_owned()
    } else {
        per_class_vendor
    };
    Some(PluginDescriptor {
        path: path.to_owned(),
        format: PluginFormat::Vst3,
        class_id: tuid_hex(&info.cid),
        name: fixed_to_string(&info.name),
        vendor,
        version: fixed_to_string(&info.version),
        category: cat,
        subcategories,
    })
}

// ---------------------------------------------------------------------
// Preset enumeration
// ---------------------------------------------------------------------

fn walk_preset_dir(base: &Path, dir: &Path, out: &mut Vec<PresetDescriptor>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_preset_dir(base, &path, out);
            continue;
        }
        if path.extension().and_then(|s| s.to_str()) != Some("vstpreset") {
            continue;
        }
        if let Some(desc) = read_preset_descriptor(base, &path) {
            out.push(desc);
        }
    }
}

fn read_preset_descriptor(base: &Path, path: &Path) -> Option<PresetDescriptor> {
    // VST3 preset header (Steinberg SDK, vstpresetfile.h):
    //   bytes  0..4    ASCII magic "VST3"
    //   bytes  4..8    little-endian u32 version
    //   bytes  8..40   32-byte ASCII upper-case hex class id
    //   ...            list/chunks follow
    let bytes = read_first_n_bytes(path, 40).ok()?;
    if bytes.len() < 40 {
        return None;
    }
    if &bytes[0..4] != b"VST3" {
        return None;
    }
    let class_id_hex_bytes = &bytes[8..40];
    if !class_id_hex_bytes.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let class_id_hex = std::str::from_utf8(class_id_hex_bytes)
        .ok()?
        .to_ascii_uppercase();

    let name = path.file_stem()?.to_string_lossy().into_owned();
    let rel = path.strip_prefix(base).ok()?;
    let mut comps: Vec<String> = rel
        .components()
        .filter_map(|c| c.as_os_str().to_str().map(str::to_owned))
        .collect();
    // The last component is the file itself; drop it so `category_path`
    // is the folder chain.
    comps.pop();
    Some(PresetDescriptor {
        path: path.to_owned(),
        class_id_hex,
        name,
        category_path: comps,
    })
}

fn read_first_n_bytes(path: &Path, n: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; n];
    let mut read = 0;
    while read < n {
        let m = f.read(&mut buf[read..])?;
        if m == 0 {
            break;
        }
        read += m;
    }
    buf.truncate(read);
    Ok(buf)
}

// ---------------------------------------------------------------------
// Cache
// ---------------------------------------------------------------------

type CacheKey = (PathBuf, Option<SystemTime>);
type CacheMap = HashMap<CacheKey, Vec<PluginDescriptor>>;

fn cache() -> &'static Mutex<CacheMap> {
    static CACHE: OnceLock<Mutex<CacheMap>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_lookup(path: &Path, mtime: Option<SystemTime>) -> Option<Vec<PluginDescriptor>> {
    let guard = cache().lock().ok()?;
    guard.get(&(path.to_owned(), mtime)).cloned()
}

fn cache_insert(path: PathBuf, mtime: Option<SystemTime>, value: Vec<PluginDescriptor>) {
    if let Ok(mut guard) = cache().lock() {
        guard.insert((path, mtime), value);
    }
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

// ---------------------------------------------------------------------
// Shared helpers (mirrors of crate::plugin internals; kept here so the
// discovery layer doesn't depend on private items of the loader).
// ---------------------------------------------------------------------

fn fixed_to_string(bytes: &[i8]) -> String {
    let mut v = Vec::with_capacity(bytes.len());
    for &b in bytes {
        if b == 0 {
            break;
        }
        v.push(b as u8);
    }
    String::from_utf8(v).unwrap_or_default()
}

fn tuid_hex(cid: &[i8; 16]) -> String {
    let mut s = String::with_capacity(32);
    for b in cid {
        let byte = *b as u8;
        s.push_str(&format!("{byte:02X}"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_from_subcategories_classifies_instrument_only() {
        let subs = vec!["Instrument".to_owned(), "Synth".to_owned()];
        assert_eq!(
            category_from_subcategories(&subs),
            PluginCategory::Instrument
        );
    }

    #[test]
    fn category_from_subcategories_classifies_effect_only() {
        let subs = vec!["Fx".to_owned(), "Delay".to_owned()];
        assert_eq!(category_from_subcategories(&subs), PluginCategory::Effect);
    }

    #[test]
    fn category_from_subcategories_classifies_both() {
        let subs = vec!["Instrument".to_owned(), "Fx".to_owned()];
        assert_eq!(category_from_subcategories(&subs), PluginCategory::Both);
    }

    #[test]
    fn category_from_subcategories_classifies_other_when_unknown() {
        let subs = vec!["Tools".to_owned(), "Analyzer".to_owned()];
        assert_eq!(category_from_subcategories(&subs), PluginCategory::Other);
    }

    #[test]
    fn category_from_clap_synthesizer_feature_is_instrument() {
        let subs = vec!["synthesizer".to_owned(), "stereo".to_owned()];
        assert_eq!(
            category_from_subcategories(&subs),
            PluginCategory::Instrument
        );
    }

    #[test]
    fn category_from_clap_audio_effect_feature_is_effect() {
        let subs = vec!["audio-effect".to_owned(), "delay".to_owned()];
        assert_eq!(category_from_subcategories(&subs), PluginCategory::Effect);
    }

    #[test]
    fn normalise_class_id_strips_dashes_and_upcases() {
        assert_eq!(
            normalise_class_id("abcd0123-4567-89ab-cdef-0123456789ab"),
            "ABCD0123456789ABCDEF0123456789AB"
        );
    }

    #[test]
    fn default_plugin_dirs_non_empty() {
        assert!(!default_plugin_dirs().is_empty());
    }

    #[test]
    fn default_preset_dirs_non_empty() {
        assert!(!default_preset_dirs().is_empty());
    }

    #[test]
    fn enumerate_plugins_finds_installed_plugins() {
        // A full scan dlopens every installed plugin; some commercial
        // plugins block on license-server sockets at init time. Run
        // this test only when explicitly opted in via
        // `NEUME_RUN_PLUGIN_DISCOVERY=1`, and short-circuit when
        // `NEUME_SKIP_PLUGIN_DISCOVERY=1` is set.
        if std::env::var_os("NEUME_SKIP_PLUGIN_DISCOVERY").is_some() {
            eprintln!("skipping: NEUME_SKIP_PLUGIN_DISCOVERY set");
            return;
        }
        if std::env::var_os("NEUME_RUN_PLUGIN_DISCOVERY").is_none() {
            eprintln!("skipping: NEUME_RUN_PLUGIN_DISCOVERY not set");
            return;
        }
        let dirs = default_plugin_dirs();
        if !dirs.iter().any(|d| d.exists()) {
            eprintln!("skipping: no default plugin dirs exist on this host");
            return;
        }
        let plugins = enumerate_plugins();
        if plugins.is_empty() {
            eprintln!("no plugins discovered on this host; nothing to assert");
            return;
        }
        for p in &plugins {
            assert!(!p.class_id.is_empty(), "empty class_id for {:?}", p.path);
            assert!(!p.name.is_empty(), "empty name for {:?}", p.path);
        }
    }

    /// Smoke-test the VST3 loader against the path in
    /// `NEUME_TEST_VST3_PATH` (one bundle, not the whole scan). Lets
    /// developers verify discovery on a known-safe plugin without
    /// risking a hang from a commercial plugin's license check.
    #[cfg(unix)]
    #[test]
    fn enumerate_plugins_in_loads_single_vst3_if_env_set() {
        let Ok(path) = std::env::var("NEUME_TEST_VST3_PATH") else {
            eprintln!("skipping: NEUME_TEST_VST3_PATH not set");
            return;
        };
        let parent = std::path::PathBuf::from(&path)
            .parent()
            .map(std::path::Path::to_path_buf)
            .expect("parent dir");
        // Use a temp dir that contains only this one plugin to scope
        // the scan.
        let scratch = std::env::temp_dir().join("neume-discovery-single");
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).unwrap();
        let _ = parent;
        // Symlink the bundle into our scratch dir so the walker treats
        // it like an isolated install root.
        let target_link = scratch.join(
            std::path::Path::new(&path)
                .file_name()
                .expect("bundle name"),
        );
        std::os::unix::fs::symlink(&path, &target_link).unwrap();
        let plugins = enumerate_plugins_in(std::slice::from_ref(&scratch));
        let _ = std::fs::remove_dir_all(&scratch);
        assert!(!plugins.is_empty(), "no descriptors at {path}");
        for p in &plugins {
            assert_eq!(p.format, PluginFormat::Vst3);
            assert!(!p.class_id.is_empty());
        }
    }

    #[test]
    fn enumerate_presets_finds_ableton_user_library_presets() {
        let presets = enumerate_presets();
        if presets.is_empty() {
            eprintln!("no .vstpreset files found on this host");
            return;
        }
        // All headers parsed successfully, so the class id is 32 hex
        // chars (the read_preset_descriptor invariant).
        for p in &presets {
            assert_eq!(
                p.class_id_hex.len(),
                32,
                "bad class id length for {:?}",
                p.path
            );
            assert!(
                p.class_id_hex.chars().all(|c| c.is_ascii_hexdigit()),
                "non-hex char in class id for {:?}: {}",
                p.path,
                p.class_id_hex
            );
        }
    }

    #[test]
    fn enumerate_presets_for_filters_by_class_id() {
        let all = enumerate_presets();
        if all.is_empty() {
            return;
        }
        let target = all[0].class_id_hex.clone();
        let filtered = enumerate_presets_for(&target);
        assert!(!filtered.is_empty());
        for p in filtered {
            assert_eq!(p.class_id_hex, target);
        }
    }

    #[test]
    fn read_preset_descriptor_rejects_non_vst3_file() {
        let dir = std::env::temp_dir().join("neume-discovery-preset-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bogus.vstpreset");
        std::fs::write(&path, b"NOPE0000ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ").unwrap();
        assert!(read_preset_descriptor(&dir, &path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_preset_descriptor_parses_valid_header() {
        let dir = std::env::temp_dir().join("neume-discovery-preset-ok");
        let _ = std::fs::remove_dir_all(&dir);
        let sub = dir.join("Vendor").join("Product").join("Bass");
        std::fs::create_dir_all(&sub).unwrap();
        let path = sub.join("MyPatch.vstpreset");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"VST3");
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(b"DEADBEEFCAFEBABEFEEDFACE00112233");
        // Pad so the file is at least 40 bytes long.
        bytes.extend_from_slice(&[0u8; 16]);
        std::fs::write(&path, &bytes).unwrap();
        let d = read_preset_descriptor(&dir, &path).expect("parses");
        assert_eq!(d.class_id_hex, "DEADBEEFCAFEBABEFEEDFACE00112233");
        assert_eq!(d.name, "MyPatch");
        assert_eq!(
            d.category_path,
            vec!["Vendor".to_owned(), "Product".to_owned(), "Bass".to_owned()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn enumerate_plugins_in_skips_missing_directories() {
        let nonexistent = std::env::temp_dir().join("neume-discovery-does-not-exist");
        let _ = std::fs::remove_dir_all(&nonexistent);
        let result = enumerate_plugins_in(&[nonexistent]);
        assert!(result.is_empty());
    }
}
