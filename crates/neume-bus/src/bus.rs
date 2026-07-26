//! The `TypedBus` colored operad: typed wiring-diagram routing.
//!
//! Algebraic content:
//!
//! - `Hole` is the unit-arity placeholder (gets substituted at compose).
//! - `Sink { name, kind }` is a 0-arity leaf: a routing endpoint.
//! - `Series(a, b)` connects `a`'s output to `b`'s input.
//! - `Parallel(a, b)` runs `a` and `b` together.
//!
//! A hole's [`PortKind`] is its operadic input color, and a bus's terminal
//! kind is its output color. Substitution is defined exactly when each inner
//! bus's output color matches the corresponding hole color. This makes
//! [`TypedBusOperad`] a genuine [`neume_cat::ColoredOperad`] with one identity
//! at every port kind.
//!
//! Internal flow validation remains a separate concern:
//! [`TypedBus::type_check`] checks `Series` and `Parallel` junctions after a
//! diagram has been built.

use std::cmp::Ordering;

use neume_cat::{ColoredOperad, OperationProfile};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::port::PortKind;

/// A typed wiring-diagram bus.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum TypedBus {
    /// A placeholder awaiting substitution; carries its expected port kind
    /// so type-checking can flow through.
    Hole {
        /// The port kind expected at this hole.
        kind: PortKind,
    },
    /// A 0-arity routing endpoint.
    Sink {
        /// Sink identifier (e.g. `"midi:port_a"`, `"audio:speakers"`).
        name: String,
        /// Event kind the sink accepts.
        kind: PortKind,
    },
    /// Series composition: route `left`'s output into `right`'s input.
    Series {
        /// Upstream sub-bus.
        left: Box<TypedBus>,
        /// Downstream sub-bus.
        right: Box<TypedBus>,
    },
    /// Parallel composition: run both sub-buses to a common sink.
    Parallel {
        /// First parallel branch.
        left: Box<TypedBus>,
        /// Second parallel branch.
        right: Box<TypedBus>,
    },
}

/// Errors raised by [`TypedBus::type_check`].
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TypeError {
    /// Series composition where downstream port kind doesn't match the
    /// upstream output kind.
    #[error("series type mismatch: {upstream:?} -> {downstream:?}")]
    SeriesMismatch {
        /// Output kind of the upstream sub-bus.
        upstream: PortKind,
        /// Input kind expected by the downstream sub-bus.
        downstream: PortKind,
    },
    /// Parallel composition where the two branches carry incompatible kinds.
    #[error("parallel type mismatch: {left:?} vs {right:?}")]
    ParallelMismatch {
        /// Left branch kind.
        left: PortKind,
        /// Right branch kind.
        right: PortKind,
    },
}

impl TypedBus {
    /// Number of `Hole` leaves (the operad arity).
    #[must_use]
    pub fn arity(&self) -> usize {
        match self {
            Self::Hole { .. } => 1,
            Self::Sink { .. } => 0,
            Self::Series { left, right } | Self::Parallel { left, right } => {
                left.arity() + right.arity()
            }
        }
    }

    /// Port colors of open holes in left-to-right substitution order.
    #[must_use]
    pub fn input_profile(&self) -> Vec<PortKind> {
        let mut inputs = Vec::with_capacity(self.arity());
        self.collect_input_profile(&mut inputs);
        inputs
    }

    fn collect_input_profile(&self, inputs: &mut Vec<PortKind>) {
        match self {
            Self::Hole { kind } => inputs.push(kind.clone()),
            Self::Sink { .. } => {}
            Self::Series { left, right } | Self::Parallel { left, right } => {
                left.collect_input_profile(inputs);
                right.collect_input_profile(inputs);
            }
        }
    }

    /// The output port kind this bus produces. For a `Hole`, it's the
    /// expected kind. For a `Sink`, it's the sink's kind. For series, it's
    /// the downstream sub-bus's output kind. For parallel, it's the (shared)
    /// branch kind.
    #[must_use]
    pub fn output_kind(&self) -> &PortKind {
        match self {
            Self::Hole { kind } | Self::Sink { kind, .. } => kind,
            Self::Series { right, .. } => right.output_kind(),
            Self::Parallel { left, .. } => left.output_kind(),
        }
    }

    /// The input port kind this bus expects. For `Series`, it's the
    /// upstream's input kind; for `Parallel`, it's the (shared) branch
    /// input kind. For leaves and holes, the input kind equals the output
    /// kind (they have no internal flow).
    #[must_use]
    pub fn input_kind(&self) -> &PortKind {
        match self {
            Self::Hole { kind } | Self::Sink { kind, .. } => kind,
            Self::Series { left, .. } | Self::Parallel { left, .. } => left.input_kind(),
        }
    }

    /// Type-check the bus: series requires the upstream kind to flow
    /// into the downstream kind; parallel requires both branches to
    /// carry the same kind.
    ///
    /// # Errors
    ///
    /// Returns [`TypeError`] at the first incompatible junction.
    pub fn type_check(&self) -> Result<(), TypeError> {
        match self {
            Self::Hole { .. } | Self::Sink { .. } => Ok(()),
            Self::Series { left, right } => {
                left.type_check()?;
                right.type_check()?;
                if !left.output_kind().can_flow_to(right.input_kind()) {
                    return Err(TypeError::SeriesMismatch {
                        upstream: left.output_kind().clone(),
                        downstream: right.input_kind().clone(),
                    });
                }
                Ok(())
            }
            Self::Parallel { left, right } => {
                left.type_check()?;
                right.type_check()?;
                if !left.output_kind().compatible_with(right.output_kind()) {
                    return Err(TypeError::ParallelMismatch {
                        left: left.output_kind().clone(),
                        right: right.output_kind().clone(),
                    });
                }
                Ok(())
            }
        }
    }

    /// Canonical ordering for normalising `Parallel` operands. Total order
    /// across all variants (tag-then-content), matches the discipline in
    /// [`neume_cat::instances::temporal_media`].
    fn cmp_canonical(&self, other: &Self) -> Ordering {
        let ta = self.tag();
        let tb = other.tag();
        match ta.cmp(&tb) {
            Ordering::Equal => match (self, other) {
                (Self::Hole { kind: k1 }, Self::Hole { kind: k2 }) => {
                    format!("{k1:?}").cmp(&format!("{k2:?}"))
                }
                (Self::Sink { name: n1, kind: k1 }, Self::Sink { name: n2, kind: k2 }) => {
                    match format!("{k1:?}").cmp(&format!("{k2:?}")) {
                        Ordering::Equal => n1.cmp(n2),
                        o => o,
                    }
                }
                (
                    Self::Series {
                        left: l1,
                        right: r1,
                    },
                    Self::Series {
                        left: l2,
                        right: r2,
                    },
                )
                | (
                    Self::Parallel {
                        left: l1,
                        right: r1,
                    },
                    Self::Parallel {
                        left: l2,
                        right: r2,
                    },
                ) => match l1.cmp_canonical(l2) {
                    Ordering::Equal => r1.cmp_canonical(r2),
                    o => o,
                },
                _ => Ordering::Equal,
            },
            o => o,
        }
    }

    fn tag(&self) -> u8 {
        match self {
            Self::Hole { .. } => 0,
            Self::Sink { .. } => 1,
            Self::Series { .. } => 2,
            Self::Parallel { .. } => 3,
        }
    }

    /// Reduce to normal form: right-associate `Series` chains;
    /// right-associate + lex-sort `Parallel` chains.
    #[must_use]
    pub fn normalize(self) -> Self {
        match self {
            Self::Hole { .. } | Self::Sink { .. } => self,
            Self::Series { left, right } => {
                let l = left.normalize();
                let r = right.normalize();
                Self::series_right_assoc(l, r)
            }
            Self::Parallel { left, right } => {
                let l = left.normalize();
                let r = right.normalize();
                Self::parallel_right_assoc_sorted(l, r)
            }
        }
    }

    fn series_right_assoc(l: Self, r: Self) -> Self {
        let mut chain = Vec::new();
        Self::collect_series(l, &mut chain);
        Self::collect_series(r, &mut chain);
        chain
            .into_iter()
            .rev()
            .reduce(|right, left| Self::Series {
                left: Box::new(left),
                right: Box::new(right),
            })
            .unwrap()
    }

    fn collect_series(t: Self, into: &mut Vec<Self>) {
        if let Self::Series { left, right } = t {
            Self::collect_series(*left, into);
            Self::collect_series(*right, into);
        } else {
            into.push(t);
        }
    }

    fn parallel_right_assoc_sorted(l: Self, r: Self) -> Self {
        let mut chain = Vec::new();
        Self::collect_parallel(l, &mut chain);
        Self::collect_parallel(r, &mut chain);
        chain.sort_by(Self::cmp_canonical);
        chain
            .into_iter()
            .rev()
            .reduce(|right, left| Self::Parallel {
                left: Box::new(left),
                right: Box::new(right),
            })
            .unwrap()
    }

    fn collect_parallel(t: Self, into: &mut Vec<Self>) {
        if let Self::Parallel { left, right } = t {
            Self::collect_parallel(*left, into);
            Self::collect_parallel(*right, into);
        } else {
            into.push(t);
        }
    }

    /// Substitute an inner bus for each hole in left-to-right traversal order.
    ///
    /// Substitution succeeds exactly when the number of inner buses equals
    /// the number of holes and every inner output kind equals the
    /// corresponding hole kind.
    #[must_use]
    pub fn substitute(self, inners: &[Self]) -> Option<Self> {
        let inputs = self.input_profile();
        if inputs.len() != inners.len()
            || inputs
                .iter()
                .zip(inners)
                .any(|(expected, inner)| expected != inner.output_kind())
        {
            return None;
        }
        let mut iter = inners.iter().cloned();
        let out = self.substitute_inner(&mut iter);
        debug_assert!(iter.next().is_none(), "leftover substitutes");
        Some(out)
    }

    /// Return the terminal sink for a single-destination diagram.
    ///
    /// Series diagrams terminate at their right branch. Parallel
    /// diagrams intentionally return `None` because they have more
    /// than one terminal destination.
    #[must_use]
    pub fn terminal_sink(&self) -> Option<(&str, &PortKind)> {
        match self {
            Self::Sink { name, kind } => Some((name, kind)),
            Self::Series { right, .. } => right.terminal_sink(),
            Self::Hole { .. } | Self::Parallel { .. } => None,
        }
    }

    fn substitute_inner<I: Iterator<Item = Self>>(self, iter: &mut I) -> Self {
        match self {
            Self::Hole { .. } => iter.next().expect("not enough substitutes"),
            Self::Sink { .. } => self,
            Self::Series { left, right } => Self::Series {
                left: Box::new(left.substitute_inner(iter)),
                right: Box::new(right.substitute_inner(iter)),
            },
            Self::Parallel { left, right } => Self::Parallel {
                left: Box::new(left.substitute_inner(iter)),
                right: Box::new(right.substitute_inner(iter)),
            },
        }
    }
}

/// The `TypedBus` colored operad.
#[derive(Debug, Default, Clone, Copy)]
pub struct TypedBusOperad;

impl ColoredOperad for TypedBusOperad {
    type Color = PortKind;
    type Op = TypedBus;

    fn profile(operation: &Self::Op) -> OperationProfile<Self::Color> {
        OperationProfile::new(operation.input_profile(), operation.output_kind().clone())
    }

    fn identity(color: &Self::Color) -> Self::Op {
        TypedBus::Hole {
            kind: color.clone(),
        }
    }

    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Option<Self::Op> {
        outer.clone().substitute(inners)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn midi_hole() -> TypedBus {
        TypedBus::Hole {
            kind: PortKind::Midi,
        }
    }

    fn midi_sink(name: &str) -> TypedBus {
        TypedBus::Sink {
            name: name.into(),
            kind: PortKind::Midi,
        }
    }

    fn audio_sink(name: &str) -> TypedBus {
        TypedBus::Sink {
            name: name.into(),
            kind: PortKind::Audio,
        }
    }

    fn series(a: TypedBus, b: TypedBus) -> TypedBus {
        TypedBus::Series {
            left: Box::new(a),
            right: Box::new(b),
        }
    }

    fn parallel(a: TypedBus, b: TypedBus) -> TypedBus {
        TypedBus::Parallel {
            left: Box::new(a),
            right: Box::new(b),
        }
    }

    #[test]
    fn arity_counts_holes() {
        assert_eq!(midi_sink("s").arity(), 0);
        assert_eq!(midi_hole().arity(), 1);
        assert_eq!(series(midi_hole(), midi_hole()).arity(), 2);
        assert_eq!(parallel(midi_hole(), midi_sink("s")).arity(), 1);
    }

    #[test]
    fn series_associativity_normalises_to_right_associated() {
        let left_heavy = series(series(midi_sink("a"), midi_sink("b")), midi_sink("c"));
        let right_heavy = series(midi_sink("a"), series(midi_sink("b"), midi_sink("c")));
        assert_eq!(left_heavy.normalize(), right_heavy.clone().normalize());
        assert_eq!(right_heavy.clone().normalize(), right_heavy);
    }

    #[test]
    fn parallel_commutativity_normalises_to_sorted() {
        let ab = parallel(midi_sink("a"), midi_sink("b"));
        let ba = parallel(midi_sink("b"), midi_sink("a"));
        assert_eq!(ab.clone().normalize(), ba.normalize());
    }

    #[test]
    fn type_check_passes_on_compatible_series() {
        let bus = series(midi_sink("a"), midi_sink("b"));
        assert!(bus.type_check().is_ok());
    }

    #[test]
    fn type_check_errors_on_midi_to_audio_series() {
        let bus = series(midi_sink("a"), audio_sink("b"));
        assert!(matches!(
            bus.type_check(),
            Err(TypeError::SeriesMismatch { .. })
        ));
    }

    #[test]
    fn type_check_errors_on_parallel_with_mismatched_kinds() {
        let bus = parallel(midi_sink("a"), audio_sink("b"));
        assert!(matches!(
            bus.type_check(),
            Err(TypeError::ParallelMismatch { .. })
        ));
    }

    #[test]
    fn colored_operad_compose_left_unit() {
        let s = audio_sink("a");
        let id = TypedBusOperad::identity(&PortKind::Audio);
        assert_eq!(
            TypedBusOperad::compose(&id, std::slice::from_ref(&s)),
            Some(s)
        );
    }

    #[test]
    fn colored_operad_compose_right_unit_uses_each_input_color() {
        let outer = series(
            TypedBus::Hole {
                kind: PortKind::Midi,
            },
            TypedBus::Hole {
                kind: PortKind::Audio,
            },
        );
        let identities = outer
            .input_profile()
            .iter()
            .map(TypedBusOperad::identity)
            .collect::<Vec<_>>();
        assert_eq!(TypedBusOperad::compose(&outer, &identities), Some(outer));
    }

    #[test]
    fn substitute_replaces_holes_left_to_right() {
        let outer = series(midi_hole(), midi_hole());
        let inners = [midi_sink("a"), midi_sink("b")];
        let result = TypedBusOperad::compose(&outer, &inners);
        let expected = series(midi_sink("a"), midi_sink("b"));
        assert_eq!(result, Some(expected));
    }

    #[test]
    fn substitution_rejects_the_wrong_output_color() {
        let outer = midi_hole();
        assert_eq!(
            TypedBusOperad::compose(&outer, &[audio_sink("speakers")]),
            None
        );
    }

    use proptest::prelude::*;

    fn typed_bus_strategy() -> impl Strategy<Value = TypedBus> {
        let leaf = prop_oneof![
            prop::sample::select(vec![PortKind::Midi, PortKind::Audio, PortKind::Osc])
                .prop_map(|kind| TypedBus::Hole { kind }),
            (
                "[a-c]{1,3}",
                prop::sample::select(vec![PortKind::Midi, PortKind::Audio])
            )
                .prop_map(|(name, kind)| TypedBus::Sink { name, kind }),
        ];
        leaf.prop_recursive(4, 32, 2, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone()).prop_map(|(l, r)| TypedBus::Series {
                    left: Box::new(l),
                    right: Box::new(r),
                }),
                (inner.clone(), inner).prop_map(|(l, r)| TypedBus::Parallel {
                    left: Box::new(l),
                    right: Box::new(r),
                }),
            ]
        })
    }

    proptest! {
        /// `normalize` reduces a bus tree to a canonical normal form:
        /// applying it a second time is a no-op. Idempotence is the
        /// defining property of the right-associate-and-lex-sort normal
        /// form, and it must hold over arbitrary `Series`/`Parallel`
        /// nestings, not just the hand-written cases above.
        #[test]
        fn normalize_is_idempotent(t in typed_bus_strategy()) {
            let once = t.normalize();
            let twice = once.clone().normalize();
            prop_assert_eq!(once, twice);
        }
    }
}
