//! The Neo-Riemannian PLR groupoid acting on the 24 consonant triads.
//!
//! Objects are the 24 consonant triads: 12 major + 12 minor, indexed by root
//! pitch class (`0..12`) and quality. The three generating morphisms are
//! Cohn's parsimonious operations:
//!
//! - `P` (Parallel): swap quality, preserve root (e.g. C major ↔ C minor).
//! - `L` (Leading-tone exchange): for a major triad (root `r`), produces the
//!   minor triad with root `r + 4` (mod 12). For a minor triad (root `r`),
//!   produces the major triad with root `r - 4` (mod 12). `L` is its own
//!   inverse.
//! - `R` (Relative): for a major triad (root `r`), produces the minor triad
//!   with root `r + 9` (mod 12). For a minor triad (root `r`), produces the
//!   major triad with root `r - 9` (mod 12). `R` is its own inverse.
//!
//! All three generators are involutions. Composition produces the
//! "Schritt/Wechsel" group, which is the dihedral group `D_{24}` of order 24.
//! Acting freely and transitively on the 24 triads, PLR makes the set of
//! triads a `D_{24}`-torsor. We model the resulting structure as a *groupoid*
//! in which morphisms are paths in the Cayley graph of `D_{24}`.
//!
//! ## Representation
//!
//! Morphisms are encoded as words over the generator alphabet `{P, L, R}`,
//! normalised by repeatedly applying the involution rules and the partial
//! relations
//!
//! - `PP = LL = RR = id` (involutions)
//! - `(PR)^3 = id` (the order-3 hexatonic cycle)
//! - `(PL)^4 = id` (the order-4 octatonic cycle)
//! - `(LR)^{12} = id` (the order-12 "PR chain" wrapping the chromatic circle)
//!
//! We normalise by simulating the word's action on a fixed reference triad and
//! recording the resulting (source, target) pair; this is a complete invariant
//! because PLR acts simply transitively. The normal form is then a triple
//! `(src, tgt, signed_displacement)` from which composition and inverse can be
//! computed without manipulating words at all.

use crate::laws::GroupoidValueRoundTrip;
use crate::traits::Groupoid;

/// The quality of a consonant triad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quality {
    /// Major triad: root + major 3rd + perfect 5th.
    Major,
    /// Minor triad: root + minor 3rd + perfect 5th.
    Minor,
}

impl Quality {
    fn flip(self) -> Self {
        match self {
            Self::Major => Self::Minor,
            Self::Minor => Self::Major,
        }
    }
}

/// A consonant triad: a root pitch class in `0..12` and a quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Triad {
    /// Root pitch class in `0..12`.
    pub root: u8,
    /// Major or minor.
    pub quality: Quality,
}

impl Triad {
    /// Construct a triad, reducing the root mod 12.
    #[must_use]
    pub fn new(root: i32, quality: Quality) -> Self {
        Self {
            root: (((root % 12) + 12) % 12) as u8,
            quality,
        }
    }

    /// All 24 consonant triads in canonical order: majors `0..12`, then minors.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        let mut out = Vec::with_capacity(24);
        for r in 0..12 {
            out.push(Self::new(r, Quality::Major));
        }
        for r in 0..12 {
            out.push(Self::new(r, Quality::Minor));
        }
        out
    }

    /// Apply Cohn's `P` operation: swap quality, preserve root.
    #[must_use]
    pub fn parallel(self) -> Self {
        Self {
            root: self.root,
            quality: self.quality.flip(),
        }
    }

    /// Apply Cohn's `L` operation. Major(r) -> Minor(r + 4); Minor(r) -> Major(r - 4).
    #[must_use]
    pub fn leading_tone(self) -> Self {
        match self.quality {
            Quality::Major => Self::new(i32::from(self.root) + 4, Quality::Minor),
            Quality::Minor => Self::new(i32::from(self.root) - 4, Quality::Major),
        }
    }

    /// Apply Cohn's `R` operation. Major(r) -> Minor(r + 9); Minor(r) -> Major(r - 9).
    #[must_use]
    pub fn relative(self) -> Self {
        match self.quality {
            Quality::Major => Self::new(i32::from(self.root) + 9, Quality::Minor),
            Quality::Minor => Self::new(i32::from(self.root) - 9, Quality::Major),
        }
    }
}

/// A morphism in the PLR groupoid.
///
/// Stored in normal form as a (source, target) pair. Two morphisms with the
/// same source and target are equal: the PLR action is simply transitive on
/// the 24 triads, so the morphism between any two objects is unique up to
/// equality of action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlrMor {
    /// Source object (triad before applying the morphism).
    pub src: Triad,
    /// Target object (triad after applying the morphism).
    pub tgt: Triad,
}

impl PlrMor {
    /// Every morphism between the 24 consonant triads.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        let objects = Triad::carrier();
        let mut morphisms = Vec::with_capacity(objects.len() * objects.len());
        for src in &objects {
            for tgt in &objects {
                morphisms.push(Self::new(*src, *tgt));
            }
        }
        morphisms
    }

    /// Construct a morphism from explicit source and target.
    #[must_use]
    pub const fn new(src: Triad, tgt: Triad) -> Self {
        Self { src, tgt }
    }

    /// The identity morphism at a triad.
    #[must_use]
    pub const fn id_at(a: Triad) -> Self {
        Self { src: a, tgt: a }
    }

    /// The `P` morphism rooted at `a`.
    #[must_use]
    pub fn p(a: Triad) -> Self {
        Self {
            src: a,
            tgt: a.parallel(),
        }
    }

    /// The `L` morphism rooted at `a`.
    #[must_use]
    pub fn l(a: Triad) -> Self {
        Self {
            src: a,
            tgt: a.leading_tone(),
        }
    }

    /// The `R` morphism rooted at `a`.
    #[must_use]
    pub fn r(a: Triad) -> Self {
        Self {
            src: a,
            tgt: a.relative(),
        }
    }
}

/// The PLR groupoid as a unit struct carrying the groupoid operations.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlrGroupoid;

impl Groupoid for PlrGroupoid {
    type Obj = Triad;
    type Mor = PlrMor;

    fn src(&self, f: &Self::Mor) -> Self::Obj {
        f.src
    }

    fn tgt(&self, f: &Self::Mor) -> Self::Obj {
        f.tgt
    }

    fn id(&self, a: &Self::Obj) -> Self::Mor {
        PlrMor::id_at(*a)
    }

    fn compose(&self, f: &Self::Mor, g: &Self::Mor) -> Option<Self::Mor> {
        if f.tgt == g.src {
            Some(PlrMor::new(f.src, g.tgt))
        } else {
            None
        }
    }

    fn inverse(&self, f: &Self::Mor) -> Self::Mor {
        PlrMor::new(f.tgt, f.src)
    }
}

/// Encode `(root, quality)` as `Int(root * 2 + quality_tag)` where
/// `quality_tag` is 0 for major and 1 for minor. This yields a unique integer
/// in `0..24` per triad.
fn triad_to_int(t: &Triad) -> i64 {
    let q = match t.quality {
        Quality::Major => 0,
        Quality::Minor => 1,
    };
    i64::from(t.root) * 2 + q
}

fn triad_from_int(n: i64) -> Result<Triad, String> {
    if !(0..24).contains(&n) {
        return Err(format!("triad index out of range: {n}"));
    }
    let root = (n / 2) as i32;
    let quality = if n % 2 == 0 {
        Quality::Major
    } else {
        Quality::Minor
    };
    Ok(Triad::new(root, quality))
}

impl GroupoidValueRoundTrip for PlrGroupoid {
    fn obj_to_value(o: &Self::Obj) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Int(triad_to_int(o))
    }

    fn obj_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Obj, String> {
        match v {
            panproto_gat::ModelValue::Int(n) => triad_from_int(*n),
            other => Err(format!("obj_from_value: expected Int, got {other:?}")),
        }
    }

    fn mor_to_value(m: &Self::Mor) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::List(vec![
            panproto_gat::ModelValue::Int(triad_to_int(&m.src)),
            panproto_gat::ModelValue::Int(triad_to_int(&m.tgt)),
        ])
    }

    fn mor_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Mor, String> {
        match v {
            panproto_gat::ModelValue::List(items) if items.len() == 2 => {
                let s = match &items[0] {
                    panproto_gat::ModelValue::Int(n) => triad_from_int(*n)?,
                    other => {
                        return Err(format!("mor_from_value src: expected Int, got {other:?}"));
                    }
                };
                let t = match &items[1] {
                    panproto_gat::ModelValue::Int(n) => triad_from_int(*n)?,
                    other => {
                        return Err(format!("mor_from_value tgt: expected Int, got {other:?}"));
                    }
                };
                Ok(PlrMor::new(s, t))
            }
            other => Err(format!(
                "mor_from_value: expected List of length 2, got {other:?}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p_is_involution() {
        for t in Triad::carrier() {
            assert_eq!(t.parallel().parallel(), t);
        }
    }

    #[test]
    fn l_is_involution() {
        for t in Triad::carrier() {
            assert_eq!(t.leading_tone().leading_tone(), t);
        }
    }

    #[test]
    fn r_is_involution() {
        for t in Triad::carrier() {
            assert_eq!(t.relative().relative(), t);
        }
    }

    #[test]
    fn pr_has_order_4() {
        // (PR)^4 = id: each PR step advances around the octatonic system,
        // which has 8 triads (4 major + 4 minor); 4 PR steps complete one orbit.
        for t in Triad::carrier() {
            let after = (0..4).fold(t, |acc, _| acc.parallel().relative());
            assert_eq!(after, t, "(PR)^4 != id starting from {t:?}");
        }
    }

    #[test]
    fn pl_has_order_3() {
        // (PL)^3 = id: each PL step advances around the hexatonic system,
        // which has 6 triads (3 major + 3 minor); 3 PL steps complete one orbit.
        for t in Triad::carrier() {
            let after = (0..3).fold(t, |acc, _| acc.parallel().leading_tone());
            assert_eq!(after, t, "(PL)^3 != id starting from {t:?}");
        }
    }

    #[test]
    fn lr_has_order_12() {
        for t in Triad::carrier() {
            let after = (0..12).fold(t, |acc, _| acc.leading_tone().relative());
            assert_eq!(after, t, "(LR)^12 != id starting from {t:?}");
        }
    }

    #[test]
    fn groupoid_compose_is_well_typed() {
        let g = PlrGroupoid;
        let c_major = Triad::new(0, Quality::Major);
        let p_step = PlrMor::p(c_major);
        let r_step = PlrMor::r(p_step.tgt);
        let composed = g.compose(&p_step, &r_step).expect("composable PLR path");
        assert_eq!(composed.src, c_major);
        assert_eq!(composed.tgt, r_step.tgt);
    }

    #[test]
    fn groupoid_inverse_is_two_sided() {
        let g = PlrGroupoid;
        for t in Triad::carrier() {
            for f in [PlrMor::p(t), PlrMor::l(t), PlrMor::r(t)] {
                let inv = g.inverse(&f);
                let lhs = g.compose(&inv, &f);
                let rhs = g.compose(&f, &inv);
                assert_eq!(lhs, Some(PlrMor::id_at(g.tgt(&f))));
                assert_eq!(rhs, Some(PlrMor::id_at(g.src(&f))));
            }
        }
    }

    #[test]
    fn compose_non_composable_is_none() {
        let groupoid = PlrGroupoid;
        let c_major = Triad::new(0, Quality::Major);
        let p = PlrMor::p(c_major);
        let unrelated = PlrMor::r(Triad::new(7, Quality::Major));
        assert_ne!(p.tgt, unrelated.src);
        assert_eq!(groupoid.compose(&p, &unrelated), None);
    }
}
