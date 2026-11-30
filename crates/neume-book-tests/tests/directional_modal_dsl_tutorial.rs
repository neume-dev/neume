//! Executable contract for the concise directional modal DSL tutorial.

use std::path::{Path, PathBuf};

use neume_core::{MidiEvent, Pattern};
use neume_dsl::{denote::denote, elaborate, parse, unparse};
use neume_output::write_midi;

const SOURCE: &str =
    include_str!("../../../examples/book/directional-yaman/pedagogical-opening.neu");

fn scheduled_study() -> neume_dsl::Schedule {
    let program = parse(SOURCE).expect("directional modal tutorial source parses");
    let root = neume_standard::standard().expect("bundled composition root builds");
    let expanded =
        elaborate(&program, root.packages()).expect("directional modal tutorial elaborates");
    assert!(
        expanded
            .canonical()
            .contains("neume.modal.transform.target_fixed_midi")
    );
    assert!(
        expanded
            .canonical()
            .contains("neume.modal.realizer.fixed_midi")
    );
    assert!(
        !denote(&program)
            .expect("directional modal tutorial denotes")
            .vertices
            .is_empty()
    );
    let formatted = unparse(&program);
    assert_eq!(
        formatted,
        unparse(&parse(&formatted).expect("canonical modal source reparses"))
    );
    root.schedule(&program)
        .expect("directional modal tutorial realizes and schedules")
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
fn directional_modal_dsl_is_referenced_and_runs_through_public_surfaces() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/15-directional-yaman"),
        &mut markdown,
    );
    for reference in [
        "examples/book/directional-yaman/01-establish-sa.neu",
        "examples/book/directional-yaman/02-dwell-on-ga.neu",
        "examples/book/directional-yaman/pedagogical-opening.neu",
    ] {
        assert!(
            markdown.contains(reference),
            "tutorial does not reference `{reference}`"
        );
    }

    let schedule = scheduled_study();
    let pattern = &schedule.voices["yaman_opening"];
    assert_eq!(pattern.events().len(), 16);
    assert_eq!(
        pattern
            .events()
            .iter()
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>(),
        [
            60, 59, 62, 64, 64, 66, 64, 66, 67, 71, 67, 64, 62, 59, 62, 60
        ]
    );
    let result = schedule.materializations["rendered"].segments()[0]
        .plan()
        .realization();
    assert_eq!(result.traces().len(), 16);
    assert_eq!(result.correspondence().branches().len(), 16);
    let inspection = neume_cli::inspect::render_provenance(
        result,
        None,
        neume_cli::inspect::InspectDetail::Expanded,
    )
    .expect("modal provenance inspects");
    for evidence in [
        "org.neume.theory.directional_modal@1.0.0",
        "tradition.hindustani.yaman.pedagogical",
        "approach.Ga.through.Re",
        "descending",
        "madhya.to.tara",
        "cadence.n.R.S",
        "discrete_positions",
    ] {
        assert!(
            inspection.contains(evidence),
            "modal inspection omitted `{evidence}`:\n{inspection}"
        );
    }
}

#[test]
#[ignore = "writes the tutorial MIDI artifact on explicit request"]
fn write_directional_modal_tutorial_midi() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = workspace.join("target/book");
    std::fs::create_dir_all(&directory).unwrap();
    let schedule = scheduled_study();
    let pattern = Pattern::from_events(
        schedule.voices["yaman_opening"].events().iter().copied(),
        "directional-yaman-opening",
    );
    let path = directory.join("directional-yaman-opening.mid");
    write_midi(
        &pattern,
        &path,
        54.0,
        480,
        "directional-yaman-opening",
        &[],
        None,
    )
    .unwrap();
    println!("wrote {}", path.display());
}
