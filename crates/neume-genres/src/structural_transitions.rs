//! Scoped package profiles for generic structural transitions.

use neume_core::Ease;
use neume_pattern_transform::{
    DensityStage, LeadershipCue, LeadershipCueKind, LeadershipTransition, PunctuationBehavior,
    PunctuationTransition, RoleDisposition, RoleTransition, StructuralTransition,
    StructuralTransitionError, TempoFlow, TransitionProvenance, TransitionRatio,
};

/// Profile selected by the Returning Light teaching composition.
pub const JAVANESE_RETURNING_LIGHT_PROFILE: &str = "returning_light_expansion";
/// Stable transition identity carried by evidence.
pub const JAVANESE_RETURNING_LIGHT_TRANSITION: &str =
    "central_javanese.returning_light.expansion.v1";
/// Exact teaching corpus used by the transition profile.
pub const JAVANESE_RETURNING_LIGHT_CORPUS: &str =
    "sumarsam_temporal_density.returning_light_teaching.v1";
/// Package that owns the scoped interpretation.
pub const JAVANESE_RETURNING_LIGHT_PACKAGE: &str = "org.neume.teaching.central_javanese_pathet";

/// Resolve a scoped transition profile by stable identity.
///
/// The registry returns the tradition-neutral carrier. Package-specific names,
/// sources, limits, and teaching choices remain data inside the profile.
#[must_use]
pub fn structural_transition_profile(name: &str) -> Option<StructuralTransition> {
    match name {
        JAVANESE_RETURNING_LIGHT_PROFILE => returning_light_expansion().ok(),
        _ => None,
    }
}

fn returning_light_expansion() -> Result<StructuralTransition, StructuralTransitionError> {
    StructuralTransition::new(
        JAVANESE_RETURNING_LIGHT_TRANSITION,
        3,
        2,
        TempoFlow {
            target: ratio(3, 4)?,
            curve: Ease::EaseOut,
        },
        vec![
            RoleTransition::new(
                "elaboration",
                RoleDisposition::Continue,
                vec![
                    DensityStage {
                        cycle_offset: 0,
                        level: ratio(3, 2)?,
                    },
                    DensityStage {
                        cycle_offset: 1,
                        level: ratio(2, 1)?,
                    },
                ],
            )?,
            RoleTransition::new(
                "melodic_direction",
                RoleDisposition::EnterAtStart,
                vec![DensityStage {
                    cycle_offset: 0,
                    level: TransitionRatio::one(),
                }],
            )?,
        ],
        vec![PunctuationTransition {
            logical_role: "boundary".into(),
            behavior: PunctuationBehavior::Emphasize(ratio(6, 5)?),
        }],
        LeadershipTransition::new(
            "leader",
            [
                LeadershipCue {
                    cycle_offset: 0,
                    kind: LeadershipCueKind::Initiate,
                },
                LeadershipCue {
                    cycle_offset: 2,
                    kind: LeadershipCueKind::Settle,
                },
            ],
            "neume.cyclic.capability.transition_leadership",
        )?,
        TransitionProvenance::new(
            JAVANESE_RETURNING_LIGHT_PACKAGE,
            JAVANESE_RETURNING_LIGHT_CORPUS,
            vec![
                "neume.javanese.source.sumarsam_temporal_density".into(),
                "neume.javanese.source.sumarsam_theorizing".into(),
            ],
            vec![
                "neume.javanese.limit.transition_no_irama_equivalence".into(),
                "neume.javanese.limit.transition_no_kendhang_idiom".into(),
                "neume.javanese.limit.transition_electronic_roles".into(),
            ],
        )?,
    )
}

fn ratio(numerator: u32, denominator: u32) -> Result<TransitionRatio, StructuralTransitionError> {
    TransitionRatio::new(numerator, denominator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_coordinates_every_required_dimension_under_one_identity() {
        let profile = structural_transition_profile(JAVANESE_RETURNING_LIGHT_PROFILE).unwrap();
        assert_eq!(profile.identity, JAVANESE_RETURNING_LIGHT_TRANSITION);
        assert_eq!(profile.tempo.target, ratio(3, 4).unwrap());
        assert_eq!(profile.roles.len(), 2);
        assert_eq!(profile.roles[0].density_stages.len(), 2);
        assert_eq!(profile.roles[1].disposition, RoleDisposition::EnterAtStart);
        assert_eq!(profile.punctuation.len(), 1);
        assert_eq!(profile.leadership.cues.len(), 2);
        assert_eq!(
            profile.provenance.corpus_id,
            JAVANESE_RETURNING_LIGHT_CORPUS
        );
    }

    #[test]
    fn registry_does_not_infer_unknown_transition_names() {
        assert!(structural_transition_profile("irama.dadi").is_none());
    }
}
