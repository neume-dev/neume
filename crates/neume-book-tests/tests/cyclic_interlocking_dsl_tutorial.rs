//! Executable contract for the cyclic interlocking language tutorial.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use neume_core::Pattern;
use neume_dsl::{denote::denote, elaborate, parse, unparse};
use neume_output::write_midi;

const SOURCE: &str = include_str!("../../../examples/book/cyclic-interlocking/cycle-flower.neu");

fn scheduled_study() -> neume_dsl::Schedule {
    let program = parse(SOURCE).expect("cycle flower parses");
    let root = neume_standard::standard().expect("bundled composition root builds");
    let expanded = elaborate(&program, root.packages()).expect("cycle flower elaborates");
    assert!(
        expanded
            .canonical()
            .contains("neume.cyclic.constructor.pointed_cycle")
    );
    assert!(
        expanded
            .canonical()
            .contains("neume.cyclic.realizer.ensemble")
    );
    assert!(
        !denote(&program)
            .expect("cycle flower denotes")
            .vertices
            .is_empty()
    );
    let formatted = unparse(&program);
    assert_eq!(
        formatted,
        unparse(&parse(&formatted).expect("canonical cycle flower reparses"))
    );
    root.schedule(&program)
        .expect("cycle flower realizes and schedules")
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
fn cycle_flower_is_included_and_runs_through_every_public_surface() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/16-cyclic-interlocking"),
        &mut markdown,
    );
    for reference in [
        "examples/book/cyclic-interlocking/01-four-pulses.neu",
        "examples/book/cyclic-interlocking/02-two-densities.neu",
        "examples/book/cyclic-interlocking/03-assign-roles.neu",
        "examples/book/cyclic-interlocking/cycle-flower.neu",
    ] {
        assert!(
            markdown.contains(reference),
            "tutorial does not reference `{reference}`"
        );
    }

    let schedule = scheduled_study();
    let pattern = &schedule.voices["cycle_flower"];
    assert_eq!(pattern.events().len(), 168);
    assert_eq!(
        pattern
            .events()
            .iter()
            .filter(|event| matches!(event.channel(), 0 | 2))
            .map(|event| u32::try_from(event.start_tick().div_euclid(120).rem_euclid(16)).unwrap())
            .collect::<BTreeSet<_>>(),
        (0..16).collect()
    );
    let result = schedule.materializations["rendered"].segments()[0]
        .plan()
        .realization();
    assert_eq!(result.assignments().len(), 4);
    let inspection = result
        .concrete()
        .entities()
        .map(|entity| {
            neume_cli::inspect::render_provenance(
                result,
                Some(entity.id()),
                neume_cli::inspect::InspectDetail::Expanded,
            )
            .unwrap()
        })
        .collect::<Vec<_>>()
        .join("\n");
    for evidence in [
        "bronze-flower-source",
        "polos",
        "sangsih",
        "owned_phases",
        "cycle-gong",
        "midpoint-marker",
        "half-density",
        "maximum_parts",
        "correspondence=",
    ] {
        assert!(
            inspection.contains(evidence),
            "cyclic inspection omitted `{evidence}`:\n{inspection}"
        );
    }
}

#[test]
#[ignore = "writes the tutorial MIDI artifact on explicit request"]
fn write_cycle_flower_midi() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = workspace.join("target/book");
    std::fs::create_dir_all(&directory).unwrap();
    let schedule = scheduled_study();
    let pattern = Pattern::from_events(
        schedule.voices["cycle_flower"].events().iter().copied(),
        "cycle-flower",
    );
    let path = directory.join("cycle-flower.mid");
    write_midi(&pattern, &path, 96.0, 480, "cycle-flower", &[], None).unwrap();
    println!("wrote {}", path.display());
}
