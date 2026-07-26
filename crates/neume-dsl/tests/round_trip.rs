//! Round-trip tests: parse a real `.neu` source, walk it into the
//! AST, unparse, and confirm we get back to a structurally-equal AST.

use neume_dsl::{Expr, Program, Span, Stmt, parse, unparse};

/// Wrap `body` in a single `let x = ...` declaration, unparse the
/// program, parse it back, and assert the resulting AST is structurally
/// equal. This exercises the expression unparser (precedence and
/// parenthesisation) end to end through the real parser.
fn expr_round_trips(body: Expr) {
    let prog = Program {
        statements: vec![Stmt::LetDecl {
            span: Span::default(),
            name: "x".into(),
            value: body,
        }],
    };
    let printed = unparse(&prog);
    let reparsed = parse(&printed).expect("reparse");
    assert_eq!(
        prog, reparsed,
        "expression failed structural round-trip\n--- printed ---\n{printed}",
    );
}

fn ident(name: &str) -> Expr {
    Expr::Identifier {
        span: Span::default(),
        name: name.into(),
    }
}

#[test]
fn right_nested_pipe_round_trips() {
    // Pipe is left-associative in the grammar, so a right-nested
    // `Pipe { a, Pipe { b, c } }` must unparse with parentheses around
    // the right operand to survive a re-parse.
    expr_round_trips(Expr::Pipe {
        span: Span::default(),
        left: Box::new(ident("a")),
        right: Box::new(Expr::Pipe {
            span: Span::default(),
            left: Box::new(ident("b")),
            right: Box::new(ident("c")),
        }),
    });
}

#[test]
fn mixed_compose_over_stack_round_trips() {
    // Stack binds tighter than Compose, so `Compose { Stack { a, b }, c }`
    // needs no parentheses, while the reverse nesting would.
    expr_round_trips(Expr::Compose {
        left: Box::new(Expr::Stack {
            left: Box::new(ident("a")),
            right: Box::new(ident("b")),
        }),
        right: Box::new(ident("c")),
    });
}

#[test]
fn compose_under_stack_round_trips() {
    // Compose is looser than Stack, so `Stack { Compose { a, b }, c }`
    // must parenthesise the left Compose to round-trip.
    expr_round_trips(Expr::Stack {
        left: Box::new(Expr::Compose {
            left: Box::new(ident("a")),
            right: Box::new(ident("b")),
        }),
        right: Box::new(ident("c")),
    });
}

#[test]
fn arithmetic_precedence_round_trips() {
    // `(a + b) * c` keeps its parentheses; `a + b * c` does not.
    expr_round_trips(Expr::BinOp {
        op: "*".into(),
        left: Box::new(Expr::BinOp {
            op: "+".into(),
            left: Box::new(ident("a")),
            right: Box::new(ident("b")),
        }),
        right: Box::new(ident("c")),
    });
    expr_round_trips(Expr::BinOp {
        op: "-".into(),
        left: Box::new(ident("a")),
        right: Box::new(Expr::BinOp {
            op: "-".into(),
            left: Box::new(ident("b")),
            right: Box::new(ident("c")),
        }),
    });
}

#[test]
fn unary_over_binop_round_trips() {
    // Unary binds tighter than any arithmetic binop, so `-(a + b)` must
    // parenthesise its operand.
    expr_round_trips(Expr::Unary {
        op: "-".into(),
        operand: Box::new(Expr::BinOp {
            op: "+".into(),
            left: Box::new(ident("a")),
            right: Box::new(ident("b")),
        }),
    });
}

fn round_trip(source: &str) -> String {
    let prog = parse(source).expect("first parse");
    let printed = unparse(&prog);
    let reparsed = parse(&printed).expect("reparse");
    assert_eq!(
        prog, reparsed,
        "ASTs differ after round-trip:\noriginal:\n{source}\nprinted:\n{printed}",
    );
    printed
}

#[test]
fn directive_round_trips() {
    let printed = round_trip("@bpm 128\n");
    assert_eq!(printed, "@bpm 128\n");
}

#[test]
fn free_abelian_gis_walk_round_trips() {
    round_trip(
        "voice lattice on synth = walk lattice over :ji_5_limit from [0, 0, 0] step { [0, 0, 0]:2, [0, 1, -1]:1, [0, -1, 1]:1 } every 1/4\n",
    );
}

#[test]
fn theory_decl_round_trips() {
    let printed = round_trip("theory pitch : recipe\n");
    assert_eq!(printed.trim(), "theory pitch : recipe");
}

#[test]
fn voice_decl_with_pipe_round_trips() {
    let printed = round_trip("voice kick on drums = \"bd ~\" |> humanize\n");
    assert_eq!(printed.trim(), "voice kick on drums = \"bd ~\" |> humanize");
}

#[test]
fn import_with_alias_round_trips() {
    let printed = round_trip("import 'tradition/carnatic' as carnatic\n");
    assert_eq!(printed.trim(), "import 'tradition/carnatic' as carnatic");
}

#[test]
fn export_decl_round_trips() {
    let printed = round_trip("export a, b, c\n");
    assert_eq!(printed.trim(), "export a, b, c");
}

#[test]
fn let_decl_with_call_round_trips() {
    let printed = round_trip("let x = mk(arg1, key=42)\n");
    assert_eq!(printed.trim(), "let x = mk(arg1, key=42)");
}

#[test]
fn three_statement_program_round_trips() {
    let source = concat!(
        "@bpm 124\n",
        "import 'genres/techno'\n",
        "voice kick on drums = \"bd ~\" |> humanize\n",
    );
    let prog = parse(source).unwrap();
    assert_eq!(prog.statements.len(), 3);
    matches!(&prog.statements[0], Stmt::Directive { .. });
    matches!(&prog.statements[1], Stmt::ImportDecl { .. });
    matches!(&prog.statements[2], Stmt::VoiceDecl { .. });
    let printed = unparse(&prog);
    let reparsed = parse(&printed).unwrap();
    assert_eq!(prog, reparsed);
}

#[test]
fn album_decl_round_trips() {
    let printed = round_trip("album finalcut = expr\n");
    assert_eq!(printed.trim(), "album finalcut = expr");
}

#[test]
fn cue_and_on_cue_round_trip() {
    let printed = round_trip("cue 'drop' = trigger\non cue 'drop' : action\n");
    assert!(printed.contains("cue 'drop' = trigger"));
    assert!(printed.contains("on cue 'drop' : action"));
}

#[test]
fn constraint_decl_round_trips() {
    let printed = round_trip("constraint myc(a, b) = body\n");
    assert_eq!(printed.trim(), "constraint myc(a, b) = body");
}

#[test]
fn zoom_block_round_trips() {
    let printed = round_trip("zoom section 'A' where\n    @bpm 128\n");
    assert!(printed.contains("zoom section 'A' where"));
    assert!(printed.contains("    @bpm 128"));
}

#[test]
fn module_decl_round_trips_with_extends_and_exports() {
    let source = "module M extends parent exports a, b where\n    @bpm 124\n";
    let printed = round_trip(source);
    assert!(printed.contains("module M"));
    assert!(printed.contains("extends parent"));
    assert!(printed.contains("exports a, b"));
    assert!(printed.contains("    @bpm 124"));
}

#[test]
fn qualified_ident_round_trips() {
    let printed = round_trip("let x = a.b.c\n");
    assert_eq!(printed.trim(), "let x = a.b.c");
}

#[test]
fn if_expr_round_trips() {
    let printed = round_trip("let x = if cond then a else b\n");
    assert!(printed.contains("if cond then a else b"));
}

#[test]
fn perform_branch_commit_round_trip() {
    let source = "let x = perform op(arg1, arg2)\n\
                  let y = branch :tag body\n\
                  let z = commit :tag\n";
    let printed = round_trip(source);
    assert!(printed.contains("perform op(arg1, arg2)"));
    assert!(printed.contains("branch :tag body"));
    assert!(printed.contains("commit :tag"));
}

#[test]
fn macro_decl_with_params_and_body_round_trips() {
    let printed = round_trip("macro fade(speed, depth) = body\n");
    assert!(printed.contains("macro fade(speed, depth)"));
}

#[test]
fn mod_decl_with_lfo_source_round_trips() {
    let printed = round_trip("mod wob = lfo rate=2\n");
    assert!(printed.contains("mod wob = lfo"));
    assert!(printed.contains("rate=2"));
}

#[test]
fn mod_decl_with_cc_round_trips() {
    let printed = round_trip("mod modwheel = cc 1\n");
    assert!(printed.contains("mod modwheel = cc 1"));
}

#[test]
fn send_decl_round_trips() {
    let printed = round_trip("send rev : reverb mix=0\n");
    assert!(printed.contains("send rev : reverb"));
    assert!(printed.contains("mix=0"));
}

#[test]
fn scene_decl_with_actions_round_trips() {
    let printed = round_trip("scene 'drop' = mute [kick], unmute all\n");
    assert!(printed.contains("scene 'drop'"));
    assert!(printed.contains("mute"));
    assert!(printed.contains("unmute all"));
}

#[test]
fn device_decl_round_trips() {
    let printed = round_trip("device dt = elektron.digitakt { ch=10 }\n");
    assert!(printed.contains("device dt = elektron.digitakt"));
    assert!(printed.contains("ch=10"));
}

#[test]
fn surface_decl_with_clauses_round_trips() {
    let printed = round_trip(
        "surface launchpad\n    layout grid_8x8\n    control_protocol 'launchpad_pro'\n",
    );
    assert!(printed.contains("surface launchpad"));
    assert!(printed.contains("layout grid_8x8"));
    assert!(printed.contains("control_protocol 'launchpad_pro'"));
}

#[test]
fn mapping_decl_with_binding_round_trips() {
    let source = "mapping launchpad =\n    pad 5 -> kick\n";
    let printed = round_trip(source);
    assert!(printed.contains("mapping launchpad ="));
    assert!(printed.contains("    pad 5 -> kick"));
}

#[test]
fn full_surface_example_round_trips() {
    let source = include_str!("../../../examples/smoke/full_surface.neu");
    round_trip(source);
}

#[test]
fn parametric_module_round_trips() {
    let source = "module Pelog(root : Pitch, transpose : Number = 0) where\n    let scale = 1\n";
    let printed = round_trip(source);
    assert!(printed.contains("module Pelog(root : Pitch, transpose : Number = 0)"));
}

#[test]
fn unparametric_module_still_round_trips() {
    let source = "module Mode extends Base exports a, b where\n    let x = 1\n";
    let printed = round_trip(source);
    assert!(printed.contains("module Mode extends Base exports a, b"));
}

#[test]
fn numeric_units_round_trip() {
    for source in [
        "let a = 200ms\n",
        "let a = 20cents\n",
        "let a = 8hz\n",
        "let a = 0.5dB\n",
        "let a = 4bars\n",
    ] {
        round_trip(source);
    }
}

#[test]
fn arc_expr_round_trips() {
    let printed = round_trip("let a = arc [p1, p2, p3] curve :sunset\n");
    assert!(printed.contains("arc [p1, p2, p3] curve :sunset"));
}

#[test]
fn automate_expr_round_trips() {
    let printed = round_trip("let a = automate :exp from 200 to 6000 over 8 bars\n");
    assert!(printed.contains("automate :exp from 200 to 6000 over 8 bars"));
}

#[test]
fn loop_forever_expr_round_trips() {
    let printed = round_trip("let l = loop forever step\n");
    assert!(printed.contains("loop forever step"));
}

#[test]
fn cycle_expr_round_trips() {
    let printed = round_trip("let c = cycle ostinato\n");
    assert!(printed.contains("cycle ostinato"));
}

#[test]
fn weighted_choice_expr_round_trips() {
    let printed = round_trip("let r = weighted_choice [(0.7, \"a\"), (0.3, \"b\")]\n");
    assert!(printed.contains("weighted_choice [(0.7, \"a\"), (0.3, \"b\")]"));
}

#[test]
fn weighted_choice_nests() {
    let source = concat!(
        "let r = weighted_choice [",
        "(0.5, weighted_choice [(0.3, \"a\"), (0.7, \"b\")]), ",
        "(0.5, \"c\")",
        "]\n",
    );
    let printed = round_trip(source);
    assert!(printed.contains("weighted_choice [(0.5, weighted_choice"));
}

#[test]
fn tuple_expr_round_trips() {
    let printed = round_trip("let t = (1, 2, 3)\n");
    assert!(printed.contains("(1, 2, 3)"));
}

#[test]
fn weighted_choice_tuple_list_round_trips() {
    let printed = round_trip("let probs = [(0.7, \"a\"), (0.2, \"b\"), (0.1, \"c\")]\n");
    assert!(printed.contains("(0.7, \"a\")"));
    assert!(printed.contains("(0.2, \"b\")"));
    assert!(printed.contains("(0.1, \"c\")"));
}

#[test]
fn binop_comparison_operators_round_trip() {
    for op in ["==", "!=", "<", "<=", ">", ">="] {
        let source = format!("let r = a {op} b\n");
        let printed = round_trip(&source);
        assert!(printed.contains(&format!("a {op} b")), "missing {op}");
    }
}

#[test]
fn binop_logical_and_round_trips() {
    let printed = round_trip("let r = a && b\n");
    assert!(printed.contains("a && b"));
}

#[test]
fn mapping_explicit_list_sensor_index_round_trips() {
    let source = "mapping ctrl :=\n    pad [1, 2, 3] -> snare\n";
    let printed = round_trip(source);
    assert!(printed.contains("pad [1, 2, 3]"));
}

#[test]
fn mapping_2d_pair_sensor_index_round_trips() {
    let source = "mapping ctrl :=\n    pad 2, 3 -> snare\n";
    let printed = round_trip(source);
    assert!(printed.contains("pad 2, 3"));
}

#[test]
fn bus_decl_projection_round_trips() {
    let printed = round_trip("bus mixer = output |> reverb(decay=2.0)\n");
    assert_eq!(printed.trim(), "bus mixer = output |> reverb(decay=2.0)");
}

#[test]
fn bus_decl_projection_with_attrs_round_trips() {
    let printed = round_trip("bus mixer @ gain=2 = output |> compressor\n");
    assert!(printed.contains("bus mixer"));
    assert!(printed.contains("gain=2"));
    assert!(printed.contains("= output |> compressor"));
}

#[test]
fn mapping_event_rule_press_round_trips() {
    let source = "mapping ctrl :=\n    on press pad 5 : trigger(kick)\n";
    let printed = round_trip(source);
    assert!(printed.contains("on press pad 5"));
    assert!(printed.contains("trigger(kick)"));
}

#[test]
fn mapping_event_rule_with_duration_round_trips() {
    let source = "mapping ctrl :=\n    on hold pad 7 500 ms : record\n";
    let printed = round_trip(source);
    assert!(printed.contains("on hold pad 7"));
    assert!(printed.contains("500 ms"));
    assert!(printed.contains(": record"));
}

#[test]
fn surface_decl_preserves_clause_order() {
    let source =
        "surface ctrl\n    control_protocol 'launchpad_pro'\n    layout grid_8x8\n    caps rgb\n";
    let printed = round_trip(source);
    let cp = printed.find("control_protocol").unwrap();
    let lo = printed.find("layout").unwrap();
    let cp_pos = printed.find("caps").unwrap();
    assert!(cp < lo, "control_protocol should precede layout");
    assert!(lo < cp_pos, "layout should precede caps");
}

#[test]
fn transform_decl_long_form_round_trips() {
    let source = "transform carnatic_to_western : raga -> diatonic where\n    ra1 \u{21A6} C\n";
    let printed = round_trip(source);
    assert!(printed.contains("transform carnatic_to_western : raga -> diatonic where"));
    assert!(printed.contains("ra1 \u{21A6} C"));
}

#[test]
fn transform_decl_long_form_with_rules_and_complement_round_trips() {
    let source = "transform carnatic_to_western : raga -> diatonic where\n    ra1 \u{21A6} C\n    complement gamaka, alapana\n";
    let printed = round_trip(source);
    assert!(printed.contains("ra1 \u{21A6} C"));
    assert!(printed.contains("complement gamaka, alapana"));
}

#[test]
fn section_decl_cycles_unit_round_trips() {
    let printed = round_trip("section 'B' cycles 0..4 voices [lead]\n");
    assert_eq!(printed.trim(), "section 'B' cycles 0..4 voices [lead]");
}

#[test]
fn section_decl_gongans_unit_round_trips() {
    let printed = round_trip("section 'gendhing' gongans 0..2 voices [bonang]\n");
    assert_eq!(
        printed.trim(),
        "section 'gendhing' gongans 0..2 voices [bonang]"
    );
}

#[test]
fn section_decl_voices_all_round_trips() {
    let printed = round_trip("section 'main' bars 0..32 voices all\n");
    assert_eq!(printed.trim(), "section 'main' bars 0..32 voices all");
}

#[test]
fn section_decl_free_round_trips() {
    let printed = round_trip("section 'intro' free voices [drone]\n");
    assert_eq!(printed.trim(), "section 'intro' free voices [drone]");
}

#[test]
fn section_decl_with_scene_intensity_theory_round_trips() {
    let source = "section 'A' bars 0..16 voices [kick] scene main intensity 0.8 theory pitch : C\n";
    let printed = round_trip(source);
    assert!(printed.contains("scene main"));
    assert!(printed.contains("intensity 0.8"));
    assert!(printed.contains("theory pitch : C"));
}

#[test]
fn improv_decl_multi_voice_with_seed_round_trips() {
    let printed = round_trip("improv kernel walk on lead, pad seed 42\n");
    assert_eq!(printed.trim(), "improv kernel walk on lead, pad seed 42");
}

#[test]
fn improv_decl_with_state_round_trips() {
    let source =
        "improv kernel walk on lead seed 7 where\n    state phase = 0\n    state rate = 1\n";
    let printed = round_trip(source);
    assert!(printed.contains("state phase = 0"));
    assert!(printed.contains("state rate = 1"));
}

#[test]
fn improv_decl_with_handler_round_trips() {
    let source = concat!(
        "improv kernel walk on lead where\n",
        "    handler\n",
        "        tick() -> step\n",
        "        branch(p) -> :left\n",
    );
    let prog = parse(source).expect("first parse");
    let printed = unparse(&prog);
    let reparsed = parse(&printed).expect("reparse");
    assert_eq!(prog, reparsed);
    assert!(printed.contains("handler"));
    assert!(printed.contains("tick() -> step"));
    assert!(printed.contains("branch(p) -> :left"));
}

#[test]
fn bus_decl_midi_target_round_trips() {
    let printed = round_trip("bus drums : midi 'Drum Bus'\n");
    assert_eq!(printed.trim(), "bus drums : midi 'Drum Bus'");
}

#[test]
fn bus_decl_synth_target_named_preset_round_trips() {
    let printed = round_trip("bus piano : synth 'epiano'\n");
    assert_eq!(printed.trim(), "bus piano : synth :epiano");
}

#[test]
fn bus_decl_synth_target_default_round_trips() {
    let printed = round_trip("bus lead : synth\n");
    assert_eq!(printed.trim(), "bus lead : synth");
}

#[test]
fn ast_serializes_with_form_and_stmt_tags() {
    let prog = parse("voice kick on drums = mid\n").unwrap();
    let json = serde_json::to_string(&prog).unwrap();
    assert!(json.contains("\"stmt\":\"voice\""));
    assert!(json.contains("\"form\":\"ident\""));
}

// ===== Fixture-driven property round-trip =====
//
// For a representative set of fixtures under `examples/{small,compositions,smoke}`, assert
//   `parse(src)  ==  parse(unparse(parse(src)))`
// so the unparser stays a strict left-inverse of the parser modulo
// whitespace and comments. New fixtures get picked up automatically
// by adding a test below; we keep them as named `#[test]` functions
// (rather than a `glob!` macro) so failures point at the offending
// fixture by name.

fn round_trip_fixture(source: &str) {
    let prog = parse(source).expect("first parse");
    let printed = unparse(&prog);
    let reparsed = parse(&printed).expect("reparse");
    assert_eq!(
        prog, reparsed,
        "fixture failed structural round-trip\n--- printed ---\n{printed}",
    );
}

#[test]
fn fixture_hello_round_trips() {
    round_trip_fixture(include_str!(
        "../../../examples/small/directives/bpm_key_meter.neu"
    ));
}

#[test]
fn fixture_drum_loop_round_trips() {
    round_trip_fixture(include_str!(
        "../../../examples/small/sections/section_and_loops.neu"
    ));
}

#[test]
fn fixture_fugue_a_minor_round_trips() {
    round_trip_fixture(include_str!(
        "../../../examples/book/fugue/04-complete-fugue.neu"
    ));
}

#[test]
fn fixture_full_surface_round_trips() {
    round_trip_fixture(include_str!("../../../examples/smoke/full_surface.neu"));
}

#[test]
fn fixture_transform_pipeline_round_trips() {
    round_trip_fixture(include_str!(
        "../../../examples/small/transforms/transform_pipeline.neu"
    ));
}

// ===== Plugin instrument buses, plugin effect slots, param mapping =====

#[test]
fn bus_vst3_with_plugin_round_trips() {
    use neume_dsl::PortKind;
    use neume_dsl::ast::BusBody;
    let src =
        "bus prophet : vst3 '/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3' plugin 'Prophet-5 V'\n";
    let printed = round_trip(src);
    assert!(printed.contains("vst3 '/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3'"));
    assert!(printed.contains("plugin 'Prophet-5 V'"));
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::BusDecl {
            body: BusBody::Target(t),
            ..
        } => {
            assert_eq!(t.kind, PortKind::Vst3);
            assert_eq!(t.value, "/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3");
            assert_eq!(t.plugin.as_deref(), Some("Prophet-5 V"));
        }
        other => panic!("expected BusDecl with Vst3 target, got {other:?}"),
    }
}

#[test]
fn bus_vst3_without_plugin_round_trips() {
    use neume_dsl::PortKind;
    use neume_dsl::ast::BusBody;
    let src = "bus inst : vst3 '/x.vst3'\n";
    round_trip(src);
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::BusDecl {
            body: BusBody::Target(t),
            ..
        } => {
            assert_eq!(t.kind, PortKind::Vst3);
            assert_eq!(t.value, "/x.vst3");
            assert!(t.plugin.is_none());
        }
        other => panic!("expected BusDecl with Vst3 target, got {other:?}"),
    }
}

#[test]
fn bus_clap_with_plugin_round_trips() {
    use neume_dsl::PortKind;
    use neume_dsl::ast::BusBody;
    let src = "bus pad : clap '/Library/Audio/Plug-Ins/CLAP/Surge XT.clap' plugin 'org.surge-synth-team.surge-xt'\n";
    let printed = round_trip(src);
    assert!(printed.contains("clap '/Library/Audio/Plug-Ins/CLAP/Surge XT.clap'"));
    assert!(printed.contains("plugin 'org.surge-synth-team.surge-xt'"));
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::BusDecl {
            body: BusBody::Target(t),
            ..
        } => {
            assert_eq!(t.kind, PortKind::Clap);
            assert_eq!(t.value, "/Library/Audio/Plug-Ins/CLAP/Surge XT.clap");
            assert_eq!(t.plugin.as_deref(), Some("org.surge-synth-team.surge-xt"));
        }
        other => panic!("expected BusDecl with Clap target, got {other:?}"),
    }
}

#[test]
fn bus_clap_without_plugin_round_trips() {
    use neume_dsl::PortKind;
    use neume_dsl::ast::BusBody;
    let src = "bus inst : clap '/y.clap'\n";
    round_trip(src);
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::BusDecl {
            body: BusBody::Target(t),
            ..
        } => {
            assert_eq!(t.kind, PortKind::Clap);
            assert_eq!(t.value, "/y.clap");
            assert!(t.plugin.is_none());
        }
        other => panic!("expected BusDecl with Clap target, got {other:?}"),
    }
}

#[test]
fn send_vst3_effect_slot_round_trips() {
    let src = "send tone : vst3 path='/Library/Audio/Plug-Ins/VST3/Pro-Q 3.vst3' plugin='FabFilter Pro-Q 3'\n";
    let printed = round_trip(src);
    assert!(printed.contains("vst3"));
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::SendDecl { name, chain, .. } => {
            assert_eq!(name, "tone");
            assert_eq!(chain.kind, "vst3");
            let keys: Vec<&str> = chain.kwargs.iter().map(|k| k.key.as_str()).collect();
            assert!(keys.contains(&"path"));
            assert!(keys.contains(&"plugin"));
        }
        other => panic!("expected SendDecl, got {other:?}"),
    }
}

#[test]
fn send_clap_effect_slot_round_trips() {
    let src = "send fx : clap path='/x.clap' plugin='org.foo.bar'\n";
    round_trip(src);
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::SendDecl { name, chain, .. } => {
            assert_eq!(name, "fx");
            assert_eq!(chain.kind, "clap");
        }
        other => panic!("expected SendDecl, got {other:?}"),
    }
}

#[test]
fn fx_decl_walks_to_fxdecl_ast() {
    // `fx <track> : <kind> kw=v` walks to `Stmt::FxDecl` carrying the
    // track name and effect chain, distinct from a `send` declaration.
    let src = "fx lead : saturator drive=12\n";
    round_trip(src);
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::FxDecl { track, chain, .. } => {
            assert_eq!(track, "lead");
            assert_eq!(chain.kind, "saturator");
            assert_eq!(chain.kwargs[0].key, "drive");
        }
        other => panic!("expected FxDecl, got {other:?}"),
    }
}

#[test]
fn send_named_fx_still_parses_as_send_after_fx_keyword() {
    // The `fx` insert keyword must not steal `fx` used as a send name;
    // `send fx : ...` still walks to a `SendDecl` named `fx`.
    let src = "send fx : reverb decay=2\n";
    round_trip(src);
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::SendDecl { name, chain, .. } => {
            assert_eq!(name, "fx");
            assert_eq!(chain.kind, "reverb");
        }
        other => panic!("expected SendDecl, got {other:?}"),
    }
}

#[test]
fn param_mapping_simple_number_round_trips() {
    let src = "param prophet.cutoff = 0.6\n";
    round_trip(src);
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::ParamMapping {
            host, param, expr, ..
        } => {
            assert_eq!(host, "prophet");
            assert_eq!(param, "cutoff");
            assert!(matches!(expr, neume_dsl::ast::Expr::Number { .. }));
        }
        other => panic!("expected ParamMapping, got {other:?}"),
    }
}

#[test]
fn param_mapping_call_expression_round_trips() {
    let src = "param prophet.cutoff = lfo(rate=0.5, depth=0.3, center=0.6)\n";
    round_trip(src);
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::ParamMapping {
            host, param, expr, ..
        } => {
            assert_eq!(host, "prophet");
            assert_eq!(param, "cutoff");
            match expr {
                neume_dsl::ast::Expr::Call { func, kwargs, .. } => {
                    assert_eq!(func, "lfo");
                    assert_eq!(kwargs.len(), 3);
                }
                other => panic!("expected Call expr, got {other:?}"),
            }
        }
        other => panic!("expected ParamMapping, got {other:?}"),
    }
}

#[test]
fn param_mapping_automate_round_trips() {
    let src = "param prophet.resonance = automate :ramp from 0.1 to 0.8 over 8 bars\n";
    round_trip(src);
    let prog = neume_dsl::parse(src).unwrap();
    match &prog.statements[0] {
        Stmt::ParamMapping { expr, .. } => {
            assert!(matches!(expr, neume_dsl::ast::Expr::Automate { .. }));
        }
        other => panic!("expected ParamMapping, got {other:?}"),
    }
}

#[test]
fn param_mapping_serde_round_trips() {
    let src = "param prophet.cutoff = lfo(rate=0.5)\n";
    let prog = neume_dsl::parse(src).unwrap();
    let json = serde_json::to_string(&prog).expect("serialize");
    let back: neume_dsl::Program = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(prog, back);
}

#[test]
fn bus_vst3_serde_round_trips() {
    let src = "bus prophet : vst3 '/x.vst3' plugin 'P'\n";
    let prog = neume_dsl::parse(src).unwrap();
    let json = serde_json::to_string(&prog).expect("serialize");
    let back: neume_dsl::Program = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(prog, back);
}

#[test]
fn fixture_plugin_mapping_demo_round_trips() {
    round_trip_fixture(include_str!(
        "../../../examples/small/bus/bus_vst3_clap.neu"
    ));
}
