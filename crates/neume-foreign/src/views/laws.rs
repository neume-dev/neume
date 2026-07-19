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
        let text = emit_view(v, &pv);
        let round = parse_view(v, &text);
        assert_eq!(round, pv, "view {v:?} broke parse ∘ emit");
    }
}

#[test]
fn translation_round_trips_through_every_pair_of_lossless_views() {
    let pv = sample_pv();
    for from in lossless_views() {
        for to in lossless_views() {
            let src = emit_view(from, &pv);
            let dst = translate(from, to, &src);
            let recovered = parse_view(to, &dst);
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
    let neume_src = emit_view(Language::Neume, &pv);

    let tidal_src = translate(Language::Neume, Language::Tidal, &neume_src);
    let edited_tidal = tidal_src.replace(r#""bd ~ bd ~""#, r#""bd bd bd bd""#);

    let back_to_neume = translate(Language::Tidal, Language::Neume, &edited_tidal);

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
