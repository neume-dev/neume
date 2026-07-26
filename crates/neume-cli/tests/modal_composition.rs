//! Directional modal package acceptance through the production composition root.

use std::path::PathBuf;

use neume_dsl::{denote::denote, elaborate, parse, unparse};

fn source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/book/directional-yaman/pedagogical-opening.neu");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

#[test]
fn directional_modal_source_crosses_the_generic_application_boundary() {
    let source = source();
    let program = parse(&source).expect("directional modal source parses");
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let expanded =
        elaborate(&program, root.packages()).expect("directional modal source elaborates");
    assert!(
        expanded
            .canonical()
            .contains("neume.modal.transform.target_fixed_midi")
    );
    assert!(
        expanded
            .canonical()
            .contains("neume.modal.realizer.fixed_midi")
    );
    assert!(
        !denote(&program)
            .expect("directional modal source denotes")
            .vertices
            .is_empty()
    );
    let formatted = unparse(&program);
    assert_eq!(
        formatted,
        unparse(&parse(&formatted).expect("canonical modal source reparses"))
    );

    let schedule = root
        .schedule(&program)
        .expect("directional modal source realizes and schedules");
    assert_eq!(schedule.voices["yaman_opening"].events().len(), 16);
    assert_eq!(
        schedule.voices["yaman_opening"]
            .events()
            .first()
            .expect("opening has a first position")
            .pitch(),
        60
    );
    let materialization = &schedule.materializations["rendered"];
    let result = materialization.segments()[0].plan().realization();
    let concrete = result
        .traces()
        .last()
        .expect("modal result traces concrete positions")
        .concrete_entity_id();
    let inspection = neume_cli::inspect::render_provenance(
        result,
        Some(concrete),
        neume_cli::inspect::InspectDetail::Expanded,
    )
    .expect("modal provenance inspects");
    for evidence in [
        "package=org.neume.theory.directional_modal@1.0.0",
        "tradition.hindustani.yaman.pedagogical",
        "approach.Ga.through.Re",
        "descending",
        "madhya.to.tara",
        "cadence.n.R.S",
        "discrete_positions",
        "correspondence=",
    ] {
        assert!(
            inspection.contains(evidence),
            "modal inspection omitted `{evidence}`:\n{inspection}"
        );
    }
}

#[test]
fn package_discovery_exposes_directional_modal_components() {
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let package = root
        .packages()
        .package(
            &neume_package::PackageId::new("org.neume.theory.directional_modal")
                .expect("package id"),
        )
        .expect("directional modal package is installed");
    assert!(
        package
            .constructors
            .iter()
            .any(|component| component.key.as_str() == "neume.modal.constructor.movement")
    );
    assert!(
        package
            .realizers
            .iter()
            .any(|component| component.key.as_str() == "neume.modal.realizer.fixed_midi")
    );
}
