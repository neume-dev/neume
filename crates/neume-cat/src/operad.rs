//! Pure-Rust bounded law checking for uncolored and colored operads.
//!
//! [`crate::Operad`] is the one-color special case. [`ColoredOperad`] makes
//! the domain of substitution explicit: every operation has an ordered input
//! profile and one output color, every color has its own identity, and
//! substitution returns `None` outside its typed domain.
//!
//! The checkers in this module enumerate every relevant assignment drawn from
//! the supplied finite color and operation slices. That is exhaustive for
//! those slices, but it is a global proof only when the slices are themselves
//! complete finite carriers. Package registrations should describe that
//! distinction with [`crate::law_test::LawTestScope`].

use std::fmt::Debug;
use std::marker::PhantomData;

use crate::Operad;
use crate::law_test::{LawTestViolation, WitnessBinding};

/// Ordered input colors and output color of one operadic operation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OperationProfile<C> {
    /// Colors required at the operation's input slots.
    pub inputs: Vec<C>,
    /// Color produced by the operation.
    pub output: C,
}

impl<C> OperationProfile<C> {
    /// Construct an operation profile.
    #[must_use]
    pub fn new(inputs: Vec<C>, output: C) -> Self {
        Self { inputs, output }
    }
}

/// A non-symmetric colored operad with partial, type-safe substitution.
///
/// Returning `None` from [`Self::compose`] is part of the mathematical
/// interface, not merely validation layered on top. Composition is defined
/// exactly when the number of inner operations matches the outer input count
/// and each inner output color matches its corresponding outer input color.
pub trait ColoredOperad: Send + Sync + 'static {
    /// Object/color carrier.
    type Color: Clone + PartialEq + Eq + Debug + Send + Sync + 'static;
    /// Operation carrier.
    type Op: Clone + PartialEq + Eq + Debug + Send + Sync + 'static;

    /// Recover the ordered input profile and output color.
    #[must_use]
    fn profile(operation: &Self::Op) -> OperationProfile<Self::Color>;

    /// Identity operation at a particular color.
    #[must_use]
    fn identity(color: &Self::Color) -> Self::Op;

    /// Substitute inner operations into the outer operation.
    ///
    /// Returns `None` if and only if the supplied operations do not inhabit
    /// the outer operation's input profile.
    #[must_use]
    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Option<Self::Op>;
}

/// The sole color used to view an ordinary [`Operad`] as colored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SingleColor;

/// Lawful adapter from the existing one-color [`Operad`] abstraction.
///
/// This wires the existing abstraction into the stronger checker without
/// duplicating or erasing it. The adapter rejects arity mismatches before
/// calling the legacy total-on-domain `Operad::compose` method.
#[derive(Clone, Copy, Debug, Default)]
pub struct UncoloredOperad<O>(PhantomData<fn() -> O>);

impl<O> ColoredOperad for UncoloredOperad<O>
where
    O: Operad,
{
    type Color = SingleColor;
    type Op = O::Op;

    fn profile(operation: &Self::Op) -> OperationProfile<Self::Color> {
        OperationProfile::new(vec![SingleColor; O::arity(operation)], SingleColor)
    }

    fn identity(_color: &Self::Color) -> Self::Op {
        O::id()
    }

    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Option<Self::Op> {
        (inners.len() == O::arity(outer)).then(|| O::compose(outer, inners))
    }
}

/// Stable laws checked by [`check_bounded_colored_operad_laws`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColoredOperadLaw {
    /// The declared color carrier must not be empty.
    NonEmptyColorCarrier,
    /// The declared operation carrier must not be empty.
    NonEmptyOperationCarrier,
    /// Every profile color belongs to the supplied color carrier.
    ProfileColorClosure,
    /// Each color's identity has profile `(color) -> color`.
    IdentityProfile,
    /// Substituting into an identity returns the substituted operation.
    LeftIdentity,
    /// Substituting identities into every input returns the outer operation.
    RightIdentity,
    /// Composition is defined exactly on matching profiles.
    CompositionDomain,
    /// Composition preserves the concatenated input profile and outer output.
    CompositionProfile,
    /// Heterogeneous parallel substitution is associative.
    Associativity,
}

impl ColoredOperadLaw {
    /// Stable machine-readable law name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NonEmptyColorCarrier => "operad_non_empty_color_carrier",
            Self::NonEmptyOperationCarrier => "operad_non_empty_operation_carrier",
            Self::ProfileColorClosure => "operad_profile_color_closure",
            Self::IdentityProfile => "operad_identity_profile",
            Self::LeftIdentity => "operad_left_identity",
            Self::RightIdentity => "operad_right_identity",
            Self::CompositionDomain => "operad_composition_domain",
            Self::CompositionProfile => "operad_composition_profile",
            Self::Associativity => "operad_associativity",
        }
    }
}

/// Exact carrier indices witnessing one colored-operad violation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColoredOperadWitness {
    /// Relevant color indices.
    pub colors: Vec<usize>,
    /// Outer operation, when the law has one.
    pub outer: Option<usize>,
    /// First substitution layer.
    pub middle: Vec<usize>,
    /// Second substitution layer used by associativity.
    pub inner: Vec<usize>,
}

/// One pure-Rust colored-operad law violation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColoredOperadViolation {
    /// Stable violated law.
    pub law: ColoredOperadLaw,
    /// Exact bounded-carrier witness.
    pub witness: ColoredOperadWitness,
    /// Human-readable comparison detail.
    pub detail: String,
}

impl LawTestViolation for ColoredOperadViolation {
    fn law_name(&self) -> &str {
        self.law.name()
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        vec![
            WitnessBinding::new("colors", format!("{:?}", self.witness.colors)),
            WitnessBinding::new("outer", format!("{:?}", self.witness.outer)),
            WitnessBinding::new("middle", format!("{:?}", self.witness.middle)),
            WitnessBinding::new("inner", format!("{:?}", self.witness.inner)),
        ]
    }

    fn assignment_indices(&self) -> Vec<usize> {
        self.witness
            .colors
            .iter()
            .copied()
            .chain(self.witness.outer)
            .chain(self.witness.middle.iter().copied())
            .chain(self.witness.inner.iter().copied())
            .collect()
    }

    fn detail(&self) -> String {
        self.detail.clone()
    }
}

/// Result of a complete enumeration over the supplied bounded carriers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperadCheckReport {
    /// Number of concrete law assignments evaluated.
    pub checked_assignments: usize,
    /// Exact named violations.
    pub violations: Vec<ColoredOperadViolation>,
}

impl OperadCheckReport {
    /// Whether every checked law assignment passed.
    #[must_use]
    pub fn is_success(&self) -> bool {
        self.violations.is_empty()
    }
}

fn tuples(base: usize, width: usize) -> Vec<Vec<usize>> {
    if width == 0 {
        return vec![Vec::new()];
    }
    let prefixes = tuples(base, width - 1);
    let mut result = Vec::with_capacity(prefixes.len().saturating_mul(base));
    for prefix in prefixes {
        for item in 0..base {
            let mut tuple = prefix.clone();
            tuple.push(item);
            result.push(tuple);
        }
    }
    result
}

fn profile_is_in<C: PartialEq>(profile: &OperationProfile<C>, colors: &[C]) -> bool {
    colors.contains(&profile.output) && profile.inputs.iter().all(|color| colors.contains(color))
}

fn substitution_is_typed<C: PartialEq>(
    outer: &OperationProfile<C>,
    inners: &[OperationProfile<C>],
) -> bool {
    outer.inputs.len() == inners.len()
        && outer
            .inputs
            .iter()
            .zip(inners)
            .all(|(expected, inner)| *expected == inner.output)
}

fn substituted_profile<C: Clone>(
    outer: &OperationProfile<C>,
    inners: &[OperationProfile<C>],
) -> OperationProfile<C> {
    OperationProfile::new(
        inners
            .iter()
            .flat_map(|profile| profile.inputs.iter().cloned())
            .collect(),
        outer.output.clone(),
    )
}

/// Exhaustively check colored-operad laws on supplied finite slices.
///
/// All color, operation, heterogeneous middle-substitution, and
/// inner-substitution assignments from the slices are enumerated. Wrong
/// substitution lengths are checked at every shorter length and one length
/// beyond the largest declared arity. The returned assignment count can be
/// copied directly into a [`crate::law_test::LawTestScope`].
///
/// The result is a global certificate only when `colors` and `operations`
/// exhaust complete finite carriers. Otherwise callers must register a
/// bounded scope.
#[must_use]
pub fn check_bounded_colored_operad_laws<O>(
    colors: &[O::Color],
    operations: &[O::Op],
) -> OperadCheckReport
where
    O: ColoredOperad,
{
    let mut checked_assignments = 0usize;
    let mut violations = Vec::new();

    if colors.is_empty() {
        checked_assignments += 1;
        violations.push(ColoredOperadViolation {
            law: ColoredOperadLaw::NonEmptyColorCarrier,
            witness: ColoredOperadWitness::default(),
            detail: "the supplied color carrier is empty".to_owned(),
        });
    }
    if operations.is_empty() {
        checked_assignments += 1;
        violations.push(ColoredOperadViolation {
            law: ColoredOperadLaw::NonEmptyOperationCarrier,
            witness: ColoredOperadWitness::default(),
            detail: "the supplied operation carrier is empty".to_owned(),
        });
    }
    if colors.is_empty() || operations.is_empty() {
        return OperadCheckReport {
            checked_assignments,
            violations,
        };
    }

    let profiles = operations.iter().map(O::profile).collect::<Vec<_>>();

    for (operation_index, profile) in profiles.iter().enumerate() {
        checked_assignments += profile.inputs.len() + 1;
        if !profile_is_in(profile, colors) {
            violations.push(ColoredOperadViolation {
                law: ColoredOperadLaw::ProfileColorClosure,
                witness: ColoredOperadWitness {
                    outer: Some(operation_index),
                    ..ColoredOperadWitness::default()
                },
                detail: format!("operation profile {profile:?} escapes the color carrier"),
            });
        }
    }

    for (color_index, color) in colors.iter().enumerate() {
        let identity = O::identity(color);
        let expected = OperationProfile::new(vec![color.clone()], color.clone());
        let actual = O::profile(&identity);
        checked_assignments += 1;
        if actual != expected {
            violations.push(ColoredOperadViolation {
                law: ColoredOperadLaw::IdentityProfile,
                witness: ColoredOperadWitness {
                    colors: vec![color_index],
                    ..ColoredOperadWitness::default()
                },
                detail: format!("identity profile {actual:?} != {expected:?}"),
            });
        }
    }

    for (operation_index, operation) in operations.iter().enumerate() {
        let profile = &profiles[operation_index];
        let output_identity = O::identity(&profile.output);
        checked_assignments += 1;
        if O::compose(&output_identity, std::slice::from_ref(operation)) != Some(operation.clone())
        {
            violations.push(ColoredOperadViolation {
                law: ColoredOperadLaw::LeftIdentity,
                witness: ColoredOperadWitness {
                    outer: Some(operation_index),
                    ..ColoredOperadWitness::default()
                },
                detail: "compose(identity(output), [operation]) != operation".to_owned(),
            });
        }

        let input_identities = profile.inputs.iter().map(O::identity).collect::<Vec<_>>();
        checked_assignments += 1;
        if O::compose(operation, &input_identities) != Some(operation.clone()) {
            violations.push(ColoredOperadViolation {
                law: ColoredOperadLaw::RightIdentity,
                witness: ColoredOperadWitness {
                    outer: Some(operation_index),
                    ..ColoredOperadWitness::default()
                },
                detail: "compose(operation, input identities) != operation".to_owned(),
            });
        }
    }

    let maximum_arity = profiles
        .iter()
        .map(|profile| profile.inputs.len())
        .max()
        .unwrap_or(0);

    for (outer_index, outer) in operations.iter().enumerate() {
        let outer_profile = &profiles[outer_index];

        for width in 0..=maximum_arity.saturating_add(1) {
            if width == outer_profile.inputs.len() {
                continue;
            }
            for inner_indices in tuples(operations.len(), width) {
                let inners = inner_indices
                    .iter()
                    .map(|index| operations[*index].clone())
                    .collect::<Vec<_>>();
                checked_assignments += 1;
                if O::compose(outer, &inners).is_some() {
                    violations.push(ColoredOperadViolation {
                        law: ColoredOperadLaw::CompositionDomain,
                        witness: ColoredOperadWitness {
                            outer: Some(outer_index),
                            middle: inner_indices,
                            ..ColoredOperadWitness::default()
                        },
                        detail: format!(
                            "composition accepted {} inners for arity {}",
                            inners.len(),
                            outer_profile.inputs.len()
                        ),
                    });
                }
            }
        }

        for middle_indices in tuples(operations.len(), outer_profile.inputs.len()) {
            let middle_operations = middle_indices
                .iter()
                .map(|index| operations[*index].clone())
                .collect::<Vec<_>>();
            let middle_profiles = middle_indices
                .iter()
                .map(|index| profiles[*index].clone())
                .collect::<Vec<_>>();
            let expected_domain = substitution_is_typed(outer_profile, &middle_profiles);
            let composite = O::compose(outer, &middle_operations);
            checked_assignments += 1;

            if composite.is_some() != expected_domain {
                violations.push(ColoredOperadViolation {
                    law: ColoredOperadLaw::CompositionDomain,
                    witness: ColoredOperadWitness {
                        outer: Some(outer_index),
                        middle: middle_indices.clone(),
                        ..ColoredOperadWitness::default()
                    },
                    detail: format!(
                        "composition defined={} but profile compatibility={expected_domain}",
                        composite.is_some()
                    ),
                });
            }

            let Some(composite) = composite.filter(|_| expected_domain) else {
                continue;
            };
            let expected_profile = substituted_profile(outer_profile, &middle_profiles);
            let actual_profile = O::profile(&composite);
            checked_assignments += 1;
            if actual_profile != expected_profile {
                violations.push(ColoredOperadViolation {
                    law: ColoredOperadLaw::CompositionProfile,
                    witness: ColoredOperadWitness {
                        outer: Some(outer_index),
                        middle: middle_indices.clone(),
                        ..ColoredOperadWitness::default()
                    },
                    detail: format!("composite profile {actual_profile:?} != {expected_profile:?}"),
                });
            }

            let inner_width = middle_profiles
                .iter()
                .map(|profile| profile.inputs.len())
                .sum();
            for inner_indices in tuples(operations.len(), inner_width) {
                let inner_profiles = inner_indices
                    .iter()
                    .map(|index| profiles[*index].clone())
                    .collect::<Vec<_>>();
                if !substitution_is_typed(&expected_profile, &inner_profiles) {
                    continue;
                }
                let inner_operations = inner_indices
                    .iter()
                    .map(|index| operations[*index].clone())
                    .collect::<Vec<_>>();
                let left = O::compose(&composite, &inner_operations);

                let mut offset = 0;
                let mut right_middle = Vec::with_capacity(middle_operations.len());
                let mut right_defined = true;
                for (middle, middle_profile) in middle_operations.iter().zip(&middle_profiles) {
                    let end = offset + middle_profile.inputs.len();
                    let Some(nested) = O::compose(middle, &inner_operations[offset..end]) else {
                        right_defined = false;
                        break;
                    };
                    right_middle.push(nested);
                    offset = end;
                }
                let right = right_defined
                    .then(|| O::compose(outer, &right_middle))
                    .flatten();
                checked_assignments += 1;
                if left != right {
                    violations.push(ColoredOperadViolation {
                        law: ColoredOperadLaw::Associativity,
                        witness: ColoredOperadWitness {
                            outer: Some(outer_index),
                            middle: middle_indices.clone(),
                            inner: inner_indices,
                            ..ColoredOperadWitness::default()
                        },
                        detail: format!("left-associated {left:?} != right-associated {right:?}"),
                    });
                }
            }
        }
    }

    OperadCheckReport {
        checked_assignments,
        violations,
    }
}

/// Check an existing one-color [`Operad`] through [`UncoloredOperad`].
#[must_use]
pub fn check_bounded_operad_laws<O>(operations: &[O::Op]) -> OperadCheckReport
where
    O: Operad,
{
    check_bounded_colored_operad_laws::<UncoloredOperad<O>>(&[SingleColor], operations)
}
