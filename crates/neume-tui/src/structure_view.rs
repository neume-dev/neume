//! Read-only projections for structural inspection.
//!
//! The TUI never edits a [`MusicalRegion`], [`Analysis`], or
//! [`RealizationResult`] through this module.  It copies only stable
//! identities and display metadata into a frame-friendly projection, while
//! live highlighting is recomputed from the canonical region support.

use neume_realize::RealizationResult;
use neume_structure::{
    Analysis, AnalysisId, AnalysisStatus, DiagramId, RealizationId, RegionId, RegionSupport,
    TransformStepId,
};

/// Logical page shown in the composition inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StructurePane {
    /// The native source/AST outline.
    #[default]
    Outline,
    /// Canonical structural regions.
    Regions,
    /// Coexisting contextual analyses.
    Analyses,
    /// Immutable transformation/derivation path.
    Derivation,
    /// Selected concrete realization.
    Realization,
}

impl StructurePane {
    /// Move to the next page, wrapping at the end.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Outline => Self::Regions,
            Self::Regions => Self::Analyses,
            Self::Analyses => Self::Derivation,
            Self::Derivation => Self::Realization,
            Self::Realization => Self::Outline,
        }
    }

    /// Move to the previous page, wrapping at the beginning.
    #[must_use]
    pub const fn previous(self) -> Self {
        match self {
            Self::Outline => Self::Realization,
            Self::Regions => Self::Outline,
            Self::Analyses => Self::Regions,
            Self::Derivation => Self::Analyses,
            Self::Realization => Self::Derivation,
        }
    }

    /// Stable composer-facing label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Outline => "outline",
            Self::Regions => "regions",
            Self::Analyses => "analyses",
            Self::Derivation => "derivation",
            Self::Realization => "realization",
        }
    }
}

/// One read-only region row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionView {
    /// Canonical structural identity.
    pub id: RegionId,
    /// Canonical diagram being restricted.
    pub diagram_id: DiagramId,
    /// Exact temporal/hierarchical support used for live highlighting.
    pub support: RegionSupport,
    /// Number of selected stable entities.
    pub entity_count: usize,
    /// Number of selected stable relations.
    pub relation_count: usize,
}

impl RegionView {
    /// Whether this region contains the current absolute transport tick.
    #[must_use]
    pub fn is_active_at(&self, tick: i64) -> bool {
        self.support.contains_tick(tick)
    }
}

/// One contextual analysis row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalysisView {
    /// Canonical analysis identity.
    pub id: AnalysisId,
    /// Canonical subject region.
    pub region_id: RegionId,
    /// Package-defined analysis kind.
    pub kind: String,
    /// Contextual frame key and revision.
    pub frame: String,
    /// Descriptive, prescriptive, or generated status.
    pub status: AnalysisStatus,
    /// Exact optional confidence as a reduced fraction.
    pub confidence: Option<(u32, u32)>,
    /// Responsible analysis package.
    pub package: String,
    /// Registered analysis method.
    pub method: String,
}

/// One immutable transformation-path row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivationView {
    /// Canonical transform step identity.
    pub step_id: TransformStepId,
    /// Realization request being derived.
    pub request_id: RealizationId,
    /// Package that executed the structural transform.
    pub package: String,
    /// Source sort rendered from the typed transform signature.
    pub source_sort: String,
    /// Target sort rendered from the typed transform signature.
    pub target_sort: String,
    /// Number of stable input identities.
    pub input_count: usize,
    /// Number of stable output identities.
    pub output_count: usize,
}

/// Read-only summary of the selected concrete result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConcreteRealizationView {
    /// Canonical result identity.
    pub id: RealizationId,
    /// Request satisfied by this result.
    pub request_id: RealizationId,
    /// Canonical concrete diagram.
    pub diagram_id: DiagramId,
    /// Number of concrete stable entities.
    pub entity_count: usize,
    /// Number of typed assignments.
    pub assignment_count: usize,
    /// Exact reduced soft cost.
    pub cost: (u64, u64),
    /// Responsible package and version.
    pub package: String,
    /// Registered realization operation.
    pub operation: String,
}

/// Frame-friendly structural projection owned by the UI thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StructureViewState {
    pane: StructurePane,
    regions: Vec<RegionView>,
    analyses: Vec<AnalysisView>,
    derivation: Vec<DerivationView>,
    realization: Option<ConcreteRealizationView>,
}

impl StructureViewState {
    /// Current logical page.
    #[must_use]
    pub const fn pane(&self) -> StructurePane {
        self.pane
    }

    /// Select a logical page without touching canonical material or transport.
    pub const fn set_pane(&mut self, pane: StructurePane) {
        self.pane = pane;
    }

    /// Move to the next logical page.
    pub const fn next_pane(&mut self) {
        self.pane = self.pane.next();
    }

    /// Move to the previous logical page.
    pub const fn previous_pane(&mut self) {
        self.pane = self.pane.previous();
    }

    /// Replace the projection from canonical structural evidence.
    ///
    /// The selected page is deliberately retained so a background refresh
    /// cannot throw the composer back to the outline.
    pub fn refresh(
        &mut self,
        regions: &[neume_structure::MusicalRegion],
        analyses: &[Analysis],
        realization: Option<&RealizationResult>,
    ) {
        self.regions = regions
            .iter()
            .map(|region| RegionView {
                id: region.id(),
                diagram_id: region.diagram_id(),
                support: region.support().clone(),
                entity_count: region.entities().len(),
                relation_count: region.relations().len(),
            })
            .collect();
        self.analyses = analyses
            .iter()
            .map(|analysis| {
                let confidence = analysis
                    .confidence()
                    .map(|value| (value.numerator(), value.denominator()));
                let provenance = analysis.provenance();
                AnalysisView {
                    id: analysis.id(),
                    region_id: analysis.region_id(),
                    kind: analysis.kind().as_str().to_owned(),
                    frame: format!("{}@{}", analysis.frame().key(), analysis.frame().revision()),
                    status: analysis.status(),
                    confidence,
                    package: format!(
                        "{}@{}",
                        provenance.package().key(),
                        provenance.package().version()
                    ),
                    method: provenance.method().as_str().to_owned(),
                }
            })
            .collect();
        self.derivation = realization.map_or_else(Vec::new, |result| {
            result
                .derivation()
                .iter()
                .map(|node| {
                    let trace = node.trace();
                    let signature = trace.term().signature();
                    DerivationView {
                        step_id: trace.id(),
                        request_id: trace.request_id(),
                        package: format!("{}@{}", trace.package().key(), trace.package().version()),
                        source_sort: format!("{:?}", signature.source()),
                        target_sort: format!("{:?}", signature.target()),
                        input_count: trace.input_entities().len(),
                        output_count: trace.output_entities().len(),
                    }
                })
                .collect()
        });
        self.realization = realization.map(|result| {
            let quantity = result.cost().quantity();
            ConcreteRealizationView {
                id: result.id(),
                request_id: result.request_id(),
                diagram_id: result.concrete().id(),
                entity_count: result.concrete().entities().len(),
                assignment_count: result.assignments().len(),
                cost: (quantity.numerator(), quantity.denominator()),
                package: format!(
                    "{}@{}",
                    result.provenance().package().key(),
                    result.provenance().package().version()
                ),
                operation: result.provenance().operation().as_str().to_owned(),
            }
        });
    }

    /// Refresh directly from the selected results retained by a schedule.
    ///
    /// Materializations are canonically ordered by binding and position, so
    /// the first selected result is deterministic. The projection reads the
    /// retained structural evidence and never infers provenance from MIDI.
    pub fn refresh_from_schedule(&mut self, schedule: Option<&neume_dsl::Schedule>) {
        let realization = schedule
            .and_then(|schedule| schedule.materializations.values().next())
            .and_then(|materialization| materialization.segments().first())
            .map(|segment| segment.plan().realization());
        self.refresh(&[], &[], realization);
    }

    /// Canonically ordered region rows.
    #[must_use]
    pub fn regions(&self) -> &[RegionView] {
        &self.regions
    }

    /// Canonically ordered analysis rows.
    #[must_use]
    pub fn analyses(&self) -> &[AnalysisView] {
        &self.analyses
    }

    /// Immutable transformation path.
    #[must_use]
    pub fn derivation(&self) -> &[DerivationView] {
        &self.derivation
    }

    /// Selected concrete result, when realization has run.
    #[must_use]
    pub const fn realization(&self) -> Option<&ConcreteRealizationView> {
        self.realization.as_ref()
    }

    /// Active region identities for one live transport tick.
    pub fn active_regions(&self, tick: i64) -> impl Iterator<Item = RegionId> + '_ {
        self.regions
            .iter()
            .filter(move |region| region.is_active_at(tick))
            .map(|region| region.id)
    }
}
