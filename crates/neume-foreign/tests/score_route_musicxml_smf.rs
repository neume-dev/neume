//! Law and capability witnesses for the MusicXML and SMF score routes.

use neume_core::{
    AnnotatedMidiEvent, Composition, Event, Meter, MidiEvent, Pattern, PitchBendEvent, Section,
    TickRange, TimelineMeter, TimelineSegment, Voice,
};
use neume_foreign::Language;
use neume_foreign::routes::{
    Fidelity, FieldDisposition, MusicXmlScoreCodec, Projection, ScoreCarrier, ScoreComplement,
    ScoreDocument, ScoreRouteError, ScoreSemanticLens, ScoreTarget, SmfScoreCodec,
    TranslationPolicy, musicxml_score_profile, smf_score_profile, translate_musicxml_to_smf,
    translate_smf_to_musicxml,
};
use neume_output::{MidiMetadata, write_midi, write_midi_with_metadata_and_bends};

fn event(start: i64, duration: i64, pitch: u8, velocity: u8, channel: u8) -> AnnotatedMidiEvent {
    AnnotatedMidiEvent::from_midi(
        MidiEvent::new(start, duration, pitch, velocity, channel).unwrap(),
    )
}

fn replace_event(
    pattern: &Pattern<AnnotatedMidiEvent>,
    index: usize,
    replacement: AnnotatedMidiEvent,
) -> Pattern<AnnotatedMidiEvent> {
    let mut events = pattern.events().to_vec();
    events[index] = replacement;
    Pattern::from_events(events, pattern.name.clone())
}

fn canonical_focus() -> Composition<AnnotatedMidiEvent> {
    let upper = Voice::new(
        "upper",
        Pattern::from_events(
            [
                event(0, 240, 60, 100, 0),
                event(0, 240, 64, 100, 0),
                event(480, 120, 67, 100, 0),
                event(960, 480, 69, 100, 0),
            ],
            "upper",
        ),
        0,
        "",
    );
    let lower = Voice::new(
        "lower",
        Pattern::from_events(
            [event(0, 720, 48, 100, 0), event(1200, 240, 50, 100, 0)],
            "lower",
        ),
        0,
        "",
    );
    Composition::new(
        "Route witness",
        120.0,
        Meter::standard(),
        vec![Section::new("score", 0, 1920, vec![upper, lower])],
    )
}

fn smf_native_focus() -> Composition<AnnotatedMidiEvent> {
    let mut focus = canonical_focus();
    focus.sections[0].voices[0].pattern = Pattern::from_events(
        [
            event(0, 240, 60, 91, 2),
            event(0, 240, 64, 111, 3),
            event(720, 360, 67, 72, 2),
        ],
        "upper",
    );
    focus.sections[0].voices[0].channel = 2;
    focus.timeline = TimelineMeter::from_segments([TimelineSegment::new(
        TickRange::new(960, 1920),
        Meter::standard(),
        90.0,
    )])
    .unwrap();
    focus
}

fn musicxml_document() -> ScoreDocument {
    MusicXmlScoreCodec
        .create(
            &canonical_focus(),
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap()
}

fn smf_document() -> ScoreDocument {
    SmfScoreCodec
        .create(
            &smf_native_focus(),
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap()
}

#[test]
fn profiles_state_text_binary_and_truthful_capabilities() {
    let xml = musicxml_score_profile();
    let smf = smf_score_profile();
    assert_eq!(xml.carrier, ScoreCarrier::Text);
    assert_eq!(smf.carrier, ScoreCarrier::Binary);
    assert!(xml.native.contains(&"rests"));
    assert!(xml.normalized.contains(&"velocity"));
    assert!(xml.rejected.contains(&"timeline"));
    assert!(smf.native.contains(&"tempo.timeline"));
    assert!(smf.native.contains(&"channel"));
    assert!(smf.rejected.contains(&"meter.timeline"));
}

#[test]
fn concrete_carriers_are_not_interchangeable() {
    let text_as_smf = ScoreDocument::new(Language::Smf, "not binary", ScoreComplement::default());
    assert!(matches!(
        SmfScoreCodec.project(&text_as_smf),
        Err(ScoreRouteError::WrongCarrier {
            expected: "binary",
            ..
        })
    ));
    let binary_as_xml = ScoreDocument::binary(
        Language::MusicXml,
        b"not text".to_vec(),
        ScoreComplement::default(),
    );
    assert!(matches!(
        MusicXmlScoreCodec.project(&binary_as_xml),
        Err(ScoreRouteError::WrongCarrier {
            expected: "text",
            ..
        })
    ));
}

#[test]
fn smf_import_preserves_timing_at_both_ableton_export_resolutions() {
    let import = |ppq| {
        let ticks = i64::from(ppq);
        let note = MidiEvent::new(ticks / 2, ticks * 3 / 4, 60, 100, 0).unwrap();
        let pattern = Pattern::from_events([note], "lead");
        let file = tempfile::NamedTempFile::new().unwrap();
        write_midi(
            &pattern,
            file.path(),
            120.0,
            ppq,
            "lead",
            &[],
            Some(4 * ticks),
        )
        .unwrap();
        let document = ScoreDocument::binary(
            Language::Smf,
            std::fs::read(file.path()).unwrap(),
            ScoreComplement::default(),
        );
        SmfScoreCodec.project(&document).unwrap().focus
    };
    let earlier_live = import(96);
    assert_eq!(earlier_live, import(480));
    let section = &earlier_live.sections[0];
    let note = &section.voices[0].pattern.events()[0];
    assert_eq!(section.duration_ticks, 1920);
    assert_eq!(note.start_tick(), 240);
    assert_eq!(note.duration_ticks(), 360);
}

#[test]
fn unassignable_channel_wide_bends_are_rejected_instead_of_dropped() {
    let notes = Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 0).unwrap()], "bent");
    let bends = Pattern::from_events([PitchBendEvent::new(120, 0, 1024, 0).unwrap()], "bends");
    let file = tempfile::NamedTempFile::new().unwrap();
    write_midi_with_metadata_and_bends(
        &notes,
        &bends,
        file.path(),
        120.0,
        480,
        "bent",
        &[],
        Some(480),
        &MidiMetadata::default(),
    )
    .unwrap();
    let document = ScoreDocument::binary(
        Language::Smf,
        std::fs::read(file.path()).unwrap(),
        ScoreComplement::default(),
    );
    assert!(matches!(
        SmfScoreCodec.project(&document),
        Err(ScoreRouteError::UnsupportedSource { detail, .. })
            if detail.contains("pitch bends")
    ));
}

fn assert_laws<C>(codec: C, document: &ScoreDocument)
where
    C: Copy + ScoreTarget,
{
    let projected = codec.project(document).unwrap();

    let unchanged = codec
        .put(document, &projected, TranslationPolicy::default())
        .unwrap();
    assert_eq!(unchanged.source, document.source, "GetPut changed bytes");

    let mut edited = projected.clone();
    let original_event = edited.focus.sections[0].voices[0].pattern.events()[0].clone();
    let mut replacement = original_event.clone();
    replacement.event = original_event.event.with_pitch(61);
    edited.focus.sections[0].voices[0].pattern =
        replace_event(&edited.focus.sections[0].voices[0].pattern, 0, replacement);
    let once = codec
        .put(document, &edited, TranslationPolicy::default())
        .unwrap();
    assert_eq!(
        codec.project(&once).unwrap().focus,
        edited.focus,
        "PutGet lost a native edit"
    );

    let mut edited_again = edited.clone();
    let original_event = edited_again.focus.sections[0].voices[1].pattern.events()[0].clone();
    let mut replacement = original_event.clone();
    replacement.event = original_event.event.with_pitch(47);
    edited_again.focus.sections[0].voices[1].pattern = replace_event(
        &edited_again.focus.sections[0].voices[1].pattern,
        0,
        replacement,
    );
    let sequential = codec
        .put(&once, &edited_again, TranslationPolicy::default())
        .unwrap();
    let direct = codec
        .put(document, &edited_again, TranslationPolicy::default())
        .unwrap();
    assert_eq!(sequential.source, direct.source, "PutPut is not canonical");

    let first = codec
        .create(
            &projected.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    let second = codec
        .create(
            &projected.focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    assert_eq!(
        first.source, second.source,
        "constructor is nondeterministic"
    );
    assert_eq!(codec.project(&first).unwrap().focus, projected.focus);
}

#[test]
fn musicxml_witness_satisfies_score_laws() {
    assert_laws(MusicXmlScoreCodec, &musicxml_document());
}

#[test]
fn smf_witness_satisfies_score_laws() {
    assert_laws(SmfScoreCodec, &smf_document());
}

#[test]
fn musicxml_to_smf_is_bona_fide_and_preserves_semantics() {
    let source = musicxml_document();
    let source_focus = MusicXmlScoreCodec.project(&source).unwrap().focus;
    let translated = translate_musicxml_to_smf(
        &source,
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap();
    assert_eq!(translated.document.language, Language::Smf);
    assert!(
        translated
            .document
            .binary_source()
            .unwrap()
            .starts_with(b"MThd")
    );
    assert_eq!(
        SmfScoreCodec.project(&translated.document).unwrap().focus,
        source_focus
    );
    assert!(
        translated
            .plan
            .fields
            .iter()
            .any(|field| field.field == "channel" && field.disposition == FieldDisposition::Native)
    );
}

#[test]
fn smf_to_musicxml_is_bona_fide_for_shared_subset() {
    let source = SmfScoreCodec
        .create(
            &canonical_focus(),
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    let source_focus = SmfScoreCodec.project(&source).unwrap().focus;
    let translated = translate_smf_to_musicxml(
        &source,
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap();
    let xml = translated.document.text_source().unwrap();
    assert!(xml.contains("<score-partwise"));
    assert!(xml.contains("<chord/>"));
    assert!(xml.contains("<rest/>"));
    assert_eq!(
        MusicXmlScoreCodec
            .project(&translated.document)
            .unwrap()
            .focus,
        source_focus
    );
}

#[test]
fn smf_native_tempo_channel_velocity_and_silent_extent_round_trip() {
    let focus = smf_native_focus();
    let document = SmfScoreCodec
        .create(
            &focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    let projected = SmfScoreCodec.project(&document).unwrap().focus;
    let mut normalized = focus.clone();
    normalized.timeline = TimelineMeter::from_segments([TimelineSegment::new(
        TickRange::new(960, 1920),
        Meter::standard(),
        60_000_000.0 / 666_666.0,
    )])
    .unwrap();
    assert_eq!(projected, normalized);
    assert_eq!(projected.sections[0].duration_ticks, 1920);
    assert!((projected.timeline.at(1000).unwrap().bpm - 90.0).abs() < 0.001);
    assert_eq!(
        projected.sections[0].voices[0].pattern.events()[0]
            .event
            .velocity(),
        91
    );
    assert_eq!(
        projected.sections[0].voices[0].pattern.events()[1]
            .event
            .channel(),
        3
    );
}

#[test]
fn musicxml_meter_chords_rests_and_unequal_durations_round_trip() {
    let mut focus = canonical_focus();
    focus.meter = Meter::new(3, 4);
    focus.sections[0].duration_ticks = 1440;
    focus.sections[0].voices[0].pattern = Pattern::from_events(
        [
            event(0, 120, 60, 100, 0),
            event(0, 360, 64, 100, 0),
            event(480, 240, 67, 100, 0),
        ],
        "upper",
    );
    focus.sections[0].voices[1].pattern =
        Pattern::from_events([event(240, 720, 48, 100, 0)], "lower");
    let document = MusicXmlScoreCodec
        .create(
            &focus,
            ScoreComplement::default(),
            TranslationPolicy::default(),
        )
        .unwrap();
    assert_eq!(MusicXmlScoreCodec.project(&document).unwrap().focus, focus);
}

#[test]
fn default_policy_rejects_smf_performance_data_for_musicxml() {
    let source = smf_document();
    let error = translate_smf_to_musicxml(
        &source,
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        ScoreRouteError::UnsupportedFocus { field, .. }
            if field == "tempo" || field == "timeline" || field == "velocity"
    ));
}

#[test]
fn explicit_loss_policy_reports_every_noncanonical_musicxml_field() {
    let source = smf_document();
    let translated = translate_smf_to_musicxml(
        &source,
        ScoreComplement::default(),
        TranslationPolicy { allow_lossy: true },
    )
    .unwrap();
    assert_eq!(translated.plan.fidelity, Fidelity::Lossy);
    for field in ["timeline", "velocity", "channel"] {
        assert!(translated.plan.fields.iter().any(|report| {
            report.field == field && report.disposition == FieldDisposition::Lossy
        }));
    }
    assert!(translated.plan.fields.iter().any(|report| {
        report.field == "tempo" && report.disposition == FieldDisposition::Normalized
    }));
    assert!(
        translated
            .document
            .complement
            .layouts
            .contains_key(&Language::Smf)
    );
}

#[test]
fn complements_survive_a_cross_target_round_trip() {
    let source = musicxml_document();
    let xml_bytes = source.source.clone();
    let smf = translate_musicxml_to_smf(
        &source,
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap()
    .document;
    let smf_bytes = smf.source.clone();
    let xml = translate_smf_to_musicxml(
        &smf,
        ScoreComplement::default(),
        TranslationPolicy::default(),
    )
    .unwrap()
    .document;
    assert_eq!(xml.source, xml_bytes);
    assert_eq!(
        xml.complement.layouts.get(&Language::MusicXml),
        Some(&xml_bytes)
    );
    assert_eq!(xml.complement.layouts.get(&Language::Smf), Some(&smf_bytes));
}

#[test]
fn native_put_edits_work_in_both_directions() {
    let xml = musicxml_document();
    let mut xml_projection = MusicXmlScoreCodec.project(&xml).unwrap();
    let original_event = xml_projection.focus.sections[0].voices[0].pattern.events()[2].clone();
    let mut replacement = original_event.clone();
    replacement.event = original_event.event.with_pitch(66);
    xml_projection.focus.sections[0].voices[0].pattern = replace_event(
        &xml_projection.focus.sections[0].voices[0].pattern,
        2,
        replacement,
    );
    let edited_xml = MusicXmlScoreCodec
        .put(&xml, &xml_projection, TranslationPolicy::default())
        .unwrap();
    assert_eq!(
        MusicXmlScoreCodec.project(&edited_xml).unwrap().focus,
        xml_projection.focus
    );

    let smf = smf_document();
    let mut smf_projection = SmfScoreCodec.project(&smf).unwrap();
    let original_event = smf_projection.focus.sections[0].voices[0].pattern.events()[0].clone();
    let mut replacement = original_event.clone();
    replacement.event = original_event.event.with_velocity(99);
    smf_projection.focus.sections[0].voices[0].pattern = replace_event(
        &smf_projection.focus.sections[0].voices[0].pattern,
        0,
        replacement,
    );
    let edited_smf = SmfScoreCodec
        .put(&smf, &smf_projection, TranslationPolicy::default())
        .unwrap();
    assert_eq!(
        SmfScoreCodec.project(&edited_smf).unwrap().focus,
        smf_projection.focus
    );
}

#[test]
fn replacement_projection_type_is_shared_across_text_and_binary_codecs() {
    let focus = canonical_focus();
    let projection = Projection {
        focus,
        complement: ScoreComplement::default(),
    };
    let xml = MusicXmlScoreCodec
        .create(
            &projection.focus,
            projection.complement.clone(),
            TranslationPolicy::default(),
        )
        .unwrap();
    let smf = SmfScoreCodec
        .create(
            &projection.focus,
            projection.complement,
            TranslationPolicy::default(),
        )
        .unwrap();
    assert!(xml.text_source().is_ok());
    assert!(smf.binary_source().is_ok());
}
