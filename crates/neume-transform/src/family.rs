//! Stable names for genuinely carrier-generic transformation families.
//!
//! A family is not an implementation and does not imply that every musical
//! model supports it. Packages and carrier adapters opt in by registering an
//! evaluator with the exact source/target sort, effect class, context
//! requirements, and finite output bound. The stable family name lets the
//! DSL, package registry, scheduler, and inspectors share one dispatch key
//! without centralizing model-specific semantics.

use serde::{Deserialize, Serialize};

use crate::{
    TransformEvaluationError, TransformName, TransformPrimitiveDeclaration, TransformSignature,
};

/// Tradition-neutral transformation families shared across suitable carriers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenericTransformFamily {
    /// Translate values along a package-declared coordinate/action.
    Transpose,
    /// Reflect values around an explicit package-declared axis.
    Invert,
    /// Retain the part selected by a structural predicate or region.
    Restrict,
    /// Repeat under an explicit lawful iteration/temporal algebra.
    Repeat,
    /// Apply a typed pointwise mapping over a mapped carrier.
    Map,
    /// Combine independent values through the carrier's declared overlay.
    Overlay,
    /// Translate temporal support without changing non-temporal structure.
    TemporalShift,
    /// Replace an identity-addressed subtree while preserving its complement.
    HierarchicalSubstitution,
}

impl GenericTransformFamily {
    /// Canonical registry key.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Transpose => "neume.generic.transpose",
            Self::Invert => "neume.generic.invert",
            Self::Restrict => "neume.generic.restrict",
            Self::Repeat => "neume.generic.repeat",
            Self::Map => "neume.generic.map",
            Self::Overlay => "neume.generic.overlay",
            Self::TemporalShift => "neume.generic.temporal-shift",
            Self::HierarchicalSubstitution => "neume.generic.hierarchical-substitution",
        }
    }

    /// All families in stable declaration order.
    #[must_use]
    pub const fn all() -> [Self; 8] {
        [
            Self::Transpose,
            Self::Invert,
            Self::Restrict,
            Self::Repeat,
            Self::Map,
            Self::Overlay,
            Self::TemporalShift,
            Self::HierarchicalSubstitution,
        ]
    }
}

/// Build the exact primitive declaration for one opted-in generic family.
///
/// No effect class is inferred from the family name. For example, transpose
/// may be a total action in one model and a partial operation in a bounded
/// instrument model; discovery-oriented inversion may be relational.
pub fn generic_primitive_declaration(
    family: GenericTransformFamily,
    signature: TransformSignature,
    max_outputs: usize,
) -> Result<TransformPrimitiveDeclaration, TransformEvaluationError> {
    TransformPrimitiveDeclaration::new(
        TransformName::new(family.key()).expect("built-in generic family keys are valid"),
        signature,
        max_outputs,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_structure::{ModelContextRequirements, ModelRef, PackageRef, TheoryRef};

    fn sort() -> crate::TransformSort {
        let theory = TheoryRef::new("test.generic.theory", "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "test.generic.model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        crate::TransformSort::atom(crate::TransformSortRef::new(
            PackageRef::new("test.generic.package", "1").unwrap(),
            &model,
            crate::TransformSortName::new("value").unwrap(),
        ))
    }

    #[test]
    fn every_family_has_a_unique_valid_stable_key() {
        let keys =
            GenericTransformFamily::all().map(|family| TransformName::new(family.key()).unwrap());
        assert_eq!(
            keys.iter().collect::<std::collections::BTreeSet<_>>().len(),
            8
        );
    }

    #[test]
    fn family_does_not_launder_the_declared_evaluation_class() {
        let declaration = generic_primitive_declaration(
            GenericTransformFamily::Invert,
            crate::TransformSignature::new(sort(), sort(), crate::TransformClass::Relational),
            12,
        )
        .unwrap();
        assert_eq!(
            declaration
                .signature()
                .primitive_class()
                .expect("primitive profile"),
            crate::TransformClass::Relational
        );
        assert_eq!(declaration.max_outputs(), 12);
    }
}
