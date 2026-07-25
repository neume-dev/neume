//! Static checker for `constraint name(p1, p2, ...) = body` decls.
//!
//! A constraint is a *declarative invariant* the host program asserts
//! about its data: `constraint in_range(x) = x >= 0 && x <= 127` says
//! that any place the schedule binds a value to `x`, that value must
//! satisfy the body. The runtime does not yet invoke constraints
//! point-of-use; the schedule-time check below catches the more
//! tractable class of mistakes: a constraint body that references a
//! free variable other than its declared params (a typo or shadowed
//! identifier the user expected to be bound).
//!
//! Violations short-circuit `schedule()` with
//! `ScheduleError::UnknownBinding`.

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{Expr, Program, Span, Stmt};
use crate::schedule::ScheduleError;

/// Walk every `Stmt::ConstraintDecl`; for each, verify the body's
/// free variables are a subset of the declared params (plus a small
/// allowlist of reserved identifiers the language treats as
/// implicitly bound: numeric literals come through as `Expr::Number`
/// and never reach the free-var collector, so the allowlist is the
/// keyword set for built-ins like `__in__`).
pub fn check_constraints(prog: &Program) -> Result<(), ScheduleError> {
    for stmt in &prog.statements {
        if let Stmt::ConstraintDecl {
            name, params, body, ..
        } = stmt
        {
            let allowed: BTreeSet<String> = params.iter().cloned().collect();
            let mut free: BTreeMap<String, Span> = BTreeMap::new();
            collect_free_vars(body, &mut free);
            for (v, span) in &free {
                if v == "__in__" {
                    continue;
                }
                if !allowed.contains(v) {
                    return Err(ScheduleError::UnknownBinding {
                        name: format!("constraint `{name}` references `{v}`"),
                        span: Some(*span),
                    });
                }
            }
        }
    }
    Ok(())
}

#[allow(clippy::match_same_arms)]
fn collect_free_vars(e: &Expr, out: &mut BTreeMap<String, Span>) {
    match e {
        Expr::Identifier { name, span } => {
            out.entry(name.clone()).or_insert(*span);
        }
        Expr::BinOp { left, right, .. } => {
            collect_free_vars(left, out);
            collect_free_vars(right, out);
        }
        Expr::Unary { operand, .. } => collect_free_vars(operand, out),
        Expr::Call { args, kwargs, .. } => {
            for a in args {
                collect_free_vars(a, out);
            }
            for kw in kwargs {
                collect_free_vars(&kw.value, out);
            }
        }
        Expr::Pipe { left, right, .. }
        | Expr::Compose { left, right }
        | Expr::Stack { left, right } => {
            collect_free_vars(left, out);
            collect_free_vars(right, out);
        }
        Expr::ListExpr { items }
        | Expr::TupleExpr { items }
        | Expr::WeightedChoice { items, .. } => {
            for it in items {
                collect_free_vars(it, out);
            }
        }
        Expr::Seed { body, .. } => collect_free_vars(body, out),
        Expr::If {
            cond,
            then,
            otherwise,
        } => {
            collect_free_vars(cond, out);
            collect_free_vars(then, out);
            collect_free_vars(otherwise, out);
        }
        Expr::Let { value, body, name } => {
            collect_free_vars(value, out);
            // `let name = ...` binds `name` in `body`.
            let mut inner = BTreeMap::new();
            collect_free_vars(body, &mut inner);
            inner.remove(name);
            out.extend(inner);
        }
        Expr::FieldAccess { obj, .. } => collect_free_vars(obj, out),
        Expr::Index { obj, index } => {
            collect_free_vars(obj, out);
            collect_free_vars(index, out);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> Program {
        crate::walk::parse(src).expect("parse")
    }

    #[test]
    fn constraint_with_bound_params_passes() {
        let prog = parse("constraint in_range(x) = x\n");
        check_constraints(&prog).expect("clean");
    }

    #[test]
    fn constraint_with_unbound_var_errors() {
        let prog = parse("constraint bad(x) = y\n");
        let err = check_constraints(&prog).expect_err("should fail");
        match err {
            ScheduleError::UnknownBinding { name, .. } => {
                assert!(name.contains("constraint `bad`"), "{name}");
                assert!(name.contains("`y`"), "{name}");
            }
            other => panic!("expected UnknownBinding, got {other:?}"),
        }
    }
}
