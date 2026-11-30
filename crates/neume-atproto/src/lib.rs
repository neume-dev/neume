//! Editable AT Protocol program records, score previews, and content verification.

pub mod artifacts;
pub mod program;

use std::collections::BTreeSet;

use neume_app::document::{DocumentError, DocumentSession, MAX_SOURCE_BYTES};
use neume_dsl::{Program, Schedule, ScheduledMaterializationSegment, Stmt};
use neume_realize::OutputReference;
use neume_structure::{ExtensionPayload, ExtensionValue};
use panproto_inst::{BoundaryProtocols, validation::validate_wtype};
use panproto_io::json_pathway::{emit_json_bytes, parse_json_bytes};
use panproto_mig::{Migration, compile, lift_wtype};
use panproto_protocols::web_document::atproto;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Record collection for a mutable composition pointer.
pub const COMPOSITION: &str = "org.neumelang.score.composition";
/// Record collection for an immutable revision.
pub const REVISION: &str = "org.neumelang.score.revision";
/// Maximum JSON preview size. Source blobs have their own limit.
pub const MAX_RECORD_BYTES: usize = 256 * 1024;
const SOURCE_MEDIA_TYPE: &str = "text/plain";
const PROGRAM_MEDIA_TYPE: &str = "application/json";
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;
const LEXICONS: [&str; 3] = [
    include_str!("../lexicons/com.atproto.repo.strongRef.json"),
    include_str!("../lexicons/org.neumelang.score.composition.json"),
    include_str!("../lexicons/org.neumelang.score.revision.json"),
];

/// Error preparing or checking a share.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The document owner rejected the source.
    #[error(transparent)]
    Document(#[from] DocumentError),
    /// The preview profile did not accept the input.
    #[error("score share: {0}")]
    Invalid(String),
    /// The musical owner could not compile the selected source.
    #[error("score compilation: {0}")]
    Compile(String),
    /// Panproto could not parse or lift the selected projection.
    #[error("Panproto AT Protocol: {0}")]
    Panproto(String),
    /// Temporary local attachment I/O failed.
    #[error("attachment file: {0}")]
    AttachmentIo(#[from] std::io::Error),
    /// The pinned Lexicon or record could not be encoded as JSON.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// Author-selected publication metadata for one local draft.
pub struct RevisionMetadata<'a> {
    /// DID-based AT URI of the composition this revision belongs to.
    pub composition: &'a str,
    /// The author's existing publication time, as an AT Protocol datetime.
    pub created_at: &'a str,
    /// License identifier chosen by the author for their source.
    pub license: &'a str,
    /// Optional exact parent in this composition's publication history.
    pub parent: Option<&'a Value>,
    /// Optional exact source revision from which this composition was remixed.
    pub remix_of: Option<&'a Value>,
}

/// A complete editable program and its revision metadata.
pub struct ProgramDraft {
    /// The revision record. Its program is inline unless a document is supplied.
    pub record: Value,
    /// The exact JSON blob to upload when the revision uses a program document.
    pub document: Option<Vec<u8>>,
}

/// Build a source-only preview from the current document and standard registry.
///
/// The result names the exact source bytes and contains a bounded projection
/// of the scheduler and any materialized structural owner results. This
/// operation performs no network calls or file or plugin resolution.
pub fn preview(
    document: &DocumentSession,
    metadata: &RevisionMetadata<'_>,
) -> Result<Value, Error> {
    let source = document.source();
    let program = neume_dsl::parse(source).map_err(|error| Error::Compile(error.to_string()))?;
    check_imports(&program.statements)?;
    let app = neume_standard::standard().map_err(|error| Error::Compile(error.to_string()))?;
    let schedule = app
        .schedule(&program)
        .map_err(|error| Error::Compile(error.to_string()))?;
    let registry = app.packages();
    let packages: Vec<_> = registry
        .packages()
        .map(|package| format!("{}@{}", package.id, package.version))
        .collect();
    let mut semantic = semantic_projection(&program, &schedule);
    semantic["registry"] = json!(registry.id().to_string());
    semantic["registryRevision"] = json!(registry.revision());
    semantic["packages"] = json!(packages);

    let mut record = revision_draft(document, metadata);
    record["semantic"] = semantic;
    validate(&record)?;
    Ok(record)
}

/// Prepare the editable syntax of a program for collaboration.
///
/// Imports and resource declarations are recorded as syntax. No imports,
/// packages, plugins, or devices are opened. Attach a checked project bundle
/// separately if the recipient needs the dependencies of the source.
pub fn preview_program(
    document: &DocumentSession,
    metadata: &RevisionMetadata<'_>,
    as_document: bool,
) -> Result<ProgramDraft, Error> {
    let program =
        neume_dsl::parse(document.source()).map_err(|error| Error::Compile(error.to_string()))?;
    let encoded = program::encode_program(&program)?;
    let mut record = revision_draft(document, metadata);
    let document = if as_document {
        let bytes = serde_json::to_vec(&encoded)?;
        if bytes.len() > artifacts::Attachment::ProgramDocument.byte_limit() {
            return Err(invalid(
                "program document exceeds the attachment byte limit",
            ));
        }
        record["programDocument"] = json!({
            "blob": blob(&bytes, PROGRAM_MEDIA_TYPE),
            "sha256": digest_hex(&bytes),
            "license": metadata.license,
        });
        Some(bytes)
    } else {
        record["program"] = encoded;
        None
    };
    validate(&record)?;
    Ok(ProgramDraft { record, document })
}

fn revision_draft(document: &DocumentSession, metadata: &RevisionMetadata<'_>) -> Value {
    let bytes = document.source().as_bytes();
    let mut record = json!({
        "$type": REVISION,
        "composition": metadata.composition,
        "createdAt": metadata.created_at,
        "license": metadata.license,
        "documentRevision": document.revision().get(),
        "sourceSha256": digest_hex(bytes),
        "source": blob(bytes, SOURCE_MEDIA_TYPE),
        "omissions": ["audio", "project-bundle", "project-lock", "render-profile",
                      "automation-values", "structural-graph", "exact-output-pitch", "host-resources"],
    });
    if let Some(parent) = metadata.parent {
        record["parent"] = parent.clone();
    }
    if let Some(remix) = metadata.remix_of {
        record["remixOf"] = remix.clone();
    }
    record
}

fn check_imports(statements: &[Stmt]) -> Result<(), Error> {
    for statement in statements {
        match statement {
            Stmt::ImportDecl { .. } => {
                return Err(Error::Invalid(
                    "the source-only profile requires a self-contained score without imports"
                        .into(),
                ));
            }
            Stmt::ModuleDecl { body, .. } => check_imports(body)?,
            _ => {}
        }
    }
    Ok(())
}

fn semantic_projection(program: &Program, schedule: &Schedule) -> Value {
    let parameters: BTreeSet<_> = program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Stmt::ParamMapping { host, param, .. } => Some(format!("{host}.{param}")),
            _ => None,
        })
        .collect();
    let realizations: Vec<_> = schedule
        .materializations
        .iter()
        .flat_map(|(binding, materialization)| {
            materialization
                .segments()
                .iter()
                .enumerate()
                .map(move |(position, segment)| realization(binding, position, segment))
        })
        .collect();
    let mut projection = json!({
        "transportCycle": {
            "groups": schedule.cycle.groups(), "anchor": schedule.cycle.anchor(),
            "pulseTicks": schedule.cycle.pulse_ticks(),
        },
        "voices": schedule.voices.keys().collect::<Vec<_>>(),
        "parameters": parameters,
        "realizations": realizations,
    });
    if !schedule.scale.is_empty() {
        projection["scale"] = json!(schedule.scale);
    }
    if let Some(tuning) = &schedule.tuning {
        projection["tuning"] = json!(tuning);
    }
    projection
}

fn realization(binding: &str, position: usize, segment: &ScheduledMaterializationSegment) -> Value {
    let plan = segment.plan();
    let result = plan.realization();
    let diagram = result.concrete();
    let scope = diagram.scope();
    let roles: Vec<_> = result
        .assignments()
        .iter()
        .map(|assignment| {
            let mut role = json!({"entity": assignment.entity_id(), "role": assignment.role()});
            if let Some(entity) = diagram.entity(assignment.entity_id()) {
                for (key, value) in entity.payload().iter() {
                    match (key.as_str(), value) {
                        ("role", ExtensionValue::Text(name)) => role["name"] = json!(name),
                        ("density_arc", ExtensionValue::Sequence(items)) => {
                            let names: Vec<_> = items
                                .iter()
                                .filter_map(|item| match item {
                                    ExtensionValue::Text(name) => Some(name.as_str()),
                                    _ => None,
                                })
                                .collect();
                            if names.len() == items.len() {
                                role["densityArc"] = json!(names);
                            }
                        }
                        _ => {}
                    }
                }
            }
            role
        })
        .collect();
    let outputs: Vec<_> = plan
        .provenance()
        .iter()
        .map(|origin| {
            let (kind, index) = match origin.output() {
                OutputReference::Event(index) => ("event", index),
                OutputReference::Control(index) => ("control", index),
            };
            let mut value = json!({
                "kind": kind, "index": index, "entity": origin.concrete_entity(),
                "correspondence": origin.correspondence_id(),
            });
            if kind == "event"
                && let Some(event) = plan.pattern().events().get(index)
            {
                value["startTick"] = json!(event.start_tick());
                value["durationTicks"] = json!(event.duration_ticks());
            }
            value
        })
        .collect();
    let provenance = result.provenance();
    let package = provenance.package();
    let mut projection = json!({
        "binding": binding, "position": position, "plan": plan.id(), "result": result.id(),
        "segmentOffsetTicks": segment.offset_ticks(),
        "diagram": diagram.id(), "context": scope.context_id(), "theory": scope.theory_id(),
        "model": scope.model_id(), "package": format!("{}@{}", package.key(), package.version()),
        "operation": provenance.operation().as_str(), "roles": roles, "outputs": outputs,
    });
    if package.key() == "org.neume.structure.cyclic_interlocking"
        && let Some(entity) = diagram.entities().next()
        && let Some(groups) = counts(entity.payload(), "cycle_groups")
        && let Some(sections) = counts(entity.payload(), "density_section_cycles")
        && let Some(ExtensionValue::Count(anchor)) = field(entity.payload(), "cycle_anchor")
        && let Some(ExtensionValue::Integer(pulse_ticks)) = field(entity.payload(), "pulse_ticks")
    {
        projection["structuralCycle"] = json!({
            "groups": groups, "anchor": anchor, "pulseTicks": pulse_ticks,
        });
        projection["densitySectionCycles"] = json!(sections);
    }
    projection
}

fn field<'a>(payload: &'a ExtensionPayload, name: &str) -> Option<&'a ExtensionValue> {
    payload
        .iter()
        .find_map(|(key, value)| (key.as_str() == name).then_some(value))
}

fn counts(payload: &ExtensionPayload, name: &str) -> Option<Vec<u64>> {
    let ExtensionValue::Sequence(items) = field(payload, name)? else {
        return None;
    };
    items
        .iter()
        .map(|item| match item {
            ExtensionValue::Count(count) => Some(*count),
            _ => None,
        })
        .collect()
}

/// Check a composition or revision against its Panproto record schema and the
/// editable program codec.
pub fn validate(record: &Value) -> Result<(), Error> {
    let record_type = record["$type"]
        .as_str()
        .ok_or_else(|| invalid("missing record type"))?;
    validate_data(record, 0)?;
    if serde_json::to_vec(record)?.len() > MAX_RECORD_BYTES {
        return Err(invalid(
            "record exceeds the preview size limit; put a large editable program in a program document",
        ));
    }
    match record_type {
        COMPOSITION => {
            if record["title"]
                .as_str()
                .is_none_or(|title| title.trim().is_empty())
            {
                return Err(invalid("missing composition title"));
            }
            validate_reference(&record["selected"])?;
        }
        REVISION => {
            if !valid_uri(record["composition"].as_str(), COMPOSITION) {
                return Err(invalid(
                    "composition must be a DID-based composition AT URI",
                ));
            }
            if record["license"]
                .as_str()
                .is_none_or(|license| license.trim().is_empty())
            {
                return Err(invalid("missing source license"));
            }
            if !record["sourceSha256"].as_str().is_some_and(is_sha256) {
                return Err(invalid("missing or invalid source SHA-256"));
            }
            let source = &record["source"];
            if source["$type"] != "blob"
                || source["mimeType"] != SOURCE_MEDIA_TYPE
                || source["size"]
                    .as_u64()
                    .is_none_or(|size| size > MAX_SOURCE_BYTES as u64)
                || !valid_cid(source["ref"]["$link"].as_str(), "bafkrei")
            {
                return Err(invalid("invalid source blob descriptor"));
            }
            artifacts::validate_descriptors(record)?;
            let inline = record.get("program");
            let external = record.get("programDocument");
            if inline.is_some() && external.is_some() {
                return Err(invalid("choose one placement for the editable program"));
            }
            if inline.is_none() && external.is_none() && record.get("semantic").is_none() {
                return Err(invalid("revision is missing a program or semantic preview"));
            }
            if let Some(program) = inline {
                program::decode_program(program)?;
            }
            for key in ["parent", "remixOf"] {
                if let Some(reference) = record.get(key) {
                    validate_reference(reference)?;
                }
            }
        }
        _ => return Err(invalid("unknown Neume record type")),
    }
    let input = migration_lexicons()?;
    let schema = atproto::parse_lexicon_bundle(&input).map_err(panproto_error)?;
    let root = format!("{record_type}:body");
    let projection = project_record(record, record_type, &input)?;
    let instance = parse_json_bytes(&schema, &root, &serde_json::to_vec(&projection)?, "atproto")
        .map_err(panproto_error)?;
    let report = validate_wtype(&instance, &schema, &atproto::protocol());
    if !report.status.is_passed() {
        let details = report.diagnostics.first().map_or_else(
            || format!("validation is {:?}", report.status),
            |diagnostic| format!("{:?}: {}", diagnostic.check.decl, diagnostic.violation),
        );
        return Err(Error::Panproto(details));
    }
    Ok(())
}

/// Check the identity migration of the fields owned by the pinned Lexicons.
/// The exact foreign-field complement remains in the original record.
pub fn check_identity(record: &Value) -> Result<(), Error> {
    validate(record)?;
    let input = migration_lexicons()?;
    let record_type = record["$type"].as_str().expect("validated record type");
    let root = format!("{record_type}:body");
    let projection = project_record(record, record_type, &input)?;
    check_lexicon_identity(&input, &root, &projection)?;
    if let Some(program) = record.get("program") {
        check_program_identity(program)?;
    }
    Ok(())
}

/// Check that Panproto validates and preserves the typed program graph.
pub fn check_program_identity(program: &Value) -> Result<(), Error> {
    check_lexicon_identity(
        &program::program_lexicons()?,
        "org.neumelang.program.defs#program",
        program,
    )
}

fn check_lexicon_identity(documents: &[Value], root: &str, value: &Value) -> Result<(), Error> {
    let schema = atproto::parse_lexicon_bundle(documents).map_err(panproto_error)?;
    let protocol = atproto::protocol();
    let instance = parse_json_bytes(&schema, root, &serde_json::to_vec(value)?, "atproto")
        .map_err(panproto_error)?;
    if !validate_wtype(&instance, &schema, &protocol)
        .status
        .is_passed()
    {
        return Err(invalid(
            "the instance does not validate against the Panproto Lexicon graph",
        ));
    }
    let vertices: Vec<_> = schema.vertices.keys().cloned().collect();
    let edges: Vec<_> = schema.edges.keys().cloned().collect();
    let migration = compile(&schema, &schema, &Migration::identity(&vertices, &edges))
        .map_err(panproto_error)?;
    let protocols = BoundaryProtocols {
        src: &protocol,
        tgt: &protocol,
    };
    let lifted =
        lift_wtype(&migration, &schema, &schema, &instance, protocols).map_err(panproto_error)?;
    let json = emit_json_bytes(&schema, &lifted, "atproto").map_err(panproto_error)?;
    if &serde_json::from_slice::<Value>(&json)? != value {
        return Err(invalid(
            "the checked Panproto identity migration changed the declared Lexicon fields",
        ));
    }
    Ok(())
}

fn lexicon_def<'a>(docs: &'a [Value], id: &str, name: &str) -> Result<&'a Value, Error> {
    docs.iter()
        .find(|doc| doc["id"] == id)
        .and_then(|doc| doc["defs"].get(name))
        .ok_or_else(|| invalid("the pinned Lexicon reference is unresolved"))
}

fn project_record(record: &Value, id: &str, docs: &[Value]) -> Result<Value, Error> {
    let main = lexicon_def(docs, id, "main")?;
    project_known_fields(record, &main["record"], id, docs)
}

fn project_known_fields(
    value: &Value,
    def: &Value,
    lexicon: &str,
    docs: &[Value],
) -> Result<Value, Error> {
    match def["type"].as_str() {
        Some("ref") => {
            let target = def["ref"]
                .as_str()
                .ok_or_else(|| invalid("invalid Lexicon reference"))?;
            let (id, name) = target.split_once('#').unwrap_or((target, "main"));
            let id = if id.is_empty() { lexicon } else { id };
            project_known_fields(value, lexicon_def(docs, id, name)?, id, docs)
        }
        Some("object") => {
            let source = value
                .as_object()
                .ok_or_else(|| invalid("expected record object"))?;
            let properties = def["properties"]
                .as_object()
                .expect("pinned object properties");
            let mut projected = serde_json::Map::new();
            if let Some(tag) = source.get("$type") {
                projected.insert("$type".into(), tag.clone());
            }
            for (key, property) in properties {
                if let Some(value) = source.get(key) {
                    projected.insert(
                        key.clone(),
                        project_known_fields(value, property, lexicon, docs)?,
                    );
                } else if def["required"]
                    .as_array()
                    .is_some_and(|required| required.contains(&json!(key)))
                {
                    return Err(Error::Invalid(format!(
                        "missing required record field `{key}`"
                    )));
                }
            }
            Ok(Value::Object(projected))
        }
        Some("array") => {
            let items = value
                .as_array()
                .ok_or_else(|| invalid("expected record array"))?;
            if def["maxLength"]
                .as_u64()
                .is_some_and(|limit| items.len() as u64 > limit)
            {
                return Err(invalid("a record array exceeds its Lexicon limit"));
            }
            items
                .iter()
                .map(|item| project_known_fields(item, &def["items"], lexicon, docs))
                .collect()
        }
        _ => Ok(value.clone()),
    }
}

/// Check the exact UTF-8 bytes and the syntax of any inline editable program.
/// This function performs no scheduling or runtime activation.
pub fn verify_source(record: &Value, bytes: &[u8]) -> Result<(), Error> {
    validate(record)?;
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(invalid("expected a bounded UTF-8 Neume source"));
    }
    let source =
        std::str::from_utf8(bytes).map_err(|_| invalid("expected a bounded UTF-8 Neume source"))?;
    let expected = blob(bytes, SOURCE_MEDIA_TYPE);
    if record["$type"] != REVISION
        || record["sourceSha256"] != digest_hex(bytes)
        || ["$type", "ref", "mimeType", "size"]
            .iter()
            .any(|field| record["source"][field] != expected[field])
    {
        return Err(invalid("source bytes do not match this revision"));
    }
    if let Some(encoded) = record.get("program") {
        verify_program_structure(source, encoded)?;
    }
    Ok(())
}

/// Verify a downloaded program document, its source, and their agreement.
pub fn verify_program_document(
    record: &Value,
    document: &[u8],
    source: &[u8],
) -> Result<(), Error> {
    verify_source(record, source)?;
    artifacts::verify_attachment(record, artifacts::Attachment::ProgramDocument, document)?;
    let source = std::str::from_utf8(source).map_err(|_| invalid("expected UTF-8 Neume source"))?;
    let program = serde_json::from_slice(document)?;
    verify_program_structure(source, &program)
}

fn verify_program_structure(source: &str, encoded: &Value) -> Result<(), Error> {
    let authored = neume_dsl::parse(source).map_err(|error| Error::Compile(error.to_string()))?;
    let decoded = program::decode_program(encoded)?;
    if program::encode_program(&authored)? != program::encode_program(&decoded)? {
        return Err(invalid(
            "the editable program differs from the exact revision source",
        ));
    }
    Ok(())
}

fn validate_reference(reference: &Value) -> Result<(), Error> {
    if !valid_uri(reference["uri"].as_str(), REVISION)
        || !valid_cid(reference["cid"].as_str(), "bafyrei")
    {
        return Err(invalid(
            "expected a DID-based Neume revision URI and DAG-CBOR CID",
        ));
    }
    Ok(())
}

fn valid_uri(uri: Option<&str>, collection: &str) -> bool {
    let Some(uri) = uri.and_then(|value| value.strip_prefix("at://")) else {
        return false;
    };
    let mut components = uri.split('/');
    let Some(did) = components
        .next()
        .and_then(|value| value.strip_prefix("did:"))
    else {
        return false;
    };
    let Some((method, id)) = did.split_once(':') else {
        return false;
    };
    !method.is_empty()
        && method
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:%-".contains(&byte))
        && components.next() == Some(collection)
        && components.next().is_some_and(|key| {
            key.len() == 13
                && key.bytes().all(|byte| TID_ALPHABET.contains(&byte))
                && key.as_bytes()[0] <= b'j'
        })
        && components.next().is_none()
}

const TID_ALPHABET: &[u8] = b"234567abcdefghijklmnopqrstuvwxyz";
const BASE32_ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

fn valid_cid(cid: Option<&str>, prefix: &str) -> bool {
    cid.is_some_and(|cid| {
        cid.len() == 59
            && cid.starts_with(prefix)
            && (b'a'..=b'h').contains(&cid.as_bytes()[7])
            && cid.as_bytes()[1..]
                .iter()
                .all(|byte| BASE32_ALPHABET.contains(byte))
            && matches!(
                cid.as_bytes().last(),
                Some(b'a' | b'e' | b'i' | b'm' | b'q' | b'u' | b'y' | b'4')
            )
    })
}

fn validate_data(value: &Value, depth: usize) -> Result<(), Error> {
    if depth > 32 {
        return Err(invalid(
            "record nesting exceeds 32 levels; use a separate program document for deep syntax",
        ));
    }
    match value {
        Value::Number(number)
            if !number
                .as_i64()
                .is_some_and(|value| (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&value)) =>
        {
            return Err(invalid(
                "record numbers must be exactly representable integers",
            ));
        }
        Value::Array(items) => {
            for item in items {
                validate_data(item, depth + 1)?;
            }
        }
        Value::Object(fields) => {
            for value in fields.values() {
                validate_data(value, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn migration_lexicons() -> Result<Vec<Value>, Error> {
    let mut docs: Vec<Value> = LEXICONS
        .iter()
        .map(|text| serde_json::from_str(text))
        .collect::<Result<_, _>>()?;
    // The pinned codec parses a Lexicon blob property as an object with
    // undeclared attributes. Its checked wire descriptor is an opaque
    // migration value. The independent Lexicon check sees the actual type.
    docs[2]["defs"]["main"]["record"]["properties"]["source"] = json!({"type": "unknown"});
    // At the revision boundary the program is a single exact migration value.
    // Its compiler codec and the official Lexicon validator check its typed
    // recursive structure against the public program definitions.
    docs[2]["defs"]["main"]["record"]["properties"]["program"] = json!({"type": "unknown"});
    for def in ["checkedBundle", "audioPreview", "programDocument"] {
        docs[2]["defs"][def]["properties"]["blob"] = json!({"type": "unknown"});
    }
    Ok(docs)
}

/// Get the public AT Protocol Lexicon bundle, including the strong reference dependency.
pub fn lexicons() -> Result<Vec<Value>, Error> {
    let mut documents = program::program_lexicons()?;
    for contents in LEXICONS {
        documents.push(serde_json::from_str(contents)?);
    }
    Ok(documents)
}

fn invalid(message: &str) -> Error {
    Error::Invalid(message.into())
}

fn panproto_error(error: impl std::fmt::Display) -> Error {
    Error::Panproto(error.to_string())
}

fn digest_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn is_sha256(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn blob(bytes: &[u8], media_type: &str) -> Value {
    // CIDv1, raw codec, SHA2-256, 32 digest bytes. All four codes fit in one byte.
    let mut cid_bytes = [0_u8; 36];
    cid_bytes[..4].copy_from_slice(&[1, 0x55, 0x12, 32]);
    cid_bytes[4..].copy_from_slice(&Sha256::digest(bytes));
    let mut cid = String::with_capacity(59);
    cid.push('b');
    let mut pending = 0_u16;
    let mut pending_bits = 0;
    for byte in cid_bytes {
        pending = (pending << 8) | u16::from(byte);
        pending_bits += 8;
        while pending_bits >= 5 {
            pending_bits -= 5;
            cid.push(char::from(
                BASE32_ALPHABET[usize::from((pending >> pending_bits) & 31)],
            ));
        }
    }
    cid.push(char::from(
        BASE32_ALPHABET[usize::from((pending << (5 - pending_bits)) & 31)],
    ));
    json!({"$type": "blob", "ref": {"$link": cid}, "mimeType": media_type, "size": bytes.len()})
}

#[cfg(test)]
mod evolution {
    use super::*;

    #[test]
    fn an_optional_addition_lifts_an_existing_revision_and_a_required_one_fails() {
        let mut document = DocumentSession::default();
        document
            .load("voice motif with synth :pluck = \"c4\"\n", None)
            .unwrap();
        let record = preview(&document, &RevisionMetadata {
            composition: "at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/org.neumelang.score.composition/3ltest2222222",
            created_at: "2026-11-29T12:00:00.000Z",
            license: "MIT",
            parent: None,
            remix_of: None,
        }).unwrap();
        let root = format!("{REVISION}:body");
        let docs = migration_lexicons().unwrap();
        let old = atproto::parse_lexicon_bundle(&docs).unwrap();
        let projected = project_record(&record, REVISION, &docs).unwrap();
        let old_instance = parse_json_bytes(
            &old,
            &root,
            &serde_json::to_vec(&projected).unwrap(),
            "atproto",
        )
        .unwrap();
        let mut newer = docs.clone();
        newer[2]["defs"]["main"]["record"]["properties"]["subtitle"] =
            json!({"type": "string", "maxLength": 128});
        let new = atproto::parse_lexicon_bundle(&newer).unwrap();
        let vertex_ids: Vec<_> = old.vertices.keys().cloned().collect();
        let edges: Vec<_> = old.edges.keys().cloned().collect();
        let migration = Migration::identity(&vertex_ids, &edges);
        let compiled = compile(&old, &new, &migration).unwrap();
        let protocol = atproto::protocol();
        let protocols = BoundaryProtocols {
            src: &protocol,
            tgt: &protocol,
        };
        let lifted = lift_wtype(&compiled, &old, &new, &old_instance, protocols).unwrap();
        let body = emit_json_bytes(&new, &lifted, "atproto").unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), record);

        newer[2]["defs"]["main"]["record"]["required"]
            .as_array_mut()
            .unwrap()
            .push(json!("subtitle"));
        let breaking = atproto::parse_lexicon_bundle(&newer).unwrap();
        let compiled = compile(&old, &breaking, &migration).unwrap();
        assert!(lift_wtype(&compiled, &old, &breaking, &old_instance, protocols).is_err());
    }
}
