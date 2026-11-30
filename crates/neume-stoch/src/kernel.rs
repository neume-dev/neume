//! Finitely presented stochastic kernels and reproducible Markov chains.
//!
//! A [`StochKernel`] is a Kleisli arrow `S -> Mass<A>`. Composition is
//! therefore inherited directly from [`Mass::bind`], and sequential draws use
//! one [`SeedPath`] child per step. Extending an unfold cannot change its
//! already-produced prefix.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Mutex;

use neume_cat::Coalgebra;
use neume_core::MidiEvent;
use neume_core::time_pattern::{StreamStep, TimePattern};
use num_rational::Ratio;

use crate::{Mass, MassError, SeedLabel, SeedPath};

/// Estimation smoothing supported by [`StochKernel::estimate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Smoothing {
    /// Empirical transition counts only.
    None,
    /// Add the same exact pseudocount to every symbol in the corpus alphabet.
    AddK(Ratio<u64>),
}

/// Failure to construct or evaluate a stochastic kernel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KernelError {
    /// No transitions could be observed.
    EmptyCorpus,
    /// The initial state is shorter than the requested order.
    ShortInitialState {
        /// Required number of symbols.
        order: usize,
        /// Number supplied.
        actual: usize,
    },
    /// A table state has the wrong order.
    StateOrder {
        /// Required number of symbols.
        order: usize,
        /// Number supplied.
        actual: usize,
    },
    /// The smoothing pseudocount is zero.
    ZeroSmoothing,
    /// Exact mass construction failed.
    Mass(MassError),
}

impl fmt::Display for KernelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCorpus => formatter.write_str("corpus contains no Markov transitions"),
            Self::ShortInitialState { order, actual } => {
                write!(
                    formatter,
                    "initial state has {actual} symbols, but order {order} requires at least {order}"
                )
            }
            Self::StateOrder { order, actual } => {
                write!(
                    formatter,
                    "kernel state has {actual} symbols, but chain order is {order}"
                )
            }
            Self::ZeroSmoothing => formatter.write_str("AddK smoothing must be positive"),
            Self::Mass(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for KernelError {}

impl From<MassError> for KernelError {
    fn from(value: MassError) -> Self {
        Self::Mass(value)
    }
}

/// A finitely presented stochastic kernel `S -> Mass<A>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StochKernel<S: Ord, A: Ord> {
    table: BTreeMap<S, Mass<A>>,
    fallback: Mass<A>,
}

impl<S: Ord + Clone, A: Ord + Clone> StochKernel<S, A> {
    /// Construct a kernel from an explicit table and total fallback.
    #[must_use]
    pub const fn new(table: BTreeMap<S, Mass<A>>, fallback: Mass<A>) -> Self {
        Self { table, fallback }
    }

    /// Apply the kernel, using its fallback on an unlisted state.
    #[must_use]
    pub fn apply(&self, state: &S) -> &Mass<A> {
        self.table.get(state).unwrap_or(&self.fallback)
    }

    /// Compose two kernels in the Kleisli category.
    ///
    /// # Errors
    ///
    /// Returns an exact-arithmetic error inherited from [`Mass::bind`].
    pub fn then<B: Ord + Clone>(
        &self,
        next: &StochKernel<A, B>,
    ) -> Result<StochKernel<S, B>, MassError> {
        let table = self
            .table
            .iter()
            .map(|(state, mass)| {
                mass.bind(|value| next.apply(value).clone())
                    .map(|composed| (state.clone(), composed))
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        let fallback = self.fallback.bind(|value| next.apply(value).clone())?;
        Ok(StochKernel::new(table, fallback))
    }

    /// Iterate over the explicitly presented states.
    pub fn states(&self) -> impl Iterator<Item = (&S, &Mass<A>)> {
        self.table.iter()
    }

    /// First explicitly presented state in canonical order.
    #[must_use]
    pub fn first_state(&self) -> Option<&S> {
        self.table.keys().next()
    }

    /// The distribution used for unlisted states.
    #[must_use]
    pub const fn fallback(&self) -> &Mass<A> {
        &self.fallback
    }
}

impl<A: Ord + Clone> StochKernel<Vec<A>, A> {
    /// Estimate an order-`k` chain from symbol sequences.
    ///
    /// `AddK` uses the union of all corpus symbols as the finite alphabet and
    /// adds the exact rational pseudocount to every outgoing symbol.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::EmptyCorpus`] if no transition exists, rejects a
    /// zero pseudocount, and propagates checked mass arithmetic failures.
    pub fn estimate(
        order: usize,
        corpus: &[Vec<A>],
        smoothing: Smoothing,
    ) -> Result<Self, KernelError> {
        let alphabet = corpus
            .iter()
            .flat_map(|sequence| sequence.iter().cloned())
            .collect::<BTreeSet<_>>();
        let mut counts = BTreeMap::<Vec<A>, BTreeMap<A, u64>>::new();
        let mut fallback_counts = BTreeMap::<A, u64>::new();
        for sequence in corpus {
            if sequence.len() <= order {
                continue;
            }
            for index in order..sequence.len() {
                let state = sequence[index - order..index].to_vec();
                let symbol = sequence[index].clone();
                let state_count = counts
                    .entry(state)
                    .or_default()
                    .entry(symbol.clone())
                    .or_default();
                *state_count = state_count.checked_add(1).ok_or(MassError::Overflow)?;
                let fallback_count = fallback_counts.entry(symbol).or_default();
                *fallback_count = fallback_count.checked_add(1).ok_or(MassError::Overflow)?;
            }
        }
        if counts.is_empty() {
            return Err(KernelError::EmptyCorpus);
        }

        let build = |observed: &BTreeMap<A, u64>| -> Result<Mass<A>, KernelError> {
            match smoothing {
                Smoothing::None => Mass::weighted(
                    observed
                        .iter()
                        .map(|(symbol, count)| (*count, symbol.clone())),
                )
                .map_err(Into::into),
                Smoothing::AddK(k) => {
                    if *k.numer() == 0 {
                        return Err(KernelError::ZeroSmoothing);
                    }
                    let denominator = *k.denom();
                    let numerator = *k.numer();
                    let weighted = alphabet
                        .iter()
                        .map(|symbol| {
                            let observed = observed.get(symbol).copied().unwrap_or(0);
                            observed
                                .checked_mul(denominator)
                                .and_then(|value| value.checked_add(numerator))
                                .map(|weight| (weight, symbol.clone()))
                                .ok_or(KernelError::Mass(MassError::Overflow))
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    Mass::weighted(weighted).map_err(Into::into)
                }
            }
        };

        let table = counts
            .iter()
            .map(|(state, observed)| build(observed).map(|mass| (state.clone(), mass)))
            .collect::<Result<_, _>>()?;
        let fallback = build(&fallback_counts)?;
        Ok(Self::new(table, fallback))
    }
}

/// An arbitrary-order Markov chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkovChain<A: Ord> {
    order: usize,
    kernel: StochKernel<Vec<A>, A>,
}

impl<A: Ord + Clone> MarkovChain<A> {
    /// Construct a chain and validate every explicit state's length.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::StateOrder`] for a malformed table.
    pub fn new(order: usize, kernel: StochKernel<Vec<A>, A>) -> Result<Self, KernelError> {
        if let Some((state, _)) = kernel.states().find(|(state, _)| state.len() != order) {
            return Err(KernelError::StateOrder {
                order,
                actual: state.len(),
            });
        }
        Ok(Self { order, kernel })
    }

    /// The chain order.
    #[must_use]
    pub const fn order(&self) -> usize {
        self.order
    }

    /// Canonical initial state from the first presented table row.
    #[must_use]
    pub fn initial_state(&self) -> Option<&[A]> {
        self.kernel.first_state().map(Vec::as_slice)
    }

    /// Draw one successor from the final order-sized suffix of `window`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::ShortInitialState`] if the window is too short.
    pub fn step(&self, window: &[A], path: &SeedPath) -> Result<A, KernelError> {
        if window.len() < self.order {
            return Err(KernelError::ShortInitialState {
                order: self.order,
                actual: window.len(),
            });
        }
        let state = window[window.len() - self.order..].to_vec();
        Ok(self.kernel.apply(&state).sample(path))
    }

    /// Reproducibly unfold `n` successors after `init`.
    ///
    /// # Errors
    ///
    /// As [`Self::step`].
    pub fn unfold(&self, init: Vec<A>, n: usize, path: &SeedPath) -> Result<Vec<A>, KernelError> {
        if init.len() < self.order {
            return Err(KernelError::ShortInitialState {
                order: self.order,
                actual: init.len(),
            });
        }
        let mut output = init;
        for index in 0..n {
            let next = self.step(
                &output,
                &path.child(SeedLabel::Index(u64::try_from(index).unwrap_or(u64::MAX))),
            )?;
            output.push(next);
        }
        Ok(output)
    }
}

impl<A> MarkovChain<A>
where
    A: Ord + Clone + Send + Sync + 'static,
{
    /// Build a stateful event stream from this chain.
    ///
    /// Each realized event is anchored at the query cursor. Its duration,
    /// clamped to at least one tick, is the stream step width.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::ShortInitialState`] before constructing the
    /// stream when `init` is too short.
    pub fn stream<F>(
        &self,
        init: Vec<A>,
        path: SeedPath,
        realize: F,
    ) -> Result<TimePattern<MidiEvent>, KernelError>
    where
        F: Fn(&A) -> MidiEvent + Send + Sync + 'static,
    {
        if init.len() < self.order {
            return Err(KernelError::ShortInitialState {
                order: self.order,
                actual: init.len(),
            });
        }
        let chain = self.clone();
        let state = Mutex::new((init, 0_u64));
        Ok(TimePattern::stream(move |cursor| {
            let mut guard = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let step_path = path.child(SeedLabel::Index(guard.1));
            let symbol = chain
                .step(&guard.0, &step_path)
                .expect("stream constructor validated the initial state");
            guard.0.push(symbol.clone());
            if chain.order > 0 && guard.0.len() > chain.order {
                let excess = guard.0.len() - chain.order;
                guard.0.drain(..excess);
            }
            guard.1 = guard.1.saturating_add(1);
            let event = realize(&symbol).with_start_tick(cursor);
            StreamStep {
                step_ticks: event.duration_ticks().max(1),
                events: vec![event],
            }
        }))
    }
}

/// Finite carrier making the stochastic seed part of coalgebra state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeededBitState {
    /// Root seed.
    pub seed: u64,
    /// Most recent bit.
    pub bit: u8,
    /// Draw index.
    pub step: u64,
}

/// `F(X) = X x X` transition for [`SeededBitCoalgebra`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeededBitTransition {
    /// Source state recovered by `head`.
    pub head: SeededBitState,
    /// Deterministic successor recovered by `tail`.
    pub tail: SeededBitState,
}

/// A deterministic coalgebra whose apparent randomness is carried by
/// `(seed, window, step_index)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SeededBitCoalgebra;

impl Coalgebra for SeededBitCoalgebra {
    type X = SeededBitState;
    type FX = SeededBitTransition;

    fn c(state: &Self::X) -> Self::FX {
        let next = SeedPath::root(state.seed)
            .child(SeedLabel::Index(state.step))
            .draw_u64() as u8
            & 1;
        SeededBitTransition {
            head: *state,
            tail: SeededBitState {
                seed: state.seed,
                bit: next,
                step: state.step.saturating_add(1),
            },
        }
    }

    fn head(transition: &Self::FX) -> Self::X {
        transition.head
    }

    fn tail(transition: &Self::FX) -> Self::X {
        transition.tail
    }
}

#[cfg(test)]
mod tests {
    use neume_cat::laws::{ValueRoundTrip, check_coalgebra_model};
    use panproto_gat::ModelValue;

    use super::*;

    impl ValueRoundTrip for SeededBitState {
        fn to_modelvalue(&self) -> ModelValue {
            ModelValue::List(vec![
                ModelValue::Int(self.seed as i64),
                ModelValue::Int(i64::from(self.bit)),
                ModelValue::Int(self.step as i64),
            ])
        }

        fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
            let ModelValue::List(items) = value else {
                return Err("SeededBitState expects a list".to_owned());
            };
            let [
                ModelValue::Int(seed),
                ModelValue::Int(bit),
                ModelValue::Int(step),
            ] = items.as_slice()
            else {
                return Err("SeededBitState expects three integers".to_owned());
            };
            Ok(Self {
                seed: *seed as u64,
                bit: *bit as u8,
                step: *step as u64,
            })
        }
    }

    impl ValueRoundTrip for SeededBitTransition {
        fn to_modelvalue(&self) -> ModelValue {
            ModelValue::List(vec![self.head.to_modelvalue(), self.tail.to_modelvalue()])
        }

        fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
            let ModelValue::List(items) = value else {
                return Err("SeededBitTransition expects a list".to_owned());
            };
            let [head, tail] = items.as_slice() else {
                return Err("SeededBitTransition expects two states".to_owned());
            };
            Ok(Self {
                head: SeededBitState::from_modelvalue(head)?,
                tail: SeededBitState::from_modelvalue(tail)?,
            })
        }
    }

    fn analytic_chain(smoothing: Smoothing) -> MarkovChain<u8> {
        let kernel =
            StochKernel::estimate(1, &[vec![0, 0, 1, 0, 1, 1]], smoothing).expect("estimate");
        MarkovChain::new(1, kernel).expect("chain")
    }

    #[test]
    fn estimate_matches_counts_and_add_k() {
        let empirical = analytic_chain(Smoothing::None);
        assert_eq!(
            empirical.kernel.apply(&vec![0]).weight_of(&0),
            Ratio::new(1, 3)
        );
        assert_eq!(
            empirical.kernel.apply(&vec![0]).weight_of(&1),
            Ratio::new(2, 3)
        );

        let smoothed = analytic_chain(Smoothing::AddK(Ratio::new(1, 2)));
        assert_eq!(
            smoothed.kernel.apply(&vec![0]).weight_of(&0),
            Ratio::new(3, 8)
        );
        assert_eq!(
            smoothed.kernel.apply(&vec![0]).weight_of(&1),
            Ratio::new(5, 8)
        );
    }

    #[test]
    fn unfold_is_reproducible_and_prefix_stable() {
        let chain = analytic_chain(Smoothing::None);
        let path = SeedPath::root(41);
        let short = chain.unfold(vec![0], 16, &path).unwrap();
        let long = chain.unfold(vec![0], 32, &path).unwrap();
        assert_eq!(short, long[..short.len()]);
        assert_eq!(short, chain.unfold(vec![0], 16, &path).unwrap());
    }

    #[test]
    fn kleisli_composition_is_associative() {
        let first = StochKernel::new(
            BTreeMap::from([(0_u8, Mass::weighted([(1, 0_u8), (1, 1)]).unwrap())]),
            Mass::point(0),
        );
        let second = StochKernel::new(
            BTreeMap::from([
                (0_u8, Mass::weighted([(1, 1_u8), (1, 2)]).unwrap()),
                (1_u8, Mass::point(2)),
            ]),
            Mass::point(1),
        );
        let third = StochKernel::new(
            BTreeMap::from([
                (1_u8, Mass::point(3_u8)),
                (2_u8, Mass::weighted([(1, 3_u8), (1, 4)]).unwrap()),
            ]),
            Mass::point(4),
        );
        let left = first.then(&second).unwrap().then(&third).unwrap();
        let right = first.then(&second.then(&third).unwrap()).unwrap();
        assert_eq!(left, right);
    }

    #[test]
    fn seeded_carrier_certifies_coalgebra_laws() {
        let states = (0..2)
            .flat_map(|seed| {
                (0..2)
                    .flat_map(move |bit| (0..4).map(move |step| SeededBitState { seed, bit, step }))
            })
            .collect::<Vec<_>>();
        let transitions = states.iter().map(SeededBitCoalgebra::c).collect::<Vec<_>>();
        let violations = check_coalgebra_model(
            "SeededBitMarkov",
            &states,
            &transitions,
            SeededBitCoalgebra::c,
            SeededBitCoalgebra::head,
            SeededBitCoalgebra::tail,
            SeededBitCoalgebra::step,
        )
        .expect("check model");
        assert!(violations.is_empty(), "{violations:#?}");
    }
}
