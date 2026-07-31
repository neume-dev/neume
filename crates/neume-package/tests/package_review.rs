#![allow(missing_docs)]

use neume_package::{
    Consultation, CorrectionPolicy, MaintainerResponsibility, ModelingLimit, PackageContract,
    PackageDefinition, PackageId, PackageRegistry, PackageRegistryError, PackageReview,
    PackageReviewError, PackageVersion, Provenance, RegistryId, SourceReference, StableKey,
    TerminologyNote,
};

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("fixture key is valid")
}

fn reviewed_contract(id: &str, reverse: bool) -> PackageContract {
    let mut contract = PackageContract::new(
        PackageId::new(id).expect("fixture package id is valid"),
        PackageVersion::new(1, 0, 0),
        "A bounded fixture model.",
    );
    contract.provenance = Provenance {
        authors: if reverse {
            vec!["Reviewer B".to_owned(), "Reviewer A".to_owned()]
        } else {
            vec!["Reviewer A".to_owned(), "Reviewer B".to_owned()]
        },
        attribution: vec![
            "A test-only model that makes no claim beyond its executable fixture.".to_owned(),
        ],
        sources: if reverse {
            vec![source("fixture.source.b"), source("fixture.source.a")]
        } else {
            vec![source("fixture.source.a"), source("fixture.source.b")]
        },
    };
    contract.modeling_limits = if reverse {
        vec![limit("fixture.limit.b"), limit("fixture.limit.a")]
    } else {
        vec![limit("fixture.limit.a"), limit("fixture.limit.b")]
    };
    contract.review = Some(PackageReview {
        model_scope: "Only the finite test carrier and its identity operation.".to_owned(),
        terminology: if reverse {
            vec![term("carrier-b"), term("carrier-a")]
        } else {
            vec![term("carrier-a"), term("carrier-b")]
        },
        consultation: Consultation::NotRecorded {
            rationale: "This synthetic fixture represents no living tradition or consultation."
                .to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: if reverse {
            vec!["tests/b.rs".to_owned(), "tests/a.rs".to_owned()]
        } else {
            vec!["tests/a.rs".to_owned(), "tests/b.rs".to_owned()]
        },
        maintainers: if reverse {
            vec![maintainer("Reviewer B"), maintainer("Reviewer A")]
        } else {
            vec![maintainer("Reviewer A"), maintainer("Reviewer B")]
        },
        correction_policy: correction_policy(),
    });
    contract
}

fn source(name: &str) -> SourceReference {
    SourceReference {
        key: key(name),
        citation: format!("Citation for {name}."),
        locator: Some(format!("tests/{name}")),
    }
}

fn limit(name: &str) -> ModelingLimit {
    ModelingLimit {
        key: key(name),
        description: format!("Explicit bound for {name}."),
    }
}

fn term(name: &str) -> TerminologyNote {
    TerminologyNote {
        term: name.to_owned(),
        usage: format!("Package-local fixture term {name}."),
    }
}

fn maintainer(name: &str) -> MaintainerResponsibility {
    MaintainerResponsibility {
        maintainer: name.to_owned(),
        responsibility: "Keep this fixture scoped and remove it if its evidence fails.".to_owned(),
    }
}

fn correction_policy() -> CorrectionPolicy {
    CorrectionPolicy {
        route: "SUPPORT.md#where-to-ask".to_owned(),
        correction: "Review evidence and correct the contract and witnesses together.".to_owned(),
        removal: "Remove the fixture when its evidence cannot support the model.".to_owned(),
    }
}

#[test]
fn complete_review_reuses_contract_provenance_and_limits() {
    let contract = reviewed_contract("org.example.reviewed", false);
    let record = contract.review_record().expect("review is complete");
    assert_eq!(record.package, contract.id);
    assert_eq!(record.version, contract.version);
    assert_eq!(record.provenance.sources, contract.provenance.sources);
    assert_eq!(record.modeling_limits, contract.modeling_limits);
}

#[test]
fn review_projection_is_deterministic_and_registry_wide() {
    let mut registry = PackageRegistry::new(RegistryId::new("test.reviews").unwrap());
    registry
        .register(PackageDefinition::new(reviewed_contract(
            "org.example.zeta",
            false,
        )))
        .unwrap();
    registry
        .register(PackageDefinition::new(reviewed_contract(
            "org.example.alpha",
            true,
        )))
        .unwrap();

    let records = registry.snapshot().review_records().unwrap();
    assert_eq!(
        records
            .iter()
            .map(|record| record.package.as_str())
            .collect::<Vec<_>>(),
        ["org.example.alpha", "org.example.zeta"]
    );
    assert_eq!(records[0].fixtures, ["tests/a.rs", "tests/b.rs"]);
    assert_eq!(
        records[0]
            .provenance
            .sources
            .iter()
            .map(|source| source.key.as_str())
            .collect::<Vec<_>>(),
        ["fixture.source.a", "fixture.source.b"]
    );
}

#[test]
fn missing_review_is_never_silently_omitted_from_exhaustive_projection() {
    let contract = PackageContract::new(
        PackageId::new("org.example.unreviewed").unwrap(),
        PackageVersion::new(1, 0, 0),
        "Unreviewed fixture.",
    );
    let mut registry = PackageRegistry::new(RegistryId::new("test.unreviewed").unwrap());
    registry
        .register(PackageDefinition::new(contract))
        .expect("generic package registration remains open");
    assert!(matches!(
        registry.snapshot().review_records(),
        Err(PackageReviewError::MissingReview { .. })
    ));
}

#[test]
fn incomplete_declared_review_is_rejected_before_registry_mutation() {
    let mut contract = reviewed_contract("org.example.incomplete", false);
    contract.review.as_mut().unwrap().fixtures.clear();
    let mut registry = PackageRegistry::new(RegistryId::new("test.incomplete").unwrap());
    let error = registry
        .register(PackageDefinition::new(contract))
        .expect_err("incomplete declared review must fail");
    assert!(matches!(
        error,
        PackageRegistryError::InvalidPackageReview {
            source: PackageReviewError::MissingField {
                field: "review fixtures",
                ..
            },
            ..
        }
    ));
    assert_eq!(registry.snapshot().revision(), 0);
    assert_eq!(registry.snapshot().packages().len(), 0);
}

#[test]
fn unreviewed_consultation_and_duplicate_terms_fail_lawfully() {
    let mut contract = reviewed_contract("org.example.consultation", false);
    contract.review.as_mut().unwrap().consultation = Consultation::Unreviewed;
    assert!(matches!(
        contract.review_record(),
        Err(PackageReviewError::UnreviewedConsultation { .. })
    ));

    let review = contract.review.as_mut().unwrap();
    review.consultation = Consultation::NotRecorded {
        rationale: "No consultation is represented by this synthetic fixture.".to_owned(),
    };
    review.terminology.push(review.terminology[0].clone());
    assert!(matches!(
        contract.review_record(),
        Err(PackageReviewError::DuplicateEntry {
            field: "review terminology term",
            ..
        })
    ));
}
