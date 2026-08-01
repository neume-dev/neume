//! Current-document route discovery and carrier tests.

use neume_core::ticks::{BAR, QUARTER};
use neume_core::{AnnotatedMidiEvent, Composition, Meter, MidiEvent, Pattern, Section, Voice};
use neume_foreign::Language;
use neume_foreign::routes::{
    ForeignDocument, MusicXmlScoreCodec, RouteCapability, RoutedDocument, ScoreComplement,
    ScoreTarget, SmfScoreCodec, TranslationPolicy, available_document_routes,
    available_document_targets, translate_document, translate_with_capability,
};

fn score() -> Composition<AnnotatedMidiEvent> {
    let event =
        AnnotatedMidiEvent::from_midi(MidiEvent::new(0, QUARTER, 60, 96, 0).expect("valid event"));
    Composition::new(
        "carrier",
        120.0,
        Meter::standard(),
        vec![Section::new(
            "score",
            0,
            BAR,
            vec![Voice::new(
                "lead",
                Pattern::from_events([event], "lead"),
                0,
                "melody",
            )],
        )],
    )
}

#[test]
fn discovery_exposes_only_routes_valid_for_current_source() {
    let base = ForeignDocument::text(Language::Neume, "voice kick on drums = \"bd ~ sd ~\"\n");
    let targets = available_document_targets(&base, TranslationPolicy::default());
    translate_with_capability(
        &base,
        Language::Tidal,
        RouteCapability::Pattern,
        TranslationPolicy::default(),
    )
    .expect("Neume pattern must construct Tidal");
    assert!(targets.contains(&Language::Tidal), "{targets:?}");
    assert!(targets.contains(&Language::TidalMini), "{targets:?}");
    assert!(!targets.contains(&Language::Scl));

    let transformed = ForeignDocument::text(
        Language::Neume,
        "voice kick on drums = \"bd ~ sd ~\" |> fast(2)\n",
    );
    let routes = available_document_routes(&transformed, TranslationPolicy::default());
    assert!(routes.iter().any(|route| {
        route.target == Language::Tidal && route.capability == RouteCapability::Transform
    }));
    assert!(
        !routes
            .iter()
            .any(|route| route.target == Language::TidalMini)
    );
    assert!(
        !routes
            .iter()
            .any(|route| route.target == Language::Lilypond)
    );
}

#[test]
fn document_registry_preserves_musicxml_text_and_smf_binary_carriers() {
    let policy = TranslationPolicy { allow_lossy: true };
    let xml = MusicXmlScoreCodec
        .create(&score(), ScoreComplement::default(), policy)
        .expect("construct MusicXML");
    let xml_source = ForeignDocument {
        language: Language::MusicXml,
        source: xml.source,
    };
    let smf = translate_document(&xml_source, Language::Smf, policy).expect("MusicXML to SMF");
    assert!(matches!(smf, RoutedDocument::Score(_)));
    let neume_foreign::routes::ScoreSource::Binary(bytes) = smf.source() else {
        panic!("SMF route must be binary");
    };
    assert!(bytes.starts_with(b"MThd"));

    let smf_source = SmfScoreCodec
        .create(&score(), ScoreComplement::default(), policy)
        .expect("construct SMF");
    let xml = translate_document(
        &ForeignDocument {
            language: Language::Smf,
            source: smf_source.source,
        },
        Language::MusicXml,
        policy,
    )
    .expect("SMF to MusicXML");
    let neume_foreign::routes::ScoreSource::Text(source) = xml.source() else {
        panic!("MusicXML route must be text");
    };
    assert!(source.contains("score-partwise"));
}

#[test]
fn scl_discovery_remains_tuning_only() {
    let document = ForeignDocument::text(Language::Scl, "one\n1\n2/1\n");
    let routes = available_document_routes(&document, TranslationPolicy::default());
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].capability, RouteCapability::Tuning);
    assert_eq!(routes[0].target, Language::Scl);
}

#[test]
fn ambiguous_document_lists_capabilities_and_requires_selection() {
    let document = ForeignDocument::text(
        Language::Neume,
        "@bpm 120\nvoice lead on synth = \"c4 e4 g4 b4\"\n",
    );
    let routes = available_document_routes(&document, TranslationPolicy::default());
    assert!(routes.iter().any(|route| {
        route.target == Language::SuperCollider && route.capability == RouteCapability::Score
    }));
    assert!(routes.iter().any(|route| {
        route.target == Language::SuperCollider && route.capability == RouteCapability::Pattern
    }));

    let error = translate_document(
        &document,
        Language::SuperCollider,
        TranslationPolicy::default(),
    )
    .expect_err("ambiguous route must require selection");
    let neume_foreign::routes::ScoreRouteError::AmbiguousRoute { capabilities, .. } = error else {
        panic!("expected ambiguity diagnostic");
    };
    assert!(capabilities.contains(&"annotated score"));
    assert!(capabilities.contains(&"cyclic pattern"));
}

#[test]
fn explicit_smf_identity_route_preserves_exact_bytes() {
    let policy = TranslationPolicy::default();
    let native = SmfScoreCodec
        .create(&score(), ScoreComplement::default(), policy)
        .expect("construct SMF");
    let expected = native.source.clone();
    let translated = translate_with_capability(
        &ForeignDocument {
            language: Language::Smf,
            source: native.source,
        },
        Language::Smf,
        RouteCapability::Score,
        policy,
    )
    .expect("SMF identity route");
    assert_eq!(translated.source(), &expected);
}

#[test]
fn routing_and_automation_discovery_do_not_invent_foreign_carriers() {
    for (document, capability) in [
        (
            ForeignDocument::text(
                Language::Neume,
                "bus synth : synth 'default'\nvoice lead on synth = \"c4 e4\"\n",
            ),
            RouteCapability::Routing,
        ),
        (
            ForeignDocument::text(
                Language::Neume,
                "bus synth : synth 'default'\nparam synth.gain = 0.5\n",
            ),
            RouteCapability::Automation,
        ),
    ] {
        let routes = available_document_routes(&document, TranslationPolicy::default());
        assert!(routes.contains(&neume_foreign::routes::RouteDescriptor {
            capability,
            target: Language::Neume,
        }));
        assert!(!routes.contains(&neume_foreign::routes::RouteDescriptor {
            capability,
            target: Language::Tidal,
        }));
    }
}

#[test]
fn harmony_discovery_uses_tonal_owner_without_inventing_musicxml_slots() {
    let source = "use org.neume.tonal.western exposing [chord_symbol]\n\
harmony = [chord_symbol('Dbmaj7'), chord_symbol('G7')]\n";
    let document = ForeignDocument::text(Language::Neume, source);
    let routes = available_document_routes(&document, TranslationPolicy::default());
    assert!(routes.contains(&neume_foreign::routes::RouteDescriptor {
        capability: RouteCapability::Harmony,
        target: Language::Neume,
    }));
    assert!(!routes.contains(&neume_foreign::routes::RouteDescriptor {
        capability: RouteCapability::Harmony,
        target: Language::MusicXml,
    }));
    let identity = translate_with_capability(
        &document,
        Language::Neume,
        RouteCapability::Harmony,
        TranslationPolicy::default(),
    )
    .expect("native harmony route");
    assert_eq!(identity.source().as_text(), Some(source));
}

#[test]
fn musicxml_score_with_harmony_requires_explicit_capability_for_neume() {
    let source = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Keys</part-name></score-part></part-list>
  <part id="P1"><measure number="1">
    <attributes><divisions>480</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
    <harmony><offset>0</offset><root><root-step>D</root-step><root-alter>-1</root-alter></root><kind>major-seventh</kind></harmony>
    <note><pitch><step>D</step><alter>-1</alter><octave>4</octave></pitch><duration>1920</duration><voice>1</voice><type>whole</type></note>
  </measure></part>
</score-partwise>"#;
    let document = ForeignDocument::text(Language::MusicXml, source);
    let routes = available_document_routes(&document, TranslationPolicy::default());
    let score_route = translate_with_capability(
        &document,
        Language::Neume,
        RouteCapability::Score,
        TranslationPolicy::default(),
    );
    assert!(
        routes.contains(&neume_foreign::routes::RouteDescriptor {
            capability: RouteCapability::Score,
            target: Language::Neume,
        }),
        "{score_route:?}"
    );
    assert!(routes.contains(&neume_foreign::routes::RouteDescriptor {
        capability: RouteCapability::Harmony,
        target: Language::Neume,
    }));
    let error = translate_document(&document, Language::Neume, TranslationPolicy::default())
        .expect_err("score plus harmony requires explicit route selection");
    let neume_foreign::routes::ScoreRouteError::AmbiguousRoute { capabilities, .. } = error else {
        panic!("expected score and harmony ambiguity");
    };
    assert!(capabilities.contains(&"annotated score"));
    assert!(capabilities.contains(&"spelling-aware harmony"));
}
