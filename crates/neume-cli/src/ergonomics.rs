//! Source ergonomics commands: canonical formatting, surface expansion, and linting.

use std::path::{Path, PathBuf};

use clap::Args;
use neume_dsl::ast::SectionVoices;
use neume_dsl::{Expr, Program, Span, Stmt};

use crate::CliError;

/// `neume fmt FILE` arguments.
#[derive(Args, Debug)]
pub struct FmtArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
    /// Replace the input file with canonical source.
    #[arg(long)]
    pub write: bool,
}

/// `neume expand FILE` arguments.
#[derive(Args, Debug)]
pub struct ExpandArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
}

/// `neume lint FILE` arguments.
#[derive(Args, Debug)]
pub struct LintArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
    /// Apply every safe lint fix and print the resulting source.
    #[arg(long)]
    pub fix: bool,
    /// Replace the input file with the fixed source.
    #[arg(long, requires = "fix")]
    pub write: bool,
}

/// Parse and emit canonical surface syntax.
pub fn run_fmt(args: &FmtArgs) -> Result<(), CliError> {
    let loaded = crate::source::read_and_parse(&args.file)?;
    emit_or_write(&args.file, neume_dsl::unparse(&loaded.program), args.write)
}

/// Parse, lower ergonomic declarations to the core AST, and emit canonical source.
pub fn run_expand(args: &ExpandArgs) -> Result<(), CliError> {
    let loaded = crate::source::read_and_parse(&args.file)?;
    let expanded = neume_dsl::desugar_program(&loaded.program);
    print!("{}", neume_dsl::unparse(&expanded));
    Ok(())
}

/// Diagnose redundant surface syntax and optionally apply safe fixes.
pub fn run_lint(args: &LintArgs) -> Result<(), CliError> {
    let loaded = crate::source::read_and_parse(&args.file)?;
    let diagnostics = lint_program(&loaded.program);
    for diagnostic in &diagnostics {
        let (line, column) = line_column(&loaded.source, diagnostic.span.start as usize);
        crate::DiagnosticEmitter::current().warning(
            "ergonomic_lint",
            format!(
                "{}:{line}:{column}: warning[{}]: {}",
                args.file.display(),
                diagnostic.code,
                diagnostic.message
            ),
        );
    }

    if args.fix {
        let fixed = fix_program(&loaded.program);
        emit_or_write(&args.file, neume_dsl::unparse(&fixed), args.write)?;
    } else if diagnostics.is_empty() {
        println!("{}: no ergonomic issues found", args.file.display());
    } else {
        println!(
            "{}: {} fixable ergonomic issue(s)",
            args.file.display(),
            diagnostics.len()
        );
    }
    Ok(())
}

fn emit_or_write(path: &Path, source: String, write: bool) -> Result<(), CliError> {
    if write {
        std::fs::write(path, source)?;
    } else {
        print!("{source}");
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LintDiagnostic {
    code: &'static str,
    message: String,
    span: Span,
}

fn lint_program(program: &Program) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    lint_scope(&program.statements, None, None, &mut diagnostics);
    diagnostics
}

fn lint_scope(
    statements: &[Stmt],
    inherited_scale: Option<&str>,
    inherited_seed: Option<u64>,
    diagnostics: &mut Vec<LintDiagnostic>,
) {
    let local_scale = statements
        .iter()
        .filter_map(directive_scale)
        .next_back()
        .or(inherited_scale);
    let local_seed = statements
        .iter()
        .filter_map(directive_seed)
        .next_back()
        .or(inherited_seed);
    let declared_voices = declared_voice_names(statements);

    for statement in statements {
        match statement {
            Stmt::Directive {
                span, name, value, ..
            } if name == "@bars" && number_is(value, 1) => diagnostics.push(LintDiagnostic {
                code: "redundant-bars",
                message: "`@bars 1` restates the one-bar default; remove it".to_owned(),
                span: *span,
            }),
            Stmt::Directive {
                span, name, value, ..
            } if name == "@meter" && fraction_is(value, 4, 4) => {
                diagnostics.push(LintDiagnostic {
                    code: "redundant-meter",
                    message: "`@meter 4/4` restates the default meter; remove it".to_owned(),
                    span: *span,
                });
            }
            Stmt::VoiceDecl { span, body, .. } | Stmt::InlineVoiceDecl { span, body, .. } => {
                if local_scale.is_some_and(|scale| final_quantize_matches(body, scale)) {
                    diagnostics.push(LintDiagnostic {
                        code: "implicit-quantize",
                        message:
                            "the final `quantize` matches `@scale` and is applied implicitly; remove it"
                                .to_owned(),
                        span: *span,
                    });
                }
                if let Some(seed) = local_seed {
                    for func in matching_explicit_seeds(body, seed) {
                        diagnostics.push(LintDiagnostic {
                            code: "inherited-seed",
                            message: format!(
                                "`{func}` repeats `@seed {seed}`; omit the seed to inherit it"
                            ),
                            span: *span,
                        });
                    }
                }
            }
            Stmt::LetDecl {
                span, value: body, ..
            }
            | Stmt::BusDecl {
                span,
                body: neume_dsl::BusBody::Projection(body),
                ..
            } => {
                if let Some(seed) = local_seed {
                    for func in matching_explicit_seeds(body, seed) {
                        diagnostics.push(LintDiagnostic {
                            code: "inherited-seed",
                            message: format!(
                                "`{func}` repeats `@seed {seed}`; omit the seed to inherit it"
                            ),
                            span: *span,
                        });
                    }
                }
            }
            Stmt::SectionDecl {
                span,
                voices: SectionVoices::Named { names },
                ..
            }
            | Stmt::LoopDecl {
                span,
                voices: SectionVoices::Named { names },
                ..
            } if same_names(names, &declared_voices) => diagnostics.push(LintDiagnostic {
                code: "all-voices",
                message: "the explicit voice list names every declared voice; write `voices all`"
                    .to_owned(),
                span: *span,
            }),
            Stmt::ModuleDecl { body, .. } => {
                lint_scope(body, local_scale, local_seed, diagnostics);
            }
            _ => {}
        }
    }
}

fn fix_program(program: &Program) -> Program {
    let mut fixed = program.clone();
    fix_scope(&mut fixed.statements, None, None);
    fixed
}

fn fix_scope(
    statements: &mut Vec<Stmt>,
    inherited_scale: Option<String>,
    inherited_seed: Option<u64>,
) {
    let local_scale = statements
        .iter()
        .filter_map(directive_scale)
        .next_back()
        .map(str::to_owned)
        .or(inherited_scale);
    let local_seed = statements
        .iter()
        .filter_map(directive_seed)
        .next_back()
        .or(inherited_seed);
    let declared_voices = declared_voice_names(statements);

    statements.retain(|statement| {
        !matches!(
            statement,
            Stmt::Directive { name, value, .. }
                if (name == "@bars" && number_is(value, 1))
                    || (name == "@meter" && fraction_is(value, 4, 4))
        )
    });

    for statement in statements {
        match statement {
            Stmt::VoiceDecl { body, .. } | Stmt::InlineVoiceDecl { body, .. } => {
                if local_scale
                    .as_deref()
                    .is_some_and(|scale| final_quantize_matches(body, scale))
                {
                    remove_final_quantize(body);
                }
                if let Some(seed) = local_seed {
                    remove_matching_explicit_seeds(body, seed);
                }
            }
            Stmt::LetDecl { value: body, .. }
            | Stmt::BusDecl {
                body: neume_dsl::BusBody::Projection(body),
                ..
            } => {
                if let Some(seed) = local_seed {
                    remove_matching_explicit_seeds(body, seed);
                }
            }
            Stmt::SectionDecl { voices, .. } | Stmt::LoopDecl { voices, .. } => {
                if matches!(voices, SectionVoices::Named { names } if same_names(names, &declared_voices))
                {
                    *voices = SectionVoices::All;
                }
            }
            Stmt::ModuleDecl { body, .. } => {
                fix_scope(body, local_scale.clone(), local_seed);
            }
            _ => {}
        }
    }
}

fn directive_scale(statement: &Stmt) -> Option<&str> {
    match statement {
        Stmt::Directive { name, value, .. } if name == "@scale" => expr_name(value),
        _ => None,
    }
}

fn directive_seed(statement: &Stmt) -> Option<u64> {
    match statement {
        Stmt::Directive { name, value, .. } if name == "@seed" => integer(value),
        _ => None,
    }
}

fn expr_name(expression: &Expr) -> Option<&str> {
    match expression {
        Expr::StringLit { value } => Some(value),
        Expr::Symbol { name } | Expr::Identifier { name, .. } => Some(name),
        _ => None,
    }
}

fn integer(expression: &Expr) -> Option<u64> {
    match expression {
        Expr::Number {
            value,
            unit,
            is_float: false,
        } if unit.is_empty() && *value >= 0.0 && value.fract() == 0.0 => Some(*value as u64),
        _ => None,
    }
}

fn number_is(expression: &Expr, expected: u64) -> bool {
    integer(expression) == Some(expected)
}

fn fraction_is(expression: &Expr, numerator: i64, denominator: i64) -> bool {
    matches!(
        expression,
        Expr::Fraction {
            numerator: got_numerator,
            denominator: got_denominator,
        } if *got_numerator == numerator && *got_denominator == denominator
    )
}

fn final_quantize_matches(expression: &Expr, scale: &str) -> bool {
    let Expr::Pipe { right, .. } = expression else {
        return false;
    };
    matches!(
        right.as_ref(),
        Expr::Call { func, args, kwargs, .. }
            if func == "quantize"
                && kwargs.is_empty()
                && args.len() == 1
                && expr_name(&args[0]).is_some_and(|name| name.eq_ignore_ascii_case(scale))
    )
}

fn remove_final_quantize(expression: &mut Expr) {
    let Expr::Pipe { left, .. } = expression else {
        return;
    };
    *expression = left.as_ref().clone();
}

fn declared_voice_names(statements: &[Stmt]) -> Vec<String> {
    let mut names = Vec::new();
    for statement in statements {
        match statement {
            Stmt::VoiceDecl { name, .. } | Stmt::InlineVoiceDecl { name, .. } => {
                names.push(name.clone());
            }
            Stmt::RoleVoicesDecl { bindings, .. } => {
                names.extend(bindings.iter().map(|binding| binding.voice.clone()));
            }
            _ => {}
        }
    }
    names.sort();
    names.dedup();
    names
}

fn same_names(left: &[String], right: &[String]) -> bool {
    if right.is_empty() {
        return false;
    }
    let mut normalized = left.to_vec();
    normalized.sort();
    normalized.dedup();
    normalized == right
}

fn matching_explicit_seeds(expression: &Expr, seed: u64) -> Vec<String> {
    let mut matches = Vec::new();
    visit_calls(expression, &mut |func, args, kwargs| {
        let named = kwargs
            .iter()
            .any(|kwarg| kwarg.key == "seed" && integer(&kwarg.value) == Some(seed));
        let positional = positional_seed_index(func, args.len())
            .is_some_and(|index| integer(&args[index]) == Some(seed));
        if named || positional {
            matches.push(func.to_owned());
        }
    });
    matches
}

fn remove_matching_explicit_seeds(expression: &mut Expr, seed: u64) {
    visit_calls_mut(expression, &mut |func, args, kwargs| {
        kwargs.retain(|kwarg| !(kwarg.key == "seed" && integer(&kwarg.value) == Some(seed)));
        if let Some(index) = positional_seed_index(func, args.len())
            && integer(&args[index]) == Some(seed)
        {
            args.remove(index);
        }
    });
}

fn positional_seed_index(func: &str, arity: usize) -> Option<usize> {
    match (func, arity) {
        ("humanize" | "mode_walk" | "noise" | "color", 3) => Some(2),
        ("vinyl_drift", 2) => Some(1),
        ("grace", 6) => Some(5),
        ("density", 5) => Some(4),
        ("note_walk" | "random_walk", 4) => Some(3),
        _ => None,
    }
}

fn visit_calls<'a>(
    expression: &'a Expr,
    visitor: &mut impl FnMut(&'a str, &'a [Expr], &'a [neume_dsl::KwArg]),
) {
    match expression {
        Expr::Call {
            func, args, kwargs, ..
        } => {
            visitor(func, args, kwargs);
            for argument in args {
                visit_calls(argument, visitor);
            }
            for kwarg in kwargs {
                visit_calls(&kwarg.value, visitor);
            }
        }
        Expr::Pipe { left, right, .. }
        | Expr::Compose { left, right }
        | Expr::Stack { left, right }
        | Expr::BinOp { left, right, .. } => {
            visit_calls(left, visitor);
            visit_calls(right, visitor);
        }
        Expr::Unary { operand, .. } => visit_calls(operand, visitor),
        Expr::ListExpr { items } | Expr::TupleExpr { items } => {
            for item in items {
                visit_calls(item, visitor);
            }
        }
        Expr::FieldAccess { obj, .. } => visit_calls(obj, visitor),
        Expr::Index { obj, index } => {
            visit_calls(obj, visitor);
            visit_calls(index, visitor);
        }
        Expr::If {
            cond,
            then,
            otherwise,
        } => {
            visit_calls(cond, visitor);
            visit_calls(then, visitor);
            visit_calls(otherwise, visitor);
        }
        Expr::Let { value, body, .. } => {
            visit_calls(value, visitor);
            visit_calls(body, visitor);
        }
        _ => {}
    }
}

fn visit_calls_mut(
    expression: &mut Expr,
    visitor: &mut impl FnMut(&str, &mut Vec<Expr>, &mut Vec<neume_dsl::KwArg>),
) {
    match expression {
        Expr::Call {
            func, args, kwargs, ..
        } => {
            visitor(func, args, kwargs);
            for argument in args {
                visit_calls_mut(argument, visitor);
            }
            for kwarg in kwargs {
                visit_calls_mut(&mut kwarg.value, visitor);
            }
        }
        Expr::Pipe { left, right, .. }
        | Expr::Compose { left, right }
        | Expr::Stack { left, right }
        | Expr::BinOp { left, right, .. } => {
            visit_calls_mut(left, visitor);
            visit_calls_mut(right, visitor);
        }
        Expr::Unary { operand, .. } => visit_calls_mut(operand, visitor),
        Expr::ListExpr { items } | Expr::TupleExpr { items } => {
            for item in items {
                visit_calls_mut(item, visitor);
            }
        }
        Expr::FieldAccess { obj, .. } => visit_calls_mut(obj, visitor),
        Expr::Index { obj, index } => {
            visit_calls_mut(obj, visitor);
            visit_calls_mut(index, visitor);
        }
        Expr::If {
            cond,
            then,
            otherwise,
        } => {
            visit_calls_mut(cond, visitor);
            visit_calls_mut(then, visitor);
            visit_calls_mut(otherwise, visitor);
        }
        Expr::Let { value, body, .. } => {
            visit_calls_mut(value, visitor);
            visit_calls_mut(body, visitor);
        }
        _ => {}
    }
}

fn line_column(source: &str, byte: usize) -> (usize, usize) {
    let prefix = &source[..byte.min(source.len())];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = prefix
        .rsplit_once('\n')
        .map_or(prefix.len(), |(_, tail)| tail.len())
        + 1;
    (line, column)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Program {
        neume_dsl::parse(source).expect("fixture parses")
    }

    #[test]
    fn lint_and_fix_all_safe_canonicalizations() {
        let source = concat!(
            "@bars 1\n",
            "@meter 4/4\n",
            "@seed 7\n",
            "@scale 'dorian'\n",
            "bus keys : synth 'pluck'\n",
            "voice lead on keys = \"60 62\" |> humanize(4, 3, 7) |> quantize(:dorian)\n",
            "voice bass on keys = \"48\"\n",
            "section 'A' bars 0..1 voices [lead, bass]\n",
        );
        let program = parse(source);
        let diagnostics = lint_program(&program);
        assert_eq!(diagnostics.len(), 5);

        let fixed = neume_dsl::unparse(&fix_program(&program));
        assert!(!fixed.contains("@bars"));
        assert!(!fixed.contains("@meter"));
        assert!(fixed.contains("humanize(4, 3)"));
        assert!(!fixed.contains("quantize"));
        assert!(fixed.contains("voices all"));
    }

    #[test]
    fn lint_does_not_remove_a_different_seed_or_scale() {
        let program = parse(concat!(
            "@seed 7\n",
            "@scale 'dorian'\n",
            "bus keys : synth 'pluck'\n",
            "voice lead on keys = \"60\" |> humanize(4, 3, 9) |> quantize(:rast)\n",
        ));
        assert!(lint_program(&program).is_empty());
        let fixed = neume_dsl::unparse(&fix_program(&program));
        assert!(fixed.contains("humanize(4, 3, 9)"));
        assert!(fixed.contains("quantize(:rast)"));
    }

    #[test]
    fn named_seed_is_removed_without_touching_other_keywords() {
        let program = parse(concat!(
            "@seed 11\n",
            "bus keys : synth 'pluck'\n",
            "voice lead on keys = \"60\" |> ornament(:grace, depth=2, seed=11)\n",
        ));
        let fixed = neume_dsl::unparse(&fix_program(&program));
        assert!(fixed.contains("ornament(:grace, depth=2)"));
    }
}
