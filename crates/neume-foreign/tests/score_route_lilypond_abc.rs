//! Laws and native notation witnesses for BRIDGE-003 phase one.

use neume_core::articulation::{Articulation, EventDecoration};
use neume_core::ticks::{Meter, WHOLE};
use neume_core::{AnnotatedMidiEvent, Event, MidiEvent, Pattern, SampleBankRef, SectionMetadata};
use neume_foreign::routes::{
    AbcScoreCodec, Fidelity, FieldDisposition, LilypondScoreCodec, Projection, ScoreComplement,
    ScoreDocument, ScoreRouteError, ScoreSemanticLens, ScoreSource, ScoreTarget, TranslationPolicy,
    translate_abc_to_lilypond, translate_lilypond_to_abc, translate_projection_to_abc,
};
use neume_foreign::{Language, Registry};

const LILYPOND_WITNESS: &str = r#"\version "2.24.0"
\tempo 4 = 96
\time 3/4
<<
  \new Voice = "lead" { r8 <c' e' g'>4.-> r4 d'8~ d'4 r8 e'8 r8 }
>>
"#;

const LILYPOND_POLYPHONIC_WITNESS: &str = r#"\version "2.24.0"
\tempo 4 = 96
\time 3/4
<<
  \new Voice = "lead" { r8 <c' e' g'>4.-> r4 d'8~ d'4 r8 e'8 r8 }
  \\
  \new Voice = "counter" { c'4 d'8 e'8 r2 c'2 }
>>
"#;

const ABC_WITNESS: &str = r"%abc-2.1
I:abc-creator Neume test
X:1
T:Neume score
M:3/4
L:1/8
Q:1/4=96
V:lead
K:C
z !accent![ceg]3 z2 | d-d2 z e z |
";

fn lilypond_document() -> ScoreDocument {
    let mut complement = ScoreComplement {
        composition_title: Some("Neume score".into()),
        ..ScoreComplement::default()
    };
    complement.voice_buses.insert("lead".into(), "synth".into());
    ScoreDocument::new(Language::Lilypond, LILYPOND_WITNESS, complement)
}

fn lilypond_polyphonic_document() -> ScoreDocument {
    ScoreDocument::new(
        Language::Lilypond,
        LILYPOND_POLYPHONIC_WITNESS,
        ScoreComplement::default(),
    )
}

fn abc_document() -> ScoreDocument {
    ScoreDocument::new(Language::Abc, ABC_WITNESS, ScoreComplement::default())
}

fn assert_witness_focus(
    projection: &Projection<neume_core::Composition<AnnotatedMidiEvent>, ScoreComplement>,
) {
    let focus = &projection.focus;
    assert_eq!(focus.title, "Neume score");
    assert!((focus.bpm - 96.0).abs() < f64::EPSILON);
    assert_eq!(focus.meter, Meter::new(3, 4));
    assert_eq!(focus.sections.len(), 1);
    let section = &focus.sections[0];
    assert_eq!(section.duration_ticks, 2 * Meter::new(3, 4).ticks_per_bar());
    assert_eq!(section.voices.len(), 1);
    assert_eq!(section.voices[0].name, "lead");
    let lead = section.voices[0].pattern.events();
    assert_eq!(lead.len(), 5);
    assert_eq!(lead[0].start_tick(), WHOLE / 8);
    assert_eq!(lead[0].duration_ticks(), 3 * WHOLE / 8);
    assert_eq!(lead[0].event.pitch(), 60);
    assert_eq!(lead[1].start_tick(), lead[0].start_tick());
    assert_eq!(lead[2].event.pitch(), 67);
    for chord_tone in &lead[..3] {
        assert!(
            chord_tone
                .decoration
                .articulations()
                .contains(&Articulation::Accent)
        );
    }
    assert_eq!(lead[3].start_tick(), 3 * WHOLE / 4);
    assert_eq!(lead[3].duration_ticks(), 3 * WHOLE / 8);
    assert!(
        lead[3]
            .decoration
            .articulations()
            .contains(&Articulation::Tie)
    );
    assert_eq!(lead[4].duration_ticks(), WHOLE / 8);
    assert!(section.duration_ticks > lead.last().unwrap().end_tick());
}

#[test]
fn lilypond_native_witness_projects_a_simultaneous_score_container() {
    let projection = LilypondScoreCodec.project(&lilypond_document()).unwrap();
    assert_witness_focus(&projection);
}

#[test]
fn lilypond_parallel_music_preserves_real_polyphony() {
    let projection = LilypondScoreCodec
        .project(&lilypond_polyphonic_document())
        .unwrap();
    assert_eq!(projection.focus.sections[0].voices.len(), 2);
    assert_eq!(projection.focus.sections[0].voices[1].name, "counter");
    let constructed = LilypondScoreCodec
        .create(
            &projection.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    let source = constructed.text_source().unwrap();
    let music = source.find("<<").unwrap();
    assert!(source[music..].contains("\\tempo 4 = 96"));
    assert!(source[music..].contains("\\time 3/4"));
    assert_eq!(source[music..].matches("\\new Voice").count(), 2);
    assert_eq!(
        LilypondScoreCodec.project(&constructed).unwrap().focus,
        projection.focus
    );
}

#[test]
fn lilypond_score_preserves_long_voices_with_mixed_octaves_and_durations() {
    for phrase in [
        "d'1 a'4 c''8 f,16 cis'''2 e'16 fis16 g'8 ",
        "d'1 a'1 c''1 f''1 d'1 a'1 c''1 f''1 ",
    ] {
        let repeated = format!("{}{}", "r1 ".repeat(32), phrase.repeat(16));
        let source = format!(
            "\\version \"2.24.0\"\n<< \\tempo 4 = 96 \\time 3/4 \\new Voice = \"lead\" {{ {repeated}}} >>\n"
        );
        let original = ScoreDocument::new(Language::Lilypond, source, ScoreComplement::default());
        let expected = LilypondScoreCodec.project(&original).unwrap();
        let rendered = LilypondScoreCodec
            .create(
                &expected.focus,
                expected.complement,
                TranslationPolicy::default(),
            )
            .unwrap();
        let recovered = LilypondScoreCodec.project(&rendered).unwrap();
        let expected = expected.focus.sections[0].voices[0].pattern.events();
        let actual = recovered.focus.sections[0].voices[0].pattern.events();
        assert_eq!(expected.len(), 128);
        assert_eq!(actual.len(), expected.len());
        for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
            assert_eq!(actual, expected, "event {index} changed during rendering");
        }
    }
}

#[test]
fn abc_native_witness_projects_the_same_single_voice_score() {
    let projection = AbcScoreCodec.project(&abc_document()).unwrap();
    assert_witness_focus(&projection);
}

#[test]
fn abc_native_title_edits_override_retained_title_state() {
    let translated = translate_lilypond_to_abc(
        &lilypond_document(),
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap()
    .document;
    let edited_source =
        translated
            .text_source()
            .unwrap()
            .replacen("T:Neume score", "T:Edited title", 1);
    assert_ne!(edited_source, translated.text_source().unwrap());
    let edited = ScoreDocument::new(Language::Abc, edited_source, translated.complement);
    let projection = AbcScoreCodec.project(&edited).unwrap();
    assert_eq!(projection.focus.title, "Edited title");
    assert_eq!(
        projection.complement.composition_title.as_deref(),
        Some("Edited title")
    );
}

#[test]
fn lilypond_to_abc_is_bona_fide_native_translation_with_structural_bars() {
    let translated = translate_lilypond_to_abc(
        &lilypond_document(),
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap();
    assert_eq!(
        translated.plan.fidelity,
        Fidelity::NormalizedSemanticWithRetainedComplement
    );
    let source = translated.document.text_source().unwrap();
    assert!(source.contains("I:abc-creator Neume"));
    assert!(source.contains("V:lead"));
    assert!(source.contains("!accent!"));
    assert!(source.matches('|').count() >= 2);
    assert!(!source.contains("@neume voice"));
    let native_ast = Registry::global()
        .parse(
            Language::Abc,
            translated.document.source.as_bytes(),
            "translated.abc",
        )
        .unwrap();
    assert!(
        native_ast
            .vertices
            .values()
            .any(|vertex| vertex.kind.as_ref() == "open_chord")
    );
    assert_eq!(
        native_ast
            .vertices
            .values()
            .filter(|vertex| vertex.kind.as_ref() == "chord_note")
            .count(),
        3
    );
    assert!(
        native_ast
            .vertices
            .values()
            .all(|vertex| vertex.kind.as_ref() != "ERROR")
    );
    let target = AbcScoreCodec.project(&translated.document).unwrap();
    assert_witness_focus(&target);
    assert_eq!(
        target
            .complement
            .voice_buses
            .get("lead")
            .map(String::as_str),
        Some("synth")
    );
}

#[test]
fn abc_to_lilypond_is_bona_fide_native_translation() {
    let translated = translate_abc_to_lilypond(
        &abc_document(),
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap();
    let source = translated.document.text_source().unwrap();
    assert!(source.contains("<<"));
    assert!(source.contains('<'));
    assert!(source.contains("\\time"));
    assert!(source.contains('~'));
    assert_witness_focus(&LilypondScoreCodec.project(&translated.document).unwrap());
}

fn assert_score_laws<C>(codec: C, document: &ScoreDocument)
where
    C: ScoreTarget + Copy,
{
    let projected = codec.project(document).unwrap();
    let unchanged = codec
        .put(document, &projected, TranslationPolicy::default())
        .unwrap();
    assert_eq!(unchanged.source, document.source, "GetPut changed bytes");

    let mut edited = projected.clone();
    let voice = &mut edited.focus.sections[0].voices[0];
    let mut events = voice.pattern.events().to_vec();
    events[0].event = MidiEvent::new(
        events[0].start_tick(),
        events[0].duration_ticks(),
        62,
        events[0].event.velocity(),
        events[0].event.channel(),
    )
    .unwrap();
    voice.pattern = Pattern::from_events(events, voice.name.clone());
    let once = codec
        .put(document, &edited, TranslationPolicy::default())
        .unwrap();
    assert_eq!(codec.project(&once).unwrap().focus, edited.focus);

    let mut second_edit = edited;
    second_edit.focus.bpm = 108.0;
    let sequential = codec
        .put(&once, &second_edit, TranslationPolicy::default())
        .unwrap();
    let direct = codec
        .put(document, &second_edit, TranslationPolicy::default())
        .unwrap();
    assert_eq!(sequential.source, direct.source, "PutPut is not canonical");

    let constructed = codec
        .create(
            &projected.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    assert_eq!(codec.project(&constructed).unwrap().focus, projected.focus);
    let deterministic = codec
        .create(
            &projected.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    assert_eq!(constructed.source, deterministic.source);
}

#[test]
fn score_codecs_obey_getput_putget_putput_and_constructor_laws() {
    assert_score_laws(LilypondScoreCodec, &lilypond_document());
    assert_score_laws(LilypondScoreCodec, &lilypond_polyphonic_document());
    assert_score_laws(AbcScoreCodec, &abc_document());
}

#[test]
fn cross_target_commutation_and_identity_stability_hold() {
    let source = LilypondScoreCodec.project(&lilypond_document()).unwrap();
    let abc = AbcScoreCodec
        .create(
            &source.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    let abc_focus = AbcScoreCodec.project(&abc).unwrap();
    let lilypond = LilypondScoreCodec
        .create(
            &abc_focus.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    let recovered = LilypondScoreCodec.project(&lilypond).unwrap();
    assert_eq!(recovered.focus, source.focus);
    assert_eq!(recovered.focus.sections[0].voices[0].name, "lead");
}

#[test]
fn per_language_layouts_survive_lilypond_abc_lilypond_composition() {
    let abc = translate_lilypond_to_abc(
        &lilypond_document(),
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap()
    .document;
    let abc_layout = abc.source.clone();
    let lilypond = translate_abc_to_lilypond(
        &abc,
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap()
    .document;
    assert_eq!(lilypond.source, ScoreSource::text(LILYPOND_WITNESS));
    assert_eq!(
        lilypond.complement.layouts.get(&Language::Lilypond),
        Some(&ScoreSource::text(LILYPOND_WITNESS))
    );
    assert_eq!(
        lilypond.complement.layouts.get(&Language::Abc),
        Some(&abc_layout)
    );
}

#[test]
fn focus_replacement_clears_stale_metadata_routing_and_voice_identity() {
    let metadata = SectionMetadata {
        title: Some("obsolete".into()),
        ..SectionMetadata::default()
    };
    let mut document = lilypond_document();
    document.complement.composition_metadata = Some(metadata.clone());
    document.complement.section_name = Some("obsolete section".into());
    document.complement.section_metadata = Some(metadata);
    document.complement.voice_channels.insert("lead".into(), 9);
    document
        .complement
        .voice_buses
        .insert("lead".into(), "obsolete_bus".into());
    document
        .complement
        .voice_roles
        .insert("lead".into(), "obsolete".into());

    let mut replacement = LilypondScoreCodec.project(&document).unwrap();
    replacement.focus.title.clear();
    replacement.focus.metadata = SectionMetadata::default();
    let section = &mut replacement.focus.sections[0];
    section.name = "score".into();
    section.metadata = SectionMetadata::default();
    section.voices[0].name = "renamed".into();
    section.voices[0].channel = 0;
    section.voices[0].role.clear();
    section.voices[0].pattern.name = "renamed".into();

    let updated = LilypondScoreCodec
        .put(&document, &replacement, TranslationPolicy::default())
        .unwrap();
    let recovered = LilypondScoreCodec.project(&updated).unwrap();
    assert_eq!(recovered.focus, replacement.focus);
    assert_eq!(updated.complement.composition_title, None);
    assert_eq!(updated.complement.composition_metadata, None);
    assert_eq!(updated.complement.section_name, None);
    assert_eq!(updated.complement.section_metadata, None);
    assert!(!updated.complement.voice_channels.contains_key("lead"));
    assert!(!updated.complement.voice_buses.contains_key("lead"));
    assert_eq!(updated.complement.voice_channels.get("renamed"), Some(&0));
    assert!(updated.complement.voice_roles.is_empty());
}

#[test]
fn every_route_field_classification_is_explicit_and_honest() {
    let translated = translate_lilypond_to_abc(
        &lilypond_document(),
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap();
    let required = [
        "tempo",
        "meter",
        "voice.identity",
        "polyphony",
        "pitch.height",
        "pitch.spelling",
        "timing",
        "silent_extent",
        "velocity",
        "channel",
        "articulation.accent",
        "articulation.tie",
        "composition.title",
        "metadata.other",
        "routing.bus",
        "layout",
    ];
    for field in required {
        assert!(
            translated
                .plan
                .fields
                .iter()
                .any(|report| report.field == field),
            "missing field classification for {field}"
        );
    }
    assert!(translated.plan.fields.iter().any(|report| {
        report.field == "pitch.spelling" && report.disposition == FieldDisposition::Normalized
    }));
    assert!(translated.plan.fields.iter().all(|report| {
        matches!(
            report.disposition,
            FieldDisposition::Native
                | FieldDisposition::Normalized
                | FieldDisposition::Retained
                | FieldDisposition::Rejected
                | FieldDisposition::Lossy
        )
    }));
    assert!(
        translated
            .plan
            .fields
            .iter()
            .all(|report| { report.disposition != FieldDisposition::Rejected })
    );
}

#[test]
fn unsupported_sample_is_rejected_and_loss_is_reported_before_construction() {
    let mut projection = LilypondScoreCodec.project(&lilypond_document()).unwrap();
    let voice = &mut projection.focus.sections[0].voices[0];
    let mut events = voice.pattern.events().to_vec();
    events[0].sample = Some(SampleBankRef::new("dirt-samples", "bd"));
    voice.pattern = Pattern::from_events(events, voice.name.clone());
    assert!(matches!(
        AbcScoreCodec.create(
            &projection.focus,
            ScoreComplement::default(),
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { field, .. }) if field.ends_with(".sample")
    ));
    let translated = translate_projection_to_abc(
        Language::Lilypond,
        &projection,
        ScoreComplement::default(),
        TranslationPolicy { allow_lossy: true },
    )
    .unwrap();
    assert_eq!(translated.plan.fidelity, Fidelity::Lossy);
    assert!(translated.plan.fields.iter().any(|report| {
        report.field.ends_with(".sample") && report.disposition == FieldDisposition::Lossy
    }));
}

#[test]
fn abc_rejects_multiple_works_and_shared_route_rejects_polyphony() {
    let repeated = format!("{ABC_WITNESS}\n{ABC_WITNESS}");
    let error = AbcScoreCodec
        .project(&ScoreDocument::new(
            Language::Abc,
            repeated,
            ScoreComplement::default(),
        ))
        .unwrap_err();
    assert!(error.to_string().contains("separate works"), "{error}");

    let poly = LilypondScoreCodec
        .project(&lilypond_polyphonic_document())
        .unwrap();
    let error = AbcScoreCodec
        .create(
            &poly.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap_err();
    assert!(matches!(
        error,
        ScoreRouteError::UnsupportedFocus { field, .. } if field == "polyphony"
    ));
}

#[test]
fn abc_rejects_non_c_keys_and_implicit_accidental_carry() {
    for source in [
        "X:1\nT:key\nM:4/4\nL:1/8\nV:lead\nK:G\nG|\n",
        "X:1\nT:carry\nM:4/4\nL:1/8\nV:lead\nK:C\n^F F|\n",
    ] {
        let error = AbcScoreCodec
            .project(&ScoreDocument::new(
                Language::Abc,
                source,
                ScoreComplement::default(),
            ))
            .unwrap_err();
        assert!(
            error.to_string().contains("K:C")
                || error.to_string().contains("implicit accidental carry"),
            "{error}"
        );
    }
}

#[test]
fn enharmonic_spelling_is_declared_normalized_while_height_round_trips() {
    let source = ScoreDocument::new(
        Language::Lilypond,
        r#"\version "2.24.0"
\tempo 4 = 96
\time 3/4
<< \new Voice = "lead" { des'4 r2 } >>
"#,
        ScoreComplement {
            composition_title: Some("Enharmonic witness".into()),
            ..ScoreComplement::default()
        },
    );
    let translated = translate_lilypond_to_abc(
        &source,
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap();
    assert!(translated.document.text_source().unwrap().contains("^c"));
    let recovered = AbcScoreCodec.project(&translated.document).unwrap();
    assert_eq!(
        recovered.focus.sections[0].voices[0].pattern.events()[0]
            .event
            .pitch(),
        61
    );
    assert!(translated.plan.fields.iter().any(|report| {
        report.field == "pitch.spelling" && report.disposition == FieldDisposition::Normalized
    }));
}

#[test]
fn nonintegral_abc_duration_and_residual_ppq_ticks_are_rejected() {
    let source = "X:1\nT:bad\nM:4/4\nL:1/7\nV:lead\nK:C\nC|\n";
    let error = AbcScoreCodec
        .project(&ScoreDocument::new(
            Language::Abc,
            source,
            ScoreComplement::default(),
        ))
        .unwrap_err();
    assert!(error.to_string().contains("not integral"), "{error}");

    let mut projection = LilypondScoreCodec.project(&lilypond_document()).unwrap();
    let voice = &mut projection.focus.sections[0].voices[0];
    let mut events = voice.pattern.events().to_vec();
    events[0].event = MidiEvent::new(
        events[0].start_tick(),
        events[0].duration_ticks() + 1,
        events[0].event.pitch(),
        100,
        0,
    )
    .unwrap();
    voice.pattern = Pattern::from_events(events, voice.name.clone());
    let error = AbcScoreCodec
        .create(
            &projection.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap_err();
    assert!(error.to_string().contains("1/64 grid"), "{error}");
}

#[test]
fn arbitrary_shared_grid_sum_and_tied_duration_round_trip_exactly() {
    let mut projection = LilypondScoreCodec.project(&lilypond_document()).unwrap();
    let duration = 5 * WHOLE / 64;
    let voice = &mut projection.focus.sections[0].voices[0];
    let event = AnnotatedMidiEvent::new(
        MidiEvent::new(0, duration, 60, 100, 0).unwrap(),
        EventDecoration::from_articulations([Articulation::Tie]),
        None,
    );
    voice.pattern = Pattern::from_events(vec![event], voice.name.clone());
    projection.focus.sections[0].duration_ticks = duration;
    let lilypond = LilypondScoreCodec
        .create(
            &projection.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    assert_eq!(
        LilypondScoreCodec.project(&lilypond).unwrap().focus,
        projection.focus
    );
    let abc = AbcScoreCodec
        .create(
            &projection.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    assert_eq!(AbcScoreCodec.project(&abc).unwrap().focus, projection.focus);
}

#[test]
fn abc_rejects_chords_crossing_a_bar_until_native_chord_ties_exist() {
    let mut projection = LilypondScoreCodec.project(&lilypond_document()).unwrap();
    let bar = projection.focus.meter.ticks_per_bar();
    let voice = &mut projection.focus.sections[0].voices[0];
    let events = voice.pattern.events()[..3]
        .iter()
        .map(|event| {
            let mut event = event.clone();
            event.event = MidiEvent::new(0, bar + WHOLE / 8, event.event.pitch(), 100, 0).unwrap();
            event
        })
        .collect::<Vec<_>>();
    voice.pattern = Pattern::from_events(events, voice.name.clone());
    projection.focus.sections[0].duration_ticks = bar + WHOLE / 8;
    let error = AbcScoreCodec
        .create(
            &projection.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap_err();
    assert!(
        error.to_string().contains("chords crossing a bar"),
        "{error}"
    );
}

#[test]
fn abc_rejects_single_events_crossing_a_bar_until_panproto_reparses_the_tie() {
    let mut projection = LilypondScoreCodec.project(&lilypond_document()).unwrap();
    let bar = projection.focus.meter.ticks_per_bar();
    let voice = &mut projection.focus.sections[0].voices[0];
    let event = AnnotatedMidiEvent::new(
        MidiEvent::new(bar - WHOLE / 8, WHOLE / 4, 62, 100, 0).unwrap(),
        EventDecoration::from_articulations([Articulation::Tie]),
        None,
    );
    voice.pattern = Pattern::from_events(vec![event], voice.name.clone());
    projection.focus.sections[0].duration_ticks = bar + WHOLE / 8;
    let error = AbcScoreCodec
        .create(
            &projection.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap_err();
    assert!(error.to_string().contains("crossing a bar"), "{error}");
}
