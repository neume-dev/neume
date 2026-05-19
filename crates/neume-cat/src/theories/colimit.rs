//! The theory of three-way pushouts as a [`panproto_gat::Theory`].
//!
//! A *three-way pushout* (Genre composition in neume's recipe fibration) takes
//! three values `left`, `right`, and `default` of a shared sort and produces a
//! merged value. The default value mediates conflicts: when one side equals
//! the default, the other side wins.
//!
//! Sort: `V` (the shared value sort).
//! Operations:
//!   - `default : V` (the default value)
//!   - `pushout : (V, V) -> V` (the three-way merge; the default is implicit
//!     via the `default` constant and the equations below)
//!
//! Equations encoding the universal property of the pushout under the
//! "default mediation" policy:
//!   - `pushout_default_left`: `pushout(default(), x) = x`
//!     (default cedes to the right)
//!   - `pushout_default_right`: `pushout(x, default()) = x`
//!     (default cedes to the left)
//!   - `pushout_idempotent`: `pushout(x, x) = x` (equal sides preserved)
//!
//! Associativity (`pushout(pushout(a, b), c) = pushout(a, pushout(b, c))`) is a
//! desirable but stronger property that holds only when the operation has a
//! conflict-resolution policy of `keep_left` (or `keep_right`) and the values
//! form a free structure. We omit it from the bare theory; specific models
//! (e.g. Genre with a non-trivial conflict policy) may or may not satisfy it
//! and the discrepancy is detected by [`panproto_gat::check_model`].
//!
//! Commutativity (`pushout(a, b) = pushout(b, a)`) is similarly omitted: it
//! holds for symmetric merge policies (e.g. `keep_either` for equal values,
//! `keep_default` for unequal) but fails for `keep_left` / `keep_right`. The
//! `pushout_idempotent` axiom is the unique pairwise law that holds across
//! every reasonable policy and is therefore in the bare theory.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the merge value space.
pub const V_SORT: &str = "V";

/// Operation name for the default constant.
pub const DEFAULT_OP: &str = "default";

/// Operation name for the pushout merge.
pub const PUSHOUT_OP: &str = "pushout";

/// Build the canonical three-way pushout theory.
#[must_use]
pub fn theory() -> Theory {
    let v = SortExpr::app(V_SORT, Vec::new());

    let sorts = vec![Sort::simple(V_SORT)];

    let ops = vec![
        Operation::nullary(DEFAULT_OP, v.clone()),
        Operation::new(
            PUSHOUT_OP,
            vec![("a".into(), v.clone()), ("b".into(), v.clone())],
            v,
        ),
    ];

    let default = || Term::app(DEFAULT_OP, vec![]);
    let pushout = |a: Term, b: Term| Term::app(PUSHOUT_OP, vec![a, b]);
    let x = || Term::var("x");

    let eqs = vec![
        Equation::new("pushout_default_left", pushout(default(), x()), x()),
        Equation::new("pushout_default_right", pushout(x(), default()), x()),
        Equation::new("pushout_idempotent", pushout(x(), x()), x()),
    ];

    Theory::new("Pushout3", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushout_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Pushout3");
        assert!(th.has_sort(V_SORT));
        assert!(th.has_op(DEFAULT_OP));
        assert!(th.has_op(PUSHOUT_OP));
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for name in [
            "pushout_default_left",
            "pushout_default_right",
            "pushout_idempotent",
        ] {
            assert!(eq_names.contains(&name));
        }
    }
}
