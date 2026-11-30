//! Checked, deterministic project transport for Neume.
//!
//! This crate owns no project semantics. It preserves exact documents owned by
//! `neume-project` and `neume-live`, plus the local bytes selected by the
//! verified project lock. The archive manifest is a transport envelope, not a
//! fourth project-state schema.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

use neume_live::Project;
use neume_project::{ContentKind, ProjectLock, ProjectSpecification};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 16] = b"NEUME-BUNDLE\0\0\0\x01";
const HEADER_LENGTH: usize = MAGIC.len() + 8 + 32;
const MAX_MANIFEST_LENGTH: usize = 16 * 1024 * 1024;
const COPY_BUFFER_LENGTH: usize = 64 * 1024;

/// Current deterministic bundle-envelope schema.
pub const BUNDLE_SCHEMA_VERSION: u32 = 1;

/// Finite resource limits applied before archive payload processing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BundleLimits {
    /// Maximum canonical manifest length.
    pub max_manifest_bytes: u64,
    /// Maximum number of explicit file and directory entries.
    pub max_entries: usize,
    /// Maximum byte length of one ordinary file.
    pub max_entry_bytes: u64,
    /// Maximum sum of ordinary-file payload lengths.
    pub max_payload_bytes: u64,
    /// Maximum owner-document length accepted for schema parsing.
    pub max_owner_document_bytes: u64,
}

impl Default for BundleLimits {
    fn default() -> Self {
        Self {
            max_manifest_bytes: MAX_MANIFEST_LENGTH as u64,
            max_entries: 100_000,
            max_entry_bytes: 64 * 1024 * 1024 * 1024,
            max_payload_bytes: 256 * 1024 * 1024 * 1024,
            max_owner_document_bytes: 64 * 1024 * 1024,
        }
    }
}

/// Semantic role played by one archived path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryRole {
    /// Exact `.neume-spec.toml` owner document.
    ProjectSpecification,
    /// Exact `.neume-lock.json` owner document.
    ProjectLock,
    /// Exact `.neume-project` owner document.
    ProjectSnapshot,
    /// `.neu` source selected by the project snapshot.
    ProjectSource,
    /// Locked source-module file or directory.
    Module,
    /// Locked WebAssembly component.
    Component,
    /// Manifest owned by a locked WebAssembly component.
    ComponentManifest,
    /// Locked external-device profile content.
    DeviceProfile,
    /// Locked audio-profile content.
    AudioProfile,
    /// Locked project asset.
    Asset,
    /// Locked adapter configuration.
    Adapter,
    /// Recorded take referenced by the live project snapshot.
    Take,
    /// Optional rendered stem.
    Stem,
    /// Optional manifest describing rendered stems.
    StemManifest,
}

/// Filesystem kind represented by an archive entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    /// An ordinary file whose bytes occur in the payload.
    File,
    /// A directory, including an empty directory, with no payload bytes.
    Directory,
}

/// One canonical archive member.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleEntry {
    /// Safe portable publication path, relative to the unpack destination.
    pub path: String,
    /// All semantic roles this unique path serves.
    pub roles: Vec<EntryRole>,
    /// Ordinary file or directory.
    pub kind: EntryKind,
    /// File byte length, or zero for a directory.
    pub byte_length: u64,
    /// SHA-256 of exact file bytes, or `None` for a directory.
    pub sha256: Option<String>,
}

/// Path identities of the documents owned outside this crate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerDocuments {
    /// Exact declarative project specification.
    pub specification: String,
    /// Exact deterministic project lock.
    pub lock: String,
    /// Exact mutable live project snapshot.
    pub project_snapshot: String,
    /// Exact source selected by the project snapshot.
    pub source: String,
}

/// Kind of host resource that is recorded but not bundled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalRequirementKind {
    /// A proprietary or separately installed audio plugin.
    Plugin,
    /// Physical or virtual device expected by the performance setup.
    Device,
    /// A native package compiled into the selected application build.
    NativePackage,
}

/// One exact or identity-only external host requirement.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalRequirement {
    /// Resource kind.
    pub kind: ExternalRequirementKind,
    /// Stable plugin, device, or package identity.
    pub id: String,
    /// Exact version when the owner exposes one.
    pub version: Option<String>,
    /// Exact identity or contract digest when the owner exposes one.
    pub sha256: Option<String>,
}

/// Resource advertised by a receiving host.
pub type HostCapability = ExternalRequirement;

/// Deterministic witness over every input a compatible offline host receives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderInputWitness {
    /// Timestamp-insensitive hash defined by `neume_live::Project`.
    pub project_content_sha256: String,
    /// Digest of exact `.neu` source bytes.
    pub source_sha256: String,
    /// Digest over all sorted archive paths, kinds, roles, sizes, and file digests.
    pub complete_inputs_sha256: String,
}

/// Canonical archive manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleManifest {
    /// Bundle schema version.
    pub schema_version: u32,
    /// Owner-document paths.
    pub owner_documents: OwnerDocuments,
    /// Sorted unique archive entries.
    pub entries: Vec<BundleEntry>,
    /// Sorted unique resources not copied into the archive.
    pub external_requirements: Vec<ExternalRequirement>,
    /// Deterministic complete-input witness.
    pub render_input_witness: RenderInputWitness,
}

/// Optional stem or stem-manifest path, relative to the specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdditionalArtifact {
    /// Safe path relative to the specification file's directory.
    pub path: String,
    /// Must be `Stem` or `StemManifest`.
    pub role: EntryRole,
}

/// Input paths and explicit external requirements for packing.
#[derive(Debug)]
pub struct PackRequest<'a> {
    /// Declarative project specification path.
    pub specification: &'a Path,
    /// Existing lock path that must verify exactly.
    pub lock: &'a Path,
    /// Existing `.neume-project` snapshot path.
    pub project_snapshot: &'a Path,
    /// Destination `.neume-bundle` path.
    pub output: &'a Path,
    /// Optional stems and stem manifests.
    pub additional_artifacts: &'a [AdditionalArtifact],
    /// Explicit plugin and device requirements. Native packages are derived
    /// from the verified project lock.
    pub external_requirements: &'a [ExternalRequirement],
}

/// Result of checking a bundle against one receiving host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleInspection {
    /// Validated canonical archive manifest.
    pub manifest: BundleManifest,
    /// Requirements not exactly satisfied by the supplied host capabilities.
    pub missing_requirements: Vec<ExternalRequirement>,
}

/// Successful atomic publication report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnpackReport {
    /// Published destination directory.
    pub destination: PathBuf,
    /// Validated canonical archive manifest.
    pub manifest: BundleManifest,
}

/// Bundle construction, validation, or publication failure.
#[derive(Debug, thiserror::Error)]
pub enum BundleError {
    /// Declarative owner verification failed.
    #[error("project verification failed: {0}")]
    Project(#[from] neume_project::ProjectError),
    /// Manifest JSON failed.
    #[error("bundle manifest JSON failed: {0}")]
    Json(#[from] serde_json::Error),
    /// Filesystem operation failed.
    #[error("bundle I/O failed during {operation} at `{path}`: {source}")]
    Io {
        /// Stable operation description.
        operation: &'static str,
        /// Affected path.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// An archive or publication path was unsafe or ambiguous.
    #[error("invalid bundle path `{path}`: {detail}")]
    InvalidPath {
        /// Rejected path.
        path: String,
        /// Stable reason.
        detail: String,
    },
    /// A source object cannot be represented by the bundle format.
    #[error("unsupported filesystem object at `{path}`: {detail}")]
    UnsupportedObject {
        /// Rejected source path.
        path: PathBuf,
        /// Stable reason.
        detail: String,
    },
    /// Archive framing or canonical structure is invalid.
    #[error("invalid bundle archive: {0}")]
    InvalidArchive(String),
    /// Bytes changed after an owner digest or bundle digest was established.
    #[error("digest drift at `{path}`: expected {expected}, found {actual}")]
    DigestDrift {
        /// Affected path.
        path: String,
        /// Expected SHA-256.
        expected: String,
        /// Actual SHA-256.
        actual: String,
    },
    /// Live snapshot source binding does not match the exact source bytes.
    #[error("project snapshot source digest drift: expected {expected}, found {actual}")]
    SourceDrift {
        /// Snapshot digest.
        expected: String,
        /// Current exact source digest.
        actual: String,
    },
    /// Receiving host lacks resources intentionally omitted from the archive.
    #[error("receiving host is missing external requirements: {0:?}")]
    MissingRequirements(Vec<ExternalRequirement>),
    /// A destination existed when publication performed its preflight check.
    #[error("bundle destination already exists: `{0}`")]
    DestinationExists(PathBuf),
}

struct Material {
    entry: BundleEntry,
    source: Option<PathBuf>,
}

struct Materials<'a> {
    values: BTreeMap<String, Material>,
    limits: &'a BundleLimits,
    payload_bytes: u64,
}

impl<'a> Materials<'a> {
    fn new(limits: &'a BundleLimits) -> Self {
        Self {
            values: BTreeMap::new(),
            limits,
            payload_bytes: 0,
        }
    }
}

/// Pack a lock-verified project into a deterministic archive atomically.
pub fn pack(request: &PackRequest<'_>) -> Result<BundleManifest, BundleError> {
    pack_with_limits(request, &BundleLimits::default())
}

/// Pack with explicit finite archive resource limits.
pub fn pack_with_limits(
    request: &PackRequest<'_>,
    limits: &BundleLimits,
) -> Result<BundleManifest, BundleError> {
    validate_configured_limits(limits)?;
    let _ = open_regular_file(request.specification, limits.max_owner_document_bytes)?;
    let _ = open_regular_file(request.lock, limits.max_owner_document_bytes)?;
    let _ = open_regular_file(request.project_snapshot, limits.max_owner_document_bytes)?;
    let lock = neume_project::load_lock(request.lock)?;
    neume_project::verify_lock(request.specification, &lock)?;
    let specification = neume_project::load_specification(request.specification)?;
    let base = absolute_base(request.specification)?;

    let specification_path = publication_path(&base, request.specification)?;
    let lock_path = publication_path(&base, request.lock)?;
    let project_path = publication_path(&base, request.project_snapshot)?;

    let project: Project = serde_json::from_reader(open_regular_file(
        request.project_snapshot,
        limits.max_owner_document_bytes,
    )?)?;
    if Path::new(&project.source_file).is_absolute() {
        return Err(BundleError::InvalidPath {
            path: project.source_file,
            detail: "an exact relocatable snapshot must bind its source by relative path"
                .to_owned(),
        });
    }
    let source_absolute = resolve_snapshot_path(request.project_snapshot, &project.source_file);
    let source_path = publication_path(&base, &source_absolute)?;
    let (_, actual_source_sha256) = hash_regular_file(&source_absolute, limits.max_entry_bytes)?;
    if actual_source_sha256 != project.source_sha256 {
        return Err(BundleError::SourceDrift {
            expected: project.source_sha256,
            actual: actual_source_sha256,
        });
    }

    let mut materials = Materials::new(limits);
    add_file(
        &mut materials,
        request.specification,
        specification_path.clone(),
        EntryRole::ProjectSpecification,
    )?;
    add_file(
        &mut materials,
        request.lock,
        lock_path.clone(),
        EntryRole::ProjectLock,
    )?;
    add_file(
        &mut materials,
        request.project_snapshot,
        project_path.clone(),
        EntryRole::ProjectSnapshot,
    )?;
    add_file(
        &mut materials,
        &source_absolute,
        source_path.clone(),
        EntryRole::ProjectSource,
    )?;

    add_locked_content(&mut materials, &base, &lock.module_roots, EntryRole::Module)?;
    add_locked_content(
        &mut materials,
        &base,
        &lock.device_profile_roots,
        EntryRole::DeviceProfile,
    )?;
    add_locked_content(
        &mut materials,
        &base,
        &lock.audio_profile_roots,
        EntryRole::AudioProfile,
    )?;
    add_locked_content(&mut materials, &base, &lock.assets, EntryRole::Asset)?;
    add_locked_content(&mut materials, &base, &lock.adapters, EntryRole::Adapter)?;
    for component in &lock.components {
        add_tree(
            &mut materials,
            &base.join(&component.component_path.value),
            component.component_path.value.clone(),
            EntryRole::Component,
        )?;
        add_tree(
            &mut materials,
            &base.join(&component.manifest_path.value),
            component.manifest_path.value.clone(),
            EntryRole::ComponentManifest,
        )?;
    }
    add_project_takes(&mut materials, &base, request.project_snapshot, &project)?;
    for artifact in request.additional_artifacts {
        if !matches!(artifact.role, EntryRole::Stem | EntryRole::StemManifest) {
            return Err(BundleError::InvalidArchive(
                "additional artifacts may only be stems or stem manifests".to_owned(),
            ));
        }
        validate_archive_path(&artifact.path)?;
        add_tree(
            &mut materials,
            &base.join(&artifact.path),
            artifact.path.clone(),
            artifact.role,
        )?;
    }

    neume_project::verify_lock(request.specification, &lock)?;
    verify_locked_materials(&base, &lock, &materials)?;
    verify_file_unchanged(&materials, &specification_path, request.specification)?;
    verify_file_unchanged(&materials, &lock_path, request.lock)?;
    verify_file_unchanged(&materials, &project_path, request.project_snapshot)?;
    verify_file_unchanged(&materials, &source_path, &source_absolute)?;

    let entries = materials
        .values
        .values()
        .map(|material| material.entry.clone())
        .collect::<Vec<_>>();
    let external_requirements = requirements(&lock, request.external_requirements)?;
    let render_input_witness = RenderInputWitness {
        project_content_sha256: project.content_hash(),
        source_sha256: actual_source_sha256,
        complete_inputs_sha256: inputs_digest(&entries),
    };
    let manifest = BundleManifest {
        schema_version: BUNDLE_SCHEMA_VERSION,
        owner_documents: OwnerDocuments {
            specification: specification_path,
            lock: lock_path,
            project_snapshot: project_path,
            source: source_path,
        },
        entries,
        external_requirements,
        render_input_witness,
    };
    validate_manifest(&manifest)?;
    write_archive(request.output, &manifest, materials.values.values(), limits)?;

    // Use the loaded value so parsing the owner specification is part of this
    // envelope's explicit dependency, without copying its schema.
    let _: ProjectSpecification = specification;
    Ok(manifest)
}

/// Validate an archive completely and compare its requirements with a host.
pub fn inspect(
    bundle: &Path,
    available: &[HostCapability],
) -> Result<BundleInspection, BundleError> {
    inspect_with_limits(bundle, available, &BundleLimits::default())
}

/// Inspect with explicit finite archive resource limits.
pub fn inspect_with_limits(
    bundle: &Path,
    available: &[HostCapability],
    limits: &BundleLimits,
) -> Result<BundleInspection, BundleError> {
    validate_configured_limits(limits)?;
    let archive = read_archive(bundle, limits)?;
    let manifest = archive.manifest;
    for capability in available {
        validate_requirement(capability)?;
    }
    let missing_requirements = manifest
        .external_requirements
        .iter()
        .filter(|requirement| !available.iter().any(|item| satisfies(requirement, item)))
        .cloned()
        .collect();
    Ok(BundleInspection {
        manifest,
        missing_requirements,
    })
}

/// Validate, stage, and atomically publish a bundle on a compatible host.
///
/// A destination found during preflight is rejected. Missing external
/// requirements are returned before any staging directory is created.
/// Publication uses one filesystem rename. Callers that permit concurrent
/// writers in the destination parent must provide their own coordination.
pub fn unpack(
    bundle: &Path,
    destination: &Path,
    available: &[HostCapability],
) -> Result<UnpackReport, BundleError> {
    unpack_with_limits(bundle, destination, available, &BundleLimits::default())
}

/// Unpack with explicit finite archive resource limits.
pub fn unpack_with_limits(
    bundle: &Path,
    destination: &Path,
    available: &[HostCapability],
    limits: &BundleLimits,
) -> Result<UnpackReport, BundleError> {
    validate_configured_limits(limits)?;
    if destination.exists() {
        return Err(BundleError::DestinationExists(destination.to_path_buf()));
    }
    let mut archive = read_archive(bundle, limits)?;
    let manifest = archive.manifest.clone();
    for capability in available {
        validate_requirement(capability)?;
    }
    let missing = manifest
        .external_requirements
        .iter()
        .filter(|requirement| !available.iter().any(|item| satisfies(requirement, item)))
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(BundleError::MissingRequirements(missing));
    }

    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|source| io("create destination parent", parent, source))?;
    let staging = tempfile::Builder::new()
        .prefix(".neume-bundle-stage-")
        .tempdir_in(parent)
        .map_err(|source| io("create staging directory", parent, source))?;
    for (index, entry) in manifest.entries.iter().enumerate() {
        let path = staging.path().join(&entry.path);
        match entry.kind {
            EntryKind::Directory => std::fs::create_dir_all(&path)
                .map_err(|source| io("stage directory", &path, source))?,
            EntryKind::File => {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|source| io("stage file parent", parent, source))?;
                }
                let offset = archive.offsets[index].ok_or_else(|| {
                    BundleError::InvalidArchive(format!(
                        "file `{}` has no payload offset",
                        entry.path
                    ))
                })?;
                archive
                    .file
                    .seek(SeekFrom::Start(offset))
                    .map_err(|source| io("seek bundle payload", bundle, source))?;
                copy_archive_file(
                    &mut archive.file,
                    &path,
                    entry.byte_length,
                    entry.sha256.as_deref().unwrap_or_default(),
                )?;
            }
        }
    }
    let staged_specification = staging.path().join(&manifest.owner_documents.specification);
    let staged_lock = staging.path().join(&manifest.owner_documents.lock);
    let lock = neume_project::load_lock(&staged_lock)?;
    neume_project::verify_lock(&staged_specification, &lock)?;
    std::fs::rename(staging.path(), destination)
        .map_err(|source| io("publish staged bundle", destination, source))?;
    let _ = staging.keep();
    Ok(UnpackReport {
        destination: destination.to_path_buf(),
        manifest,
    })
}

fn absolute_base(specification: &Path) -> Result<PathBuf, BundleError> {
    let parent = specification.parent().unwrap_or_else(|| Path::new("."));
    parent
        .canonicalize()
        .map_err(|source| io("resolve specification directory", parent, source))
}

fn publication_path(base: &Path, input: &Path) -> Result<String, BundleError> {
    let absolute = if input.is_absolute() {
        input.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|source| io("read current directory", Path::new("."), source))?
            .join(input)
    };
    let parent = absolute.parent().unwrap_or_else(|| Path::new("."));
    let resolved_parent = parent
        .canonicalize()
        .map_err(|source| io("resolve project path parent", parent, source))?;
    let file_name = absolute
        .file_name()
        .ok_or_else(|| BundleError::InvalidPath {
            path: absolute.display().to_string(),
            detail: "path has no final component".to_owned(),
        })?;
    let resolved = resolved_parent.join(file_name);
    let relative = resolved
        .strip_prefix(base)
        .map_err(|_| BundleError::InvalidPath {
            path: input.display().to_string(),
            detail: "path must remain inside the specification directory".to_owned(),
        })?;
    portable_relative(relative)
}

fn resolve_snapshot_path(project_path: &Path, referenced: &str) -> PathBuf {
    let path = Path::new(referenced);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        project_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(path)
    }
}

fn portable_relative(path: &Path) -> Result<String, BundleError> {
    let value = path.to_str().ok_or_else(|| BundleError::InvalidPath {
        path: path.display().to_string(),
        detail: "path is not valid UTF-8".to_owned(),
    })?;
    let value = value.replace('\\', "/");
    validate_archive_path(&value)?;
    Ok(value)
}

fn validate_archive_path(path: &str) -> Result<(), BundleError> {
    let invalid = |detail: &str| BundleError::InvalidPath {
        path: path.to_owned(),
        detail: detail.to_owned(),
    };
    if path.is_empty() {
        return Err(invalid("path is empty"));
    }
    if path.starts_with('/') || path.contains('\\') || path.contains(':') {
        return Err(invalid("path is not a portable relative path"));
    }
    if path.chars().any(char::is_control) {
        return Err(invalid("path contains a control character"));
    }
    if path
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(invalid(
            "path contains an empty, current, or parent component",
        ));
    }
    let components_are_normal = Path::new(path)
        .components()
        .all(|component| matches!(component, Component::Normal(_)));
    if !components_are_normal {
        return Err(invalid("path contains a non-normal component"));
    }
    Ok(())
}

fn add_locked_content(
    materials: &mut Materials<'_>,
    base: &Path,
    values: &[neume_project::LockedContent],
    role: EntryRole,
) -> Result<(), BundleError> {
    for value in values {
        add_tree(
            materials,
            &base.join(&value.path.value),
            value.path.value.clone(),
            role,
        )?;
    }
    Ok(())
}

fn add_project_takes(
    materials: &mut Materials<'_>,
    base: &Path,
    project_snapshot: &Path,
    project: &Project,
) -> Result<(), BundleError> {
    for track in &project.tracks {
        for take in &track.takes {
            if Path::new(&take.path).is_absolute() {
                return Err(BundleError::InvalidPath {
                    path: take.path.clone(),
                    detail: "an exact relocatable snapshot must bind takes by relative path"
                        .to_owned(),
                });
            }
            let absolute = resolve_snapshot_path(project_snapshot, &take.path);
            let publication = publication_path(base, &absolute)?;
            add_tree(materials, &absolute, publication, EntryRole::Take)?;
        }
    }
    Ok(())
}

fn add_tree(
    materials: &mut Materials<'_>,
    source: &Path,
    publication: String,
    role: EntryRole,
) -> Result<(), BundleError> {
    validate_archive_path(&publication)?;
    let metadata = std::fs::symlink_metadata(source)
        .map_err(|error| io("inspect bundle source", source, error))?;
    if metadata.file_type().is_symlink() {
        return Err(BundleError::UnsupportedObject {
            path: source.to_path_buf(),
            detail: "symbolic links are not bundle members".to_owned(),
        });
    }
    if metadata.is_file() {
        return add_file(materials, source, publication, role);
    }
    if !metadata.is_dir() {
        return Err(BundleError::UnsupportedObject {
            path: source.to_path_buf(),
            detail: "only ordinary files and directories are supported".to_owned(),
        });
    }
    add_material(
        materials,
        publication.clone(),
        EntryKind::Directory,
        0,
        None,
        None,
        role,
    )?;
    let mut children = std::fs::read_dir(source)
        .map_err(|error| io("enumerate bundle source", source, error))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| io("read bundle source entry", source, error))?;
    children.sort();
    for child in children {
        let name = child
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| BundleError::InvalidPath {
                path: child.display().to_string(),
                detail: "path is not valid UTF-8".to_owned(),
            })?;
        add_tree(materials, &child, format!("{publication}/{name}"), role)?;
    }
    Ok(())
}

fn add_file(
    materials: &mut Materials<'_>,
    source: &Path,
    publication: String,
    role: EntryRole,
) -> Result<(), BundleError> {
    let (byte_length, digest) = hash_regular_file(source, materials.limits.max_entry_bytes)?;
    add_material(
        materials,
        publication,
        EntryKind::File,
        byte_length,
        Some(digest),
        Some(source.to_path_buf()),
        role,
    )
}

fn add_material(
    materials: &mut Materials<'_>,
    path: String,
    kind: EntryKind,
    byte_length: u64,
    sha256: Option<String>,
    source: Option<PathBuf>,
    role: EntryRole,
) -> Result<(), BundleError> {
    validate_archive_path(&path)?;
    if let Some(existing) = materials.values.get_mut(&path) {
        if existing.entry.kind != kind
            || existing.entry.byte_length != byte_length
            || existing.entry.sha256 != sha256
        {
            return Err(BundleError::InvalidArchive(format!(
                "ambiguous duplicate path `{path}`"
            )));
        }
        if !existing.entry.roles.contains(&role) {
            existing.entry.roles.push(role);
            existing.entry.roles.sort_unstable();
        }
        return Ok(());
    }
    if materials.values.len() >= materials.limits.max_entries {
        return Err(BundleError::InvalidArchive(format!(
            "entry count exceeds configured limit {}",
            materials.limits.max_entries
        )));
    }
    materials.payload_bytes = materials
        .payload_bytes
        .checked_add(byte_length)
        .filter(|total| *total <= materials.limits.max_payload_bytes)
        .ok_or_else(|| {
            BundleError::InvalidArchive(format!(
                "payload exceeds configured limit {} bytes",
                materials.limits.max_payload_bytes
            ))
        })?;
    materials.values.insert(
        path.clone(),
        Material {
            entry: BundleEntry {
                path,
                roles: vec![role],
                kind,
                byte_length,
                sha256,
            },
            source,
        },
    );
    Ok(())
}

fn open_regular_file(path: &Path, max_bytes: u64) -> Result<File, BundleError> {
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| io("inspect ordinary file", path, error))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(BundleError::UnsupportedObject {
            path: path.to_path_buf(),
            detail: "expected an ordinary file, not a symlink or special object".to_owned(),
        });
    }
    if metadata.len() > max_bytes {
        return Err(BundleError::InvalidArchive(format!(
            "file `{}` exceeds configured limit {max_bytes} bytes",
            path.display()
        )));
    }
    File::open(path).map_err(|error| io("open ordinary file", path, error))
}

fn hash_regular_file(path: &Path, max_bytes: u64) -> Result<(u64, String), BundleError> {
    let file = open_regular_file(path, max_bytes)?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut total = 0_u64;
    let mut buffer = vec![0_u8; COPY_BUFFER_LENGTH].into_boxed_slice();
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|source| io("hash ordinary file", path, source))?;
        if count == 0 {
            break;
        }
        total = total
            .checked_add(count as u64)
            .filter(|value| *value <= max_bytes)
            .ok_or_else(|| {
                BundleError::InvalidArchive(format!(
                    "file `{}` exceeds configured limit {max_bytes} bytes",
                    path.display()
                ))
            })?;
        hasher.update(&buffer[..count]);
    }
    Ok((total, hex(hasher.finalize().as_slice())))
}

fn verify_locked_materials(
    base: &Path,
    lock: &ProjectLock,
    materials: &Materials<'_>,
) -> Result<(), BundleError> {
    for value in lock
        .module_roots
        .iter()
        .chain(&lock.device_profile_roots)
        .chain(&lock.audio_profile_roots)
        .chain(&lock.assets)
        .chain(&lock.adapters)
    {
        if value.content_kind.value == ContentKind::File {
            verify_material_digest(materials, &value.path.value, &value.content_sha256.value)?;
        }
    }
    for component in &lock.components {
        verify_material_digest(
            materials,
            &component.component_path.value,
            &component.component_sha256.value,
        )?;
        verify_material_digest(
            materials,
            &component.manifest_path.value,
            &component.manifest_sha256.value,
        )?;
    }
    // Directory tree digests include empty directories and are checked by the
    // second owner verification above. This parameter documents that all
    // publication paths are rooted at the same verified specification base.
    let _ = base;
    Ok(())
}

fn verify_material_digest(
    materials: &Materials<'_>,
    path: &str,
    expected: &str,
) -> Result<(), BundleError> {
    let material = materials
        .values
        .get(path)
        .ok_or_else(|| BundleError::InvalidArchive(format!("locked path `{path}` is absent")))?;
    let actual = material.entry.sha256.as_deref().unwrap_or_default();
    if actual != expected {
        return Err(BundleError::DigestDrift {
            path: path.to_owned(),
            expected: expected.to_owned(),
            actual: actual.to_owned(),
        });
    }
    Ok(())
}

fn verify_file_unchanged(
    materials: &Materials<'_>,
    publication: &str,
    source: &Path,
) -> Result<(), BundleError> {
    let expected = materials
        .values
        .get(publication)
        .and_then(|material| material.entry.sha256.as_deref())
        .ok_or_else(|| {
            BundleError::InvalidArchive(format!("owner file `{publication}` is absent"))
        })?;
    let (_, actual) = hash_regular_file(source, materials.limits.max_entry_bytes)?;
    if actual != expected {
        return Err(BundleError::DigestDrift {
            path: publication.to_owned(),
            expected: expected.to_owned(),
            actual,
        });
    }
    Ok(())
}

fn requirements(
    lock: &ProjectLock,
    explicit: &[ExternalRequirement],
) -> Result<Vec<ExternalRequirement>, BundleError> {
    if explicit
        .iter()
        .any(|value| value.kind == ExternalRequirementKind::NativePackage)
    {
        return Err(BundleError::InvalidArchive(
            "native package requirements must come from the verified project lock".to_owned(),
        ));
    }
    let mut values = explicit.to_vec();
    for value in &lock.native_packages {
        values.push(ExternalRequirement {
            kind: ExternalRequirementKind::NativePackage,
            id: value.id.value.clone(),
            version: Some(value.version.value.clone()),
            sha256: Some(value.application_build_sha256.value.clone()),
        });
    }
    for value in &values {
        validate_requirement(value)?;
    }
    values.sort();
    values.dedup();
    if values
        .windows(2)
        .any(|pair| pair[0].kind == pair[1].kind && pair[0].id == pair[1].id)
    {
        return Err(BundleError::InvalidArchive(
            "one external resource identity has conflicting requirements".to_owned(),
        ));
    }
    Ok(values)
}

fn validate_requirement(value: &ExternalRequirement) -> Result<(), BundleError> {
    if value.id.trim().is_empty()
        || value
            .version
            .as_ref()
            .is_some_and(|item| item.trim().is_empty())
    {
        return Err(BundleError::InvalidArchive(
            "external requirement identities and versions must not be empty".to_owned(),
        ));
    }
    if let Some(digest) = &value.sha256
        && !is_sha256(digest)
    {
        return Err(BundleError::InvalidArchive(format!(
            "external requirement `{}` has an invalid SHA-256",
            value.id
        )));
    }
    Ok(())
}

fn satisfies(requirement: &ExternalRequirement, capability: &HostCapability) -> bool {
    requirement.kind == capability.kind
        && requirement.id == capability.id
        && requirement
            .version
            .as_ref()
            .is_none_or(|version| capability.version.as_ref() == Some(version))
        && requirement
            .sha256
            .as_ref()
            .is_none_or(|digest| capability.sha256.as_ref() == Some(digest))
}

fn validate_manifest(manifest: &BundleManifest) -> Result<(), BundleError> {
    if manifest.schema_version != BUNDLE_SCHEMA_VERSION {
        return Err(BundleError::InvalidArchive(format!(
            "unsupported schema version {}",
            manifest.schema_version
        )));
    }
    let mut previous: Option<&str> = None;
    let mut portable = BTreeSet::new();
    let mut kinds = BTreeMap::new();
    for entry in &manifest.entries {
        validate_archive_path(&entry.path)?;
        if previous.is_some_and(|value| value >= entry.path.as_str()) {
            return Err(BundleError::InvalidArchive(
                "entries are not strictly sorted and unique".to_owned(),
            ));
        }
        previous = Some(&entry.path);
        let folded = entry.path.to_ascii_lowercase();
        if !portable.insert(folded) {
            return Err(BundleError::InvalidArchive(format!(
                "case-ambiguous path `{}`",
                entry.path
            )));
        }
        if entry.roles.is_empty() || entry.roles.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(BundleError::InvalidArchive(format!(
                "entry `{}` roles are not strictly sorted and unique",
                entry.path
            )));
        }
        match entry.kind {
            EntryKind::File => {
                if entry
                    .sha256
                    .as_deref()
                    .is_none_or(|value| !is_sha256(value))
                {
                    return Err(BundleError::InvalidArchive(format!(
                        "file `{}` has no valid SHA-256",
                        entry.path
                    )));
                }
            }
            EntryKind::Directory => {
                if entry.byte_length != 0 || entry.sha256.is_some() {
                    return Err(BundleError::InvalidArchive(format!(
                        "directory `{}` carries file metadata",
                        entry.path
                    )));
                }
            }
        }
        kinds.insert(entry.path.as_str(), entry.kind);
    }
    for (path, kind) in &kinds {
        let mut prefix = String::new();
        for part in path
            .split('/')
            .take(path.split('/').count().saturating_sub(1))
        {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            if kinds.get(prefix.as_str()) == Some(&EntryKind::File) {
                return Err(BundleError::InvalidArchive(format!(
                    "file `{prefix}` is an ambiguous ancestor of `{path}`"
                )));
            }
        }
        let _ = kind;
    }
    validate_owner_documents(manifest, &kinds)?;
    if manifest
        .external_requirements
        .windows(2)
        .any(|pair| pair[0] >= pair[1])
    {
        return Err(BundleError::InvalidArchive(
            "external requirements are not strictly sorted and unique".to_owned(),
        ));
    }
    for requirement in &manifest.external_requirements {
        validate_requirement(requirement)?;
    }
    if manifest
        .external_requirements
        .windows(2)
        .any(|pair| pair[0].kind == pair[1].kind && pair[0].id == pair[1].id)
    {
        return Err(BundleError::InvalidArchive(
            "one external resource identity has conflicting requirements".to_owned(),
        ));
    }
    if !is_sha256(&manifest.render_input_witness.project_content_sha256)
        || !is_sha256(&manifest.render_input_witness.source_sha256)
        || !is_sha256(&manifest.render_input_witness.complete_inputs_sha256)
    {
        return Err(BundleError::InvalidArchive(
            "render input witness contains an invalid SHA-256".to_owned(),
        ));
    }
    let actual_inputs = inputs_digest(&manifest.entries);
    if actual_inputs != manifest.render_input_witness.complete_inputs_sha256 {
        return Err(BundleError::DigestDrift {
            path: "render_input_witness.complete_inputs_sha256".to_owned(),
            expected: manifest.render_input_witness.complete_inputs_sha256.clone(),
            actual: actual_inputs,
        });
    }
    Ok(())
}

fn validate_owner_documents(
    manifest: &BundleManifest,
    kinds: &BTreeMap<&str, EntryKind>,
) -> Result<(), BundleError> {
    for (label, path, role) in [
        (
            "specification",
            &manifest.owner_documents.specification,
            EntryRole::ProjectSpecification,
        ),
        (
            "lock",
            &manifest.owner_documents.lock,
            EntryRole::ProjectLock,
        ),
        (
            "project_snapshot",
            &manifest.owner_documents.project_snapshot,
            EntryRole::ProjectSnapshot,
        ),
        (
            "source",
            &manifest.owner_documents.source,
            EntryRole::ProjectSource,
        ),
    ] {
        validate_archive_path(path)?;
        if kinds.get(path.as_str()) != Some(&EntryKind::File) {
            return Err(BundleError::InvalidArchive(format!(
                "owner document `{label}` does not select an archived file"
            )));
        }
        let entry = manifest
            .entries
            .iter()
            .find(|entry| entry.path == *path)
            .expect("kind lookup proved owner entry exists");
        if !entry.roles.contains(&role) {
            return Err(BundleError::InvalidArchive(format!(
                "owner document `{label}` lacks its owner role"
            )));
        }
    }
    Ok(())
}

fn inputs_digest(entries: &[BundleEntry]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"neume-bundle-complete-inputs-v1\0");
    for entry in entries {
        hasher.update(entry.path.as_bytes());
        hasher.update([0]);
        hasher.update(match entry.kind {
            EntryKind::File => b"file".as_slice(),
            EntryKind::Directory => b"directory".as_slice(),
        });
        hasher.update(entry.byte_length.to_le_bytes());
        for role in &entry.roles {
            let bytes = serde_json::to_vec(role).unwrap_or_default();
            hasher.update(bytes);
            hasher.update([0]);
        }
        if let Some(digest) = &entry.sha256 {
            hasher.update(digest.as_bytes());
        }
        hasher.update([0xff]);
    }
    hex(hasher.finalize().as_slice())
}

fn validate_limits(manifest: &BundleManifest, limits: &BundleLimits) -> Result<(), BundleError> {
    if manifest.entries.len() > limits.max_entries {
        return Err(BundleError::InvalidArchive(format!(
            "entry count {} exceeds configured limit {}",
            manifest.entries.len(),
            limits.max_entries
        )));
    }
    let mut total = 0_u64;
    for entry in &manifest.entries {
        if entry.byte_length > limits.max_entry_bytes {
            return Err(BundleError::InvalidArchive(format!(
                "entry `{}` exceeds configured limit {} bytes",
                entry.path, limits.max_entry_bytes
            )));
        }
        total = total
            .checked_add(entry.byte_length)
            .filter(|value| *value <= limits.max_payload_bytes)
            .ok_or_else(|| {
                BundleError::InvalidArchive(format!(
                    "payload exceeds configured limit {} bytes",
                    limits.max_payload_bytes
                ))
            })?;
    }
    for path in [
        &manifest.owner_documents.specification,
        &manifest.owner_documents.lock,
        &manifest.owner_documents.project_snapshot,
    ] {
        let entry = manifest
            .entries
            .iter()
            .find(|entry| entry.path == *path)
            .expect("owner validation proved entry exists");
        if entry.byte_length > limits.max_owner_document_bytes {
            return Err(BundleError::InvalidArchive(format!(
                "owner document `{path}` exceeds configured limit {} bytes",
                limits.max_owner_document_bytes
            )));
        }
    }
    Ok(())
}

fn validate_configured_limits(limits: &BundleLimits) -> Result<(), BundleError> {
    let ceiling = BundleLimits::default();
    let valid = limits.max_manifest_bytes > 0
        && limits.max_manifest_bytes <= ceiling.max_manifest_bytes
        && limits.max_entries > 0
        && limits.max_entries <= ceiling.max_entries
        && limits.max_entry_bytes > 0
        && limits.max_entry_bytes <= ceiling.max_entry_bytes
        && limits.max_payload_bytes > 0
        && limits.max_payload_bytes <= ceiling.max_payload_bytes
        && limits.max_owner_document_bytes > 0
        && limits.max_owner_document_bytes <= ceiling.max_owner_document_bytes;
    if !valid {
        return Err(BundleError::InvalidArchive(
            "bundle limits must be nonzero and no larger than the hard default ceilings".to_owned(),
        ));
    }
    Ok(())
}

fn copy_source_to_archive(
    source: &Path,
    output: &mut impl Write,
    entry: &BundleEntry,
    max_bytes: u64,
) -> Result<(), BundleError> {
    let mut file = open_regular_file(source, max_bytes)?;
    let mut hasher = Sha256::new();
    let mut remaining = entry.byte_length;
    let mut buffer = vec![0_u8; COPY_BUFFER_LENGTH].into_boxed_slice();
    while remaining > 0 {
        let wanted = usize::try_from(remaining.min(buffer.len() as u64))
            .expect("buffer-sized read fits usize");
        let count = file
            .read(&mut buffer[..wanted])
            .map_err(|error| io("read bundle source during publication", source, error))?;
        if count == 0 {
            return Err(BundleError::DigestDrift {
                path: entry.path.clone(),
                expected: entry.sha256.clone().unwrap_or_default(),
                actual: hex(hasher.finalize().as_slice()),
            });
        }
        output
            .write_all(&buffer[..count])
            .map_err(|error| io("write bundle payload", source, error))?;
        hasher.update(&buffer[..count]);
        remaining -= count as u64;
    }
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| io("check bundle source length", source, error))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let actual = hex(hasher.finalize().as_slice());
    let expected = entry.sha256.as_deref().unwrap_or_default();
    if actual != expected {
        return Err(BundleError::DigestDrift {
            path: entry.path.clone(),
            expected: expected.to_owned(),
            actual,
        });
    }
    Ok(())
}

fn hash_exact_reader(
    reader: &mut impl Read,
    byte_length: u64,
    archive: &Path,
    entry: &str,
) -> Result<String, BundleError> {
    let mut remaining = byte_length;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; COPY_BUFFER_LENGTH].into_boxed_slice();
    while remaining > 0 {
        let wanted = usize::try_from(remaining.min(buffer.len() as u64))
            .expect("buffer-sized read fits usize");
        let count = reader
            .read(&mut buffer[..wanted])
            .map_err(|source| io("read bundle payload", archive, source))?;
        if count == 0 {
            return Err(BundleError::InvalidArchive(format!(
                "entry `{entry}` is truncated"
            )));
        }
        hasher.update(&buffer[..count]);
        remaining -= count as u64;
    }
    Ok(hex(hasher.finalize().as_slice()))
}

fn write_archive<'a>(
    output: &Path,
    manifest: &BundleManifest,
    materials: impl Iterator<Item = &'a Material>,
    limits: &BundleLimits,
) -> Result<(), BundleError> {
    let manifest_bytes = serde_json::to_vec(manifest)?;
    let length = u64::try_from(manifest_bytes.len())
        .map_err(|_| BundleError::InvalidArchive("manifest is too large".to_owned()))?;
    if length > limits.max_manifest_bytes {
        return Err(BundleError::InvalidArchive(format!(
            "manifest exceeds configured limit {} bytes",
            limits.max_manifest_bytes
        )));
    }
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|source| io("create bundle output directory", parent, source))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .map_err(|source| io("create temporary bundle", parent, source))?;
    temporary
        .write_all(MAGIC)
        .and_then(|()| temporary.write_all(&length.to_le_bytes()))
        .and_then(|()| temporary.write_all(&Sha256::digest(&manifest_bytes)))
        .and_then(|()| temporary.write_all(&manifest_bytes))
        .map_err(|source| io("write bundle header", temporary.path(), source))?;
    for material in materials {
        if material.entry.kind == EntryKind::File {
            let source = material.source.as_ref().ok_or_else(|| {
                BundleError::InvalidArchive(format!("file `{}` has no source", material.entry.path))
            })?;
            copy_source_to_archive(
                source,
                &mut temporary,
                &material.entry,
                limits.max_entry_bytes,
            )?;
        }
    }
    temporary
        .as_file()
        .sync_all()
        .map_err(|source| io("sync bundle", temporary.path(), source))?;
    temporary
        .persist(output)
        .map_err(|error| io("atomically publish bundle", output, error.error))?;
    Ok(())
}

struct ValidatedArchive {
    manifest: BundleManifest,
    offsets: Vec<Option<u64>>,
    file: File,
}

fn read_archive(path: &Path, limits: &BundleLimits) -> Result<ValidatedArchive, BundleError> {
    let mut file = File::open(path).map_err(|source| io("open bundle archive", path, source))?;
    let mut header = [0_u8; HEADER_LENGTH];
    file.read_exact(&mut header)
        .map_err(|source| io("read bundle header", path, source))?;
    if &header[..MAGIC.len()] != MAGIC {
        return Err(BundleError::InvalidArchive(
            "missing or unsupported archive magic".to_owned(),
        ));
    }
    let length_start = MAGIC.len();
    let length_end = length_start + 8;
    let manifest_length = u64::from_le_bytes(
        header[length_start..length_end]
            .try_into()
            .expect("fixed header slice"),
    );
    if manifest_length > limits.max_manifest_bytes {
        return Err(BundleError::InvalidArchive(format!(
            "manifest exceeds configured limit {} bytes",
            limits.max_manifest_bytes
        )));
    }
    let manifest_length = usize::try_from(manifest_length)
        .map_err(|_| BundleError::InvalidArchive("manifest length is too large".to_owned()))?;
    let mut manifest_bytes = vec![0_u8; manifest_length];
    file.read_exact(&mut manifest_bytes)
        .map_err(|source| io("read bundle manifest", path, source))?;
    let expected_manifest = &header[length_end..HEADER_LENGTH];
    let actual_manifest = Sha256::digest(&manifest_bytes);
    if actual_manifest.as_slice() != expected_manifest {
        return Err(BundleError::DigestDrift {
            path: "bundle manifest".to_owned(),
            expected: hex(expected_manifest),
            actual: hex(actual_manifest.as_slice()),
        });
    }
    let manifest: BundleManifest = serde_json::from_slice(&manifest_bytes)?;
    if serde_json::to_vec(&manifest)? != manifest_bytes {
        return Err(BundleError::InvalidArchive(
            "manifest is not canonical JSON".to_owned(),
        ));
    }
    validate_manifest(&manifest)?;
    validate_limits(&manifest, limits)?;

    let mut cursor = u64::try_from(HEADER_LENGTH)
        .expect("header length fits u64")
        .checked_add(manifest_length as u64)
        .ok_or_else(|| BundleError::InvalidArchive("payload offset overflow".to_owned()))?;
    let mut offsets = Vec::with_capacity(manifest.entries.len());
    for entry in &manifest.entries {
        if entry.kind == EntryKind::Directory {
            offsets.push(None);
            continue;
        }
        offsets.push(Some(cursor));
        let actual = hash_exact_reader(&mut file, entry.byte_length, path, &entry.path)?;
        let expected = entry.sha256.as_deref().unwrap_or_default();
        if actual != expected {
            return Err(BundleError::DigestDrift {
                path: entry.path.clone(),
                expected: expected.to_owned(),
                actual,
            });
        }
        cursor = cursor
            .checked_add(entry.byte_length)
            .ok_or_else(|| BundleError::InvalidArchive("payload offset overflow".to_owned()))?;
    }
    let mut trailing = [0_u8; 1];
    if file
        .read(&mut trailing)
        .map_err(|source| io("check bundle end", path, source))?
        != 0
    {
        return Err(BundleError::InvalidArchive(
            "archive has unclaimed trailing bytes".to_owned(),
        ));
    }
    validate_owner_payloads(&mut file, &manifest, &offsets, limits, path)?;
    Ok(ValidatedArchive {
        manifest,
        offsets,
        file,
    })
}

fn validate_owner_payloads(
    file: &mut File,
    manifest: &BundleManifest,
    offsets: &[Option<u64>],
    limits: &BundleLimits,
    archive_path: &Path,
) -> Result<(), BundleError> {
    let specification_bytes = read_owner_document(
        file,
        manifest,
        offsets,
        &manifest.owner_documents.specification,
        limits,
        archive_path,
    )?;
    let lock_bytes = read_owner_document(
        file,
        manifest,
        offsets,
        &manifest.owner_documents.lock,
        limits,
        archive_path,
    )?;
    let project_bytes = read_owner_document(
        file,
        manifest,
        offsets,
        &manifest.owner_documents.project_snapshot,
        limits,
        archive_path,
    )?;
    let specification: ProjectSpecification =
        toml_from_slice(&specification_bytes, "project specification")?;
    let lock: ProjectLock = serde_json::from_slice(&lock_bytes)?;
    let project: Project = serde_json::from_slice(&project_bytes)?;
    let source_entry = manifest
        .entries
        .iter()
        .find(|entry| entry.path == manifest.owner_documents.source)
        .expect("owner path validation proved source exists");
    let source_sha = source_entry.sha256.clone().unwrap_or_default();
    if project.source_sha256 != source_sha {
        return Err(BundleError::SourceDrift {
            expected: project.source_sha256,
            actual: source_sha,
        });
    }
    if project.content_hash() != manifest.render_input_witness.project_content_sha256 {
        return Err(BundleError::DigestDrift {
            path: manifest.owner_documents.project_snapshot.clone(),
            expected: manifest.render_input_witness.project_content_sha256.clone(),
            actual: project.content_hash(),
        });
    }
    if manifest.render_input_witness.source_sha256 != source_sha {
        return Err(BundleError::DigestDrift {
            path: manifest.owner_documents.source.clone(),
            expected: manifest.render_input_witness.source_sha256.clone(),
            actual: source_sha,
        });
    }
    let resolved_source = resolve_archived_reference(
        &manifest.owner_documents.project_snapshot,
        &project.source_file,
    )?;
    if resolved_source != manifest.owner_documents.source {
        return Err(BundleError::InvalidArchive(format!(
            "project snapshot source resolves to `{resolved_source}`, not its owner entry"
        )));
    }
    for track in &project.tracks {
        for take in &track.takes {
            let resolved =
                resolve_archived_reference(&manifest.owner_documents.project_snapshot, &take.path)?;
            let Some(entry) = manifest.entries.iter().find(|entry| entry.path == resolved) else {
                return Err(BundleError::InvalidArchive(format!(
                    "project take `{}` is not archived",
                    take.path
                )));
            };
            if entry.kind != EntryKind::File || !entry.roles.contains(&EntryRole::Take) {
                return Err(BundleError::InvalidArchive(format!(
                    "project take `{}` lacks an ordinary take entry",
                    take.path
                )));
            }
        }
    }
    // Parsing here validates the owner schemas without reproducing their
    // normalization or project-state definitions in this crate.
    let _ = (specification, lock);
    Ok(())
}

fn read_owner_document(
    file: &mut File,
    manifest: &BundleManifest,
    offsets: &[Option<u64>],
    path: &str,
    limits: &BundleLimits,
    archive_path: &Path,
) -> Result<Vec<u8>, BundleError> {
    let index = manifest
        .entries
        .iter()
        .position(|entry| entry.path == path)
        .ok_or_else(|| BundleError::InvalidArchive(format!("missing owner path `{path}`")))?;
    let entry = &manifest.entries[index];
    if entry.byte_length > limits.max_owner_document_bytes {
        return Err(BundleError::InvalidArchive(format!(
            "owner document `{path}` exceeds configured limit {} bytes",
            limits.max_owner_document_bytes
        )));
    }
    let offset = offsets[index].ok_or_else(|| {
        BundleError::InvalidArchive(format!("owner document `{path}` has no payload"))
    })?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|source| io("seek owner document", archive_path, source))?;
    let length = usize::try_from(entry.byte_length).map_err(|_| {
        BundleError::InvalidArchive(format!("owner document `{path}` is too large"))
    })?;
    let mut bytes = vec![0_u8; length];
    file.read_exact(&mut bytes)
        .map_err(|source| io("read owner document", archive_path, source))?;
    Ok(bytes)
}

fn resolve_archived_reference(snapshot: &str, referenced: &str) -> Result<String, BundleError> {
    if Path::new(referenced).is_absolute() || referenced.contains('\\') || referenced.contains(':')
    {
        return Err(BundleError::InvalidPath {
            path: referenced.to_owned(),
            detail: "owner reference must be a portable relative path".to_owned(),
        });
    }
    let mut parts = snapshot
        .split('/')
        .take(snapshot.split('/').count().saturating_sub(1))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for component in referenced.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(BundleError::InvalidPath {
                        path: referenced.to_owned(),
                        detail: "owner reference escapes the bundle root".to_owned(),
                    });
                }
            }
            value => parts.push(value.to_owned()),
        }
    }
    let resolved = parts.join("/");
    validate_archive_path(&resolved)?;
    Ok(resolved)
}

fn toml_from_slice<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    label: &str,
) -> Result<T, BundleError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|error| BundleError::InvalidArchive(format!("{label} is not UTF-8: {error}")))?;
    toml::from_str(source)
        .map_err(|error| BundleError::InvalidArchive(format!("{label} TOML failed: {error}")))
}

fn copy_archive_file(
    source: &mut File,
    path: &Path,
    byte_length: u64,
    expected: &str,
) -> Result<(), BundleError> {
    use std::fs::OpenOptions;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| io("create staged file", path, source))?;
    let mut remaining = byte_length;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; COPY_BUFFER_LENGTH].into_boxed_slice();
    while remaining > 0 {
        let wanted = usize::try_from(remaining.min(buffer.len() as u64))
            .expect("buffer-sized read fits usize");
        let count = source
            .read(&mut buffer[..wanted])
            .map_err(|error| io("read validated bundle payload", path, error))?;
        if count == 0 {
            return Err(BundleError::InvalidArchive(format!(
                "entry `{}` changed or truncated during extraction",
                path.display()
            )));
        }
        output
            .write_all(&buffer[..count])
            .map_err(|error| io("write staged file", path, error))?;
        hasher.update(&buffer[..count]);
        remaining -= count as u64;
    }
    let actual = hex(hasher.finalize().as_slice());
    if actual != expected {
        return Err(BundleError::DigestDrift {
            path: path.display().to_string(),
            expected: expected.to_owned(),
            actual,
        });
    }
    output
        .sync_all()
        .map_err(|source| io("sync staged file", path, source))
}

fn io(operation: &'static str, path: &Path, source: std::io::Error) -> BundleError {
    BundleError::Io {
        operation,
        path: path.to_path_buf(),
        source,
    }
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
fn sha256(bytes: &[u8]) -> String {
    hex(Sha256::digest(bytes).as_slice())
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, role: EntryRole) -> BundleEntry {
        BundleEntry {
            path: path.to_owned(),
            roles: vec![role],
            kind: EntryKind::File,
            byte_length: 0,
            sha256: Some(sha256(&[])),
        }
    }

    fn manifest() -> BundleManifest {
        let entries = vec![
            entry("piece.neu", EntryRole::ProjectSource),
            entry("piece.neume-lock.json", EntryRole::ProjectLock),
            entry("piece.neume-project", EntryRole::ProjectSnapshot),
            entry("piece.neume-spec.toml", EntryRole::ProjectSpecification),
        ];
        BundleManifest {
            schema_version: BUNDLE_SCHEMA_VERSION,
            owner_documents: OwnerDocuments {
                specification: "piece.neume-spec.toml".to_owned(),
                lock: "piece.neume-lock.json".to_owned(),
                project_snapshot: "piece.neume-project".to_owned(),
                source: "piece.neu".to_owned(),
            },
            render_input_witness: RenderInputWitness {
                project_content_sha256: sha256(b"project"),
                source_sha256: sha256(b"source"),
                complete_inputs_sha256: inputs_digest(&entries),
            },
            entries,
            external_requirements: Vec::new(),
        }
    }

    #[test]
    fn path_validator_rejects_traversal_and_nonportable_spellings() {
        for path in [
            "../escape",
            "a/../../escape",
            "/absolute",
            "a\\b",
            "C:drive",
        ] {
            assert!(matches!(
                validate_archive_path(path),
                Err(BundleError::InvalidPath { .. })
            ));
        }
    }

    #[test]
    fn manifest_rejects_duplicate_and_case_ambiguous_paths() {
        let mut duplicate = manifest();
        duplicate.entries[1].path = duplicate.entries[0].path.clone();
        duplicate
            .entries
            .sort_by(|left, right| left.path.cmp(&right.path));
        duplicate.render_input_witness.complete_inputs_sha256 = inputs_digest(&duplicate.entries);
        assert!(matches!(
            validate_manifest(&duplicate),
            Err(BundleError::InvalidArchive(_))
        ));

        let mut case_ambiguous = manifest();
        case_ambiguous
            .entries
            .push(entry("PIECE.NEU", EntryRole::Asset));
        case_ambiguous
            .entries
            .sort_by(|left, right| left.path.cmp(&right.path));
        case_ambiguous.render_input_witness.complete_inputs_sha256 =
            inputs_digest(&case_ambiguous.entries);
        assert!(matches!(
            validate_manifest(&case_ambiguous),
            Err(BundleError::InvalidArchive(_))
        ));
    }

    #[test]
    fn manifest_rejects_file_ancestor_ambiguity() {
        let mut value = manifest();
        value.entries.push(entry("assets", EntryRole::Asset));
        value
            .entries
            .push(entry("assets/sample.wav", EntryRole::Asset));
        value
            .entries
            .sort_by(|left, right| left.path.cmp(&right.path));
        value.render_input_witness.complete_inputs_sha256 = inputs_digest(&value.entries);
        assert!(matches!(
            validate_manifest(&value),
            Err(BundleError::InvalidArchive(_))
        ));
    }
}
