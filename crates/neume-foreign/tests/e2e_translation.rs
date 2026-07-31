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

/// Languages that share the executable mini-notation program subset.
///
/// This does not imply that arbitrary source programs in each language are
/// mutually translatable. It means that these targets encode the typed notes,
/// rests, tempo, voice identity, and bus identity used by the fixtures below.
/// TidalMini is excluded because bare mini-notation has no place for the
/// program-level fields.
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
fn opaque_neume_expression_is_rejected_by_executable_foreign_views() {
    let pv = expression_body_voice();
    let neume = emit_view(Language::Neume, &pv).expect("Neume owns its expression syntax");
    assert_eq!(parse_view(Language::Neume, &neume).unwrap(), pv);
    for &lang in lossless_languages()
        .iter()
        .filter(|&&language| language != Language::Neume)
    {
        assert!(
            emit_view(lang, &pv).is_err(),
            "{lang:?} claimed to translate an opaque Neume expression",
        );
    }
}

#[test]
fn nonlinear_and_all_rest_mini_notation_are_outside_the_exact_common_view() {
    for body in [r#""[bd sn]*2""#, r#""~ ~ ~ ~""#] {
        let program = ProgramView {
            bpm: Some(120),
            voices: vec![VoiceView {
                name: "voice".into(),
                bus: "drums".into(),
                body: body.into(),
            }],
            complement: Vec::new(),
        };
        for language in [
            Language::Lilypond,
            Language::Abc,
            Language::SuperCollider,
            Language::Csound,
        ] {
            assert!(
                emit_view(language, &program).is_err(),
                "{language:?} claimed exact translation for {body}",
            );
        }
        let tidal = emit_view(Language::Tidal, &program)
            .expect("Tidal natively supports its complete mini-notation");
        assert_eq!(parse_view(Language::Tidal, &tidal).unwrap(), program);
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
fn voice_name_with_underscores_survives_lilypond_identity_carrier() {
    // The native voice label remains readable while the structural carrier
    // retains the independent bus identity.
    let pv = ProgramView {
        bpm: Some(120),
        voices: vec![VoiceView {
            name: "kick__main".into(),
            bus: "drum__bus".into(),
            body: r#""bd ~""#.into(),
        }],
        complement: vec![],
    };
    let emitted = emit_view(Language::Lilypond, &pv).expect("emit lilypond");
    let recovered = parse_view(Language::Lilypond, &emitted).expect("parse lilypond");
    assert!(emitted.contains("Voice = \"kick__main\""));
    assert!(!emitted.contains("neume_10_kick"));
    assert_eq!(recovered.voices.len(), 1);
    assert_eq!(recovered.voices[0].name, "kick__main");
    assert_eq!(recovered.voices[0].bus, "drum__bus");
}

#[test]
fn tidal_emission_combines_real_music_syntax_with_structural_identity() {
    let pv = single_mini_voice();
    let emitted = emit_view(Language::Tidal, &pv).expect("emit tidal");
    // Real Tidal Cycles binding. The channel keeps its human-facing name and
    // structural carrier metadata retains the bus without a fake control.
    assert!(
        emitted.contains(r#"p "kick" $ s "bd ~ bd ~""#),
        "Tidal emission should be real `p $ s` syntax, got:\n{emitted}",
    );
    assert!(emitted.contains(r#"-- @neume voice kick on drums = """#));
    assert!(!emitted.contains(r#"@neume voice kick on drums = "bd"#));
    assert!(!emitted.contains("# bus"));
}

#[test]
fn structural_carriers_round_trip_exact_complement_without_owning_music() {
    let mut pv = single_mini_voice();
    pv.complement = vec!["section 'A' bars 0..4 voices [kick]".into()];
    for language in [
        Language::Lilypond,
        Language::Abc,
        Language::SuperCollider,
        Language::Csound,
        Language::Tidal,
    ] {
        let emitted = emit_view(language, &pv).expect("emit carrier-backed view");
        assert!(emitted.contains("@neume voice kick on drums = \"\""));
        assert!(!emitted.contains("@neume voice kick on drums = \"bd"));
        assert!(emitted.contains("@neume-complement section 'A'"));
        assert_eq!(
            parse_view(language, &emitted).expect("parse carrier-backed view"),
            pv,
            "carrier round-trip failed for {language:?}\n{emitted}",
        );
    }
}

#[test]
fn structural_carriers_reject_multiline_payloads() {
    let mut pv = single_mini_voice();
    pv.complement = vec!["section 'A'\nvoice injected on drums = \"bd\"".into()];
    for language in [
        Language::Lilypond,
        Language::Abc,
        Language::SuperCollider,
        Language::Csound,
        Language::Tidal,
    ] {
        assert!(
            emit_view(language, &pv).is_err(),
            "{language:?} allowed a multiline carrier payload",
        );
    }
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
    // voice's bus name as the disambiguator: drum bus ⇒ resolve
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
            // slice. Until then this stress test pins the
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
fn full_microhouse_program_reports_untranslatable_structure() {
    // The composition uses Neume declarations and expression bodies outside
    // the executable common subset. Translation must report that boundary
    // rather than producing plausible-looking Tidal with hidden payloads.
    let src = include_str!("../../../examples/compositions/microhouse_d_dorian.neu");
    let pv = parse_view(Language::Neume, src).expect("parse microhouse fixture");
    assert!(
        pv.voices.len() >= 10,
        "microhouse should have at least 10 voices; got {}",
        pv.voices.len()
    );
    assert!(!pv.complement.is_empty());
    assert!(emit_view(Language::Tidal, &pv).is_err());
}

#[test]
fn abc_supercollider_and_csound_emit_native_executable_structures() {
    let pv = melodic_voice();

    let abc = emit_view(Language::Abc, &pv).expect("emit ABC");
    assert!(abc.contains("X:"));
    assert!(abc.contains("K:"));
    assert!(abc.contains('C'));
    assert!(abc.contains("N: @neume voice bass on synth = \"\""));

    let sc = emit_view(Language::SuperCollider, &pv).expect("emit SuperCollider");
    assert!(sc.contains("Pdef"));
    assert!(sc.contains("Pbind"));
    assert!(sc.contains("\\midinote"));
    assert!(sc.contains("// @neume voice bass on synth = \"\""));

    let csound = emit_view(Language::Csound, &pv).expect("emit Csound");
    assert!(csound.contains("<CsoundSynthesizer>"));
    assert!(csound.contains("instr bass"));
    assert!(csound.contains("out oscili"));
    assert!(csound.contains("i \"bass\""));
    assert!(csound.contains("; @neume voice bass on synth = \"\""));
}

#[test]
fn native_pitch_edits_in_every_full_view_translate_back_to_neume() {
    let pv = melodic_voice();

    let abc = emit_view(Language::Abc, &pv).expect("emit ABC");
    let edited_abc = abc.replacen("C,", "D,", 1);
    let neume =
        translate(Language::Abc, Language::Neume, &edited_abc).expect("translate edited ABC");
    assert!(neume.contains(r#"voice bass on synth = "d2 e2 g2 c3""#));

    let sc = emit_view(Language::SuperCollider, &pv).expect("emit SuperCollider");
    let edited_sc = sc.replacen("36", "38", 1);
    let neume = translate(Language::SuperCollider, Language::Neume, &edited_sc)
        .expect("translate edited SuperCollider");
    assert!(neume.contains(r#"voice bass on synth = "d2 e2 g2 c3""#));

    let csound = emit_view(Language::Csound, &pv).expect("emit Csound");
    let edited_csound = csound.replacen(" 36 ", " 38 ", 1);
    let neume = translate(Language::Csound, Language::Neume, &edited_csound)
        .expect("translate edited Csound");
    assert!(neume.contains(r#"voice bass on synth = "d2 e2 g2 c3""#));

    let lilypond = emit_view(Language::Lilypond, &pv).expect("emit Lilypond");
    let edited_lilypond = lilypond.replacen("c ,", "d ,", 1);
    let neume = translate(Language::Lilypond, Language::Neume, &edited_lilypond)
        .expect("translate edited Lilypond");
    assert!(neume.contains(r#"voice bass on synth = "d2 e2 g2 c3""#));

    let tidal = emit_view(Language::Tidal, &pv).expect("emit Tidal");
    let edited_tidal = tidal.replacen("c2", "d2", 1);
    let neume =
        translate(Language::Tidal, Language::Neume, &edited_tidal).expect("translate edited Tidal");
    assert!(neume.contains(r#"voice bass on synth = "d2 e2 g2 c3""#));
}
