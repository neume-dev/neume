//! Focused smoke coverage for the DSL activation examples.
//!
//! Keep this list table-driven: each newly activated surface should have one
//! small example here in addition to the broad example-drift checks.

use std::path::PathBuf;

use neume_dsl::{parse, schedule};

#[path = "support/tonal_boundary.rs"]
mod tonal_boundary;

const ACTIVATION_EXAMPLES: &[&str] = &[
    "aksak.neu",
    "clave.neu",
    "colotomy.neu",
    "euclid_5_16.neu",
    "gamaka.neu",
    "gis_walk.neu",
    "groove_dilla.neu",
    "irama.neu",
    "kotekan.neu",
    "modal_dorian.neu",
    "modal_rast.neu",
    "modal_yaman.neu",
    "objective_contour.neu",
    "piano_phase.neu",
    "refinement_chain.neu",
    "row.neu",
    "row_24edo.neu",
    "solve.neu",
    "theka_teental.neu",
    "walking_bass.neu",
];

fn examples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

#[test]
fn every_activation_example_parses_and_schedules() {
    let examples = examples_dir();
    let mut failures = Vec::new();

    for fixture in ACTIVATION_EXAMPLES {
        let path = examples.join(fixture);
        let result = std::fs::read_to_string(&path)
            .map_err(|error| format!("read: {error}"))
            .and_then(|source| parse(&source).map_err(|error| format!("parse: {error}")))
            .and_then(|program| {
                if *fixture == "gis_walk.neu" {
                    tonal_boundary::schedule(&program)
                } else {
                    schedule(&program).map_err(|error| format!("schedule: {error}"))
                }
            });
        if let Err(error) = result {
            failures.push(format!("{fixture}: {error}"));
        }
    }

    assert!(
        failures.is_empty(),
        "activation example failures:\n{}",
        failures.join("\n")
    );
}
