//! Executable score-route laws and native witnesses for BRIDGE-003 phase three.

use neume_core::articulation::{Articulation, EventDecoration};
use neume_core::ticks::{BAR, EIGHTH, Meter, QUARTER};
use neume_core::{AnnotatedMidiEvent, Composition, MidiEvent, Pattern, Section, Voice};
use neume_foreign::Language;
use neume_foreign::routes::{
    CsoundScoreCodec, FieldDisposition, NeumeScoreCodec, ScoreComplement, ScoreDocument,
    ScoreRouteError, ScoreSemanticLens, ScoreTarget, SuperColliderScoreCodec, TranslationPolicy,
    csound_score_profile, neume_score_profile, score_codec, supercollider_score_profile,
    translate_csound_to_supercollider, translate_score, translate_supercollider_to_csound,
};

fn note(start: i64, duration: i64, pitch: u8, velocity: u8, channel: u8) -> AnnotatedMidiEvent {
    AnnotatedMidiEvent::from_midi(
        MidiEvent::new(start, duration, pitch, velocity, channel).expect("valid fixture event"),
    )
}

fn voice(
    name: &str,
    channel: u8,
    role: &str,
    events: Vec<AnnotatedMidiEvent>,
) -> Voice<AnnotatedMidiEvent> {
    Voice::new(
        name,
        Pattern::from_events(events, format!("{name}-pattern")),
        channel,
        role,
    )
}

fn sequential_score() -> Composition<AnnotatedMidiEvent> {
    Composition::new(
        "Finite Engines",
        112.3,
        Meter::new(6, 8),
        vec![Section::new(
            "movement",
            0,
            4 * BAR,
            vec![
                voice(
                    "lead",
                    2,
                    "melody",
                    vec![
                        note(EIGHTH, QUARTER, 64, 91, 2),
                        note(BAR, EIGHTH, 67, 73, 2),
                        note(2 * BAR + QUARTER, 3 * EIGHTH, 69, 127, 2),
                    ],
                ),
                voice(
                    "bass",
                    5,
                    "foundation",
                    vec![
                        note(0, BAR, 36, 64, 5),
                        note(BAR + QUARTER, QUARTER, 38, 88, 5),
                        note(3 * BAR, EIGHTH, 41, 52, 5),
                    ],
                ),
            ],
        )],
    )
}

fn chord_score() -> Composition<AnnotatedMidiEvent> {
    Composition::new(
        "Csound Chords",
        96.0,
        Meter::standard(),
        vec![Section::new(
            "score",
            0,
            2 * BAR,
            vec![voice(
                "harmony",
                3,
                "chords",
                vec![
                    note(0, QUARTER, 60, 70, 3),
                    note(0, EIGHTH, 64, 80, 3),
                    note(0, 2 * QUARTER, 67, 90, 3),
                    note(BAR + EIGHTH, QUARTER, 62, 100, 3),
                ],
            )],
        )],
    )
}

fn neume_grid_score() -> Composition<AnnotatedMidiEvent> {
    let bar = 3 * QUARTER;
    Composition::new(
        "Visible Grid",
        101.5,
        Meter::new(3, 4),
        vec![Section::new(
            "grid",
            0,
            2 * bar,
            vec![
                voice(
                    "melody",
                    1,
                    "lead",
                    vec![
                        note(0, EIGHTH, 60, 100, 1),
                        note(2 * EIGHTH, EIGHTH, 62, 100, 1),
                        note(bar + EIGHTH, EIGHTH, 64, 100, 1),
                        note(bar + 4 * EIGHTH, EIGHTH, 67, 100, 1),
                    ],
                ),
                voice(
                    "pulse",
                    4,
                    "support",
                    vec![
                        note(EIGHTH, EIGHTH, 48, 100, 4),
                        note(5 * EIGHTH, EIGHTH, 50, 100, 4),
                        note(bar, EIGHTH, 52, 100, 4),
                        note(bar + 5 * EIGHTH, EIGHTH, 53, 100, 4),
                    ],
                ),
            ],
        )],
    )
}

fn complement() -> ScoreComplement {
    let mut complement = ScoreComplement::default();
    complement.voice_buses.insert("lead".into(), "synth".into());
    complement.voice_buses.insert("bass".into(), "sub".into());
    complement
        .voice_buses
        .insert("harmony".into(), "pads".into());
    complement
        .voice_buses
        .insert("melody".into(), "synth".into());
    complement.voice_buses.insert("pulse".into(), "sub".into());
    complement
}

#[test]
fn csound_constructor_projects_arbitrary_timing_chords_velocity_and_silent_extent() {
    let focus = chord_score();
    let codec = CsoundScoreCodec;
    let document = codec
        .create(&focus, complement(), TranslationPolicy::default())
        .expect("construct Csound score");
    let source = document.text_source().expect("text source");
    assert!(source.contains("<CsoundSynthesizer>"));
    assert!(source.contains("\n0dbfs=1\n"));
    assert!(source.contains("instr harmony"));
    assert!(source.contains("f 0"));
    assert_eq!(
        codec.project(&document).expect("project Csound").focus,
        focus
    );
}

#[test]
fn supercollider_constructor_projects_multiple_finite_voices_and_trailing_rests() {
    let focus = sequential_score();
    let codec = SuperColliderScoreCodec;
    let document = codec
        .create(&focus, complement(), TranslationPolicy::default())
        .expect("construct SuperCollider score");
    let source = document.text_source().expect("text source");
    assert!(source.contains("Pdef"));
    assert!(source.contains("Pbind"));
    assert!(source.contains("Rest"));
    assert!(!source.contains("inf"));
    assert_eq!(
        codec
            .project(&document)
            .expect("project SuperCollider")
            .focus,
        focus
    );
}

#[test]
fn engine_score_get_put_put_get_and_put_put_hold_for_two_targets() {
    let focus = sequential_score();
    let policy = TranslationPolicy::default();
    let csound = CsoundScoreCodec;
    let sc = SuperColliderScoreCodec;
    let csound_document = csound
        .create(&focus, complement(), policy)
        .expect("construct Csound");
    let sc_document = sc
        .create(&focus, complement(), policy)
        .expect("construct SuperCollider");

    for (document, projection, put) in [
        {
            let projection = csound.project(&csound_document).expect("project Csound");
            let put = csound
                .put(&csound_document, &projection, policy)
                .expect("put Csound");
            (csound_document.clone(), projection, put)
        },
        {
            let projection = sc.project(&sc_document).expect("project SC");
            let put = sc.put(&sc_document, &projection, policy).expect("put SC");
            (sc_document.clone(), projection, put)
        },
    ] {
        assert_eq!(
            put.source, document.source,
            "GetPut preserves native source"
        );
        assert_eq!(projection.focus, focus, "constructor projection is PutGet");
    }

    let mut first_edit = csound.project(&csound_document).expect("project");
    first_edit.focus.sections[0].voices[0].pattern =
        Pattern::from_events(vec![note(0, QUARTER, 55, 75, 2)], "replacement-one");
    let first = csound
        .put(&csound_document, &first_edit, policy)
        .expect("first put");
    let mut second_edit = csound.project(&first).expect("project first put");
    second_edit.focus.sections[0].voices[0].pattern =
        Pattern::from_events(vec![note(EIGHTH, QUARTER, 57, 76, 2)], "replacement-two");
    let sequential = csound
        .put(&first, &second_edit, policy)
        .expect("sequential second put");
    let direct = csound
        .put(&csound_document, &second_edit, policy)
        .expect("direct second put");
    assert_eq!(sequential.source, direct.source, "PutPut is deterministic");
}

#[test]
fn native_pitch_and_velocity_edits_propagate_from_each_engine() {
    let policy = TranslationPolicy::default();
    let focus = sequential_score();

    let csound = CsoundScoreCodec;
    let document = csound
        .create(&focus, complement(), policy)
        .expect("construct Csound");
    let source = document.text_source().expect("text");
    let edited = source.replacen(" 64 0.143307", " 65 0.144882", 1);
    assert_ne!(edited, source, "fixture edit must match canonical source");
    let edited_document = ScoreDocument::new(Language::Csound, edited, document.complement);
    let edited_focus = csound
        .project(&edited_document)
        .expect("project native Csound edit");
    assert_eq!(
        edited_focus.focus.sections[0].voices[0].pattern.events()[0]
            .event
            .pitch(),
        65
    );
    assert_eq!(
        edited_focus.focus.sections[0].voices[0].pattern.events()[0]
            .event
            .velocity(),
        92
    );

    let sc = SuperColliderScoreCodec;
    let document = sc
        .create(&focus, complement(), policy)
        .expect("construct SC");
    let source = document.text_source().expect("text");
    let edited = source.replacen("64", "65", 1);
    assert_ne!(edited, source, "fixture edit must match canonical source");
    let edited_document = ScoreDocument::new(Language::SuperCollider, edited, document.complement);
    let edited_focus = sc
        .project(&edited_document)
        .expect("project native SC edit");
    assert_eq!(
        edited_focus.focus.sections[0].voices[0].pattern.events()[0]
            .event
            .pitch(),
        65
    );
}

#[test]
fn cross_engine_translation_commutes_on_the_shared_sequential_subset() {
    let focus = sequential_score();
    let policy = TranslationPolicy::default();
    let csound_document = CsoundScoreCodec
        .create(&focus, complement(), policy)
        .expect("construct Csound");
    let sc_result = translate_csound_to_supercollider(&csound_document, policy)
        .expect("translate Csound to SC");
    assert_eq!(
        SuperColliderScoreCodec
            .project(&sc_result.document)
            .expect("project translated SC")
            .focus,
        focus
    );
    assert!(sc_result.plan.fields.iter().any(|field| {
        field.field == "meter" && field.disposition == FieldDisposition::Retained
    }));

    let csound_result = translate_supercollider_to_csound(&sc_result.document, policy)
        .expect("translate SC to Csound");
    assert_eq!(
        CsoundScoreCodec
            .project(&csound_result.document)
            .expect("project translated Csound")
            .focus,
        focus
    );
}

#[test]
fn supercollider_truthfully_rejects_chords_and_infinite_pattern_views() {
    let error = SuperColliderScoreCodec
        .create(&chord_score(), complement(), TranslationPolicy::default())
        .expect_err("finite sequential subset must reject chords");
    assert!(matches!(
        error,
        ScoreRouteError::UnsupportedFocus {
            language: Language::SuperCollider,
            ..
        }
    ));

    let infinite = r"
TempoClock.default.tempo = 2;
Pdef(\lead, Pbind(
    \dur, Pseq([1], inf),
    \midinote, Pseq([60], inf),
    \amp, Pseq([0.5], inf),
    \neumeBus, \synth
)).play;
";
    let error = SuperColliderScoreCodec
        .project(&ScoreDocument::new(
            Language::SuperCollider,
            infinite,
            ScoreComplement::default(),
        ))
        .expect_err("infinite pattern is not a finite score");
    assert!(matches!(error, ScoreRouteError::UnsupportedSource { .. }));
}

#[test]
fn csound_truthfully_rejects_custom_orchestra_semantics() {
    let document = CsoundScoreCodec
        .create(
            &sequential_score(),
            complement(),
            TranslationPolicy::default(),
        )
        .expect("construct Csound");
    let source = document
        .text_source()
        .expect("text")
        .replacen("oscili", "vco2", 1);
    let error = CsoundScoreCodec
        .project(&ScoreDocument::new(
            Language::Csound,
            source,
            document.complement,
        ))
        .expect_err("custom orchestra is outside the score route");
    assert!(matches!(error, ScoreRouteError::UnsupportedSource { .. }));

    let document = CsoundScoreCodec
        .create(
            &sequential_score(),
            complement(),
            TranslationPolicy::default(),
        )
        .expect("construct Csound");
    let source = document
        .text_source()
        .expect("text")
        .replacen("endin", "out 0\nendin", 1);
    let error = CsoundScoreCodec
        .project(&ScoreDocument::new(
            Language::Csound,
            source,
            document.complement,
        ))
        .expect_err("extra orchestra statements are outside the score route");
    assert!(matches!(error, ScoreRouteError::UnsupportedSource { .. }));
}

#[test]
fn default_policy_rejects_decoration_and_explicit_loss_is_reported() {
    let mut focus = sequential_score();
    let mut events = focus.sections[0].voices[0].pattern.events().to_vec();
    events[0].decoration = EventDecoration::from_articulations([Articulation::Accent]);
    focus.sections[0].voices[0].pattern = Pattern::from_events(events, "decorated-lead");
    let source = CsoundScoreCodec
        .create(
            &sequential_score(),
            complement(),
            TranslationPolicy::default(),
        )
        .expect("construct source");
    let mut projection = CsoundScoreCodec.project(&source).expect("project source");
    projection.focus = focus;
    let error = SuperColliderScoreCodec
        .create(
            &projection.focus,
            projection.complement.clone(),
            TranslationPolicy::default(),
        )
        .expect_err("default policy rejects decoration loss");
    assert!(matches!(error, ScoreRouteError::UnsupportedFocus { .. }));

    let result = neume_foreign::routes::translate_csound_to_supercollider(
        &source,
        TranslationPolicy { allow_lossy: true },
    )
    .expect("lossy authorization works for an undecorated source");
    assert!(
        !result
            .plan
            .fields
            .iter()
            .any(|field| { field.disposition == FieldDisposition::Lossy })
    );
    SuperColliderScoreCodec
        .create(
            &projection.focus,
            projection.complement,
            TranslationPolicy { allow_lossy: true },
        )
        .expect("explicit policy permits declared decoration loss");
}

#[test]
fn profiles_separate_native_retained_and_rejected_capabilities() {
    let csound = csound_score_profile();
    assert!(csound.native.contains(&"chords"));
    assert!(csound.retained.contains(&"meter"));
    assert!(csound.rejected.contains(&"orchestra.custom"));

    let sc = supercollider_score_profile();
    assert!(!sc.native.contains(&"chords"));
    assert!(sc.rejected.contains(&"chords"));
    assert!(sc.rejected.contains(&"pattern.transforms"));

    let neume = neume_score_profile();
    assert!(neume.native.contains(&"routing.bus"));
    assert!(neume.rejected.contains(&"transforms"));
}

#[test]
fn per_event_channels_and_invalid_native_identifiers_are_not_silently_normalized() {
    let mut focus = sequential_score();
    let mut events = focus.sections[0].voices[0].pattern.events().to_vec();
    events[0].event = events[0].event.with_channel(7);
    focus.sections[0].voices[0].pattern = Pattern::from_events(events, "mixed-channel");
    assert!(matches!(
        CsoundScoreCodec.create(&focus, complement(), TranslationPolicy::default()),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));

    let mut invalid_bus = complement();
    invalid_bus
        .voice_buses
        .insert("lead".into(), "main synth".into());
    assert!(matches!(
        SuperColliderScoreCodec.create(
            &sequential_score(),
            invalid_bus,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn finite_supercollider_route_rejects_unselected_top_level_program_state() {
    let document = SuperColliderScoreCodec
        .create(
            &sequential_score(),
            complement(),
            TranslationPolicy::default(),
        )
        .expect("construct finite score");
    let source = format!(
        "{}\nextraState = 1;\n",
        document.text_source().expect("text")
    );
    let error = SuperColliderScoreCodec
        .project(&ScoreDocument::new(
            Language::SuperCollider,
            source,
            document.complement,
        ))
        .expect_err("opaque top-level program state must not disappear on score edits");
    assert!(matches!(error, ScoreRouteError::UnsupportedSource { .. }));

    let document = SuperColliderScoreCodec
        .create(
            &sequential_score(),
            complement(),
            TranslationPolicy::default(),
        )
        .expect("construct finite score");
    let source = document
        .text_source()
        .expect("text")
        .replacen(".play ;", ".play.trace ;", 1);
    let error = SuperColliderScoreCodec
        .project(&ScoreDocument::new(
            Language::SuperCollider,
            source,
            document.complement,
        ))
        .expect_err("unselected method calls must not disappear");
    assert!(matches!(error, ScoreRouteError::UnsupportedSource { .. }));

    let document = SuperColliderScoreCodec
        .create(
            &sequential_score(),
            complement(),
            TranslationPolicy::default(),
        )
        .expect("construct finite score");
    let source = document
        .text_source()
        .expect("text")
        .replacen(" .tempo =", " .tempo +", 1);
    let error = SuperColliderScoreCodec
        .project(&ScoreDocument::new(
            Language::SuperCollider,
            source,
            document.complement,
        ))
        .expect_err("a tempo expression must assign the clock");
    assert!(matches!(error, ScoreRouteError::UnsupportedSource { .. }));
}

#[test]
fn neume_source_subset_is_constructible_and_preserves_native_drum_channels() {
    let hierarchical = ScoreDocument::new(
        Language::Neume,
        "@bpm 120\nvoice lead on synth = \"[c4 d4] e4\"\n",
        ScoreComplement::default(),
    );
    assert!(matches!(
        NeumeScoreCodec.project(&hierarchical),
        Err(ScoreRouteError::UnsupportedSource { .. })
    ));

    let drums = ScoreDocument::new(
        Language::Neume,
        "@bpm 120\nvoice kick on drums = \"bd ~ bd ~\"\n",
        ScoreComplement::default(),
    );
    let projection = NeumeScoreCodec
        .project(&drums)
        .expect("project native drums");
    assert_eq!(projection.focus.sections[0].voices[0].channel, 9);
    assert!(
        projection.focus.sections[0].voices[0]
            .pattern
            .events()
            .iter()
            .all(|event| event.event.channel() == 9)
    );
}

#[test]
fn registry_exposes_only_real_score_capabilities() {
    for language in [
        Language::Neume,
        Language::Lilypond,
        Language::Abc,
        Language::MusicXml,
        Language::Smf,
        Language::Csound,
        Language::SuperCollider,
    ] {
        assert!(
            score_codec(language).is_some(),
            "missing {language:?} score codec"
        );
    }
    for language in [Language::TidalMini, Language::Tidal, Language::Scl] {
        assert!(
            score_codec(language).is_none(),
            "false {language:?} score claim"
        );
    }

    let source = CsoundScoreCodec
        .create(
            &sequential_score(),
            complement(),
            TranslationPolicy::default(),
        )
        .expect("construct source");
    assert!(matches!(
        translate_score(&source, Language::TidalMini, TranslationPolicy::default()),
        Err(ScoreRouteError::UnsupportedRoute {
            language: Language::TidalMini,
            capability: "annotated score"
        })
    ));
}

#[test]
fn generic_route_composes_csound_smf_and_supercollider_without_a_pair_hub() {
    let mut focus = sequential_score();
    focus.bpm = 120.0;
    let policy = TranslationPolicy::default();
    let csound = CsoundScoreCodec
        .create(&focus, complement(), policy)
        .expect("construct Csound");
    let smf = translate_score(&csound, Language::Smf, policy).expect("Csound to SMF");
    assert!(
        smf.document.source.as_text().is_none(),
        "SMF carrier stays binary"
    );
    let sc = translate_score(&smf.document, Language::SuperCollider, policy)
        .expect("SMF to SuperCollider");
    assert_eq!(
        SuperColliderScoreCodec
            .project(&sc.document)
            .expect("project composed route")
            .focus,
        focus
    );

    let identity = translate_score(&csound, Language::Csound, policy).expect("identity route");
    assert_eq!(identity.document.source, csound.source);
}

#[test]
fn neume_constructor_uses_visible_multibar_patterns_and_projects_native_edits() {
    let focus = neume_grid_score();
    let codec = NeumeScoreCodec;
    let document = codec
        .create(&focus, complement(), TranslationPolicy::default())
        .expect("construct Neume score");
    let source = document.text_source().expect("text");
    assert!(source.contains("@bpm 101.5"));
    assert!(source.contains("@meter 3/4"));
    assert!(source.contains("voice melody on synth = pattern ["));
    assert_eq!(
        codec.project(&document).expect("project Neume").focus,
        focus
    );

    let edited = source.replacen("c4", "cs4", 1);
    assert_ne!(edited, source);
    let edited = ScoreDocument::new(Language::Neume, edited, document.complement);
    let projected = codec.project(&edited).expect("project native pitch edit");
    assert_eq!(
        projected.focus.sections[0].voices[0].pattern.events()[0]
            .event
            .pitch(),
        61
    );
}

#[test]
fn neume_score_composes_with_engine_targets_and_preserves_native_source_on_get_put() {
    let focus = neume_grid_score();
    let policy = TranslationPolicy::default();
    let neume = NeumeScoreCodec
        .create(&focus, complement(), policy)
        .expect("construct Neume");
    let projection = NeumeScoreCodec.project(&neume).expect("project Neume");
    let unchanged = NeumeScoreCodec
        .put(&neume, &projection, policy)
        .expect("GetPut Neume");
    assert_eq!(unchanged.source, neume.source);

    let csound = translate_score(&neume, Language::Csound, policy).expect("Neume to Csound");
    let round_trip =
        translate_score(&csound.document, Language::Neume, policy).expect("Csound to Neume");
    assert_eq!(
        NeumeScoreCodec
            .project(&round_trip.document)
            .expect("project translated Neume")
            .focus,
        focus
    );
}

#[test]
fn neume_score_obeys_put_get_put_put_and_all_rest_voice_laws() {
    let focus = neume_grid_score();
    let policy = TranslationPolicy::default();
    let codec = NeumeScoreCodec;
    let original = codec
        .create(&focus, complement(), policy)
        .expect("construct Neume");

    let mut first_edit = codec.project(&original).expect("project original");
    let first_voice = &mut first_edit.focus.sections[0].voices[0];
    let mut first_events = first_voice.pattern.events().to_vec();
    first_events[0] = note(0, EIGHTH, 61, 100, 1);
    first_voice.pattern = Pattern::from_events(first_events, first_voice.pattern.name.clone());
    let first = codec
        .put(&original, &first_edit, policy)
        .expect("first put");
    assert_eq!(
        codec.project(&first).expect("project first put").focus,
        first_edit.focus,
        "PutGet recovers the replacement focus"
    );

    let mut second_edit = codec.project(&first).expect("project first put");
    let second_voice = &mut second_edit.focus.sections[0].voices[0];
    let mut second_events = second_voice.pattern.events().to_vec();
    second_events[0] = note(0, EIGHTH, 63, 100, 1);
    second_voice.pattern = Pattern::from_events(second_events, second_voice.pattern.name.clone());
    let sequential = codec
        .put(&first, &second_edit, policy)
        .expect("sequential second put");
    let direct = codec
        .put(&original, &second_edit, policy)
        .expect("direct second put");
    assert_eq!(sequential.source, direct.source, "PutPut is deterministic");

    let mut all_rest = focus;
    all_rest.sections[0].voices[0].pattern = Pattern::from_events(Vec::new(), "melody-pattern");
    let all_rest_document = codec
        .create(&all_rest, complement(), policy)
        .expect("construct an all-rest voice");
    assert_eq!(
        codec
            .project(&all_rest_document)
            .expect("project an all-rest voice")
            .focus,
        all_rest
    );
}

#[test]
fn neume_score_rejects_nonuniform_events_and_non_score_program_statements() {
    assert!(matches!(
        NeumeScoreCodec.create(
            &sequential_score(),
            complement(),
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));

    let source = "@bpm 120\nvoice lead on synth = \"c4 ~\" |> rev\n";
    assert!(matches!(
        NeumeScoreCodec.project(&ScoreDocument::new(
            Language::Neume,
            source,
            ScoreComplement::default()
        )),
        Err(ScoreRouteError::UnsupportedSource { .. })
    ));
}
