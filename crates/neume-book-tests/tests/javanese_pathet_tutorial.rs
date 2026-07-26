//! Executable contracts for the bounded Javanese pathet tutorial.

use neume_cyclic::{
    JAVANESE_PATHET_CORPUS_ID, JAVANESE_PATHET_ID, JAVANESE_PATHET_TUNING_ID,
    javanese_pathet_teaching_package_contract,
};
use neume_modal::{
    JAVANESE_TEACHING_CORPUS_ID, JAVANESE_TEACHING_PATHET_ID, JAVANESE_TEACHING_ROUTE_ID,
    JAVANESE_TEACHING_TUNING_ID, PathetClaim, PathetClaimRequest,
    central_javanese_slendro_sanga_route, central_javanese_slendro_sanga_teaching,
};
use neume_synth::TuningTable;

const SOURCE: &str = include_str!("../../../examples/book/javanese/01-colotomic-cycle.neu");

// ANCHOR: javanese_scoped_pathet
fn checked_slendro_sanga_context() -> Result<(), Box<dyn std::error::Error>> {
    let context = central_javanese_slendro_sanga_teaching()?;
    let route = central_javanese_slendro_sanga_route()?;

    assert_eq!(context.tuning().registry_key, JAVANESE_TEACHING_TUNING_ID);
    assert_eq!(context.pathet().identity, JAVANESE_TEACHING_PATHET_ID);
    context.validate_route(&route)?;

    let evidence = context.certify_claim(PathetClaimRequest {
        tuning: JAVANESE_TEACHING_TUNING_ID.into(),
        pathet: JAVANESE_TEACHING_PATHET_ID.into(),
        corpus: JAVANESE_TEACHING_CORPUS_ID.into(),
        claim: PathetClaim::DirectionalRoute {
            route: JAVANESE_TEACHING_ROUTE_ID.into(),
        },
    })?;
    assert!(!evidence.source_keys.is_empty());
    assert!(!evidence.modeling_limit_keys.is_empty());
    Ok(())
}
// ANCHOR_END: javanese_scoped_pathet

fn metadata_value<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let prefix = format!("# neume-{name}: ");
    source.lines().find_map(|line| line.strip_prefix(&prefix))
}

#[test]
fn book_source_selects_the_exact_documented_context() {
    assert_eq!(
        metadata_value(SOURCE, "tuning"),
        Some(JAVANESE_TEACHING_TUNING_ID)
    );
    assert_eq!(
        metadata_value(SOURCE, "pathet"),
        Some(JAVANESE_TEACHING_PATHET_ID)
    );
    assert_eq!(
        metadata_value(SOURCE, "corpus"),
        Some(JAVANESE_TEACHING_CORPUS_ID)
    );
    assert!(SOURCE.contains("@tuning :neume_teaching_slendro_5"));

    let table = TuningTable::named(JAVANESE_TEACHING_TUNING_ID)
        .expect("the selected teaching tuning is registered");
    let context = central_javanese_slendro_sanga_teaching().unwrap();
    assert_eq!(table.cents, context.tuning().cents);

    assert_eq!(JAVANESE_PATHET_TUNING_ID, JAVANESE_TEACHING_TUNING_ID);
    assert_eq!(JAVANESE_PATHET_ID, JAVANESE_TEACHING_PATHET_ID);
    assert_eq!(JAVANESE_PATHET_CORPUS_ID, JAVANESE_TEACHING_CORPUS_ID);
    let package = javanese_pathet_teaching_package_contract().unwrap();
    assert!(package.summary.contains(context.pathet().identity));
}

#[test]
fn book_source_parses_schedules_and_uses_the_validated_corpus_route() {
    checked_slendro_sanga_context().unwrap();
    let program = neume_dsl::parse(SOURCE).expect("Javanese tutorial fixture parses");
    let scheduled = neume_dsl::schedule(&program).expect("Javanese tutorial fixture schedules");
    assert_eq!(
        scheduled.tuning.as_deref(),
        Some(JAVANESE_TEACHING_TUNING_ID)
    );
    assert!(scheduled.voices.contains_key("middle_skeleton"));
}
