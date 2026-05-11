//! Compile a parsed `Program` into a panproto-gat `Theory`.
//!
//! The Theory layer is the deepest panproto integration: every neume
//! `record` becomes a Sort with its fields as outgoing operations,
//! every `theory <axis> : <recipe>` becomes a Sort named after the
//! axis carrying the recipe identifier, every `lens` declaration
//! contributes a directed equation, and `extends` chains realize as
//! Theory parents.
//!
//! The output is a single [`panproto_gat::Theory`] which can be fed
//! to `panproto_gat::check_model`, `panproto_gat::colimit`, the
//! migration engine, and the lens / morphism toolchain.

use std::sync::Arc;

use panproto_gat::{Implicit, Operation, Sort, SortExpr as GatSortExpr, SortKind, Theory};

#[inline]
fn sort_atom(name: &str) -> GatSortExpr {
    GatSortExpr::app(name.to_owned(), Vec::new())
}

use crate::ast::{LensBody, ModuleParam, Program, RecordField, SortExpr, Stmt};
use crate::unparse::unparse_sort_expr;

/// Translate `prog` into a panproto-gat [`Theory`].
///
/// `theory_name` is used as the resulting Theory's `name` field.
#[must_use]
pub fn theory(prog: &Program, theory_name: &str) -> Theory {
    let mut sorts: Vec<Sort> = Vec::new();
    let mut ops: Vec<Operation> = Vec::new();
    let mut extends: Vec<Arc<str>> = Vec::new();

    for stmt in &prog.statements {
        match stmt {
            Stmt::RecordDecl { name, fields } => {
                sorts.push(Sort::simple(name.as_str()));
                for f in fields {
                    ops.push(field_to_op(name, f));
                }
            }
            Stmt::TheoryDecl { axis, .. } => {
                let mut s = Sort::simple(axis.as_str());
                s.kind = SortKind::default();
                sorts.push(s);
            }
            Stmt::ModuleDecl {
                name,
                params,
                extends: parents,
                body,
                ..
            } => {
                sorts.push(Sort::simple(name.as_str()));
                for p in params {
                    ops.push(module_param_to_op(name, p));
                }
                for parent in parents {
                    extends.push(Arc::from(parent.as_str()));
                }
                // Recurse on body: every inner record / theory /
                // module contributes its own sort/ops/extends.
                for inner in body {
                    extend_with(inner, &mut sorts, &mut ops, &mut extends);
                }
            }
            Stmt::LensDecl { name, body } => match body {
                LensBody::Long {
                    source,
                    target,
                    ..
                } => {
                    if !sorts.iter().any(|s| s.name.as_ref() == source.as_str()) {
                        sorts.push(Sort::simple(source.as_str()));
                    }
                    if !sorts.iter().any(|s| s.name.as_ref() == target.as_str()) {
                        sorts.push(Sort::simple(target.as_str()));
                    }
                    // The lens itself is an operation source -> target.
                    ops.push(Operation {
                        name: Arc::from(name.as_str()),
                        inputs: vec![(
                            Arc::from("x"),
                            sort_atom(source.as_str()),
                            Implicit::No,
                        )],
                        output: sort_atom(target.as_str()),
                    });
                }
                LensBody::Short { .. } => {}
            },
            _ => {}
        }
    }

    Theory::extending(theory_name, extends, sorts, ops, Vec::new())
}

fn field_to_op(record_name: &str, f: &RecordField) -> Operation {
    Operation {
        name: Arc::from(format!("{record_name}.{}", f.name)),
        inputs: vec![(
            Arc::from("self"),
            sort_atom(record_name),
            Implicit::No,
        )],
        output: lower_sort(&f.sort),
    }
}

fn module_param_to_op(module_name: &str, p: &ModuleParam) -> Operation {
    let sort = if p.sort.is_empty() {
        sort_atom("Any")
    } else {
        sort_atom(p.sort.as_str())
    };
    Operation {
        name: Arc::from(format!("{module_name}.param.{}", p.name)),
        inputs: vec![(
            Arc::from("module"),
            sort_atom(module_name),
            Implicit::No,
        )],
        output: sort,
    }
}

fn lower_sort(s: &SortExpr) -> GatSortExpr {
    // Today panproto-gat's `SortExpr` accepts atoms by name; complex
    // indexed sorts collapse into their unparse spelling so they
    // round-trip through the GAT's identifier space without loss.
    sort_atom(unparse_sort_expr(s).as_str())
}

fn extend_with(
    stmt: &Stmt,
    sorts: &mut Vec<Sort>,
    ops: &mut Vec<Operation>,
    extends: &mut Vec<Arc<str>>,
) {
    match stmt {
        Stmt::RecordDecl { name, fields } => {
            sorts.push(Sort::simple(name.as_str()));
            for f in fields {
                ops.push(field_to_op(name, f));
            }
        }
        Stmt::TheoryDecl { axis, .. } => {
            sorts.push(Sort::simple(axis.as_str()));
        }
        Stmt::ModuleDecl {
            name,
            params,
            extends: parents,
            body,
            ..
        } => {
            sorts.push(Sort::simple(name.as_str()));
            for p in params {
                ops.push(module_param_to_op(name, p));
            }
            for parent in parents {
                extends.push(Arc::from(parent.as_str()));
            }
            for inner in body {
                extend_with(inner, sorts, ops, extends);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn record_decl_emits_sort_and_field_ops() {
        let prog = parse(
            "record Event where\n    t : Tick\n    d : Duration\n    p : Pitch\n",
        )
        .unwrap();
        let th = theory(&prog, "TestTheory");
        assert!(th.has_sort("Event"));
        assert!(th.has_op("Event.t"));
        assert!(th.has_op("Event.d"));
        assert!(th.has_op("Event.p"));
        let op_t = th.find_op("Event.t").unwrap();
        assert_eq!(op_t.inputs.len(), 1);
        assert_eq!(op_t.inputs[0].0.as_ref(), "self");
    }

    #[test]
    fn lens_long_form_emits_named_operation() {
        let prog = parse(
            "lens carnatic_to_western : raga -> diatonic where\n    ra1 \u{21A6} C\n",
        )
        .unwrap();
        let th = theory(&prog, "Bridges");
        assert!(th.has_sort("raga"));
        assert!(th.has_sort("diatonic"));
        let op = th.find_op("carnatic_to_western").unwrap();
        assert_eq!(op.inputs[0].0.as_ref(), "x");
    }

    #[test]
    fn module_extends_threads_into_theory_extends() {
        let prog = parse("module Mode extends Base where\n    let x = 1\n").unwrap();
        let th = theory(&prog, "T");
        assert!(th.extends.iter().any(|e| e.as_ref() == "Base"));
    }
}
