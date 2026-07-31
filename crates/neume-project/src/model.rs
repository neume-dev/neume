use std::collections::HashSet;
use std::path::{Component, Path};

use neume_ext_contract::ComponentCapability;
use serde::{Deserialize, Serialize};

use crate::ProjectError;

/// Current declarative project-specification schema.
pub const PROJECT_SPECIFICATION_SCHEMA_VERSION: u32 = 2;

/// Current deterministic project-lock schema.
pub const PROJECT_LOCK_SCHEMA_VERSION: u32 = 2;

/// Selection of one audio profile within a declared audio-profile root.
///
/// `neume-project` owns only this location binding. Profile contents remain
/// owned, parsed, and negotiated by `neume-rt`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioProfileBinding {
    /// Identity of an entry in `audio_profile_roots`.
    pub root: String,
    /// Safe path to one profile file, relative to that root.
    pub profile: String,
}

/// One local tree or file referenced by the project specification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentReference {
    /// Stable project-local identity.
    pub id: String,
    /// Path resolved relative to the specification file.
    pub path: String,
    /// SPDX license expression or project-specific license identifier.
    pub license: String,
    /// Permissions requested by the consumer of this content.
    #[serde(default)]
    pub permissions: Vec<String>,
}

/// One WebAssembly component and its separately owned component manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentReference {
    /// Stable project-local component identity.
    pub id: String,
    /// Component bytes resolved relative to the specification file.
    pub component: String,
    /// Component-manifest TOML resolved relative to the specification file.
    pub manifest: String,
    /// SPDX license expression or project-specific license identifier.
    pub license: String,
    /// Permissions granted to this component by project configuration.
    #[serde(default)]
    pub permissions: Vec<String>,
}

/// One exact native package required from the selected application build.
///
/// The digest identifies the compiled-in package contract that a compatible
/// build must provide. Resolution records this requirement but does not inspect
/// an application binary. It is not a path to a dynamically loaded native
/// library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePackageReference {
    /// Canonical package identity.
    pub id: String,
    /// Exact package version required from the application build.
    pub version: String,
    /// Expected SHA-256 of the application-build package contract or identity.
    pub application_build_sha256: String,
    /// SPDX license expression or project-specific license identifier.
    pub license: String,
    /// Versioned capabilities required from the compiled package.
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Declared permissions required by the package integration.
    #[serde(default)]
    pub permissions: Vec<String>,
}

/// Versioned declarative Neume project environment.
///
/// Files conventionally use the `.neume-spec.toml` suffix. This type does not
/// contain the mutable performance fields owned by `neume_live::Project`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSpecification {
    /// Specification schema version.
    pub schema_version: u32,
    /// Roots searched by the existing `.neu` import resolver.
    #[serde(default)]
    pub module_roots: Vec<ContentReference>,
    /// Sandboxed WebAssembly component and manifest pairs.
    #[serde(default)]
    pub components: Vec<ComponentReference>,
    /// Existing external-device profile trees.
    #[serde(default)]
    pub device_profile_roots: Vec<ContentReference>,
    /// Audio-profile trees, interpreted by the audio owner.
    #[serde(default)]
    pub audio_profile_roots: Vec<ContentReference>,
    /// Selected audio profile, when this project requires audio hardware.
    pub audio_profile: Option<AudioProfileBinding>,
    /// Project assets interpreted by their consuming owner.
    #[serde(default)]
    pub assets: Vec<ContentReference>,
    /// External-engine or protocol adapter configuration files.
    #[serde(default)]
    pub adapters: Vec<ContentReference>,
    /// Exact native packages required from the selected application build.
    #[serde(default)]
    pub native_packages: Vec<NativePackageReference>,
}

impl ProjectSpecification {
    pub(crate) fn normalize(mut self) -> Result<Self, ProjectError> {
        if self.schema_version != PROJECT_SPECIFICATION_SCHEMA_VERSION {
            return Err(ProjectError::SpecificationSchema {
                expected: PROJECT_SPECIFICATION_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        normalize_content("module_roots", &mut self.module_roots)?;
        normalize_components(&mut self.components)?;
        normalize_content("device_profile_roots", &mut self.device_profile_roots)?;
        normalize_content("audio_profile_roots", &mut self.audio_profile_roots)?;
        normalize_audio_profile(&self.audio_profile_roots, self.audio_profile.as_mut())?;
        normalize_content("assets", &mut self.assets)?;
        normalize_content("adapters", &mut self.adapters)?;
        normalize_native_packages(&mut self.native_packages)?;
        Ok(self)
    }

    /// Serialize the normalized specification with stable field and entry
    /// ordering.
    pub fn to_canonical_toml(&self) -> Result<String, ProjectError> {
        let normalized = self.clone().normalize()?;
        let mut source = toml::to_string_pretty(&normalized)
            .map_err(|error| ProjectError::SpecificationToml(error.to_string()))?;
        if !source.ends_with('\n') {
            source.push('\n');
        }
        Ok(source)
    }
}

/// Origin of one exact field in a resolved lock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProvenanceSource {
    /// Authored in the project specification identified by its canonical
    /// digest.
    ProjectSpecification,
    /// Derived from exact local file or directory bytes.
    LocalContent {
        /// Specification-relative path.
        path: String,
    },
    /// Derived from the existing component manifest contract.
    ComponentManifest {
        /// Specification-relative manifest path.
        path: String,
        /// SHA-256 of the exact manifest bytes.
        sha256: String,
    },
    /// Fixed by the lightweight component ABI contract.
    ComponentContract {
        /// Exact ABI identity.
        abi: String,
    },
}

/// Provenance attached to one resolved field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldProvenance {
    /// Artifact or build surface that owns the value.
    pub source: ProvenanceSource,
    /// Stable source field or byte domain used to derive the value.
    pub field: String,
}

/// One value and the exact source that supplied it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedField<T> {
    /// Effective resolved value.
    pub value: T,
    /// Source and field responsible for the value.
    pub provenance: FieldProvenance,
}

/// Kind of local content covered by a digest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    /// One ordinary file.
    File,
    /// One recursively hashed directory tree.
    Directory,
}

/// Locked local content reference with provenance for every field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedContent {
    /// Stable project-local identity.
    pub id: ResolvedField<String>,
    /// Specification-relative path.
    pub path: ResolvedField<String>,
    /// File or directory kind observed during resolution.
    pub content_kind: ResolvedField<ContentKind>,
    /// SHA-256 of the file bytes or canonical directory tree.
    pub content_sha256: ResolvedField<String>,
    /// Locked license declaration.
    pub license: ResolvedField<String>,
    /// Sorted declared permissions.
    pub permissions: ResolvedField<Vec<String>>,
}

/// Locked component identity, files, ABI, capabilities, and policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedComponent {
    /// Stable project-local identity.
    pub id: ResolvedField<String>,
    /// Component path.
    pub component_path: ResolvedField<String>,
    /// SHA-256 of component bytes.
    pub component_sha256: ResolvedField<String>,
    /// Component-manifest path.
    pub manifest_path: ResolvedField<String>,
    /// SHA-256 of component-manifest bytes.
    pub manifest_sha256: ResolvedField<String>,
    /// Exact WIT package and world identity.
    pub abi: ResolvedField<String>,
    /// Component-manifest schema version.
    pub manifest_schema_version: ResolvedField<u32>,
    /// Sorted versioned transform and generator capabilities.
    pub capabilities: ResolvedField<Vec<ComponentCapability>>,
    /// Locked license declaration.
    pub license: ResolvedField<String>,
    /// Sorted declared permissions.
    pub permissions: ResolvedField<Vec<String>>,
}

/// How a native package enters a Neume process.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativePackageSource {
    /// Requirement that must be satisfied by the selected application build.
    ApplicationBuildRequirement,
}

/// Locked native-package requirement for an application build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedNativePackage {
    /// Canonical package identity.
    pub id: ResolvedField<String>,
    /// Exact package version.
    pub version: ResolvedField<String>,
    /// Explicit compile-time source classification.
    pub source: ResolvedField<NativePackageSource>,
    /// Expected application-build package digest.
    pub application_build_sha256: ResolvedField<String>,
    /// Locked license declaration.
    pub license: ResolvedField<String>,
    /// Sorted versioned package capabilities.
    pub capabilities: ResolvedField<Vec<String>>,
    /// Sorted declared permissions.
    pub permissions: ResolvedField<Vec<String>>,
}

/// Locked location and exact bytes of the selected audio profile.
///
/// Fields carry the existing project-lock provenance model. The runtime still
/// owns profile parsing and all audio semantics.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedAudioProfileBinding {
    /// Selected `audio_profile_roots` identity.
    pub root: ResolvedField<String>,
    /// Safe path relative to the selected root.
    pub profile: ResolvedField<String>,
    /// SHA-256 of the exact selected profile file.
    pub profile_sha256: ResolvedField<String>,
}

/// Deterministic lock for one project specification.
///
/// Files conventionally use the `.neume-lock.json` suffix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectLock {
    /// Lock schema version.
    pub schema_version: u32,
    /// SHA-256 of the canonical normalized specification.
    pub specification_sha256: ResolvedField<String>,
    /// Locked module roots.
    pub module_roots: Vec<LockedContent>,
    /// Locked components.
    pub components: Vec<LockedComponent>,
    /// Locked device-profile roots.
    pub device_profile_roots: Vec<LockedContent>,
    /// Locked audio-profile roots.
    pub audio_profile_roots: Vec<LockedContent>,
    /// Locked selected audio profile, when configured.
    pub audio_profile: Option<LockedAudioProfileBinding>,
    /// Locked project assets.
    pub assets: Vec<LockedContent>,
    /// Locked adapter configuration files.
    pub adapters: Vec<LockedContent>,
    /// Locked compile-time native package set.
    pub native_packages: Vec<LockedNativePackage>,
}

impl ProjectLock {
    /// Serialize the lock as deterministic pretty JSON.
    pub fn to_canonical_json(&self) -> Result<String, ProjectError> {
        if self.schema_version != PROJECT_LOCK_SCHEMA_VERSION {
            return Err(ProjectError::LockSchema {
                expected: PROJECT_LOCK_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        let mut source = serde_json::to_string_pretty(self)?;
        source.push('\n');
        Ok(source)
    }
}

/// Whether metadata inspection verified a lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectLockStatus {
    /// No lock path was supplied for inspection.
    NotSupplied,
    /// The supplied lock exactly matches the specification and local content.
    Verified,
}

/// Metadata-only inspection result for CLI and editor consumers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectMetadata {
    /// Normalized project specification.
    pub specification: ProjectSpecification,
    /// Whether an exact lock was supplied and verified.
    pub lock_status: ProjectLockStatus,
    /// Verified lock, when supplied.
    pub lock: Option<ProjectLock>,
}

fn normalize_content(
    category: &'static str,
    values: &mut [ContentReference],
) -> Result<(), ProjectError> {
    for value in values.iter_mut() {
        validate_identity(category, &value.id)?;
        validate_local_path(&format!("{category}[{}].path", value.id), &value.path)?;
        validate_non_empty(&format!("{category}[{}].license", value.id), &value.license)?;
        normalize_strings(
            &format!("{category}[{}].permissions", value.id),
            &mut value.permissions,
        )?;
    }
    values.sort_by(|left, right| left.id.cmp(&right.id));
    reject_duplicate_ids(category, values.iter().map(|value| value.id.as_str()))
}

fn normalize_audio_profile(
    roots: &[ContentReference],
    binding: Option<&mut AudioProfileBinding>,
) -> Result<(), ProjectError> {
    let Some(binding) = binding else {
        return Ok(());
    };
    validate_identity("audio_profile.root", &binding.root)?;
    if !roots.iter().any(|root| root.id == binding.root) {
        return Err(ProjectError::InvalidField {
            field: "audio_profile.root".to_owned(),
            detail: format!(
                "unknown audio-profile root `{}`; declare it in `audio_profile_roots`",
                binding.root
            ),
        });
    }
    validate_safe_descendant_path("audio_profile.profile", &binding.profile)
}

fn normalize_components(values: &mut [ComponentReference]) -> Result<(), ProjectError> {
    for value in values.iter_mut() {
        validate_identity("components", &value.id)?;
        validate_local_path(
            &format!("components[{}].component", value.id),
            &value.component,
        )?;
        validate_local_path(
            &format!("components[{}].manifest", value.id),
            &value.manifest,
        )?;
        validate_non_empty(&format!("components[{}].license", value.id), &value.license)?;
        normalize_strings(
            &format!("components[{}].permissions", value.id),
            &mut value.permissions,
        )?;
    }
    values.sort_by(|left, right| left.id.cmp(&right.id));
    reject_duplicate_ids("components", values.iter().map(|value| value.id.as_str()))
}

fn normalize_native_packages(values: &mut [NativePackageReference]) -> Result<(), ProjectError> {
    for value in values.iter_mut() {
        validate_identity("native_packages", &value.id)?;
        validate_non_empty(
            &format!("native_packages[{}].version", value.id),
            &value.version,
        )?;
        validate_sha256(
            &format!("native_packages[{}].application_build_sha256", value.id),
            &value.application_build_sha256,
        )?;
        validate_non_empty(
            &format!("native_packages[{}].license", value.id),
            &value.license,
        )?;
        normalize_strings(
            &format!("native_packages[{}].capabilities", value.id),
            &mut value.capabilities,
        )?;
        normalize_strings(
            &format!("native_packages[{}].permissions", value.id),
            &mut value.permissions,
        )?;
    }
    values.sort_by(|left, right| left.id.cmp(&right.id));
    reject_duplicate_ids(
        "native_packages",
        values.iter().map(|value| value.id.as_str()),
    )
}

fn validate_identity(category: &'static str, identity: &str) -> Result<(), ProjectError> {
    validate_non_empty(category, identity)?;
    if identity.len() > 128
        || !identity.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '/' | '_' | '-')
        })
    {
        return Err(ProjectError::InvalidField {
            field: category.to_owned(),
            detail: format!("invalid identity `{identity}`"),
        });
    }
    Ok(())
}

fn validate_non_empty(field: &str, value: &str) -> Result<(), ProjectError> {
    if value.trim().is_empty() {
        Err(ProjectError::InvalidField {
            field: field.to_owned(),
            detail: "value must not be empty".to_owned(),
        })
    } else {
        Ok(())
    }
}

fn validate_local_path(field: &str, value: &str) -> Result<(), ProjectError> {
    validate_non_empty(field, value)?;
    let path = Path::new(value);
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::Prefix(_) | Component::RootDir))
    {
        return Err(ProjectError::AbsolutePath {
            field: field.to_owned(),
            path: value.to_owned(),
        });
    }
    Ok(())
}

pub(crate) fn validate_safe_descendant_path(field: &str, value: &str) -> Result<(), ProjectError> {
    validate_local_path(field, value)?;
    let path = Path::new(value);
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::CurDir | Component::Prefix(_) | Component::RootDir
        )
    }) {
        return Err(ProjectError::InvalidField {
            field: field.to_owned(),
            detail: "path must stay within its selected root and use only normal components"
                .to_owned(),
        });
    }
    Ok(())
}

fn normalize_strings(field: &str, values: &mut Vec<String>) -> Result<(), ProjectError> {
    for value in values.iter() {
        validate_non_empty(field, value)?;
    }
    values.sort();
    values.dedup();
    Ok(())
}

fn reject_duplicate_ids<'a>(
    category: &'static str,
    identities: impl IntoIterator<Item = &'a str>,
) -> Result<(), ProjectError> {
    let mut seen = HashSet::new();
    for identity in identities {
        if !seen.insert(identity) {
            return Err(ProjectError::DuplicateIdentity {
                category,
                identity: identity.to_owned(),
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_sha256(field: &str, value: &str) -> Result<(), ProjectError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ProjectError::InvalidField {
            field: field.to_owned(),
            detail: "expected a lowercase 64-character SHA-256 digest".to_owned(),
        });
    }
    Ok(())
}
