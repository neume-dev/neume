//! Read-only projections for structural inspection.
//!
//! The TUI never edits a [`MusicalRegion`], [`Analysis`], or
//! [`RealizationResult`] through this module.  It copies only stable
//! identities and display metadata into a frame-friendly projection, while
//! live highlighting is recomputed from the canonical region support.

use neume_realize::{
    DerivationInspectionProjection, RealizationResult, RealizationResultInspectionProjection,
    project_derivation,
};
use neume_structure::{
    Analysis, AnalysisInspectionProjection, DiagramId, RegionId, RegionSupport, project_analyses,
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

/// Frame-friendly structural projection owned by the UI thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StructureViewState {
    pane: StructurePane,
    regions: Vec<RegionView>,
    analyses: Vec<AnalysisInspectionProjection>,
    derivation: Vec<DerivationInspectionProjection>,
    realization: Option<RealizationResultInspectionProjection>,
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
        self.analyses = project_analyses(analyses);
        self.derivation = realization.map_or_else(Vec::new, project_derivation);
        self.realization = realization.map(RealizationResultInspectionProjection::from);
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
    pub fn analyses(&self) -> &[AnalysisInspectionProjection] {
        &self.analyses
    }

    /// Immutable transformation path.
    #[must_use]
    pub fn derivation(&self) -> &[DerivationInspectionProjection] {
        &self.derivation
    }

    /// Selected concrete result, when realization has run.
    #[must_use]
    pub const fn realization(&self) -> Option<&RealizationResultInspectionProjection> {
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
