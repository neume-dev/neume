//! Named bindings between solved parent slots and child-level variables.
//!
//! Bindings compile to ordinary [`ConstraintInstance`] values.  The
//! refinement engine therefore shares propagation and certification with the
//! flat solver instead of maintaining a second constraint implementation.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use crate::{ConstraintInstance, VarId};

/// Stable identifier for one interface-binding implementation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InterfaceBindingId(pub String);

impl InterfaceBindingId {
    /// Construct an identifier.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl From<&str> for InterfaceBindingId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for InterfaceBindingId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A named strategy for constraining one parent's elaborating children.
///
/// The trait is deliberately open.  Genre crates can register additional
/// implementations without changing `neume-solve`.
pub trait InterfaceBinding: Send + Sync {
    /// Stable registry identifier.
    fn id(&self) -> &InterfaceBindingId;

    /// Compile this binding for a solved parent value and ordered child
    /// variables.
    fn constraints(&self, parent_value: u16, children: &[VarId]) -> Vec<ConstraintInstance>;

    /// Child whose value represents this elaboration when it is folded to its
    /// parent. `None` means the binding's reduction is the retained parent
    /// value rather than one distinguished child.
    fn representative_child(&self, child_count: usize) -> Option<usize>;
}

/// Extensible registry of interface-binding implementations.
#[derive(Clone, Default)]
pub struct InterfaceBindingRegistry {
    bindings: BTreeMap<InterfaceBindingId, Arc<dyn InterfaceBinding>>,
}

impl fmt::Debug for InterfaceBindingRegistry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InterfaceBindingRegistry")
            .field("ids", &self.bindings.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl InterfaceBindingRegistry {
    /// Empty registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
        }
    }

    /// Registry containing `equal`, `first_child_equal`, and
    /// `neighbor_within(k)` for every MIDI-sized `k`.
    #[must_use]
    pub fn with_seed_bindings() -> Self {
        let mut registry = Self::new();
        registry.insert(EqualBinding::new());
        registry.insert(FirstChildEqualBinding::new());
        for semitones in 0..=127 {
            registry.insert(NeighborWithinBinding::new(semitones));
        }
        registry
    }

    /// Register or replace a binding with the same identifier.
    pub fn insert<B>(&mut self, binding: B) -> Option<Arc<dyn InterfaceBinding>>
    where
        B: InterfaceBinding + 'static,
    {
        self.bindings
            .insert(binding.id().clone(), Arc::new(binding))
    }

    /// Resolve a binding.
    #[must_use]
    pub fn get(&self, id: &InterfaceBindingId) -> Option<Arc<dyn InterfaceBinding>> {
        self.bindings.get(id).cloned()
    }

    /// Registered identifiers in deterministic order.
    pub fn ids(&self) -> impl Iterator<Item = &InterfaceBindingId> {
        self.bindings.keys()
    }
}

/// Every child equals the solved parent.
#[derive(Clone, Debug)]
pub struct EqualBinding {
    id: InterfaceBindingId,
}

impl EqualBinding {
    /// Construct the seed binding.
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: InterfaceBindingId::from("equal"),
        }
    }
}

impl Default for EqualBinding {
    fn default() -> Self {
        Self::new()
    }
}

impl InterfaceBinding for EqualBinding {
    fn id(&self) -> &InterfaceBindingId {
        &self.id
    }

    fn constraints(&self, parent_value: u16, children: &[VarId]) -> Vec<ConstraintInstance> {
        children
            .iter()
            .map(|child| unary(*child, [parent_value]))
            .collect()
    }

    fn representative_child(&self, child_count: usize) -> Option<usize> {
        (child_count > 0).then_some(0)
    }
}

/// Every child stays within a closed semitone radius of the parent.
#[derive(Clone, Debug)]
pub struct NeighborWithinBinding {
    id: InterfaceBindingId,
    semitones: u8,
}

impl NeighborWithinBinding {
    /// Construct `neighbor_within(k)`.
    #[must_use]
    pub fn new(semitones: u8) -> Self {
        Self {
            id: InterfaceBindingId::new(format!("neighbor_within({semitones})")),
            semitones,
        }
    }

    /// Radius in semitones.
    #[must_use]
    pub const fn semitones(&self) -> u8 {
        self.semitones
    }
}

impl InterfaceBinding for NeighborWithinBinding {
    fn id(&self) -> &InterfaceBindingId {
        &self.id
    }

    fn constraints(&self, parent_value: u16, children: &[VarId]) -> Vec<ConstraintInstance> {
        let radius = u16::from(self.semitones);
        let lower = parent_value.saturating_sub(radius);
        let upper = parent_value.saturating_add(radius).min(127);
        children
            .iter()
            .map(|child| unary(*child, lower..=upper))
            .collect()
    }

    fn representative_child(&self, _child_count: usize) -> Option<usize> {
        None
    }
}

/// Only the first child is tied exactly to the parent.
#[derive(Clone, Debug)]
pub struct FirstChildEqualBinding {
    id: InterfaceBindingId,
}

impl FirstChildEqualBinding {
    /// Construct the seed binding.
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: InterfaceBindingId::from("first_child_equal"),
        }
    }
}

impl Default for FirstChildEqualBinding {
    fn default() -> Self {
        Self::new()
    }
}

impl InterfaceBinding for FirstChildEqualBinding {
    fn id(&self) -> &InterfaceBindingId {
        &self.id
    }

    fn constraints(&self, parent_value: u16, children: &[VarId]) -> Vec<ConstraintInstance> {
        children
            .first()
            .map(|child| unary(*child, [parent_value]))
            .into_iter()
            .collect()
    }

    fn representative_child(&self, child_count: usize) -> Option<usize> {
        (child_count > 0).then_some(0)
    }
}

fn unary(variable: VarId, values: impl IntoIterator<Item = u16>) -> ConstraintInstance {
    ConstraintInstance::AllowedTable {
        vars: vec![variable],
        tuples: values.into_iter().map(|value| vec![value]).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed_values(constraint: &ConstraintInstance) -> Vec<u16> {
        let ConstraintInstance::AllowedTable { vars, tuples } = constraint else {
            panic!("seed bindings compile to unary tables");
        };
        assert_eq!(vars.len(), 1);
        tuples.iter().map(|tuple| tuple[0]).collect()
    }

    #[test]
    fn seed_registry_is_open_and_resolves_parameterized_neighbors() {
        let registry = InterfaceBindingRegistry::with_seed_bindings();
        assert!(registry.get(&InterfaceBindingId::from("equal")).is_some());
        assert!(
            registry
                .get(&InterfaceBindingId::from("first_child_equal"))
                .is_some()
        );
        assert!(
            registry
                .get(&InterfaceBindingId::from("neighbor_within(7)"))
                .is_some()
        );
    }

    #[test]
    fn equal_binds_every_child() {
        let constraints = EqualBinding::new().constraints(64, &[VarId(0), VarId(1)]);
        assert_eq!(constraints.len(), 2);
        assert_eq!(allowed_values(&constraints[0]), vec![64]);
        assert_eq!(allowed_values(&constraints[1]), vec![64]);
    }

    #[test]
    fn neighbor_domain_is_clamped_to_midi() {
        let low = NeighborWithinBinding::new(3).constraints(1, &[VarId(0)]);
        assert_eq!(allowed_values(&low[0]), vec![0, 1, 2, 3, 4]);
        let high = NeighborWithinBinding::new(3).constraints(126, &[VarId(0)]);
        assert_eq!(allowed_values(&high[0]), vec![123, 124, 125, 126, 127]);
    }

    #[test]
    fn first_child_binding_does_not_constrain_siblings() {
        let constraints = FirstChildEqualBinding::new().constraints(60, &[VarId(0), VarId(1)]);
        assert_eq!(constraints.len(), 1);
        assert_eq!(allowed_values(&constraints[0]), vec![60]);
    }
}
