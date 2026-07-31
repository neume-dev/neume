//! Pure, derived editor index for one exactly verified project.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use neume_dsl::resolver::{is_exported_binding, resolve_module_path};
use neume_dsl::{Program, Stmt};
use neume_project::{ContentKind, ProjectMetadata};
use serde_json::{Value, json};

use super::{SyntaxIndex, Word};

#[derive(Debug)]
pub(super) struct WorkspaceIndexError {
    detail: String,
}

impl WorkspaceIndexError {
    fn new(detail: impl Into<String>) -> Self {
        Self {
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for WorkspaceIndexError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.detail)
    }
}

struct IndexedModule {
    root_id: String,
    path: PathBuf,
    uri: String,
    source: String,
    program: Program,
    syntax: SyntaxIndex,
}

/// One imported declaration projected into an open document.
pub(super) struct ImportedDefinition<'a> {
    pub(super) uri: &'a str,
    pub(super) source: &'a str,
    pub(super) word: &'a Word,
    pub(super) root_id: &'a str,
}

/// LSP-owned, read-only projection of verified project files and metadata.
///
/// The project specification and lock remain authoritative in
/// `neume-project`. The source parser and module resolution laws remain
/// authoritative in `neume-dsl`. This value can be rebuilt or discarded at
/// any time without changing either owner.
pub(super) struct WorkspaceIndex {
    project_base: PathBuf,
    module_roots: Vec<PathBuf>,
    modules: BTreeMap<PathBuf, IndexedModule>,
    projection: Value,
}

impl WorkspaceIndex {
    pub(super) fn from_verified_project(
        specification_path: &Path,
        metadata: &ProjectMetadata,
    ) -> Result<Self, WorkspaceIndexError> {
        let lock = metadata.lock.as_ref().ok_or_else(|| {
            WorkspaceIndexError::new("a verified project lock is required for workspace indexing")
        })?;
        let base = specification_path
            .parent()
            .unwrap_or_else(|| Path::new("."));
        let project_base = fs::canonicalize(base).map_err(|error| {
            WorkspaceIndexError::new(format!(
                "could not resolve project directory `{}`: {error}",
                base.display()
            ))
        })?;
        let mut module_roots = Vec::new();
        let mut modules = BTreeMap::new();

        for root in &lock.module_roots {
            let path = base.join(&root.path.value);
            let canonical = fs::canonicalize(&path).map_err(|error| {
                WorkspaceIndexError::new(format!(
                    "could not open locked module root `{}` at `{}`: {error}",
                    root.id.value,
                    path.display()
                ))
            })?;
            match root.content_kind.value {
                ContentKind::File => {
                    if canonical
                        .extension()
                        .is_none_or(|extension| extension != "neu")
                    {
                        return Err(WorkspaceIndexError::new(format!(
                            "locked module file `{}` must use the `.neu` extension",
                            canonical.display()
                        )));
                    }
                    let parent = canonical.parent().ok_or_else(|| {
                        WorkspaceIndexError::new(format!(
                            "locked module file `{}` has no parent directory",
                            canonical.display()
                        ))
                    })?;
                    module_roots.push(parent.to_path_buf());
                    index_module(&root.id.value, &canonical, &mut modules)?;
                }
                ContentKind::Directory => {
                    module_roots.push(canonical.clone());
                    index_directory(&root.id.value, &canonical, &mut modules)?;
                }
            }
        }

        neume_project::verify_lock(specification_path, lock).map_err(|error| {
            WorkspaceIndexError::new(format!(
                "project content changed while the workspace index was prepared: {error}"
            ))
        })?;
        let projection = project_projection(&project_base, metadata, &modules);
        Ok(Self {
            project_base,
            module_roots,
            modules,
            projection,
        })
    }

    pub(super) const fn projection(&self) -> &Value {
        &self.projection
    }

    pub(super) fn extension_completion_items(&self) -> Vec<Value> {
        self.projection["wasm_components"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|component| {
                component["capabilities"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(move |capability| {
                        let label = capability["name"].as_str().unwrap_or_default();
                        let kind = capability["kind"].as_str().unwrap_or("capability");
                        let identity = component["identity"].as_str().unwrap_or_default();
                        json!({
                            "label": label,
                            "kind": if kind == "transform" { 3 } else { 12 },
                            "detail": format!(
                                "locked {} from {} | {}",
                                kind,
                                identity,
                                "activation required"
                            ),
                            "sortText": format!("2:{identity}:{label}"),
                            "data": {
                                "projectExtension": component,
                                "capability": capability
                            }
                        })
                    })
            })
            .collect()
    }

    pub(super) fn imported_definitions<'a>(
        &'a self,
        importing_uri: &str,
        importing_program: &Program,
    ) -> Vec<ImportedDefinition<'a>> {
        let Some(importing_path) = file_uri_path(importing_uri) else {
            return Vec::new();
        };
        let importing_path = importing_path.canonicalize().unwrap_or(importing_path);
        if !importing_path.starts_with(&self.project_base) {
            return Vec::new();
        }
        let mut visited = BTreeSet::new();
        let mut definitions = Vec::new();
        self.collect_imported_definitions(
            importing_program,
            &importing_path,
            &mut visited,
            &mut definitions,
        );
        definitions
    }

    fn collect_imported_definitions<'a>(
        &'a self,
        program: &Program,
        importing_path: &Path,
        visited: &mut BTreeSet<PathBuf>,
        definitions: &mut Vec<ImportedDefinition<'a>>,
    ) {
        let base = importing_path.parent().unwrap_or_else(|| Path::new("."));
        for statement in &program.statements {
            let Stmt::ImportDecl { source, .. } = statement else {
                continue;
            };
            let path = resolve_module_path(base, &self.module_roots, source);
            let path = path.canonicalize().unwrap_or(path);
            if !visited.insert(path.clone()) {
                continue;
            }
            let Some(module) = self.modules.get(&path) else {
                continue;
            };
            let mut module_definitions = Vec::new();
            self.collect_imported_definitions(
                &module.program,
                &module.path,
                visited,
                &mut module_definitions,
            );
            module_definitions.extend(module.syntax.definitions.iter().map(|word| {
                ImportedDefinition {
                    uri: &module.uri,
                    source: &module.source,
                    word,
                    root_id: &module.root_id,
                }
            }));
            definitions.extend(
                module_definitions.into_iter().filter(|definition| {
                    is_exported_binding(&module.program, &definition.word.text)
                }),
            );
        }
    }
}

fn index_directory(
    root_id: &str,
    directory: &Path,
    modules: &mut BTreeMap<PathBuf, IndexedModule>,
) -> Result<(), WorkspaceIndexError> {
    let mut entries = fs::read_dir(directory)
        .map_err(|error| {
            WorkspaceIndexError::new(format!(
                "could not read locked module directory `{}`: {error}",
                directory.display()
            ))
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            WorkspaceIndexError::new(format!(
                "could not enumerate locked module directory `{}`: {error}",
                directory.display()
            ))
        })?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let file_type = entry.file_type().map_err(|error| {
            WorkspaceIndexError::new(format!(
                "could not inspect locked module path `{}`: {error}",
                path.display()
            ))
        })?;
        if file_type.is_symlink() {
            return Err(WorkspaceIndexError::new(format!(
                "locked module path `{}` became a symbolic link",
                path.display()
            )));
        }
        if file_type.is_dir() {
            index_directory(root_id, &path, modules)?;
        } else if file_type.is_file()
            && path.extension().is_some_and(|extension| extension == "neu")
        {
            index_module(root_id, &path, modules)?;
        }
    }
    Ok(())
}

fn index_module(
    root_id: &str,
    path: &Path,
    modules: &mut BTreeMap<PathBuf, IndexedModule>,
) -> Result<(), WorkspaceIndexError> {
    let canonical = fs::canonicalize(path).map_err(|error| {
        WorkspaceIndexError::new(format!(
            "could not resolve locked module `{}`: {error}",
            path.display()
        ))
    })?;
    let source = fs::read_to_string(&canonical).map_err(|error| {
        WorkspaceIndexError::new(format!(
            "could not read locked module `{}`: {error}",
            canonical.display()
        ))
    })?;
    let program = neume_dsl::parse(&source).map_err(|_| {
        WorkspaceIndexError::new(format!(
            "locked module `{}` did not parse as Neume source",
            canonical.display()
        ))
    })?;
    let uri = file_uri(&canonical);
    let syntax = SyntaxIndex::new(uri.clone(), &source);
    modules.insert(
        canonical.clone(),
        IndexedModule {
            root_id: root_id.to_owned(),
            path: canonical,
            uri,
            source,
            program,
            syntax,
        },
    );
    Ok(())
}

fn project_projection(
    base: &Path,
    metadata: &ProjectMetadata,
    modules: &BTreeMap<PathBuf, IndexedModule>,
) -> Value {
    let lock = metadata
        .lock
        .as_ref()
        .expect("workspace index is built only from verified lock metadata");
    let source_modules = lock
        .module_roots
        .iter()
        .map(|root| {
            let files = modules
                .values()
                .filter(|module| module.root_id == root.id.value)
                .map(|module| json!({
                    "uri": module.uri,
                    "declarations": module.syntax.definitions.iter().map(|word| word.text.as_str()).collect::<Vec<_>>()
                }))
                .collect::<Vec<_>>();
            json!({
                "identity": root.id.value,
                "kind": "source_module_root",
                "origin": {"uri": file_uri(&base.join(&root.path.value))},
                "version": {"content_sha256": root.content_sha256.value},
                "license": root.license.value,
                "permissions": root.permissions.value,
                "trust": "project_source",
                "files": files
            })
        })
        .collect::<Vec<_>>();
    let wasm_components = lock
        .components
        .iter()
        .map(|component| {
            json!({
                "identity": component.id.value,
                "kind": "wasm_component",
                "origin": {
                    "component": component.component_path.value,
                    "manifest": component.manifest_path.value,
                    "component_sha256": component.component_sha256.value,
                    "manifest_sha256": component.manifest_sha256.value
                },
                "version": {
                    "abi": component.abi.value,
                    "manifest_schema": component.manifest_schema_version.value
                },
                "license": component.license.value,
                "permissions": component.permissions.value,
            "trust": "locked_requires_bounded_activation",
                "capabilities": component.capabilities.value
            })
        })
        .collect::<Vec<_>>();
    let native_packages = lock
        .native_packages
        .iter()
        .map(|package| {
            json!({
                "identity": package.id.value,
                "kind": "native_package",
                "origin": {
                    "source": package.source.value,
                    "application_build_sha256": package.application_build_sha256.value
                },
                "version": package.version.value,
                "license": package.license.value,
                "permissions": package.permissions.value,
            "trust": "application_build_requirement",
                "capabilities": package.capabilities.value
            })
        })
        .collect::<Vec<_>>();
    json!({
        "status": "verified",
        "source_modules": source_modules,
        "wasm_components": wasm_components,
        "native_packages": native_packages
    })
}

pub(super) fn file_uri(path: &Path) -> String {
    let path = path.to_string_lossy();
    let mut encoded = String::with_capacity(path.len() + 7);
    encoded.push_str("file://");
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(char::from(byte));
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                encoded.push('%');
                encoded.push(char::from(HEX[usize::from(byte >> 4)]));
                encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
            }
        }
    }
    encoded
}

fn file_uri_path(uri: &str) -> Option<PathBuf> {
    let encoded = uri.strip_prefix("file://")?;
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut index = 0;
    let encoded = encoded.as_bytes();
    while index < encoded.len() {
        if encoded[index] == b'%' && index + 2 < encoded.len() {
            let high = hex(encoded[index + 1])?;
            let low = hex(encoded[index + 2])?;
            bytes.push((high << 4) | low);
            index += 3;
        } else {
            bytes.push(encoded[index]);
            index += 1;
        }
    }
    String::from_utf8(bytes).ok().map(PathBuf::from)
}

const fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
