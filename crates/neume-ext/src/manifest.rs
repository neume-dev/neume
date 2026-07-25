//! Extension manifest parsing and validation.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::ExtError;

/// Current extension-manifest schema.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

/// One lens name exported by a component's `apply` function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LensManifest {
    /// Registry key used for this lens.
    pub name: String,
}

/// Optional generator exported by a component's `unfold` function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratorManifest {
    /// Diagnostic name for the generator.
    pub name: String,
}

/// Validated declaration of a WebAssembly extension's exports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Manifest format version. Must equal [`MANIFEST_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Names presented as ordinary entries in a `LensRegistry`.
    #[serde(default)]
    pub lenses: Vec<LensManifest>,
    /// Optional stateful stream generator.
    #[serde(default)]
    pub generator: Option<GeneratorManifest>,
}

impl Manifest {
    /// Parse and validate a TOML manifest.
    ///
    /// # Errors
    ///
    /// Returns [`ExtError::ManifestToml`] for malformed TOML and
    /// [`ExtError::InvalidManifest`] for a structurally invalid declaration.
    pub fn from_toml(source: &str) -> Result<Self, ExtError> {
        let manifest: Self =
            toml::from_str(source).map_err(|error| ExtError::ManifestToml(error.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validate versioning, names, uniqueness, and export presence.
    ///
    /// # Errors
    ///
    /// Returns [`ExtError::InvalidManifest`] when an invariant is violated.
    pub fn validate(&self) -> Result<(), ExtError> {
        if self.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(ExtError::InvalidManifest(format!(
                "unsupported schema_version {}; expected {MANIFEST_SCHEMA_VERSION}",
                self.schema_version
            )));
        }
        if self.lenses.is_empty() && self.generator.is_none() {
            return Err(ExtError::InvalidManifest(
                "at least one lens or generator must be declared".to_owned(),
            ));
        }
        if self.lenses.len() > 64 {
            return Err(ExtError::InvalidManifest(
                "a component may declare at most 64 lenses".to_owned(),
            ));
        }

        let mut names = HashSet::new();
        for lens in &self.lenses {
            validate_name(&lens.name)?;
            if !names.insert(lens.name.as_str()) {
                return Err(ExtError::InvalidManifest(format!(
                    "duplicate lens name `{}`",
                    lens.name
                )));
            }
        }
        if let Some(generator) = &self.generator {
            validate_name(&generator.name)?;
            if !names.insert(generator.name.as_str()) {
                return Err(ExtError::InvalidManifest(format!(
                    "generator name `{}` duplicates a lens name",
                    generator.name
                )));
            }
        }
        Ok(())
    }
}

fn validate_name(name: &str) -> Result<(), ExtError> {
    if name.is_empty() || name.len() > 64 {
        return Err(ExtError::InvalidManifest(
            "extension names must contain 1..=64 bytes".to_owned(),
        ));
    }
    let mut chars = name.chars();
    let first = chars.next().expect("non-empty checked above");
    if !first.is_ascii_lowercase()
        || !chars.all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '_' | '-')
        })
    {
        return Err(ExtError::InvalidManifest(format!(
            "invalid extension name `{name}`; use lowercase ASCII letters, digits, `_`, or `-`"
        )));
    }
    Ok(())
}
