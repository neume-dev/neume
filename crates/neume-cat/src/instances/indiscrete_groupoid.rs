//! The indiscrete (connected) groupoid on a finite object set.
//!
//! Given `N` objects, the indiscrete groupoid has exactly one morphism between
//! every ordered pair `(a, b)`, including `a = b`. Composition is total:
//! `compose(a -> b, b' -> c)` is defined for *every* pair, by setting it equal
//! to the unique morphism `a -> c`. The morphism between `(a, b)` is encoded
//! by the pair itself.
//!
//! This is the canonical *total* groupoid; every other small groupoid is a
//! subgroupoid of an indiscrete groupoid by selecting a subset of morphisms
//! while keeping the source/target/identity/inverse structure intact. Where
//! [`crate::instances::plr_groupoid`] models PLR as a *partial* structure (only
//! atomic P, L, R morphisms exist), `IndiscreteGroupoid` models the fully
//! connected case that satisfies the groupoid axioms universally and therefore
//! passes [`panproto_gat::check_model`] on its complete carrier.

use crate::laws::GroupoidValueRoundTrip;
use crate::traits::Groupoid;

/// An object in [`IndiscreteGroupoid`]: an integer in `0..N`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Obj<const N: u32>(pub u32);

impl<const N: u32> Obj<N> {
    /// Construct from a `u32`, panicking if `>= N`.
    #[must_use]
    pub fn new(i: u32) -> Self {
        assert!(
            i < N,
            "object index {i} out of bounds for IndiscreteGroupoid<{N}>"
        );
        Self(i)
    }

    /// All `N` objects in canonical order.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        (0..N).map(Self).collect()
    }
}

/// A morphism in [`IndiscreteGroupoid`]: a `(src, tgt)` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mor<const N: u32> {
    /// Source object index.
    pub src: u32,
    /// Target object index.
    pub tgt: u32,
}

impl<const N: u32> Mor<N> {
    /// Construct from explicit source and target indices.
    #[must_use]
    pub fn new(src: u32, tgt: u32) -> Self {
        assert!(src < N && tgt < N);
        Self { src, tgt }
    }

    /// All `N * N` morphisms in canonical order.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        let mut out = Vec::with_capacity((N * N) as usize);
        for s in 0..N {
            for t in 0..N {
                out.push(Self { src: s, tgt: t });
            }
        }
        out
    }
}

/// The indiscrete groupoid on `N` objects as a unit struct.
#[derive(Debug, Default, Clone, Copy)]
pub struct IndiscreteGroupoid<const N: u32>;

impl<const N: u32> Groupoid for IndiscreteGroupoid<N> {
    type Obj = Obj<N>;
    type Mor = Mor<N>;

    fn src(&self, f: &Self::Mor) -> Self::Obj {
        Obj(f.src)
    }

    fn tgt(&self, f: &Self::Mor) -> Self::Obj {
        Obj(f.tgt)
    }

    fn id(&self, a: &Self::Obj) -> Self::Mor {
        Mor::new(a.0, a.0)
    }

    /// Composition is total: produce the unique morphism `src(f) -> tgt(g)`
    /// regardless of whether `tgt(f) == src(g)`. This is the universal property
    /// of the indiscrete groupoid as the terminal connected groupoid on the
    /// object set.
    fn compose(&self, f: &Self::Mor, g: &Self::Mor) -> Self::Mor {
        Mor::new(f.src, g.tgt)
    }

    fn inverse(&self, f: &Self::Mor) -> Self::Mor {
        Mor::new(f.tgt, f.src)
    }
}

impl<const N: u32> GroupoidValueRoundTrip for IndiscreteGroupoid<N> {
    fn obj_to_value(o: &Self::Obj) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Int(i64::from(o.0))
    }

    fn obj_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Obj, String> {
        match v {
            panproto_gat::ModelValue::Int(n) => {
                if !(0..i64::from(N)).contains(n) {
                    return Err(format!("Obj<{N}>::from_value: index {n} out of range"));
                }
                Ok(Obj::new(*n as u32))
            }
            other => Err(format!("Obj::from_value: expected Int, got {other:?}")),
        }
    }

    fn mor_to_value(m: &Self::Mor) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::List(vec![
            panproto_gat::ModelValue::Int(i64::from(m.src)),
            panproto_gat::ModelValue::Int(i64::from(m.tgt)),
        ])
    }

    fn mor_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Mor, String> {
        match v {
            panproto_gat::ModelValue::List(items) if items.len() == 2 => {
                let s = match &items[0] {
                    panproto_gat::ModelValue::Int(n) => *n as u32,
                    other => return Err(format!("Mor src: expected Int, got {other:?}")),
                };
                let t = match &items[1] {
                    panproto_gat::ModelValue::Int(n) => *n as u32,
                    other => return Err(format!("Mor tgt: expected Int, got {other:?}")),
                };
                Ok(Mor::new(s, t))
            }
            other => Err(format!(
                "Mor::from_value: expected List of length 2, got {other:?}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_is_total_and_universal() {
        let g = IndiscreteGroupoid::<4>;
        for f in Mor::<4>::carrier() {
            for h in Mor::<4>::carrier() {
                let c = g.compose(&f, &h);
                assert_eq!(c.src, f.src);
                assert_eq!(c.tgt, h.tgt);
            }
        }
    }

    #[test]
    fn inverse_swaps_endpoints() {
        let g = IndiscreteGroupoid::<5>;
        for f in Mor::<5>::carrier() {
            let inv = g.inverse(&f);
            assert_eq!(inv.src, f.tgt);
            assert_eq!(inv.tgt, f.src);
        }
    }
}
