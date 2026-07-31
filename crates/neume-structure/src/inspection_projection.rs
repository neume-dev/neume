//! Pure inspection projections for immutable structural owners.
//!
//! These records retain owner identities and only the compact fields shared by
//! command-line and terminal inspection. They are not editable semantic
//! records and cannot be written back into an [`Analysis`](crate::Analysis).

use serde::{Deserialize, Serialize};

use crate::{Analysis, AnalysisId, AnalysisStatus, RegionId};

/// Compact owner-backed view of one contextual analysis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisInspectionProjection {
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
    /// Responsible analysis package and version.
    pub package: String,
    /// Registered analysis method.
    pub method: String,
}

impl From<&Analysis> for AnalysisInspectionProjection {
    fn from(analysis: &Analysis) -> Self {
        let provenance = analysis.provenance();
        Self {
            id: analysis.id(),
            region_id: analysis.region_id(),
            kind: analysis.kind().as_str().to_owned(),
            frame: format!("{}@{}", analysis.frame().key(), analysis.frame().revision()),
            status: analysis.status(),
            confidence: analysis
                .confidence()
                .map(|value| (value.numerator(), value.denominator())),
            package: format!(
                "{}@{}",
                provenance.package().key(),
                provenance.package().version()
            ),
            method: provenance.method().as_str().to_owned(),
        }
    }
}

/// Project analyses in canonical owner-identity order.
#[must_use]
pub fn project_analyses(analyses: &[Analysis]) -> Vec<AnalysisInspectionProjection> {
    let mut projected = analyses
        .iter()
        .map(AnalysisInspectionProjection::from)
        .collect::<Vec<_>>();
    projected.sort_by_key(|analysis| analysis.id);
    projected
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisProvenance,
        AnalysisSpec, Entity, EntityKey, EntityKind, ExtensionPayload, FiniteInterval,
        ModelContextRequirements, ModelRef, MusicalContext, MusicalDiagram, MusicalRegion,
        PackageRef, RegionSupport, TemporalContext, TheoryRef,
    };
    use crate::{DeterministicSeedPath, RelationId};

    fn analysis(kind: &str, seed: u64) -> Analysis {
        let theory = TheoryRef::new("fixture.inspection", "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "fixture.inspection.model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(seed),
        )
        .build()
        .unwrap();
        let entity = Entity::new(
            &context,
            EntityKey::new("fixture.voice").unwrap(),
            EntityKind::new("fixture.material").unwrap(),
            ExtensionPayload::new(),
        );
        let entity_id = entity.id();
        let mut builder = MusicalDiagram::builder(&context);
        builder.add_entity(entity).unwrap();
        let diagram = builder.build().unwrap();
        let region = MusicalRegion::new(
            &diagram,
            RegionSupport::Interval(FiniteInterval::new(0, 480).unwrap()),
            [entity_id],
            std::iter::empty::<RelationId>(),
        )
        .unwrap();
        Analysis::new(
            &context,
            &region,
            AnalysisSpec::new(
                AnalysisFrameRef::new("fixture.frame", "1").unwrap(),
                AnalysisKind::new(kind).unwrap(),
                ExtensionPayload::new(),
                AnalysisProvenance::new(
                    AnalysisMethod::new("fixture.method").unwrap(),
                    PackageRef::new("fixture.inspection", "1").unwrap(),
                    [],
                    ExtensionPayload::new(),
                )
                .unwrap(),
                AnalysisAuthority::Authored,
                AnalysisStatus::Descriptive,
            ),
        )
        .unwrap()
    }

    #[test]
    fn projection_is_identity_ordered_and_serialization_stable() {
        let first = analysis("fixture.first", 1);
        let second = analysis("fixture.second", 2);
        let projected = project_analyses(&[second, first]);
        assert!(projected.windows(2).all(|pair| pair[0].id < pair[1].id));

        let encoded = serde_json::to_string(&projected).unwrap();
        let decoded: Vec<AnalysisInspectionProjection> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, projected);
    }
}
