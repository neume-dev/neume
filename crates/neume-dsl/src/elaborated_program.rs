//! Persistent canonical carrier for package-resolved Neume programs.
//!
//! This module serializes the typed core that exists after package resolution
//! and before realization or scheduling. The wire format contains no source
//! text and no opaque source AST. Source ranges are retained only as
//! provenance edges to stable core identities.

use std::collections::BTreeSet;

use neume_package::PackageId;
use panproto_schema::{EdgeRule, Protocol, Schema, SchemaBuilder, SchemaError};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::elaborate::{CoreExpr, CoreForm, ExpandedProgram, QualifiedComponent, stable_core_id};

const FORMAT_VERSION: u32 = 1;

/// Native codec for the canonical package-resolved program carrier.
#[derive(Clone, Copy, Debug, Default)]
pub struct ElaboratedProgramCodec;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Envelope {
    format_version: u32,
    carrier_id: String,
    program: ExpandedProgram,
}

/// Invalid elaborated-program wire or identity graph.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ElaboratedProgramCodecError {
    /// JSON syntax or shape is invalid.
    #[error("invalid elaborated-program wire: {0}")]
    InvalidWire(String),
    /// The wire revision is not supported.
    #[error("unsupported elaborated-program format revision {0}")]
    UnsupportedVersion(u32),
    /// A package identity is not a valid namespaced package ID.
    #[error("invalid package identity `{0}`")]
    InvalidPackage(String),
    /// Two definitions use the same local name.
    #[error("duplicate elaborated definition `{0}`")]
    DuplicateDefinition(String),
    /// Two package imports use the same local alias.
    #[error("duplicate package alias `{0}`")]
    DuplicatePackageAlias(String),
    /// A source span has its endpoints reversed.
    #[error("invalid source span {start}..{end}")]
    InvalidSpan {
        /// Inclusive byte start.
        start: u32,
        /// Exclusive byte end.
        end: u32,
    },
    /// A stored core ID does not match canonical typed content.
    #[error("core identity mismatch: stored `{stored}`, expected `{expected}`")]
    CoreIdentityMismatch {
        /// ID found in the wire.
        stored: String,
        /// ID derived from canonical typed content.
        expected: String,
    },
    /// The carrier identity does not match the complete typed graph.
    #[error("carrier identity mismatch: stored `{stored}`, expected `{expected}`")]
    CarrierIdentityMismatch {
        /// ID found in the wire.
        stored: String,
        /// ID derived from the complete typed graph.
        expected: String,
    },
    /// A source identity points outside the decoded core graph.
    #[error("source identity points to absent core `{0}`")]
    DanglingSourceIdentity(String),
}

impl ElaboratedProgramCodec {
    /// Encode a validated elaborated program into deterministic native bytes.
    ///
    /// # Errors
    ///
    /// Returns an identity error if the in-memory carrier was constructed
    /// outside the compiler and violates core identity or source-map
    /// invariants.
    pub fn encode(program: &ExpandedProgram) -> Result<Vec<u8>, ElaboratedProgramCodecError> {
        validate_program(program)?;
        let carrier_id = carrier_id(program)?;
        serde_json::to_vec(&Envelope {
            format_version: FORMAT_VERSION,
            carrier_id,
            program: program.clone(),
        })
        .map_err(|error| ElaboratedProgramCodecError::InvalidWire(error.to_string()))
    }

    /// Decode and verify one complete elaborated program without parsing or
    /// retaining source text.
    ///
    /// # Errors
    ///
    /// Rejects unknown revisions, malformed values, invalid package IDs,
    /// altered core IDs, duplicate definitions, invalid spans, and dangling
    /// source identities.
    pub fn decode(bytes: &[u8]) -> Result<ExpandedProgram, ElaboratedProgramCodecError> {
        let envelope = serde_json::from_slice::<Envelope>(bytes)
            .map_err(|error| ElaboratedProgramCodecError::InvalidWire(error.to_string()))?;
        if envelope.format_version != FORMAT_VERSION {
            return Err(ElaboratedProgramCodecError::UnsupportedVersion(
                envelope.format_version,
            ));
        }
        let expected_carrier_id = carrier_id(&envelope.program)?;
        if envelope.carrier_id != expected_carrier_id {
            return Err(ElaboratedProgramCodecError::CarrierIdentityMismatch {
                stored: envelope.carrier_id,
                expected: expected_carrier_id,
            });
        }
        validate_program(&envelope.program)?;
        Ok(envelope.program)
    }
}

fn carrier_id(program: &ExpandedProgram) -> Result<String, ElaboratedProgramCodecError> {
    let canonical = serde_json::to_vec(program)
        .map_err(|error| ElaboratedProgramCodecError::InvalidWire(error.to_string()))?;
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in canonical {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Ok(format!("elaborated:{hash:016x}"))
}

/// Strict Panproto schema for the package-resolved program graph.
///
/// The schema enumerates every top-level carrier and its structural
/// relationships. Recursive expression content is represented by the
/// `expression` vertex and the protocol's explicit recursion capability.
///
/// # Errors
///
/// Returns a Panproto schema validation error if the checked declaration is
/// internally inconsistent.
pub fn elaborated_program_schema() -> Result<Schema, SchemaError> {
    let kinds = vec![
        "record".to_owned(),
        "sequence".to_owned(),
        "sum".to_owned(),
        "scalar".to_owned(),
    ];
    let protocol = Protocol {
        name: "neume_elaborated_program_v1".to_owned(),
        schema_theory: "ThNeumeElaboratedProgram".to_owned(),
        instance_theory: "ThNeumeElaboratedProgramInstance".to_owned(),
        edge_rules: vec![
            EdgeRule {
                edge_kind: "field".to_owned(),
                src_kinds: vec!["record".to_owned(), "sum".to_owned()],
                tgt_kinds: kinds.clone(),
            },
            EdgeRule {
                edge_kind: "contains".to_owned(),
                src_kinds: vec!["sequence".to_owned()],
                tgt_kinds: kinds,
            },
        ],
        obj_kinds: vec!["record".to_owned(), "sequence".to_owned(), "sum".to_owned()],
        has_order: true,
        has_coproducts: true,
        has_recursion: true,
        nominal_identity: true,
        ..Protocol::default()
    };

    SchemaBuilder::new(&protocol)
        .entry("elaborated_program")
        .vertex("elaborated_program", "record", None)?
        .vertex("package_imports", "sequence", None)?
        .vertex("package_import", "record", None)?
        .vertex("definitions", "sequence", None)?
        .vertex("definition", "record", None)?
        .vertex("expression", "record", None)?
        .vertex("core_id", "scalar", None)?
        .vertex("source_span", "record", None)?
        .vertex("dsl_type", "sum", None)?
        .vertex("effects", "sequence", None)?
        .vertex("effect", "sum", None)?
        .vertex("core_form", "sum", None)?
        .vertex("package_value", "sum", None)?
        .vertex("qualified_component", "record", None)?
        .vertex("source_identities", "sequence", None)?
        .vertex("source_identity", "record", None)?
        .vertex("lints", "sequence", None)?
        .vertex("lint", "record", None)?
        .vertex("text", "scalar", None)?
        .vertex("integer", "scalar", None)?
        .vertex("boolean", "scalar", None)?
        .edge(
            "elaborated_program",
            "package_imports",
            "field",
            Some("packages"),
        )?
        .edge(
            "package_imports",
            "package_import",
            "contains",
            Some("package"),
        )?
        .edge("package_import", "text", "field", Some("package_id"))?
        .edge("package_import", "integer", "field", Some("version"))?
        .edge("package_import", "text", "field", Some("alias"))?
        .edge(
            "elaborated_program",
            "definitions",
            "field",
            Some("definitions"),
        )?
        .edge("definitions", "definition", "contains", Some("definition"))?
        .edge("definition", "text", "field", Some("name"))?
        .edge("definition", "expression", "field", Some("expression"))?
        .edge("expression", "core_id", "field", Some("id"))?
        .edge("expression", "source_span", "field", Some("source"))?
        .edge("expression", "dsl_type", "field", Some("inferred_type"))?
        .edge("expression", "effects", "field", Some("effects"))?
        .edge("effects", "effect", "contains", Some("effect"))?
        .edge("expression", "core_form", "field", Some("form"))?
        .edge(
            "expression",
            "package_value",
            "field",
            Some("compile_time_value"),
        )?
        .edge(
            "core_form",
            "qualified_component",
            "field",
            Some("component"),
        )?
        .edge(
            "core_form",
            "expression",
            "field",
            Some("recursive_expression"),
        )?
        .edge("source_span", "integer", "field", Some("start"))?
        .edge("source_span", "integer", "field", Some("end"))?
        .edge(
            "elaborated_program",
            "source_identities",
            "field",
            Some("identities"),
        )?
        .edge(
            "source_identities",
            "source_identity",
            "contains",
            Some("identity"),
        )?
        .edge("source_identity", "source_span", "field", Some("source"))?
        .edge("source_identity", "core_id", "field", Some("core_id"))?
        .edge("elaborated_program", "lints", "field", Some("lints"))?
        .edge("lints", "lint", "contains", Some("lint"))?
        .edge("lint", "text", "field", Some("code"))?
        .edge("lint", "source_span", "field", Some("source"))?
        .edge("lint", "text", "field", Some("message"))?
        .edge("lint", "qualified_component", "field", Some("abstraction"))?
        .build()
}

fn validate_program(program: &ExpandedProgram) -> Result<(), ElaboratedProgramCodecError> {
    let mut aliases = BTreeSet::new();
    for (package, _, alias) in &program.packages {
        PackageId::new(package.clone())
            .map_err(|_| ElaboratedProgramCodecError::InvalidPackage(package.clone()))?;
        if !aliases.insert(alias) {
            return Err(ElaboratedProgramCodecError::DuplicatePackageAlias(
                alias.clone(),
            ));
        }
    }

    let mut definitions = BTreeSet::new();
    let mut core_ids = BTreeSet::new();
    for (name, expression) in &program.definitions {
        if !definitions.insert(name) {
            return Err(ElaboratedProgramCodecError::DuplicateDefinition(
                name.clone(),
            ));
        }
        validate_expression(expression, &mut core_ids)?;
    }

    for identity in &program.identities {
        validate_span(identity.source.start, identity.source.end)?;
        if !core_ids.contains(identity.core_id.as_str()) {
            return Err(ElaboratedProgramCodecError::DanglingSourceIdentity(
                identity.core_id.clone(),
            ));
        }
    }
    for lint in &program.lints {
        validate_span(lint.span.start, lint.span.end)?;
        validate_component(&lint.abstraction)?;
    }
    Ok(())
}

fn validate_expression(
    expression: &CoreExpr,
    ids: &mut BTreeSet<String>,
) -> Result<(), ElaboratedProgramCodecError> {
    validate_span(expression.span.start, expression.span.end)?;
    let expected = stable_core_id(&expression.canonical());
    if expression.id != expected {
        return Err(ElaboratedProgramCodecError::CoreIdentityMismatch {
            stored: expression.id.clone(),
            expected,
        });
    }
    ids.insert(expression.id.clone());

    match &expression.form {
        CoreForm::Literal(_) | CoreForm::Reference(_) => {}
        CoreForm::Component {
            identity,
            arguments,
            parameters,
        } => {
            validate_component(identity)?;
            for child in arguments.iter().chain(parameters.values()) {
                validate_expression(child, ids)?;
            }
        }
        CoreForm::List(items) => {
            for child in items {
                validate_expression(child, ids)?;
            }
        }
        CoreForm::Record(fields) => {
            for child in fields.values() {
                validate_expression(child, ids)?;
            }
        }
        CoreForm::Apply { value, transform } => {
            validate_expression(value, ids)?;
            validate_expression(transform, ids)?;
        }
        CoreForm::Sequential { first, second } => {
            validate_expression(first, ids)?;
            validate_expression(second, ids)?;
        }
        CoreForm::Parallel { left, right } => {
            validate_expression(left, ids)?;
            validate_expression(right, ids)?;
        }
        CoreForm::Focus { transform, .. } => validate_expression(transform, ids)?,
        CoreForm::Context { value, .. } => validate_expression(value, ids)?,
        CoreForm::Realize {
            value,
            realizer,
            policy,
            constraints,
            ..
        } => {
            validate_expression(value, ids)?;
            validate_expression(realizer, ids)?;
            if let Some(policy) = policy {
                validate_expression(policy, ids)?;
            }
            for constraint in constraints {
                validate_expression(constraint, ids)?;
            }
        }
        CoreForm::Function { body, .. } => validate_expression(body, ids)?,
        CoreForm::Call { arguments, .. } => {
            for child in arguments {
                validate_expression(child, ids)?;
            }
        }
    }
    Ok(())
}

fn validate_component(component: &QualifiedComponent) -> Result<(), ElaboratedProgramCodecError> {
    PackageId::new(component.package.clone())
        .map(|_| ())
        .map_err(|_| ElaboratedProgramCodecError::InvalidPackage(component.package.clone()))
}

fn validate_span(start: u32, end: u32) -> Result<(), ElaboratedProgramCodecError> {
    if end < start {
        return Err(ElaboratedProgramCodecError::InvalidSpan { start, end });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use neume_package::{ComponentKind, PackageValue, PackageVersion, StableKey};

    use super::*;
    use crate::Span;
    use crate::elaborate::{CompileLint, DslType, EffectClass, SourceCoreIdentity};

    fn assign_id(mut expression: CoreExpr) -> CoreExpr {
        expression.id = stable_core_id(&expression.canonical());
        expression
    }

    fn fixture() -> ExpandedProgram {
        let literal = assign_id(CoreExpr {
            id: String::new(),
            span: Span::new(21, 22),
            ty: DslType::Integer,
            effects: BTreeSet::from([EffectClass::Pure]),
            form: CoreForm::Literal(PackageValue::Integer(7)),
            value: Some(PackageValue::Integer(7)),
        });
        let component = QualifiedComponent {
            package: "org.neume.codec_test".to_owned(),
            version: PackageVersion::new(2, 3, 4),
            component: "mode".to_owned(),
            theories: vec!["modal.theory@2.3.4".to_owned()],
            models: vec!["modal.model@2.3.4".to_owned()],
            kind: ComponentKind::Constructor,
            summary: "typed codec fixture".to_owned(),
        };
        let component_expression = assign_id(CoreExpr {
            id: String::new(),
            span: Span::new(10, 23),
            ty: DslType::Domain {
                package: component.package.clone(),
                sort: "framework".to_owned(),
            },
            effects: BTreeSet::from([EffectClass::Pure]),
            form: CoreForm::Component {
                identity: component.clone(),
                arguments: vec![literal.clone()],
                parameters: BTreeMap::new(),
            },
            value: Some(PackageValue::Variant {
                tag: StableKey::new("framework").unwrap(),
                value: Box::new(PackageValue::Record(BTreeMap::from([(
                    StableKey::new("degree").unwrap(),
                    PackageValue::Integer(7),
                )]))),
            }),
        });
        let expression = assign_id(CoreExpr {
            id: String::new(),
            span: Span::new(10, 23),
            ty: component_expression.ty.clone(),
            effects: component_expression.effects.clone(),
            form: CoreForm::Context {
                theory: Some("modal.theory@2.3.4".to_owned()),
                model: Some("modal.model@2.3.4".to_owned()),
                value: Box::new(component_expression.clone()),
            },
            value: component_expression.value.clone(),
        });

        ExpandedProgram {
            packages: vec![(
                component.package.clone(),
                component.version,
                "modal".to_owned(),
            )],
            definitions: vec![("framework".to_owned(), expression.clone())],
            identities: vec![
                SourceCoreIdentity {
                    source: literal.span,
                    core_id: literal.id,
                },
                SourceCoreIdentity {
                    source: expression.span,
                    core_id: expression.id,
                },
            ],
            lints: vec![CompileLint {
                code: "prefer-package-component".to_owned(),
                span: Span::new(10, 23),
                message: "use the typed package component".to_owned(),
                abstraction: component,
            }],
        }
    }

    #[test]
    fn schema_is_strict_recursive_ordered_and_nominal() {
        let schema = elaborated_program_schema().unwrap();
        assert_eq!(schema.protocol, "neume_elaborated_program_v1");
        assert_eq!(
            panproto_schema::primary_entry(&schema).map(ToString::to_string),
            Some("elaborated_program".to_owned())
        );
        for vertex in [
            "elaborated_program",
            "package_import",
            "definition",
            "expression",
            "dsl_type",
            "core_form",
            "package_value",
            "qualified_component",
            "source_identity",
            "lint",
        ] {
            assert!(schema.vertices.contains_key(vertex), "{vertex}");
        }
        assert!(schema.edges.keys().any(|edge| {
            edge.src.as_ref() == "core_form"
                && edge.tgt.as_ref() == "expression"
                && edge
                    .name
                    .as_ref()
                    .is_some_and(|name| name.as_ref() == "recursive_expression")
        }));
    }

    #[test]
    fn complete_elaborated_program_round_trips_without_source_text() {
        let program = fixture();
        let encoded = ElaboratedProgramCodec::encode(&program).unwrap();
        assert_eq!(
            encoded,
            ElaboratedProgramCodec::encode(&program).unwrap(),
            "canonical carrier bytes must be deterministic"
        );
        let text = std::str::from_utf8(&encoded).unwrap();
        assert!(!text.contains("source_text"));
        assert!(!text.contains("opaque_ast"));

        let decoded = ElaboratedProgramCodec::decode(&encoded).unwrap();
        assert_eq!(decoded, program);
        assert_eq!(decoded.identities[0].source.start, 21);
        assert_eq!(decoded.identities[0].source.end, 22);
        let (_, expression) = &decoded.definitions[0];
        let CoreForm::Context {
            theory,
            model,
            value,
        } = &expression.form
        else {
            panic!("context survives")
        };
        assert_eq!(theory.as_deref(), Some("modal.theory@2.3.4"));
        assert_eq!(model.as_deref(), Some("modal.model@2.3.4"));
        let CoreForm::Component { identity, .. } = &value.form else {
            panic!("qualified component survives")
        };
        assert_eq!(identity.package, "org.neume.codec_test");
        assert_eq!(identity.version, PackageVersion::new(2, 3, 4));
    }

    #[test]
    fn altered_identity_and_dangling_source_map_are_rejected() {
        let program = fixture();
        let mut altered_core = program.clone();
        altered_core.definitions[0].1.id = "core:0000000000000000".to_owned();
        assert!(matches!(
            ElaboratedProgramCodec::encode(&altered_core),
            Err(ElaboratedProgramCodecError::CoreIdentityMismatch { .. })
        ));

        let encoded = ElaboratedProgramCodec::encode(&program).unwrap();
        let mut wire: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        wire["program"]["definitions"][0][1]["id"] =
            serde_json::Value::String("core:0000000000000000".to_owned());
        let altered = serde_json::to_vec(&wire).unwrap();
        assert!(matches!(
            ElaboratedProgramCodec::decode(&altered),
            Err(ElaboratedProgramCodecError::CarrierIdentityMismatch { .. })
        ));

        let mut altered_sort: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(
            altered_sort["program"]["definitions"][0][1]["ty"]["kind"],
            "domain"
        );
        altered_sort["program"]["definitions"][0][1]["ty"] = serde_json::json!({"kind": "bool"});
        let error = ElaboratedProgramCodec::decode(&serde_json::to_vec(&altered_sort).unwrap())
            .unwrap_err();
        assert!(
            matches!(
                error,
                ElaboratedProgramCodecError::CarrierIdentityMismatch { .. }
            ),
            "{error:?}"
        );

        let mut dangling = program;
        dangling.identities[0].core_id = "core:ffffffffffffffff".to_owned();
        assert!(matches!(
            ElaboratedProgramCodec::encode(&dangling),
            Err(ElaboratedProgramCodecError::DanglingSourceIdentity(_))
        ));
    }
}
