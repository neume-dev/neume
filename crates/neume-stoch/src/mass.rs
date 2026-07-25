//! Exact finite probability distributions.
//!
//! [`Mass`] is the finitely supported distribution monad over ordered
//! carriers. All stored weights are reduced nonnegative rationals whose sum is
//! exactly one. Arithmetic combinators use checked operations and report
//! [`MassError::Overflow`] instead of wrapping or panicking.

use std::collections::BTreeMap;
use std::fmt;

use neume_cat::Group;
use num_rational::Ratio;
use rand_chacha::rand_core::Rng;

use crate::SeedPath;

const TEMPER_GRID: u64 = 1_u64 << 32;

/// Failure to construct or combine a finite probability distribution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MassError {
    /// No weighted entries or mixture parts were supplied.
    Empty,
    /// Entries were supplied, but every weight was zero.
    ZeroTotal,
    /// A reduced rational numerator or denominator cannot fit in `u64`.
    Overflow,
}

impl fmt::Display for MassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("a finite distribution cannot be empty"),
            Self::ZeroTotal => f.write_str("distribution weights must have positive total mass"),
            Self::Overflow => f.write_str("distribution rational arithmetic overflowed u64"),
        }
    }
}

impl std::error::Error for MassError {}

/// A normalized, finitely supported probability distribution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mass<A: Ord>(BTreeMap<A, Ratio<u64>>);

impl<A: Ord + Clone> Mass<A> {
    /// Construct the point distribution concentrated at `value`.
    #[must_use]
    pub fn point(value: A) -> Self {
        Self(BTreeMap::from([(value, Ratio::from_integer(1))]))
    }

    /// Normalize nonnegative integer weights into an exact distribution.
    ///
    /// Repeated values have their weights combined before normalization.
    ///
    /// # Errors
    ///
    /// Returns [`MassError::Empty`] for no entries,
    /// [`MassError::ZeroTotal`] when all entries have zero weight, and
    /// [`MassError::Overflow`] when duplicate or total weights overflow.
    pub fn weighted(entries: impl IntoIterator<Item = (u64, A)>) -> Result<Self, MassError> {
        let mut saw_entry = false;
        let mut integer_weights = BTreeMap::<A, u64>::new();
        for (weight, value) in entries {
            saw_entry = true;
            if weight == 0 {
                continue;
            }
            let accumulated = integer_weights.entry(value).or_default();
            *accumulated = accumulated.checked_add(weight).ok_or(MassError::Overflow)?;
        }
        if !saw_entry {
            return Err(MassError::Empty);
        }
        if integer_weights.is_empty() {
            return Err(MassError::ZeroTotal);
        }
        let total = integer_weights.values().try_fold(0_u64, |sum, weight| {
            sum.checked_add(*weight).ok_or(MassError::Overflow)
        })?;
        let weights = integer_weights
            .into_iter()
            .map(|(value, weight)| (value, Ratio::new(weight, total)))
            .collect();
        Ok(Self(weights))
    }

    /// Monadic bind, multiplying branch weights and summing equal outputs.
    ///
    /// # Errors
    ///
    /// Returns [`MassError::Overflow`] if any reduced rational result cannot
    /// fit in `u64`.
    pub fn bind<B: Ord + Clone>(&self, k: impl Fn(&A) -> Mass<B>) -> Result<Mass<B>, MassError> {
        let mut weights = BTreeMap::new();
        for (value, outer_weight) in &self.0 {
            let inner = k(value);
            for (output, inner_weight) in inner.0 {
                let contribution = checked_mul(outer_weight, &inner_weight)?;
                checked_accumulate(&mut weights, output, contribution)?;
            }
        }
        Ok(Mass(weights))
    }

    /// Push this distribution forward through a deterministic function.
    ///
    /// # Errors
    ///
    /// Returns [`MassError::Overflow`] if weights of colliding outputs cannot
    /// be combined in `u64`.
    pub fn map<B: Ord + Clone>(&self, f: impl Fn(&A) -> B) -> Result<Mass<B>, MassError> {
        self.bind(|value| Mass::point(f(value)))
    }

    /// Form a convex combination of already normalized distributions.
    ///
    /// # Errors
    ///
    /// Returns [`MassError::Empty`] for no parts,
    /// [`MassError::ZeroTotal`] for all-zero coefficients, and
    /// [`MassError::Overflow`] for unrepresentable rational arithmetic.
    pub fn mix(parts: &[(u64, Mass<A>)]) -> Result<Self, MassError> {
        if parts.is_empty() {
            return Err(MassError::Empty);
        }
        let total = parts.iter().try_fold(0_u64, |sum, (coefficient, _)| {
            sum.checked_add(*coefficient).ok_or(MassError::Overflow)
        })?;
        if total == 0 {
            return Err(MassError::ZeroTotal);
        }

        let mut weights = BTreeMap::new();
        for (coefficient, part) in parts {
            if *coefficient == 0 {
                continue;
            }
            let part_weight = Ratio::new(*coefficient, total);
            for (value, weight) in &part.0 {
                let contribution = checked_mul(&part_weight, weight)?;
                checked_accumulate(&mut weights, value.clone(), contribution)?;
            }
        }
        Ok(Self(weights))
    }

    /// Restrict to matching support and renormalize.
    ///
    /// Returns `Ok(None)` when no support value matches.
    ///
    /// # Errors
    ///
    /// Returns [`MassError::Overflow`] if exact renormalization cannot fit in
    /// `u64`.
    pub fn condition(&self, pred: impl Fn(&A) -> bool) -> Result<Option<Self>, MassError> {
        let selected: BTreeMap<A, Ratio<u64>> = self
            .0
            .iter()
            .filter(|(value, _)| pred(value))
            .map(|(value, weight)| (value.clone(), *weight))
            .collect();
        if selected.is_empty() {
            return Ok(None);
        }
        let total = checked_sum(selected.values())?;
        let normalized = selected
            .into_iter()
            .map(|(value, weight)| Ok((value, checked_div(&weight, &total)?)))
            .collect::<Result<_, MassError>>()?;
        Ok(Some(Self(normalized)))
    }

    /// Sharpen or flatten weights on a fixed `2^32` rational grid.
    ///
    /// `beta == 0` is exactly uniform over support, and `beta == 1` returns
    /// the original exact distribution. Other exponents compute `w^beta`,
    /// round it to the nearest positive grid point, then normalize exactly.
    ///
    /// # Errors
    ///
    /// Returns [`MassError::Overflow`] if the quantized weights cannot be
    /// normalized in `u64`.
    pub fn temper(&self, beta: Ratio<u64>) -> Result<Self, MassError> {
        if *beta.numer() == 0 {
            return Self::weighted(self.0.keys().cloned().map(|value| (1, value)));
        }
        if beta == Ratio::from_integer(1) {
            return Ok(self.clone());
        }

        let exponent = *beta.numer() as f64 / *beta.denom() as f64;
        let quantized = self.0.iter().map(|(value, weight)| {
            let probability = *weight.numer() as f64 / *weight.denom() as f64;
            let grid_weight = (probability.powf(exponent) * TEMPER_GRID as f64)
                .round()
                .clamp(1.0, TEMPER_GRID as f64) as u64;
            (grid_weight, value.clone())
        });
        Self::weighted(quantized)
    }

    /// Sample by inverse CDF over support's deterministic sort order.
    #[must_use]
    pub fn sample(&self, path: &SeedPath) -> A {
        let draw = path.rng().next_u64();
        let target = draw as f64 / (u64::MAX as f64 + 1.0);
        let mut cumulative = 0.0;
        let mut last = None;
        for (value, weight) in &self.0 {
            last = Some(value);
            cumulative += *weight.numer() as f64 / *weight.denom() as f64;
            if target < cumulative {
                return value.clone();
            }
        }
        last.expect("Mass invariant requires nonempty support")
            .clone()
    }

    /// Iterate over support in deterministic sort order.
    pub fn support(&self) -> impl Iterator<Item = &A> {
        self.0.keys()
    }

    /// Return the exact probability of `value`, or zero when absent.
    #[must_use]
    pub fn weight_of(&self, value: &A) -> Ratio<u64> {
        self.0
            .get(value)
            .copied()
            .unwrap_or_else(|| Ratio::from_integer(0))
    }
}

impl<A: Ord + Clone + Group> Mass<A> {
    /// Convolve two distributions using the carrier's certified group law.
    ///
    /// # Errors
    ///
    /// Returns [`MassError::Overflow`] if product or accumulated weights
    /// cannot fit in `u64`.
    pub fn conv(&self, other: &Self) -> Result<Self, MassError> {
        let mut weights = BTreeMap::new();
        for (left, left_weight) in &self.0 {
            for (right, right_weight) in &other.0 {
                let contribution = checked_mul(left_weight, right_weight)?;
                checked_accumulate(&mut weights, left.op(right), contribution)?;
            }
        }
        Ok(Self(weights))
    }
}

fn checked_accumulate<A: Ord>(
    weights: &mut BTreeMap<A, Ratio<u64>>,
    value: A,
    contribution: Ratio<u64>,
) -> Result<(), MassError> {
    match weights.entry(value) {
        std::collections::btree_map::Entry::Vacant(entry) => {
            entry.insert(contribution);
        }
        std::collections::btree_map::Entry::Occupied(mut entry) => {
            let sum = checked_add(entry.get(), &contribution)?;
            entry.insert(sum);
        }
    }
    Ok(())
}

fn checked_sum<'a>(
    weights: impl IntoIterator<Item = &'a Ratio<u64>>,
) -> Result<Ratio<u64>, MassError> {
    weights
        .into_iter()
        .try_fold(Ratio::from_integer(0), |sum, weight| {
            checked_add(&sum, weight)
        })
}

fn checked_add(left: &Ratio<u64>, right: &Ratio<u64>) -> Result<Ratio<u64>, MassError> {
    let left_num = u128::from(*left.numer());
    let left_den = u128::from(*left.denom());
    let right_num = u128::from(*right.numer());
    let right_den = u128::from(*right.denom());
    let divisor = gcd_u128(left_den, right_den);
    let left_scale = right_den / divisor;
    let right_scale = left_den / divisor;
    let numerator = left_num
        .checked_mul(left_scale)
        .and_then(|value| {
            right_num
                .checked_mul(right_scale)
                .and_then(|other| value.checked_add(other))
        })
        .ok_or(MassError::Overflow)?;
    let denominator = left_den
        .checked_mul(left_scale)
        .ok_or(MassError::Overflow)?;
    ratio_from_u128(numerator, denominator)
}

fn checked_mul(left: &Ratio<u64>, right: &Ratio<u64>) -> Result<Ratio<u64>, MassError> {
    let left_num = *left.numer();
    let left_den = *left.denom();
    let right_num = *right.numer();
    let right_den = *right.denom();
    let cross_left = gcd_u64(left_num, right_den);
    let cross_right = gcd_u64(right_num, left_den);
    let numerator = (left_num / cross_left)
        .checked_mul(right_num / cross_right)
        .ok_or(MassError::Overflow)?;
    let denominator = (left_den / cross_right)
        .checked_mul(right_den / cross_left)
        .ok_or(MassError::Overflow)?;
    Ok(Ratio::new(numerator, denominator))
}

fn checked_div(left: &Ratio<u64>, right: &Ratio<u64>) -> Result<Ratio<u64>, MassError> {
    if *right.numer() == 0 {
        return Err(MassError::ZeroTotal);
    }
    let left_num = *left.numer();
    let left_den = *left.denom();
    let right_num = *right.numer();
    let right_den = *right.denom();
    let cross_num = gcd_u64(left_num, right_num);
    let cross_den = gcd_u64(right_den, left_den);
    let numerator = (left_num / cross_num)
        .checked_mul(right_den / cross_den)
        .ok_or(MassError::Overflow)?;
    let denominator = (left_den / cross_den)
        .checked_mul(right_num / cross_num)
        .ok_or(MassError::Overflow)?;
    Ok(Ratio::new(numerator, denominator))
}

fn ratio_from_u128(numerator: u128, denominator: u128) -> Result<Ratio<u64>, MassError> {
    let divisor = gcd_u128(numerator, denominator);
    let numerator = numerator / divisor;
    let denominator = denominator / divisor;
    Ok(Ratio::new(
        u64::try_from(numerator).map_err(|_| MassError::Overflow)?,
        u64::try_from(denominator).map_err(|_| MassError::Overflow)?,
    ))
}

const fn gcd_u64(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

const fn gcd_u128(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

#[cfg(test)]
mod tests {
    use neume_cat::instances::zn::Zn;
    use neume_cat::laws::{
        ValueRoundTrip, check_functor_model, check_monad_model, check_monoid_model,
    };
    use num_rational::Ratio;
    use panproto_gat::{Equation, ModelValue, Operation, Sort, SortExpr, Term, Theory};
    use proptest::prelude::*;

    use super::*;

    const SAMPLING_MORPHISM_SAMPLES: u32 = 1_024;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Shift {
        Zero,
        One,
        Two,
    }

    impl Shift {
        const fn all() -> [Self; 3] {
            [Self::Zero, Self::One, Self::Two]
        }

        const fn amount(self) -> i64 {
            match self {
                Self::Zero => 0,
                Self::One => 1,
                Self::Two => 2,
            }
        }

        fn apply(self, value: i64) -> i64 {
            (value + self.amount()).rem_euclid(3)
        }

        fn compose(left: Self, right: Self) -> Self {
            match (left.amount() + right.amount()).rem_euclid(3) {
                0 => Self::Zero,
                1 => Self::One,
                _ => Self::Two,
            }
        }
    }

    impl ValueRoundTrip for Shift {
        fn to_modelvalue(&self) -> ModelValue {
            ModelValue::Int(self.amount())
        }

        fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
            match value {
                ModelValue::Int(0) => Ok(Self::Zero),
                ModelValue::Int(1) => Ok(Self::One),
                ModelValue::Int(2) => Ok(Self::Two),
                other => Err(format!("invalid shift value {other:?}")),
            }
        }
    }

    impl ValueRoundTrip for Mass<i64> {
        fn to_modelvalue(&self) -> ModelValue {
            ModelValue::List(
                self.0
                    .iter()
                    .map(|(value, weight)| {
                        ModelValue::List(vec![
                            ModelValue::Int(*value),
                            ModelValue::Int(*weight.numer() as i64),
                            ModelValue::Int(*weight.denom() as i64),
                        ])
                    })
                    .collect(),
            )
        }

        fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
            let ModelValue::List(entries) = value else {
                return Err(format!("Mass: expected List, got {value:?}"));
            };
            let mut weights = BTreeMap::new();
            for entry in entries {
                let ModelValue::List(parts) = entry else {
                    return Err("Mass entry must be a list".into());
                };
                let [
                    ModelValue::Int(value),
                    ModelValue::Int(num),
                    ModelValue::Int(den),
                ] = parts.as_slice()
                else {
                    return Err("Mass entry must contain value, numerator, denominator".into());
                };
                let numerator = u64::try_from(*num).map_err(|error| error.to_string())?;
                let denominator = u64::try_from(*den).map_err(|error| error.to_string())?;
                weights.insert(*value, Ratio::new(numerator, denominator));
            }
            Ok(Self(weights))
        }
    }

    fn dyadic_carrier() -> Vec<Mass<i64>> {
        vec![
            Mass::point(0),
            Mass::point(1),
            Mass::point(2),
            Mass::weighted([(1, 0), (1, 1)]).unwrap(),
            Mass::weighted([(1, 1), (1, 2)]).unwrap(),
            Mass::weighted([(1, 2), (1, 0)]).unwrap(),
        ]
    }

    #[test]
    fn construction_and_core_combinators_are_exact() {
        let mass = Mass::weighted([(1, 60), (3, 67), (0, 72)]).unwrap();
        assert_eq!(mass.weight_of(&60), Ratio::new(1, 4));
        assert_eq!(mass.weight_of(&67), Ratio::new(3, 4));
        assert_eq!(mass.weight_of(&72), Ratio::from_integer(0));

        let conditioned = mass.condition(|pitch| *pitch > 60).unwrap().unwrap();
        assert_eq!(conditioned, Mass::point(67));
        assert_eq!(
            mass.temper(Ratio::from_integer(0)).unwrap(),
            Mass::weighted([(1, 60), (1, 67)]).unwrap()
        );
        assert_eq!(mass.temper(Ratio::from_integer(1)).unwrap(), mass);
    }

    #[test]
    fn invalid_and_overflowing_inputs_are_rejected() {
        assert_eq!(Mass::<i64>::weighted([]), Err(MassError::Empty));
        assert_eq!(Mass::weighted([(0, 1), (0, 2)]), Err(MassError::ZeroTotal));
        assert_eq!(
            Mass::weighted([(u64::MAX, 1), (1, 2)]),
            Err(MassError::Overflow)
        );

        let narrow = Mass::weighted([(1, 0), (u64::MAX - 1, 1)])
            .unwrap()
            .temper(Ratio::from_integer(1))
            .unwrap();
        assert_eq!(narrow.bind(|_| narrow.clone()), Err(MassError::Overflow));
        assert_eq!(
            Mass::mix(&[(1, narrow), (1, Mass::point(2))]),
            Err(MassError::Overflow)
        );
    }

    #[test]
    fn functor_and_monad_laws_are_certified_on_dyadic_carrier() {
        let base = [0_i64, 1, 2];
        let wrapped = dyadic_carrier();
        let arrows = Shift::all();
        let functor_violations = check_functor_model(
            "MassFunctor",
            &base,
            &wrapped,
            &arrows,
            |arrow: &Shift, value: &i64| arrow.apply(*value),
            |left: &Shift, right: &Shift| Shift::compose(*left, *right),
            |arrow: &Shift, mass: &Mass<i64>| mass.map(|value| arrow.apply(*value)).unwrap(),
        )
        .unwrap();
        assert!(functor_violations.is_empty(), "{functor_violations:#?}");

        let monad_violations = check_monad_model(
            "MassMonad",
            &base,
            &wrapped,
            &arrows,
            |value: &i64| Mass::point(*value),
            |arrow: &Shift, value: &i64| Mass::point(arrow.apply(*value)),
            |mass: &Mass<i64>, arrow: &Shift| {
                mass.bind(|value| Mass::point(arrow.apply(*value))).unwrap()
            },
            |left: &Shift, right: &Shift| Shift::compose(*left, *right),
        )
        .unwrap();
        assert!(monad_violations.is_empty(), "{monad_violations:#?}");
    }

    fn monoid_theory() -> Theory {
        const MASS: &str = "Mass";
        const POINT_IDENTITY: &str = "point_identity";
        const CONV: &str = "conv";
        let mass = SortExpr::app(MASS, Vec::new());
        let point = || Term::app(POINT_IDENTITY, vec![]);
        let conv = |left, right| Term::app(CONV, vec![left, right]);
        let value = |name| Term::var(name);
        Theory::new(
            "MassConvolution",
            vec![Sort::simple(MASS)],
            vec![
                Operation::nullary(POINT_IDENTITY, mass.clone()),
                Operation::new(
                    CONV,
                    vec![
                        ("left".into(), mass.clone()),
                        ("right".into(), mass.clone()),
                    ],
                    mass,
                ),
            ],
            vec![
                Equation::new("left_identity", conv(point(), value("x")), value("x")),
                Equation::new("right_identity", conv(value("x"), point()), value("x")),
                Equation::new(
                    "associativity",
                    conv(conv(value("x"), value("y")), value("z")),
                    conv(value("x"), conv(value("y"), value("z"))),
                ),
            ],
        )
    }

    #[test]
    fn convolution_is_a_certified_monoid_on_z12() {
        type Z12 = Zn<12>;
        let mut carrier: Vec<Mass<Z12>> = Z12::carrier().into_iter().map(Mass::point).collect();
        carrier.push(Mass::weighted(Z12::carrier().into_iter().map(|value| (1, value))).unwrap());
        let theory = monoid_theory();
        let violations = check_monoid_model(
            "MassConvolutionZ12",
            &theory,
            "Mass",
            "point_identity",
            "conv",
            &carrier,
            Mass::point(Z12::identity()),
            |left, right| left.conv(right).unwrap(),
        )
        .unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(32))]

        #[test]
        fn sampling_is_deterministic_and_stays_in_support(root: u64, left in 1_u64..100, right in 1_u64..100) {
            let mass = Mass::weighted([(left, 0_i64), (right, 1_i64)]).unwrap();
            let path = SeedPath::root(root);
            let first = mass.sample(&path);
            prop_assert_eq!(first, mass.sample(&path));
            prop_assert!(mass.support().any(|value| *value == first));
        }

        #[test]
        fn bind_sampling_morphism_matches_two_stage_draws(
            base_root: u64,
            left in 1_u64..100,
            right in 1_u64..100,
        ) {
            use crate::SeedLabel;

            let mass = Mass::weighted([(left, 0_i64), (right, 1_i64)]).unwrap();
            let kernel = |value: &i64| {
                if *value == 0 {
                    Mass::weighted([(1, 10_i64), (1, 11_i64)]).unwrap()
                } else {
                    Mass::point(11_i64)
                }
            };
            let bound = mass.bind(kernel).unwrap();
            let expected_ten = checked_mul(&mass.weight_of(&0), &Ratio::new(1, 2)).unwrap();
            let expected_eleven = checked_add(
                &checked_mul(&mass.weight_of(&0), &Ratio::new(1, 2)).unwrap(),
                &mass.weight_of(&1),
            ).unwrap();
            prop_assert_eq!(bound.weight_of(&10), expected_ten);
            prop_assert_eq!(bound.weight_of(&11), expected_eleven);

            let mut bound_tens = 0_u32;
            let mut staged_tens = 0_u32;
            for sample_index in 0..SAMPLING_MORPHISM_SAMPLES {
                let root = SeedPath::root(base_root.wrapping_add(u64::from(sample_index)));
                if bound.sample(&root.child(SeedLabel::Name("bound".into()))) == 10 {
                    bound_tens += 1;
                }
                let outer = mass.sample(&root.child(SeedLabel::Name("outer".into())));
                if kernel(&outer).sample(&root.child(SeedLabel::Name("inner".into()))) == 10 {
                    staged_tens += 1;
                }
            }
            let empirical_gap =
                (f64::from(bound_tens) - f64::from(staged_tens)).abs()
                    / f64::from(SAMPLING_MORPHISM_SAMPLES);
            prop_assert!(empirical_gap < 0.12, "empirical gap was {empirical_gap}");
        }
    }
}
