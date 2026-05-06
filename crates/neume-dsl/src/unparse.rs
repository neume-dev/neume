//! Unparse a [`Program`] back to canonical `.neu` source.
//!
//! The unparser aims for round-trip fidelity: `parse(unparse(parse(s)))
//! == parse(s)` for any program `s`. Whitespace and comments are not
//! preserved; canonical output uses a four-space indent style and
//! single-quoted strings.

use crate::ast::{
    AttrEntry, AttrValue, BusTarget, BusTargetKind, DoStmt, Expr, KwArg, MatchPattern, Program,
    Stmt, ZoomSelector,
};

const PITCH_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

fn format_float(v: f64) -> String {
    // Match Python's `:g` shortest-round-trip-ish style: drop trailing
    // zeros, fall back to a bare integer when the fractional part is
    // empty.
    if v.fract() == 0.0 && v.is_finite() && v.abs() < 1e16 {
        format!("{}.0", v as i64)
    } else {
        let s = format!("{v}");
        if s.contains('.') || s.contains('e') {
            s
        } else {
            format!("{s}.0")
        }
    }
}

fn midi_to_pitch(midi: i32) -> String {
    let octave = midi.div_euclid(12) - 1;
    let pc = midi.rem_euclid(12) as usize;
    format!("{}{octave}", PITCH_NAMES[pc])
}

/// Unparse a single expression.
pub fn unparse_expr(e: &Expr) -> String {
    match e {
        Expr::PitchAtom { midi, original } => {
            if original.is_empty() {
                midi_to_pitch(*midi)
            } else {
                original.clone()
            }
        }
        Expr::Number { value, is_float } => {
            if *is_float {
                format_float(*value)
            } else {
                format!("{}", *value as i64)
            }
        }
        Expr::Fraction {
            numerator,
            denominator,
        } => format!("{numerator}/{denominator}"),
        Expr::Symbol { name } => format!(":{name}"),
        Expr::MiniString { source } => format!("\"{source}\""),
        Expr::StringLit { value } => format!("'{value}'"),
        Expr::Identifier { name } => name.clone(),
        Expr::Pipe { left, right } => format!("{} |> {}", unparse_expr(left), unparse_expr(right)),
        Expr::Compose { left, right } => {
            format!("{} >> {}", unparse_expr(left), unparse_expr(right))
        }
        Expr::Stack { left, right } => format!("{} || {}", unparse_expr(left), unparse_expr(right)),
        Expr::BinOp { op, left, right } => {
            format!("{} {op} {}", unparse_expr(left), unparse_expr(right))
        }
        Expr::Unary { op, operand } => format!("{op}{}", unparse_expr(operand)),
        Expr::Call { func, args, kwargs } => {
            let mut parts: Vec<String> = args.iter().map(unparse_expr).collect();
            for kw in kwargs {
                parts.push(format!("{}={}", kw.key, unparse_expr(&kw.value)));
            }
            format!("{func}({})", parts.join(", "))
        }
        Expr::FieldAccess { obj, field_name } => {
            format!("{}.{field_name}", unparse_expr(obj))
        }
        Expr::Index { obj, index } => format!("{}[{}]", unparse_expr(obj), unparse_expr(index)),
        Expr::ListExpr { items } => {
            let parts: Vec<String> = items.iter().map(unparse_expr).collect();
            format!("[{}]", parts.join(", "))
        }
        Expr::QualifiedIdent { parts } => parts.join("."),
        Expr::If {
            cond,
            then,
            otherwise,
        } => format!(
            "if {} then {} else {}",
            unparse_expr(cond),
            unparse_expr(then),
            unparse_expr(otherwise)
        ),
        Expr::Let { name, value, body } => format!(
            "let {name} = {} in {}",
            unparse_expr(value),
            unparse_expr(body)
        ),
        Expr::Match { scrutinee, cases } => {
            let mut out = format!("match {} with", unparse_expr(scrutinee));
            for case in cases {
                out.push('\n');
                out.push_str(&format!(
                    "{} -> {}",
                    unparse_match_pattern(&case.pat),
                    unparse_expr(&case.body)
                ));
            }
            out.push_str("\nend");
            out
        }
        Expr::Do { body } => {
            let mut out = String::from("do");
            for stmt in body {
                out.push('\n');
                out.push_str(&unparse_do_stmt(stmt));
            }
            out.push_str("\nend");
            out
        }
        Expr::Quote { path, lens } => {
            format!("quote {} into {}", path.join("."), unparse_expr(lens))
        }
        Expr::At { inner, range } => {
            format!(
                "{} at {}",
                unparse_expr(inner),
                crate::unparse::unparse_zoom_selector_pub(range)
            )
        }
        Expr::Perform { op, args } => {
            let parts: Vec<String> = args.iter().map(unparse_expr).collect();
            format!("perform {op}({})", parts.join(", "))
        }
        Expr::Branch { tag, body } => format!("branch :{tag} {}", unparse_expr(body)),
        Expr::Commit { tag } => format!("commit :{tag}"),
    }
}

fn unparse_match_pattern(p: &MatchPattern) -> String {
    match p {
        MatchPattern::Identifier { name } => name.clone(),
        MatchPattern::Symbol { name } => format!(":{name}"),
        MatchPattern::Integer { value } => value.to_string(),
        MatchPattern::StringLit { value } => format!("'{value}'"),
        MatchPattern::Wildcard => "_".into(),
    }
}

fn unparse_do_stmt(s: &DoStmt) -> String {
    match s {
        DoStmt::Let { name, value } => format!("let {name} = {}", unparse_expr(value)),
        DoStmt::Yield { value } => format!("yield {}", unparse_expr(value)),
        DoStmt::Expr { value } => unparse_expr(value),
    }
}

/// Public alias used by the `at` expression unparser to invoke the
/// zoom-selector unparser without exposing it twice.
pub(crate) fn unparse_zoom_selector_pub(s: &ZoomSelector) -> String {
    unparse_zoom_selector(s)
}

fn attr_value(v: &AttrValue) -> String {
    match v {
        AttrValue::Integer(i) => i.to_string(),
        AttrValue::Float(f) => format_float(*f),
        AttrValue::String(s) => format!("'{s}'"),
        AttrValue::Bare(s) => s.clone(),
    }
}

fn target(t: &BusTarget) -> String {
    match t.kind {
        BusTargetKind::Device => format!("device '{}'", t.value),
        BusTargetKind::Osc => format!("osc '{}'", t.value),
        BusTargetKind::Cv => format!("cv {}", t.value),
    }
}

fn attrs_block(entries: &[AttrEntry]) -> String {
    if entries.is_empty() {
        String::new()
    } else {
        let parts: Vec<String> = entries
            .iter()
            .map(|a| format!("{}={}", a.key, attr_value(&a.value)))
            .collect();
        format!(" @ {}", parts.join(", "))
    }
}

fn kwargs_block(kwargs: &[KwArg]) -> String {
    if kwargs.is_empty() {
        String::new()
    } else {
        let parts: Vec<String> = kwargs
            .iter()
            .map(|kw| format!("{}={}", kw.key, unparse_expr(&kw.value)))
            .collect();
        format!(" [{}]", parts.join(", "))
    }
}

/// Unparse a single statement.
pub fn unparse_stmt(s: &Stmt) -> String {
    match s {
        Stmt::Directive { name, value } => format!("{name} {}", unparse_expr(value)),
        Stmt::TheoryDecl { axis, value } => format!("theory {axis} : {}", unparse_expr(value)),
        Stmt::BusDecl {
            name,
            target: t,
            attrs,
        } => {
            format!("bus {name}{} : {}", attrs_block(attrs), target(t))
        }
        Stmt::VoiceDecl { name, bus, body } => {
            format!("voice {name} on {bus} = {}", unparse_expr(body))
        }
        Stmt::SectionDecl {
            name,
            bars,
            voices,
            strategy,
        } => {
            let mut head = format!("section '{name}' bars {}..{}", bars.start, bars.end);
            if !voices.is_empty() {
                head.push_str(&format!(" voices [{}]", voices.join(", ")));
            }
            if !strategy.is_empty() {
                head.push_str(&format!(" strategy {strategy}"));
            }
            head
        }
        Stmt::ImprovDecl {
            kind,
            voice,
            options,
            seed,
        } => {
            let mut head = format!("improv kernel {kind} on {voice}{}", kwargs_block(options));
            if let Some(seed_expr) = seed {
                head.push_str(&format!(" seed {}", unparse_expr(seed_expr)));
            }
            head
        }
        Stmt::LensDecl { name, body } => format!("lens {name} = {}", unparse_expr(body)),
        Stmt::LetDecl { name, value } => format!("let {name} = {}", unparse_expr(value)),
        Stmt::ImportDecl { source, alias } => {
            if alias.is_empty() {
                format!("import '{source}'")
            } else {
                format!("import '{source}' as {alias}")
            }
        }
        Stmt::ExportDecl { names } => format!("export {}", names.join(", ")),
        Stmt::ModuleDecl {
            name,
            extends,
            exports,
            body,
        } => {
            let mut head = format!("module {name}");
            if !extends.is_empty() {
                head.push_str(&format!(" extends {}", extends.join(", ")));
            }
            if !exports.is_empty() {
                head.push_str(&format!(" exports {}", exports.join(", ")));
            }
            let mut out = head;
            for stmt in body {
                out.push('\n');
                out.push_str(&unparse_stmt(stmt));
            }
            out.push_str("\nend");
            out
        }
        Stmt::CueDecl { name, trigger } => {
            format!("cue '{name}' = {}", unparse_expr(trigger))
        }
        Stmt::OnCueDecl { name, body } => {
            format!("on cue '{name}' : {}", unparse_expr(body))
        }
        Stmt::ConstraintDecl { name, params, body } => {
            format!(
                "constraint {name}({}) = {}",
                params.join(", "),
                unparse_expr(body)
            )
        }
        Stmt::ZoomBlock { selector, body } => {
            let mut out = format!("zoom {} :", unparse_zoom_selector(selector));
            for stmt in body {
                out.push('\n');
                out.push_str(&unparse_stmt(stmt));
            }
            out.push_str("\nend");
            out
        }
        Stmt::HookDecl { event, body } => {
            let mut out = event.clone();
            for stmt in body {
                out.push('\n');
                out.push_str(&unparse_stmt(stmt));
            }
            out.push_str("\nend");
            out
        }
        Stmt::AlbumDecl { name, value } => {
            format!("album {name} = {}", unparse_expr(value))
        }
    }
}

fn unparse_zoom_selector(s: &ZoomSelector) -> String {
    match s {
        ZoomSelector::Section { name } => format!("section '{name}'"),
        ZoomSelector::Voice { name, inner } => {
            let mut out = format!("voice {name}");
            if let Some(inner) = inner {
                out.push_str(&format!(" at {}", unparse_zoom_selector(inner)));
            }
            out
        }
        ZoomSelector::Phrase { name } => format!("phrase '{name}'"),
        ZoomSelector::Tick { range } => format!("tick {}..{}", range.start, range.end),
        ZoomSelector::Cycle { range } => format!("cycle {}..{}", range.start, range.end),
    }
}

/// Unparse a whole program. The output ends with a single trailing newline.
pub fn unparse(prog: &Program) -> String {
    let mut out = String::new();
    for s in &prog.statements {
        out.push_str(&unparse_stmt(s));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{BarRange, BusTarget};

    #[test]
    fn directive_unparses_with_leading_at_name() {
        let s = Stmt::Directive {
            name: "@bpm".into(),
            value: Expr::Number {
                value: 128.0,
                is_float: false,
            },
        };
        assert_eq!(unparse_stmt(&s), "@bpm 128");
    }

    #[test]
    fn voice_decl_unparses_with_pipe_body() {
        let s = Stmt::VoiceDecl {
            name: "kick".into(),
            bus: "drums".into(),
            body: Expr::Pipe {
                left: Box::new(Expr::MiniString {
                    source: "bd ~".into(),
                }),
                right: Box::new(Expr::Identifier {
                    name: "humanize".into(),
                }),
            },
        };
        assert_eq!(
            unparse_stmt(&s),
            "voice kick on drums = \"bd ~\" |> humanize"
        );
    }

    #[test]
    fn section_with_voices_and_strategy_round_trips_format() {
        let s = Stmt::SectionDecl {
            name: "A".into(),
            bars: BarRange { start: 0, end: 16 },
            voices: vec!["kick".into(), "snare".into()],
            strategy: "basic".into(),
        };
        assert_eq!(
            unparse_stmt(&s),
            "section 'A' bars 0..16 voices [kick, snare] strategy basic"
        );
    }

    #[test]
    fn bus_decl_with_attrs_and_device_target() {
        let s = Stmt::BusDecl {
            name: "drums".into(),
            target: BusTarget {
                kind: BusTargetKind::Device,
                value: "Elektron/Digitakt".into(),
            },
            attrs: vec![AttrEntry {
                key: "ch".into(),
                value: AttrValue::Integer(10),
            }],
        };
        assert_eq!(
            unparse_stmt(&s),
            "bus drums @ ch=10 : device 'Elektron/Digitakt'"
        );
    }

    #[test]
    fn unparse_emits_trailing_newline() {
        let p = Program {
            statements: vec![Stmt::ExportDecl {
                names: vec!["a".into(), "b".into()],
            }],
        };
        assert_eq!(unparse(&p), "export a, b\n");
    }
}
