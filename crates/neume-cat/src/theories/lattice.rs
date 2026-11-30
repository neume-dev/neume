//! The theory of free abelian groups (rank-`r` lattices) as a [`panproto_gat::Theory`].
//!
//! A free abelian group of rank `r` is `Z^r` with componentwise addition. It is
//! a Group with the additional axiom of commutativity. We encode it by extending
//! the [`super::group`] theory with one extra equation:
//!
//! - `commutativity`: `op(a, b) = op(b, a)`
//!
//! Rank is a property of a particular *instance* (model), not of the theory:
//! the theory speaks of any abelian group, and the rank-`r` realisation is
//! `crate::instances::free_abelian::FreeAbelian<RANK>`. The "free" qualifier
//! refers to the absence of relations beyond commutativity, identity, and
//! inverse; `Z^r` is the free model of this theory on `r` generators.
//!
//! In the music context, this is the "just intonation lattice" structure: each
//! rank is one prime in the harmonic series (2, 3, 5, 7, ...), and a point in
//! the lattice represents a frequency ratio as a vector of prime exponents.

use panproto_gat::{Equation, Term, Theory};

use super::group;

/// Build the canonical free-abelian-group theory.
///
/// Extends [`super::group::theory`] with the commutativity axiom. All group
/// axioms (associativity, identity, inverse) are inherited.
#[must_use]
pub fn theory() -> Theory {
    let parent = group::theory();

    let op = |a: Term, b: Term| Term::app(group::OP_OP, vec![a, b]);
    let a = || Term::var("a");
    let b = || Term::var("b");

    let mut eqs = parent.eqs.clone();
    eqs.push(Equation::new("commutativity", op(a(), b()), op(b(), a())));

    Theory::new(
        "AbelianGroup",
        parent.sorts.clone(),
        parent.ops.clone(),
        eqs,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abelian_extends_group_with_commutativity() {
        let th = theory();
        assert_eq!(&*th.name, "AbelianGroup");
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        assert!(eq_names.contains(&"commutativity"));
        // All group axioms inherited.
        for name in [
            "left_identity",
            "right_identity",
            "associativity",
            "left_inverse",
            "right_inverse",
        ] {
            assert!(eq_names.contains(&name), "missing inherited: {name}");
        }
    }
}
