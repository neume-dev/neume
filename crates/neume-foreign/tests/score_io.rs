//! Round-trip coverage for binary scores, MusicXML, and Scala tunings.

use neume_core::{MidiEvent, Pattern};
use neume_foreign::{
    Language, Registry, StructuralFormatView, musicxml_to_pattern, scl_to_tuning, smf_to_patterns,
};
use neume_output::{MusicXmlOptions, write_midi, write_multi_voice_musicxml};

fn note(start: i64, duration: i64, pitch: u8) -> MidiEvent {
    MidiEvent::new(start, duration, pitch, 100, 0).unwrap()
}

#[test]
fn smf_roundtrip_reconstructs_the_written_pattern() {
    let source = Pattern::from_events(
        [note(0, 240, 60), note(240, 120, 64), note(480, 480, 67)],
        "roundtrip",
    );
    let file = tempfile::NamedTempFile::new().unwrap();
    write_midi(&source, file.path(), 120.0, 480, "", &[], None).unwrap();
    let bytes = std::fs::read(file.path()).unwrap();
    let schema = Registry::global()
        .parse(Language::Smf, &bytes, "roundtrip.mid")
        .unwrap();
    assert_eq!(
        Registry::global().emit(Language::Smf, &schema).unwrap(),
        bytes
    );
    let imported = smf_to_patterns(&schema).unwrap();
    assert_eq!(imported.ppq, 480);
    assert_eq!(imported.voices.len(), 1);
    assert_eq!(imported.voices[0].notes.events(), source.events());

    let checked = Registry::global()
        .structural_bridge(Language::Smf)
        .unwrap()
        .check_source(&bytes, "roundtrip.mid")
        .unwrap();
    let StructuralFormatView::Smf(view) = checked.view else {
        panic!("SMF structural bridge returned the wrong typed view");
    };
    assert_eq!(view, imported);
    assert!(checked.exact_source_bytes);
    assert!(!checked.losses.notation_limits.is_empty());
    assert!(!checked.losses.implementation_losses.is_empty());
}

#[test]
fn musicxml_roundtrip_reconstructs_parts_chords_and_tuplet_durations() {
    let upper = Pattern::from_events(
        [
            note(0, 160, 60),
            note(0, 160, 64),
            note(160, 160, 62),
            note(320, 160, 64),
        ],
        "upper",
    );
    let lower = Pattern::from_events([note(0, 480, 48), note(480, 480, 50)], "lower");
    let file = tempfile::NamedTempFile::new().unwrap();
    let options = MusicXmlOptions {
        divisions: 480,
        ppq: 480,
        ..MusicXmlOptions::default()
    };
    write_multi_voice_musicxml(
        &[("upper & bright", &upper), ("lower", &lower)],
        file.path(),
        &options,
    )
    .unwrap();
    let bytes = std::fs::read(file.path()).unwrap();
    let schema = Registry::global()
        .parse(Language::MusicXml, &bytes, "roundtrip.musicxml")
        .unwrap();
    assert_eq!(
        Registry::global()
            .emit(Language::MusicXml, &schema)
            .unwrap(),
        bytes
    );
    let imported = musicxml_to_pattern(&schema).unwrap();
    assert_eq!(imported.voices.len(), 2);
    assert_eq!(imported.voices[0].name, "upper & bright");
    assert_eq!(imported.voices[0].notes.events(), upper.events());
    assert_eq!(imported.voices[1].name, "lower");
    assert_eq!(imported.voices[1].notes.events(), lower.events());

    let checked = Registry::global()
        .structural_bridge(Language::MusicXml)
        .unwrap()
        .check_source(&bytes, "roundtrip.musicxml")
        .unwrap();
    let StructuralFormatView::MusicXml(view) = checked.view else {
        panic!("MusicXML structural bridge returned the wrong typed view");
    };
    assert_eq!(view, imported);
    assert!(checked.exact_source_bytes);
    assert!(!checked.losses.notation_limits.is_empty());
    assert!(checked.losses.implementation_losses.is_empty());
}

#[test]
fn scl_import_and_registry_section_law() {
    let source = include_bytes!("fixtures/22_unequal.scl");
    let schema = Registry::global()
        .parse(Language::Scl, source, "22_unequal.scl")
        .unwrap();
    let emitted = Registry::global().emit(Language::Scl, &schema).unwrap();
    let reparsed = Registry::global()
        .parse(Language::Scl, &emitted, "emitted.scl")
        .unwrap();
    assert_eq!(schema.vertices, reparsed.vertices);
    assert_eq!(schema.edges, reparsed.edges);
    assert_eq!(schema.constraints, reparsed.constraints);

    let tuning = scl_to_tuning(source).unwrap();
    assert_eq!(tuning.cents.len(), 22);
    assert!((tuning.cents[1] - 90.225).abs() < 1.0e-9);
    assert!((tuning.key_to_hz(tuning.base_key) - tuning.base_hz).abs() < f32::EPSILON);

    let checked = Registry::global()
        .structural_bridge(Language::Scl)
        .unwrap()
        .check_source(source, "22_unequal.scl")
        .unwrap();
    let StructuralFormatView::Scala(view) = checked.view else {
        panic!("Scala structural bridge returned the wrong typed view");
    };
    assert_eq!(view.description, "22 unequal sruti-inspired steps");
    assert_eq!(view.intervals.len(), 22);
    assert!(!checked.exact_source_bytes);
    assert!(!checked.losses.notation_limits.is_empty());
    assert!(!checked.losses.implementation_losses.is_empty());
}
