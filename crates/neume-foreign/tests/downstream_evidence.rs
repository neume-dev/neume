//! Schema and registry checks for independent downstream evidence.

use std::collections::HashSet;

use neume_foreign::routes::RouteCapability;
use neume_foreign::{
    DownstreamEvidence, DownstreamInvocation, DownstreamProvenance, DownstreamRunner,
    EVIDENCE_REVISION, EvidenceError, EvidenceManifest, Language, LanguageError, Registry,
};

const CURRENT_SCHEMA: &str = include_str!("fixtures/evidence-schema-revision-8.json");
const LEGACY_SCHEMA: &str = include_str!("fixtures/evidence-schema-revision-7.json");

fn invocation() -> DownstreamInvocation {
    DownstreamInvocation {
        target: "fixture-target".to_owned(),
        runner: DownstreamRunner {
            identity: "fixture-runner".to_owned(),
            version: "1.2.3".to_owned(),
        },
        invocation_profile: "fixture-profile-v1".to_owned(),
        provenance: DownstreamProvenance {
            corpus: "fixture-corpus-v1".to_owned(),
            artifact: "fixture-artifact.neu".to_owned(),
            artifact_sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .to_owned(),
        },
    }
}

#[test]
fn revision_eight_schema_fixture_covers_every_bridge_and_route_capability() {
    let manifest: EvidenceManifest =
        serde_json::from_str(CURRENT_SCHEMA).expect("deserialize revision eight fixture");
    assert_eq!(manifest.revision, EVIDENCE_REVISION);
    assert_eq!(manifest.bridges.len(), Language::all().len());

    let actual: HashSet<_> = manifest
        .bridges
        .iter()
        .map(|bridge| bridge.language)
        .collect();
    let expected: HashSet<_> = Language::all().into_iter().collect();
    assert_eq!(actual, expected);
    for bridge in manifest.bridges {
        let routes = bridge
            .capabilities
            .semantic_routes
            .iter()
            .map(|route| route.capability)
            .collect::<HashSet<_>>();
        assert_eq!(routes, RouteCapability::all().into_iter().collect());
        assert!(matches!(
            bridge.downstream_parse,
            DownstreamEvidence::NotRun { .. }
        ));
        assert!(matches!(
            bridge.downstream_execute,
            DownstreamEvidence::NotRun { .. }
        ));
    }
}

#[test]
fn revision_seven_fixture_cannot_silently_migrate_legacy_claims() {
    let fixture: serde_json::Value =
        serde_json::from_str(LEGACY_SCHEMA).expect("deserialize legacy JSON shape");
    let bridges = fixture["bridges"]
        .as_array()
        .expect("legacy fixture contains bridges");
    let actual: HashSet<Language> = bridges
        .iter()
        .map(|bridge| {
            serde_json::from_value(bridge["language"].clone()).expect("known fixture language")
        })
        .collect();
    let expected: HashSet<_> = Language::all().into_iter().collect();
    assert_eq!(actual, expected);

    let error = serde_json::from_str::<EvidenceManifest>(LEGACY_SCHEMA)
        .expect_err("revision seven lacks capability-indexed route claims");
    assert!(error.to_string().contains("exact_source_round_trip"));
}

#[test]
fn registry_rejects_missing_and_duplicate_route_capabilities() {
    let current = Registry::new().evidence().clone();

    let mut missing = current.clone();
    missing.bridges[0]
        .capabilities
        .semantic_routes
        .retain(|route| route.capability != RouteCapability::Automation);
    assert!(matches!(
        Registry::with_evidence(missing),
        Err(LanguageError::Evidence(
            EvidenceError::MissingRouteCapability {
                language: Language::Neume,
                capability: RouteCapability::Automation,
            }
        ))
    ));

    let mut duplicate = current;
    let route = duplicate.bridges[0].capabilities.semantic_routes[0].clone();
    duplicate.bridges[0]
        .capabilities
        .semantic_routes
        .push(route);
    assert!(matches!(
        Registry::with_evidence(duplicate),
        Err(LanguageError::Evidence(
            EvidenceError::DuplicateRouteCapability {
                language: Language::Neume,
                capability: RouteCapability::Score,
            }
        ))
    ));
}

#[test]
fn downstream_statuses_are_disjoint_and_runs_require_full_context() {
    let claims = [
        DownstreamEvidence::Unsupported {
            reason: "outside fixture contract".to_owned(),
        },
        DownstreamEvidence::NotRun {
            reason: "runner unavailable".to_owned(),
        },
        DownstreamEvidence::Rejected {
            invocation: invocation(),
            detail: "fixture rejection".to_owned(),
        },
        DownstreamEvidence::Verified {
            invocation: invocation(),
            cases: 3,
        },
    ];
    let expected_statuses = ["unsupported", "not_run", "rejected", "verified"];

    for (claim, expected_status) in claims.into_iter().zip(expected_statuses) {
        let json = serde_json::to_value(&claim).expect("serialize downstream claim");
        assert_eq!(json["status"], expected_status);
        let recovered: DownstreamEvidence =
            serde_json::from_value(json).expect("deserialize downstream claim");
        assert_eq!(recovered, claim);
    }

    assert!(
        serde_json::from_str::<DownstreamEvidence>(r#"{"status":"verified","cases":1}"#).is_err()
    );
    assert!(
        serde_json::from_str::<DownstreamEvidence>(
            r#"{"status":"rejected","detail":"missing runner"}"#
        )
        .is_err()
    );
}

#[test]
fn built_in_manifest_does_not_infer_downstream_support() {
    let registry = Registry::new();
    for language in Language::all() {
        let bridge = registry.bridge_evidence(language).expect("bridge evidence");
        assert!(matches!(
            bridge.downstream_parse,
            DownstreamEvidence::NotRun { .. }
        ));
        assert!(matches!(
            bridge.downstream_execute,
            DownstreamEvidence::NotRun { .. }
        ));
    }
}

#[test]
fn registry_validation_compares_parse_and_execute_claims() {
    let current = Registry::new().evidence().clone();

    let mut stale_parse = current.clone();
    stale_parse
        .bridges
        .iter_mut()
        .find(|bridge| bridge.language == Language::Lilypond)
        .expect("Lilypond bridge")
        .downstream_parse = DownstreamEvidence::Unsupported {
        reason: "tampered".to_owned(),
    };
    assert!(matches!(
        Registry::with_evidence(stale_parse),
        Err(LanguageError::Evidence(
            EvidenceError::StaleDownstreamParse(Language::Lilypond)
        ))
    ));

    let mut stale_execute = current;
    stale_execute
        .bridges
        .iter_mut()
        .find(|bridge| bridge.language == Language::Csound)
        .expect("Csound bridge")
        .downstream_execute = DownstreamEvidence::Verified {
        invocation: invocation(),
        cases: 1,
    };
    assert!(matches!(
        Registry::with_evidence(stale_execute),
        Err(LanguageError::Evidence(
            EvidenceError::StaleDownstreamExecute(Language::Csound)
        ))
    ));
}

#[test]
fn registry_validation_compares_dedicated_structural_losses() {
    let mut claimed = Registry::new().evidence().clone();
    claimed
        .bridges
        .iter_mut()
        .find(|bridge| bridge.language == Language::MusicXml)
        .expect("MusicXML bridge")
        .structural_losses
        .as_mut()
        .expect("MusicXML structural losses")
        .implementation_losses
        .push("tampered".to_owned());

    assert!(matches!(
        Registry::with_evidence(claimed),
        Err(LanguageError::Evidence(
            EvidenceError::StaleStructuralLosses(Language::MusicXml)
        ))
    ));
}

#[test]
fn registry_rejects_incomplete_verified_runner_metadata() {
    let mut claimed = Registry::new().evidence().clone();
    let bridge = claimed
        .bridges
        .iter_mut()
        .find(|bridge| bridge.language == Language::Lilypond)
        .expect("Lilypond bridge");
    let mut incomplete = invocation();
    incomplete.runner.version.clear();
    bridge.downstream_parse = DownstreamEvidence::Verified {
        invocation: incomplete,
        cases: 1,
    };

    assert!(matches!(
        Registry::with_evidence(claimed),
        Err(LanguageError::Evidence(EvidenceError::InvalidDownstream {
            language: Language::Lilypond,
            stage: "parse",
            detail: "runner version is empty",
        }))
    ));
}
