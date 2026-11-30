//! Set-class and combinatorial relationship analysis.

use crate::{OrderedSeries, PitchClassSet, SerialError, SerialOperation};
use serde::{Deserialize, Serialize};

/// One exact set-class or aggregate relationship.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetClassRelation {
    /// The right set is `Tn` of the left set.
    Transposition {
        /// Transposition amount.
        amount: u8,
    },
    /// The right set is `TnI` of the left set.
    Inversion {
        /// Pitch-class sum serving as inversion axis.
        axis: u8,
    },
    /// The sets are complements in the twelve-class universe.
    Complements,
    /// The sets share an interval-class vector but are not related by `Tn` or
    /// `TnI`.
    ZRelated,
}

/// Complete deterministic set of structural relations between two
/// pitch-class sets.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SetClassRelations {
    relations: Vec<SetClassRelation>,
    common_tones: u8,
}

impl SetClassRelations {
    /// Analyse all supported relations without privileging a root.
    #[must_use]
    pub fn between(left: PitchClassSet, right: PitchClassSet) -> Self {
        let mut relations = Vec::new();
        for amount in 0_u8..12 {
            if left.transpose(amount) == right {
                relations.push(SetClassRelation::Transposition { amount });
            }
        }
        for axis in 0_u8..12 {
            if left.invert(axis) == right {
                relations.push(SetClassRelation::Inversion { axis });
            }
        }
        if left.complement() == right {
            relations.push(SetClassRelation::Complements);
        }
        let affine_equivalent = relations.iter().any(|relation| {
            matches!(
                relation,
                SetClassRelation::Transposition { .. } | SetClassRelation::Inversion { .. }
            )
        });
        if !affine_equivalent
            && left.interval_class_vector() == right.interval_class_vector()
            && left.len() == right.len()
        {
            relations.push(SetClassRelation::ZRelated);
        }
        let common_tones = u8::try_from(left.intersection(right).len())
            .expect("a pitch-class set has at most twelve members");
        Self {
            relations,
            common_tones,
        }
    }

    /// Canonically ordered exact relations.
    #[must_use]
    pub fn relations(&self) -> &[SetClassRelation] {
        &self.relations
    }

    /// Number of shared pitch classes.
    #[must_use]
    pub const fn common_tones(&self) -> u8 {
        self.common_tones
    }

    /// Return whether any `Tn` or `TnI` equivalence exists.
    #[must_use]
    pub fn is_set_class_equivalent(&self) -> bool {
        self.relations.iter().any(|relation| {
            matches!(
                relation,
                SetClassRelation::Transposition { .. } | SetClassRelation::Inversion { .. }
            )
        })
    }
}

/// Evidence that two opening segments combine to the complete aggregate.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CombinatorialRelation {
    segment_len: usize,
    left: PitchClassSet,
    right: PitchClassSet,
    whole_series_operations: Vec<SerialOperation>,
}

impl CombinatorialRelation {
    /// Analyse two series for opening-segment combinatoriality.
    ///
    /// The two segment lengths must total twelve positions. Duplicate pitch
    /// classes therefore fail aggregate coverage rather than being silently
    /// discarded.
    pub fn between(
        left: &OrderedSeries,
        right: &OrderedSeries,
        segment_len: usize,
    ) -> Result<Self, SerialError> {
        if segment_len.saturating_mul(2) != 12 {
            return Err(SerialError::InvalidCombinatorialSegmentLength(segment_len));
        }
        if segment_len > left.len() {
            return Err(SerialError::SegmentOutOfBounds {
                segment_len,
                series_len: left.len(),
            });
        }
        if segment_len > right.len() {
            return Err(SerialError::SegmentOutOfBounds {
                segment_len,
                series_len: right.len(),
            });
        }
        let left_set = PitchClassSet::try_new(left.pitch_classes().into_iter().take(segment_len))?;
        let right_set =
            PitchClassSet::try_new(right.pitch_classes().into_iter().take(segment_len))?;
        if left_set.len() != segment_len
            || right_set.len() != segment_len
            || left_set.intersection(right_set) != PitchClassSet::empty()
            || left_set.union(right_set).len() != 12
        {
            return Err(SerialError::NotCombinatorial);
        }
        let whole_series_operations = SerialOperation::carrier()
            .into_iter()
            .filter(|operation| left.apply(*operation) == *right)
            .collect();
        Ok(Self {
            segment_len,
            left: left_set,
            right: right_set,
            whole_series_operations,
        })
    }

    /// Opening-segment length.
    #[must_use]
    pub const fn segment_len(&self) -> usize {
        self.segment_len
    }

    /// Aggregate of the left opening segment.
    #[must_use]
    pub const fn left_segment(&self) -> PitchClassSet {
        self.left
    }

    /// Aggregate of the right opening segment.
    #[must_use]
    pub const fn right_segment(&self) -> PitchClassSet {
        self.right
    }

    /// Every affine/order group element mapping the complete left series to
    /// the complete right series.
    ///
    /// This can be empty when independently authored series nevertheless have
    /// combinatorial opening segments.
    #[must_use]
    pub fn whole_series_operations(&self) -> &[SerialOperation] {
        &self.whole_series_operations
    }
}

/// One affine/order partner whose opening segment is combinatorial with a
/// source series.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CombinatorialPartner {
    operation: SerialOperation,
    series: OrderedSeries,
    relation: CombinatorialRelation,
}

impl CombinatorialPartner {
    /// Checked operation producing the partner.
    #[must_use]
    pub const fn operation(&self) -> SerialOperation {
        self.operation
    }

    /// Transformed series.
    #[must_use]
    pub const fn series(&self) -> &OrderedSeries {
        &self.series
    }

    /// Exact aggregate evidence.
    #[must_use]
    pub const fn relation(&self) -> &CombinatorialRelation {
        &self.relation
    }
}

impl OrderedSeries {
    /// Enumerate all affine/order operations producing a combinatorial opening
    /// segment.
    ///
    /// The bound is the complete 192-element checked serial-operation group;
    /// no unbounded discovery is performed.
    pub fn combinatorial_partners(
        &self,
        segment_len: usize,
    ) -> Result<Vec<CombinatorialPartner>, SerialError> {
        if segment_len.saturating_mul(2) != 12 {
            return Err(SerialError::InvalidCombinatorialSegmentLength(segment_len));
        }
        if segment_len > self.len() {
            return Err(SerialError::SegmentOutOfBounds {
                segment_len,
                series_len: self.len(),
            });
        }
        Ok(SerialOperation::carrier()
            .into_iter()
            .filter_map(|operation| {
                let series = self.apply(operation);
                CombinatorialRelation::between(self, &series, segment_len)
                    .ok()
                    .map(|relation| CombinatorialPartner {
                        operation,
                        series,
                        relation,
                    })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_class_equivalence_and_z_relation_are_distinct() {
        let major = PitchClassSet::try_new([0, 4, 7]).unwrap();
        let transposed = PitchClassSet::try_new([2, 6, 9]).unwrap();
        let relations = SetClassRelations::between(major, transposed);
        assert!(relations.is_set_class_equivalent());
        assert!(
            relations
                .relations()
                .contains(&SetClassRelation::Transposition { amount: 2 })
        );

        let z15 = PitchClassSet::try_new([0, 1, 4, 6]).unwrap();
        let z29 = PitchClassSet::try_new([0, 1, 3, 7]).unwrap();
        assert_eq!(
            SetClassRelations::between(z15, z29).relations(),
            &[SetClassRelation::ZRelated]
        );
    }

    #[test]
    fn complementary_hexachords_are_detected_with_operation_evidence() {
        let row = OrderedSeries::try_new([0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10]).unwrap();
        let partners = row.combinatorial_partners(6).unwrap();
        assert!(!partners.is_empty());
        for partner in partners {
            assert_eq!(
                partner
                    .relation()
                    .left_segment()
                    .union(partner.relation().right_segment())
                    .len(),
                12
            );
            assert_eq!(row.apply(partner.operation()), *partner.series());
        }
    }

    #[test]
    fn duplicates_and_non_half_aggregate_segments_are_rejected() {
        let duplicate = OrderedSeries::try_new([0, 0, 1, 2, 3, 4]).unwrap();
        let partner = OrderedSeries::try_new([5, 6, 7, 8, 9, 10]).unwrap();
        assert_eq!(
            CombinatorialRelation::between(&duplicate, &partner, 6),
            Err(SerialError::NotCombinatorial)
        );
        assert_eq!(
            duplicate.combinatorial_partners(5),
            Err(SerialError::InvalidCombinatorialSegmentLength(5))
        );
    }
}
