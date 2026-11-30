//! Correspondence-aware motion statistics.
//!
//! This module deliberately measures only explicitly related entities.
//! Simultaneous storage order, event flattening, and adjacency in a rendered
//! pattern never imply musical continuity.

use std::collections::BTreeMap;
use std::fmt;

use neume_cat::correspondence::FiniteCorrespondence;
use serde::{Deserialize, Serialize};

/// Whether a missing coordinate belongs to the source or target object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorrespondenceSide {
    /// Abstractly earlier/source object.
    Source,
    /// Abstractly later/target object.
    Target,
}

/// Failure to measure an explicit correspondence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CorrespondenceMotionError<I> {
    /// An explicitly related entity has no coordinate in its endpoint map.
    MissingCoordinate {
        /// Endpoint side.
        side: CorrespondenceSide,
        /// Entity whose package-defined coordinate is absent.
        entity: I,
    },
    /// The number of stored branches cannot be represented in the summary.
    BranchCountOverflow,
}

impl<I: fmt::Debug> fmt::Display for CorrespondenceMotionError<I> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCoordinate { side, entity } => {
                write!(
                    formatter,
                    "missing {side:?} coordinate for entity {entity:?}"
                )
            }
            Self::BranchCountOverflow => {
                formatter.write_str("correspondence branch count exceeds u64")
            }
        }
    }
}

impl<I: fmt::Debug> std::error::Error for CorrespondenceMotionError<I> {}

/// Exact motion summary over explicitly related entity pairs.
///
/// Coordinates are signed integers in a caller-declared unit. The metric
/// keeps the result exact: `mean_distance_numerator / branch_count` is the
/// mean absolute branch displacement. Entry and exit counts are reported
/// separately because assigning them a motion penalty is a policy decision.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrespondenceMotion {
    unit: String,
    branch_count: u64,
    total_absolute_distance: u128,
    maximum_absolute_distance: u128,
    continuation_count: u64,
    split_count: u64,
    merge_count: u64,
    entry_count: u64,
    exit_count: u64,
}

impl CorrespondenceMotion {
    /// Return the caller-declared coordinate unit.
    #[must_use]
    pub fn unit(&self) -> &str {
        &self.unit
    }

    /// Return the number of explicitly related pairs.
    #[must_use]
    pub const fn branch_count(&self) -> u64 {
        self.branch_count
    }

    /// Return the exact numerator of the mean absolute displacement.
    #[must_use]
    pub const fn mean_distance_numerator(&self) -> u128 {
        self.total_absolute_distance
    }

    /// Return the exact denominator of the mean absolute displacement.
    #[must_use]
    pub const fn mean_distance_denominator(&self) -> u64 {
        self.branch_count
    }

    /// Return the total absolute displacement across branches.
    #[must_use]
    pub const fn total_absolute_distance(&self) -> u128 {
        self.total_absolute_distance
    }

    /// Return the greatest absolute branch displacement.
    #[must_use]
    pub const fn maximum_absolute_distance(&self) -> u128 {
        self.maximum_absolute_distance
    }

    /// Return one-to-one continuation branches.
    #[must_use]
    pub const fn continuation_count(&self) -> u64 {
        self.continuation_count
    }

    /// Return sources related to more than one target.
    #[must_use]
    pub const fn split_count(&self) -> u64 {
        self.split_count
    }

    /// Return targets related to more than one source.
    #[must_use]
    pub const fn merge_count(&self) -> u64 {
        self.merge_count
    }

    /// Return target entities without predecessors.
    #[must_use]
    pub const fn entry_count(&self) -> u64 {
        self.entry_count
    }

    /// Return source entities without successors.
    #[must_use]
    pub const fn exit_count(&self) -> u64 {
        self.exit_count
    }
}

/// Measure absolute motion only along explicit correspondence branches.
///
/// `source_coordinates` and `target_coordinates` may use any package-defined
/// integer coordinate: cents, frequency-table indices, ratio-lattice
/// exponents, staff positions, physical locations, or another declared unit.
/// The function does not interpret MIDI pitch or assume equal temperament.
///
/// # Errors
///
/// Returns [`CorrespondenceMotionError::MissingCoordinate`] for a related
/// endpoint absent from its side's coordinate map, or
/// [`CorrespondenceMotionError::BranchCountOverflow`] on an unrepresentable
/// branch count.
pub fn correspondence_motion<I, L>(
    correspondence: &FiniteCorrespondence<I, L>,
    source_coordinates: &BTreeMap<I, i64>,
    target_coordinates: &BTreeMap<I, i64>,
    unit: impl Into<String>,
) -> Result<CorrespondenceMotion, CorrespondenceMotionError<I>>
where
    I: Clone + Ord,
{
    let branch_count = u64::try_from(correspondence.branch_count())
        .map_err(|_| CorrespondenceMotionError::BranchCountOverflow)?;
    let mut total_absolute_distance = 0_u128;
    let mut maximum_absolute_distance = 0_u128;
    for (source, target, _) in correspondence.branches() {
        let source_coordinate = source_coordinates.get(source).ok_or_else(|| {
            CorrespondenceMotionError::MissingCoordinate {
                side: CorrespondenceSide::Source,
                entity: source.clone(),
            }
        })?;
        let target_coordinate = target_coordinates.get(target).ok_or_else(|| {
            CorrespondenceMotionError::MissingCoordinate {
                side: CorrespondenceSide::Target,
                entity: target.clone(),
            }
        })?;
        let distance =
            (i128::from(*target_coordinate) - i128::from(*source_coordinate)).unsigned_abs();
        total_absolute_distance = total_absolute_distance.saturating_add(distance);
        maximum_absolute_distance = maximum_absolute_distance.max(distance);
    }
    let shape = correspondence.shape();
    Ok(CorrespondenceMotion {
        unit: unit.into(),
        branch_count,
        total_absolute_distance,
        maximum_absolute_distance,
        continuation_count: u64::try_from(shape.continuations.len())
            .map_err(|_| CorrespondenceMotionError::BranchCountOverflow)?,
        split_count: u64::try_from(shape.splits.len())
            .map_err(|_| CorrespondenceMotionError::BranchCountOverflow)?,
        merge_count: u64::try_from(shape.merges.len())
            .map_err(|_| CorrespondenceMotionError::BranchCountOverflow)?,
        entry_count: u64::try_from(shape.entries.len())
            .map_err(|_| CorrespondenceMotionError::BranchCountOverflow)?,
        exit_count: u64::try_from(shape.exits.len())
            .map_err(|_| CorrespondenceMotionError::BranchCountOverflow)?,
    })
}

#[cfg(test)]
mod tests {
    use neume_cat::correspondence::{
        Branch, CorrespondenceAlgebra, EntitySet, FiniteCorrespondenceCategory, WitnessAlgebra,
    };
    use neume_cat::instances::weighted_path::Natural;
    use neume_structure::EntityId;

    use super::*;

    type Algebra = WitnessAlgebra<(), Natural>;

    fn entity(name: &str) -> EntityId {
        EntityId::from_canonical_slice(name.as_bytes())
    }

    fn relation(
        source: &[EntityId],
        target: &[EntityId],
        pairs: &[(EntityId, EntityId)],
    ) -> FiniteCorrespondence<EntityId, <Algebra as CorrespondenceAlgebra>::Label> {
        let algebra = Algebra::new();
        FiniteCorrespondenceCategory::<EntityId, Algebra>::new(algebra)
            .correspondence(
                EntitySet::new(source.iter().copied()).unwrap(),
                EntitySet::new(target.iter().copied()).unwrap(),
                pairs
                    .iter()
                    .map(|(left, right)| Branch::new(*left, *right, algebra.one())),
            )
            .unwrap()
    }

    #[test]
    fn simultaneous_storage_order_never_creates_voice_motion() {
        let soprano_a = entity("soprano-a");
        let alto_a = entity("alto-a");
        let tenor_a = entity("tenor-a");
        let soprano_b = entity("soprano-b");
        let alto_b = entity("alto-b");
        let tenor_b = entity("tenor-b");
        let correspondence = relation(
            &[soprano_a, alto_a, tenor_a],
            &[soprano_b, alto_b, tenor_b],
            &[(soprano_a, soprano_b), (alto_a, alto_b), (tenor_a, tenor_b)],
        );
        // Flattening source [60, 64, 67] then target [62, 65, 69] would also
        // count within-sonority 4, 3, 3, and 4 semitone jumps. Explicit voice
        // identity admits only 2, 1, and 2.
        let source = BTreeMap::from([(soprano_a, 60), (alto_a, 64), (tenor_a, 67)]);
        let target = BTreeMap::from([(soprano_b, 62), (alto_b, 65), (tenor_b, 69)]);
        let summary = correspondence_motion(&correspondence, &source, &target, "semitone").unwrap();
        assert_eq!(summary.branch_count(), 3);
        assert_eq!(summary.total_absolute_distance(), 5);
        assert_eq!(summary.mean_distance_numerator(), 5);
        assert_eq!(summary.mean_distance_denominator(), 3);
        assert_eq!(summary.maximum_absolute_distance(), 2);
        assert_eq!(summary.continuation_count(), 3);
        assert_eq!(summary.split_count(), 0);
        assert_eq!(summary.merge_count(), 0);
    }

    #[test]
    fn changing_cardinality_is_reported_without_inventing_motion_penalties() {
        let held = entity("held");
        let divided_a = entity("divided-a");
        let divided_b = entity("divided-b");
        let entry = entity("entry");
        let exit = entity("exit");
        let correspondence = relation(
            &[held, exit],
            &[divided_a, divided_b, entry],
            &[(held, divided_a), (held, divided_b)],
        );
        let source = BTreeMap::from([(held, 0), (exit, 100)]);
        let target = BTreeMap::from([(divided_a, -1), (divided_b, 1), (entry, 1_000)]);
        let summary = correspondence_motion(&correspondence, &source, &target, "degree").unwrap();
        assert_eq!(summary.total_absolute_distance(), 2);
        assert_eq!(summary.split_count(), 1);
        assert_eq!(summary.merge_count(), 0);
        assert_eq!(summary.entry_count(), 1);
        assert_eq!(summary.exit_count(), 1);
    }

    #[test]
    fn missing_related_coordinates_fail_on_the_exact_side_and_entity() {
        let source_id = entity("source");
        let target_id = entity("target");
        let correspondence = relation(&[source_id], &[target_id], &[(source_id, target_id)]);
        assert_eq!(
            correspondence_motion(
                &correspondence,
                &BTreeMap::from([(source_id, 1)]),
                &BTreeMap::new(),
                "ratio-step",
            ),
            Err(CorrespondenceMotionError::MissingCoordinate {
                side: CorrespondenceSide::Target,
                entity: target_id,
            })
        );
    }
}
