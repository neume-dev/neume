//! Cross-view round-trip laws.
//!
//! Every roundtrip lens in [`Language::all`] is checked except
//! [`Language::TidalMini`], which is a documented lossy projection
//! (mini-notation cannot carry voice / bus / bpm metadata; see
//! [`super::tidal_mini_view`]).

use super::*;
use crate::registry::Language;

fn lossless_views() -> Vec<Language> {
    Language::all()
        .into_iter()
        .filter(|l| *l != Language::TidalMini)
        .collect()
}

fn sample_pv() -> ProgramView {
    ProgramView {
        bpm: Some(124),
        voices: vec![
            VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                body: r#""bd ~ bd ~""#.into(),
            },
            VoiceView {
                name: "snare".into(),
                bus: "drums".into(),
                body: r#"(snare_2bar |> repeat(64))"#.into(),
            },
            VoiceView {
                name: "bass".into(),
                bus: "synth".into(),
                body: r#"(bass_line |> repeat(32) |> fade_in(0, 4, 0))"#.into(),
            },
        ],
        complement: vec![],
    }
}

#[test]
fn parse_after_emit_is_identity_for_every_lossless_view() {
    let pv = sample_pv();
    for v in lossless_views() {
        let text = emit_view(v, &pv).expect("emit lossless view");
        let round = parse_view(v, &text).expect("parse lossless view");
        assert_eq!(round, pv, "view {v:?} broke parse ∘ emit");
    }
}

#[test]
fn translation_round_trips_through_every_pair_of_lossless_views() {
    let pv = sample_pv();
    for from in lossless_views() {
        for to in lossless_views() {
            let src = emit_view(from, &pv).expect("emit source view");
            let dst = translate(from, to, &src).expect("translate between views");
            let recovered = parse_view(to, &dst).expect("parse target view");
            assert_eq!(
                recovered, pv,
                "round-trip broke for {from:?} -> {to:?}; src=\n{src}\ndst=\n{dst}",
            );
        }
    }
}

#[test]
fn edits_within_a_view_propagate_through_hub() {
    let pv = sample_pv();
    let neume_src = emit_view(Language::Neume, &pv).expect("emit neume");

    let tidal_src =
        translate(Language::Neume, Language::Tidal, &neume_src).expect("translate neume to tidal");
    let edited_tidal = tidal_src.replace(r#""bd ~ bd ~""#, r#""bd bd bd bd""#);

    let back_to_neume = translate(Language::Tidal, Language::Neume, &edited_tidal)
        .expect("translate tidal to neume");

    assert!(
        back_to_neume.contains(r#"voice kick on drums = "bd bd bd bd""#),
        "edit did not propagate; got:\n{back_to_neume}",
    );
    assert!(back_to_neume.contains("voice snare on drums = (snare_2bar |> repeat(64))"));
    assert!(
        back_to_neume
            .contains("voice bass on synth = (bass_line |> repeat(32) |> fade_in(0, 4, 0))")
    );
}

#[test]
fn parse_view_reports_error() {
    // A source the grammar cannot parse yields recovery `ERROR`
    // vertices in the Schema. `parse_view` must surface that as
    // `Err(LanguageError)` rather than swallowing it into an empty
    // `ProgramView`, so the TUI can distinguish a malformed document
    // from a genuinely empty one. Every foreign language is checked so
    // no view silently overwrites a buffer on a failed translation.
    //
    // Each malformed sample is kept SHORT (a few stray tokens). The
    // panproto foreign-grammar parse path is not time-bounded (unlike
    // the neume grammar's parse watchdog), so a long run of ambiguous
    // tokens drives tree-sitter error recovery into exponential blowup;
    // bounding that path is tracked separately. A short stray-token
    // sample still produces an ERROR node and returns quickly.
    let malformed: &[(Language, &str)] = &[
        (Language::Lilypond, "} } )"),
        (Language::Abc, "] ] )"),
        (Language::SuperCollider, ") ) ]"),
        (Language::Csound, ") ) ]"),
        (Language::Tidal, "$ $ )"),
        (Language::TidalMini, "] ] >"),
    ];
    for (lang, src) in malformed {
        assert!(
            parse_view(*lang, src).is_err(),
            "parse_view({lang:?}) accepted malformed source instead of reporting an error",
        );
    }
}

#[test]
fn empty_input_is_ok_empty_program_for_every_view() {
    // Empty input is a valid empty program, distinct from a parse
    // failure: it must round-trip as `Ok(ProgramView::default())`.
    for lang in Language::all() {
        let parsed = parse_view(lang, "").expect("empty input parses as Ok");
        assert_eq!(
            parsed,
            ProgramView::default(),
            "empty {lang:?} input did not yield an empty ProgramView",
        );
        let parsed_ws = parse_view(lang, "   \n  \n").expect("whitespace parses as Ok");
        assert_eq!(
            parsed_ws,
            ProgramView::default(),
            "whitespace {lang:?} input"
        );
    }
}
