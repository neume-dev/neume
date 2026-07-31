//! Metadata-only contract for Neume WebAssembly components.
//!
//! This crate owns the component manifest schema and stable ABI identity. It
//! intentionally has no WebAssembly engine dependency. Metadata consumers can
//! therefore inspect and lock a component without compiling or activating it.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current component-manifest schema.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Exact WIT package and world implemented by a component.
pub const COMPONENT_ABI_ID: &str = "neume:ext/transform@1.0.0";

/// Capability-contract revision shared by transform and generator exports.
pub const COMPONENT_CAPABILITY_VERSION: u32 = 1;

/// One transform name exported by a component's `apply` function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransformManifest {
    /// Registry key used for this transform.
    pub name: String,
}

/// Optional generator exported by a component's `unfold` function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratorManifest {
    /// Diagnostic name for the generator.
    pub name: String,
}

/// Validated declaration of one WebAssembly component's exports.
///
/// Project configuration does not belong here. This record owns only the
/// exports implemented by one component under [`COMPONENT_ABI_ID`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Manifest format version. Must equal [`MANIFEST_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Names presented as ordinary transform-registry entries.
    #[serde(default)]
    pub transforms: Vec<TransformManifest>,
    /// Optional stateful stream generator.
    #[serde(default)]
    pub generator: Option<GeneratorManifest>,
}

impl Manifest {
    /// Parse and validate a TOML manifest.
    pub fn from_toml(source: &str) -> Result<Self, ManifestError> {
        let manifest: Self = toml::from_str(source)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validate versioning, names, uniqueness, and export presence.
    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(ManifestError::Invalid(format!(
                "unsupported schema_version {}; expected {MANIFEST_SCHEMA_VERSION}",
                self.schema_version
            )));
        }
        if self.transforms.is_empty() && self.generator.is_none() {
            return Err(ManifestError::Invalid(
                "at least one transform or generator must be declared".to_owned(),
            ));
        }
        if self.transforms.len() > 64 {
            return Err(ManifestError::Invalid(
                "a component may declare at most 64 transforms".to_owned(),
            ));
        }

        let mut names = HashSet::new();
        for transform in &self.transforms {
            validate_name(&transform.name)?;
            if !names.insert(transform.name.as_str()) {
                return Err(ManifestError::Invalid(format!(
                    "duplicate transform name `{}`",
                    transform.name
                )));
            }
        }
        if let Some(generator) = &self.generator {
            validate_name(&generator.name)?;
            if !names.insert(generator.name.as_str()) {
                return Err(ManifestError::Invalid(format!(
                    "generator name `{}` duplicates a transform name",
                    generator.name
                )));
            }
        }
        Ok(())
    }

    /// Return stable capability identities in canonical order.
    #[must_use]
    pub fn capabilities(&self) -> Vec<ComponentCapability> {
        let mut capabilities = self
            .transforms
            .iter()
            .map(|transform| ComponentCapability {
                kind: ComponentCapabilityKind::Transform,
                name: transform.name.clone(),
                version: COMPONENT_CAPABILITY_VERSION,
            })
            .collect::<Vec<_>>();
        if let Some(generator) = &self.generator {
            capabilities.push(ComponentCapability {
                kind: ComponentCapabilityKind::Generator,
                name: generator.name.clone(),
                version: COMPONENT_CAPABILITY_VERSION,
            });
        }
        capabilities.sort();
        capabilities
    }
}

/// Kind of callable capability declared by a component manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentCapabilityKind {
    /// Stateless pattern transform reached through `apply`.
    Transform,
    /// Stateful stream generator reached through `unfold`.
    Generator,
}

/// Versioned capability identity derived from a component manifest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentCapability {
    /// Transform or generator capability.
    pub kind: ComponentCapabilityKind,
    /// Manifest-declared registry or diagnostic name.
    pub name: String,
    /// Capability-contract revision.
    pub version: u32,
}

/// Failure to parse or validate a component manifest.
#[derive(Debug, Error)]
pub enum ManifestError {
    /// TOML parsing failed.
    #[error("invalid extension manifest TOML: {0}")]
    Toml(#[from] toml::de::Error),
    /// A parsed manifest violates the supported contract.
    #[error("invalid extension manifest: {0}")]
    Invalid(String),
}

fn validate_name(name: &str) -> Result<(), ManifestError> {
    if name.is_empty() || name.len() > 64 {
        return Err(ManifestError::Invalid(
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
        return Err(ManifestError::Invalid(format!(
            "invalid extension name `{name}`; use lowercase ASCII letters, digits, `_`, or `-`"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_existing_manifest_shape() {
        let manifest = Manifest::from_toml(
            "schema_version = 1\n[[transforms]]\nname = \"transpose\"\n[generator]\nname = \"walk\"\n",
        )
        .unwrap();
        assert_eq!(manifest.transforms[0].name, "transpose");
        assert_eq!(manifest.generator.unwrap().name, "walk");
    }

    #[test]
    fn capabilities_are_canonical_and_versioned() {
        let manifest = Manifest {
            schema_version: MANIFEST_SCHEMA_VERSION,
            transforms: vec![
                TransformManifest {
                    name: "zeta".to_owned(),
                },
                TransformManifest {
                    name: "alpha".to_owned(),
                },
            ],
            generator: Some(GeneratorManifest {
                name: "stream".to_owned(),
            }),
        };
        let capabilities = manifest.capabilities();
        assert_eq!(capabilities[0].kind, ComponentCapabilityKind::Transform);
        assert_eq!(capabilities[0].name, "alpha");
        assert!(
            capabilities
                .iter()
                .all(|capability| capability.version == COMPONENT_CAPABILITY_VERSION)
        );
    }

    #[test]
    fn abi_identity_is_derived_from_the_host_wit_package_and_world() {
        let wit = include_str!("../../neume-ext/wit/transform.wit");
        let package = wit
            .lines()
            .find_map(|line| line.trim().strip_prefix("package "))
            .and_then(|line| line.strip_suffix(';'))
            .expect("WIT declares a package");
        let world = wit
            .lines()
            .find_map(|line| line.trim().strip_prefix("world "))
            .and_then(|line| line.split_whitespace().next())
            .expect("WIT declares a world");
        let (namespace, version) = package.split_once('@').expect("versioned WIT package");
        assert_eq!(COMPONENT_ABI_ID, format!("{namespace}/{world}@{version}"));
    }

    #[test]
    fn rejects_duplicates_and_unknown_fields() {
        assert!(
            Manifest::from_toml(
                "schema_version = 1\n[[transforms]]\nname = \"same\"\n[[transforms]]\nname = \"same\"\n"
            )
            .is_err()
        );
        assert!(Manifest::from_toml("schema_version = 1\nunknown = true\n").is_err());
    }
}
