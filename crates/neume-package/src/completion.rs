//! Sort-aware completion metadata derived from package contracts.

use std::collections::BTreeSet;

use crate::{
    ComponentKind, ComponentParameter, PackageId, RegistrySnapshot, StableKey, TheoryDependency,
};

/// Context available at one source-completion position.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompletionQuery {
    /// Restrict suggestions to these selected packages. Empty means all
    /// installed packages.
    pub active_packages: BTreeSet<PackageId>,
    /// Sort inferred for the value immediately before the cursor.
    pub inferred_sort: Option<StableKey>,
    /// Capabilities proven available in the inferred musical context.
    pub available_capabilities: BTreeSet<StableKey>,
    /// Include sort-mismatched operations as explicitly labeled bridge
    /// requirements.
    pub include_requires_bridge: bool,
}

/// Why a completion can or cannot be applied at the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompletionApplicability {
    /// The operation is applicable with the inferred sort and capabilities.
    Applicable,
    /// The operation needs an explicit sort-changing bridge.
    RequiresBridge {
        /// Sort currently inferred at the cursor.
        from: StableKey,
        /// Input sort required by the operation.
        to: StableKey,
    },
}

/// One deterministic composer-facing completion record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionItem {
    /// Package that owns the operation.
    pub package: PackageId,
    /// Stable operation key.
    pub key: StableKey,
    /// Public component category.
    pub kind: ComponentKind,
    /// Optional input sort.
    pub input_sort: Option<StableKey>,
    /// Optional output sort.
    pub output_sort: Option<StableKey>,
    /// Named typed parameters.
    pub parameters: Vec<ComponentParameter>,
    /// Package-level theory requirements.
    pub theory_requirements: Vec<StableKey>,
    /// Operation-level capability requirements.
    pub capability_requirements: Vec<StableKey>,
    /// Applicability at the queried cursor.
    pub applicability: CompletionApplicability,
    /// Human-readable contract summary.
    pub summary: String,
    /// Package-authored explanation of the component's musical domain.
    pub applicability_explanation: String,
    /// Package-authored action for correcting an inapplicable invocation.
    pub remediation: String,
}

/// Build deterministic completion records from an immutable registry.
///
/// Components with missing capabilities are never suggested. A sort mismatch
/// is omitted unless [`CompletionQuery::include_requires_bridge`] is set, in
/// which case it is retained with [`CompletionApplicability::RequiresBridge`].
#[must_use]
pub fn completion_items(
    registry: &RegistrySnapshot,
    query: &CompletionQuery,
) -> Vec<CompletionItem> {
    let mut items = Vec::new();
    for contract in registry.packages() {
        if !query.active_packages.is_empty() && !query.active_packages.contains(&contract.id) {
            continue;
        }
        let theory_requirements = theory_keys(&contract.theory_dependencies);
        for component in contract.components() {
            if component
                .requires
                .iter()
                .any(|capability| !query.available_capabilities.contains(capability))
            {
                continue;
            }
            let applicability = match (&query.inferred_sort, &component.input_sort) {
                (Some(actual), Some(expected)) if actual != expected => {
                    if !query.include_requires_bridge {
                        continue;
                    }
                    CompletionApplicability::RequiresBridge {
                        from: actual.clone(),
                        to: expected.clone(),
                    }
                }
                _ => CompletionApplicability::Applicable,
            };
            items.push(CompletionItem {
                package: contract.id.clone(),
                key: component.key.clone(),
                kind: component.kind,
                input_sort: component.input_sort.clone(),
                output_sort: component.output_sort.clone(),
                parameters: component.parameters.clone(),
                theory_requirements: theory_requirements.clone(),
                capability_requirements: component.requires.clone(),
                applicability,
                summary: component.summary.clone(),
                applicability_explanation: component.applicability.clone(),
                remediation: component.remediation.clone(),
            });
        }
    }
    items.sort_by(|left, right| {
        (
            left.package.as_str(),
            left.kind,
            left.key.as_str(),
            &left.input_sort,
            &left.output_sort,
        )
            .cmp(&(
                right.package.as_str(),
                right.kind,
                right.key.as_str(),
                &right.input_sort,
                &right.output_sort,
            ))
    });
    items
}

fn theory_keys(dependencies: &[TheoryDependency]) -> Vec<StableKey> {
    dependencies
        .iter()
        .map(|dependency| dependency.theory.clone())
        .collect()
}
