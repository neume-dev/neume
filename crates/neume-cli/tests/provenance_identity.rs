//! Property tests for semantic identity across user-facing pipeline stages.
//!
//! Assertions deliberately name the first pipeline boundary being checked.
//! A regression therefore reports where identity first diverged instead of
//! merely comparing two final artifacts.

#![allow(missing_docs)]

use std::fmt::Debug;

use neume_dsl::{ExpandedProgram, elaborate, parse, unparse};
use neume_foreign::Language;
use neume_foreign::views::{emit_view, parse_view};

const SOURCE: &str = "\
@bpm 108
@bars 2
use org.neume.tonal.western exposing [chord_symbol, plr, keyboard_voicing_plan]
bus synth : synth 'default'
plan = keyboard_voicing_plan([chord_symbol('C'), chord_symbol('C') |> plr(generator=:parallel, spelling=:flats)], texture=:shell, low=40, high=76, voices=3, doubling=:none, maximum_candidates=16)
voice lead on synth = plan
";

const IDENTITY_PRESERVING_VIEWS: [Language; 3] =
    [Language::Abc, Language::SuperCollider, Language::Csound];

#[test]
fn formatting_and_view_changes_preserve_elaborated_core_identity() {
    let root = at_stage("composition-root", neume_cli::composition::standard());
    let original_program = at_stage("parse/original", parse(SOURCE));
    let original_core = at_stage(
        "elaboration/original",
        elaborate(&original_program, root.packages()),
    );
    let original_ids = core_ids(&original_core);
    assert!(
        !original_ids.is_empty(),
        "identity first lost at stage `elaboration/original`: no core identities were emitted"
    );

    let formatted = unparse(&original_program);
    let formatted_program = at_stage("format/reparse", parse(&formatted));
    let formatted_core = at_stage(
        "format/elaboration",
        elaborate(&formatted_program, root.packages()),
    );
    same(
        "format",
        &original_core.canonical(),
        &formatted_core.canonical(),
    );
    same(
        "format/core-identity",
        &original_ids,
        &core_ids(&formatted_core),
    );

    let canonical_view = at_stage(
        "view/neume-project",
        parse_view(Language::Neume, &formatted),
    );
    assert!(
        !canonical_view.voices.is_empty() && !canonical_view.complement.is_empty(),
        "identity first lost at stage `view/neume-project`: fixture no longer exercises both voice and complement carriers"
    );

    for language in IDENTITY_PRESERVING_VIEWS {
        let foreign = at_stage(
            &format!("view/{language:?}/emit"),
            emit_view(language, &canonical_view),
        );
        let recovered = at_stage(
            &format!("view/{language:?}/recover"),
            parse_view(language, &foreign),
        );
        same(
            &format!("view/{language:?}/semantic-identity"),
            &canonical_view,
            &recovered,
        );

        let recovered_neume = at_stage(
            &format!("view/{language:?}/return-to-neume"),
            emit_view(Language::Neume, &recovered),
        );
        let recovered_program = at_stage(
            &format!("view/{language:?}/reparse"),
            parse(&recovered_neume),
        );
        let recovered_core = at_stage(
            &format!("view/{language:?}/elaboration"),
            elaborate(&recovered_program, root.packages()),
        );
        same(
            &format!("view/{language:?}/core-identity"),
            &original_ids,
            &core_ids(&recovered_core),
        );
        same(
            &format!("view/{language:?}/canonical-core"),
            &original_core.canonical(),
            &recovered_core.canonical(),
        );
    }
}

fn core_ids(program: &ExpandedProgram) -> Vec<String> {
    program
        .identities
        .iter()
        .map(|identity| identity.core_id.clone())
        .collect()
}

fn at_stage<T, E: Debug>(stage: &str, result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| {
        panic!("identity first lost at stage `{stage}`: {error:#?}");
    })
}

fn same<T: Debug + PartialEq>(stage: &str, expected: &T, actual: &T) {
    assert_eq!(
        expected, actual,
        "identity first diverged at stage `{stage}`"
    );
}
