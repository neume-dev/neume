//! Executable code for the continuous pitch gesture tutorial.

use neume_core::{
    MidiEvent, MidiPitchScope, Pattern, PitchBendRange, PitchGesture, PitchGestureApproximation,
    PitchGestureCurve, PitchGestureTargetKind, PitchRangeOverflow,
};
use neume_output::{
    MidiMetadata, MidiPitchGestureOptions, MpePitchGestureOptions,
    realize_mpe_gestures_with_options, write_midi_with_metadata_and_gestures,
};
use neume_synth::DefaultSynth;

const CONTINUOUS_GLIDE: &str =
    include_str!("../../../examples/book/pitch-gesture/continuous-glide.neu");

// ANCHOR: pitch_gesture_carrier
fn continuous_glide() -> PitchGesture {
    PitchGesture::new(
        0,
        3_840,
        0,
        60,
        PitchGestureCurve::smooth(0.0, 1.0).expect("finite glide curve"),
    )
    .expect("valid continuous glide")
}

fn approximation() -> PitchGestureApproximation {
    PitchGestureApproximation::new(32, PitchRangeOverflow::Reject)
        .expect("valid explicit approximation")
}
// ANCHOR_END: pitch_gesture_carrier

// ANCHOR: pitch_gesture_targets
#[test]
fn one_glide_realizes_for_builtin_midi_and_mpe() {
    let glide = continuous_glide();
    let note = Pattern::from_events(
        [MidiEvent::new(0, 3_840, 60, 96, 0).expect("valid host note")],
        "continuous glide",
    );
    let range = PitchBendRange::new(2.0).expect("valid bend range");

    let builtin = neume_core::PitchGestureTarget::built_in_synth(0, range)
        .expect("valid built-in synth target");
    let builtin_pitch = glide
        .realize(&builtin, approximation())
        .expect("glide fits the built-in target");
    assert_eq!(
        builtin_pitch.evidence().target_kind(),
        PitchGestureTargetKind::BuiltInSynth
    );
    assert!(!builtin_pitch.evidence().clipped());

    let mut synth = DefaultSynth::new(48_000.0);
    synth
        .set_pitch_bend_range(0, range.semitones())
        .expect("synth accepts the declared range");
    synth.note_on(0, 60, 96, 0);
    synth.pitch_bend(0, builtin_pitch.bends()[16].value(), 0);
    let mut audio = vec![0.0_f32; 512];
    synth.render_block(&mut audio, 256);
    assert!(audio.iter().any(|sample| *sample != 0.0));

    let midi_file = tempfile::NamedTempFile::new().expect("temporary MIDI file");
    let midi_evidence = write_midi_with_metadata_and_gestures(
        &note,
        std::slice::from_ref(&glide),
        MidiPitchGestureOptions {
            bend_range: range,
            scope: MidiPitchScope::IsolatedChannel,
            approximation: approximation(),
        },
        midi_file.path(),
        72.0,
        480,
        "continuous glide",
        &[],
        None,
        &MidiMetadata::default(),
    )
    .expect("ordinary MIDI realization");
    assert_eq!(
        midi_evidence[0].midi_scope(),
        Some(MidiPitchScope::IsolatedChannel)
    );
    assert!(std::fs::metadata(midi_file.path()).unwrap().len() > 0);

    let mpe_options = MpePitchGestureOptions::new([1, 2], range, approximation())
        .expect("valid lower-zone MPE capabilities");
    let mpe = realize_mpe_gestures_with_options(&note, std::slice::from_ref(&glide), &mpe_options)
        .expect("MPE realization");
    assert_eq!(mpe.notes.events()[0].channel(), 1);
    assert_eq!(mpe.evidence[0].target_kind(), PitchGestureTargetKind::Mpe);
}
// ANCHOR_END: pitch_gesture_targets

#[test]
fn book_fixture_schedules_the_complete_glide_and_evidence() {
    let program = neume_dsl::parse(CONTINUOUS_GLIDE).expect("fixture parses");
    let schedule = neume_dsl::schedule(&program).expect("fixture schedules");
    let note = &schedule.voices["continuous_glide"];
    let bends = &schedule.pitch_bends["continuous_glide"];
    let evidence = &schedule.pitch_gesture_evidence["continuous_glide"];
    assert_eq!(note.len(), 1);
    assert_eq!(evidence.len(), 1);
    assert!(bends.len() >= 3);
    assert!(bends.events().iter().any(|bend| bend.value() > 0));
    assert_eq!(bends.events().last().unwrap().value(), 0);
}

#[test]
fn invalid_capabilities_and_implicit_clipping_are_rejected() {
    assert!(PitchBendRange::new(0.0).is_err());
    assert!(PitchBendRange::new(128.0).is_err());
    assert!(
        MpePitchGestureOptions::new([1, 3], PitchBendRange::new(2.0).unwrap(), approximation(),)
            .is_err()
    );

    let wide =
        PitchGesture::new(0, 480, 0, 60, PitchGestureCurve::linear(0.0, 3.0).unwrap()).unwrap();
    let narrow = neume_core::PitchGestureTarget::midi(
        0,
        PitchBendRange::new(2.0).unwrap(),
        MidiPitchScope::ChannelWide,
    )
    .unwrap();
    assert!(wide.realize(&narrow, approximation()).is_err());
}
