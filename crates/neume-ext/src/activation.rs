//! Verified project activation at the WebAssembly application edge.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component as PathComponent, Path, PathBuf};
use std::sync::Arc;

use neume_ext_contract::{COMPONENT_ABI_ID, ComponentCapability, Manifest, ManifestError};
use neume_pattern_transform::{PatternTransform, PatternTransformError, PatternTransformRegistry};
use neume_project::{
    ComponentReference, LockedComponent, ProjectError, ProjectLock, load_lock, load_specification,
    verify_lock,
};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{ExtError, ExtensionHost, WasmGenerator};

/// Failure to verify, prepare, or atomically publish project extensions.
#[derive(Debug, Error)]
pub enum ActivationError {
    /// Project specification or lock verification failed before activation.
    #[error(transparent)]
    Project(#[from] ProjectError),
    /// A requested component identity is absent from the exact verified lock.
    #[error("component `{component}` is not declared by the verified project lock")]
    UndeclaredComponent {
        /// Requested project-local identity.
        component: String,
    },
    /// One selection requested the same declared component more than once.
    #[error("component `{component}` was requested for activation more than once")]
    DuplicateRequestedComponent {
        /// Repeated project-local identity.
        component: String,
    },
    /// A locked path was not a normal descendant of the specification root.
    #[error("unsafe locked {field} path for component `{component}` at `{path}`: {detail}")]
    UnsafePath {
        /// Project-local component identity.
        component: String,
        /// Component or manifest path field.
        field: &'static str,
        /// Rejected path.
        path: PathBuf,
        /// Stable rejection reason.
        detail: &'static str,
    },
    /// Exact locked bytes could not be read after project verification.
    #[error("could not read locked {field} for component `{component}` at `{path}`: {source}")]
    Read {
        /// Project-local component identity.
        component: String,
        /// Component or manifest path field.
        field: &'static str,
        /// Resolved path.
        path: PathBuf,
        /// Filesystem error.
        #[source]
        source: std::io::Error,
    },
    /// Bytes changed between exact project verification and preparation.
    #[error(
        "locked {field} digest changed during activation for component `{component}`: expected {expected}, got {actual}"
    )]
    DigestChanged {
        /// Project-local component identity.
        component: String,
        /// Component or manifest path field.
        field: &'static str,
        /// Digest from the verified lock.
        expected: String,
        /// Digest of the activation bytes.
        actual: String,
    },
    /// Exact manifest bytes were not UTF-8.
    #[error("component `{component}` manifest `{path}` is not UTF-8")]
    ManifestEncoding {
        /// Project-local component identity.
        component: String,
        /// Exact manifest path.
        path: PathBuf,
    },
    /// Exact manifest bytes failed the separately owned component contract.
    #[error("component `{component}` manifest `{path}` is invalid: {source}")]
    Manifest {
        /// Project-local component identity.
        component: String,
        /// Exact manifest path.
        path: PathBuf,
        /// Manifest contract error.
        #[source]
        source: Box<ManifestError>,
    },
    /// Verified declaration, lock, and manifest facts did not agree exactly.
    #[error(
        "component `{component}` metadata mismatch at `{field}`: expected `{expected}`, got `{actual}`"
    )]
    MetadataMismatch {
        /// Project-local component identity.
        component: String,
        /// Stable compared field.
        field: &'static str,
        /// Expected declaration or contract value.
        expected: String,
        /// Value observed in the verified lock or manifest.
        actual: String,
    },
    /// Compilation, import validation, ABI validation, or resource checks failed.
    #[error("component `{component}` could not be prepared: {source}")]
    Host {
        /// Project-local component identity.
        component: String,
        /// Existing bounded-host failure.
        #[source]
        source: ExtError,
    },
    /// Two owners attempted to publish one exported name.
    #[error(
        "duplicate exported name `{name}` from {second_owner}; already supplied by {first_owner}"
    )]
    DuplicateExportName {
        /// Existing transform or generator name.
        name: String,
        /// First owner observed in canonical order.
        first_owner: String,
        /// Colliding owner.
        second_owner: String,
    },
    /// A staged transform unexpectedly failed registry insertion.
    #[error("could not publish transform `{name}`: {source}")]
    TransformRegistry {
        /// Manifest-declared transform name.
        name: String,
        /// Existing transform-registry validation error.
        #[source]
        source: PatternTransformError,
    },
}

/// Immutable deterministic collection of activated stateful generators.
#[derive(Clone, Default)]
pub struct WasmGeneratorRegistry {
    entries: BTreeMap<String, WasmGenerator>,
}

/// Executable extension kind published by project activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivatedExtensionKind {
    /// A component using the bounded Neume WebAssembly ABI.
    WebAssemblyComponent,
}

/// Trust boundary applied by the extension host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivatedExtensionTrust {
    /// Portable bytecode with no imports and explicit resource limits.
    SandboxedPortable,
}

/// Exact locked files from which an activated extension originated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivatedExtensionOrigin {
    /// Project-relative component path.
    pub component_path: String,
    /// Digest of the exact activated component bytes.
    pub component_sha256: String,
    /// Project-relative manifest path.
    pub manifest_path: String,
    /// Digest of the exact parsed manifest bytes.
    pub manifest_sha256: String,
}

/// Versioned contracts used by one activated component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivatedExtensionVersion {
    /// Exact WIT package and world identity.
    pub abi: String,
    /// Version of the separately owned component manifest schema.
    pub manifest_schema: u32,
}

/// Read-only evidence for one successfully activated locked component.
///
/// This is activation evidence, not an extension registry. Executable lookup
/// remains in [`PatternTransformRegistry`] and [`WasmGeneratorRegistry`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivatedExtensionMetadata {
    /// Stable project-local component identity.
    pub identity: String,
    /// Executable representation selected by activation.
    pub kind: ActivatedExtensionKind,
    /// Exact locked files and digests used for activation.
    pub origin: ActivatedExtensionOrigin,
    /// Exact ABI and manifest schema versions.
    pub version: ActivatedExtensionVersion,
    /// SPDX expression or project-specific locked license declaration.
    pub license: String,
    /// Sorted project policy labels, which do not grant host imports.
    pub permissions: Vec<String>,
    /// Sorted versioned transform and generator capabilities.
    pub capabilities: Vec<ComponentCapability>,
    /// Host trust boundary applied to the executable bytes.
    pub trust: ActivatedExtensionTrust,
}

impl std::fmt::Debug for WasmGeneratorRegistry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WasmGeneratorRegistry")
            .field("names", &self.entries.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl WasmGeneratorRegistry {
    /// Borrow one generator by its existing manifest name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&WasmGenerator> {
        self.entries.get(name)
    }

    /// Iterate generator names in deterministic lexical order.
    pub fn names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Number of activated generators.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no component declared a generator.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Frozen registries prepared from one exactly verified project lock.
#[derive(Clone)]
pub struct ProjectExtensionActivation {
    transforms: Arc<PatternTransformRegistry>,
    generators: WasmGeneratorRegistry,
    metadata: Vec<ActivatedExtensionMetadata>,
}

impl std::fmt::Debug for ProjectExtensionActivation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProjectExtensionActivation")
            .field("transforms", &self.transforms.names())
            .field("generators", &self.generators)
            .field("metadata", &self.metadata)
            .finish()
    }
}

impl ProjectExtensionActivation {
    /// Complete transform registry, including the caller-provided base entries.
    #[must_use]
    pub fn transforms(&self) -> &PatternTransformRegistry {
        &self.transforms
    }

    /// Activated stateful generators.
    #[must_use]
    pub const fn generators(&self) -> &WasmGeneratorRegistry {
        &self.generators
    }

    /// Canonical activation evidence in project component identity order.
    #[must_use]
    pub fn metadata(&self) -> &[ActivatedExtensionMetadata] {
        &self.metadata
    }

    /// Consume the frozen activation for handoff to application-owned roots
    /// and inspection surfaces.
    #[must_use]
    pub fn into_parts(
        self,
    ) -> (
        Arc<PatternTransformRegistry>,
        WasmGeneratorRegistry,
        Vec<ActivatedExtensionMetadata>,
    ) {
        (self.transforms, self.generators, self.metadata)
    }
}

impl ExtensionHost {
    /// Activate every component from one exact verified project lock.
    ///
    /// All bytes, metadata, host instances, and exported names are prepared
    /// before either registry is published in the returned frozen value.
    ///
    /// # Errors
    ///
    /// Returns [`ActivationError`] for project verification, safe resolution,
    /// exact-byte, manifest, host, or duplicate-name failures.
    pub fn activate_locked_project(
        &self,
        specification_path: &Path,
        lock_path: &Path,
        base_transforms: PatternTransformRegistry,
    ) -> Result<ProjectExtensionActivation, ActivationError> {
        self.activate_locked_project_selection(specification_path, lock_path, None, base_transforms)
    }

    /// Activate a named subset from one exact verified project lock.
    ///
    /// Component names are project-local identities already declared by the
    /// specification and lock. This method never accepts an arbitrary path.
    ///
    /// # Errors
    ///
    /// Returns [`ActivationError::UndeclaredComponent`] for an unknown name,
    /// [`ActivationError::DuplicateRequestedComponent`] for a repeated name,
    /// or the same preparation failures as [`Self::activate_locked_project`].
    pub fn activate_locked_project_components<I, S>(
        &self,
        specification_path: &Path,
        lock_path: &Path,
        component_ids: I,
        base_transforms: PatternTransformRegistry,
    ) -> Result<ProjectExtensionActivation, ActivationError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut selected = BTreeSet::new();
        for component in component_ids {
            let component = component.as_ref().to_owned();
            if !selected.insert(component.clone()) {
                return Err(ActivationError::DuplicateRequestedComponent { component });
            }
        }
        self.activate_locked_project_selection(
            specification_path,
            lock_path,
            Some(&selected),
            base_transforms,
        )
    }

    fn activate_locked_project_selection(
        &self,
        specification_path: &Path,
        lock_path: &Path,
        selected: Option<&BTreeSet<String>>,
        mut base_transforms: PatternTransformRegistry,
    ) -> Result<ProjectExtensionActivation, ActivationError> {
        let specification = load_specification(specification_path)?;
        let lock = load_lock(lock_path)?;
        verify_lock(specification_path, &lock)?;
        validate_selection(&lock, selected)?;

        let base = specification_path
            .parent()
            .unwrap_or_else(|| Path::new("."));
        let mut exported_names = base_transforms
            .names()
            .into_iter()
            .map(|name| (name, "the injected transform registry".to_owned()))
            .collect::<BTreeMap<_, _>>();
        let mut staged_transforms = Vec::new();
        let mut staged_generators = Vec::new();
        let mut staged_metadata = Vec::new();

        for locked in &lock.components {
            if selected.is_some_and(|selected| !selected.contains(&locked.id.value)) {
                continue;
            }
            let declaration = specification
                .components
                .iter()
                .find(|component| component.id == locked.id.value)
                .ok_or_else(|| ActivationError::UndeclaredComponent {
                    component: locked.id.value.clone(),
                })?;
            validate_declaration(declaration, locked)?;

            let manifest_file = read_locked_file(
                base,
                &locked.id.value,
                "manifest",
                &locked.manifest_path.value,
                &locked.manifest_sha256.value,
            )?;
            let manifest_source = std::str::from_utf8(&manifest_file.bytes).map_err(|_| {
                ActivationError::ManifestEncoding {
                    component: locked.id.value.clone(),
                    path: manifest_file.path.clone(),
                }
            })?;
            let manifest = Manifest::from_toml(manifest_source).map_err(|source| {
                ActivationError::Manifest {
                    component: locked.id.value.clone(),
                    path: manifest_file.path.clone(),
                    source: Box::new(source),
                }
            })?;
            validate_manifest(locked, &manifest)?;

            let component_file = read_locked_file(
                base,
                &locked.id.value,
                "component",
                &locked.component_path.value,
                &locked.component_sha256.value,
            )?;
            let loaded = self
                .load(&component_file.bytes, &manifest)
                .map_err(|source| ActivationError::Host {
                    component: locked.id.value.clone(),
                    source,
                })?;

            staged_metadata.push(ActivatedExtensionMetadata {
                identity: locked.id.value.clone(),
                kind: ActivatedExtensionKind::WebAssemblyComponent,
                origin: ActivatedExtensionOrigin {
                    component_path: locked.component_path.value.clone(),
                    component_sha256: locked.component_sha256.value.clone(),
                    manifest_path: locked.manifest_path.value.clone(),
                    manifest_sha256: locked.manifest_sha256.value.clone(),
                },
                version: ActivatedExtensionVersion {
                    abi: locked.abi.value.clone(),
                    manifest_schema: locked.manifest_schema_version.value,
                },
                license: locked.license.value.clone(),
                permissions: locked.permissions.value.clone(),
                capabilities: locked.capabilities.value.clone(),
                trust: ActivatedExtensionTrust::SandboxedPortable,
            });

            for transform in loaded.transforms() {
                let owner = format!("component `{}` transform", locked.id.value);
                reserve_export_name(&mut exported_names, transform.name(), owner)?;
                staged_transforms.push((transform.name().to_owned(), transform.clone()));
            }
            if let Some(generator) = loaded.generator() {
                let owner = format!("component `{}` generator", locked.id.value);
                reserve_export_name(&mut exported_names, generator.name(), owner)?;
                staged_generators.push((generator.name().to_owned(), generator.clone()));
            }
        }

        for (name, transform) in staged_transforms {
            let transform: Arc<dyn PatternTransform> = transform;
            let replaced = base_transforms.insert(transform).map_err(|source| {
                ActivationError::TransformRegistry {
                    name: name.clone(),
                    source,
                }
            })?;
            debug_assert!(replaced.is_none(), "duplicates were rejected before commit");
        }
        let generators = WasmGeneratorRegistry {
            entries: staged_generators.into_iter().collect(),
        };
        Ok(ProjectExtensionActivation {
            transforms: Arc::new(base_transforms),
            generators,
            metadata: staged_metadata,
        })
    }
}

fn validate_selection(
    lock: &ProjectLock,
    selected: Option<&BTreeSet<String>>,
) -> Result<(), ActivationError> {
    let Some(selected) = selected else {
        return Ok(());
    };
    for component in selected {
        if !lock
            .components
            .iter()
            .any(|locked| locked.id.value == *component)
        {
            return Err(ActivationError::UndeclaredComponent {
                component: component.clone(),
            });
        }
    }
    Ok(())
}

fn validate_declaration(
    declaration: &ComponentReference,
    locked: &LockedComponent,
) -> Result<(), ActivationError> {
    compare(&declaration.id, &locked.id.value, &declaration.id, "id")?;
    compare(
        &declaration.id,
        &locked.component_path.value,
        &declaration.component,
        "component_path",
    )?;
    compare(
        &declaration.id,
        &locked.manifest_path.value,
        &declaration.manifest,
        "manifest_path",
    )?;
    compare(
        &declaration.id,
        &locked.license.value,
        &declaration.license,
        "license",
    )?;
    compare(
        &declaration.id,
        &format!("{:?}", locked.permissions.value),
        &format!("{:?}", declaration.permissions),
        "permissions",
    )?;
    compare(&declaration.id, &locked.abi.value, COMPONENT_ABI_ID, "abi")
}

fn validate_manifest(locked: &LockedComponent, manifest: &Manifest) -> Result<(), ActivationError> {
    compare(
        &locked.id.value,
        &locked.manifest_schema_version.value.to_string(),
        &manifest.schema_version.to_string(),
        "manifest_schema_version",
    )?;
    compare(
        &locked.id.value,
        &format!("{:?}", locked.capabilities.value),
        &format!("{:?}", manifest.capabilities()),
        "capabilities",
    )
}

fn compare(
    component: &str,
    actual: &str,
    expected: &str,
    field: &'static str,
) -> Result<(), ActivationError> {
    if actual == expected {
        Ok(())
    } else {
        Err(ActivationError::MetadataMismatch {
            component: component.to_owned(),
            field,
            expected: expected.to_owned(),
            actual: actual.to_owned(),
        })
    }
}

struct LockedFile {
    path: PathBuf,
    bytes: Vec<u8>,
}

fn read_locked_file(
    base: &Path,
    component: &str,
    field: &'static str,
    relative: &str,
    expected_digest: &str,
) -> Result<LockedFile, ActivationError> {
    let path = safe_locked_path(base, component, field, relative)?;
    let bytes = fs::read(&path).map_err(|source| ActivationError::Read {
        component: component.to_owned(),
        field,
        path: path.clone(),
        source,
    })?;
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if actual != expected_digest {
        return Err(ActivationError::DigestChanged {
            component: component.to_owned(),
            field,
            expected: expected_digest.to_owned(),
            actual,
        });
    }
    Ok(LockedFile { path, bytes })
}

fn safe_locked_path(
    base: &Path,
    component: &str,
    field: &'static str,
    relative: &str,
) -> Result<PathBuf, ActivationError> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|part| !matches!(part, PathComponent::Normal(_)))
    {
        return Err(ActivationError::UnsafePath {
            component: component.to_owned(),
            field,
            path: relative_path.to_path_buf(),
            detail: "path must use only normal relative components",
        });
    }

    let canonical_base = fs::canonicalize(base).map_err(|source| ActivationError::Read {
        component: component.to_owned(),
        field,
        path: base.to_path_buf(),
        source,
    })?;
    let mut cursor = canonical_base.clone();
    for part in relative_path.components() {
        let PathComponent::Normal(part) = part else {
            unreachable!("normal components checked above");
        };
        cursor.push(part);
        let metadata = fs::symlink_metadata(&cursor).map_err(|source| ActivationError::Read {
            component: component.to_owned(),
            field,
            path: cursor.clone(),
            source,
        })?;
        if metadata.file_type().is_symlink() {
            return Err(ActivationError::UnsafePath {
                component: component.to_owned(),
                field,
                path: cursor,
                detail: "symbolic links are not activated",
            });
        }
    }
    let canonical_path = fs::canonicalize(&cursor).map_err(|source| ActivationError::Read {
        component: component.to_owned(),
        field,
        path: cursor.clone(),
        source,
    })?;
    if !canonical_path.starts_with(&canonical_base) {
        return Err(ActivationError::UnsafePath {
            component: component.to_owned(),
            field,
            path: canonical_path,
            detail: "resolved path escapes the specification directory",
        });
    }
    Ok(canonical_path)
}

fn reserve_export_name(
    owners: &mut BTreeMap<String, String>,
    name: &str,
    owner: String,
) -> Result<(), ActivationError> {
    if let Some(first_owner) = owners.insert(name.to_owned(), owner.clone()) {
        return Err(ActivationError::DuplicateExportName {
            name: name.to_owned(),
            first_owner,
            second_owner: owner,
        });
    }
    Ok(())
}
