//! A deliberately downstream package with no privileged registry access.

#![allow(unreachable_pub)]

use std::collections::BTreeMap;

use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentRequest,
    Consultation, CorrectionPolicy, Documentation, MaintainerResponsibility, ModelingLimit,
    ObjectSort, PackageContract, PackageDefinition, PackageId, PackageReview, PackageValue,
    PackageVersion, Provenance, SourceReference, StableKey, TerminologyNote, Vocabulary,
};

const SORT: &str = "fixture.echo.call";
const CONSTRUCTOR: &str = "fixture.echo.construct";
const NOTATION: &str = "fixture.echo.notation";
const TRANSFORM: &str = "fixture.echo.reverse";
const REALIZER: &str = "fixture.echo.realize";
const DIAGNOSTIC: &str = "fixture.echo.diagnose";

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("fixture keys are valid")
}

fn component(key_text: &str, kind: ComponentKind, summary: &str) -> ComponentContract {
    ComponentContract::new(
        key(key_text),
        kind,
        summary,
        "Fixture phrases represented by the external tradition's declared sort.",
        "Supply a phrase value satisfying the fixture tradition's documented rules.",
    )
    .with_input_sort(key(SORT))
    .with_output_sort(key(SORT))
}

/// Build a novel object sort, notation, transform, realizer, and diagnostic
/// exclusively through `neume-package` public APIs.
#[must_use]
pub fn definition() -> PackageDefinition {
    let mut contract = PackageContract::new(
        PackageId::new("org.example.echo").expect("fixture package id is valid"),
        PackageVersion::new(1, 0, 0),
        "Call-and-response echo phrases used to prove downstream openness.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: vec![ObjectSort {
            key: key(SORT),
            description: "A text call split into whitespace-delimited response cells.".to_owned(),
        }],
    };
    contract.constructors.push(component(
        CONSTRUCTOR,
        ComponentKind::Constructor,
        "Construct an echo call from notation text.",
    ));
    contract.notation.push(component(
        NOTATION,
        ComponentKind::Notation,
        "Parse or print a whitespace-delimited echo call.",
    ));
    contract.typed_transforms.push(
        component(
            TRANSFORM,
            ComponentKind::TypedTransform,
            "Reverse the response-cell order while preserving the echo-call sort.",
        )
        .providing(vec![key("fixture.echo.capability.reversal")]),
    );
    contract.realizers.push(
        component(
            REALIZER,
            ComponentKind::Realizer,
            "Realize one response event per cell.",
        )
        .requiring(vec![key("fixture.echo.capability.reversal")]),
    );
    contract.diagnostics.push(component(
        DIAGNOSTIC,
        ComponentKind::Diagnostic,
        "Report an empty echo call in a stable structured form.",
    ));
    contract.provenance = Provenance {
        authors: vec!["Downstream Fixture".to_owned()],
        attribution: vec!["Abstract call-and-response test vocabulary".to_owned()],
        sources: vec![SourceReference {
            key: key("fixture.echo.source"),
            citation: "Synthetic fixture; no cultural model is claimed.".to_owned(),
            locator: None,
        }],
    };
    contract.documentation = Documentation {
        overview: "The fixture exercises every open registration path used here.".to_owned(),
        tutorials: vec!["tests/downstream_package.rs".to_owned()],
        reference: vec!["src/package.rs".to_owned()],
    };
    contract.modeling_limits.push(ModelingLimit {
        key: key("fixture.echo.limit.synthetic"),
        description: "This is an API fixture, not an ethnographic representation.".to_owned(),
    });
    contract.review = Some(PackageReview {
        model_scope: "A finite synthetic call-and-response carrier used only to exercise public package APIs."
            .to_owned(),
        terminology: vec![TerminologyNote {
            term: "echo call".to_owned(),
            usage: "A package-local list of synthetic text cells with no cultural or ethnographic claim."
                .to_owned(),
        }],
        consultation: Consultation::NotRecorded {
            rationale: "The fixture is synthetic and represents no living musical tradition."
                .to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: vec![
            "crates/neume-package/tests/downstream_package.rs".to_owned(),
            "crates/neume-package/tests/fixtures/external-tradition/src/package.rs".to_owned(),
            "crates/neume-package/tests/fixtures/external-tradition/src/lib.rs".to_owned(),
        ],
        maintainers: vec![MaintainerResponsibility {
            maintainer: "Neume maintainers".to_owned(),
            responsibility:
                "Keep the scaffold synthetic, executable, and limited to public extension APIs."
                    .to_owned(),
        }],
        correction_policy: CorrectionPolicy {
            route: "SUPPORT.md#where-to-ask".to_owned(),
            correction:
                "Update the contract, review metadata, documentation, and executable witnesses together."
                    .to_owned(),
            removal:
                "Remove the fixture if it no longer proves downstream openness without privileged access."
                    .to_owned(),
        },
    });

    PackageDefinition::new(contract)
        .with_component(Constructor)
        .with_component(Notation)
        .with_component(Reverse)
        .with_component(Realizer)
        .with_component(Diagnostic)
}

struct Constructor;

impl ComponentImplementation for Constructor {
    fn key(&self) -> StableKey {
        key(CONSTRUCTOR)
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        match &request.input {
            PackageValue::Text(text) => Ok(cells(text)),
            _ => Err(type_error("constructor expects text")),
        }
    }
}

struct Notation;

impl ComponentImplementation for Notation {
    fn key(&self) -> StableKey {
        key(NOTATION)
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        match &request.input {
            PackageValue::Text(text) => Ok(cells(text)),
            PackageValue::List(values) => values
                .iter()
                .map(|value| match value {
                    PackageValue::Text(text) => Ok(text.as_str()),
                    _ => Err(type_error("notation list contains a non-text cell")),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|values| PackageValue::Text(values.join(" "))),
            _ => Err(type_error("notation expects text or a text-cell list")),
        }
    }
}

struct Reverse;

impl ComponentImplementation for Reverse {
    fn key(&self) -> StableKey {
        key(TRANSFORM)
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        match &request.input {
            PackageValue::List(values) => {
                let mut reversed = values.clone();
                reversed.reverse();
                Ok(PackageValue::List(reversed))
            }
            _ => Err(type_error("reverse expects an echo-call list")),
        }
    }
}

struct Realizer;

impl ComponentImplementation for Realizer {
    fn key(&self) -> StableKey {
        key(REALIZER)
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let PackageValue::List(values) = &request.input else {
            return Err(type_error("realizer expects an echo-call list"));
        };
        let events = values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let mut event = BTreeMap::new();
                let onset = i64::try_from(index)
                    .map_err(|_| type_error("echo call exceeds the realization index range"))?;
                event.insert(key("onset"), PackageValue::Integer(onset));
                event.insert(key("duration"), PackageValue::Integer(1));
                event.insert(key("payload"), value.clone());
                Ok(PackageValue::Record(event))
            })
            .collect::<Result<Vec<_>, ComponentError>>()?;
        Ok(PackageValue::List(events))
    }
}

struct Diagnostic;

impl ComponentImplementation for Diagnostic {
    fn key(&self) -> StableKey {
        key(DIAGNOSTIC)
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        match &request.input {
            PackageValue::List(values) if values.is_empty() => {
                let mut diagnostic = BTreeMap::new();
                diagnostic.insert(
                    key("code"),
                    PackageValue::Text("fixture.echo.empty".to_owned()),
                );
                diagnostic.insert(
                    key("message"),
                    PackageValue::Text("an echo call needs at least one response cell".to_owned()),
                );
                Ok(PackageValue::Record(diagnostic))
            }
            PackageValue::List(_) => Ok(PackageValue::Unit),
            _ => Err(type_error("diagnostic expects an echo-call list")),
        }
    }
}

fn cells(text: &str) -> PackageValue {
    PackageValue::List(
        text.split_whitespace()
            .map(|cell| PackageValue::Text(cell.to_owned()))
            .collect(),
    )
}

fn type_error(detail: &str) -> ComponentError {
    ComponentError::new(key("fixture.echo.error.type"), detail)
}
