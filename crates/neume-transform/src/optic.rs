//! Executable structural optics and their law-checked registry.
//!
//! A focus registration in transform syntax is only a stable reference. This
//! module owns the executable witness resolved by that reference. An optic
//! decomposes a whole value into focus plus complement and rebuilds a whole
//! from those two parts. Replacement and update therefore reuse the exact
//! complement returned by decomposition.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::sync::Arc;

use neume_cat::registration::StableKey;

use crate::{
    FocusLaw, FocusLawCertificate, FocusName, FocusRegistration, TransformExpression,
    TransformSort, TransformTerm,
};

/// Structural declaration shared by a runtime optic and transform syntax.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FocusDeclaration {
    name: FocusName,
    certified_model: StableKey,
    focus_sort: TransformSort,
    complement_sort: TransformSort,
}

impl FocusDeclaration {
    /// Construct the stable type-level declaration for an optic.
    #[must_use]
    pub const fn new(
        name: FocusName,
        certified_model: StableKey,
        focus_sort: TransformSort,
        complement_sort: TransformSort,
    ) -> Self {
        Self {
            name,
            certified_model,
            focus_sort,
            complement_sort,
        }
    }

    /// Return the stable optic name.
    #[must_use]
    pub const fn name(&self) -> &FocusName {
        &self.name
    }

    /// Return the model registry key that owns the optic.
    #[must_use]
    pub const fn registry_model_key(&self) -> &StableKey {
        &self.certified_model
    }

    /// Return the focused value sort.
    #[must_use]
    pub const fn focus_sort(&self) -> &TransformSort {
        &self.focus_sort
    }

    /// Return the complement sort preserved by replacement.
    #[must_use]
    pub const fn complement_sort(&self) -> &TransformSort {
        &self.complement_sort
    }
}

/// Executable, monomorphic structural optic.
///
/// `decompose` exposes the focused value and its complement. `rebuild` is the
/// only way replacement constructs a whole, making complement flow explicit
/// rather than an undocumented convention.
pub trait StructuralOptic<Whole, Focus, Complement>: Send + Sync {
    /// Return the stable declaration resolved by transform terms.
    fn declaration(&self) -> &FocusDeclaration;

    /// Split a whole value into focus and complement.
    fn decompose(&self, whole: &Whole) -> Result<(Focus, Complement), String>;

    /// Rebuild a whole value from a replacement focus and preserved complement.
    fn rebuild(&self, focus: Focus, complement: Complement) -> Result<Whole, String>;
}

/// One bounded optic-law failure with a reproducible sample position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusLawViolation {
    /// Violated law.
    pub law: FocusLaw,
    /// Whole-value sample index.
    pub subject: usize,
    /// First replacement sample index, when applicable.
    pub replacement: Option<usize>,
    /// Second replacement sample index used by PutPut, when applicable.
    pub second_replacement: Option<usize>,
    /// Exact optic diagnostic or equality failure.
    pub message: String,
}

/// Registration, resolution, certification, or evaluation failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FocusRegistryError {
    /// A stable model/name pair was registered twice.
    #[error("focus `{name}` in model `{model}` is already registered")]
    Duplicate {
        /// Model registry key.
        model: String,
        /// Focus name.
        name: String,
    },
    /// Bounded certification requires both whole and replacement samples.
    #[error("focus certification requires at least one whole and one replacement sample")]
    EmptyEvidence,
    /// One of the four structural optic laws failed.
    #[error("focus certification failed {violation:?}")]
    LawViolation {
        /// Reproducible bounded witness.
        violation: FocusLawViolation,
    },
    /// No runtime optic has the requested stable identity.
    #[error("focus `{name}` in model `{model}` is not registered")]
    Unknown {
        /// Model registry key.
        model: String,
        /// Focus name.
        name: String,
    },
    /// Stored syntax metadata differs from the runtime-certified declaration.
    #[error("focus syntax does not match the runtime-certified registration")]
    RegistrationMismatch,
    /// The supplied term is not a focus expression.
    #[error("focus evaluation requires TransformExpression::Focus")]
    ExpectedFocusExpression,
    /// Runtime decomposition or reconstruction failed.
    #[error("focus optic failed: {0}")]
    Optic(String),
    /// Evaluation of the focused inner transform failed.
    #[error("focused inner transform failed: {0}")]
    Inner(String),
}

struct RegisteredOptic<Whole, Focus, Complement> {
    registration: FocusRegistration,
    optic: Arc<dyn StructuralOptic<Whole, Focus, Complement>>,
}

/// Runtime registry for one concrete whole/focus/complement type triple.
///
/// Rust generics enforce subject compatibility. Transform sorts and the exact
/// certified registration enforce the corresponding structural declaration.
pub struct FocusRegistry<Whole, Focus, Complement> {
    entries: BTreeMap<(StableKey, FocusName), RegisteredOptic<Whole, Focus, Complement>>,
}

impl<Whole, Focus, Complement> Default for FocusRegistry<Whole, Focus, Complement> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }
}

impl<Whole, Focus, Complement> FocusRegistry<Whole, Focus, Complement>
where
    Whole: Clone + PartialEq + Eq + Debug,
    Focus: Clone + PartialEq + Eq + Debug,
    Complement: Clone + PartialEq + Eq + Debug,
{
    /// Construct an empty typed focus registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Check the four optic laws over supplied samples and register the witness.
    ///
    /// This is exhaustive over the Cartesian products of the supplied slices;
    /// it is not presented as a proof outside that bounded carrier.
    pub fn certify_and_register(
        &mut self,
        optic: Arc<dyn StructuralOptic<Whole, Focus, Complement>>,
        subjects: &[Whole],
        replacements: &[Focus],
    ) -> Result<FocusRegistration, FocusRegistryError> {
        if subjects.is_empty() || replacements.is_empty() {
            return Err(FocusRegistryError::EmptyEvidence);
        }
        let declaration = optic.declaration();
        let key = (
            declaration.registry_model_key().clone(),
            declaration.name().clone(),
        );
        if self.entries.contains_key(&key) {
            return Err(FocusRegistryError::Duplicate {
                model: key.0.as_str().to_owned(),
                name: key.1.as_str().to_owned(),
            });
        }
        check_laws(optic.as_ref(), subjects, replacements)?;
        let assertions_per_subject = 1_u64
            + u64::try_from(replacements.len()).expect("slice length fits u64") * 2
            + u64::try_from(replacements.len())
                .expect("slice length fits u64")
                .pow(2);
        let certificate = FocusLawCertificate::from_counts(
            u64::try_from(subjects.len()).expect("slice length fits u64"),
            u64::try_from(replacements.len()).expect("slice length fits u64"),
            u64::try_from(subjects.len()).expect("slice length fits u64") * assertions_per_subject,
        )
        .expect("non-empty sample slices produce a valid evidence scope");
        let registration = FocusRegistration::from_certified_parts(
            declaration.name().clone(),
            declaration.registry_model_key().clone(),
            declaration.focus_sort().clone(),
            declaration.complement_sort().clone(),
            certificate,
        )
        .expect("non-empty bounded evidence constructs a valid certificate");
        self.entries.insert(
            key,
            RegisteredOptic {
                registration: registration.clone(),
                optic,
            },
        );
        Ok(registration)
    }

    /// Resolve an exact syntax registration to its executable optic.
    pub fn resolve(
        &self,
        registration: &FocusRegistration,
    ) -> Result<&dyn StructuralOptic<Whole, Focus, Complement>, FocusRegistryError> {
        let key = (
            registration.registry_model_key().clone(),
            registration.name().clone(),
        );
        let registered = self
            .entries
            .get(&key)
            .ok_or_else(|| FocusRegistryError::Unknown {
                model: key.0.as_str().to_owned(),
                name: key.1.as_str().to_owned(),
            })?;
        if registered.registration != *registration {
            return Err(FocusRegistryError::RegistrationMismatch);
        }
        Ok(registered.optic.as_ref())
    }

    /// Read the focused value from a whole through an exact registration.
    pub fn get(
        &self,
        registration: &FocusRegistration,
        subject: &Whole,
    ) -> Result<Focus, FocusRegistryError> {
        self.resolve(registration)?
            .decompose(subject)
            .map(|(focus, _)| focus)
            .map_err(FocusRegistryError::Optic)
    }

    /// Replace the focused value while carrying the decomposed complement
    /// through unchanged.
    pub fn replace(
        &self,
        registration: &FocusRegistration,
        subject: &Whole,
        replacement: Focus,
    ) -> Result<Whole, FocusRegistryError> {
        let optic = self.resolve(registration)?;
        let (_, complement) = optic
            .decompose(subject)
            .map_err(FocusRegistryError::Optic)?;
        optic
            .rebuild(replacement, complement)
            .map_err(FocusRegistryError::Optic)
    }

    /// Update the focused value while carrying the decomposed complement
    /// through unchanged.
    pub fn update(
        &self,
        registration: &FocusRegistration,
        subject: &Whole,
        update: impl FnOnce(&Focus) -> Result<Focus, String>,
    ) -> Result<Whole, FocusRegistryError> {
        let optic = self.resolve(registration)?;
        let (focused, complement) = optic
            .decompose(subject)
            .map_err(FocusRegistryError::Optic)?;
        let replacement = update(&focused).map_err(FocusRegistryError::Inner)?;
        optic
            .rebuild(replacement, complement)
            .map_err(FocusRegistryError::Optic)
    }

    /// Evaluate a [`TransformExpression::Focus`] by resolving its optic,
    /// decomposing the subject, evaluating the inner term, and rebuilding
    /// with the original complement.
    pub fn evaluate_focus(
        &self,
        term: &TransformTerm,
        subject: &Whole,
        evaluate_inner: impl FnOnce(&TransformTerm, &Focus) -> Result<Focus, String>,
    ) -> Result<Whole, FocusRegistryError> {
        let TransformExpression::Focus { focus, term: inner } = term.expression() else {
            return Err(FocusRegistryError::ExpectedFocusExpression);
        };
        self.update(focus, subject, |focused| evaluate_inner(inner, focused))
    }
}

fn check_laws<Whole, Focus, Complement>(
    optic: &dyn StructuralOptic<Whole, Focus, Complement>,
    subjects: &[Whole],
    replacements: &[Focus],
) -> Result<(), FocusRegistryError>
where
    Whole: Clone + PartialEq + Eq + Debug,
    Focus: Clone + PartialEq + Eq + Debug,
    Complement: Clone + PartialEq + Eq + Debug,
{
    for (subject_index, subject) in subjects.iter().enumerate() {
        let (current, complement) = optic
            .decompose(subject)
            .map_err(|message| violation(FocusLaw::GetPut, subject_index, None, None, message))?;
        let restored = optic
            .rebuild(current, complement.clone())
            .map_err(|message| violation(FocusLaw::GetPut, subject_index, None, None, message))?;
        if restored != *subject {
            return Err(violation(
                FocusLaw::GetPut,
                subject_index,
                None,
                None,
                format!("replacing the observed focus changed {subject:?} to {restored:?}"),
            ));
        }
        for (replacement_index, replacement) in replacements.iter().enumerate() {
            let replaced = optic
                .rebuild(replacement.clone(), complement.clone())
                .map_err(|message| {
                    violation(
                        FocusLaw::PutGet,
                        subject_index,
                        Some(replacement_index),
                        None,
                        message,
                    )
                })?;
            let (observed, replaced_complement) =
                optic.decompose(&replaced).map_err(|message| {
                    violation(
                        FocusLaw::PutGet,
                        subject_index,
                        Some(replacement_index),
                        None,
                        message,
                    )
                })?;
            if observed != *replacement {
                return Err(violation(
                    FocusLaw::PutGet,
                    subject_index,
                    Some(replacement_index),
                    None,
                    format!("observed {observed:?} after writing {replacement:?}"),
                ));
            }
            if replaced_complement != complement {
                return Err(violation(
                    FocusLaw::ComplementPreservation,
                    subject_index,
                    Some(replacement_index),
                    None,
                    format!("complement changed from {complement:?} to {replaced_complement:?}"),
                ));
            }
            for (second_index, second) in replacements.iter().enumerate() {
                let (_, after_first_complement) =
                    optic.decompose(&replaced).map_err(|message| {
                        violation(
                            FocusLaw::PutPut,
                            subject_index,
                            Some(replacement_index),
                            Some(second_index),
                            message,
                        )
                    })?;
                let twice = optic
                    .rebuild(second.clone(), after_first_complement)
                    .map_err(|message| {
                        violation(
                            FocusLaw::PutPut,
                            subject_index,
                            Some(replacement_index),
                            Some(second_index),
                            message,
                        )
                    })?;
                let once =
                    optic
                        .rebuild(second.clone(), complement.clone())
                        .map_err(|message| {
                            violation(
                                FocusLaw::PutPut,
                                subject_index,
                                Some(replacement_index),
                                Some(second_index),
                                message,
                            )
                        })?;
                if twice != once {
                    return Err(violation(
                        FocusLaw::PutPut,
                        subject_index,
                        Some(replacement_index),
                        Some(second_index),
                        format!("two writes produced {twice:?}; final write produced {once:?}"),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn violation(
    law: FocusLaw,
    subject: usize,
    replacement: Option<usize>,
    second_replacement: Option<usize>,
    message: String,
) -> FocusRegistryError {
    FocusRegistryError::LawViolation {
        violation: FocusLawViolation {
            law,
            subject,
            replacement,
            second_replacement,
            message,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TransformClass, TransformSignature};

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Pair {
        focus: u8,
        complement: u8,
    }

    struct PairOptic {
        declaration: FocusDeclaration,
    }

    impl StructuralOptic<Pair, u8, u8> for PairOptic {
        fn declaration(&self) -> &FocusDeclaration {
            &self.declaration
        }

        fn decompose(&self, whole: &Pair) -> Result<(u8, u8), String> {
            Ok((whole.focus, whole.complement))
        }

        fn rebuild(&self, focus: u8, complement: u8) -> Result<Pair, String> {
            Ok(Pair { focus, complement })
        }
    }

    struct ComplementDestroyingOptic {
        declaration: FocusDeclaration,
    }

    impl StructuralOptic<Pair, u8, u8> for ComplementDestroyingOptic {
        fn declaration(&self) -> &FocusDeclaration {
            &self.declaration
        }

        fn decompose(&self, whole: &Pair) -> Result<(u8, u8), String> {
            Ok((whole.focus, whole.complement))
        }

        fn rebuild(&self, focus: u8, complement: u8) -> Result<Pair, String> {
            Ok(Pair {
                focus,
                complement: if focus == 0 {
                    complement
                } else {
                    complement.wrapping_add(1)
                },
            })
        }
    }

    struct GetPutDestroyingOptic {
        declaration: FocusDeclaration,
    }

    impl StructuralOptic<Pair, u8, u8> for GetPutDestroyingOptic {
        fn declaration(&self) -> &FocusDeclaration {
            &self.declaration
        }

        fn decompose(&self, whole: &Pair) -> Result<(u8, u8), String> {
            Ok((whole.focus, whole.complement))
        }

        fn rebuild(&self, focus: u8, complement: u8) -> Result<Pair, String> {
            Ok(Pair {
                focus,
                complement: complement.wrapping_add(1),
            })
        }
    }

    struct PutGetDestroyingOptic {
        declaration: FocusDeclaration,
    }

    impl StructuralOptic<Pair, u8, u8> for PutGetDestroyingOptic {
        fn declaration(&self) -> &FocusDeclaration {
            &self.declaration
        }

        fn decompose(&self, whole: &Pair) -> Result<(u8, u8), String> {
            Ok((whole.focus, whole.complement))
        }

        fn rebuild(&self, focus: u8, complement: u8) -> Result<Pair, String> {
            Ok(Pair {
                focus: focus.min(1),
                complement,
            })
        }
    }

    fn declaration() -> FocusDeclaration {
        FocusDeclaration::new(
            FocusName::new("pair.first").unwrap(),
            StableKey::new("test.pair-optic").unwrap(),
            TransformSort::Tensor(vec![]),
            TransformSort::Tensor(vec![TransformSort::Tensor(vec![])]),
        )
    }

    #[test]
    fn registered_focus_evaluates_inner_term_and_preserves_complement() {
        let mut registry = FocusRegistry::new();
        let registration = registry
            .certify_and_register(
                Arc::new(PairOptic {
                    declaration: declaration(),
                }),
                &[
                    Pair {
                        focus: 0,
                        complement: 9,
                    },
                    Pair {
                        focus: 1,
                        complement: 7,
                    },
                ],
                &[0, 1, 2],
            )
            .unwrap();
        let inner = TransformTerm::identity(registration.focus_sort().clone());
        let outer_sort = TransformSort::focused(&registration);
        let focused = TransformTerm::focus(
            TransformSignature::new(
                outer_sort.clone(),
                outer_sort,
                TransformClass::TotalDeterministicPure,
            ),
            registration.clone(),
            inner,
        )
        .unwrap();
        let result = registry
            .evaluate_focus(
                &focused,
                &Pair {
                    focus: 3,
                    complement: 42,
                },
                |_term, focus| Ok(focus + 1),
            )
            .unwrap();
        assert_eq!(
            result,
            Pair {
                focus: 4,
                complement: 42
            }
        );
        assert_eq!(registration.certificate().checked_subjects(), 2);
        assert_eq!(registry.get(&registration, &result).unwrap(), 4);
        assert_eq!(
            registry
                .replace(&registration, &result, 8)
                .expect("registered replacement succeeds"),
            Pair {
                focus: 8,
                complement: 42
            }
        );
        assert_ne!(
            registration.identity(),
            FocusRegistration::from_certified_parts(
                registration.name().clone(),
                registration.registry_model_key().clone(),
                registration.focus_sort().clone(),
                TransformSort::Tensor(vec![]),
                registration.certificate(),
            )
            .unwrap()
            .identity()
        );
    }

    #[test]
    fn resolver_rejects_stale_certificate_metadata() {
        let mut registry = FocusRegistry::new();
        let registration = registry
            .certify_and_register(
                Arc::new(PairOptic {
                    declaration: declaration(),
                }),
                &[Pair {
                    focus: 0,
                    complement: 1,
                }],
                &[0, 1],
            )
            .unwrap();
        let stale = FocusRegistration::from_certified_parts(
            registration.name().clone(),
            registration.registry_model_key().clone(),
            registration.focus_sort().clone(),
            registration.complement().clone(),
            FocusLawCertificate::from_counts(9, 9, 9).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            registry.resolve(&stale),
            Err(FocusRegistryError::RegistrationMismatch)
        ));
    }

    #[test]
    fn complement_destruction_has_a_deliberate_named_witness() {
        let mut registry = FocusRegistry::new();
        let error = registry
            .certify_and_register(
                Arc::new(ComplementDestroyingOptic {
                    declaration: declaration(),
                }),
                &[Pair {
                    focus: 0,
                    complement: 10,
                }],
                &[1],
            )
            .unwrap_err();
        assert!(matches!(
            error,
            FocusRegistryError::LawViolation {
                violation: FocusLawViolation {
                    law: FocusLaw::ComplementPreservation,
                    ..
                }
            }
        ));
    }

    #[test]
    fn get_put_failure_reports_the_exact_sample() {
        let mut registry = FocusRegistry::new();
        let error = registry
            .certify_and_register(
                Arc::new(GetPutDestroyingOptic {
                    declaration: declaration(),
                }),
                &[Pair {
                    focus: 1,
                    complement: 10,
                }],
                &[0],
            )
            .unwrap_err();
        assert!(matches!(
            error,
            FocusRegistryError::LawViolation {
                violation: FocusLawViolation {
                    law: FocusLaw::GetPut,
                    subject: 0,
                    replacement: None,
                    ..
                }
            }
        ));
    }

    #[test]
    fn put_get_failure_reports_the_exact_replacement() {
        let mut registry = FocusRegistry::new();
        let error = registry
            .certify_and_register(
                Arc::new(PutGetDestroyingOptic {
                    declaration: declaration(),
                }),
                &[Pair {
                    focus: 0,
                    complement: 10,
                }],
                &[2],
            )
            .unwrap_err();
        assert!(matches!(
            error,
            FocusRegistryError::LawViolation {
                violation: FocusLawViolation {
                    law: FocusLaw::PutGet,
                    subject: 0,
                    replacement: Some(0),
                    ..
                }
            }
        ));
    }

    #[test]
    fn evaluation_errors_are_strictly_separated() {
        let registry = FocusRegistry::<Pair, u8, u8>::new();
        let registration = FocusRegistration::from_certified_parts(
            declaration().name().clone(),
            declaration().registry_model_key().clone(),
            declaration().focus_sort().clone(),
            declaration().complement_sort().clone(),
            FocusLawCertificate::from_counts(1, 1, 4).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            registry.get(
                &registration,
                &Pair {
                    focus: 0,
                    complement: 0
                }
            ),
            Err(FocusRegistryError::Unknown { .. })
        ));
        let identity = TransformTerm::identity(registration.focus_sort().clone());
        assert_eq!(
            registry
                .evaluate_focus(
                    &identity,
                    &Pair {
                        focus: 0,
                        complement: 0
                    },
                    |_term, focus| Ok(*focus),
                )
                .unwrap_err(),
            FocusRegistryError::ExpectedFocusExpression
        );
    }
}
