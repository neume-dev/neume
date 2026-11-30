//! Equational theory of a partial default-mediated merge.
//!
//! This is a pointed partial binary algebra, not a categorical pushout. It
//! contains no cospan, cocone, morphism category, or unique mediator.
//!
//! Sort: `V` (the shared value sort).
//! Operations:
//!   - `default : V` (the default value)
//!   - `merge : (V, V) -> V` (the partial merge; the default is implicit
//!     via the `default` constant and the equations below)
//!
//! Equations encoding the default-mediation policy:
//!   - `merge_default_left`: `merge(default(), x) = x`
//!     (default cedes to the right)
//!   - `merge_default_right`: `merge(x, default()) = x`
//!     (default cedes to the left)
//!   - `merge_idempotent`: `merge(x, x) = x` (equal sides preserved)
//!
//! Associativity (`merge(merge(a, b), c) = merge(a, merge(b, c))`) is a
//! desirable but stronger property that holds only when the operation has a
//! conflict-resolution policy of `keep_left` (or `keep_right`) and the values
//! form a free structure. We omit it from the bare theory; specific models
//! (e.g. Genre with a non-trivial conflict policy) may or may not satisfy it
//! and the discrepancy is detected by [`panproto_gat::check_model`].
//!
//! Commutativity (`merge(a, b) = merge(b, a)`) is similarly omitted: it
//! holds for symmetric merge policies (e.g. `keep_either` for equal values,
//! `keep_default` for unequal) but fails for `keep_left` / `keep_right`. The
//! `merge_idempotent` axiom is the unique pairwise law that holds across
//! every reasonable policy and is therefore in the bare theory.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the merge value space.
pub const V_SORT: &str = "V";

/// Operation name for the default constant.
pub const DEFAULT_OP: &str = "default";

/// Operation name for the partial merge.
pub const MERGE_OP: &str = "merge";

/// Build the canonical default-mediated merge theory.
#[must_use]
pub fn theory() -> Theory {
    let v = SortExpr::app(V_SORT, Vec::new());

    let sorts = vec![Sort::simple(V_SORT)];

    let ops = vec![
        Operation::nullary(DEFAULT_OP, v.clone()),
        Operation::new(
            MERGE_OP,
            vec![("a".into(), v.clone()), ("b".into(), v.clone())],
            v,
        ),
    ];

    let default = || Term::app(DEFAULT_OP, vec![]);
    let merge = |a: Term, b: Term| Term::app(MERGE_OP, vec![a, b]);
    let x = || Term::var("x");

    let eqs = vec![
        Equation::new("merge_default_left", merge(default(), x()), x()),
        Equation::new("merge_default_right", merge(x(), default()), x()),
        Equation::new("merge_idempotent", merge(x(), x()), x()),
    ];

    Theory::new("DefaultMediatedMerge", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_merge_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "DefaultMediatedMerge");
        assert!(th.has_sort(V_SORT));
        assert!(th.has_op(DEFAULT_OP));
        assert!(th.has_op(MERGE_OP));
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for name in [
            "merge_default_left",
            "merge_default_right",
            "merge_idempotent",
        ] {
            assert!(eq_names.contains(&name));
        }
    }
}
