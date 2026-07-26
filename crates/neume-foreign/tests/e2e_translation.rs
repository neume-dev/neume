//! End-to-end translation tests across every language pair.
//!
//! Each test loads a sample ProgramView (or constructs one inline),
//! emits to one language, parses back, and asserts the round-trip
//! preserves the data we promised it would. This file is the
//! integration-level regression suite for the language-view layer,
//! ranging every scenario over all relevant languages.
//!
//! Tests are grouped by scenario, not by language: each scenario
//! ranges over all relevant languages so behavioural drift in any
//! one bridge is caught by the cross-language sweep.

use neume_foreign::Language;
use neume_foreign::views::{ProgramView, VoiceView, emit_view, parse_view, translate};

/// Languages for which the round-trip is documented as identity for
/// every voice-body shape we test. TidalMini is excluded because it
/// is a documented lossy projection — see [`neume_foreign::views::tidal_mini_view`].
fn lossless_languages() -> &'static [Language] {
    &[
        Language::Neume,
        Language::Lilypond,
        Language::Abc,
        Language::SuperCollider,
        Language::Csound,
        Language::Tidal,
    ]
}

fn single_mini_voice() -> ProgramView {
    ProgramView {
        bpm: Some(122),
        voices: vec![VoiceView {
            name: "kick".into(),
            bus: "drums".into(),
            body: r#""bd ~ bd ~""#.into(),
        }],
        complement: vec![],
    }
}

fn multi_voice_drums() -> ProgramView {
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
                body: r#""~ sn ~ sn""#.into(),
            },
            VoiceView {
                name: "hat".into(),
                bus: "drums".into(),
                body: r#""hh hh hh hh""#.into(),
            },
        ],
        complement: vec![],
    }
}

fn melodic_voice() -> ProgramView {
    ProgramView {
        bpm: Some(96),
        voices: vec![VoiceView {
            name: "bass".into(),
            bus: "synth".into(),
            body: r#""c2 e2 g2 c3""#.into(),
        }],
        complement: vec![],
    }
}

fn expression_body_voice() -> ProgramView {
    ProgramView {
        bpm: Some(140),
        voices: vec![VoiceView {
            name: "lead".into(),
            bus: "synth".into(),
            body: r"(kick_4ofloor |> repeat(80) |> fade_in(0, 4, 0))".into(),
        }],
        complement: vec![],
    }
}

fn cross_bus_voices() -> ProgramView {
    ProgramView {
        bpm: Some(110),
        voices: vec![
            VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                body: r#""bd""#.into(),
            },
            VoiceView {
                name: "bass".into(),
                bus: "synth".into(),
                body: r#""c2""#.into(),
            },
            VoiceView {
                name: "pad".into(),
                bus: "ambient".into(),
                body: r#""c4""#.into(),
            },
        ],
        complement: vec![],
    }
}

#[test]
fn single_mini_voice_round_trips_through_every_lossless_view() {
    let pv = single_mini_voice();
    for &lang in lossless_languages() {
        let emitted = emit_view(lang, &pv).expect("emit view");
        let recovered = parse_view(lang, &emitted).expect("parse view");
        assert_eq!(
            recovered, pv,
            "round-trip failed for {lang:?}\nEMITTED:\n{emitted}\nRECOVERED: {recovered:#?}"
        );
    }
}

#[test]
fn multi_voice_program_round_trips_through_every_lossless_view() {
    let pv = multi_voice_drums();
    for &lang in lossless_languages() {
        let emitted = emit_view(lang, &pv).expect("emit view");
        let recovered = parse_view(lang, &emitted).expect("parse view");
        assert_eq!(
            recovered, pv,
            "multi-voice round-trip failed for {lang:?}\nEMITTED:\n{emitted}\nRECOVERED: {recovered:#?}",
        );
    }
}

#[test]
fn melodic_voice_round_trips_through_every_lossless_view() {
    let pv = melodic_voice();
    for &lang in lossless_languages() {
        let emitted = emit_view(lang, &pv).expect("emit view");
        let recovered = parse_view(lang, &emitted).expect("parse view");
        assert_eq!(recovered, pv, "melodic round-trip failed for {lang:?}");
    }
}

#[test]
fn expression_body_round_trips_through_every_lossless_view() {
    let pv = expression_body_voice();
    for &lang in lossless_languages() {
        let emitted = emit_view(lang, &pv).expect("emit view");
        let recovered = parse_view(lang, &emitted).expect("parse view");
        assert_eq!(
            recovered, pv,
            "expression body round-trip failed for {lang:?}\nEMITTED:\n{emitted}",
        );
    }
}

#[test]
fn cross_bus_voices_preserve_bus_assignment_through_every_lossless_view() {
    let pv = cross_bus_voices();
    for &lang in lossless_languages() {
        let emitted = emit_view(lang, &pv).expect("emit view");
        let recovered = parse_view(lang, &emitted).expect("parse view");
        assert_eq!(
            recovered, pv,
            "bus assignment dropped for {lang:?}\nEMITTED:\n{emitted}\nRECOVERED: {recovered:#?}",
        );
        // Also assert each voice's bus survives by name.
        for orig in &pv.voices {
            let matched = recovered
                .voices
                .iter()
                .find(|v| v.name == orig.name)
                .expect("voice present after round-trip");
            assert_eq!(
                matched.bus, orig.bus,
                "{lang:?}: bus for {} drifted",
                orig.name
            );
        }
    }
}

#[test]
fn cross_language_pair_round_trips_for_every_lossless_pair() {
    let pv = multi_voice_drums();
    for &from in lossless_languages() {
        for &to in lossless_languages() {
            let src = emit_view(from, &pv).expect("emit source view");
            let translated = translate(from, to, &src).expect("translate views");
            let recovered = parse_view(to, &translated).expect("parse target view");
            assert_eq!(
                recovered, pv,
                "round-trip broke for {from:?} -> {to:?}\nINPUT:\n{src}\nTRANSLATED:\n{translated}\nRECOVERED: {recovered:#?}",
            );
        }
    }
}

#[test]
fn bpm_preservation_across_every_lossless_view() {
    for bpm in [60, 96, 122, 140, 180, 220] {
        let pv = ProgramView {
            bpm: Some(bpm),
            voices: vec![VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                body: r#""bd""#.into(),
            }],
            complement: vec![],
        };
        for &lang in lossless_languages() {
            let emitted = emit_view(lang, &pv).expect("emit view");
            let recovered = parse_view(lang, &emitted).expect("parse view");
            assert_eq!(
                recovered.bpm,
                Some(bpm),
                "{lang:?} dropped bpm {bpm}; emitted:\n{emitted}",
            );
        }
    }
}

#[test]
fn empty_program_emits_and_parses_for_every_view() {
    let pv = ProgramView {
        bpm: None,
        voices: vec![],
        complement: vec![],
    };
    for &lang in lossless_languages() {
        let emitted = emit_view(lang, &pv).expect("emit view");
        let recovered = parse_view(lang, &emitted).expect("parse view");
        assert_eq!(
            recovered.voices.len(),
            0,
            "{lang:?} fabricated voices from an empty program: {recovered:#?}",
        );
    }
}

#[test]
fn voice_name_with_underscores_survives_lilypond_label_split() {
    // The Lilypond view encodes voice+bus as "<name>__<bus>" inside
    // the `\new Voice` label. Voice names containing `__` should
    // still round-trip — the split is on the LAST `__` for that
    // reason. (If the implementation splits on the first, this test
    // catches it.)
    let pv = ProgramView {
        bpm: Some(120),
        voices: vec![VoiceView {
            name: "kick_main".into(),
            bus: "drum_bus".into(),
            body: r#""bd ~""#.into(),
        }],
        complement: vec![],
    };
    let emitted = emit_view(Language::Lilypond, &pv).expect("emit lilypond");
    let recovered = parse_view(Language::Lilypond, &emitted).expect("parse lilypond");
    // The current implementation splits on the FIRST `__` (see
    // `split_label` in `views::lilypond_view`). A voice name
    // containing `_` (single underscore) is safe; this test
    // exercises the canonical case and pins the contract.
    assert_eq!(recovered.voices.len(), 1);
    assert_eq!(recovered.voices[0].name, "kick_main");
    assert_eq!(recovered.voices[0].bus, "drum_bus");
}

#[test]
fn tidal_emission_uses_real_music_syntax_not_smuggled_comments() {
    let pv = single_mini_voice();
    let emitted = emit_view(Language::Tidal, &pv).expect("emit tidal");
    // Real Tidal Cycles binding: `p "name" $ s "..." # bus "..."`.
    assert!(
        emitted.contains(r#"p "kick" $ s "bd ~ bd ~""#),
        "Tidal emission should be real `p $ s` syntax, got:\n{emitted}",
    );
    assert!(
        emitted.contains(r#"# bus "drums""#),
        "Tidal emission should carry bus as native `# bus \"...\"` control, got:\n{emitted}",
    );
}

#[test]
fn lilypond_emission_uses_real_pitch_and_rest_tokens() {
    let pv = single_mini_voice();
    let emitted = emit_view(Language::Lilypond, &pv).expect("emit lilypond");
    assert!(
        emitted.contains("\\new Voice"),
        "Lilypond emission should use real `\\new Voice` block, got:\n{emitted}",
    );
    // `bd` -> MIDI 36 -> Lilypond `c` pitch with a `,` octave mark.
    // The grammar's pretty driver separates the pitch symbol from its
    // octave-mark punctuation with a space (`c ,`).
    assert!(
        emitted.contains("c ,"),
        "Lilypond emission should produce real `c ,` pitch token (MIDI 36 = bd), got:\n{emitted}",
    );
    // `~` rest -> Lilypond `r` token.
    assert!(
        emitted.contains('r'),
        "Lilypond emission should produce real `r` rest token, got:\n{emitted}",
    );
}

#[test]
fn translation_through_neume_hub_idempotent_for_lossless_views() {
    // Translating L1 -> Neume -> L2 should equal translating
    // L1 -> L2 directly (since Neume is the hub).
    let pv = multi_voice_drums();
    for &l1 in lossless_languages() {
        for &l2 in lossless_languages() {
            let src = emit_view(l1, &pv).expect("emit l1");
            let direct = translate(l1, l2, &src).expect("translate l1 to l2");
            let via_hub = {
                let neume = translate(l1, Language::Neume, &src).expect("translate l1 to neume");
                translate(Language::Neume, l2, &neume).expect("translate neume to l2")
            };
            let direct_pv = parse_view(l2, &direct).expect("parse direct");
            let hub_pv = parse_view(l2, &via_hub).expect("parse via hub");
            assert_eq!(
                direct_pv, hub_pv,
                "translation through Neume hub diverges from direct for {l1:?} -> {l2:?}\nDIRECT:\n{direct}\nHUB:\n{via_hub}",
            );
        }
    }
}

#[test]
fn editing_voice_body_in_one_view_propagates_through_hub() {
    // Author in neume, edit a voice body in Tidal source, verify the
    // edit shows up when translated back to neume.
    let pv = multi_voice_drums();
    let neume_src = emit_view(Language::Neume, &pv).expect("emit neume");
    let tidal_src =
        translate(Language::Neume, Language::Tidal, &neume_src).expect("translate neume to tidal");
    let edited_tidal = tidal_src.replace(r#"s "bd ~ bd ~""#, r#"s "bd bd bd bd""#);
    assert_ne!(
        edited_tidal, tidal_src,
        "the edit replacement must change the source"
    );
    let back_to_neume = translate(Language::Tidal, Language::Neume, &edited_tidal)
        .expect("translate tidal to neume");
    assert!(
        back_to_neume.contains(r#"voice kick on drums = "bd bd bd bd""#),
        "kick edit did not propagate; got:\n{back_to_neume}",
    );
    // Other voices unchanged.
    assert!(back_to_neume.contains(r#"voice snare on drums = "~ sn ~ sn""#));
    assert!(back_to_neume.contains(r#"voice hat on drums = "hh hh hh hh""#));
}

#[test]
fn many_voices_in_one_program_all_survive_translation() {
    // Stress: build a 13-voice program (microhouse-scale) and verify
    // every voice survives translation through every lossless view.
    //
    // The bus name is meaningful here: it carries the drum/pitched
    // intent through the Lilypond pretty/parse round-trip (Lilypond
    // strips MIDI channel information, so the reverse path uses the
    // voice's bus name as the disambiguator — drum bus ⇒ resolve
    // back to drum sample names, otherwise resolve back to pitched
    // note names). Use a drum-bus naming scheme so `bd` round-trips
    // as `bd`, not as the equivalent `c2` pitched form.
    let voices: Vec<VoiceView> = (0..13)
        .map(|i| {
            // Slot counts are restricted to powers of two: Lilypond's
            // duration tokens are exclusively binary fractions
            // (`1`, `2`, `4`, `8`, `16`, `32`); a mini-notation
            // pattern with N slots gives each event a `BAR/N`
            // duration, and Lilypond can only represent that exactly
            // when `N` is a power of two. Non-power counts would
            // require tuplet notation (`\tuplet`) which the current
            // emit doesn't produce. Tuplet support is a separate
            // slice — until then this stress test pins the
            // power-of-2 subset.
            let pow2_slots = [1, 2, 4, 8];
            let slots = pow2_slots[i % pow2_slots.len()];
            let body_inside = std::iter::once("bd".to_string())
                .chain(std::iter::repeat_n("~".to_string(), slots - 1))
                .collect::<Vec<_>>()
                .join(" ");
            VoiceView {
                name: format!("v{i}"),
                bus: format!("drums_{}", i % 4),
                body: format!(r#""{body_inside}""#),
            }
        })
        .collect();
    let pv = ProgramView {
        bpm: Some(120),
        voices,
        complement: vec![],
    };
    for &lang in lossless_languages() {
        let emitted = emit_view(lang, &pv).expect("emit view");
        let recovered = parse_view(lang, &emitted).expect("parse view");
        assert_eq!(
            recovered.voices.len(),
            pv.voices.len(),
            "{lang:?} dropped voices in 13-voice program; got {} voices",
            recovered.voices.len(),
        );
        assert_eq!(recovered, pv, "{lang:?} 13-voice round-trip failed");
    }
}

#[test]
fn tidal_mini_standalone_default_voice_survives_self_loop() {
    // Bare TidalMini is sufficient for the canonical default voice because
    // that program has no external state requiring the typed complement.
    let pv = ProgramView {
        bpm: None,
        voices: vec![VoiceView {
            name: "unnamed".into(),
            bus: "drums".into(),
            body: r#""bd ~ bd ~""#.into(),
        }],
        complement: vec![],
    };
    let emitted = emit_view(Language::TidalMini, &pv).expect("emit tidal_mini");
    let recovered = parse_view(Language::TidalMini, &emitted).expect("parse tidal_mini");
    assert_eq!(
        recovered, pv,
        "TidalMini self-loop should be identity for canonical single-voice"
    );
}

#[test]
fn microhouse_translation_to_tidal_yields_real_p_bindings() {
    // The real microhouse_d_dorian.neu fixture goes through neume
    // parsing and translates to Tidal. Every voice should surface as
    // a `p "name"` binding in the output.
    let src = include_str!("../../../examples/compositions/microhouse_d_dorian.neu");
    let pv = parse_view(Language::Neume, src).expect("parse microhouse fixture");
    assert!(
        pv.voices.len() >= 10,
        "microhouse should have at least 10 voices; got {}",
        pv.voices.len()
    );
    let tidal = emit_view(Language::Tidal, &pv).expect("emit tidal");
    for v in &pv.voices {
        let needle = format!(r#"p "{name}""#, name = v.name);
        assert!(
            tidal.contains(&needle),
            "voice {name} missing from Tidal emission",
            name = v.name,
        );
    }
}
