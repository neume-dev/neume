//! Executable cross-theory acceptance matrix.
//!
//! The checked-in JSON is deliberately a data artifact rather than prose.
//! Each cell is backed by a runtime probe. The test rejects descriptive
//! evidence unless the fixture records execution of the matching public
//! surface.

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

#[derive(Debug)]
pub(crate) struct ExecutedFixtureRow {
    row: FixtureRow,
    executed: BTreeSet<Surface>,
}

#[derive(Debug, Default)]
pub(crate) struct ExecutionLedger {
    executed: BTreeSet<Surface>,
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

pub(crate) fn row(
    id: &str,
    classification: &str,
    cells: impl IntoIterator<Item = Cell>,
) -> ExecutedFixtureRow {
    let row = FixtureRow {
        id: id.to_owned(),
        classification: classification.to_owned(),
        cells: cells.into_iter().collect(),
    };
    ExecutedFixtureRow {
        row,
        executed: BTreeSet::new(),
    }
}

impl ExecutionLedger {
    pub(crate) fn probe<T>(&mut self, surface: Surface, operation: impl FnOnce() -> T) -> T {
        assert!(
            self.executed.insert(surface),
            "surface {surface:?} was probed more than once"
        );
        operation()
    }
}

impl ExecutedFixtureRow {
    pub(crate) fn with_execution(mut self, ledger: ExecutionLedger) -> Self {
        self.executed = ledger.executed;
        self
    }

    fn validate_execution(&self) {
        let claimed = self
            .row
            .cells
            .iter()
            .filter(|cell| cell.status == Status::Supported)
            .map(|cell| cell.surface)
            .collect::<BTreeSet<_>>();
        assert_eq!(
            self.executed, claimed,
            "{} must execute exactly its supported surfaces",
            self.row.id
        );
    }

    fn into_row(self) -> FixtureRow {
        self.row
    }
}

#[test]
fn every_theory_runs_every_surface_it_claims() {
    let executed_fixtures = vec![
        support::tonal_keyboard(),
        support::satb_counterpoint(),
        support::serial_row(),
        support::spectral_row(),
        support::modal_row(),
        support::cyclic_row(),
        support::external_echo(),
    ];
    for fixture in &executed_fixtures {
        fixture.validate_execution();
    }
    let matrix = AcceptanceMatrix {
        version: 1,
        surfaces: SURFACES.to_vec(),
        fixtures: executed_fixtures
            .into_iter()
            .map(ExecutedFixtureRow::into_row)
            .collect(),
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
    assert_eq!(
        matrix.fixtures.len(),
        7,
        "matrix must contain seven fixtures"
    );
    let mut ids = BTreeSet::<&str>::new();
    let mut supported_cells = 0;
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
                "{} {:?} needs executable evidence",
                fixture.id,
                cell.surface
            );
            assert_eq!(
                cell.status,
                Status::Supported,
                "{} {:?} must be supported",
                fixture.id,
                cell.surface
            );
            supported_cells += 1;
        }
    }
    assert_eq!(
        supported_cells, 70,
        "seven fixtures across ten surfaces must provide 70 supported cells"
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
