//! Corpus and negative-witness checks for typed bridge evidence.

use neume_foreign::views::{ProgramView, VoiceView, emit_view, parse_view};
use neume_foreign::{
    CapabilityEvidence, EVIDENCE_REVISION, EvidenceEquivalence, EvidenceError, Language,
    LanguageError, OpticBinding, Registry,
};
use panproto_parse::LayoutPolicy;

const GRAMMAR_CORPUS: &[(Language, &[u8])] = &[
    (
        Language::Neume,
        b"@bpm 120\nvoice kick on drums = \"bd ~ bd ~\"\n",
    ),
    (
        Language::Lilypond,
        b"\\version \"2.24.0\"\n\\score { { c'4 d'4 } }\n",
    ),
    (Language::Abc, b"X:1\nT:Test\nM:4/4\nK:C\nCDEF GABc|\n"),
    (
        Language::SuperCollider,
        b"SynthDef(\\test, { |freq=440| Out.ar(0, SinOsc.ar(freq, 0, 0.1)) }).add;\n",
    ),
    (
        Language::Csound,
        b"instr 1\n  a1 oscili 0.1, 440, 1\n  out a1\nendin\n",
    ),
    (Language::TidalMini, b"bd ~ bd ~"),
    (Language::Tidal, b"d1 $ s \"bd ~ bd ~\" # gain \"0.8\"\n"),
];

fn workspace_panproto_version() -> &'static str {
    include_str!("../../../Cargo.toml")
        .lines()
        .find(|line| line.starts_with("panproto-") && line.contains("tag = \"v"))
        .and_then(|line| line.split("tag = \"v").nth(1))
        .and_then(|suffix| suffix.split('"').next())
        .expect("workspace Panproto dependencies have a versioned Git tag")
}

fn source_for(language: Language) -> &'static [u8] {
    GRAMMAR_CORPUS
        .iter()
        .find_map(|(candidate, source)| (*candidate == language).then_some(*source))
        .expect("grammar corpus covers language")
}

fn sample_program() -> ProgramView {
    ProgramView {
        bpm: Some(124),
        voices: vec![
            VoiceView {
                name: "kick".to_owned(),
                bus: "drums".to_owned(),
                body: r#""bd ~ bd ~""#.to_owned(),
            },
            VoiceView {
                name: "bass".to_owned(),
                bus: "synth".to_owned(),
                body: r#""c2 e2 g2 c3""#.to_owned(),
            },
        ],
        complement: vec![],
    }
}

#[test]
fn each_grammar_runtime_is_bound_to_its_exact_protolens() {
    let registry = Registry::new();
    let policy = LayoutPolicy::default();

    for language in Language::grammar_all() {
        let bridge = registry
            .grammar_bridge(language, &policy)
            .expect("grammar bridge has current evidence");
        assert_eq!(bridge.language(), language);
        let OpticBinding::PanprotoProtolens {
            panproto_version,
            protocol,
            name,
            descriptor_json,
        } = &bridge.evidence().optic
        else {
            panic!("grammar language must carry a Panproto witness");
        };
        assert_eq!(panproto_version, workspace_panproto_version());
        assert_eq!(protocol, language.protocol_name());
        assert_eq!(name, &bridge.optic().name.to_string());
        assert_eq!(
            descriptor_json,
            &bridge.optic().to_json().expect("serialize exact optic")
        );
    }

    for language in [Language::MusicXml, Language::Smf, Language::Scl] {
        let evidence = registry.bridge_evidence(language).expect("evidence");
        assert!(matches!(
            &evidence.optic,
            OpticBinding::StructuralLens { .. }
        ));
        assert!(matches!(
            &evidence.capabilities.semantic_view_equivalence,
            CapabilityEvidence::Verified {
                equivalence: EvidenceEquivalence::TypedStructuralView,
                ..
            }
        ));
        assert!(evidence.structural_losses.is_some());
        assert!(registry.structural_bridge(language).is_ok());
        assert!(matches!(
            registry.grammar_bridge(language, &policy),
            Err(LanguageError::LanguageNotRegistered(found)) if found == language
        ));
    }
}

#[test]
fn panproto_positive_corpus_matches_verified_law_evidence() {
    let registry = Registry::new();
    let policy = LayoutPolicy::default();
    let verified = [
        Language::Neume,
        Language::Lilypond,
        Language::Abc,
        Language::SuperCollider,
        Language::Csound,
        Language::TidalMini,
        Language::Tidal,
    ];

    for language in verified {
        let bridge = registry
            .grammar_bridge(language, &policy)
            .expect("grammar bridge");
        assert!(
            bridge.check_source(source_for(language)).is_ok(),
            "{language:?} positive corpus failed Panproto law"
        );
        assert!(matches!(
            &bridge.evidence().capabilities.grammar_round_trip,
            CapabilityEvidence::Verified { .. }
        ));
    }
}

#[test]
fn operational_grammar_parse_emit_preserves_corpus_bytes_exactly() {
    let registry = Registry::new();

    for (language, source) in GRAMMAR_CORPUS {
        let schema = registry
            .parse(*language, source, "syntax-evidence")
            .expect("parse corpus source");
        let emitted = registry
            .emit(*language, &schema)
            .expect("emit parsed schema");
        assert_eq!(emitted, *source, "{language:?} changed source bytes");
        assert!(matches!(
            &registry
                .bridge_evidence(*language)
                .expect("evidence")
                .capabilities
                .syntax_preservation,
            CapabilityEvidence::Verified { .. }
        ));
    }
}

#[test]
fn semantic_view_corpus_and_stateful_tidal_mini_match_evidence() {
    let program = sample_program();
    let registry = Registry::new();
    for language in [
        Language::Neume,
        Language::Lilypond,
        Language::Abc,
        Language::SuperCollider,
        Language::Csound,
        Language::Tidal,
    ] {
        let emitted = emit_view(language, &program).expect("emit semantic view");
        let recovered = parse_view(language, &emitted).expect("parse semantic view");
        assert_eq!(recovered, program, "{language:?} semantic view drifted");
        assert!(matches!(
            &registry
                .bridge_evidence(language)
                .expect("evidence")
                .capabilities
                .semantic_view_equivalence,
            CapabilityEvidence::Verified {
                equivalence: EvidenceEquivalence::ExecutableProgramView,
                ..
            }
        ));
    }

    let projection =
        neume_foreign::views::tidal_mini_view::project(&program).expect("capture mini state");
    let recovered = projection.recover().expect("recover mini projection");
    assert_eq!(recovered, program);
    assert!(!projection.warnings.is_empty());
    assert!(matches!(
        emit_view(Language::TidalMini, &program),
        Err(LanguageError::UnencodableComplement {
            language: Language::TidalMini,
            ..
        })
    ));
    assert!(matches!(
        &registry
            .bridge_evidence(Language::TidalMini)
            .expect("evidence")
            .capabilities
            .semantic_view_equivalence,
        CapabilityEvidence::Verified { .. }
    ));
}

#[test]
fn registry_rejects_absent_and_stale_claimed_evidence() {
    let current = Registry::new().evidence().clone();

    let mut absent = current.clone();
    absent
        .bridges
        .retain(|record| record.language != Language::Abc);
    assert!(matches!(
        Registry::with_evidence(absent),
        Err(LanguageError::Evidence(EvidenceError::MissingLanguage(
            Language::Abc
        )))
    ));

    let mut old_revision = current.clone();
    old_revision.revision = EVIDENCE_REVISION - 1;
    assert!(matches!(
        Registry::with_evidence(old_revision),
        Err(LanguageError::Evidence(EvidenceError::StaleRevision { .. }))
    ));

    let mut stale_optic = current.clone();
    let abc = stale_optic
        .bridges
        .iter_mut()
        .find(|record| record.language == Language::Abc)
        .expect("ABC evidence");
    if let OpticBinding::PanprotoProtolens {
        descriptor_json, ..
    } = &mut abc.optic
    {
        descriptor_json.push_str(" stale");
    }
    assert!(matches!(
        Registry::with_evidence(stale_optic),
        Err(LanguageError::Evidence(EvidenceError::StaleOptic(
            Language::Abc
        )))
    ));

    let mut stale_capability = current;
    stale_capability
        .bridges
        .iter_mut()
        .find(|record| record.language == Language::TidalMini)
        .expect("tidal-mini evidence")
        .capabilities
        .semantic_view_equivalence = CapabilityEvidence::Unsupported {
        reason: "tampered".to_owned(),
    };
    assert!(matches!(
        Registry::with_evidence(stale_capability),
        Err(LanguageError::Evidence(EvidenceError::StaleCapability(
            Language::TidalMini
        )))
    ));
}
