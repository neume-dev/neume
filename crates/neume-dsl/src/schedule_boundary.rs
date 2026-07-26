//! Control-side boundary between typed structure and ordinary scheduling.
//!
//! The scheduler deliberately knows nothing about chord names, transformational
//! systems, tradition packages, voicing rules, or instruments. A caller first
//! elaborates the source against a frozen package registry, then an injected
//! [`StructuralRealizationBoundary`] realizes that typed core and returns
//! validated [`MaterializationPlan`] values. Only their generic MIDI patterns
//! enter the ordinary pattern evaluator. The immutable plans remain attached to
//! the resulting schedule so playback, export, rendering, and highlighting can
//! share the same provenance-complete decision.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use neume_core::MidiEvent;
use neume_realize::MaterializationPlan;

use crate::ast::{Program, Stmt};
use crate::elaborate::{DslType, ExpandedProgram};
use crate::schedule::ScheduleError;

/// One named, validated structural materialization returned by a realizer.
///
/// A sequence, rather than a map, is intentional: the scheduling boundary can
/// diagnose duplicate binding names instead of silently overwriting one plan.
#[derive(Clone, Debug)]
pub struct NamedMaterialization {
    binding: String,
    plan: MaterializationPlan<MidiEvent>,
}

impl NamedMaterialization {
    /// Pair a source binding with its validated immutable plan.
    #[must_use]
    pub fn new(binding: impl Into<String>, plan: MaterializationPlan<MidiEvent>) -> Self {
        Self {
            binding: binding.into(),
            plan,
        }
    }

    /// Return the source binding this plan realizes.
    #[must_use]
    pub fn binding(&self) -> &str {
        &self.binding
    }

    /// Return the validated plan.
    #[must_use]
    pub const fn plan(&self) -> &MaterializationPlan<MidiEvent> {
        &self.plan
    }
}

/// Injected, package-independent realization stage for typed DSL structure.
///
/// Implementations may use any registered theory, transform, candidate,
/// constraint, policy, realizer, and materializer. They receive the entire
/// elaborated program so global realization is possible; the central scheduler
/// never switches on package or operation names.
pub trait StructuralRealizationBoundary {
    /// Realize and materialize the definitions needed by scheduling.
    ///
    /// # Errors
    ///
    /// Return a domain-aware diagnostic when realization or materialization
    /// fails. The scheduler preserves it in [`ScheduleError`].
    fn realize(&self, program: &ExpandedProgram) -> Result<Vec<NamedMaterialization>, Box<str>>;
}

impl<F> StructuralRealizationBoundary for F
where
    F: Fn(&ExpandedProgram) -> Result<Vec<NamedMaterialization>, Box<str>>,
{
    fn realize(&self, program: &ExpandedProgram) -> Result<Vec<NamedMaterialization>, Box<str>> {
        self(program)
    }
}

/// One immutable validated plan retained by a materialized schedule.
#[derive(Clone, Debug)]
pub struct ScheduledMaterialization {
    plan: Arc<MaterializationPlan<MidiEvent>>,
}

impl ScheduledMaterialization {
    fn new(plan: MaterializationPlan<MidiEvent>) -> Self {
        Self {
            plan: Arc::new(plan),
        }
    }

    /// Return the shared plan used for scheduling and downstream consumers.
    #[must_use]
    pub fn plan(&self) -> &MaterializationPlan<MidiEvent> {
        self.plan.as_ref()
    }

    /// Clone the shared plan handle without duplicating its event/provenance data.
    #[must_use]
    pub fn shared_plan(&self) -> Arc<MaterializationPlan<MidiEvent>> {
        Arc::clone(&self.plan)
    }
}

impl PartialEq for ScheduledMaterialization {
    fn eq(&self, other: &Self) -> bool {
        self.plan.id() == other.plan.id()
    }
}

impl Eq for ScheduledMaterialization {}

/// Validated materializations ready for the ordinary pattern scheduler.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PreparedMaterializations {
    bindings: BTreeMap<String, ScheduledMaterialization>,
}

impl PreparedMaterializations {
    pub(crate) fn empty() -> Self {
        Self::default()
    }

    pub(crate) fn prepare(
        source: &Program,
        expanded: &ExpandedProgram,
        materializations: Vec<NamedMaterialization>,
    ) -> Result<Self, ScheduleError> {
        let definitions = expanded
            .definitions
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<BTreeSet<_>>();
        let mut required = source
            .statements
            .iter()
            .filter_map(|statement| match statement {
                Stmt::HarmonyDecl { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        required.extend(
            expanded
                .definitions
                .iter()
                .filter_map(|(name, expression)| {
                    matches!(expression.ty, DslType::RealizationRequest { .. })
                        .then_some(name.as_str())
                }),
        );

        let mut bindings = BTreeMap::new();
        for materialization in materializations {
            let binding = materialization.binding;
            if !definitions.contains(binding.as_str()) {
                return Err(ScheduleError::UnknownMaterializedBinding { binding });
            }
            if bindings
                .insert(
                    binding.clone(),
                    ScheduledMaterialization::new(materialization.plan),
                )
                .is_some()
            {
                return Err(ScheduleError::DuplicateMaterializedBinding { binding });
            }
        }
        if let Some(binding) = required
            .into_iter()
            .find(|binding| !bindings.contains_key(*binding))
        {
            return Err(ScheduleError::MissingMaterialization {
                binding: binding.to_owned(),
            });
        }
        Ok(Self { bindings })
    }

    pub(crate) fn bindings(&self) -> &BTreeMap<String, ScheduledMaterialization> {
        &self.bindings
    }
}
