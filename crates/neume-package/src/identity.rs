//! Canonical package and registry identities.

use std::error::Error;
use std::fmt;

use neume_cat::registration::{StableKey, StableKeyError};
use serde::{Deserialize, Serialize};

/// Canonical reverse-domain-style package identity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageId(StableKey);

impl PackageId {
    /// Validate a package identity.
    ///
    /// Package identifiers contain at least two nonempty dot-separated
    /// lowercase ASCII segments. Segments may also contain digits, `_`, and
    /// `-`, and must begin with a letter or digit.
    pub fn new(value: impl Into<String>) -> Result<Self, PackageIdError> {
        let key = StableKey::new(value.into()).map_err(PackageIdError::StableKey)?;
        let segments: Vec<_> = key.as_str().split('.').collect();
        if segments.len() < 2 {
            return Err(PackageIdError::NotNamespaced);
        }
        if segments
            .iter()
            .any(|segment| segment.is_empty() || segment.contains(['/', ':']))
        {
            return Err(PackageIdError::InvalidSegment);
        }
        Ok(Self(key))
    }

    /// Borrow the canonical text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Borrow the underlying interoperable key.
    #[must_use]
    pub const fn stable_key(&self) -> &StableKey {
        &self.0
    }
}

impl fmt::Display for PackageId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Invalid package identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageIdError {
    /// The interoperable stable-key syntax was invalid.
    StableKey(StableKeyError),
    /// The identifier did not contain a namespace and local name.
    NotNamespaced,
    /// A namespace segment was empty or contained reserved separators.
    InvalidSegment,
}

impl fmt::Display for PackageIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StableKey(error) => write!(formatter, "invalid package key: {error}"),
            Self::NotNamespaced => {
                formatter.write_str("package id must contain at least two dot-separated segments")
            }
            Self::InvalidSegment => formatter.write_str("package id contains an invalid segment"),
        }
    }
}

impl Error for PackageIdError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::StableKey(error) => Some(error),
            Self::NotNamespaced | Self::InvalidSegment => None,
        }
    }
}

/// Exact package version used for reproducible dependency resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PackageVersion {
    /// Breaking-change component.
    pub major: u64,
    /// Feature component.
    pub minor: u64,
    /// Patch component.
    pub patch: u64,
}

impl PackageVersion {
    /// Construct an exact version.
    #[must_use]
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for PackageVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Canonical identity of one registry lineage.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegistryId(StableKey);

impl RegistryId {
    /// Validate a registry identity.
    pub fn new(value: impl Into<String>) -> Result<Self, StableKeyError> {
        StableKey::new(value).map(Self)
    }

    /// Borrow the canonical text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for RegistryId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
