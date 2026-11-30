//! Cyclic hierarchy and capability certification for structural transitions.

use neume_pattern_transform::{
    StructuralTransition, StructuralTransitionEvidence, TransitionRatio,
};
use neume_structure::{CapabilityName, MusicalContext, TemporalContext};

use crate::{CyclicEnsemblePlan, CyclicModelError};

/// Structural evidence that a transition fits one complete cyclic plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CyclicTransitionEvidence {
    /// Shared transition identity.
    pub transition: String,
    /// Package selected by the musical context.
    pub package_id: String,
    /// Corpus retained from the transition profile.
    pub corpus_id: String,
    /// Pointed phase retained by the cycle context.
    pub cycle_anchor: u32,
    /// Absolute section boundary at which the change starts.
    pub start_cycle: u32,
    /// Ordered hierarchy densities active across the transition span.
    pub hierarchy_density_arc: Vec<TransitionRatio>,
    /// Complementary roles affected by density or participation changes.
    pub ensemble_roles: Vec<String>,
    /// Boundary roles whose punctuation behavior changes.
    pub boundary_roles: Vec<String>,
    /// Capability that authorizes leadership evidence.
    pub leadership_capability: String,
    /// Exact source keys retained from profile provenance.
    pub source_keys: Vec<String>,
    /// Exact modeling-limit keys retained from profile provenance.
    pub modeling_limit_keys: Vec<String>,
}

/// Certify a transition against cycle hierarchy, role, boundary, package, and
/// ensemble-capability structure.
///
/// Scheduling evidence can then be attached with
/// [`certify_scheduled_transition`] to prove that the same transition identity
/// and provenance reached concrete voices.
///
/// # Errors
///
/// Returns a typed error when the transition lies outside the form, begins
/// away from a section boundary, names absent roles, contradicts the hierarchy
/// density arc, selects another package, uses another pointed cycle, or lacks
/// its declared leadership capability.
pub fn certify_cyclic_transition(
    plan: &CyclicEnsemblePlan,
    transition: &StructuralTransition,
    context: &MusicalContext,
) -> Result<CyclicTransitionEvidence, CyclicTransitionError> {
    let total_cycles = plan.form().total_cycles()?;
    let end_cycle = transition
        .start_cycle
        .checked_add(transition.duration_cycles)
        .ok_or(CyclicTransitionError::TransitionSpanOverflow)?;
    if end_cycle > total_cycles {
        return Err(CyclicTransitionError::TransitionOutsideForm {
            end_cycle,
            total_cycles,
        });
    }
    let section_starts = section_starts(plan)?;
    if !section_starts.contains(&transition.start_cycle) {
        return Err(CyclicTransitionError::NotAtSectionBoundary {
            start_cycle: transition.start_cycle,
            boundaries: section_starts,
        });
    }
    let hierarchy_density_arc = (transition.start_cycle..end_cycle)
        .map(|cycle| hierarchy_density(plan, cycle))
        .collect::<Result<Vec<_>, _>>()?;
    for role in &transition.roles {
        if !plan
            .roles()
            .iter()
            .any(|known| known.name() == role.logical_role)
        {
            return Err(CyclicTransitionError::UnknownEnsembleRole {
                role: role.logical_role.clone(),
            });
        }
        for stage in &role.density_stages {
            if stage.level == TransitionRatio::one() {
                continue;
            }
            let actual = hierarchy_density_arc[stage.cycle_offset as usize];
            if stage.level != actual {
                return Err(CyclicTransitionError::DensityArcMismatch {
                    role: role.logical_role.clone(),
                    cycle: transition.start_cycle + stage.cycle_offset,
                    expected: stage.level,
                    actual,
                });
            }
        }
    }
    for punctuation in &transition.punctuation {
        if !plan
            .boundary()
            .iter()
            .any(|known| known.role() == punctuation.logical_role)
        {
            return Err(CyclicTransitionError::UnknownBoundaryRole {
                role: punctuation.logical_role.clone(),
            });
        }
    }
    let selected = context
        .selected_package()
        .ok_or(CyclicTransitionError::MissingSelectedPackage)?;
    if selected.key() != transition.provenance.package_id {
        return Err(CyclicTransitionError::PackageMismatch {
            expected: transition.provenance.package_id.clone(),
            actual: selected.key().to_owned(),
        });
    }
    let TemporalContext::Cycle(cycle) = context.temporal() else {
        return Err(CyclicTransitionError::WrongTemporalCarrier);
    };
    if cycle.groups() != plan.cycle().groups() || cycle.anchor() != plan.cycle().anchor() {
        return Err(CyclicTransitionError::CycleMismatch);
    }
    let capability = CapabilityName::new(&transition.leadership.required_capability)
        .map_err(|error| CyclicTransitionError::Capability(error.to_string()))?;
    if !context.ensemble().contains(&capability) {
        return Err(CyclicTransitionError::MissingLeadershipCapability {
            capability: transition.leadership.required_capability.clone(),
        });
    }
    Ok(CyclicTransitionEvidence {
        transition: transition.identity.clone(),
        package_id: transition.provenance.package_id.clone(),
        corpus_id: transition.provenance.corpus_id.clone(),
        cycle_anchor: cycle.anchor(),
        start_cycle: transition.start_cycle,
        hierarchy_density_arc,
        ensemble_roles: transition
            .roles
            .iter()
            .map(|role| role.logical_role.clone())
            .collect(),
        boundary_roles: transition
            .punctuation
            .iter()
            .map(|punctuation| punctuation.logical_role.clone())
            .collect(),
        leadership_capability: transition.leadership.required_capability.clone(),
        source_keys: transition.provenance.source_keys.clone(),
        modeling_limit_keys: transition.provenance.modeling_limit_keys.clone(),
    })
}

/// Prove that cyclic and scheduling evidence refer to one unchanged package
/// transition.
///
/// # Errors
///
/// Returns a mismatch error if identity, package, corpus, sources, or limits
/// diverged between structural certification and scheduling.
pub fn certify_scheduled_transition(
    cyclic: &CyclicTransitionEvidence,
    scheduled: &StructuralTransitionEvidence,
) -> Result<(), CyclicTransitionError> {
    if cyclic.transition != scheduled.transition {
        return Err(CyclicTransitionError::SchedulingIdentityMismatch);
    }
    if cyclic.package_id != scheduled.provenance.package_id
        || cyclic.corpus_id != scheduled.provenance.corpus_id
        || cyclic.source_keys != scheduled.provenance.source_keys
        || cyclic.modeling_limit_keys != scheduled.provenance.modeling_limit_keys
    {
        return Err(CyclicTransitionError::SchedulingProvenanceMismatch);
    }
    Ok(())
}

fn section_starts(plan: &CyclicEnsemblePlan) -> Result<Vec<u32>, CyclicTransitionError> {
    let mut cursor = 0_u32;
    let mut starts = Vec::new();
    for section in plan.form().ordered_sections() {
        starts.push(cursor);
        cursor = cursor
            .checked_add(section.cycles())
            .ok_or(CyclicTransitionError::TransitionSpanOverflow)?;
    }
    Ok(starts)
}

fn hierarchy_density(
    plan: &CyclicEnsemblePlan,
    cycle: u32,
) -> Result<TransitionRatio, CyclicTransitionError> {
    let mut cursor = 0_u32;
    for section in plan.form().ordered_sections() {
        let end = cursor
            .checked_add(section.cycles())
            .ok_or(CyclicTransitionError::TransitionSpanOverflow)?;
        if cursor <= cycle && cycle < end {
            return TransitionRatio::new(
                section.density().numerator(),
                section.density().denominator(),
            )
            .map_err(|error| CyclicTransitionError::Transition(error.to_string()));
        }
        cursor = end;
    }
    Err(CyclicTransitionError::HierarchyCycleMissing { cycle })
}

/// Failure to certify coordinated cyclic transition structure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CyclicTransitionError {
    /// The existing cyclic plan is invalid.
    #[error(transparent)]
    Model(#[from] CyclicModelError),
    /// Transition span overflowed the cycle-count carrier.
    #[error("transition cycle span overflowed")]
    TransitionSpanOverflow,
    /// Transition extends beyond the authored hierarchy.
    #[error("transition ends at cycle {end_cycle}, beyond form length {total_cycles}")]
    TransitionOutsideForm {
        /// Exclusive transition end.
        end_cycle: u32,
        /// Authored form length.
        total_cycles: u32,
    },
    /// Transition begins inside a hierarchy section.
    #[error("transition starts at cycle {start_cycle}, not at a section boundary")]
    NotAtSectionBoundary {
        /// Rejected start.
        start_cycle: u32,
        /// Valid section starts.
        boundaries: Vec<u32>,
    },
    /// Transition named no complementary ensemble role.
    #[error("transition names unknown ensemble role `{role}`")]
    UnknownEnsembleRole {
        /// Unknown role.
        role: String,
    },
    /// Transition named no boundary role.
    #[error("transition names unknown boundary role `{role}`")]
    UnknownBoundaryRole {
        /// Unknown role.
        role: String,
    },
    /// Typed transition density contradicted the hierarchy density.
    #[error("transition role `{role}` density contradicts hierarchy at cycle {cycle}")]
    DensityArcMismatch {
        /// Logical role.
        role: String,
        /// Absolute cycle.
        cycle: u32,
        /// Transition density.
        expected: TransitionRatio,
        /// Hierarchy density.
        actual: TransitionRatio,
    },
    /// No selected package was available.
    #[error("transition context must select its interpreting package")]
    MissingSelectedPackage,
    /// Context selected another package.
    #[error("transition package mismatch: expected `{expected}`, got `{actual}`")]
    PackageMismatch {
        /// Profile package.
        expected: String,
        /// Context package.
        actual: String,
    },
    /// Context did not use cyclic time.
    #[error("transition context must use the cyclic temporal carrier")]
    WrongTemporalCarrier,
    /// Context and plan used different pointed cycles.
    #[error("transition context and ensemble plan use different pointed cycles")]
    CycleMismatch,
    /// Leadership capability identity was invalid.
    #[error("invalid leadership capability: {0}")]
    Capability(String),
    /// Ensemble lacks the required leadership capability.
    #[error("ensemble lacks transition leadership capability `{capability}`")]
    MissingLeadershipCapability {
        /// Missing capability.
        capability: String,
    },
    /// A hierarchy lookup found no section.
    #[error("cycle {cycle} has no hierarchy density")]
    HierarchyCycleMissing {
        /// Missing cycle.
        cycle: u32,
    },
    /// Generic transition data could not be projected.
    #[error("invalid structural transition: {0}")]
    Transition(String),
    /// Scheduler evidence changed the transition identity.
    #[error("scheduled transition identity differs from cyclic evidence")]
    SchedulingIdentityMismatch,
    /// Scheduler evidence dropped or changed package provenance.
    #[error("scheduled transition provenance differs from cyclic evidence")]
    SchedulingProvenanceMismatch,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use neume_cat::instances::ensemble_operad::EnsembleOp;
    use neume_core::{CycleForm, Ease, MidiEvent, Pattern, StrokeClass};
    use neume_pattern_transform::{
        DensityStage, LeadershipCue, LeadershipCueKind, LeadershipTransition, PunctuationBehavior,
        PunctuationTransition, RoleDisposition, RoleTransition, TempoFlow, TransitionProvenance,
        apply_structural_transition,
    };

    use super::*;
    use crate::{
        BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
        DensityLevel, cyclic_context, cyclic_transition_context,
    };

    fn ratio(numerator: u32, denominator: u32) -> TransitionRatio {
        TransitionRatio::new(numerator, denominator).unwrap()
    }

    fn plan() -> CyclicEnsemblePlan {
        let cycle = CycleForm::new(120, vec![4], 0, vec![StrokeClass::Anchor]).unwrap();
        let source = Pattern::from_events(
            (0..4).map(|phase| MidiEvent::new(phase * 120, 90, 60 + phase as u8, 80, 0).unwrap()),
            "source cycle",
        );
        CyclicEnsemblePlan::builder(cycle, source)
            .form(
                CycleHierarchy::sections(
                    "returning light",
                    vec![
                        CycleSection::new("opening", 3, DensityLevel::one()).unwrap(),
                        CycleSection::new(
                            "gathering",
                            1,
                            DensityLevel::new("three over two", 3, 2).unwrap(),
                        )
                        .unwrap(),
                        CycleSection::new(
                            "expanded",
                            4,
                            DensityLevel::new("double", 2, 1).unwrap(),
                        )
                        .unwrap(),
                    ],
                )
                .unwrap(),
            )
            .roles(
                EnsembleOp::scheme("teaching roles", ["elaboration", "melodic_direction"]).unwrap(),
                vec![
                    ComplementaryRole::new("elaboration", [0, 2], 0).unwrap(),
                    ComplementaryRole::new("melodic_direction", [1, 3], 1).unwrap(),
                ],
            )
            .boundary(vec![
                BoundaryStroke::new("boundary", 0, 2, 96, 36, 2).unwrap(),
            ])
            .build()
            .unwrap()
    }

    fn transition() -> StructuralTransition {
        StructuralTransition::new(
            "central_javanese.returning_light.expansion.v1",
            3,
            2,
            TempoFlow {
                target: ratio(3, 4),
                curve: Ease::EaseOut,
            },
            vec![
                RoleTransition::new(
                    "elaboration",
                    RoleDisposition::Continue,
                    vec![
                        DensityStage {
                            cycle_offset: 0,
                            level: ratio(3, 2),
                        },
                        DensityStage {
                            cycle_offset: 1,
                            level: ratio(2, 1),
                        },
                    ],
                )
                .unwrap(),
                RoleTransition::new(
                    "melodic_direction",
                    RoleDisposition::EnterAtStart,
                    vec![DensityStage {
                        cycle_offset: 0,
                        level: TransitionRatio::one(),
                    }],
                )
                .unwrap(),
            ],
            vec![PunctuationTransition {
                logical_role: "boundary".into(),
                behavior: PunctuationBehavior::Emphasize(ratio(6, 5)),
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
            )
            .unwrap(),
            TransitionProvenance::new(
                "org.neume.teaching.central_javanese_pathet",
                "sumarsam_temporal_density.returning_light_teaching.v1",
                vec!["sumarsam.temporal_density".into()],
                vec!["no_named_irama_equivalence".into()],
            )
            .unwrap(),
        )
        .unwrap()
    }

    fn repeated_voice(pitch: u8) -> Pattern<MidiEvent> {
        Pattern::from_events(
            (0..8).map(|cycle| MidiEvent::new(cycle * 480, 90, pitch, 80, 0).unwrap()),
            "role",
        )
    }

    #[test]
    fn transition_certification_reuses_hierarchy_cycle_roles_boundary_and_capability() {
        let plan = plan();
        let transition = transition();
        let context = cyclic_transition_context(&plan, &transition, 42).unwrap();
        let evidence = certify_cyclic_transition(&plan, &transition, &context).unwrap();
        assert_eq!(evidence.hierarchy_density_arc, [ratio(3, 2), ratio(2, 1)]);
        assert_eq!(evidence.cycle_anchor, plan.cycle().anchor());
        assert_eq!(
            evidence.ensemble_roles,
            ["elaboration", "melodic_direction"]
        );
        assert_eq!(evidence.boundary_roles, ["boundary"]);
        assert_eq!(
            evidence.leadership_capability,
            transition.leadership.required_capability
        );
    }

    #[test]
    fn ordinary_cyclic_context_cannot_claim_package_leadership() {
        let plan = plan();
        let transition = transition();
        let context = cyclic_context(&plan, 42).unwrap();
        assert!(matches!(
            certify_cyclic_transition(&plan, &transition, &context),
            Err(CyclicTransitionError::PackageMismatch { .. })
        ));
    }

    #[test]
    fn scheduling_and_cyclic_evidence_preserve_one_identity_and_provenance() {
        let plan = plan();
        let transition = transition();
        let context = cyclic_transition_context(&plan, &transition, 42).unwrap();
        let cyclic = certify_cyclic_transition(&plan, &transition, &context).unwrap();
        let mut voices = BTreeMap::from([
            ("upper".into(), repeated_voice(60)),
            ("direction".into(), repeated_voice(62)),
            ("gong".into(), repeated_voice(36)),
            ("drum".into(), repeated_voice(38)),
        ]);
        let scheduled = apply_structural_transition(
            &mut voices,
            plan.cycle(),
            &transition,
            BTreeMap::from([
                ("elaboration".into(), "upper".into()),
                ("melodic_direction".into(), "direction".into()),
                ("boundary".into(), "gong".into()),
                ("leader".into(), "drum".into()),
            ]),
        )
        .unwrap();
        certify_scheduled_transition(&cyclic, &scheduled).unwrap();

        let mut altered = scheduled;
        altered.provenance.corpus_id = "invented.corpus".into();
        assert!(matches!(
            certify_scheduled_transition(&cyclic, &altered),
            Err(CyclicTransitionError::SchedulingProvenanceMismatch)
        ));
    }
}
