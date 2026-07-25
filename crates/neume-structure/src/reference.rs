//! Stable references used by structural contexts.

use neume_core::CanonicalBytes;
use serde::{Deserialize, Serialize};

use crate::{AnalysisId, TheoryId};

/// Invalid stable reference text.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReferenceError {
    /// A required reference component was empty.
    #[error("{kind} must not be empty")]
    Empty {
        /// Human-readable component kind.
        kind: &'static str,
    },
    /// A reference component contained control or whitespace characters.
    #[error("{kind} contains invalid character {character:?} at index {index}")]
    InvalidCharacter {
        /// Human-readable component kind.
        kind: &'static str,
        /// Byte index of the invalid character.
        index: usize,
        /// Invalid character.
        character: char,
    },
}

pub(crate) fn validate_reference(
    kind: &'static str,
    value: impl Into<String>,
) -> Result<String, ReferenceError> {
    let value = value.into();
    if value.is_empty() {
        return Err(ReferenceError::Empty { kind });
    }
    if let Some((index, character)) = value
        .char_indices()
        .find(|(_, character)| character.is_control() || character.is_whitespace())
    {
        return Err(ReferenceError::InvalidCharacter {
            kind,
            index,
            character,
        });
    }
    Ok(value)
}

/// Stable reference to a musical theory.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "TheoryRefWire", into = "TheoryRefWire")]
pub struct TheoryRef {
    id: TheoryId,
    key: String,
    revision: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TheoryRefWire {
    id: TheoryId,
    key: String,
    revision: String,
}

impl TheoryRef {
    /// Construct a theory reference and derive its stable identity.
    ///
    /// `key` and `revision` are persistent semantic identifiers, not display
    /// labels. Both must be non-empty and contain no whitespace or control
    /// characters.
    ///
    /// # Errors
    ///
    /// Returns [`ReferenceError`] when either component is invalid.
    pub fn new(
        key: impl Into<String>,
        revision: impl Into<String>,
    ) -> Result<Self, ReferenceError> {
        let key = validate_reference("theory key", key)?;
        let revision = validate_reference("theory revision", revision)?;
        let id = Self::derive_id(&key, &revision);
        Ok(Self { id, key, revision })
    }

    fn derive_id(key: &str, revision: &str) -> TheoryId {
        let mut canonical = CanonicalBytes::new();
        canonical.push_str("key", key);
        canonical.push_str("revision", revision);
        TheoryId::from_canonical_bytes(&canonical)
    }

    /// Return the stable theory identity.
    #[must_use]
    pub const fn id(&self) -> TheoryId {
        self.id
    }

    /// Return the persistent theory key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Return the persistent theory revision.
    #[must_use]
    pub fn revision(&self) -> &str {
        &self.revision
    }
}

impl From<TheoryRef> for TheoryRefWire {
    fn from(value: TheoryRef) -> Self {
        Self {
            id: value.id,
            key: value.key,
            revision: value.revision,
        }
    }
}

impl TryFrom<TheoryRefWire> for TheoryRef {
    type Error = String;

    fn try_from(value: TheoryRefWire) -> Result<Self, Self::Error> {
        let reference = Self::new(value.key, value.revision).map_err(|error| error.to_string())?;
        if reference.id != value.id {
            return Err("stored theory ID does not match canonical theory fields".to_owned());
        }
        Ok(reference)
    }
}

/// Stable reference to an analysis frame supplied by a model or package.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "AnalysisFrameRefWire", into = "AnalysisFrameRefWire")]
pub struct AnalysisFrameRef {
    id: AnalysisId,
    key: String,
    revision: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct AnalysisFrameRefWire {
    id: AnalysisId,
    key: String,
    revision: String,
}

impl AnalysisFrameRef {
    /// Construct an analysis-frame reference with canonical identity.
    ///
    /// # Errors
    ///
    /// Returns [`ReferenceError`] for an invalid key or revision.
    pub fn new(
        key: impl Into<String>,
        revision: impl Into<String>,
    ) -> Result<Self, ReferenceError> {
        let key = validate_reference("analysis-frame key", key)?;
        let revision = validate_reference("analysis-frame revision", revision)?;
        let mut canonical = CanonicalBytes::new();
        canonical.push_str("key", &key);
        canonical.push_str("revision", &revision);
        Ok(Self {
            id: AnalysisId::from_canonical_bytes(&canonical),
            key,
            revision,
        })
    }

    /// Return the stable analysis-frame identity.
    #[must_use]
    pub const fn id(&self) -> AnalysisId {
        self.id
    }

    /// Return the persistent analysis-frame key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Return the persistent analysis-frame revision.
    #[must_use]
    pub fn revision(&self) -> &str {
        &self.revision
    }
}

impl From<AnalysisFrameRef> for AnalysisFrameRefWire {
    fn from(value: AnalysisFrameRef) -> Self {
        Self {
            id: value.id,
            key: value.key,
            revision: value.revision,
        }
    }
}

impl TryFrom<AnalysisFrameRefWire> for AnalysisFrameRef {
    type Error = String;

    fn try_from(value: AnalysisFrameRefWire) -> Result<Self, Self::Error> {
        let reference = Self::new(value.key, value.revision).map_err(|error| error.to_string())?;
        if reference.id != value.id {
            return Err(
                "stored analysis-frame ID does not match canonical reference fields".to_owned(),
            );
        }
        Ok(reference)
    }
}

/// Stable reference to a selected package.
///
/// Package identifiers become their own typed carrier in the package layer.
/// This structure-level reference intentionally carries only the stable key
/// and version required to identify context semantics.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "PackageRefWire", into = "PackageRefWire")]
pub struct PackageRef {
    key: String,
    version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PackageRefWire {
    key: String,
    version: String,
}

impl PackageRef {
    /// Construct a stable package reference.
    ///
    /// # Errors
    ///
    /// Returns [`ReferenceError`] for an invalid key or version.
    pub fn new(key: impl Into<String>, version: impl Into<String>) -> Result<Self, ReferenceError> {
        Ok(Self {
            key: validate_reference("package key", key)?,
            version: validate_reference("package version", version)?,
        })
    }

    /// Return the stable package key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Return the selected package version.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }
}

impl From<PackageRef> for PackageRefWire {
    fn from(value: PackageRef) -> Self {
        Self {
            key: value.key,
            version: value.version,
        }
    }
}

impl TryFrom<PackageRefWire> for PackageRef {
    type Error = String;

    fn try_from(value: PackageRefWire) -> Result<Self, Self::Error> {
        Self::new(value.key, value.version).map_err(|error| error.to_string())
    }
}
