//! Cross-view round-trip laws.
//!
//! For every (from, to) pair of editor views, `parse_view(from,
//! emit_view(from, pv))` is equal to `pv`, and `parse_view(to,
//! translate(from, to, emit_view(from, pv)))` is equal to `pv`.

use super::*;

fn views() -> Vec<EditorView> {
    use crate::registry::ForeignLanguage::*;
    vec![
        EditorView::Native,
        EditorView::Foreign(Lilypond),
        EditorView::Foreign(Abc),
        EditorView::Foreign(SuperCollider),
        EditorView::Foreign(Csound),
        EditorView::Foreign(TidalMini),
        EditorView::Foreign(Tidal),
    ]
}

fn sample_pv() -> ProgramView {
    ProgramView {
        bpm: Some(124),
        voices: vec![
            VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                pattern: "bd ~ bd ~".into(),
            },
            VoiceView {
                name: "snare".into(),
                bus: "drums".into(),
                pattern: "~ sn ~ sn".into(),
            },
            VoiceView {
                name: "bass".into(),
                bus: "synth".into(),
                pattern: "c2 c2 g2 g2".into(),
            },
        ],
        complement: vec![],
    }
}

#[test]
fn parse_after_emit_is_identity_for_every_view() {
    let pv = sample_pv();
    for v in views() {
        let text = emit_view(v, &pv);
        let round = parse_view(v, &text);
        assert_eq!(round, pv, "view {v:?} broke parse ∘ emit");
    }
}

#[test]
fn translation_round_trips_through_every_pair() {
    let pv = sample_pv();
    for from in views() {
        for to in views() {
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
fn translation_is_idempotent_under_self_loop() {
    let pv = sample_pv();
    for v in views() {
        let src = emit_view(v, &pv);
        let twice = translate(v, v, &src);
        assert_eq!(twice, src, "self-translation broke for {v:?}");
    }
}

#[test]
fn edits_within_a_view_propagate_through_hub() {
    // Author the program in neume, edit a voice pattern in Tidal,
    // round-trip back to neume, observe the edit.
    let pv = sample_pv();
    let neume_src = emit_view(EditorView::Native, &pv);

    let tidal_src = translate(
        EditorView::Native,
        EditorView::Foreign(crate::registry::ForeignLanguage::Tidal),
        &neume_src,
    );

    // Edit: replace kick's pattern in Tidal source.
    let edited_tidal =
        tidal_src.replace("\"bd ~ bd ~\"", "\"bd bd bd bd\"");

    let back_to_neume = translate(
        EditorView::Foreign(crate::registry::ForeignLanguage::Tidal),
        EditorView::Native,
        &edited_tidal,
    );

    assert!(
        back_to_neume.contains("voice kick on drums = \"bd bd bd bd\""),
        "edit did not propagate; got:\n{back_to_neume}",
    );
    // Other voices remain intact.
    assert!(back_to_neume.contains("voice snare on drums = \"~ sn ~ sn\""));
    assert!(back_to_neume.contains("voice bass on synth = \"c2 c2 g2 g2\""));
}
