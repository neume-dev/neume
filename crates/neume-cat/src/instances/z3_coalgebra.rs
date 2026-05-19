//! A finite `F`-coalgebra on `Z/3Z` for the *stream* functor
//! `F(X) = X × X` (encoded as `(head, tail) : X × X`).
//!
//! Structure map: `c(x) = (x, (x + 1) mod 3)`. This is the canonical
//! "successor stream" coalgebra: starting from any state `x`, the
//! coinductive unfold yields the stream `x, x+1, x+2, x, ...` modulo 3.
//!
//! The axioms `head(c(x)) = x` and `step(x) = tail(c(x)) = (x+1) mod 3` are
//! immediate by construction. `check_coalgebra_model` certifies them by
//! enumerating the full 3-element carrier of `X` and the 9-element carrier
//! of `FX = X × X`.

use crate::laws::ValueRoundTrip;
use crate::traits::Coalgebra;

/// The state of the Z3-step coalgebra. An integer in `0..3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Z3X(pub u8);

impl Z3X {
    /// Construct from a raw value, reducing mod 3.
    #[must_use]
    pub const fn new(v: u8) -> Self {
        Self(v % 3)
    }

    /// All 3 carrier elements.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        vec![Self::new(0), Self::new(1), Self::new(2)]
    }
}

impl ValueRoundTrip for Z3X {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Int(i64::from(self.0))
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::Int(n) => Ok(Self::new(((*n % 3 + 3) % 3) as u8)),
            other => Err(format!("Z3X: expected Int, got {other:?}")),
        }
    }
}

/// `F(X) = X × X`. We encode the pair as a length-2 list of `Int`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Z3FX {
    /// The "head" component.
    pub head: Z3X,
    /// The "tail" component.
    pub tail: Z3X,
}

impl Z3FX {
    /// All 9 pairs.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        let mut out = Vec::with_capacity(9);
        for h in 0..3 {
            for t in 0..3 {
                out.push(Self {
                    head: Z3X::new(h),
                    tail: Z3X::new(t),
                });
            }
        }
        out
    }
}

impl ValueRoundTrip for Z3FX {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::List(vec![
            panproto_gat::ModelValue::Int(i64::from(self.head.0)),
            panproto_gat::ModelValue::Int(i64::from(self.tail.0)),
        ])
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::List(items) if items.len() == 2 => {
                let h = match &items[0] {
                    panproto_gat::ModelValue::Int(n) => Z3X::new(((*n % 3 + 3) % 3) as u8),
                    other => return Err(format!("Z3FX head: expected Int, got {other:?}")),
                };
                let t = match &items[1] {
                    panproto_gat::ModelValue::Int(n) => Z3X::new(((*n % 3 + 3) % 3) as u8),
                    other => return Err(format!("Z3FX tail: expected Int, got {other:?}")),
                };
                Ok(Self { head: h, tail: t })
            }
            other => Err(format!("Z3FX: expected List of length 2, got {other:?}")),
        }
    }
}

/// The Z/3 successor coalgebra as a unit struct.
#[derive(Debug, Default, Clone, Copy)]
pub struct Z3StepCoalgebra;

impl Coalgebra for Z3StepCoalgebra {
    type X = Z3X;
    type FX = Z3FX;

    fn c(x: &Self::X) -> Self::FX {
        Z3FX {
            head: *x,
            tail: Z3X::new((x.0 + 1) % 3),
        }
    }

    fn head(fx: &Self::FX) -> Self::X {
        fx.head
    }

    fn tail(fx: &Self::FX) -> Self::X {
        fx.tail
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structure_map_yields_successor() {
        for x in Z3X::carrier() {
            let fx = Z3StepCoalgebra::c(&x);
            assert_eq!(Z3StepCoalgebra::head(&fx), x);
            assert_eq!(Z3StepCoalgebra::tail(&fx), Z3X::new((x.0 + 1) % 3));
            assert_eq!(Z3StepCoalgebra::step(&x), Z3X::new((x.0 + 1) % 3));
        }
    }
}
