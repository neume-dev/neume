//! Cyclic ensemble package acceptance through the production composition root.

use std::collections::BTreeSet;
use std::path::PathBuf;

use neume_dsl::{denote::denote, elaborate, parse, unparse};

fn source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/book/cyclic-interlocking/cycle-flower.neu");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

#[test]
fn cycle_flower_crosses_the_generic_application_boundary() {
    let source = source();
    let program = parse(&source).expect("cycle flower source parses");
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let expanded = elaborate(&program, root.packages()).expect("cycle flower elaborates");
    assert!(
        expanded
            .canonical()
            .contains("neume.cyclic.constructor.pointed_cycle")
    );
    assert!(
        expanded
            .canonical()
            .contains("neume.cyclic.realizer.ensemble")
    );
    assert!(
        !denote(&program)
            .expect("cycle flower denotes")
            .vertices
            .is_empty()
    );
    let formatted = unparse(&program);
    assert_eq!(
        formatted,
        unparse(&parse(&formatted).expect("canonical cycle flower reparses"))
    );

    let schedule = root
        .schedule(&program)
        .expect("cycle flower realizes and schedules");
    let pattern = &schedule.voices["cycle_flower"];
    assert_eq!(pattern.events().len(), 168);
    assert_eq!(
        pattern
            .events()
            .iter()
            .filter(|event| matches!(event.channel(), 0 | 2))
            .map(|event| u32::try_from(event.start_tick().div_euclid(120).rem_euclid(16)).unwrap())
            .collect::<BTreeSet<_>>(),
        (0..16).collect()
    );
    let result = schedule.materializations["rendered"].segments()[0]
        .plan()
        .realization();
    assert_eq!(result.assignments().len(), 4);
    assert_eq!(result.correspondence().branches().len(), 4);
    let role_entity = result
        .concrete()
        .entities()
        .find(|entity| entity.kind().as_str() == "neume.cyclic.complementary_role")
        .expect("global result has a complementary role")
        .id();
    let inspection = neume_cli::inspect::render_provenance(
        result,
        Some(role_entity),
        neume_cli::inspect::InspectDetail::Expanded,
    )
    .expect("cyclic provenance inspects");
    for evidence in [
        "org.neume.structure.cyclic_interlocking@1.0.0",
        "bronze-flower-source",
        "complementary_role",
        "owned_phases",
        "cycle_anchor",
        "half-density",
        "maximum_parts",
        "correspondence=",
    ] {
        assert!(
            inspection.contains(evidence),
            "cyclic inspection omitted `{evidence}`:\n{inspection}"
        );
    }
    let boundary_inspection = result
        .concrete()
        .entities()
        .filter(|entity| entity.kind().as_str() == "neume.cyclic.boundary_role")
        .map(|entity| {
            neume_cli::inspect::render_provenance(
                result,
                Some(entity.id()),
                neume_cli::inspect::InspectDetail::Expanded,
            )
            .expect("boundary provenance inspects")
        })
        .collect::<Vec<_>>()
        .join("\n");
    for evidence in ["cycle-gong", "boundary_role", "\"phase\"", "\"level\""] {
        assert!(
            boundary_inspection.contains(evidence),
            "boundary inspection omitted `{evidence}`:\n{boundary_inspection}"
        );
    }
}
