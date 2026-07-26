#![allow(missing_docs)]

use crate::{FixtureRow, Surface, row, supported, unsupported};

pub(crate) fn satb_counterpoint() -> FixtureRow {
    // The full realization probe is kept here rather than claiming support
    // from the existence of package types alone.
    let evidence = satb_spectral_runtime::run_satb();
    assert!(evidence.rendered_events >= 4);
    assert!(evidence.inspection.contains("candidate"));

    row(
        "satb_counterpoint",
        "Four-part contrapuntal realization with global voice-leading",
        [
            unsupported(
                Surface::Parse,
                "neume-genres CounterpointPlan has no PackageDefinition notation or DSL adapter",
            ),
            unsupported(
                Surface::Elaborate,
                "CounterpointPlan is a Rust API and has no generic package component contract",
            ),
            supported(
                Surface::Denote,
                "the realization request carries prescribed harmony in a canonical abstract diagram",
            ),
            unsupported(
                Surface::Transform,
                "counterpoint search is registered realization behavior, not a typed TransformRegistry primitive",
            ),
            supported(
                Surface::Realize,
                "CounterpointPlan registers candidates, hard constraints, and policies for global search",
            ),
            unsupported(
                Surface::Schedule,
                "no CounterpointPlan StructuralRealizationBoundary is installed in the DSL scheduler",
            ),
            unsupported(
                Surface::Unparse,
                "without counterpoint DSL notation there is no package source form to unparse",
            ),
            unsupported(
                Surface::Reparse,
                "without counterpoint DSL notation there is no canonical source form to reparse",
            ),
            supported(
                Surface::Render,
                "CounterpointMaterializer emits four-channel MIDI serialized through neume-output",
            ),
            supported(
                Surface::Inspect,
                "the generic candidate and provenance inspectors consume selected SATB artifacts",
            ),
        ],
    )
}

pub(crate) fn spectral_row() -> FixtureRow {
    let evidence = satb_spectral_runtime::run_spectral();
    assert_eq!(evidence.rendered_events, 3);
    assert!(evidence.inspection.contains("selected path"));

    row(
        "ratio_spectral",
        "Exact-ratio lattice sonority with explicit MIDI approximation target",
        [
            unsupported(
                Surface::Parse,
                "neume-spectral has no PackageDefinition notation or DSL adapter",
            ),
            unsupported(
                Surface::Elaborate,
                "SpectralRealizationPlan is a Rust API and has no generic package component contract",
            ),
            supported(
                Surface::Denote,
                "the spectral request carries a canonical abstract ratio-sonority diagram",
            ),
            supported(
                Surface::Transform,
                "FreeAbelian lattice realization and retuning preserve exact rational structure",
            ),
            supported(
                Surface::Realize,
                "capability-aware spectral generators select an explicit MIDI approximation candidate",
            ),
            unsupported(
                Surface::Schedule,
                "no spectral StructuralRealizationBoundary is installed in the DSL scheduler",
            ),
            unsupported(
                Surface::Unparse,
                "without spectral DSL notation there is no package source form to unparse",
            ),
            unsupported(
                Surface::Reparse,
                "without spectral DSL notation there is no canonical source form to reparse",
            ),
            supported(
                Surface::Render,
                "MidiApproximationMaterializer output serializes through neume-output",
            ),
            supported(
                Surface::Inspect,
                "generic selected-path and provenance inspectors consume spectral artifacts",
            ),
        ],
    )
}

mod satb_spectral_runtime {
    // Kept in a child module so the large set of realization carrier imports
    // cannot obscure the matrix declarations above.
    include!("satb_spectral_runtime.inc.rs");
}
