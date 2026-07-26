//! Executable contract for the package-authored serial tutorial.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use neume_core::{MidiEvent, Pattern};
use neume_dsl::{denote::denote, elaborate, parse, unparse};
use neume_output::write_midi;

const SOURCE: &str = include_str!("../../../examples/book/serial/ordered-crossing-lines.neu");
const TUTORIAL_ANCHORS: &[&str] = &[
    "serial_carriers",
    "serial_forms",
    "serial_relations",
    "serial_targets",
    "serial_realization",
];

fn scheduled_study() -> neume_dsl::Schedule {
    let program = parse(SOURCE).expect("serial tutorial source parses");
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let expanded = elaborate(&program, root.packages()).expect("serial tutorial source elaborates");
    for operation in [
        "neume.serial.transform.series_invert",
        "neume.serial.transform.series_multiply",
        "neume.serial.transform.series_retrograde",
    ] {
        assert!(
            expanded.canonical().contains(operation),
            "expanded source omitted `{operation}`"
        );
    }
    assert!(
        !denote(&program)
            .expect("serial tutorial denotes")
            .vertices
            .is_empty()
    );
    let formatted = unparse(&program);
    assert_eq!(
        formatted,
        unparse(&parse(&formatted).expect("canonical serial source reparses"))
    );
    root.schedule(&program)
        .expect("explicit serial targets realize and schedule")
}

fn pitch_classes(pattern: &Pattern<MidiEvent>) -> Vec<u8> {
    pattern
        .events()
        .iter()
        .map(|event| event.pitch() % 12)
        .collect()
}

fn collect_markdown(root: &Path, output: &mut String) {
    let mut paths = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_markdown(&path, output);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("md") {
            output.push_str(&std::fs::read_to_string(path).unwrap());
        }
    }
}

#[test]
fn serial_tutorial_source_runs_through_every_public_surface() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/13-serial"),
        &mut markdown,
    );
    for anchor in TUTORIAL_ANCHORS {
        let include = format!("ordered-crossing-lines.neu:{anchor}}}}}");
        assert!(
            markdown.contains(&include),
            "missing include for `{anchor}`"
        );
    }

    let schedule = scheduled_study();
    assert_eq!(schedule.materializations.len(), 4);
    assert_eq!(
        pitch_classes(&schedule.voices["statement"]),
        [0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10]
    );
    assert_eq!(
        pitch_classes(&schedule.voices["answer"]),
        [3, 2, 11, 1, 8, 9, 6, 7, 0, 10, 4, 5]
    );
    assert_eq!(
        pitch_classes(&schedule.voices["development"]),
        [0, 5, 8, 10, 11, 6, 9, 4, 3, 1, 7, 2]
    );
    assert_eq!(
        pitch_classes(&schedule.voices["reprise"]),
        [10, 11, 5, 3, 8, 9, 6, 7, 2, 4, 1, 0]
    );

    let mut labels = BTreeSet::new();
    for binding in [
        "prime_events",
        "inversion_events",
        "middle_events",
        "return_events",
    ] {
        let result = schedule.materializations[binding].segments()[0]
            .plan()
            .realization();
        assert_eq!(result.traces().len(), 12);
        assert_eq!(result.correspondence().branches().len(), 12);
        let concrete = result.traces()[0].concrete_entity_id();
        let inspection = neume_cli::inspect::render_provenance(
            result,
            Some(concrete),
            neume_cli::inspect::InspectDetail::Expanded,
        )
        .expect("serial provenance inspects");
        for evidence in [
            "source_row",
            "realized_row",
            "row_form",
            "partitions",
            "ordered_position",
            "register_path",
            "event_rhythm",
        ] {
            assert!(
                inspection.contains(evidence),
                "inspection for `{binding}` omitted `{evidence}`:\n{inspection}"
            );
        }
        for label in ["P0", "I3", "M5", "R0"] {
            if inspection.contains(label) {
                labels.insert(label);
            }
        }
    }
    assert_eq!(labels, BTreeSet::from(["I3", "M5", "P0", "R0"]));

    let pattern = Pattern::from_events(
        schedule
            .voices
            .values()
            .flat_map(|voice| voice.events().iter().copied()),
        "ordered-crossing-lines",
    );
    assert_eq!(pattern.len(), 48);
    let directory = tempfile::tempdir().unwrap();
    let midi = directory.path().join("ordered-crossing-lines.mid");
    write_midi(
        &pattern,
        &midi,
        96.0,
        480,
        "ordered-crossing-lines",
        &[],
        Some(12_000),
    )
    .unwrap();
    assert!(midi.metadata().unwrap().len() > 300);
}

#[test]
#[ignore = "writes the tutorial MIDI artifact on explicit request"]
fn write_serial_tutorial_midi() {
    let schedule = scheduled_study();
    let pattern = Pattern::from_events(
        schedule
            .voices
            .values()
            .flat_map(|voice| voice.events().iter().copied()),
        "ordered-crossing-lines",
    );
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = workspace.join("target/book");
    std::fs::create_dir_all(&directory).unwrap();
    let midi = directory.join("ordered-crossing-lines.mid");
    write_midi(
        &pattern,
        &midi,
        96.0,
        480,
        "ordered-crossing-lines",
        &[],
        Some(12_000),
    )
    .unwrap();
    println!("wrote {}", midi.display());
}
