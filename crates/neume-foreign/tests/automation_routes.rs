//! Laws and rejection boundaries for capability-specific automation routes.

use neume_core::ticks::BAR;
use neume_dsl::ast::{Span, Stmt};
use neume_effect::{ParamAutomation, ParamSegment, ParamTickRange};
use neume_foreign::Language;
use neume_foreign::routes::{
    AutomationAddress, AutomationComplement, AutomationDocument, AutomationSemanticLens,
    AutomationTarget, NeumeAutomationCodec, Projection, ScoreRouteError, TidalAutomationCodec,
    TranslationPolicy, translate_automation,
};

fn neume_document() -> AutomationDocument {
    AutomationDocument::text(
        Language::Neume,
        "bus synth : synth 'default'\n@bpm 123\nparam synth.gain = 0.5\n",
        AutomationComplement::default(),
    )
}

fn tidal_document() -> AutomationDocument {
    AutomationDocument::text(
        Language::Tidal,
        "d1 $ fast 2 $ s \"bd sn\" # gain \"0.25 0.75\"\n",
        AutomationComplement::default(),
    )
}

fn value(value: f64) -> ParamAutomation {
    ParamAutomation::empty().with_ambient(value)
}

#[test]
fn neume_get_put_preserves_exact_source() {
    let codec = NeumeAutomationCodec;
    let original = neume_document();
    let projected = codec.project(&original).unwrap();
    let restored = codec
        .put(&original, &projected, TranslationPolicy::default())
        .unwrap();
    assert_eq!(restored.source, original.source);
    assert_eq!(codec.project(&restored).unwrap(), projected);
}

#[test]
fn tidal_get_put_preserves_exact_source() {
    let codec = TidalAutomationCodec;
    let original = tidal_document();
    let projected = codec.project(&original).unwrap();
    let restored = codec
        .put(&original, &projected, TranslationPolicy::default())
        .unwrap();
    assert_eq!(restored.source, original.source);
    assert_eq!(codec.project(&restored).unwrap(), projected);
}

#[test]
fn neume_put_get_put_put_and_determinism_hold() {
    let codec = NeumeAutomationCodec;
    let original = neume_document();
    let mut replacement = codec.project(&original).unwrap();
    replacement
        .focus
        .insert(AutomationAddress::neume_host("synth", "gain"), value(0.75));

    let once = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(codec.project(&once).unwrap().focus, replacement.focus);
    let twice = codec
        .put(&once, &replacement, TranslationPolicy::default())
        .unwrap();
    let direct = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(twice.source, direct.source);
    assert_eq!(once.source, direct.source);
}

#[test]
fn tidal_put_get_is_deterministic_and_retains_base_pattern() {
    let codec = TidalAutomationCodec;
    let original = tidal_document();
    let mut replacement = codec.project(&original).unwrap();
    let carrier_before = &replacement.complement.tidal_connections[0];
    assert_eq!(carrier_before.mini_source, "bd sn");
    assert_eq!(carrier_before.transforms.len(), 1);
    replacement.focus.insert(
        AutomationAddress::tidal_connection("d1", "gain"),
        ParamAutomation::from_segments([
            ParamSegment::new(ParamTickRange::new(0, BAR / 2), 0.4),
            ParamSegment::new(ParamTickRange::new(BAR / 2, BAR), 0.8),
        ])
        .unwrap(),
    );
    let first = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    let second = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(first.source, second.source);
    let reparsed = codec.project(&first).unwrap();
    assert_eq!(reparsed.focus, replacement.focus);
    assert_eq!(
        reparsed.complement.tidal_connections[0].mini_source,
        "bd sn"
    );
    assert_eq!(reparsed.complement.tidal_connections[0].transforms.len(), 1);
}

#[test]
fn native_edit_propagates_to_automation_focus() {
    let edited = AutomationDocument::text(
        Language::Neume,
        "bus synth : synth 'default'\nparam synth.gain = 0.875\n",
        AutomationComplement::default(),
    );
    let focus = NeumeAutomationCodec.project(&edited).unwrap().focus;
    assert_eq!(
        focus[&AutomationAddress::neume_host("synth", "gain")],
        value(0.875)
    );
}

#[test]
fn complement_equality_ignores_editor_spans() {
    let mut left = NeumeAutomationCodec
        .project(&neume_document())
        .unwrap()
        .complement;
    let mut right = left.clone();
    let left_program = left.neume_program.as_mut().unwrap();
    let right_program = right.neume_program.as_mut().unwrap();
    match &mut left_program.statements[0] {
        Stmt::BusDecl { span, .. } => *span = Span::new(10, 20),
        other => panic!("expected retained bus, got {other:?}"),
    }
    match &mut right_program.statements[0] {
        Stmt::BusDecl { span, .. } => *span = Span::new(90, 120),
        other => panic!("expected retained bus, got {other:?}"),
    }
    assert_eq!(left, right);
}

#[test]
fn dynamic_neume_parameter_is_rejected_without_loss() {
    let document = AutomationDocument::text(
        Language::Neume,
        "bus synth : synth 'default'\nparam synth.gain = lfo(rate=0.5)\n",
        AutomationComplement::default(),
    );
    assert!(matches!(
        NeumeAutomationCodec.project(&document),
        Err(ScoreRouteError::UnsupportedSource { .. })
    ));
}

#[test]
fn dangling_neume_parameter_host_is_rejected() {
    let document = AutomationDocument::text(
        Language::Neume,
        "param d1.gain = 0.5\n",
        AutomationComplement::default(),
    );
    assert!(matches!(
        NeumeAutomationCodec.project(&document),
        Err(ScoreRouteError::UnsupportedSource { .. })
    ));
}

#[test]
fn symbolic_tidal_control_is_rejected() {
    let document = AutomationDocument::text(
        Language::Tidal,
        "d1 $ s \"bd\" # vowel \"a e\"\n",
        AutomationComplement::default(),
    );
    assert!(matches!(
        TidalAutomationCodec.project(&document),
        Err(ScoreRouteError::UnsupportedSource { .. })
    ));
}

#[test]
fn nonuniform_tidal_partition_is_rejected() {
    let codec = TidalAutomationCodec;
    let original = tidal_document();
    let mut projection = codec.project(&original).unwrap();
    projection.focus.insert(
        AutomationAddress::tidal_connection("d1", "gain"),
        ParamAutomation::from_segments([
            ParamSegment::new(ParamTickRange::new(0, 100), 0.2),
            ParamSegment::new(ParamTickRange::new(100, BAR), 0.9),
        ])
        .unwrap(),
    );
    assert!(matches!(
        codec.create(
            &projection.focus,
            projection.complement,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn cross_language_automation_rejects_unmapped_addresses_both_ways() {
    assert!(matches!(
        translate_automation(
            &neume_document(),
            Language::Tidal,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
    assert!(matches!(
        translate_automation(
            &tidal_document(),
            Language::Neume,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn matching_strings_and_both_native_carriers_still_do_not_infer_address_equivalence() {
    let tidal = AutomationDocument::text(
        Language::Tidal,
        "d1 $ s \"bd\" # gain \"0.5\"\n",
        AutomationComplement::default(),
    );
    let neume = AutomationDocument::text(
        Language::Neume,
        "bus d1 : osc '/superdirt'\nparam d1.gain = 0.5\n",
        AutomationComplement::default(),
    );
    let tidal_projection = TidalAutomationCodec.project(&tidal).unwrap();
    let neume_projection = NeumeAutomationCodec.project(&neume).unwrap();
    assert_ne!(
        tidal_projection.focus.first_key_value().unwrap().0,
        neume_projection.focus.first_key_value().unwrap().0
    );

    let mut tidal_to_neume_complement = tidal_projection.complement.clone();
    tidal_to_neume_complement.neume_program = neume_projection.complement.neume_program.clone();
    assert!(matches!(
        NeumeAutomationCodec.create(
            &tidal_projection.focus,
            tidal_to_neume_complement,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));

    let mut neume_to_tidal_complement = neume_projection.complement.clone();
    neume_to_tidal_complement.tidal_connections =
        tidal_projection.complement.tidal_connections.clone();
    assert!(matches!(
        TidalAutomationCodec.create(
            &neume_projection.focus,
            neume_to_tidal_complement,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn binary_and_wrong_language_carriers_are_rejected() {
    let binary = AutomationDocument {
        language: Language::Neume,
        source: neume_foreign::routes::ScoreSource::binary([1, 2, 3]),
        complement: AutomationComplement::default(),
    };
    assert!(matches!(
        NeumeAutomationCodec.project(&binary),
        Err(ScoreRouteError::WrongCarrier { .. })
    ));
    let wrong = AutomationDocument::text(
        Language::Tidal,
        "d1 $ s \"bd\" # gain \"1\"\n",
        AutomationComplement::default(),
    );
    assert!(matches!(
        NeumeAutomationCodec.project(&wrong),
        Err(ScoreRouteError::WrongLanguage { .. })
    ));
}

#[test]
fn projection_type_remains_the_existing_param_owner() {
    let projected: Projection<_, _> = NeumeAutomationCodec.project(&neume_document()).unwrap();
    let _: &ParamAutomation = &projected.focus[&AutomationAddress::neume_host("synth", "gain")];
}
