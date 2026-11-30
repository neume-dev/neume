//! Executable contracts for the coordinated Javanese transition tutorial.

use neume_cat::instances::ensemble_operad::EnsembleOp;
use neume_core::{CycleForm, MidiEvent, Pattern, StrokeClass};
use neume_cyclic::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    CyclicTransitionEvidence, DensityLevel, JAVANESE_PATHET_PACKAGE_ID,
    JAVANESE_TRANSITION_CORPUS_ID, JAVANESE_TRANSITION_ID, certify_cyclic_transition,
    certify_scheduled_transition, cyclic_transition_context,
    javanese_pathet_teaching_package_contract,
};
use neume_genres::{
    JAVANESE_RETURNING_LIGHT_CORPUS, JAVANESE_RETURNING_LIGHT_PROFILE,
    JAVANESE_RETURNING_LIGHT_TRANSITION, structural_transition_profile,
};

const SOURCE: &str = include_str!("../../../examples/book/javanese/03-cycle-and-tempo-study.neu");

fn returning_light_plan() -> Result<CyclicEnsemblePlan, Box<dyn std::error::Error>> {
    let cycle = CycleForm::new(480, vec![4], 0, vec![StrokeClass::Anchor])?;
    let source = Pattern::from_events(
        (0..4)
            .map(|phase| MidiEvent::new(phase * 480, 360, 48 + phase as u8, 80, 0))
            .collect::<Result<Vec<_>, _>>()?,
        "returning light source cycle",
    );
    Ok(CyclicEnsemblePlan::builder(cycle, source)
        .form(CycleHierarchy::sections(
            "returning light",
            vec![
                CycleSection::new("opening", 3, DensityLevel::one())?,
                CycleSection::new("gathering", 1, DensityLevel::new("three over two", 3, 2)?)?,
                CycleSection::new("expanded return", 4, DensityLevel::new("double", 2, 1)?)?,
            ],
        )?)
        .roles(
            EnsembleOp::scheme(
                "returning light roles",
                ["elaboration", "melodic_direction"],
            )?,
            vec![
                ComplementaryRole::new("elaboration", [0, 2], 0)?,
                ComplementaryRole::new("melodic_direction", [1, 3], 1)?,
            ],
        )
        .boundary(vec![BoundaryStroke::new("boundary", 0, 2, 96, 36, 2)?])
        .build()?)
}

// ANCHOR: coordinated_javanese_transition
fn certify_returning_light_structure()
-> Result<CyclicTransitionEvidence, Box<dyn std::error::Error>> {
    let plan = returning_light_plan()?;
    let transition = structural_transition_profile(JAVANESE_RETURNING_LIGHT_PROFILE)
        .expect("the teaching package registers this profile");
    let context = cyclic_transition_context(&plan, &transition, 0x4A41_5641)?;
    let evidence = certify_cyclic_transition(&plan, &transition, &context)?;

    assert_eq!(evidence.transition, JAVANESE_RETURNING_LIGHT_TRANSITION);
    assert_eq!(evidence.start_cycle, 3);
    assert_eq!(evidence.hierarchy_density_arc.len(), 2);
    assert_eq!(
        evidence.leadership_capability,
        "neume.cyclic.capability.transition_leadership"
    );
    Ok(evidence)
}
// ANCHOR_END: coordinated_javanese_transition

fn metadata_value<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let prefix = format!("# neume-{name}: ");
    source.lines().find_map(|line| line.strip_prefix(&prefix))
}

#[test]
fn source_selects_the_exact_package_transition_and_corpus() {
    assert_eq!(
        metadata_value(SOURCE, "package"),
        Some(JAVANESE_PATHET_PACKAGE_ID)
    );
    assert_eq!(
        metadata_value(SOURCE, "transition"),
        Some(JAVANESE_TRANSITION_ID)
    );
    assert_eq!(
        metadata_value(SOURCE, "transition-corpus"),
        Some(JAVANESE_TRANSITION_CORPUS_ID)
    );
    assert_eq!(JAVANESE_TRANSITION_ID, JAVANESE_RETURNING_LIGHT_TRANSITION);
    assert_eq!(
        JAVANESE_TRANSITION_CORPUS_ID,
        JAVANESE_RETURNING_LIGHT_CORPUS
    );
}

#[test]
fn one_scheduled_identity_coordinates_every_change_and_preserves_provenance() {
    let cyclic = certify_returning_light_structure().unwrap();
    let program = neume_dsl::parse(SOURCE).expect("transition composition parses");
    let schedule = neume_dsl::schedule(&program).expect("transition composition schedules");
    assert_eq!(schedule.structural_transitions.len(), 1);
    let scheduled = &schedule.structural_transitions[0];
    certify_scheduled_transition(&cyclic, scheduled).unwrap();

    assert_eq!(scheduled.transition, JAVANESE_TRANSITION_ID);
    assert_eq!(scheduled.roles.len(), 2);
    assert_eq!(scheduled.punctuation.len(), 1);
    assert_eq!(scheduled.leadership.cues.len(), 2);
    assert_eq!(
        schedule.voices["melodic_direction"].events()[0].start_tick(),
        scheduled.start_tick
    );
    assert!(
        scheduled
            .roles
            .iter()
            .find(|role| role.logical_role == "elaboration")
            .is_some_and(|role| role.events_after > role.events_before)
    );
    let ramp = schedule
        .tempo
        .iter()
        .find(|point| point.at_tick == scheduled.start_tick)
        .and_then(|point| point.ramp.as_ref())
        .expect("transition contributes one shared tempo ramp");
    assert_eq!(ramp.target_tick, scheduled.end_tick);
    assert!((ramp.target_bpm - 69.0).abs() < f64::EPSILON);

    let package = javanese_pathet_teaching_package_contract().unwrap();
    for source in &scheduled.provenance.source_keys {
        assert!(
            package
                .provenance
                .sources
                .iter()
                .any(|known| known.key.as_str() == source)
        );
    }
    for limit in &scheduled.provenance.modeling_limit_keys {
        assert!(
            package
                .modeling_limits
                .iter()
                .any(|known| known.key.as_str() == limit)
        );
    }
}

#[test]
fn old_scalar_surface_is_absent_from_the_composition() {
    assert!(!SOURCE.contains("irama("));
    assert_eq!(SOURCE.matches("|> transition(").count(), 4);
}
