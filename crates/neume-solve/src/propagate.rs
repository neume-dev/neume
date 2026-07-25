//! Arc-consistent propagators and the fixpoint queue.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Mutex;

use neume_cat::instances::n_edo::PitchClassN;
use neume_constraint::RuleSet;
use neume_core::{HarmonicContext, MidiEvent, Pattern, Ticks};

use crate::csp::Assignment;
use crate::domain::{Dom, DomStore, VarId};
use crate::schema::{ConstraintSchema, PropagatorKind};
use crate::template::SlotValue;

/// Result of one pruning pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropOutcome {
    /// No domain changed.
    Fixpoint,
    /// At least one value was removed.
    Changed,
}

/// A domain became empty.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[error("constraint `{constraint}` emptied domain {var}")]
pub struct Inconsistent {
    /// Stable constraint identifier.
    pub constraint: String,
    /// Empty variable.
    pub var: VarId,
}

/// Executable finite-domain relation.
pub trait Propagator: Send + Sync {
    /// Variables observed by this relation.
    fn scope(&self) -> &[VarId];

    /// Remove unsupported values.
    ///
    /// # Errors
    ///
    /// Returns [`Inconsistent`] as soon as a scoped domain becomes empty.
    fn prune(&self, store: &mut DomStore) -> Result<PropOutcome, Inconsistent>;

    /// Algebraic schema carried by this propagator.
    fn schema(&self) -> &ConstraintSchema;

    /// Test a complete assignment without propagation.
    fn is_satisfied(&self, assignment: &Assignment) -> bool;

    /// Ground values in schema argument order.
    fn ground_values(&self, assignment: &Assignment) -> Vec<u16> {
        self.scope()
            .iter()
            .filter_map(|var| assignment.get(var).copied())
            .collect()
    }
}

/// Drive every propagator to a shared fixpoint.
///
/// A changed propagator requeues every relation with an intersecting scope.
/// This is the usual AC-3 worklist discipline; table constraints keep watched
/// supports internally so rechecks normally avoid rescanning their full table.
pub fn propagate_fixpoint(
    propagators: &[Box<dyn Propagator>],
    store: &mut DomStore,
) -> Result<PropOutcome, Inconsistent> {
    let mut queue = (0..propagators.len()).collect::<VecDeque<_>>();
    let mut queued = vec![true; propagators.len()];
    let mut any_changed = false;
    while let Some(index) = queue.pop_front() {
        queued[index] = false;
        if propagators[index].prune(store)? == PropOutcome::Changed {
            any_changed = true;
            for other in 0..propagators.len() {
                if other != index
                    && !queued[other]
                    && intersects(propagators[index].scope(), propagators[other].scope())
                {
                    queue.push_back(other);
                    queued[other] = true;
                }
            }
        }
    }
    Ok(if any_changed {
        PropOutcome::Changed
    } else {
        PropOutcome::Fixpoint
    })
}

fn intersects(left: &[VarId], right: &[VarId]) -> bool {
    left.iter().any(|var| right.contains(var))
}

fn schema(id: impl Into<String>, kind: PropagatorKind, arity: usize) -> ConstraintSchema {
    ConstraintSchema::predicate(id, kind, arity)
        .expect("built-in constraint schemas are well typed")
}

fn ensure_nonempty(
    store: &DomStore,
    scope: &[VarId],
    constraint: &str,
) -> Result<(), Inconsistent> {
    if let Some(var) = scope.iter().find(|var| store.domain(**var).is_empty()) {
        Err(Inconsistent {
            constraint: constraint.to_owned(),
            var: *var,
        })
    } else {
        Ok(())
    }
}

/// Unary membership constraint seeded from a harmonic context.
pub struct InDomainAtTick {
    scope: [VarId; 1],
    allowed: Dom,
    schema: ConstraintSchema,
}

impl InDomainAtTick {
    /// Build the admissible MIDI domain at `tick`.
    #[must_use]
    pub fn new(
        var: VarId,
        tick: Ticks,
        octave_low: i32,
        octave_high: i32,
        harmonic: &dyn HarmonicContext,
    ) -> Self {
        let pitch_classes = harmonic.pitch_classes_at(tick);
        let allowed = Dom::from_values(
            harmonic
                .realize(tick, octave_low, octave_high)
                .into_iter()
                .filter(|pitch| pitch_classes.contains(&(pitch % 12)))
                .map(u16::from),
        );
        Self {
            scope: [var],
            allowed,
            schema: schema(
                format!("in_domain_at_tick.{}", var.0),
                PropagatorKind::InDomainAtTick,
                1,
            ),
        }
    }
}

impl Propagator for InDomainAtTick {
    fn scope(&self) -> &[VarId] {
        &self.scope
    }

    fn prune(&self, store: &mut DomStore) -> Result<PropOutcome, Inconsistent> {
        let changed = store.intersect(self.scope[0], &self.allowed);
        ensure_nonempty(store, &self.scope, &self.schema.id.0)?;
        Ok(if changed {
            PropOutcome::Changed
        } else {
            PropOutcome::Fixpoint
        })
    }

    fn schema(&self) -> &ConstraintSchema {
        &self.schema
    }

    fn is_satisfied(&self, assignment: &Assignment) -> bool {
        assignment
            .get(&self.scope[0])
            .is_some_and(|value| self.allowed.contains(*value))
    }
}

/// Régin-lite generalized arc consistency for pairwise distinct values.
///
/// Candidate support is decided by testing whether fixing that edge admits a
/// complete value-graph matching. This is slower than the full Régin SCC
/// algorithm but enforces the same support condition on the crate's bounded
/// 256-value carriers.
pub struct AllDifferent {
    scope: Vec<VarId>,
    modulus: Option<u16>,
    schema: ConstraintSchema,
}

impl AllDifferent {
    /// Distinct concrete values.
    #[must_use]
    pub fn new(scope: Vec<VarId>) -> Self {
        Self {
            schema: schema(
                format!("all_different.{}", scope.len()),
                PropagatorKind::AllDifferent,
                scope.len(),
            ),
            scope,
            modulus: None,
        }
    }

    /// Distinct values after reduction into `PitchClassN<12>`.
    #[must_use]
    pub fn pitch_classes_12(scope: Vec<VarId>) -> Self {
        let mut relation = Self::new(scope);
        relation.modulus = Some(12);
        relation
    }

    fn canonical(&self, value: u16) -> u16 {
        match self.modulus {
            Some(12) => PitchClassN::<12>::new(u32::from(value)).value() as u16,
            Some(modulus) => value % modulus,
            None => value,
        }
    }

    fn supported(&self, store: &DomStore, forced: (usize, u16)) -> bool {
        let mut used = BTreeSet::new();
        used.insert(self.canonical(forced.1));
        self.match_rest(store, 0, forced.0, &mut used)
    }

    fn match_rest(
        &self,
        store: &DomStore,
        index: usize,
        forced_index: usize,
        used: &mut BTreeSet<u16>,
    ) -> bool {
        if index == self.scope.len() {
            return true;
        }
        if index == forced_index {
            return self.match_rest(store, index + 1, forced_index, used);
        }
        for value in store.domain(self.scope[index]).iter() {
            let value = self.canonical(value);
            if used.insert(value) {
                if self.match_rest(store, index + 1, forced_index, used) {
                    return true;
                }
                used.remove(&value);
            }
        }
        false
    }
}

impl Propagator for AllDifferent {
    fn scope(&self) -> &[VarId] {
        &self.scope
    }

    fn prune(&self, store: &mut DomStore) -> Result<PropOutcome, Inconsistent> {
        let mut remove = Vec::new();
        for (index, var) in self.scope.iter().copied().enumerate() {
            for value in store.domain(var).iter() {
                if !self.supported(store, (index, value)) {
                    remove.push((var, value));
                }
            }
        }
        for (var, value) in &remove {
            store.remove(*var, *value);
        }
        ensure_nonempty(store, &self.scope, &self.schema.id.0)?;
        Ok(if remove.is_empty() {
            PropOutcome::Fixpoint
        } else {
            PropOutcome::Changed
        })
    }

    fn schema(&self) -> &ConstraintSchema {
        &self.schema
    }

    fn is_satisfied(&self, assignment: &Assignment) -> bool {
        let values = self
            .scope
            .iter()
            .map(|var| assignment.get(var).copied().map(|v| self.canonical(v)))
            .collect::<Option<BTreeSet<_>>>();
        values.is_some_and(|values| values.len() == self.scope.len())
    }
}

/// Bounds-consistent pairwise interval relation.
pub struct LinearInterval {
    scope: [VarId; 2],
    min: i16,
    max: i16,
    absolute: bool,
    schema: ConstraintSchema,
}

impl LinearInterval {
    /// Constrain signed `right - left` to the inclusive range.
    #[must_use]
    pub fn signed(left: VarId, right: VarId, min: i16, max: i16) -> Self {
        Self::new(left, right, min, max, false)
    }

    /// Constrain `abs(right - left)` to the inclusive range.
    #[must_use]
    pub fn absolute(left: VarId, right: VarId, min: u16, max: u16) -> Self {
        Self::new(left, right, min as i16, max as i16, true)
    }

    fn new(left: VarId, right: VarId, min: i16, max: i16, absolute: bool) -> Self {
        Self {
            scope: [left, right],
            min,
            max,
            absolute,
            schema: schema("linear_interval.2", PropagatorKind::LinearInterval, 2),
        }
    }

    fn accepts(&self, left: u16, right: u16) -> bool {
        let mut interval = right as i16 - left as i16;
        if self.absolute {
            interval = interval.abs();
        }
        (self.min..=self.max).contains(&interval)
    }
}

impl Propagator for LinearInterval {
    fn scope(&self) -> &[VarId] {
        &self.scope
    }

    fn prune(&self, store: &mut DomStore) -> Result<PropOutcome, Inconsistent> {
        let mark = store.mark();
        loop {
            let left_values = store.domain(self.scope[0]).iter().collect::<Vec<_>>();
            let right_values = store.domain(self.scope[1]).iter().collect::<Vec<_>>();
            let mut round_changed = false;
            for left in left_values.iter().copied() {
                if !right_values
                    .iter()
                    .copied()
                    .any(|right| self.accepts(left, right))
                {
                    round_changed |= store.remove(self.scope[0], left);
                }
            }
            let left_values = store.domain(self.scope[0]).iter().collect::<Vec<_>>();
            for right in right_values {
                if !left_values
                    .iter()
                    .copied()
                    .any(|left| self.accepts(left, right))
                {
                    round_changed |= store.remove(self.scope[1], right);
                }
            }
            ensure_nonempty(store, &self.scope, &self.schema.id.0)?;
            if !round_changed {
                break;
            }
        }
        Ok(if store.removals_since(mark) > 0 {
            PropOutcome::Changed
        } else {
            PropOutcome::Fixpoint
        })
    }

    fn schema(&self) -> &ConstraintSchema {
        &self.schema
    }

    fn is_satisfied(&self, assignment: &Assignment) -> bool {
        assignment
            .get(&self.scope[0])
            .zip(assignment.get(&self.scope[1]))
            .is_some_and(|(left, right)| self.accepts(*left, *right))
    }
}

/// Degree-index to concrete-pitch table constraint.
pub struct Element {
    scope: [VarId; 2],
    table: Vec<u16>,
    schema: ConstraintSchema,
}

impl Element {
    /// `pitch == table[degree]`.
    #[must_use]
    pub fn new(degree: VarId, pitch: VarId, table: Vec<u16>) -> Self {
        Self {
            scope: [degree, pitch],
            table,
            schema: schema("element.2", PropagatorKind::Element, 2),
        }
    }

    fn accepts(&self, degree: u16, pitch: u16) -> bool {
        self.table.get(usize::from(degree)).copied() == Some(pitch)
    }
}

impl Propagator for Element {
    fn scope(&self) -> &[VarId] {
        &self.scope
    }

    fn prune(&self, store: &mut DomStore) -> Result<PropOutcome, Inconsistent> {
        let mark = store.mark();
        loop {
            let degrees = store.domain(self.scope[0]).iter().collect::<Vec<_>>();
            let pitches = store.domain(self.scope[1]).iter().collect::<Vec<_>>();
            let mut changed = false;
            for degree in degrees.iter().copied() {
                if !pitches
                    .iter()
                    .copied()
                    .any(|pitch| self.accepts(degree, pitch))
                {
                    changed |= store.remove(self.scope[0], degree);
                }
            }
            let degrees = store.domain(self.scope[0]).iter().collect::<Vec<_>>();
            for pitch in pitches {
                if !degrees
                    .iter()
                    .copied()
                    .any(|degree| self.accepts(degree, pitch))
                {
                    changed |= store.remove(self.scope[1], pitch);
                }
            }
            ensure_nonempty(store, &self.scope, &self.schema.id.0)?;
            if !changed {
                break;
            }
        }
        Ok(if store.removals_since(mark) > 0 {
            PropOutcome::Changed
        } else {
            PropOutcome::Fixpoint
        })
    }

    fn schema(&self) -> &ConstraintSchema {
        &self.schema
    }

    fn is_satisfied(&self, assignment: &Assignment) -> bool {
        assignment
            .get(&self.scope[0])
            .zip(assignment.get(&self.scope[1]))
            .is_some_and(|(degree, pitch)| self.accepts(*degree, *pitch))
    }
}

/// One note used to compile a complete checker rule set into an extensional
/// relation. Pitch may be fixed or variable; the other event fields are
/// concrete because GEN-10 rules currently inspect scheduled notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableCell {
    /// Voice name understood by `neume_constraint::Rule`.
    pub voice: String,
    /// Onset.
    pub tick: Ticks,
    /// Fixed or variable pitch.
    pub pitch: SlotValue,
    /// Concrete duration.
    pub duration: Ticks,
    /// Concrete velocity.
    pub velocity: u8,
    /// MIDI channel.
    pub channel: u8,
}

/// Table compilation failure.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum TableCompileError {
    /// A table cell references an unknown variable.
    #[error("table cell references unknown variable {0}")]
    UnknownVariable(VarId),
    /// Candidate product exceeds the explicit compilation cap.
    #[error("table candidate product {product} exceeds cap {cap}")]
    TooLarge {
        /// Candidate tuple count.
        product: usize,
        /// Configured cap.
        cap: usize,
    },
}

/// Watched n-ary extensional relation compiled from a `RuleSet`.
pub struct TableWindow {
    scope: Vec<VarId>,
    allowed: Vec<Vec<u16>>,
    watches: Mutex<BTreeMap<(usize, u16), usize>>,
    schema: ConstraintSchema,
}

impl TableWindow {
    /// Maximum candidate tuples compiled by the in-memory oracle.
    pub const DEFAULT_COMPILE_CAP: usize = 1_000_000;

    /// Compile a checker `RuleSet` into allowed tuples.
    ///
    /// Every complete tuple is realized into concrete per-voice patterns and
    /// evaluated by `RuleSet::check`; therefore checking and propagation share
    /// exactly one rule vocabulary.
    pub fn compile(
        rule_set: &RuleSet,
        cells: &[TableCell],
        store: &DomStore,
    ) -> Result<Self, TableCompileError> {
        Self::compile_with_cap(rule_set, cells, store, Self::DEFAULT_COMPILE_CAP)
    }

    /// Compile with an explicit tuple cap.
    pub fn compile_with_cap(
        rule_set: &RuleSet,
        cells: &[TableCell],
        store: &DomStore,
        cap: usize,
    ) -> Result<Self, TableCompileError> {
        let scope = cells
            .iter()
            .filter_map(|cell| match cell.pitch {
                SlotValue::Var(var) => Some(var),
                SlotValue::Fixed(_) => None,
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        for var in &scope {
            if var.0 >= store.len() {
                return Err(TableCompileError::UnknownVariable(*var));
            }
        }
        let product = scope.iter().try_fold(1_usize, |product, var| {
            product.checked_mul(store.domain(*var).len() as usize)
        });
        let product = product.unwrap_or(usize::MAX);
        if product > cap {
            return Err(TableCompileError::TooLarge { product, cap });
        }

        let mut allowed = Vec::new();
        let mut assignment = Assignment::new();
        enumerate_scope(&scope, store, 0, &mut assignment, &mut |assignment| {
            if table_assignment_passes(rule_set, cells, assignment) {
                allowed.push(scope.iter().map(|var| assignment[var]).collect::<Vec<_>>());
            }
        });
        Ok(Self {
            schema: schema(
                format!("table_window.{}.{}", rule_set.name, scope.len()),
                PropagatorKind::TableWindow,
                scope.len(),
            ),
            scope,
            allowed,
            watches: Mutex::new(BTreeMap::new()),
        })
    }

    /// Construct directly from allowed tuples, useful for custom finite rules.
    #[must_use]
    pub fn from_allowed(scope: Vec<VarId>, allowed: Vec<Vec<u16>>) -> Self {
        assert!(allowed.iter().all(|tuple| tuple.len() == scope.len()));
        Self {
            schema: schema(
                format!("table_window.custom.{}", scope.len()),
                PropagatorKind::TableWindow,
                scope.len(),
            ),
            scope,
            allowed,
            watches: Mutex::new(BTreeMap::new()),
        }
    }

    fn row_viable(&self, row: &[u16], store: &DomStore) -> bool {
        self.scope
            .iter()
            .zip(row)
            .all(|(var, value)| store.domain(*var).contains(*value))
    }

    fn has_support(&self, position: usize, value: u16, store: &DomStore) -> bool {
        let key = (position, value);
        let mut watches = self.watches.lock().expect("table watch mutex poisoned");
        if watches.get(&key).is_some_and(|row| {
            self.allowed
                .get(*row)
                .is_some_and(|tuple| tuple[position] == value && self.row_viable(tuple, store))
        }) {
            return true;
        }
        if let Some((row, _)) = self
            .allowed
            .iter()
            .enumerate()
            .find(|(_, tuple)| tuple[position] == value && self.row_viable(tuple, store))
        {
            watches.insert(key, row);
            true
        } else {
            watches.remove(&key);
            false
        }
    }
}

impl Propagator for TableWindow {
    fn scope(&self) -> &[VarId] {
        &self.scope
    }

    fn prune(&self, store: &mut DomStore) -> Result<PropOutcome, Inconsistent> {
        let mut remove = Vec::new();
        for (position, var) in self.scope.iter().copied().enumerate() {
            for value in store.domain(var).iter() {
                if !self.has_support(position, value, store) {
                    remove.push((var, value));
                }
            }
        }
        for (var, value) in &remove {
            store.remove(*var, *value);
        }
        ensure_nonempty(store, &self.scope, &self.schema.id.0)?;
        if !self
            .allowed
            .iter()
            .any(|tuple| self.row_viable(tuple, store))
        {
            let var = self.scope.first().copied().unwrap_or(VarId(0));
            return Err(Inconsistent {
                constraint: self.schema.id.0.clone(),
                var,
            });
        }
        Ok(if remove.is_empty() {
            PropOutcome::Fixpoint
        } else {
            PropOutcome::Changed
        })
    }

    fn schema(&self) -> &ConstraintSchema {
        &self.schema
    }

    fn is_satisfied(&self, assignment: &Assignment) -> bool {
        let tuple = self
            .scope
            .iter()
            .map(|var| assignment.get(var).copied())
            .collect::<Option<Vec<_>>>();
        tuple.is_some_and(|tuple| self.allowed.contains(&tuple))
    }
}

fn enumerate_scope(
    scope: &[VarId],
    store: &DomStore,
    index: usize,
    assignment: &mut Assignment,
    visit: &mut impl FnMut(&Assignment),
) {
    if index == scope.len() {
        visit(assignment);
        return;
    }
    let var = scope[index];
    for value in store.domain(var).iter() {
        assignment.insert(var, value);
        enumerate_scope(scope, store, index + 1, assignment, visit);
    }
    assignment.remove(&var);
}

fn table_assignment_passes(
    rule_set: &RuleSet,
    cells: &[TableCell],
    assignment: &Assignment,
) -> bool {
    let mut voices: BTreeMap<String, Vec<MidiEvent>> = BTreeMap::new();
    for cell in cells {
        let pitch = match cell.pitch {
            SlotValue::Fixed(value) => value,
            SlotValue::Var(var) => assignment[&var],
        };
        let Ok(pitch) = u8::try_from(pitch) else {
            return false;
        };
        let Ok(event) =
            MidiEvent::new(cell.tick, cell.duration, pitch, cell.velocity, cell.channel)
        else {
            return false;
        };
        voices.entry(cell.voice.clone()).or_default().push(event);
    }
    let voices = voices
        .into_iter()
        .map(|(name, events)| {
            let pattern = Pattern::from_events(events, name.clone());
            (name, pattern)
        })
        .collect();
    rule_set.check(&voices).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_constraint::{Rule, VoiceId};

    fn assignment(values: &[(usize, u16)]) -> Assignment {
        values
            .iter()
            .map(|(var, value)| (VarId(*var), *value))
            .collect()
    }

    #[test]
    fn all_different_finds_hall_support() {
        let mut store = DomStore::new(vec![
            Dom::from_values([0, 1]),
            Dom::from_values([0, 1]),
            Dom::from_values([0, 1, 2]),
        ]);
        let prop = AllDifferent::new(vec![VarId(0), VarId(1), VarId(2)]);
        assert_eq!(prop.prune(&mut store), Ok(PropOutcome::Changed));
        assert_eq!(store.domain(VarId(2)).is_singleton(), Some(2));
    }

    #[test]
    fn pitch_class_all_different_uses_certified_carrier() {
        let prop = AllDifferent::pitch_classes_12(vec![VarId(0), VarId(1)]);
        assert!(!prop.is_satisfied(&assignment(&[(0, 0), (1, 12)])));
        assert!(prop.is_satisfied(&assignment(&[(0, 0), (1, 13)])));
    }

    #[test]
    fn interval_enforces_bidirectional_support() {
        let mut store = DomStore::new(vec![Dom::from_values([60, 61, 62]), Dom::from_values([67])]);
        let prop = LinearInterval::absolute(VarId(0), VarId(1), 7, 7);
        assert_eq!(prop.prune(&mut store), Ok(PropOutcome::Changed));
        assert_eq!(store.domain(VarId(0)).is_singleton(), Some(60));
    }

    #[test]
    fn element_prunes_degree_and_pitch() {
        let mut store = DomStore::new(vec![
            Dom::from_values([0, 1, 2]),
            Dom::from_values([60, 64]),
        ]);
        let prop = Element::new(VarId(0), VarId(1), vec![60, 62, 64]);
        prop.prune(&mut store).unwrap();
        assert_eq!(
            store.domain(VarId(0)).iter().collect::<Vec<_>>(),
            vec![0, 2]
        );
    }

    #[test]
    fn rule_set_compiles_to_table_window() {
        let store = DomStore::new(vec![Dom::from_values([48, 60]), Dom::from_values([72, 84])]);
        let rules = RuleSet::new(
            "ranges",
            [
                Rule::VoiceRange {
                    voice: VoiceId::from("bass"),
                    lo: 48,
                    hi: 55,
                },
                Rule::VoiceRange {
                    voice: VoiceId::from("soprano"),
                    lo: 72,
                    hi: 79,
                },
            ],
        );
        let cells = vec![
            TableCell {
                voice: "bass".into(),
                tick: Ticks::from(0),
                pitch: SlotValue::Var(VarId(0)),
                duration: Ticks::from(480),
                velocity: 100,
                channel: 0,
            },
            TableCell {
                voice: "soprano".into(),
                tick: Ticks::from(0),
                pitch: SlotValue::Var(VarId(1)),
                duration: Ticks::from(480),
                velocity: 100,
                channel: 1,
            },
        ];
        let table = TableWindow::compile(&rules, &cells, &store).unwrap();
        let mut pruned = store.clone();
        table.prune(&mut pruned).unwrap();
        assert_eq!(pruned.domain(VarId(0)).is_singleton(), Some(48));
        assert_eq!(pruned.domain(VarId(1)).is_singleton(), Some(72));
    }
}
