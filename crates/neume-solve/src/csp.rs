//! Score-level finite-domain problem construction, search, and certification.

use std::collections::{BTreeMap, BTreeSet};

use neume_constraint::RuleSet;
use neume_core::{HarmonicContext, MidiEvent, Pattern, RhythmicContext, Ticks};
use panproto_gat::EquationViolation;

use crate::domain::{Dom, DomStore, VarId};
use crate::propagate::{
    AllDifferent, Element, InDomainAtTick, LinearInterval, Propagator, TableCell,
    TableCompileError, TableWindow, propagate_fixpoint,
};
use crate::template::{FieldKind, PatternTemplate, SlotValue};

/// Complete variable assignment.
pub type Assignment = BTreeMap<VarId, u16>;

/// Source metadata retained for ordering, diagnostics, and realization.
#[derive(Clone, Debug, PartialEq)]
pub struct VarMeta {
    /// Variable identifier.
    pub id: VarId,
    /// Semantic field role.
    pub kind: FieldKind,
    /// First voice using this variable, if any.
    pub voice: Option<String>,
    /// First slot index using this variable, if any.
    pub slot: Option<usize>,
    /// First field index using this variable, if any.
    pub field: Option<usize>,
    /// First onset using this variable.
    pub tick: Option<Ticks>,
    /// Rhythmic salience captured from the supplied context.
    pub metric_weight: Option<f64>,
}

/// A postable built-in constraint instance.
pub enum ConstraintInstance {
    /// Concrete or pitch-class distinctness.
    AllDifferent {
        /// Variables in relation order.
        vars: Vec<VarId>,
        /// Reduce through `PitchClassN<12>` before comparison.
        pitch_classes_12: bool,
    },
    /// Inclusive signed or absolute interval bound.
    LinearInterval {
        /// Left variable.
        left: VarId,
        /// Right variable.
        right: VarId,
        /// Inclusive minimum.
        min: i16,
        /// Inclusive maximum.
        max: i16,
        /// Apply the bound to the absolute interval.
        absolute: bool,
    },
    /// Extensional table already expressed as allowed tuples.
    AllowedTable {
        /// Variables in tuple order.
        vars: Vec<VarId>,
        /// Allowed rows.
        tuples: Vec<Vec<u16>>,
    },
    /// Sliding rule window compiled through `neume-constraint`.
    TableWindow {
        /// Existing checker rule vocabulary.
        rules: RuleSet,
        /// Concrete event window.
        cells: Vec<TableCell>,
    },
    /// Degree-to-pitch element relation.
    Element {
        /// Degree index.
        degree: VarId,
        /// Concrete pitch.
        pitch: VarId,
        /// Lookup table.
        table: Vec<u16>,
    },
}

/// Template construction or constraint posting failure.
#[derive(Clone, Debug, thiserror::Error, PartialEq)]
pub enum PostError {
    /// A domain is empty before search.
    #[error("variable {var} has an empty domain")]
    EmptyDomain {
        /// Empty variable.
        var: VarId,
    },
    /// Domain representation or lookup table exceeds 256 entries/values.
    #[error("{what} has size/value {size}, exceeding the 256-value domain invariant")]
    DomainTooLarge {
        /// Affected structure.
        what: String,
        /// Observed size or value.
        size: usize,
    },
    /// Variable declarations are not contiguous and ordered.
    #[error("expected variable {expected}, found {actual}")]
    NonContiguousVariable {
        /// Expected identifier.
        expected: VarId,
        /// Actual identifier.
        actual: VarId,
    },
    /// Slot references an undeclared variable.
    #[error("slot references unknown variable {0}")]
    UnknownVariable(VarId),
    /// A variable is used in an incompatible slot field.
    #[error("variable {var} of kind {kind:?} cannot inhabit slot field {field}")]
    FieldKindMismatch {
        /// Variable.
        var: VarId,
        /// Declared kind.
        kind: FieldKind,
        /// Slot field index.
        field: usize,
    },
    /// Invalid concrete MIDI/template value.
    #[error("invalid fixed {field} value {value}")]
    InvalidFixed {
        /// Field name.
        field: &'static str,
        /// Invalid value.
        value: u16,
    },
    /// Duration table is empty.
    #[error("duration table must contain at least one positive duration")]
    EmptyDurationTable,
    /// Interval bounds are reversed.
    #[error("linear interval minimum {min} exceeds maximum {max}")]
    InvalidInterval {
        /// Minimum.
        min: i16,
        /// Maximum.
        max: i16,
    },
    /// Rule table compilation failed.
    #[error(transparent)]
    Table(#[from] TableCompileError),
    /// Initial harmonic propagation proved the template inconsistent.
    #[error("initial propagation failed: {0}")]
    Inconsistent(String),
}

/// Finite-domain score problem.
pub struct ScoreCsp {
    template: PatternTemplate,
    vars: Vec<VarMeta>,
    doms: DomStore,
    props: Vec<Box<dyn Propagator>>,
}

impl ScoreCsp {
    /// Validate a template and retain its declared finite domains and rhythmic
    /// metadata without adding a pitch-system interpretation.
    ///
    /// # Errors
    ///
    /// Reports malformed templates, the 256-value cap, invalid MIDI fields,
    /// and empty declared domains.
    pub fn from_template_domains(
        template: &PatternTemplate,
        rhythm: &dyn RhythmicContext,
    ) -> Result<Self, PostError> {
        validate_template(template)?;
        let mut metas = template
            .vars
            .iter()
            .map(|spec| VarMeta {
                id: spec.id,
                kind: spec.kind,
                voice: None,
                slot: None,
                field: None,
                tick: None,
                metric_weight: None,
            })
            .collect::<Vec<_>>();

        for voice in &template.voices {
            for (slot_index, slot) in voice.slots.iter().enumerate() {
                for (field, value) in slot.fields.iter().enumerate() {
                    if let SlotValue::Var(var) = value {
                        let meta = metas
                            .get_mut(var.0)
                            .ok_or(PostError::UnknownVariable(*var))?;
                        if meta.voice.is_none() {
                            meta.voice = Some(voice.name.clone());
                            meta.slot = Some(slot_index);
                            meta.field = Some(field);
                            meta.tick = Some(slot.tick);
                            meta.metric_weight = Some(rhythm.metric_weight(slot.tick));
                        }
                    }
                }
            }
        }

        let domains = template
            .vars
            .iter()
            .map(|spec| Dom::from_values(spec.domain.iter().copied()))
            .collect::<Vec<_>>();
        let csp = Self {
            template: template.clone(),
            vars: metas,
            doms: DomStore::new(domains),
            props: Vec::new(),
        };
        for meta in &csp.vars {
            if csp.doms.domain(meta.id).is_empty() {
                return Err(PostError::EmptyDomain { var: meta.id });
            }
        }
        Ok(csp)
    }

    /// Validate a template, seed pitch variables from a harmonic context, and
    /// retain rhythmic weights for later search-plan extensions.
    ///
    /// Use [`Self::from_template_domains`] when the caller has already
    /// declared the complete admissible domains and no musical package owns a
    /// harmonic interpretation.
    ///
    /// # Errors
    ///
    /// Reports malformed templates, the 256-value cap, invalid MIDI fields,
    /// and harmonic domains with no admissible pitch.
    pub fn from_template(
        template: &PatternTemplate,
        harmonic: &dyn HarmonicContext,
        rhythm: &dyn RhythmicContext,
    ) -> Result<Self, PostError> {
        let mut csp = Self::from_template_domains(template, rhythm)?;

        // One pitch variable can occur at multiple ticks. Posting every unary
        // membership relation intersects those contexts rather than selecting
        // an arbitrary occurrence.
        let mut seen = BTreeSet::new();
        for voice in &template.voices {
            for slot in &voice.slots {
                if let SlotValue::Var(var) = slot.fields[0]
                    && template.vars[var.0].kind == FieldKind::Pitch
                    && seen.insert((var, slot.tick))
                {
                    csp.props.push(Box::new(InDomainAtTick::new(
                        var, slot.tick, 0, 10, harmonic,
                    )));
                }
            }
        }
        propagate_fixpoint(&csp.props, &mut csp.doms)
            .map_err(|error| PostError::Inconsistent(error.to_string()))?;
        for meta in &csp.vars {
            if csp.doms.domain(meta.id).is_empty() {
                return Err(PostError::EmptyDomain { var: meta.id });
            }
        }
        Ok(csp)
    }

    /// Variable metadata.
    #[must_use]
    pub fn variables(&self) -> &[VarMeta] {
        &self.vars
    }

    /// Source template.
    #[must_use]
    pub fn template(&self) -> &PatternTemplate {
        &self.template
    }

    /// Current root domains after construction-time propagation.
    #[must_use]
    pub fn domains(&self) -> &DomStore {
        &self.doms
    }

    /// Number of posted propagators, including harmonic seed relations.
    #[must_use]
    pub fn propagator_count(&self) -> usize {
        self.props.len()
    }

    pub(crate) fn propagators(&self) -> &[Box<dyn Propagator>] {
        &self.props
    }

    /// Post a built-in constraint and propagate the root state.
    ///
    /// # Errors
    ///
    /// Rejects unknown variables, malformed tables, oversized lookup tables,
    /// and immediately inconsistent relations.
    pub fn post(&mut self, constraint: ConstraintInstance) -> Result<(), PostError> {
        let propagator: Box<dyn Propagator> = match constraint {
            ConstraintInstance::AllDifferent {
                vars,
                pitch_classes_12,
            } => {
                self.validate_scope(&vars)?;
                if pitch_classes_12 {
                    Box::new(AllDifferent::pitch_classes_12(vars))
                } else {
                    Box::new(AllDifferent::new(vars))
                }
            }
            ConstraintInstance::LinearInterval {
                left,
                right,
                min,
                max,
                absolute,
            } => {
                self.validate_scope(&[left, right])?;
                if min > max {
                    return Err(PostError::InvalidInterval { min, max });
                }
                if absolute {
                    if min < 0 {
                        return Err(PostError::InvalidInterval { min, max });
                    }
                    Box::new(LinearInterval::absolute(
                        left, right, min as u16, max as u16,
                    ))
                } else {
                    Box::new(LinearInterval::signed(left, right, min, max))
                }
            }
            ConstraintInstance::AllowedTable { vars, tuples } => {
                self.validate_scope(&vars)?;
                if tuples.iter().any(|tuple| tuple.len() != vars.len()) {
                    return Err(PostError::DomainTooLarge {
                        what: "allowed tuple arity".into(),
                        size: tuples.iter().map(Vec::len).max().unwrap_or_default(),
                    });
                }
                Box::new(TableWindow::from_allowed(vars, tuples))
            }
            ConstraintInstance::TableWindow { rules, cells } => {
                Box::new(TableWindow::compile(&rules, &cells, &self.doms)?)
            }
            ConstraintInstance::Element {
                degree,
                pitch,
                table,
            } => {
                self.validate_scope(&[degree, pitch])?;
                validate_lookup_table("element table", &table)?;
                Box::new(Element::new(degree, pitch, table))
            }
        };
        self.post_propagator(propagator)
    }

    /// Post a custom propagator.
    ///
    /// # Errors
    ///
    /// Rejects unknown variables or an inconsistent root state.
    pub fn post_propagator(&mut self, propagator: Box<dyn Propagator>) -> Result<(), PostError> {
        self.validate_scope(propagator.scope())?;
        let mark = self.doms.mark();
        self.props.push(propagator);
        match propagate_fixpoint(&self.props, &mut self.doms) {
            Ok(_) => Ok(()),
            Err(error) => {
                self.props.pop();
                self.doms.undo_to(mark);
                Err(PostError::Inconsistent(error.to_string()))
            }
        }
    }

    /// Deterministic lexicographic depth-first solution iterator.
    #[must_use]
    pub fn solve(&self) -> SolutionIter {
        let mut store = self.doms.clone();
        let mut solutions = Vec::new();
        dfs(&self.props, &mut store, &mut solutions);
        SolutionIter {
            inner: solutions.into_iter(),
        }
    }

    /// Honest generate-and-test odometer, used as a completeness oracle.
    #[must_use]
    pub fn enumerate_solutions(&self, limit: usize) -> Vec<Assignment> {
        let mut assignments = Vec::new();
        let mut current = Assignment::new();
        enumerate_assignments(
            &self.doms,
            &self.props,
            0,
            &mut current,
            limit,
            &mut assignments,
        );
        assignments
    }

    /// Realize all voices into one sorted pattern.
    #[must_use]
    pub fn realize(&self, assignment: &Assignment) -> Pattern<MidiEvent> {
        let events = self
            .realize_voices(assignment)
            .into_values()
            .flat_map(|pattern| pattern.events().to_vec())
            .collect::<Vec<_>>();
        Pattern::from_events(events, self.template.name.clone())
    }

    /// Realize a pattern per source voice.
    #[must_use]
    pub fn realize_voices(&self, assignment: &Assignment) -> BTreeMap<String, Pattern<MidiEvent>> {
        self.template
            .voices
            .iter()
            .map(|voice| {
                let events = voice
                    .slots
                    .iter()
                    .map(|slot| {
                        let pitch = resolve(slot.fields[0], assignment);
                        let duration_index = resolve(slot.fields[1], assignment);
                        let velocity = resolve(slot.fields[2], assignment);
                        let duration = self.template.duration_table[usize::from(duration_index)];
                        MidiEvent::new(
                            slot.tick,
                            duration,
                            pitch as u8,
                            velocity as u8,
                            voice.channel,
                        )
                        .expect("validated template and assignment realize valid MIDI")
                    })
                    .collect::<Vec<_>>();
                (
                    voice.name.clone(),
                    Pattern::from_events(events, voice.name.clone()),
                )
            })
            .collect()
    }

    /// Certify every posted relation through panproto's public model checker.
    ///
    /// An empty result means every ground equation `holds(slots) = true()`
    /// passed. Search never bypasses this route; tests compare it with the
    /// direct predicate oracle.
    #[must_use]
    pub fn certify(&self, assignment: &Assignment) -> Vec<EquationViolation> {
        let mut violations = Vec::new();
        for propagator in &self.props {
            let values = propagator.ground_values(assignment);
            let satisfied = propagator.is_satisfied(assignment);
            let mut checked = propagator
                .schema()
                .certify_ground(&values, satisfied)
                .expect("built-in ground theories and models are valid");
            violations.append(&mut checked);
        }
        violations
    }

    fn validate_scope(&self, scope: &[VarId]) -> Result<(), PostError> {
        if let Some(var) = scope.iter().find(|var| var.0 >= self.vars.len()) {
            Err(PostError::UnknownVariable(*var))
        } else {
            Ok(())
        }
    }
}

/// Owned iterator returned by deterministic solving.
pub struct SolutionIter {
    inner: std::vec::IntoIter<Assignment>,
}

impl Iterator for SolutionIter {
    type Item = Assignment;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl ExactSizeIterator for SolutionIter {}

fn dfs(propagators: &[Box<dyn Propagator>], store: &mut DomStore, solutions: &mut Vec<Assignment>) {
    if propagate_fixpoint(propagators, store).is_err() {
        return;
    }
    let Some(var) = (0..store.len())
        .map(VarId)
        .find(|var| store.domain(*var).len() > 1)
    else {
        if store.domains().iter().any(Dom::is_empty) {
            return;
        }
        let assignment = (0..store.len())
            .map(VarId)
            .map(|var| {
                (
                    var,
                    store
                        .domain(var)
                        .is_singleton()
                        .expect("complete nonempty store is singleton"),
                )
            })
            .collect::<Assignment>();
        if propagators
            .iter()
            .all(|propagator| propagator.is_satisfied(&assignment))
        {
            solutions.push(assignment);
        }
        return;
    };

    let values = store.domain(var).iter().collect::<Vec<_>>();
    for value in values {
        let mark = store.mark();
        if store.assign(var, value) {
            dfs(propagators, store, solutions);
        }
        store.undo_to(mark);
    }
}

fn enumerate_assignments(
    store: &DomStore,
    propagators: &[Box<dyn Propagator>],
    index: usize,
    current: &mut Assignment,
    limit: usize,
    assignments: &mut Vec<Assignment>,
) {
    if assignments.len() >= limit {
        return;
    }
    if index == store.len() {
        if propagators
            .iter()
            .all(|propagator| propagator.is_satisfied(current))
        {
            assignments.push(current.clone());
        }
        return;
    }
    let var = VarId(index);
    for value in store.domain(var).iter() {
        current.insert(var, value);
        enumerate_assignments(store, propagators, index + 1, current, limit, assignments);
        if assignments.len() >= limit {
            break;
        }
    }
    current.remove(&var);
}

fn validate_template(template: &PatternTemplate) -> Result<(), PostError> {
    if template.duration_table.is_empty() {
        return Err(PostError::EmptyDurationTable);
    }
    if template.duration_table.len() > 256 {
        return Err(PostError::DomainTooLarge {
            what: "duration table".into(),
            size: template.duration_table.len(),
        });
    }
    if template
        .duration_table
        .iter()
        .any(|duration| *duration <= Ticks::from(0))
    {
        return Err(PostError::InvalidFixed {
            field: "duration",
            value: 0,
        });
    }
    for (expected, spec) in template.vars.iter().enumerate() {
        if spec.id != VarId(expected) {
            return Err(PostError::NonContiguousVariable {
                expected: VarId(expected),
                actual: spec.id,
            });
        }
        let unique = spec.domain.iter().copied().collect::<BTreeSet<_>>();
        if unique.is_empty() {
            return Err(PostError::EmptyDomain { var: spec.id });
        }
        if unique.len() > 256 {
            return Err(PostError::DomainTooLarge {
                what: format!("domain {}", spec.id),
                size: unique.len(),
            });
        }
        if let Some(value) = unique.iter().find(|value| **value >= 256) {
            return Err(PostError::DomainTooLarge {
                what: format!("domain {}", spec.id),
                size: usize::from(*value),
            });
        }
        validate_domain_values(spec.id, spec.kind, &unique, template.duration_table.len())?;
    }
    for voice in &template.voices {
        if voice.channel > 15 {
            return Err(PostError::InvalidFixed {
                field: "channel",
                value: u16::from(voice.channel),
            });
        }
        for slot in &voice.slots {
            validate_slot_value(template, slot.fields[0], 0)?;
            validate_slot_value(template, slot.fields[1], 1)?;
            validate_slot_value(template, slot.fields[2], 2)?;
        }
    }
    Ok(())
}

fn validate_domain_values(
    var: VarId,
    kind: FieldKind,
    values: &BTreeSet<u16>,
    duration_count: usize,
) -> Result<(), PostError> {
    let valid = match kind {
        FieldKind::Pitch => values.iter().all(|value| *value <= 127),
        FieldKind::Degree => true,
        FieldKind::Duration => values
            .iter()
            .all(|value| usize::from(*value) < duration_count),
        FieldKind::Velocity => values.iter().all(|value| (1..=127).contains(value)),
    };
    if valid {
        Ok(())
    } else {
        Err(PostError::InvalidFixed {
            field: match kind {
                FieldKind::Pitch => "pitch domain",
                FieldKind::Degree => "degree domain",
                FieldKind::Duration => "duration-index domain",
                FieldKind::Velocity => "velocity domain",
            },
            value: values.iter().copied().max().unwrap_or(var.0 as u16),
        })
    }
}

fn validate_slot_value(
    template: &PatternTemplate,
    value: SlotValue,
    field: usize,
) -> Result<(), PostError> {
    match value {
        SlotValue::Var(var) => {
            let spec = template
                .vars
                .get(var.0)
                .ok_or(PostError::UnknownVariable(var))?;
            let compatible = matches!(
                (field, spec.kind),
                (0, FieldKind::Pitch | FieldKind::Degree)
                    | (1, FieldKind::Duration)
                    | (2, FieldKind::Velocity)
            );
            if compatible {
                Ok(())
            } else {
                Err(PostError::FieldKindMismatch {
                    var,
                    kind: spec.kind,
                    field,
                })
            }
        }
        SlotValue::Fixed(value) => {
            let valid = match field {
                0 => value <= 127,
                1 => usize::from(value) < template.duration_table.len(),
                2 => (1..=127).contains(&value),
                _ => false,
            };
            if valid {
                Ok(())
            } else {
                Err(PostError::InvalidFixed {
                    field: ["pitch", "duration index", "velocity"][field],
                    value,
                })
            }
        }
    }
}

fn validate_lookup_table(name: &str, table: &[u16]) -> Result<(), PostError> {
    if table.len() > 256 {
        return Err(PostError::DomainTooLarge {
            what: name.to_owned(),
            size: table.len(),
        });
    }
    if let Some(value) = table.iter().find(|value| **value >= 256) {
        return Err(PostError::DomainTooLarge {
            what: name.to_owned(),
            size: usize::from(*value),
        });
    }
    Ok(())
}

fn resolve(value: SlotValue, assignment: &Assignment) -> u16 {
    match value {
        SlotValue::Fixed(value) => value,
        SlotValue::Var(var) => assignment[&var],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VarSpec;
    use neume_constraint::{Rule, VoiceId};

    struct Chromatic;

    impl HarmonicContext for Chromatic {
        fn name(&self) -> &'static str {
            "chromatic"
        }

        fn pitch_classes_at(&self, _tick: Ticks) -> Vec<u8> {
            (0..12).collect()
        }

        fn root_at(&self, _tick: Ticks) -> u8 {
            0
        }
    }

    struct FlatRhythm;

    impl RhythmicContext for FlatRhythm {
        fn name(&self) -> &'static str {
            "flat"
        }

        fn strong_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn weak_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn metric_weight(&self, _tick: Ticks) -> f64 {
            0.5
        }
    }

    fn four_slot_template(domain: &[u16]) -> PatternTemplate {
        PatternTemplate::new(
            "row",
            vec![crate::VoiceTemplate::new(
                "voice",
                (0..4)
                    .map(|index| {
                        crate::Slot::new(
                            Ticks::from(index as i32 * 120),
                            SlotValue::Var(VarId(index)),
                            SlotValue::Fixed(0),
                            SlotValue::Fixed(100),
                        )
                    })
                    .collect(),
            )],
            (0..4)
                .map(|index| VarSpec::new(VarId(index), FieldKind::Pitch, domain.iter().copied()))
                .collect(),
            vec![Ticks::from(120)],
        )
    }

    #[test]
    fn construction_rejects_domain_values_above_bitset_cap() {
        let mut template = four_slot_template(&[60, 61, 62, 63]);
        template.vars[0].kind = FieldKind::Degree;
        template.vars[0].domain = vec![256];
        assert!(matches!(
            ScoreCsp::from_template(&template, &Chromatic, &FlatRhythm),
            Err(PostError::DomainTooLarge { .. })
        ));
    }

    #[test]
    fn construction_rejects_duration_tables_above_bitset_cap() {
        let mut template = four_slot_template(&[60, 61, 62, 63]);
        template.duration_table = (1_i32..=257).map(Ticks::from).collect();
        assert!(matches!(
            ScoreCsp::from_template(&template, &Chromatic, &FlatRhythm),
            Err(PostError::DomainTooLarge { what, size: 257 })
                if what == "duration table"
        ));
    }

    #[test]
    fn harmonic_context_seeds_pitch_domains() {
        struct Triad;
        impl HarmonicContext for Triad {
            fn name(&self) -> &'static str {
                "triad"
            }
            fn pitch_classes_at(&self, _tick: Ticks) -> Vec<u8> {
                vec![0, 4, 7]
            }
            fn root_at(&self, _tick: Ticks) -> u8 {
                0
            }
        }
        let template = four_slot_template(&[60, 61, 64, 67]);
        let csp = ScoreCsp::from_template(&template, &Triad, &FlatRhythm).unwrap();
        assert_eq!(
            csp.domains().domain(VarId(0)).iter().collect::<Vec<_>>(),
            vec![60, 64, 67]
        );
    }

    #[test]
    fn declared_domain_construction_adds_no_pitch_system() {
        let template = four_slot_template(&[60, 61, 64, 67]);
        let csp = ScoreCsp::from_template_domains(&template, &FlatRhythm).unwrap();
        assert_eq!(csp.propagator_count(), 0);
        assert_eq!(
            csp.domains().domain(VarId(0)).iter().collect::<Vec<_>>(),
            vec![60, 61, 64, 67]
        );
    }

    #[test]
    fn all_different_solver_matches_generate_and_test() {
        let template = four_slot_template(&[60, 61, 62, 63]);
        let mut csp = ScoreCsp::from_template(&template, &Chromatic, &FlatRhythm).unwrap();
        csp.post(ConstraintInstance::AllDifferent {
            vars: (0..4).map(VarId).collect(),
            pitch_classes_12: true,
        })
        .unwrap();
        let solved = csp.solve().collect::<Vec<_>>();
        let oracle = csp.enumerate_solutions(usize::MAX);
        assert_eq!(solved, oracle);
        assert_eq!(solved.len(), 24);
        assert!(
            solved
                .iter()
                .all(|assignment| csp.certify(assignment).is_empty())
        );
    }

    #[test]
    fn failed_post_rolls_back_domains_and_propagator() {
        let template = four_slot_template(&[60, 61, 62, 63]);
        let mut csp = ScoreCsp::from_template(&template, &Chromatic, &FlatRhythm).unwrap();
        let before = csp.domains().clone();
        let count = csp.propagator_count();
        let error = csp.post(ConstraintInstance::AllowedTable {
            vars: vec![VarId(0)],
            tuples: Vec::new(),
        });
        assert!(matches!(error, Err(PostError::Inconsistent(_))));
        assert_eq!(csp.domains(), &before);
        assert_eq!(csp.propagator_count(), count);
    }

    #[test]
    fn species_table_window_solve_certify_and_oracle_agree() {
        let template = PatternTemplate::new(
            "species",
            vec![
                crate::VoiceTemplate::new(
                    "cantus",
                    vec![
                        crate::Slot::new(
                            Ticks::from(0),
                            SlotValue::Var(VarId(0)),
                            SlotValue::Fixed(0),
                            SlotValue::Fixed(100),
                        ),
                        crate::Slot::new(
                            Ticks::from(480),
                            SlotValue::Var(VarId(1)),
                            SlotValue::Fixed(0),
                            SlotValue::Fixed(100),
                        ),
                    ],
                ),
                crate::VoiceTemplate {
                    name: "discant".into(),
                    channel: 1,
                    slots: vec![
                        crate::Slot::new(
                            Ticks::from(0),
                            SlotValue::Var(VarId(2)),
                            SlotValue::Fixed(0),
                            SlotValue::Fixed(100),
                        ),
                        crate::Slot::new(
                            Ticks::from(480),
                            SlotValue::Var(VarId(3)),
                            SlotValue::Fixed(0),
                            SlotValue::Fixed(100),
                        ),
                    ],
                },
            ],
            vec![
                VarSpec::new(VarId(0), FieldKind::Pitch, [60, 62]),
                VarSpec::new(VarId(1), FieldKind::Pitch, [62, 64]),
                VarSpec::new(VarId(2), FieldKind::Pitch, [67, 69]),
                VarSpec::new(VarId(3), FieldKind::Pitch, [69, 71]),
            ],
            vec![Ticks::from(480)],
        );
        let mut csp = ScoreCsp::from_template(&template, &Chromatic, &FlatRhythm).unwrap();
        let rules = RuleSet::new(
            "species",
            [
                Rule::MaxLeap {
                    semitones: 2,
                    then_contrary: false,
                },
                Rule::VoiceRange {
                    voice: VoiceId::from("discant"),
                    lo: 67,
                    hi: 71,
                },
            ],
        );
        let cells = template
            .voices
            .iter()
            .flat_map(|voice| {
                voice.slots.iter().map(|slot| TableCell {
                    voice: voice.name.clone(),
                    tick: slot.tick,
                    pitch: slot.fields[0],
                    duration: Ticks::from(480),
                    velocity: 100,
                    channel: voice.channel,
                })
            })
            .collect();
        csp.post(ConstraintInstance::TableWindow { rules, cells })
            .unwrap();
        let solved = csp.solve().collect::<Vec<_>>();
        assert!(!solved.is_empty());
        assert_eq!(solved, csp.enumerate_solutions(usize::MAX));
        for assignment in &solved {
            assert!(csp.certify(assignment).is_empty());
            assert_eq!(csp.realize_voices(assignment).len(), 2);
        }
    }
}
