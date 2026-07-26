//! Hierarchical finite-domain refinement.
//!
//! A chain solves a coarse template, elaborates each stable parent slot into
//! a hole-bearing temporal-media shape, then constrains the next flat
//! [`ScoreCsp`] through named interface bindings.  Slot identity is assigned
//! in the template layer before shape normalization, so the commutative
//! `Par` quotient cannot change conflict attribution.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;

use neume_cat::instances::temporal_media::Tree;
use neume_core::{HarmonicContext, MidiEvent, Pattern, RhythmicContext, TickRange, Ticks};
use neume_hierarchy::{FreeHierarchy, allocate_weighted_spans};

use crate::interface::{InterfaceBindingId, InterfaceBindingRegistry};
use crate::{
    Assignment, ConstraintInstance, Dom, Engine, FieldKind, PatternTemplate, PostError, ScoreCsp,
    SearchError, SearchPlan, Slot, SlotValue, VarId, VarSpec, VoiceTemplate,
};

/// Stable parent identity, independent of operad-normal-form position.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParentSlotId {
    /// Source voice name.
    pub voice: String,
    /// Slot index within the source voice.
    pub slot: usize,
}

impl ParentSlotId {
    /// Construct a stable slot identifier.
    #[must_use]
    pub fn new(voice: impl Into<String>, slot: usize) -> Self {
        Self {
            voice: voice.into(),
            slot,
        }
    }
}

impl fmt::Display for ParentSlotId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}[{}]", self.voice, self.slot)
    }
}

/// Stable identifier for an elaboration rule.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElaborationRuleId(pub String);

impl ElaborationRuleId {
    /// Construct an identifier.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl From<&str> for ElaborationRuleId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for ElaborationRuleId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Data selecting a child arity and its parent/child interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElaborationRule {
    /// Permitted positive child counts.
    pub arity_domain: Dom,
    /// Registered interface binding.
    pub interface: InterfaceBindingId,
}

impl ElaborationRule {
    /// Construct an elaboration rule.
    #[must_use]
    pub fn new(arity_domain: Dom, interface: impl Into<InterfaceBindingId>) -> Self {
        Self {
            arity_domain,
            interface: interface.into(),
        }
    }
}

/// Named elaboration-rule data.
#[derive(Clone, Debug, Default)]
pub struct ElaborationRuleRegistry {
    rules: BTreeMap<ElaborationRuleId, ElaborationRule>,
}

impl ElaborationRuleRegistry {
    /// Empty registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            rules: BTreeMap::new(),
        }
    }

    /// Seed rules corresponding to the seed interface bindings.
    #[must_use]
    pub fn with_seed_rules() -> Self {
        let mut rules = Self::new();
        rules.insert(
            ElaborationRuleId::from("equal"),
            ElaborationRule::new(Dom::from_values([1]), InterfaceBindingId::from("equal")),
        );
        rules.insert(
            ElaborationRuleId::from("first_child_equal"),
            ElaborationRule::new(
                Dom::from_values(1..=4),
                InterfaceBindingId::from("first_child_equal"),
            ),
        );
        for semitones in 0..=127 {
            let id = format!("neighbor_within({semitones})");
            rules.insert(
                ElaborationRuleId::new(id.clone()),
                ElaborationRule::new(Dom::from_values(1..=4), InterfaceBindingId::new(id)),
            );
        }
        rules
    }

    /// Register or replace a rule.
    pub fn insert(
        &mut self,
        id: ElaborationRuleId,
        rule: ElaborationRule,
    ) -> Option<ElaborationRule> {
        self.rules.insert(id, rule)
    }

    /// Resolve a rule.
    #[must_use]
    pub fn get(&self, id: &ElaborationRuleId) -> Option<&ElaborationRule> {
        self.rules.get(id)
    }
}

/// Hole-bearing temporal-media shape enumerator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapeEnum {
    /// Maximum number of `Seq`/`Par` internal nodes.
    pub max_depth: usize,
}

impl ShapeEnum {
    /// Construct an enumerator.
    #[must_use]
    pub const fn new(max_depth: usize) -> Self {
        Self { max_depth }
    }

    /// Enumerate normalized shapes with at most `max_depth` internal nodes.
    ///
    /// The sole leaf is `Hole`; consequently every generated leaf contributes
    /// exactly one operadic input.
    #[must_use]
    pub fn shapes(&self) -> Vec<Tree> {
        let mut levels = vec![vec![Tree::Hole]];
        for internal_nodes in 1..=self.max_depth {
            let mut level = HashSet::new();
            for left_nodes in 0..internal_nodes {
                let right_nodes = internal_nodes - 1 - left_nodes;
                for left in &levels[left_nodes] {
                    for right in &levels[right_nodes] {
                        level.insert(
                            Tree::Seq(Box::new(left.clone()), Box::new(right.clone())).normalize(),
                        );
                        level.insert(
                            Tree::Par(Box::new(left.clone()), Box::new(right.clone())).normalize(),
                        );
                    }
                }
            }
            levels.push(level.into_iter().collect());
        }
        let mut shapes = levels.into_iter().flatten().collect::<Vec<_>>();
        shapes.sort_by_key(|shape| (internal_node_count(shape), format!("{shape:?}")));
        shapes.dedup();
        shapes
    }

    /// Substitute into a generated shape and normalize the result.
    ///
    /// # Errors
    ///
    /// Rejects non-normal input shapes and arity mismatches.
    pub fn substitute(&self, shape: &Tree, inners: &[Tree]) -> Result<Tree, RefineError> {
        if shape.clone().normalize() != *shape {
            return Err(RefineError::NonNormalShape);
        }
        if shape.arity() != inners.len() {
            return Err(RefineError::ShapeArity {
                expected: shape.arity(),
                actual: inners.len(),
            });
        }
        let result = shape.clone().substitute(inners).normalize();
        debug_assert_eq!(result.clone().normalize(), result);
        Ok(result)
    }

    fn admissible_shapes(self, arities: &Dom) -> Vec<Tree> {
        let mut shapes = self
            .shapes()
            .into_iter()
            .filter(|shape| {
                let Ok(arity) = u16::try_from(shape.arity()) else {
                    return false;
                };
                arity > 0 && arities.contains(arity)
            })
            .collect::<Vec<_>>();
        // Preserve the historical first result (largest elaboration) while
        // retaining every structural alternative as a real search branch.
        shapes.sort_by_key(|shape| (std::cmp::Reverse(shape.arity()), format!("{shape:?}")));
        shapes
    }
}

/// Source of one refinement level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateSource {
    /// Fully supplied template.
    Explicit(PatternTemplate),
    /// Generate one child shape for every solved parent slot.
    Elaborate {
        /// Candidate temporal-media shapes.
        shapes: ShapeEnum,
        /// Rule applied independently to every stable parent slot.
        per_parent_slot: ElaborationRuleId,
    },
}

/// One search level.
pub struct LevelSpec {
    /// Template or elaboration source.
    pub template: TemplateSource,
    /// Flat constraints applied after interface bindings.
    pub constraints: Vec<ConstraintInstance>,
    /// Search strategy for this level.
    pub plan: SearchPlan,
}

impl LevelSpec {
    /// Construct a level.
    #[must_use]
    pub fn new(
        template: TemplateSource,
        constraints: Vec<ConstraintInstance>,
        plan: SearchPlan,
    ) -> Self {
        Self {
            template,
            constraints,
            plan,
        }
    }
}

/// Ordered coarse-to-fine search problem.
pub struct RefinementProblem {
    /// Search levels.
    pub levels: Vec<LevelSpec>,
}

/// One solved level retained for realization and diagnostics.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelSolution {
    /// Concrete assignment.
    pub assignment: Assignment,
    /// Source or generated template.
    pub template: PatternTemplate,
    /// Direct flat realization.
    pub pattern: Pattern<MidiEvent>,
    /// Child events grouped by their stable parent slot.
    pub parent_groups: BTreeMap<ParentSlotId, Vec<MidiEvent>>,
    /// Stable child-slot identities grouped by their parent slot.
    ///
    /// Unlike normalized operad positions, these identities survive the
    /// commutative `Par` quotient and can therefore be used for blame and
    /// hierarchy reconstruction.
    pub parent_children: BTreeMap<ParentSlotId, Vec<ParentSlotId>>,
    /// Temporal-media shape selected independently for every parent slot.
    pub elaborations: BTreeMap<ParentSlotId, Tree>,
}

/// Complete coarse-to-fine realization.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainSolution {
    /// Levels in coarse-to-fine order.
    pub levels: Vec<LevelSolution>,
}

impl ChainSolution {
    /// Finest flat pattern.
    #[must_use]
    pub fn surface(&self) -> Option<&Pattern<MidiEvent>> {
        self.levels.last().map(|level| &level.pattern)
    }
}

/// Refinement construction or search failure.
#[derive(Clone, Debug, thiserror::Error, PartialEq)]
pub enum RefineError {
    /// A named elaboration rule was absent.
    #[error("unknown elaboration rule `{0}`")]
    UnknownElaboration(ElaborationRuleId),
    /// A named interface binding was absent.
    #[error("unknown interface binding `{0}`")]
    UnknownInterface(InterfaceBindingId),
    /// No generated shape has an arity admitted by the elaboration rule.
    #[error("no normal shape at depth {max_depth} has an admitted positive arity")]
    NoAdmissibleShape {
        /// Requested maximum internal-node count.
        max_depth: usize,
    },
    /// Substitution was requested for a non-normal outer shape.
    #[error("temporal-media substitution requires a normal outer shape")]
    NonNormalShape,
    /// Substitution arity mismatch.
    #[error("shape expects {expected} substitutions, received {actual}")]
    ShapeArity {
        /// Shape arity.
        expected: usize,
        /// Supplied tree count.
        actual: usize,
    },
    /// A solved interface value is not a MIDI pitch.
    #[error("parent slot {slot} has non-MIDI interface value {value}")]
    InvalidParentPitch {
        /// Stable slot.
        slot: ParentSlotId,
        /// Solved value.
        value: u16,
    },
    /// Flat problem construction or posting failed.
    #[error("level {level} could not be posted: {source}")]
    Post {
        /// Zero-based level.
        level: usize,
        /// Flat solver error.
        source: PostError,
        /// Stable parent slots implicated by the failed relation.
        blame: BTreeSet<ParentSlotId>,
    },
    /// A search plan has no complete interpreter.
    #[error("level {level} search failed: {source}")]
    Search {
        /// Zero-based level.
        level: usize,
        /// Search-plan error.
        source: SearchError,
    },
    /// A level has no solutions under the current parent decision.
    #[error("level {level} is inconsistent; blamed parent slots: {blame:?}")]
    Inconsistent {
        /// Zero-based level.
        level: usize,
        /// Stable conflict set.
        blame: BTreeSet<ParentSlotId>,
        /// Slots the inter-level search allowed itself to re-decide.
        redecided: BTreeSet<ParentSlotId>,
    },
    /// A chain requires an explicit root template.
    #[error("the first refinement level must use an explicit template")]
    ElaboratedRoot,
    /// No levels were supplied.
    #[error("a refinement problem requires at least one level")]
    EmptyChain,
}

/// Owned result iterator. Failures are values so an unsatisfiable chain does
/// not masquerade as an empty, successfully searched result.
pub struct ChainSolutionIter {
    inner: std::vec::IntoIter<Result<ChainSolution, RefineError>>,
}

impl Iterator for ChainSolutionIter {
    type Item = Result<ChainSolution, RefineError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl ExactSizeIterator for ChainSolutionIter {}

/// Refine with the seed rule/binding registries and a flat metric context.
///
/// This convenience form treats every entry of `parent` as one ordered pitch
/// interface. Scheduler integrations that retain the parent template should
/// call [`refine_with_context`] for stable voice/slot identities. Because its
/// return type is one flat [`ScoreCsp`], this function returns the first
/// deterministic shape candidate; [`solve_chain`] is the API that searches
/// all admitted shapes.
pub fn refine(parent: &Assignment, level: &LevelSpec) -> Result<ScoreCsp, RefineError> {
    let facts = synthetic_parent_facts(parent)?;
    let bindings = InterfaceBindingRegistry::with_seed_bindings();
    let rules = ElaborationRuleRegistry::with_seed_rules();
    let materialized = materialize_level(
        parent,
        &facts,
        level,
        1,
        None,
        &FlatRhythm,
        &bindings,
        &rules,
    )?
    .into_iter()
    .next()
    .expect("every materialized level has at least one candidate");
    Ok(materialized.csp)
}

/// Refine with retained template identity, shared musical contexts, and open
/// registries.
pub fn refine_with_context(
    parent: &Assignment,
    parent_template: &PatternTemplate,
    level: &LevelSpec,
    harmonic: &dyn HarmonicContext,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> Result<ScoreCsp, RefineError> {
    let facts = parent_facts(parent_template, parent)?;
    Ok(materialize_level(
        parent,
        &facts,
        level,
        1,
        Some(harmonic),
        rhythm,
        bindings,
        rules,
    )?
    .into_iter()
    .next()
    .expect("every materialized level has at least one candidate")
    .csp)
}

/// Solve a chain from its declared domains with the seed registries and a flat
/// rhythmic context.
#[must_use]
pub fn solve_chain(problem: &RefinementProblem) -> ChainSolutionIter {
    solve_chain_from_domains(
        problem,
        &FlatRhythm,
        &InterfaceBindingRegistry::with_seed_bindings(),
        &ElaborationRuleRegistry::with_seed_rules(),
    )
}

/// Solve a chain from declared variable domains using caller-supplied
/// rhythmic context and registries.
#[must_use]
pub fn solve_chain_from_domains(
    problem: &RefinementProblem,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> ChainSolutionIter {
    let results = solve_chain_owned(problem, None, rhythm, bindings, rules)
        .unwrap_or_else(|error| vec![Err(error)]);
    ChainSolutionIter {
        inner: results.into_iter(),
    }
}

/// Solve a chain using caller-supplied contexts and registries.
#[must_use]
pub fn solve_chain_with_context(
    problem: &RefinementProblem,
    harmonic: &dyn HarmonicContext,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> ChainSolutionIter {
    let results = solve_chain_owned(problem, Some(harmonic), rhythm, bindings, rules)
        .unwrap_or_else(|error| vec![Err(error)]);
    ChainSolutionIter {
        inner: results.into_iter(),
    }
}

/// Return the first complete chain admitted by the seed registries and flat
/// rhythmic context.
///
/// This is the bounded counterpart to [`solve_chain`]. It preserves the same
/// deterministic search order and conflict-locality backtracking, but stops
/// as soon as one complete descendant chain is available.
///
/// # Errors
///
/// Returns the same construction, search, and inconsistency errors carried by
/// an item of [`solve_chain`].
pub fn solve_first_chain(problem: &RefinementProblem) -> Result<ChainSolution, RefineError> {
    solve_first_chain_from_domains(
        problem,
        &FlatRhythm,
        &InterfaceBindingRegistry::with_seed_bindings(),
        &ElaborationRuleRegistry::with_seed_rules(),
    )
}

/// Return the first complete chain using caller-supplied rhythmic context and
/// registries.
///
/// Unlike `solve_chain_from_domains(...).next()`, this function does not
/// exhaust every root assignment and descendant before exposing its result.
///
/// # Errors
///
/// Returns construction, search-plan, or inconsistency diagnostics from the
/// first-solution traversal.
pub fn solve_first_chain_from_domains(
    problem: &RefinementProblem,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> Result<ChainSolution, RefineError> {
    solve_first_chain_owned(problem, None, rhythm, bindings, rules)
}

/// Return the first complete chain using caller-supplied harmonic and rhythmic
/// contexts and registries.
///
/// # Errors
///
/// Returns construction, search-plan, or inconsistency diagnostics from the
/// first-solution traversal.
pub fn solve_first_chain_with_context(
    problem: &RefinementProblem,
    harmonic: &dyn HarmonicContext,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> Result<ChainSolution, RefineError> {
    solve_first_chain_owned(problem, Some(harmonic), rhythm, bindings, rules)
}

/// Convert all retained refinement levels to a generated hierarchy.
///
/// Each elaborated parent is represented by a stable `parent-slot` node whose
/// child skeleton is the selected temporal-media shape. Its holes contain the
/// recursively elaborated child slots. The node label retains the exact
/// parent event as the elaboration map's reduction target, so a
/// [`FreeHierarchy::fold`] can reproduce the preceding level even when a
/// sequential shape shortened its representative child. Flattening the result
/// and rebuilding a `Pattern` therefore yields the same sorted events as
/// [`ChainSolution::surface`], while folds can still reduce parent groups back
/// through the selected elaboration structure.
#[must_use]
pub fn to_hierarchy(chain: &ChainSolution) -> FreeHierarchy<MidiEvent> {
    let Some(finest) = chain.levels.last() else {
        return FreeHierarchy::node("refinement", Vec::new());
    };

    let mut slots = slot_events(finest)
        .into_iter()
        .map(|(id, event)| (id, FreeHierarchy::leaf(event)))
        .collect::<BTreeMap<_, _>>();

    for level_index in (1..chain.levels.len()).rev() {
        let level = &chain.levels[level_index];
        let parent_level = &chain.levels[level_index - 1];
        let parent_events = slot_events(parent_level);
        let mut parents = BTreeMap::new();
        for parent_id in template_slot_ids(&parent_level.template) {
            let child_ids = level
                .parent_children
                .get(&parent_id)
                .cloned()
                .unwrap_or_default();
            let children = child_ids
                .iter()
                .filter_map(|child_id| slots.remove(child_id))
                .collect::<Vec<_>>();
            let shaped = level.elaborations.get(&parent_id).map_or_else(
                || FreeHierarchy::node("explicit", children.clone()),
                |shape| hierarchy_from_shape(shape, &children),
            );
            parents.insert(
                parent_id.clone(),
                FreeHierarchy::node(
                    parent_events.get(&parent_id).map_or_else(
                        || format!("level={level_index}:parent-slot={parent_id}"),
                        |event| parent_node_label(level_index, &parent_id, *event),
                    ),
                    vec![shaped],
                ),
            );
        }
        // Explicit non-root levels have no elaboration map. Retain their
        // surface as an explicit structural child instead of discarding it.
        if parents
            .values()
            .all(|parent| neume_hierarchy::leaf_count(parent) == 0)
            && !slots.is_empty()
        {
            let remaining = slots.into_values().collect();
            if let Some(first_parent) = parents.values_mut().next() {
                *first_parent =
                    FreeHierarchy::node(format!("level={level_index}:explicit"), remaining);
            }
        }
        slots = parents;
    }

    let root = &chain.levels[0];
    let voices = root
        .template
        .voices
        .iter()
        .map(|voice| {
            let children = (0..voice.slots.len())
                .filter_map(|slot| slots.remove(&ParentSlotId::new(&voice.name, slot)))
                .collect();
            FreeHierarchy::node(format!("voice={}", voice.name), children)
        })
        .collect();
    FreeHierarchy::node("refinement", voices)
}

fn parent_node_label(level: usize, id: &ParentSlotId, event: MidiEvent) -> String {
    format!(
        "level={level}:parent-slot={id};event={},{},{},{},{}",
        event.start_tick(),
        event.duration_ticks(),
        event.pitch(),
        event.velocity(),
        event.channel()
    )
}

/// Flatten a generated hierarchy through `neume-hierarchy::events` and the
/// canonical `Pattern::from_events` constructor.
#[must_use]
pub fn flatten_hierarchy(
    hierarchy: &FreeHierarchy<MidiEvent>,
    name: impl Into<String>,
) -> Pattern<MidiEvent> {
    Pattern::from_events(neume_hierarchy::events(hierarchy), name)
}

struct MaterializedLevel {
    csp: ScoreCsp,
    child_to_parent: BTreeMap<VarId, ParentSlotId>,
    parent_children: BTreeMap<ParentSlotId, Vec<ParentSlotId>>,
    elaborations: BTreeMap<ParentSlotId, Tree>,
}

struct ElaboratedTemplate {
    template: PatternTemplate,
    child_to_parent: BTreeMap<VarId, ParentSlotId>,
    parent_children: BTreeMap<ParentSlotId, Vec<ParentSlotId>>,
}

#[derive(Clone)]
struct ParentFact {
    id: ParentSlotId,
    tick: Ticks,
    duration: Ticks,
    pitch: u16,
    velocity: u8,
    channel: u8,
}

fn solve_first_chain_owned(
    problem: &RefinementProblem,
    harmonic: Option<&dyn HarmonicContext>,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> Result<ChainSolution, RefineError> {
    let Some(root) = problem.levels.first() else {
        return Err(RefineError::EmptyChain);
    };
    let TemplateSource::Explicit(template) = &root.template else {
        return Err(RefineError::ElaboratedRoot);
    };
    let root_csp = build_csp(
        template,
        &root.constraints,
        0,
        harmonic,
        rhythm,
        &BTreeMap::new(),
    )?;
    let mut last_failure = None;
    let mut locality: Option<(Assignment, BTreeSet<ParentSlotId>)> = None;
    let solution = Engine::find_map(&root_csp, &root.plan, rhythm, |assignment| {
        if let Some((anchor, blame)) = &locality
            && !same_outside_blame(template, anchor, &assignment, blame)
        {
            return None;
        }
        let attempted_assignment = assignment.clone();
        let root_solution = LevelSolution {
            pattern: root_csp.realize(&assignment),
            assignment,
            template: template.clone(),
            parent_groups: BTreeMap::new(),
            parent_children: BTreeMap::new(),
            elaborations: BTreeMap::new(),
        };
        match descend_first(
            problem,
            1,
            vec![root_solution],
            harmonic,
            rhythm,
            bindings,
            rules,
        ) {
            Ok(solution) => Some(solution),
            Err(error) => {
                if let Some(blame) = error_blame(&error)
                    && locality.is_none()
                {
                    locality = Some((attempted_assignment, blame.clone()));
                }
                last_failure = Some(error);
                None
            }
        }
    })
    .map_err(|source| RefineError::Search { level: 0, source })?;

    solution.ok_or_else(|| {
        last_failure.unwrap_or(RefineError::Inconsistent {
            level: 0,
            blame: BTreeSet::new(),
            redecided: BTreeSet::new(),
        })
    })
}

#[allow(clippy::too_many_arguments)]
fn descend_first(
    problem: &RefinementProblem,
    level_index: usize,
    solved: Vec<LevelSolution>,
    harmonic: Option<&dyn HarmonicContext>,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> Result<ChainSolution, RefineError> {
    if level_index == problem.levels.len() {
        return Ok(ChainSolution { levels: solved });
    }
    let parent = solved.last().expect("root solution is retained");
    let facts = parent_facts(&parent.template, &parent.assignment)?;
    let level = &problem.levels[level_index];
    let materializations = materialize_level(
        &parent.assignment,
        &facts,
        level,
        level_index,
        harmonic,
        rhythm,
        bindings,
        rules,
    )?;
    let mut last_failure = None;
    for materialized in materializations {
        let mut locality: Option<(Assignment, BTreeSet<ParentSlotId>)> = None;
        let template = materialized.csp.template().clone();
        let solution = Engine::find_map(&materialized.csp, &level.plan, rhythm, |assignment| {
            if let Some((anchor, blame)) = &locality
                && !same_outside_blame(&template, anchor, &assignment, blame)
            {
                return None;
            }
            let attempted_assignment = assignment.clone();
            let mut branch = solved.clone();
            branch.push(LevelSolution {
                pattern: materialized.csp.realize(&assignment),
                parent_groups: group_events(&template, &assignment, &materialized.child_to_parent),
                assignment,
                template: template.clone(),
                parent_children: materialized.parent_children.clone(),
                elaborations: materialized.elaborations.clone(),
            });
            match descend_first(
                problem,
                level_index + 1,
                branch,
                harmonic,
                rhythm,
                bindings,
                rules,
            ) {
                Ok(solution) => Some(solution),
                Err(error) => {
                    if let Some(blame) = error_blame(&error)
                        && locality.is_none()
                    {
                        locality = Some((attempted_assignment, blame.clone()));
                    }
                    last_failure = Some(error);
                    None
                }
            }
        })
        .map_err(|source| RefineError::Search {
            level: level_index,
            source,
        })?;
        if let Some(solution) = solution {
            return Ok(solution);
        }
    }
    Err(last_failure.unwrap_or(RefineError::Inconsistent {
        level: level_index,
        blame: BTreeSet::new(),
        redecided: BTreeSet::new(),
    }))
}

fn solve_chain_owned(
    problem: &RefinementProblem,
    harmonic: Option<&dyn HarmonicContext>,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> Result<Vec<Result<ChainSolution, RefineError>>, RefineError> {
    let Some(root) = problem.levels.first() else {
        return Err(RefineError::EmptyChain);
    };
    let TemplateSource::Explicit(template) = &root.template else {
        return Err(RefineError::ElaboratedRoot);
    };
    let root_csp = build_csp(
        template,
        &root.constraints,
        0,
        harmonic,
        rhythm,
        &BTreeMap::new(),
    )?;
    let assignments = Engine::new(&root_csp, &root.plan, rhythm)
        .map_err(|source| RefineError::Search { level: 0, source })?
        .collect::<Vec<_>>();
    if assignments.is_empty() {
        return Ok(vec![Err(RefineError::Inconsistent {
            level: 0,
            blame: BTreeSet::new(),
            redecided: BTreeSet::new(),
        })]);
    }

    let mut successes = Vec::new();
    let mut last_failure = None;
    let mut locality: Option<(Assignment, BTreeSet<ParentSlotId>)> = None;
    for assignment in assignments {
        if let Some((anchor, blame)) = &locality
            && !same_outside_blame(template, anchor, &assignment, blame)
        {
            continue;
        }
        let attempted_assignment = assignment.clone();
        let pattern = root_csp.realize(&assignment);
        let root_solution = LevelSolution {
            assignment,
            template: template.clone(),
            pattern,
            parent_groups: BTreeMap::new(),
            parent_children: BTreeMap::new(),
            elaborations: BTreeMap::new(),
        };
        match descend(
            problem,
            1,
            vec![root_solution],
            harmonic,
            rhythm,
            bindings,
            rules,
        ) {
            Ok(mut found) => successes.append(&mut found),
            Err(error) => {
                if let Some(blame) = error_blame(&error)
                    && locality.is_none()
                {
                    locality = Some((attempted_assignment, blame.clone()));
                }
                last_failure = Some(error);
            }
        }
    }
    if successes.is_empty() {
        Ok(vec![Err(last_failure.unwrap_or(
            RefineError::Inconsistent {
                level: 1,
                blame: BTreeSet::new(),
                redecided: BTreeSet::new(),
            },
        ))])
    } else {
        Ok(successes.into_iter().map(Ok).collect())
    }
}

#[allow(clippy::too_many_arguments)]
fn descend(
    problem: &RefinementProblem,
    level_index: usize,
    solved: Vec<LevelSolution>,
    harmonic: Option<&dyn HarmonicContext>,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> Result<Vec<ChainSolution>, RefineError> {
    if level_index == problem.levels.len() {
        return Ok(vec![ChainSolution { levels: solved }]);
    }
    let parent = solved.last().expect("root solution is retained");
    let facts = parent_facts(&parent.template, &parent.assignment)?;
    let level = &problem.levels[level_index];
    let materializations = materialize_level(
        &parent.assignment,
        &facts,
        level,
        level_index,
        harmonic,
        rhythm,
        bindings,
        rules,
    )?;
    let mut out = Vec::new();
    let mut last_failure = None;
    for materialized in materializations {
        let assignments = Engine::new(&materialized.csp, &level.plan, rhythm)
            .map_err(|source| RefineError::Search {
                level: level_index,
                source,
            })?
            .collect::<Vec<_>>();
        if assignments.is_empty() {
            let blame = materialized
                .child_to_parent
                .values()
                .cloned()
                .collect::<BTreeSet<_>>();
            last_failure = Some(RefineError::Inconsistent {
                level: level_index,
                redecided: blame.clone(),
                blame,
            });
            continue;
        }
        let mut locality: Option<(Assignment, BTreeSet<ParentSlotId>)> = None;
        let template = materialized.csp.template().clone();
        for assignment in assignments {
            if let Some((anchor, blame)) = &locality
                && !same_outside_blame(&template, anchor, &assignment, blame)
            {
                continue;
            }
            let attempted_assignment = assignment.clone();
            let pattern = materialized.csp.realize(&assignment);
            let groups = group_events(&template, &assignment, &materialized.child_to_parent);
            let mut branch = solved.clone();
            branch.push(LevelSolution {
                assignment,
                template: template.clone(),
                pattern,
                parent_groups: groups,
                parent_children: materialized.parent_children.clone(),
                elaborations: materialized.elaborations.clone(),
            });
            match descend(
                problem,
                level_index + 1,
                branch,
                harmonic,
                rhythm,
                bindings,
                rules,
            ) {
                Ok(mut solutions) => out.append(&mut solutions),
                Err(error) => {
                    if let Some(blame) = error_blame(&error)
                        && locality.is_none()
                    {
                        locality = Some((attempted_assignment, blame.clone()));
                    }
                    last_failure = Some(error);
                }
            }
        }
    }
    if out.is_empty() {
        Err(last_failure.unwrap_or(RefineError::Inconsistent {
            level: level_index,
            blame: BTreeSet::new(),
            redecided: BTreeSet::new(),
        }))
    } else {
        Ok(out)
    }
}

#[allow(clippy::too_many_arguments)]
fn materialize_level(
    _parent: &Assignment,
    facts: &[ParentFact],
    level: &LevelSpec,
    level_index: usize,
    harmonic: Option<&dyn HarmonicContext>,
    rhythm: &dyn RhythmicContext,
    bindings: &InterfaceBindingRegistry,
    rules: &ElaborationRuleRegistry,
) -> Result<Vec<MaterializedLevel>, RefineError> {
    match &level.template {
        TemplateSource::Explicit(template) => Ok(vec![MaterializedLevel {
            csp: build_csp(
                template,
                &level.constraints,
                level_index,
                harmonic,
                rhythm,
                &BTreeMap::new(),
            )?,
            child_to_parent: BTreeMap::new(),
            parent_children: BTreeMap::new(),
            elaborations: BTreeMap::new(),
        }]),
        TemplateSource::Elaborate {
            shapes,
            per_parent_slot,
        } => {
            let rule = rules
                .get(per_parent_slot)
                .ok_or_else(|| RefineError::UnknownElaboration(per_parent_slot.clone()))?;
            let binding = bindings
                .get(&rule.interface)
                .ok_or_else(|| RefineError::UnknownInterface(rule.interface.clone()))?;
            let choices = shapes.admissible_shapes(&rule.arity_domain);
            if choices.is_empty() {
                return Err(RefineError::NoAdmissibleShape {
                    max_depth: shapes.max_depth,
                });
            }

            // Validate composition with explicit headroom instead of assuming
            // the enumerated carrier is closed under substitution.
            for shape in &choices {
                let inners = vec![Tree::Hole; shape.arity()];
                let _ = shapes.substitute(shape, &inners)?;
            }

            // A level-wide shape branch applies the same candidate operation
            // independently at every parent slot. This keeps generated
            // `VarId` scopes stable within a branch (so a constraint cannot
            // silently migrate to another parent when arities differ) while
            // still searching every admitted temporal-media alternative.
            let selections = choices
                .into_iter()
                .map(|shape| {
                    facts
                        .iter()
                        .map(|fact| (fact.id.clone(), shape.clone()))
                        .collect::<BTreeMap<_, _>>()
                })
                .collect::<Vec<_>>();

            let mut candidates = Vec::new();
            let mut representative_error = None;
            for elaborations in selections {
                match materialize_elaboration(
                    facts,
                    &elaborations,
                    binding.as_ref(),
                    &level.constraints,
                    level_index,
                    harmonic,
                    rhythm,
                ) {
                    Ok(candidate) => candidates.push(candidate),
                    Err(error) => {
                        let current_has_blame = representative_error
                            .as_ref()
                            .and_then(error_blame)
                            .is_some_and(|blame| !blame.is_empty());
                        let new_has_blame =
                            error_blame(&error).is_some_and(|blame| !blame.is_empty());
                        if representative_error.is_none() || (!current_has_blame && new_has_blame) {
                            representative_error = Some(error);
                        }
                    }
                }
            }
            if candidates.is_empty() {
                Err(
                    representative_error.unwrap_or(RefineError::NoAdmissibleShape {
                        max_depth: shapes.max_depth,
                    }),
                )
            } else {
                Ok(candidates)
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn materialize_elaboration(
    facts: &[ParentFact],
    elaborations: &BTreeMap<ParentSlotId, Tree>,
    binding: &dyn crate::InterfaceBinding,
    constraints: &[ConstraintInstance],
    level_index: usize,
    harmonic: Option<&dyn HarmonicContext>,
    rhythm: &dyn RhythmicContext,
) -> Result<MaterializedLevel, RefineError> {
    let ElaboratedTemplate {
        template,
        child_to_parent: groups,
        parent_children,
    } = elaborated_template(facts, elaborations)?;
    let mut csp =
        csp_from_template(&template, harmonic, rhythm).map_err(|source| RefineError::Post {
            level: level_index,
            source,
            blame: BTreeSet::new(),
        })?;
    for fact in facts {
        let children = groups
            .iter()
            .filter_map(|(child, parent)| (parent == &fact.id).then_some(*child))
            .collect::<Vec<_>>();
        for constraint in binding.constraints(fact.pitch, &children) {
            csp.post(constraint).map_err(|source| RefineError::Post {
                level: level_index,
                source,
                blame: BTreeSet::from([fact.id.clone()]),
            })?;
        }
    }
    for constraint in constraints {
        let scope = constraint_scope(constraint);
        let blame = scope
            .iter()
            .filter_map(|var| groups.get(var).cloned())
            .collect::<BTreeSet<_>>();
        csp.post(clone_constraint(constraint))
            .map_err(|source| RefineError::Post {
                level: level_index,
                source,
                blame,
            })?;
    }
    Ok(MaterializedLevel {
        csp,
        child_to_parent: groups,
        parent_children,
        elaborations: elaborations.clone(),
    })
}

fn build_csp(
    template: &PatternTemplate,
    constraints: &[ConstraintInstance],
    level: usize,
    harmonic: Option<&dyn HarmonicContext>,
    rhythm: &dyn RhythmicContext,
    groups: &BTreeMap<VarId, ParentSlotId>,
) -> Result<ScoreCsp, RefineError> {
    let mut csp =
        csp_from_template(template, harmonic, rhythm).map_err(|source| RefineError::Post {
            level,
            source,
            blame: BTreeSet::new(),
        })?;
    for constraint in constraints {
        let blame = constraint_scope(constraint)
            .iter()
            .filter_map(|var| groups.get(var).cloned())
            .collect();
        csp.post(clone_constraint(constraint))
            .map_err(|source| RefineError::Post {
                level,
                source,
                blame,
            })?;
    }
    Ok(csp)
}

fn csp_from_template(
    template: &PatternTemplate,
    harmonic: Option<&dyn HarmonicContext>,
    rhythm: &dyn RhythmicContext,
) -> Result<ScoreCsp, PostError> {
    harmonic.map_or_else(
        || ScoreCsp::from_template_domains(template, rhythm),
        |context| ScoreCsp::from_template(template, context, rhythm),
    )
}

fn elaborated_template(
    facts: &[ParentFact],
    elaborations: &BTreeMap<ParentSlotId, Tree>,
) -> Result<ElaboratedTemplate, RefineError> {
    let mut variables = Vec::new();
    let mut voices: BTreeMap<String, VoiceTemplate> = BTreeMap::new();
    let mut groups = BTreeMap::new();
    let mut parent_children = BTreeMap::new();
    let mut duration_table = Vec::new();
    for fact in facts {
        if fact.pitch > 127 {
            return Err(RefineError::InvalidParentPitch {
                slot: fact.id.clone(),
                value: fact.pitch,
            });
        }
        let shape = elaborations
            .get(&fact.id)
            .expect("every parent receives a shape selection");
        let mut spans = Vec::with_capacity(shape.arity());
        collect_shape_spans(
            shape,
            TickRange::new(fact.tick, fact.tick.saturating_add(fact.duration)),
            &mut spans,
        );
        let voice = voices
            .entry(fact.id.voice.clone())
            .or_insert_with(|| VoiceTemplate {
                name: fact.id.voice.clone(),
                channel: fact.channel,
                slots: Vec::new(),
            });
        let mut child_ids = Vec::with_capacity(spans.len());
        for child_span in spans {
            let id = VarId(variables.len());
            variables.push(VarSpec::new(id, FieldKind::Pitch, 0..=127));
            groups.insert(id, fact.id.clone());
            let child_id = ParentSlotId::new(&voice.name, voice.slots.len());
            child_ids.push(child_id);
            let child_duration = child_span.length();
            let duration_index = duration_table
                .iter()
                .position(|duration| *duration == child_duration)
                .unwrap_or_else(|| {
                    duration_table.push(child_duration);
                    duration_table.len() - 1
                });
            voice.slots.push(Slot::new(
                child_span.start,
                SlotValue::Var(id),
                SlotValue::Fixed(u16::try_from(duration_index).unwrap_or(u16::MAX)),
                SlotValue::Fixed(u16::from(fact.velocity)),
            ));
        }
        parent_children.insert(fact.id.clone(), child_ids);
    }
    Ok(ElaboratedTemplate {
        template: PatternTemplate::new(
            "refined",
            voices.into_values().collect(),
            variables,
            duration_table,
        ),
        child_to_parent: groups,
        parent_children,
    })
}

fn collect_shape_spans(shape: &Tree, span: TickRange, out: &mut Vec<TickRange>) {
    match shape {
        Tree::Hole => out.push(span),
        Tree::Seq(left, right) => {
            let weights = [
                u32::try_from(left.arity()).unwrap_or(u32::MAX),
                u32::try_from(right.arity()).unwrap_or(u32::MAX),
            ];
            let allocated = allocate_weighted_spans(span, &weights);
            collect_shape_spans(left, allocated[0], out);
            collect_shape_spans(right, allocated[1], out);
        }
        Tree::Par(left, right) => {
            collect_shape_spans(left, span, out);
            collect_shape_spans(right, span, out);
        }
        Tree::LeafA | Tree::LeafB | Tree::LeafC => {
            debug_assert!(false, "ShapeEnum never emits closed leaves");
        }
    }
}

fn parent_facts(
    template: &PatternTemplate,
    assignment: &Assignment,
) -> Result<Vec<ParentFact>, RefineError> {
    let mut facts = Vec::new();
    for voice in &template.voices {
        for (slot_index, slot) in voice.slots.iter().enumerate() {
            let id = ParentSlotId::new(&voice.name, slot_index);
            let pitch = resolve(slot.fields[0], assignment);
            if pitch > 127 {
                return Err(RefineError::InvalidParentPitch {
                    slot: id,
                    value: pitch,
                });
            }
            let duration_index = usize::from(resolve(slot.fields[1], assignment));
            let duration = template
                .duration_table
                .get(duration_index)
                .copied()
                .unwrap_or(1);
            let velocity = resolve(slot.fields[2], assignment).clamp(1, 127) as u8;
            facts.push(ParentFact {
                id,
                tick: slot.tick,
                duration,
                pitch,
                velocity,
                channel: voice.channel,
            });
        }
    }
    Ok(facts)
}

fn synthetic_parent_facts(assignment: &Assignment) -> Result<Vec<ParentFact>, RefineError> {
    assignment
        .iter()
        .enumerate()
        .map(|(slot, (_, value))| {
            let id = ParentSlotId::new("parent", slot);
            if *value > 127 {
                return Err(RefineError::InvalidParentPitch {
                    slot: id,
                    value: *value,
                });
            }
            Ok(ParentFact {
                id,
                tick: i64::try_from(slot).unwrap_or(i64::MAX).saturating_mul(480),
                duration: 480,
                pitch: *value,
                velocity: 96,
                channel: 0,
            })
        })
        .collect()
}

fn group_events(
    template: &PatternTemplate,
    assignment: &Assignment,
    mapping: &BTreeMap<VarId, ParentSlotId>,
) -> BTreeMap<ParentSlotId, Vec<MidiEvent>> {
    let mut out = BTreeMap::new();
    for voice in &template.voices {
        for slot in &voice.slots {
            let SlotValue::Var(pitch_var) = slot.fields[0] else {
                continue;
            };
            let Some(parent) = mapping.get(&pitch_var) else {
                continue;
            };
            let duration =
                template.duration_table[usize::from(resolve(slot.fields[1], assignment))];
            let event = MidiEvent::new(
                slot.tick,
                duration,
                resolve(slot.fields[0], assignment) as u8,
                resolve(slot.fields[2], assignment) as u8,
                voice.channel,
            )
            .expect("solved generated template is valid");
            out.entry(parent.clone())
                .or_insert_with(Vec::new)
                .push(event);
        }
    }
    out
}

fn template_slot_ids(template: &PatternTemplate) -> Vec<ParentSlotId> {
    template
        .voices
        .iter()
        .flat_map(|voice| (0..voice.slots.len()).map(|slot| ParentSlotId::new(&voice.name, slot)))
        .collect()
}

fn slot_events(level: &LevelSolution) -> BTreeMap<ParentSlotId, MidiEvent> {
    level
        .template
        .voices
        .iter()
        .flat_map(|voice| {
            voice.slots.iter().enumerate().map(|(slot_index, slot)| {
                let duration = level.template.duration_table
                    [usize::from(resolve(slot.fields[1], &level.assignment))];
                let event = MidiEvent::new(
                    slot.tick,
                    duration,
                    resolve(slot.fields[0], &level.assignment) as u8,
                    resolve(slot.fields[2], &level.assignment) as u8,
                    voice.channel,
                )
                .expect("a solved level contains valid MIDI events");
                (ParentSlotId::new(&voice.name, slot_index), event)
            })
        })
        .collect()
}

fn hierarchy_from_shape(
    shape: &Tree,
    children: &[FreeHierarchy<MidiEvent>],
) -> FreeHierarchy<MidiEvent> {
    fn build(
        shape: &Tree,
        children: &[FreeHierarchy<MidiEvent>],
        next: &mut usize,
    ) -> FreeHierarchy<MidiEvent> {
        match shape {
            Tree::Hole => {
                let child = children
                    .get(*next)
                    .cloned()
                    .unwrap_or_else(|| FreeHierarchy::node("missing-hole", Vec::new()));
                *next += 1;
                child
            }
            Tree::Seq(left, right) => FreeHierarchy::node(
                "seq",
                vec![build(left, children, next), build(right, children, next)],
            ),
            Tree::Par(left, right) => FreeHierarchy::node(
                "par",
                vec![build(left, children, next), build(right, children, next)],
            ),
            Tree::LeafA | Tree::LeafB | Tree::LeafC => {
                FreeHierarchy::node("closed-leaf", Vec::new())
            }
        }
    }

    let mut next = 0;
    let hierarchy = build(shape, children, &mut next);
    debug_assert_eq!(next, children.len());
    hierarchy
}

fn same_outside_blame(
    template: &PatternTemplate,
    left: &Assignment,
    right: &Assignment,
    blame: &BTreeSet<ParentSlotId>,
) -> bool {
    template.voices.iter().all(|voice| {
        voice.slots.iter().enumerate().all(|(slot_index, slot)| {
            let id = ParentSlotId::new(&voice.name, slot_index);
            blame.contains(&id)
                || match slot.fields[0] {
                    SlotValue::Fixed(_) => true,
                    SlotValue::Var(var) => left.get(&var) == right.get(&var),
                }
        })
    })
}

fn error_blame(error: &RefineError) -> Option<&BTreeSet<ParentSlotId>> {
    match error {
        RefineError::Post { blame, .. } | RefineError::Inconsistent { blame, .. } => Some(blame),
        _ => None,
    }
}

fn constraint_scope(constraint: &ConstraintInstance) -> Vec<VarId> {
    match constraint {
        ConstraintInstance::AllDifferent { vars, .. }
        | ConstraintInstance::AllowedTable { vars, .. } => vars.clone(),
        ConstraintInstance::LinearInterval { left, right, .. } => vec![*left, *right],
        ConstraintInstance::TableWindow { cells, .. } => cells
            .iter()
            .filter_map(|cell| match cell.pitch {
                SlotValue::Var(var) => Some(var),
                SlotValue::Fixed(_) => None,
            })
            .collect(),
        ConstraintInstance::Element { degree, pitch, .. } => vec![*degree, *pitch],
    }
}

fn clone_constraint(constraint: &ConstraintInstance) -> ConstraintInstance {
    match constraint {
        ConstraintInstance::AllDifferent {
            vars,
            pitch_classes_12,
        } => ConstraintInstance::AllDifferent {
            vars: vars.clone(),
            pitch_classes_12: *pitch_classes_12,
        },
        ConstraintInstance::LinearInterval {
            left,
            right,
            min,
            max,
            absolute,
        } => ConstraintInstance::LinearInterval {
            left: *left,
            right: *right,
            min: *min,
            max: *max,
            absolute: *absolute,
        },
        ConstraintInstance::AllowedTable { vars, tuples } => ConstraintInstance::AllowedTable {
            vars: vars.clone(),
            tuples: tuples.clone(),
        },
        ConstraintInstance::TableWindow { rules, cells } => ConstraintInstance::TableWindow {
            rules: rules.clone(),
            cells: cells.clone(),
        },
        ConstraintInstance::Element {
            degree,
            pitch,
            table,
        } => ConstraintInstance::Element {
            degree: *degree,
            pitch: *pitch,
            table: table.clone(),
        },
    }
}

fn resolve(value: SlotValue, assignment: &Assignment) -> u16 {
    match value {
        SlotValue::Fixed(value) => value,
        SlotValue::Var(var) => assignment[&var],
    }
}

fn internal_node_count(tree: &Tree) -> usize {
    match tree {
        Tree::Hole | Tree::LeafA | Tree::LeafB | Tree::LeafC => 0,
        Tree::Seq(left, right) | Tree::Par(left, right) => {
            1 + internal_node_count(left) + internal_node_count(right)
        }
    }
}

struct FlatRhythm;

impl RhythmicContext for FlatRhythm {
    fn name(&self) -> &'static str {
        "flat refinement"
    }

    fn strong_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks> {
        (start_tick < end_tick)
            .then_some(start_tick)
            .into_iter()
            .collect()
    }

    fn weak_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
        Vec::new()
    }

    fn metric_weight(&self, _tick: Ticks) -> f64 {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_template(first_domain: impl IntoIterator<Item = u16>) -> PatternTemplate {
        PatternTemplate::new(
            "skeleton",
            vec![VoiceTemplate::new(
                "voice",
                vec![
                    Slot::new(
                        0,
                        SlotValue::Var(VarId(0)),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(96),
                    ),
                    Slot::new(
                        480,
                        SlotValue::Var(VarId(1)),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(96),
                    ),
                ],
            )],
            vec![
                VarSpec::new(VarId(0), FieldKind::Pitch, first_domain),
                VarSpec::new(VarId(1), FieldKind::Pitch, [67]),
            ],
            vec![480],
        )
    }

    fn two_level(
        first_domain: impl IntoIterator<Item = u16>,
        surface_constraints: Vec<ConstraintInstance>,
    ) -> RefinementProblem {
        RefinementProblem {
            levels: vec![
                LevelSpec::new(
                    TemplateSource::Explicit(root_template(first_domain)),
                    Vec::new(),
                    SearchPlan::default(),
                ),
                LevelSpec::new(
                    TemplateSource::Elaborate {
                        shapes: ShapeEnum::new(1),
                        per_parent_slot: ElaborationRuleId::from("first_child_equal"),
                    },
                    surface_constraints,
                    SearchPlan::default(),
                ),
            ],
        }
    }

    fn one_parent_problem() -> RefinementProblem {
        let root = PatternTemplate::new(
            "one-parent",
            vec![VoiceTemplate::new(
                "voice",
                vec![Slot::new(
                    0,
                    SlotValue::Fixed(60),
                    SlotValue::Fixed(0),
                    SlotValue::Fixed(96),
                )],
            )],
            Vec::new(),
            vec![480],
        );
        RefinementProblem {
            levels: vec![
                LevelSpec::new(
                    TemplateSource::Explicit(root),
                    Vec::new(),
                    SearchPlan::default(),
                ),
                LevelSpec::new(
                    TemplateSource::Elaborate {
                        shapes: ShapeEnum::new(1),
                        per_parent_slot: ElaborationRuleId::from("equal"),
                    },
                    Vec::new(),
                    SearchPlan::default(),
                ),
            ],
        }
    }

    fn one_parent_varied_problem() -> RefinementProblem {
        let mut problem = one_parent_problem();
        problem.levels[1].template = TemplateSource::Elaborate {
            shapes: ShapeEnum::new(1),
            per_parent_slot: ElaborationRuleId::from("first_child_equal"),
        };
        problem
    }

    #[test]
    fn shape_enumeration_is_normal_idempotent_and_arity_is_hole_count() {
        for depth in 0..=4 {
            for shape in ShapeEnum::new(depth).shapes() {
                assert_eq!(shape.clone().normalize(), shape);
                assert_eq!(shape.arity(), hole_count(&shape));
            }
        }
    }

    #[test]
    fn substitution_is_re_normalized_and_checks_arity() {
        let shapes = ShapeEnum::new(2);
        let shape = shapes
            .shapes()
            .into_iter()
            .find(|shape| shape.arity() == 3)
            .unwrap();
        let result = shapes
            .substitute(&shape, &[Tree::LeafC, Tree::LeafA, Tree::LeafB])
            .unwrap();
        assert_eq!(result.clone().normalize(), result);
        assert!(matches!(
            shapes.substitute(&shape, &[Tree::LeafA]),
            Err(RefineError::ShapeArity { .. })
        ));
    }

    #[test]
    fn refine_posts_first_child_interface_equality() {
        let parent = Assignment::from([(VarId(0), 60), (VarId(1), 67)]);
        let level = LevelSpec::new(
            TemplateSource::Elaborate {
                shapes: ShapeEnum::new(1),
                per_parent_slot: ElaborationRuleId::from("first_child_equal"),
            },
            Vec::new(),
            SearchPlan::default(),
        );
        let csp = refine(&parent, &level).unwrap();
        for solution in csp.solve() {
            assert_eq!(solution[&VarId(0)], 60);
            assert_eq!(solution[&VarId(2)], 67);
        }
    }

    #[test]
    fn chain_searches_every_admissible_shape_instead_of_one_max_arity_shape() {
        let problem = one_parent_varied_problem();
        let solutions = solve_chain(&problem)
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        let shapes = solutions
            .iter()
            .map(|solution| {
                format!(
                    "{:?}",
                    solution.levels[1].elaborations[&ParentSlotId::new("voice", 0)]
                )
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(shapes.len(), 3, "Hole, normalized Seq, and normalized Par");
        assert_eq!(
            solutions
                .iter()
                .map(|solution| {
                    solution.levels[1].elaborations[&ParentSlotId::new("voice", 0)].arity()
                })
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([1, 2])
        );

        let spans = solutions
            .iter()
            .filter(|solution| {
                solution.levels[1].elaborations[&ParentSlotId::new("voice", 0)].arity() == 2
            })
            .map(|solution| {
                solution
                    .surface()
                    .unwrap()
                    .events()
                    .iter()
                    .map(|event| (event.start_tick(), event.duration_ticks()))
                    .collect::<Vec<_>>()
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            spans,
            BTreeSet::from([vec![(0, 240), (240, 240)], vec![(0, 480), (0, 480)]]),
            "Seq partitions time while Par shares the parent span"
        );
    }

    #[test]
    fn conflict_locality_only_redecides_the_blamed_parent_slot() {
        let problem = two_level(
            [60, 61],
            vec![
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(0)],
                    tuples: vec![vec![61]],
                },
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(1)],
                    tuples: vec![vec![61]],
                },
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(3)],
                    tuples: vec![vec![67]],
                },
            ],
        );
        let solution = solve_chain(&problem).next().unwrap().unwrap();
        assert_eq!(solution.levels[0].assignment[&VarId(0)], 61);
        assert_eq!(solution.levels[0].assignment[&VarId(1)], 67);
    }

    #[test]
    fn first_chain_matches_exhaustive_order_and_backtracks_across_descendants() {
        let problem = two_level(
            [60, 61],
            vec![
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(0)],
                    tuples: vec![vec![61]],
                },
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(1)],
                    tuples: vec![vec![61]],
                },
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(3)],
                    tuples: vec![vec![67]],
                },
            ],
        );
        let exhaustive = solve_chain(&problem).next().unwrap().unwrap();
        let first = solve_first_chain(&problem).unwrap();
        assert_eq!(first.levels[0].assignment, exhaustive.levels[0].assignment);
        assert_eq!(first.levels[1].assignment, exhaustive.levels[1].assignment);
    }

    #[test]
    fn conflict_locality_propagates_across_three_levels() {
        let mut problem = two_level(
            [60, 61],
            vec![
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(1)],
                    tuples: vec![vec![60]],
                },
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(3)],
                    tuples: vec![vec![67]],
                },
            ],
        );
        problem.levels.push(LevelSpec::new(
            TemplateSource::Elaborate {
                shapes: ShapeEnum::new(0),
                per_parent_slot: ElaborationRuleId::from("equal"),
            },
            vec![ConstraintInstance::AllowedTable {
                vars: vec![VarId(0)],
                tuples: vec![vec![61]],
            }],
            SearchPlan::default(),
        ));
        let solution = solve_chain(&problem).next().unwrap().unwrap();
        assert_eq!(solution.levels[0].assignment[&VarId(0)], 61);
        assert_eq!(solution.levels[0].assignment[&VarId(1)], 67);
        assert_eq!(solution.levels.len(), 3);
    }

    #[test]
    fn hierarchy_flattening_matches_direct_surface_realization() {
        let problem = one_parent_problem();
        let solution = solve_chain(&problem).next().unwrap().unwrap();
        let hierarchy = to_hierarchy(&solution);
        let flattened = flatten_hierarchy(&hierarchy, "surface");
        assert_eq!(flattened.events(), solution.surface().unwrap().events(),);
    }

    #[test]
    fn hierarchy_retains_parent_groups_and_folds_to_exact_parent_skeleton() {
        for solution in solve_chain(&one_parent_varied_problem()).map(Result::unwrap) {
            let hierarchy = to_hierarchy(&solution);
            let reconstructed = hierarchy.fold(&|event| vec![*event], &|label, children| {
                if let Some(encoded) = label.split(";event=").nth(1) {
                    let fields = encoded
                        .split(',')
                        .map(|field| field.parse::<i64>().unwrap())
                        .collect::<Vec<_>>();
                    return vec![
                        MidiEvent::new(
                            fields[0],
                            fields[1],
                            fields[2] as u8,
                            fields[3] as u8,
                            fields[4] as u8,
                        )
                        .unwrap(),
                    ];
                }
                children.into_iter().flatten().collect()
            });
            assert_eq!(
                reconstructed,
                solution.levels[0].pattern.events(),
                "the parent-slot node carries an exact reduction target"
            );
            assert_eq!(
                flatten_hierarchy(&hierarchy, "surface").events(),
                solution.surface().unwrap().events(),
                "ordinary event reduction still returns only the finest leaves"
            );
            assert_eq!(
                hierarchy.fold(&|_| 0, &|label, children| {
                    usize::from(label.contains("parent-slot=voice[0]"))
                        + children.into_iter().sum::<usize>()
                }),
                1,
                "the stable parent group is represented once"
            );
        }
    }

    #[test]
    fn fold_of_first_children_recovers_parent_interface_pitches() {
        let problem = one_parent_problem();
        let solution = solve_chain(&problem).next().unwrap().unwrap();
        let surface = &solution.levels[1];
        let recovered = surface
            .parent_groups
            .values()
            .map(|children| {
                let hierarchy = FreeHierarchy::node(
                    "parent-slot",
                    children.iter().copied().map(FreeHierarchy::leaf).collect(),
                );
                hierarchy.fold(&|event| Some(event.pitch()), &|_, children| {
                    children.into_iter().flatten().next()
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(recovered, vec![Some(60)]);
    }

    #[test]
    fn incompatible_surface_constraint_reports_exact_parent_blame() {
        let problem = two_level(
            [60],
            vec![ConstraintInstance::AllowedTable {
                vars: vec![VarId(2)],
                tuples: vec![vec![66]],
            }],
        );
        let error = solve_chain(&problem).next().unwrap().unwrap_err();
        let RefineError::Post { blame, level, .. } = error else {
            panic!("expected a posting conflict");
        };
        assert_eq!(level, 1);
        assert_eq!(blame, BTreeSet::from([ParentSlotId::new("voice", 1)]));
    }

    fn hole_count(tree: &Tree) -> usize {
        match tree {
            Tree::Hole => 1,
            Tree::LeafA | Tree::LeafB | Tree::LeafC => 0,
            Tree::Seq(left, right) | Tree::Par(left, right) => hole_count(left) + hole_count(right),
        }
    }
}
