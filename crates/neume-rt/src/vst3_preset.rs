//! Reader for Steinberg `.vstpreset` files.
//!
//! The `.vstpreset` file format is part of the public VST3 SDK and is
//! the canonical way to ship plugin state outside a host's project
//! file. A preset stores the plugin's `IComponent::getState` output,
//! optionally its `IEditController::getState` output, and an optional
//! XML "info" blob, all wrapped in a tiny chunk index keyed by the
//! plugin's `IComponent` class id.
//!
//! # On-disk layout
//!
//! All multi-byte integers are little-endian.
//!
//! ```text
//! offset 0:
//!   magic       : [u8; 4]      = b"VST3"
//!   version     : u32          = 1
//!   class_id    : [u8; 32]     // ASCII hex of the IComponent TUID
//!   list_offset : u64          // file offset of the chunk list
//!
//! offset list_offset:
//!   list_id     : [u8; 4]      = b"List"
//!   chunk_count : u32
//!   for each chunk:
//!     chunk_id  : [u8; 4]      // "Comp" | "Cont" | "Info"
//!     offset    : u64          // file offset of the chunk bytes
//!     size      : u64          // chunk size in bytes
//! ```
//!
//! Steinberg's reference implementation appends the chunk list at the
//! end of the file; older preset writers (notably some Arturia tools)
//! place it differently, but [`load_vst3_preset`] only trusts
//! `list_offset` from the header.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Loaded contents of a `.vstpreset` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vst3Preset {
    /// Normalized lowercase hex of the IComponent class id this
    /// preset targets (32 hex characters, no dashes).
    pub class_id_hex: String,
    /// Raw `IComponent::setState` payload, if a `Comp` chunk is
    /// present.
    pub component_state: Option<Vec<u8>>,
    /// Raw `IEditController::setState` payload, if a `Cont` chunk is
    /// present.
    pub controller_state: Option<Vec<u8>>,
}

/// Failure modes raised by [`load_vst3_preset`].
#[derive(Debug)]
pub enum PresetError {
    /// The preset file does not exist or could not be read.
    Io {
        /// Path that was attempted.
        path: PathBuf,
        /// Underlying I/O error.
        source: io::Error,
    },
    /// The first four bytes were not `VST3`.
    BadMagic {
        /// Bytes actually observed.
        observed: [u8; 4],
    },
    /// The version field was outside the supported range.
    UnsupportedVersion {
        /// Version field as read from disk.
        version: u32,
    },
    /// The file ended before the parser expected.
    Truncated {
        /// One-line description of where the parse stopped.
        at: &'static str,
    },
    /// The chunk list was malformed (out-of-range offsets, oversized
    /// chunk count, unknown chunk id where one was required).
    BadChunkList(String),
    /// The preset's class id did not match the host's expected id.
    /// Raised by [`Vst3Preset::ensure_class_id`].
    ClassIdMismatch {
        /// Class id requested by the caller (normalized).
        expected: String,
        /// Class id stored in the preset (normalized).
        found: String,
    },
    /// The preset is missing the IComponent state, without which no
    /// patch can be reconstructed.
    MissingComponentState,
}

impl fmt::Display for PresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "I/O error reading `{}`: {source}", path.display())
            }
            Self::BadMagic { observed } => {
                write!(
                    f,
                    "not a VST3 preset: expected magic `VST3`, got {observed:02x?}"
                )
            }
            Self::UnsupportedVersion { version } => {
                write!(f, "unsupported VST3 preset version {version}")
            }
            Self::Truncated { at } => write!(f, "preset truncated at {at}"),
            Self::BadChunkList(msg) => write!(f, "bad preset chunk list: {msg}"),
            Self::ClassIdMismatch { expected, found } => write!(
                f,
                "preset class id `{found}` does not match host class id `{expected}`"
            ),
            Self::MissingComponentState => {
                write!(f, "preset has no `Comp` chunk; nothing to load")
            }
        }
    }
}

impl std::error::Error for PresetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// VST3 preset magic ("VST3" in ASCII).
const PRESET_MAGIC: [u8; 4] = *b"VST3";
/// Chunk list id ("List" in ASCII).
const LIST_MAGIC: [u8; 4] = *b"List";
/// Component-state chunk id ("Comp" in ASCII).
const COMP_CHUNK: [u8; 4] = *b"Comp";
/// Controller-state chunk id ("Cont" in ASCII).
const CONT_CHUNK: [u8; 4] = *b"Cont";
/// Free-form info-xml chunk id ("Info" in ASCII).
const INFO_CHUNK: [u8; 4] = *b"Info";

/// Header byte length: 4-byte magic + 4-byte version + 32-byte class
/// id + 8-byte list offset.
const HEADER_LEN: usize = 4 + 4 + 32 + 8;

/// Per-chunk descriptor length: 4-byte id + 8-byte offset + 8-byte
/// size.
const CHUNK_DESC_LEN: usize = 4 + 8 + 8;

/// Reasonable upper bound on the chunk count. Real presets ship a
/// handful of chunks; anything above this is corrupted.
const MAX_CHUNKS: u32 = 1024;

/// Read and parse a `.vstpreset` file from disk.
///
/// # Errors
///
/// Returns a [`PresetError`] for I/O failures, bad magic, unsupported
/// versions, truncated files, or malformed chunk lists.
pub fn load_vst3_preset(path: &Path) -> Result<Vst3Preset, PresetError> {
    let bytes = fs::read(path).map_err(|source| PresetError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_vst3_preset(&bytes)
}

/// Parse the contents of a `.vstpreset` file from an in-memory byte
/// slice. Exposed for tests and for callers that already have the
/// bytes (e.g. embedded resources).
///
/// # Errors
///
/// Same as [`load_vst3_preset`] minus the I/O variant.
pub fn parse_vst3_preset(bytes: &[u8]) -> Result<Vst3Preset, PresetError> {
    if bytes.len() < HEADER_LEN {
        return Err(PresetError::Truncated { at: "header" });
    }
    let magic: [u8; 4] = bytes[0..4].try_into().expect("4 bytes");
    if magic != PRESET_MAGIC {
        return Err(PresetError::BadMagic { observed: magic });
    }
    let version = read_u32(&bytes[4..8]);
    if version != 1 {
        return Err(PresetError::UnsupportedVersion { version });
    }
    let class_bytes: [u8; 32] = bytes[8..40].try_into().expect("32 bytes");
    let class_id_hex = normalize_class_id(&class_bytes);
    let list_offset = read_u64(&bytes[40..48]);

    let list_offset_usize = usize::try_from(list_offset).map_err(|_| {
        PresetError::BadChunkList(format!(
            "list offset {list_offset} does not fit in usize"
        ))
    })?;
    if list_offset_usize > bytes.len() {
        return Err(PresetError::BadChunkList(format!(
            "list offset {list_offset_usize} exceeds file size {}",
            bytes.len()
        )));
    }
    if bytes.len() < list_offset_usize + 8 {
        return Err(PresetError::Truncated { at: "chunk list header" });
    }
    let list_id: [u8; 4] = bytes[list_offset_usize..list_offset_usize + 4]
        .try_into()
        .expect("4 bytes");
    if list_id != LIST_MAGIC {
        return Err(PresetError::BadChunkList(format!(
            "expected `List` marker at offset {list_offset_usize}, got {list_id:02x?}"
        )));
    }
    let chunk_count = read_u32(&bytes[list_offset_usize + 4..list_offset_usize + 8]);
    if chunk_count > MAX_CHUNKS {
        return Err(PresetError::BadChunkList(format!(
            "implausible chunk count {chunk_count}"
        )));
    }
    let entries_start = list_offset_usize + 8;
    let entries_end = entries_start
        .checked_add((chunk_count as usize) * CHUNK_DESC_LEN)
        .ok_or_else(|| {
            PresetError::BadChunkList(format!(
                "chunk entry table overflows usize ({chunk_count} entries)"
            ))
        })?;
    if entries_end > bytes.len() {
        return Err(PresetError::Truncated { at: "chunk entry table" });
    }

    let mut component_state: Option<Vec<u8>> = None;
    let mut controller_state: Option<Vec<u8>> = None;

    for i in 0..chunk_count as usize {
        let base = entries_start + i * CHUNK_DESC_LEN;
        let chunk_id: [u8; 4] = bytes[base..base + 4].try_into().expect("4 bytes");
        let offset = read_u64(&bytes[base + 4..base + 12]);
        let size = read_u64(&bytes[base + 12..base + 20]);
        let off = usize::try_from(offset).map_err(|_| {
            PresetError::BadChunkList(format!(
                "chunk {i} offset {offset} does not fit in usize"
            ))
        })?;
        let sz = usize::try_from(size).map_err(|_| {
            PresetError::BadChunkList(format!("chunk {i} size {size} does not fit in usize"))
        })?;
        let end = off.checked_add(sz).ok_or_else(|| {
            PresetError::BadChunkList(format!(
                "chunk {i} offset+size overflows usize ({off}+{sz})"
            ))
        })?;
        if end > bytes.len() {
            return Err(PresetError::BadChunkList(format!(
                "chunk {i} extends past EOF (offset {off}, size {sz}, file {})",
                bytes.len()
            )));
        }
        let payload = bytes[off..end].to_vec();
        match chunk_id {
            COMP_CHUNK => component_state = Some(payload),
            CONT_CHUNK => controller_state = Some(payload),
            INFO_CHUNK => { /* free-form XML; ignored for state restore */ }
            other => {
                // Unknown chunk ids are tolerated for forward compatibility.
                // (The SDK reserves future ids; reading is non-destructive.)
                let _ = other;
            }
        }
    }

    Ok(Vst3Preset {
        class_id_hex,
        component_state,
        controller_state,
    })
}

impl Vst3Preset {
    /// Verify that this preset is targeted at the given class id. Both
    /// values are normalized (lowercased, dashes stripped) before
    /// comparison.
    ///
    /// # Errors
    ///
    /// Returns [`PresetError::ClassIdMismatch`] when the ids differ.
    pub fn ensure_class_id(&self, host_class_id: &str) -> Result<(), PresetError> {
        let expected = normalize_hex(host_class_id);
        if expected == self.class_id_hex {
            Ok(())
        } else {
            Err(PresetError::ClassIdMismatch {
                expected,
                found: self.class_id_hex.clone(),
            })
        }
    }
}

fn read_u32(bytes: &[u8]) -> u32 {
    let arr: [u8; 4] = bytes[0..4].try_into().expect("4 bytes");
    u32::from_le_bytes(arr)
}

fn read_u64(bytes: &[u8]) -> u64 {
    let arr: [u8; 8] = bytes[0..8].try_into().expect("8 bytes");
    u64::from_le_bytes(arr)
}

/// Normalize the 32-byte ASCII hex class id from a preset header.
/// Trailing NUL padding is dropped before the hex filter, matching
/// real-world preset writers that sometimes pad with zeros.
fn normalize_class_id(bytes: &[u8; 32]) -> String {
    let s = std::str::from_utf8(bytes).unwrap_or("");
    normalize_hex(s)
}

fn normalize_hex(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a synthetic preset whose header and chunk list are
    /// well-formed. Returns the full byte buffer.
    fn build_preset(class_id_hex_32: &str, comp: Option<&[u8]>, cont: Option<&[u8]>) -> Vec<u8> {
        assert_eq!(class_id_hex_32.len(), 32, "class id must be 32 ASCII chars");
        let mut buf = Vec::new();
        buf.extend_from_slice(&PRESET_MAGIC);
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(class_id_hex_32.as_bytes());

        // Reserve list_offset; patch it after we know where the list
        // lives.
        let list_offset_field = buf.len();
        buf.extend_from_slice(&0u64.to_le_bytes());

        // Lay chunk payloads contiguously after the header.
        let mut chunks: Vec<([u8; 4], &[u8])> = Vec::new();
        if let Some(c) = comp {
            chunks.push((COMP_CHUNK, c));
        }
        if let Some(c) = cont {
            chunks.push((CONT_CHUNK, c));
        }

        let mut chunk_offsets: Vec<(u64, u64)> = Vec::new();
        for (_id, payload) in &chunks {
            let off = buf.len() as u64;
            buf.extend_from_slice(payload);
            chunk_offsets.push((off, payload.len() as u64));
        }

        // Now append the chunk list.
        let list_offset = buf.len() as u64;
        buf.extend_from_slice(&LIST_MAGIC);
        buf.extend_from_slice(&(chunks.len() as u32).to_le_bytes());
        for ((id, _payload), (off, size)) in chunks.iter().zip(chunk_offsets.iter()) {
            buf.extend_from_slice(id);
            buf.extend_from_slice(&off.to_le_bytes());
            buf.extend_from_slice(&size.to_le_bytes());
        }

        // Patch list_offset in the header.
        buf[list_offset_field..list_offset_field + 8]
            .copy_from_slice(&list_offset.to_le_bytes());
        buf
    }

    #[test]
    fn parses_full_preset() {
        let class = "abcdef0123456789abcdef0123456789";
        let comp = b"component-state-bytes";
        let cont = b"controller-state-bytes";
        let bytes = build_preset(class, Some(comp), Some(cont));
        let p = parse_vst3_preset(&bytes).expect("parse");
        assert_eq!(p.class_id_hex, class);
        assert_eq!(p.component_state.as_deref(), Some(&comp[..]));
        assert_eq!(p.controller_state.as_deref(), Some(&cont[..]));
    }

    #[test]
    fn parses_component_only_preset() {
        let class = "00112233445566778899aabbccddeeff";
        let comp = b"only-comp";
        let bytes = build_preset(class, Some(comp), None);
        let p = parse_vst3_preset(&bytes).expect("parse");
        assert_eq!(p.class_id_hex, class);
        assert_eq!(p.component_state.as_deref(), Some(&comp[..]));
        assert!(p.controller_state.is_none());
    }

    #[test]
    fn ensure_class_id_matches_normalized() {
        let class = "abcdef0123456789abcdef0123456789";
        let bytes = build_preset(class, Some(b"x"), None);
        let p = parse_vst3_preset(&bytes).expect("parse");
        // Same id, different formatting: dashes, uppercase. Both
        // should normalize to the same string.
        p.ensure_class_id("ABCDEF01-2345-6789-ABCD-EF0123456789")
            .expect("normalized match");
    }

    #[test]
    fn ensure_class_id_rejects_mismatch() {
        let class = "abcdef0123456789abcdef0123456789";
        let bytes = build_preset(class, Some(b"x"), None);
        let p = parse_vst3_preset(&bytes).expect("parse");
        let err = p
            .ensure_class_id("00000000000000000000000000000000")
            .expect_err("mismatch");
        assert!(matches!(err, PresetError::ClassIdMismatch { .. }));
    }

    #[test]
    fn rejects_bad_magic() {
        let mut bytes = build_preset(
            "abcdef0123456789abcdef0123456789",
            Some(b"x"),
            None,
        );
        bytes[0] = b'X';
        let err = parse_vst3_preset(&bytes).expect_err("bad magic");
        assert!(matches!(err, PresetError::BadMagic { .. }));
    }

    #[test]
    fn rejects_unsupported_version() {
        let mut bytes = build_preset(
            "abcdef0123456789abcdef0123456789",
            Some(b"x"),
            None,
        );
        bytes[4..8].copy_from_slice(&7u32.to_le_bytes());
        let err = parse_vst3_preset(&bytes).expect_err("bad version");
        assert!(matches!(err, PresetError::UnsupportedVersion { version: 7 }));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![b'V', b'S', b'T', b'3', 0x01, 0x00, 0x00, 0x00];
        let err = parse_vst3_preset(&bytes).expect_err("truncated");
        assert!(matches!(err, PresetError::Truncated { .. }));
    }

    #[test]
    fn rejects_list_offset_past_eof() {
        let mut bytes = build_preset(
            "abcdef0123456789abcdef0123456789",
            Some(b"x"),
            None,
        );
        // Patch list_offset to a wild value.
        bytes[40..48].copy_from_slice(&u64::MAX.to_le_bytes());
        let err = parse_vst3_preset(&bytes).expect_err("bad list offset");
        assert!(matches!(err, PresetError::BadChunkList(_)));
    }

    #[test]
    fn loads_real_preset_if_present() {
        // Gated on the on-disk fixture so CI without it still passes.
        let path = std::path::Path::new(
            "/Users/aaron/Music/Ableton/User Library/Presets/Instruments/Arturia/\
             angle-basin-bass-core.vstpreset",
        );
        if std::env::var("NEUME_TEST_VST3_PRESET").is_err() && !path.exists() {
            return;
        }
        if !path.exists() {
            return;
        }
        let p = load_vst3_preset(path).expect("load real preset");
        assert!(!p.class_id_hex.is_empty());
        assert!(p.component_state.is_some(), "Comp chunk required");
    }
}
