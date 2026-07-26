//! Executable cross-theory acceptance matrix.
//!
//! The checked-in JSON is deliberately a data artifact rather than prose.
//! Each cell is backed by a runtime probe and unsupported cells name the
//! missing public seam instead of pretending every theory has the same
//! pipeline.

#![allow(missing_docs)]

#[path = "support/cross_theory/mod.rs"]
mod support;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub(crate) const SURFACES: [Surface; 10] = [
    Surface::Parse,
    Surface::Elaborate,
    Surface::Denote,
    Surface::Transform,
    Surface::Realize,
    Surface::Schedule,
    Surface::Unparse,
    Surface::Reparse,
    Surface::Render,
    Surface::Inspect,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Surface {
    Parse,
    Elaborate,
    Denote,
    Transform,
    Realize,
    Schedule,
    Unparse,
    Reparse,
    Render,
    Inspect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Supported,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Cell {
    pub surface: Surface,
    pub status: Status,
    pub evidence: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FixtureRow {
    pub id: String,
    pub classification: String,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct AcceptanceMatrix {
    version: u32,
    surfaces: Vec<Surface>,
    fixtures: Vec<FixtureRow>,
}

pub(crate) fn supported(surface: Surface, evidence: impl Into<String>) -> Cell {
    Cell {
        surface,
        status: Status::Supported,
        evidence: evidence.into(),
    }
}

pub(crate) fn unsupported(surface: Surface, missing_seam: impl Into<String>) -> Cell {
    Cell {
        surface,
        status: Status::Unsupported,
        evidence: missing_seam.into(),
    }
}

pub(crate) fn row(
    id: &str,
    classification: &str,
    cells: impl IntoIterator<Item = Cell>,
) -> FixtureRow {
    FixtureRow {
        id: id.to_owned(),
        classification: classification.to_owned(),
        cells: cells.into_iter().collect(),
    }
}

#[test]
fn every_theory_runs_every_surface_it_claims() {
    let matrix = AcceptanceMatrix {
        version: 1,
        surfaces: SURFACES.to_vec(),
        fixtures: vec![
            support::tonal_keyboard(),
            support::satb_counterpoint(),
            support::serial_row(),
            support::spectral_row(),
            support::modal_row(),
            support::cyclic_row(),
            support::external_echo(),
        ],
    };

    validate(&matrix);
    let checked_in: AcceptanceMatrix =
        serde_json::from_str(include_str!("fixtures/cross_theory_acceptance.json"))
            .expect("acceptance matrix JSON remains valid");
    assert_eq!(
        matrix, checked_in,
        "runtime evidence and checked-in machine-readable matrix diverged"
    );
}

fn validate(matrix: &AcceptanceMatrix) {
    assert_eq!(matrix.version, 1);
    assert_eq!(matrix.surfaces, SURFACES);
    let mut ids = BTreeSet::<&str>::new();
    for fixture in &matrix.fixtures {
        assert!(
            ids.insert(fixture.id.as_str()),
            "duplicate fixture {}",
            fixture.id
        );
        assert_eq!(
            fixture.cells.len(),
            SURFACES.len(),
            "{} must report every surface",
            fixture.id
        );
        for (expected, cell) in SURFACES.iter().zip(&fixture.cells) {
            assert_eq!(
                expected, &cell.surface,
                "{} reports surfaces out of canonical order",
                fixture.id
            );
            assert!(
                !cell.evidence.trim().is_empty(),
                "{} {:?} needs evidence or a missing-seam explanation",
                fixture.id,
                cell.surface
            );
        }
    }
    assert!(
        matrix
            .fixtures
            .iter()
            .flat_map(|fixture| &fixture.cells)
            .any(|cell| cell.status == Status::Unsupported),
        "the matrix must not fake universal support"
    );
    for required in [
        "tonal_keyboard",
        "satb_counterpoint",
        "pitch_class_serial",
        "ratio_spectral",
        "directional_modal",
        "cyclic_interlocking",
        "external_echo",
    ] {
        assert!(
            ids.contains(required),
            "missing contrasting fixture {required}"
        );
    }
}
