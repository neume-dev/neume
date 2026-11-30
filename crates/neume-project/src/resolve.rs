use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use neume_ext_contract::{COMPONENT_ABI_ID, Manifest, ManifestError};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::model::{validate_safe_descendant_path, validate_sha256};
use crate::{
    AudioProfileBinding, ComponentReference, ContentKind, ContentReference, FieldProvenance,
    LockedAudioProfileBinding, LockedComponent, LockedContent, LockedNativePackage,
    NativePackageReference, NativePackageSource, PROJECT_LOCK_SCHEMA_VERSION, ProjectLock,
    ProjectLockStatus, ProjectMetadata, ProjectSpecification, ProvenanceSource, ResolvedField,
};

/// Failure to parse, resolve, lock, or verify a project specification.
#[derive(Debug, Error)]
pub enum ProjectError {
    /// Project-specification TOML is malformed.
    #[error("project specification TOML error: {0}")]
    SpecificationToml(String),
    /// Project-lock JSON is malformed.
    #[error("project lock JSON error: {0}")]
    LockJson(#[from] serde_json::Error),
    /// Project specification uses an unsupported schema.
    #[error("project specification schema mismatch: expected {expected}, got {actual}")]
    SpecificationSchema {
        /// Schema required by this build.
        expected: u32,
        /// Schema carried by the specification.
        actual: u32,
    },
    /// Project lock uses an unsupported schema.
    #[error("project lock schema mismatch: expected {expected}, got {actual}")]
    LockSchema {
        /// Schema required by this build.
        expected: u32,
        /// Schema carried by the lock.
        actual: u32,
    },
    /// A specification field is malformed.
    #[error("invalid project field `{field}`: {detail}")]
    InvalidField {
        /// Stable field path.
        field: String,
        /// Validation detail.
        detail: String,
    },
    /// A local reference was absolute rather than specification-relative.
    #[error("project field `{field}` must be relative to the specification, got `{path}`")]
    AbsolutePath {
        /// Stable field path.
        field: String,
        /// Rejected absolute path.
        path: String,
    },
    /// Two declarations use the same identity within one category.
    #[error("duplicate project {category} identity `{identity}`")]
    DuplicateIdentity {
        /// Specification collection containing the duplicate.
        category: &'static str,
        /// Repeated identity.
        identity: String,
    },
    /// A referenced local file or directory is missing.
    #[error("locked content for `{field}` is missing at `{path}`")]
    MissingContent {
        /// Field that owns the path.
        field: String,
        /// Missing path.
        path: PathBuf,
    },
    /// A reference points to a symlink or unsupported filesystem object.
    #[error("unsupported local content for `{field}` at `{path}`: {detail}")]
    UnsupportedContent {
        /// Field that owns the path.
        field: String,
        /// Unsupported path.
        path: PathBuf,
        /// Filesystem detail.
        detail: String,
    },
    /// A filesystem operation failed.
    #[error("could not {operation} `{path}`: {source}")]
    Io {
        /// Failed operation.
        operation: &'static str,
        /// Affected path.
        path: PathBuf,
        /// Underlying filesystem error.
        #[source]
        source: std::io::Error,
    },
    /// A component manifest failed its separately owned contract.
    #[error("component `{component}` manifest `{path}` is invalid: {source}")]
    ComponentManifest {
        /// Project-local component identity.
        component: String,
        /// Manifest path.
        path: PathBuf,
        /// Contract error.
        #[source]
        source: Box<ManifestError>,
    },
    /// The canonical specification no longer matches the lock.
    #[error("project specification changed: expected SHA-256 {expected}, got {actual}")]
    SpecificationChanged {
        /// Digest carried by the lock.
        expected: String,
        /// Digest of the current canonical specification.
        actual: String,
    },
    /// Locked local bytes changed without updating the lock.
    #[error(
        "locked content changed for `{field}` at `{path}`: expected SHA-256 {expected}, got {actual}"
    )]
    ContentChanged {
        /// Field whose content changed.
        field: String,
        /// Changed path.
        path: PathBuf,
        /// Digest carried by the lock.
        expected: String,
        /// Digest of current bytes.
        actual: String,
    },
    /// A locked file became a directory or a locked directory became a file.
    #[error("locked content kind changed for `{field}` at `{path}`")]
    ContentKindChanged {
        /// Field whose content kind changed.
        field: String,
        /// Changed path.
        path: PathBuf,
    },
    /// Resolved metadata differs despite matching specification and bytes.
    #[error("project lock metadata differs at `{field}`")]
    LockMetadataChanged {
        /// First differing lock field.
        field: String,
    },
    /// A path cannot be represented portably in the lock.
    #[error("project path is not valid UTF-8: `{0}`")]
    NonUtf8Path(PathBuf),
}

/// Opaque bytes and provenance of the selected, lock-verified audio profile.
///
/// `neume-project` owns selection and lock verification but never interprets
/// the profile language. Applications pass `bytes` to the runtime audio
/// owner's parser before constructing a live runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedAudioProfile {
    /// Filesystem path resolved from the specification and its selected root.
    pub path: PathBuf,
    /// SHA-256 locked for the exact selected profile bytes.
    pub sha256: String,
    /// Exact selected bytes whose digest matches `sha256`.
    pub bytes: Vec<u8>,
}

/// Load, validate, and normalize a `.neume-spec.toml` document.
pub fn load_specification(path: &Path) -> Result<ProjectSpecification, ProjectError> {
    let source = read_to_string(path, "read project specification")?;
    let specification: ProjectSpecification = toml::from_str(&source)
        .map_err(|error| ProjectError::SpecificationToml(error.to_string()))?;
    specification.normalize()
}

/// Load and structurally validate a `.neume-lock.json` document.
pub fn load_lock(path: &Path) -> Result<ProjectLock, ProjectError> {
    let source = read_to_string(path, "read project lock")?;
    let lock: ProjectLock = serde_json::from_str(&source)?;
    validate_lock(&lock)?;
    Ok(lock)
}

/// Generate a deterministic lock from local content without network access.
pub fn generate_lock(specification_path: &Path) -> Result<ProjectLock, ProjectError> {
    let specification = load_specification(specification_path)?;
    generate_lock_from_specification(specification_path, &specification)
}

/// Write a canonical project lock to disk.
pub fn save_lock(path: &Path, lock: &ProjectLock) -> Result<(), ProjectError> {
    let source = lock.to_canonical_json()?;
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let mut temporary =
        tempfile::NamedTempFile::new_in(directory).map_err(|source| ProjectError::Io {
            operation: "create temporary project lock",
            path: directory.to_path_buf(),
            source,
        })?;
    temporary
        .write_all(source.as_bytes())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|source| ProjectError::Io {
            operation: "persist temporary project lock bytes",
            path: temporary.path().to_path_buf(),
            source,
        })?;
    temporary.persist(path).map_err(|error| ProjectError::Io {
        operation: "atomically replace project lock",
        path: path.to_path_buf(),
        source: error.error,
    })?;
    Ok(())
}

/// Verify that a lock still matches its specification and every local byte.
pub fn verify_lock(specification_path: &Path, lock: &ProjectLock) -> Result<(), ProjectError> {
    validate_lock(lock)?;
    let specification = load_specification(specification_path)?;
    let actual_specification_digest = specification_digest(&specification)?;
    if lock.specification_sha256.value != actual_specification_digest {
        return Err(ProjectError::SpecificationChanged {
            expected: lock.specification_sha256.value.clone(),
            actual: actual_specification_digest,
        });
    }

    let base = specification_base(specification_path);
    if let Some(binding) = &lock.audio_profile {
        let root = lock
            .audio_profile_roots
            .iter()
            .find(|root| root.id.value == binding.root.value)
            .ok_or_else(|| ProjectError::LockMetadataChanged {
                field: "audio_profile.root".to_owned(),
            })?;
        let specification_root = specification
            .audio_profile_roots
            .iter()
            .find(|root| root.id == binding.root.value)
            .ok_or_else(|| ProjectError::LockMetadataChanged {
                field: "audio_profile.root".to_owned(),
            })?;
        if root.path.value != specification_root.path {
            return Err(ProjectError::LockMetadataChanged {
                field: format!("audio_profile_roots[{}].path", binding.root.value),
            });
        }
        let relative = Path::new(&root.path.value).join(&binding.profile.value);
        let relative = portable_path(&relative)?;
        verify_content(
            &base,
            "audio_profile.profile",
            &relative,
            ContentKind::File,
            &binding.profile_sha256.value,
        )?;
    }
    for (category, entries) in [
        ("module_roots", lock.module_roots.as_slice()),
        ("device_profile_roots", lock.device_profile_roots.as_slice()),
        ("audio_profile_roots", lock.audio_profile_roots.as_slice()),
        ("assets", lock.assets.as_slice()),
        ("adapters", lock.adapters.as_slice()),
    ] {
        for entry in entries {
            verify_content(
                &base,
                &format!("{category}[{}].path", entry.id.value),
                &entry.path.value,
                entry.content_kind.value,
                &entry.content_sha256.value,
            )?;
        }
    }
    for component in &lock.components {
        verify_content(
            &base,
            &format!("components[{}].component", component.id.value),
            &component.component_path.value,
            ContentKind::File,
            &component.component_sha256.value,
        )?;
        verify_content(
            &base,
            &format!("components[{}].manifest", component.id.value),
            &component.manifest_path.value,
            ContentKind::File,
            &component.manifest_sha256.value,
        )?;
    }
    let current = generate_lock_from_specification(specification_path, &specification)?;
    if &current != lock {
        return Err(ProjectError::LockMetadataChanged {
            field: first_lock_difference(lock, &current),
        });
    }
    Ok(())
}

/// Inspect project metadata without constructing a WebAssembly or audio host.
///
/// When `lock_path` is supplied, local content is verified before the lock is
/// returned. Without a lock, inspection parses only declarative metadata and
/// does not require referenced files to exist.
pub fn inspect_project(
    specification_path: &Path,
    lock_path: Option<&Path>,
) -> Result<ProjectMetadata, ProjectError> {
    let specification = load_specification(specification_path)?;
    let (lock_status, lock) = if let Some(lock_path) = lock_path {
        let lock = load_lock(lock_path)?;
        verify_lock(specification_path, &lock)?;
        (ProjectLockStatus::Verified, Some(lock))
    } else {
        (ProjectLockStatus::NotSupplied, None)
    };
    Ok(ProjectMetadata {
        specification,
        lock_status,
        lock,
    })
}

/// Verify a specification and lock, then read their exact selected audio
/// profile bytes.
///
/// Returns `None` when the verified project intentionally has no audio-profile
/// binding. The returned bytes are digest-bound but never interpreted here.
pub fn load_verified_audio_profile(
    specification_path: &Path,
    lock_path: &Path,
) -> Result<Option<VerifiedAudioProfile>, ProjectError> {
    let metadata = inspect_project(specification_path, Some(lock_path))?;
    let Some(specification_binding) = metadata.specification.audio_profile.as_ref() else {
        return Ok(None);
    };
    let lock = metadata
        .lock
        .ok_or_else(|| ProjectError::LockMetadataChanged {
            field: "audio_profile".to_owned(),
        })?;
    let binding = lock
        .audio_profile
        .as_ref()
        .ok_or_else(|| ProjectError::LockMetadataChanged {
            field: "audio_profile".to_owned(),
        })?;
    let root = metadata
        .specification
        .audio_profile_roots
        .iter()
        .find(|root| root.id == specification_binding.root)
        .ok_or_else(|| ProjectError::LockMetadataChanged {
            field: "audio_profile.root".to_owned(),
        })?;
    let path = specification_base(specification_path)
        .join(&root.path)
        .join(&specification_binding.profile);
    // Read once more after project-wide verification and bind the returned
    // bytes to the lock. This closes the application-edge gap where a caller
    // could otherwise re-read a changed path after verification.
    let bytes = std::fs::read(&path).map_err(|source| ProjectError::Io {
        operation: "read verified audio profile",
        path: path.clone(),
        source,
    })?;
    let actual = sha256(&bytes);
    if actual != binding.profile_sha256.value {
        return Err(ProjectError::ContentChanged {
            field: "audio_profile.profile".to_owned(),
            path,
            expected: binding.profile_sha256.value.clone(),
            actual,
        });
    }
    Ok(Some(VerifiedAudioProfile {
        path,
        sha256: binding.profile_sha256.value.clone(),
        bytes,
    }))
}

fn generate_lock_from_specification(
    specification_path: &Path,
    specification: &ProjectSpecification,
) -> Result<ProjectLock, ProjectError> {
    let base = specification_base(specification_path);
    let specification_sha256 = resolved(
        specification_digest(specification)?,
        ProvenanceSource::ProjectSpecification,
        "canonical_document",
    );
    let module_roots = lock_content_collection(&base, "module_roots", &specification.module_roots)?;
    let components = specification
        .components
        .iter()
        .map(|component| lock_component(&base, component))
        .collect::<Result<Vec<_>, _>>()?;
    let device_profile_roots = lock_content_collection(
        &base,
        "device_profile_roots",
        &specification.device_profile_roots,
    )?;
    let audio_profile_roots = lock_content_collection(
        &base,
        "audio_profile_roots",
        &specification.audio_profile_roots,
    )?;
    let audio_profile = specification
        .audio_profile
        .as_ref()
        .map(|binding| lock_audio_profile(&base, specification, binding))
        .transpose()?;
    let assets = lock_content_collection(&base, "assets", &specification.assets)?;
    let adapters = lock_content_collection(&base, "adapters", &specification.adapters)?;
    let native_packages = specification
        .native_packages
        .iter()
        .map(lock_native_package)
        .collect();

    Ok(ProjectLock {
        schema_version: PROJECT_LOCK_SCHEMA_VERSION,
        specification_sha256,
        module_roots,
        components,
        device_profile_roots,
        audio_profile_roots,
        audio_profile,
        assets,
        adapters,
        native_packages,
    })
}

fn lock_audio_profile(
    base: &Path,
    specification: &ProjectSpecification,
    binding: &AudioProfileBinding,
) -> Result<LockedAudioProfileBinding, ProjectError> {
    let root = specification
        .audio_profile_roots
        .iter()
        .find(|root| root.id == binding.root)
        .ok_or_else(|| ProjectError::InvalidField {
            field: "audio_profile.root".to_owned(),
            detail: format!("unknown audio-profile root `{}`", binding.root),
        })?;
    let relative_path = Path::new(&root.path).join(&binding.profile);
    let relative = portable_path(&relative_path)?;
    let full_path = base.join(&relative_path);
    let (kind, digest) = digest_local("audio_profile.profile", &full_path)?;
    if kind != ContentKind::File {
        return Err(ProjectError::UnsupportedContent {
            field: "audio_profile.profile".to_owned(),
            path: full_path,
            detail: "an audio profile must be an ordinary file".to_owned(),
        });
    }
    Ok(LockedAudioProfileBinding {
        root: resolved_spec(binding.root.clone(), "audio_profile.root"),
        profile: resolved_spec(binding.profile.clone(), "audio_profile.profile"),
        profile_sha256: resolved(
            digest,
            ProvenanceSource::LocalContent { path: relative },
            "bytes",
        ),
    })
}

fn lock_content_collection(
    base: &Path,
    category: &str,
    references: &[ContentReference],
) -> Result<Vec<LockedContent>, ProjectError> {
    references
        .iter()
        .map(|reference| lock_content(base, category, reference))
        .collect()
}

fn lock_content(
    base: &Path,
    category: &str,
    reference: &ContentReference,
) -> Result<LockedContent, ProjectError> {
    let field = format!("{category}[{}]", reference.id);
    let full_path = base.join(&reference.path);
    let (content_kind, content_sha256) = digest_local(&format!("{field}.path"), &full_path)?;
    Ok(LockedContent {
        id: resolved_spec(reference.id.clone(), format!("{field}.id")),
        path: resolved_spec(reference.path.clone(), format!("{field}.path")),
        content_kind: resolved(
            content_kind,
            ProvenanceSource::LocalContent {
                path: reference.path.clone(),
            },
            "filesystem_object_kind",
        ),
        content_sha256: resolved(
            content_sha256,
            ProvenanceSource::LocalContent {
                path: reference.path.clone(),
            },
            "bytes",
        ),
        license: resolved_spec(reference.license.clone(), format!("{field}.license")),
        permissions: resolved_spec(
            reference.permissions.clone(),
            format!("{field}.permissions"),
        ),
    })
}

fn lock_component(
    base: &Path,
    reference: &ComponentReference,
) -> Result<LockedComponent, ProjectError> {
    let field = format!("components[{}]", reference.id);
    let component_path = base.join(&reference.component);
    let (component_kind, component_sha256) =
        digest_local(&format!("{field}.component"), &component_path)?;
    if component_kind != ContentKind::File {
        return Err(ProjectError::UnsupportedContent {
            field: format!("{field}.component"),
            path: component_path,
            detail: "a WebAssembly component must be an ordinary file".to_owned(),
        });
    }

    let manifest_path = base.join(&reference.manifest);
    let (manifest_kind, manifest_sha256) =
        digest_local(&format!("{field}.manifest"), &manifest_path)?;
    if manifest_kind != ContentKind::File {
        return Err(ProjectError::UnsupportedContent {
            field: format!("{field}.manifest"),
            path: manifest_path,
            detail: "a component manifest must be an ordinary file".to_owned(),
        });
    }
    let manifest_source = read_to_string(&manifest_path, "read component manifest")?;
    let manifest = Manifest::from_toml(&manifest_source).map_err(|source| {
        ProjectError::ComponentManifest {
            component: reference.id.clone(),
            path: manifest_path,
            source: Box::new(source),
        }
    })?;
    let manifest_provenance = ProvenanceSource::ComponentManifest {
        path: reference.manifest.clone(),
        sha256: manifest_sha256.clone(),
    };

    Ok(LockedComponent {
        id: resolved_spec(reference.id.clone(), format!("{field}.id")),
        component_path: resolved_spec(reference.component.clone(), format!("{field}.component")),
        component_sha256: resolved(
            component_sha256,
            ProvenanceSource::LocalContent {
                path: reference.component.clone(),
            },
            "bytes",
        ),
        manifest_path: resolved_spec(reference.manifest.clone(), format!("{field}.manifest")),
        manifest_sha256: resolved(
            manifest_sha256,
            ProvenanceSource::LocalContent {
                path: reference.manifest.clone(),
            },
            "bytes",
        ),
        abi: resolved(
            COMPONENT_ABI_ID.to_owned(),
            ProvenanceSource::ComponentContract {
                abi: COMPONENT_ABI_ID.to_owned(),
            },
            "wit.package+world",
        ),
        manifest_schema_version: resolved(
            manifest.schema_version,
            manifest_provenance.clone(),
            "schema_version",
        ),
        capabilities: resolved(
            manifest.capabilities(),
            manifest_provenance,
            "transforms+generator",
        ),
        license: resolved_spec(reference.license.clone(), format!("{field}.license")),
        permissions: resolved_spec(
            reference.permissions.clone(),
            format!("{field}.permissions"),
        ),
    })
}

fn lock_native_package(reference: &NativePackageReference) -> LockedNativePackage {
    let field = format!("native_packages[{}]", reference.id);
    LockedNativePackage {
        id: resolved_spec(reference.id.clone(), format!("{field}.id")),
        version: resolved_spec(reference.version.clone(), format!("{field}.version")),
        source: resolved_spec(
            NativePackageSource::ApplicationBuildRequirement,
            field.clone(),
        ),
        application_build_sha256: resolved_spec(
            reference.application_build_sha256.clone(),
            format!("{field}.application_build_sha256"),
        ),
        license: resolved_spec(reference.license.clone(), format!("{field}.license")),
        capabilities: resolved_spec(
            reference.capabilities.clone(),
            format!("{field}.capabilities"),
        ),
        permissions: resolved_spec(
            reference.permissions.clone(),
            format!("{field}.permissions"),
        ),
    }
}

fn specification_digest(specification: &ProjectSpecification) -> Result<String, ProjectError> {
    let source = specification.to_canonical_toml()?;
    Ok(sha256(source.as_bytes()))
}

fn specification_base(path: &Path) -> PathBuf {
    path.parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn read_to_string(path: &Path, operation: &'static str) -> Result<String, ProjectError> {
    std::fs::read_to_string(path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            ProjectError::MissingContent {
                field: operation.to_owned(),
                path: path.to_path_buf(),
            }
        } else {
            ProjectError::Io {
                operation,
                path: path.to_path_buf(),
                source,
            }
        }
    })
}

fn digest_local(field: &str, path: &Path) -> Result<(ContentKind, String), ProjectError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            ProjectError::MissingContent {
                field: field.to_owned(),
                path: path.to_path_buf(),
            }
        } else {
            ProjectError::Io {
                operation: "inspect local content",
                path: path.to_path_buf(),
                source,
            }
        }
    })?;
    if metadata.file_type().is_symlink() {
        return Err(ProjectError::UnsupportedContent {
            field: field.to_owned(),
            path: path.to_path_buf(),
            detail: "symbolic links are not lockable local content".to_owned(),
        });
    }
    if metadata.is_file() {
        let bytes = std::fs::read(path).map_err(|source| ProjectError::Io {
            operation: "read local content",
            path: path.to_path_buf(),
            source,
        })?;
        return Ok((ContentKind::File, sha256(&bytes)));
    }
    if metadata.is_dir() {
        return Ok((ContentKind::Directory, digest_directory(field, path)?));
    }
    Err(ProjectError::UnsupportedContent {
        field: field.to_owned(),
        path: path.to_path_buf(),
        detail: "expected an ordinary file or directory".to_owned(),
    })
}

fn digest_directory(field: &str, root: &Path) -> Result<String, ProjectError> {
    let mut entries = Vec::new();
    collect_directory_entries(field, root, root, &mut entries)?;
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    let mut hasher = Sha256::new();
    hasher.update(b"neume-project-directory-v1\0");
    for (relative, kind, bytes) in entries {
        hasher.update([kind]);
        hasher.update(fixed_length(relative.len(), field, root)?);
        hasher.update(relative.as_bytes());
        hasher.update(fixed_length(bytes.len(), field, root)?);
        hasher.update(bytes);
    }
    Ok(hex_digest(hasher.finalize().as_slice()))
}

fn fixed_length(length: usize, field: &str, path: &Path) -> Result<[u8; 8], ProjectError> {
    u64::try_from(length)
        .map(u64::to_le_bytes)
        .map_err(|_| ProjectError::UnsupportedContent {
            field: field.to_owned(),
            path: path.to_path_buf(),
            detail: "content length exceeds the portable u64 lock encoding".to_owned(),
        })
}

fn collect_directory_entries(
    field: &str,
    root: &Path,
    directory: &Path,
    output: &mut Vec<(String, u8, Vec<u8>)>,
) -> Result<(), ProjectError> {
    let mut paths = std::fs::read_dir(directory)
        .map_err(|source| ProjectError::Io {
            operation: "enumerate local directory",
            path: directory.to_path_buf(),
            source,
        })?
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|source| ProjectError::Io {
                    operation: "read local directory entry",
                    path: directory.to_path_buf(),
                    source,
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    for path in paths {
        let metadata = std::fs::symlink_metadata(&path).map_err(|source| ProjectError::Io {
            operation: "inspect local directory entry",
            path: path.clone(),
            source,
        })?;
        let relative = path
            .strip_prefix(root)
            .expect("walked directory entry remains below root");
        let relative = portable_path(relative)?;
        if metadata.file_type().is_symlink() {
            return Err(ProjectError::UnsupportedContent {
                field: field.to_owned(),
                path,
                detail: "symbolic links are not lockable local content".to_owned(),
            });
        }
        if metadata.is_dir() {
            output.push((relative, b'd', Vec::new()));
            collect_directory_entries(field, root, &path, output)?;
        } else if metadata.is_file() {
            let bytes = std::fs::read(&path).map_err(|source| ProjectError::Io {
                operation: "read local directory file",
                path: path.clone(),
                source,
            })?;
            output.push((relative, b'f', bytes));
        } else {
            return Err(ProjectError::UnsupportedContent {
                field: field.to_owned(),
                path,
                detail: "directory trees may contain only ordinary files and directories"
                    .to_owned(),
            });
        }
    }
    Ok(())
}

fn portable_path(path: &Path) -> Result<String, ProjectError> {
    path.to_str()
        .map(|path| path.replace('\\', "/"))
        .ok_or_else(|| ProjectError::NonUtf8Path(path.to_path_buf()))
}

fn sha256(bytes: &[u8]) -> String {
    hex_digest(&Sha256::digest(bytes))
}

fn hex_digest(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn resolved_spec<T>(value: T, field: impl Into<String>) -> ResolvedField<T> {
    resolved(value, ProvenanceSource::ProjectSpecification, field)
}

fn resolved<T>(value: T, source: ProvenanceSource, field: impl Into<String>) -> ResolvedField<T> {
    ResolvedField {
        value,
        provenance: FieldProvenance {
            source,
            field: field.into(),
        },
    }
}

fn validate_lock(lock: &ProjectLock) -> Result<(), ProjectError> {
    if lock.schema_version != PROJECT_LOCK_SCHEMA_VERSION {
        return Err(ProjectError::LockSchema {
            expected: PROJECT_LOCK_SCHEMA_VERSION,
            actual: lock.schema_version,
        });
    }
    validate_sha256("specification_sha256", &lock.specification_sha256.value)?;
    for (category, entries) in [
        ("module_roots", lock.module_roots.as_slice()),
        ("device_profile_roots", lock.device_profile_roots.as_slice()),
        ("audio_profile_roots", lock.audio_profile_roots.as_slice()),
        ("assets", lock.assets.as_slice()),
        ("adapters", lock.adapters.as_slice()),
    ] {
        for entry in entries {
            validate_sha256(
                &format!("{category}[{}].content_sha256", entry.id.value),
                &entry.content_sha256.value,
            )?;
        }
    }
    for component in &lock.components {
        validate_sha256(
            &format!("components[{}].component_sha256", component.id.value),
            &component.component_sha256.value,
        )?;
        validate_sha256(
            &format!("components[{}].manifest_sha256", component.id.value),
            &component.manifest_sha256.value,
        )?;
    }
    if let Some(binding) = &lock.audio_profile {
        validate_sha256(
            "audio_profile.profile_sha256",
            &binding.profile_sha256.value,
        )?;
        validate_safe_descendant_path("audio_profile.profile", &binding.profile.value)?;
        let root_matches = lock
            .audio_profile_roots
            .iter()
            .filter(|root| root.id.value == binding.root.value)
            .count();
        if root_matches != 1 {
            return Err(ProjectError::InvalidField {
                field: "audio_profile.root".to_owned(),
                detail: format!(
                    "expected exactly one locked audio-profile root `{}`, found {root_matches}",
                    binding.root.value
                ),
            });
        }
    }
    for package in &lock.native_packages {
        validate_sha256(
            &format!(
                "native_packages[{}].application_build_sha256",
                package.id.value
            ),
            &package.application_build_sha256.value,
        )?;
    }
    Ok(())
}

fn verify_content(
    base: &Path,
    field: &str,
    relative: &str,
    expected_kind: ContentKind,
    expected_digest: &str,
) -> Result<(), ProjectError> {
    let path = base.join(relative);
    let (actual_kind, actual_digest) = digest_local(field, &path)?;
    if actual_kind != expected_kind {
        return Err(ProjectError::ContentKindChanged {
            field: field.to_owned(),
            path,
        });
    }
    if actual_digest != expected_digest {
        return Err(ProjectError::ContentChanged {
            field: field.to_owned(),
            path,
            expected: expected_digest.to_owned(),
            actual: actual_digest,
        });
    }
    Ok(())
}

fn first_lock_difference(left: &ProjectLock, right: &ProjectLock) -> String {
    let left = serde_json::to_value(left).expect("project lock serializes");
    let right = serde_json::to_value(right).expect("project lock serializes");
    first_json_difference("", &left, &right).unwrap_or_else(|| "unknown".to_owned())
}

fn first_json_difference(
    prefix: &str,
    left: &serde_json::Value,
    right: &serde_json::Value,
) -> Option<String> {
    match (left, right) {
        (serde_json::Value::Object(left), serde_json::Value::Object(right)) => {
            let mut keys = left.keys().chain(right.keys()).collect::<Vec<_>>();
            keys.sort();
            keys.dedup();
            for key in keys {
                let next = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                match (left.get(key), right.get(key)) {
                    (Some(left), Some(right)) => {
                        if let Some(found) = first_json_difference(&next, left, right) {
                            return Some(found);
                        }
                    }
                    _ => return Some(next),
                }
            }
            None
        }
        (serde_json::Value::Array(left), serde_json::Value::Array(right)) => {
            let length = left.len().max(right.len());
            for index in 0..length {
                let next = format!("{prefix}[{index}]");
                match (left.get(index), right.get(index)) {
                    (Some(left), Some(right)) => {
                        if let Some(found) = first_json_difference(&next, left, right) {
                            return Some(found);
                        }
                    }
                    _ => return Some(next),
                }
            }
            None
        }
        _ if left == right => None,
        _ => Some(prefix.to_owned()),
    }
}
