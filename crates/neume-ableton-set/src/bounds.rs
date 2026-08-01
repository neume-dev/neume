use std::collections::BTreeSet;

use thiserror::Error;

/// Maximum accepted JSON document size before parsing.
pub const MAX_DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
/// Maximum UTF-8 bytes in a diagnostic or provenance detail.
pub const MAX_TEXT_BYTES: usize = 4 * 1024;
/// Maximum tracks in one selected scope.
pub const MAX_TRACKS: usize = 1_024;
/// Maximum scenes in one selected scope.
pub const MAX_SCENES: usize = 4_096;
/// Maximum clips in one selected scope.
pub const MAX_CLIPS: usize = 65_536;
/// Maximum session-grid placements in one selected scope.
pub const MAX_SESSION_PLACEMENTS: usize = 16_384;
/// Maximum arrangement placements in one selected scope.
pub const MAX_ARRANGEMENT_PLACEMENTS: usize = 16_384;
/// Maximum MIDI notes across one selected scope.
pub const MAX_MIDI_NOTES: usize = 200_000;
/// Maximum automation lanes in one selected scope.
pub const MAX_AUTOMATION_LANES: usize = 16_384;
/// Maximum automation points across one selected scope.
pub const MAX_AUTOMATION_POINTS: usize = 500_000;
/// Maximum tempo changes in one selected scope.
pub const MAX_TEMPO_CHANGES: usize = 65_536;
/// Maximum meter changes in one selected scope.
pub const MAX_METER_CHANGES: usize = 65_536;
/// Maximum devices across one selected scope.
pub const MAX_DEVICES: usize = 16_384;
/// Maximum device parameters across one selected scope.
pub const MAX_DEVICE_PARAMETERS: usize = 65_536;
/// Maximum audio assets in one selected scope.
pub const MAX_ASSETS: usize = 65_536;
/// Maximum operations in one patch.
pub const MAX_PATCH_OPERATIONS: usize = 8_192;

pub(crate) const MAX_ID_BYTES: usize = 160;
pub(crate) const MAX_NAME_BYTES: usize = 512;
pub(crate) const MAX_CODE_BYTES: usize = 96;
pub(crate) const MAX_UNIT_BYTES: usize = 96;
pub(crate) const MAX_LOCATOR_BYTES: usize = 4_096;
pub(crate) const MAX_CAPABILITIES: usize = 12;
pub(crate) const MAX_REQUIREMENTS: usize = 4_096;
pub(crate) const MAX_LOSSES: usize = 4_096;
pub(crate) const MAX_REFERENCES_PER_RECORD: usize = 8_192;
pub(crate) const MAX_MPE_POINTS_PER_NOTE: usize = 4_096;
pub(crate) const MAX_TUNING_ENTRIES: usize = 4_096;

/// A strict schema or semantic validation failure.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SchemaError {
    /// The top-level schema generation is not the one implemented here.
    #[error("unsupported schema version {actual}; expected {expected}")]
    SchemaVersion {
        /// Implemented version.
        expected: u32,
        /// Supplied version.
        actual: u32,
    },
    /// An input exceeds a hard allocation or collection bound.
    #[error("{field} contains {actual} items or bytes; limit is {limit}")]
    BoundExceeded {
        /// Schema field.
        field: &'static str,
        /// Hard limit.
        limit: usize,
        /// Observed count.
        actual: usize,
    },
    /// A required string is empty or contains control characters.
    #[error("{field} is not a valid non-empty text value")]
    InvalidText {
        /// Schema field.
        field: &'static str,
    },
    /// A numeric value is outside its declared domain.
    #[error("{field} has invalid value: {reason}")]
    InvalidValue {
        /// Schema field.
        field: &'static str,
        /// Stable explanation.
        reason: &'static str,
    },
    /// Collection order is not canonical.
    #[error("{field} is not in deterministic canonical order")]
    NonCanonicalOrder {
        /// Schema field.
        field: &'static str,
    },
    /// A stable source identity occurs more than once in its namespace.
    #[error("duplicate source identity `{id}` in {field}")]
    DuplicateIdentity {
        /// Schema field.
        field: &'static str,
        /// Duplicated source identity.
        id: String,
    },
    /// A reference does not resolve inside the selected scope.
    #[error("{field} references missing {target} `{id}`")]
    MissingReference {
        /// Schema field.
        field: &'static str,
        /// Target kind.
        target: &'static str,
        /// Missing source identity.
        id: String,
    },
    /// An unsupported boundary surface has no explicit accounting entry.
    #[error("unsupported capability `{capability}` has no requirement or loss entry")]
    UnaccountedCapability {
        /// Capability label.
        capability: &'static str,
    },
    /// The captured selection revision does not equal the Set revision.
    #[error("selection provenance revision does not match the Set revision")]
    SelectionRevisionMismatch,
    /// JSON parsing or serialization failed.
    #[error("JSON schema error: {0}")]
    Json(String),
}

pub(crate) fn check_len(
    field: &'static str,
    actual: usize,
    limit: usize,
) -> Result<(), SchemaError> {
    if actual > limit {
        return Err(SchemaError::BoundExceeded {
            field,
            limit,
            actual,
        });
    }
    Ok(())
}

pub(crate) fn check_text(
    field: &'static str,
    value: &str,
    limit: usize,
) -> Result<(), SchemaError> {
    check_len(field, value.len(), limit)?;
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err(SchemaError::InvalidText { field });
    }
    Ok(())
}

pub(crate) fn check_unique<'a, I>(field: &'static str, values: I) -> Result<(), SchemaError>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut seen = BTreeSet::new();
    for value in values {
        if !seen.insert(value) {
            return Err(SchemaError::DuplicateIdentity {
                field,
                id: value.to_owned(),
            });
        }
    }
    Ok(())
}
