//! Lower a neume DSL `ast::Expr` into a `panproto_expr::Expr` so the
//! upstream panproto evaluator and typechecker can operate on it.
//!
//! The lowering is total over the closed subset of the DSL surface
//! that maps onto panproto's lambda-calculus core: numeric / string /
//! symbol / pitch / fraction literals, identifiers, qualified
//! references, lists, tuples (as records keyed by `_0`, `_1`, ...),
//! record constructors, binops (mapped to `BuiltinOp`), unary `-`
//! and `!`, `if`, `let .. in ..`, `match`, `call`, and `field`
//! access.
//!
//! Neume-specific forms that have no direct panproto encoding lower
//! to a typed `App` against a named primitive variable:
//! `pipe(left)(right)`, `compose(a)(b)`, `stack(a)(b)`,
//! `weighted_choice(items)`, `cycle(body)`, `loop_forever(body)`,
//! `arc(items, curve)`, `automate(curve, from, to, span, unit)`,
//! `mini(source)`, `quote(path, transform)`, `at(inner, range)`,
//! `perform(op, args)`, `branch(tag, body)`, `commit(tag)`. The
//! consumer evaluator binds these primitive names to their own
//! semantics (or surfaces them as effect operations).

use std::sync::Arc;

use panproto_expr::{BuiltinOp, Expr as PExpr, Literal, Pattern as PPattern};

use crate::ast::{DoStmt, Expr, KwArg, MatchPattern};
use crate::unparse::unparse_expr;

/// Lower `expr` to a `panproto_expr::Expr`. Total.
#[must_use]
pub fn lower(expr: &Expr) -> PExpr {
    match expr {
        Expr::Number {
            value, is_float, ..
        } => {
            if *is_float || value.fract() != 0.0 {
                PExpr::Lit(Literal::Float(*value))
            } else {
                PExpr::Lit(Literal::Int(*value as i64))
            }
        }
        Expr::Fraction {
            numerator,
            denominator,
        } => PExpr::App(
            Box::new(PExpr::Var(Arc::from("frac"))),
            Box::new(PExpr::List(vec![
                PExpr::Lit(Literal::Int(*numerator)),
                PExpr::Lit(Literal::Int(*denominator)),
            ])),
        ),
        Expr::Symbol { name } => PExpr::App(
            Box::new(PExpr::Var(Arc::from("symbol"))),
            Box::new(PExpr::Lit(Literal::Str(name.clone()))),
        ),
        Expr::StringLit { value } => PExpr::Lit(Literal::Str(value.clone())),
        Expr::MiniString { source } => PExpr::App(
            Box::new(PExpr::Var(Arc::from("mini"))),
            Box::new(PExpr::Lit(Literal::Str(source.clone()))),
        ),
        Expr::Solve { .. } | Expr::SolveChain { .. } | Expr::GisWalk { .. } => {
            prim_call_app("solve", vec![PExpr::Lit(Literal::Str(unparse_expr(expr)))])
        }
        Expr::PitchAtom { midi, .. } => PExpr::App(
            Box::new(PExpr::Var(Arc::from("pitch"))),
            Box::new(PExpr::Lit(Literal::Int(i64::from(*midi)))),
        ),
        Expr::Identifier { name, .. } => PExpr::Var(Arc::from(name.clone())),
        Expr::QualifiedIdent { parts, .. } => PExpr::Var(Arc::from(parts.join("."))),
        Expr::ListExpr { items } => PExpr::List(items.iter().map(lower).collect()),
        Expr::TupleExpr { items } => PExpr::Record(
            items
                .iter()
                .enumerate()
                .map(|(i, e)| (Arc::from(format!("_{i}")), lower(e)))
                .collect(),
        ),
        Expr::RecordExpr { name, fields, .. } => {
            let mut rec: Vec<(Arc<str>, PExpr)> = Vec::with_capacity(fields.len() + 1);
            rec.push((
                Arc::from("__type"),
                PExpr::Lit(Literal::Str(name.join("."))),
            ));
            for KwArg { key, value } in fields {
                rec.push((Arc::from(key.clone()), lower(value)));
            }
            PExpr::Record(rec)
        }
        Expr::Unary { op, operand } => match op.as_str() {
            "-" => PExpr::Builtin(BuiltinOp::Neg, vec![lower(operand)]),
            "!" => PExpr::Builtin(BuiltinOp::Not, vec![lower(operand)]),
            other => prim_call(other, vec![lower(operand)]),
        },
        Expr::BinOp { op, left, right } => {
            let args = vec![lower(left), lower(right)];
            match op.as_str() {
                "+" => PExpr::Builtin(BuiltinOp::Add, args),
                "-" => PExpr::Builtin(BuiltinOp::Sub, args),
                "*" => PExpr::Builtin(BuiltinOp::Mul, args),
                "/" => PExpr::Builtin(BuiltinOp::Div, args),
                "==" => PExpr::Builtin(BuiltinOp::Eq, args),
                "!=" => PExpr::Builtin(BuiltinOp::Neq, args),
                "<" => PExpr::Builtin(BuiltinOp::Lt, args),
                "<=" => PExpr::Builtin(BuiltinOp::Lte, args),
                ">" => PExpr::Builtin(BuiltinOp::Gt, args),
                ">=" => PExpr::Builtin(BuiltinOp::Gte, args),
                "&&" => PExpr::Builtin(BuiltinOp::And, args),
                other => prim_call(other, args),
            }
        }
        Expr::If {
            cond,
            then,
            otherwise,
        } => PExpr::Match {
            scrutinee: Box::new(lower(cond)),
            arms: vec![
                (PPattern::Lit(Literal::Bool(true)), lower(then)),
                (PPattern::Wildcard, lower(otherwise)),
            ],
        },
        Expr::Let { name, value, body } => PExpr::Let {
            name: Arc::from(name.clone()),
            value: Box::new(lower(value)),
            body: Box::new(lower(body)),
        },
        Expr::Match { scrutinee, cases } => PExpr::Match {
            scrutinee: Box::new(lower(scrutinee)),
            arms: cases
                .iter()
                .map(|c| (lower_pattern(&c.pat), lower(&c.body)))
                .collect(),
        },
        Expr::Do { body } => lower_do(body),
        Expr::Call { func, args, .. } => lower_call(func, args),
        Expr::FieldAccess { obj, field_name } => {
            PExpr::Field(Box::new(lower(obj)), Arc::from(field_name.clone()))
        }
        Expr::Index { obj, index } => PExpr::Index(Box::new(lower(obj)), Box::new(lower(index))),
        // Neume-specific compositional operators lower to named
        // primitives so a downstream handler can interpret them.
        Expr::Pipe { left, right, .. } => prim_call_app("pipe", vec![lower(left), lower(right)]),
        Expr::Compose { left, right } => prim_call_app("compose", vec![lower(left), lower(right)]),
        Expr::Stack { left, right } => prim_call_app("stack", vec![lower(left), lower(right)]),
        Expr::WeightedChoice { items, .. } => PExpr::App(
            Box::new(PExpr::Var(Arc::from("weighted_choice"))),
            Box::new(PExpr::List(items.iter().map(lower).collect())),
        ),
        Expr::Seed { label, body } => prim_call_app(
            "seed",
            vec![PExpr::Lit(Literal::Str(label.clone())), lower(body)],
        ),
        Expr::Cycle { body } => PExpr::App(
            Box::new(PExpr::Var(Arc::from("cycle"))),
            Box::new(lower(body)),
        ),
        Expr::LoopForever { body } => PExpr::App(
            Box::new(PExpr::Var(Arc::from("loop_forever"))),
            Box::new(lower(body)),
        ),
        Expr::Arc { items, curve } => prim_call_app(
            "arc",
            vec![
                PExpr::List(items.iter().map(lower).collect()),
                PExpr::Lit(Literal::Str(curve.clone())),
            ],
        ),
        Expr::Automate {
            curve,
            from,
            to,
            span,
            unit,
        } => prim_call_app(
            "automate",
            vec![
                PExpr::Lit(Literal::Str(curve.clone())),
                lower(from),
                lower(to),
                lower(span),
                PExpr::Lit(Literal::Str(unit.clone())),
            ],
        ),
        Expr::Quote { path, transform } => prim_call_app(
            "quote",
            vec![PExpr::Lit(Literal::Str(path.join("."))), lower(transform)],
        ),
        Expr::At { inner, range } => prim_call_app(
            "at",
            vec![
                lower(inner),
                PExpr::Lit(Literal::Str(crate::unparse::unparse_zoom_selector(range))),
            ],
        ),
        Expr::Perform { op, args } => prim_call_app(
            "perform",
            std::iter::once(PExpr::Lit(Literal::Str(op.clone())))
                .chain(args.iter().map(lower))
                .collect(),
        ),
        Expr::Branch { tag, body } => prim_call_app(
            "branch",
            vec![PExpr::Lit(Literal::Str(tag.clone())), lower(body)],
        ),
        Expr::Commit { tag } => PExpr::App(
            Box::new(PExpr::Var(Arc::from("commit"))),
            Box::new(PExpr::Lit(Literal::Str(tag.clone()))),
        ),
    }
}

fn lower_pattern(p: &MatchPattern) -> PPattern {
    match p {
        MatchPattern::Wildcard => PPattern::Wildcard,
        MatchPattern::Identifier { name } => PPattern::Var(Arc::from(name.clone())),
        MatchPattern::Symbol { name } => PPattern::Constructor(Arc::from(name.clone()), vec![]),
        MatchPattern::Integer { value } => PPattern::Lit(Literal::Int(*value)),
        MatchPattern::StringLit { value } => PPattern::Lit(Literal::Str(value.clone())),
    }
}

fn lower_do(body: &[DoStmt]) -> PExpr {
    // do { let x = e; ...; yield v } unfolds into nested Let
    // bindings; trailing yield/expr is the result. If no yield,
    // returns the last expression value (or unit string).
    fn build(rest: &[DoStmt]) -> PExpr {
        if rest.is_empty() {
            return PExpr::Lit(Literal::Null);
        }
        match &rest[0] {
            DoStmt::Let { name, value } => PExpr::Let {
                name: Arc::from(name.clone()),
                value: Box::new(lower(value)),
                body: Box::new(build(&rest[1..])),
            },
            DoStmt::Yield { value } | DoStmt::Expr { value } => {
                if rest.len() == 1 {
                    lower(value)
                } else {
                    // Sequence: evaluate value (side-effect via prim),
                    // then continue.
                    PExpr::Let {
                        name: Arc::from("_"),
                        value: Box::new(lower(value)),
                        body: Box::new(build(&rest[1..])),
                    }
                }
            }
        }
    }
    build(body)
}

fn lower_call(func_name: &str, args: &[Expr]) -> PExpr {
    let mut e = PExpr::Var(Arc::from(func_name.to_owned()));
    for a in args {
        e = PExpr::App(Box::new(e), Box::new(lower(a)));
    }
    e
}

fn prim_call(name: &str, args: Vec<PExpr>) -> PExpr {
    prim_call_app(name, args)
}

fn prim_call_app(name: &str, args: Vec<PExpr>) -> PExpr {
    let mut e = PExpr::Var(Arc::from(name.to_owned()));
    for a in args {
        e = PExpr::App(Box::new(e), Box::new(a));
    }
    e
}

/// Render a panproto `Literal` back to a neume-readable string.
/// Used by callers integrating panproto results into a wider DSL
/// pipeline.
#[must_use]
pub fn literal_to_string(lit: &Literal) -> String {
    match lit {
        Literal::Bool(b) => b.to_string(),
        Literal::Int(i) => i.to_string(),
        Literal::Float(f) => f.to_string(),
        Literal::Decimal(_) | Literal::BigInt(_) | Literal::Temporal(_) => lit.to_string(),
        Literal::Str(s) => format!("\"{s}\""),
        Literal::Bytes(b) => format!("bytes({})", b.len()),
        Literal::Null => "null".to_owned(),
        Literal::Record(fields) => {
            let parts: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{k}={}", literal_to_string(v)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        Literal::List(items) => {
            let parts: Vec<String> = items.iter().map(literal_to_string).collect();
            format!("[{}]", parts.join(", "))
        }
        Literal::Closure { param, .. } => format!("<closure {param}>"),
    }
}

// Defensive: keep unparse_expr in scope so the module compiles even
// if the only consumer is the test below. (Without a public use the
// import would warn as unused.)
#[allow(dead_code)]
fn _keep_unparse(e: &Expr) -> String {
    unparse_expr(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    use panproto_expr::{Env as PEnv, EvalConfig, eval as peval};

    fn extract_value_expr(source: &str) -> Expr {
        let prog = parse(source).unwrap();
        match &prog.statements[0] {
            crate::ast::Stmt::LetDecl { value, .. } => value.clone(),
            other => panic!("expected LetDecl, got {other:?}"),
        }
    }

    #[test]
    fn arithmetic_lowers_and_evaluates_via_panproto() {
        let e = extract_value_expr("let r = 1 + 2 * 3\n");
        let pe = lower(&e);
        let v = peval(&pe, &PEnv::new(), &EvalConfig::default()).unwrap();
        assert_eq!(v, Literal::Int(7));
    }

    #[test]
    fn comparison_lowers_to_eq() {
        let e = extract_value_expr("let r = 1 == 1\n");
        let pe = lower(&e);
        let v = peval(&pe, &PEnv::new(), &EvalConfig::default()).unwrap();
        assert_eq!(v, Literal::Bool(true));
    }

    #[test]
    fn logical_and_lowers() {
        let e = extract_value_expr("let r = 1 < 2 && 2 < 3\n");
        let pe = lower(&e);
        let v = peval(&pe, &PEnv::new(), &EvalConfig::default()).unwrap();
        assert_eq!(v, Literal::Bool(true));
    }

    #[test]
    fn let_in_lowers_to_let() {
        let e = extract_value_expr("let r = let x = 5 in x * 2\n");
        let pe = lower(&e);
        let v = peval(&pe, &PEnv::new(), &EvalConfig::default()).unwrap();
        assert_eq!(v, Literal::Int(10));
    }

    #[test]
    fn record_lowers_with_type_tag() {
        let e = extract_value_expr("let r = Event { t=120, d=240 }\n");
        let pe = lower(&e);
        let v = peval(&pe, &PEnv::new(), &EvalConfig::default()).unwrap();
        match v {
            Literal::Record(fields) => {
                assert_eq!(fields[0].0.as_ref(), "__type");
                assert_eq!(fields[0].1, Literal::Str("Event".into()));
                assert_eq!(fields[1].0.as_ref(), "t");
                assert_eq!(fields[1].1, Literal::Int(120));
            }
            other => panic!("expected record, got {other:?}"),
        }
    }

    #[test]
    fn if_lowers_to_match_against_true() {
        let e = extract_value_expr("let r = if 1 < 2 then 10 else 20\n");
        let pe = lower(&e);
        let v = peval(&pe, &PEnv::new(), &EvalConfig::default()).unwrap();
        assert_eq!(v, Literal::Int(10));
    }

    #[test]
    fn tuple_lowers_to_indexed_record() {
        let e = extract_value_expr("let r = (1, 2, 3)\n");
        let pe = lower(&e);
        let v = peval(&pe, &PEnv::new(), &EvalConfig::default()).unwrap();
        match v {
            Literal::Record(fields) => {
                assert_eq!(fields.len(), 3);
                assert_eq!(fields[0].0.as_ref(), "_0");
                assert_eq!(fields[0].1, Literal::Int(1));
            }
            other => panic!("expected record, got {other:?}"),
        }
    }

    #[test]
    fn pipe_lowers_to_named_prim() {
        let e = extract_value_expr("let r = x |> humanize\n");
        let pe = lower(&e);
        // x and humanize remain as named vars; this evaluation is
        // not closed but the lowering must be well-formed.
        match pe {
            PExpr::App(f, _) => match *f {
                PExpr::App(prim, _) => match *prim {
                    PExpr::Var(name) => assert_eq!(name.as_ref(), "pipe"),
                    _ => panic!("expected Var(pipe)"),
                },
                _ => panic!("expected App(pipe, x)"),
            },
            _ => panic!("expected nested App"),
        }
    }
}
