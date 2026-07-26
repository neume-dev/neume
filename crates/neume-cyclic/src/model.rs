//! High-level, theory-neutral cyclic ensemble values.

use std::collections::BTreeSet;

use neume_cat::instances::ensemble_operad::EnsembleOp;
use neume_core::{CycleForm, MidiEvent, Pattern};
use neume_hierarchy::{FreeHierarchy, HierarchyOperation};
use neume_pattern_transform::{
    LevelMode, RoleRule, RoleScheme, RoleSpec, StrokeBinding, StrokeHit, density_level,
    derive_roles,
};

/// Positive exact density ratio applied inside a fixed cycle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DensityLevel {
    name: String,
    numerator: u32,
    denominator: u32,
}

impl DensityLevel {
    /// Construct a named positive rational density level.
    pub fn new(
        name: impl Into<String>,
        numerator: u32,
        denominator: u32,
    ) -> Result<Self, CyclicModelError> {
        let name = nonempty("density level", name)?;
        if numerator == 0 || denominator == 0 {
            return Err(CyclicModelError::InvalidDensity {
                name,
                numerator,
                denominator,
            });
        }
        let divisor = gcd(numerator, denominator);
        Ok(Self {
            name,
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    /// Identity density level.
    #[must_use]
    pub fn one() -> Self {
        Self {
            name: "one".to_owned(),
            numerator: 1,
            denominator: 1,
        }
    }

    /// Stable level name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Reduced numerator.
    #[must_use]
    pub const fn numerator(&self) -> u32 {
        self.numerator
    }

    /// Reduced positive denominator.
    #[must_use]
    pub const fn denominator(&self) -> u32 {
        self.denominator
    }
}

const fn gcd(mut left: u32, mut right: u32) -> u32 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

/// One named run of complete cycles at a selected density.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CycleSection {
    name: String,
    cycles: u32,
    density: DensityLevel,
}

impl CycleSection {
    /// Construct a non-empty section containing at least one complete cycle.
    pub fn new(
        name: impl Into<String>,
        cycles: u32,
        density: DensityLevel,
    ) -> Result<Self, CyclicModelError> {
        let name = nonempty("cycle section", name)?;
        if cycles == 0 {
            return Err(CyclicModelError::EmptySection { name });
        }
        Ok(Self {
            name,
            cycles,
            density,
        })
    }

    /// Section name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Complete cycle repetitions.
    #[must_use]
    pub const fn cycles(&self) -> u32 {
        self.cycles
    }

    /// Cycle-local density.
    #[must_use]
    pub const fn density(&self) -> &DensityLevel {
        &self.density
    }
}

/// Hierarchical form whose leaves are complete-cycle sections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CycleHierarchy {
    hierarchy: FreeHierarchy<CycleSection>,
}

impl CycleHierarchy {
    /// Wrap an already closed free hierarchy.
    ///
    /// This preserves nested package values during exact codec round trips.
    pub fn from_hierarchy(
        hierarchy: FreeHierarchy<CycleSection>,
    ) -> Result<Self, CyclicModelError> {
        let value = Self { hierarchy };
        if value.ordered_sections().is_empty() {
            return Err(CyclicModelError::EmptyHierarchy {
                label: "decoded hierarchy".to_owned(),
            });
        }
        value.total_cycles()?;
        Ok(value)
    }

    /// Fill an operadic form template with section leaves.
    ///
    /// The generated [`HierarchyOperation`] has one explicit hole per
    /// section. Substitution closes it before conversion into the existing
    /// [`FreeHierarchy`] carrier.
    pub fn sections(
        label: impl Into<String>,
        sections: impl Into<Vec<CycleSection>>,
    ) -> Result<Self, CyclicModelError> {
        let label = nonempty("hierarchy label", label)?;
        let sections = sections.into();
        if sections.is_empty() {
            return Err(CyclicModelError::EmptyHierarchy { label });
        }
        let template =
            HierarchyOperation::node(label, vec![HierarchyOperation::hole(); sections.len()]);
        let filled = template
            .substitute(
                &sections
                    .into_iter()
                    .map(HierarchyOperation::event)
                    .collect::<Vec<_>>(),
            )
            .expect("the template and replacements have identical arity");
        let hierarchy = FreeHierarchy::try_from(filled)
            .expect("substituting every template input closes the hierarchy");
        Ok(Self { hierarchy })
    }

    /// Wrap existing cycle hierarchies in a higher-level formal node.
    pub fn branch(
        label: impl Into<String>,
        children: impl Into<Vec<Self>>,
    ) -> Result<Self, CyclicModelError> {
        let label = nonempty("hierarchy label", label)?;
        let children = children.into();
        if children.is_empty() {
            return Err(CyclicModelError::EmptyHierarchy { label });
        }
        Ok(Self {
            hierarchy: FreeHierarchy::node(
                label,
                children.into_iter().map(|child| child.hierarchy).collect(),
            ),
        })
    }

    /// Borrow the canonical free hierarchy.
    #[must_use]
    pub const fn as_hierarchy(&self) -> &FreeHierarchy<CycleSection> {
        &self.hierarchy
    }

    /// Sections in depth-first musical order.
    #[must_use]
    pub fn ordered_sections(&self) -> Vec<&CycleSection> {
        fn visit<'a>(
            hierarchy: &'a FreeHierarchy<CycleSection>,
            sections: &mut Vec<&'a CycleSection>,
        ) {
            match hierarchy {
                FreeHierarchy::Leaf(section) => sections.push(section),
                FreeHierarchy::Node { children, .. } => {
                    for child in children {
                        visit(child, sections);
                    }
                }
            }
        }
        let mut sections = Vec::new();
        visit(&self.hierarchy, &mut sections);
        sections
    }

    /// Total number of complete cycles.
    pub fn total_cycles(&self) -> Result<u32, CyclicModelError> {
        self.hierarchy
            .fold(&|section| Ok(section.cycles), &|_, children| {
                children.into_iter().try_fold(0_u32, |sum, child| {
                    sum.checked_add(child?)
                        .ok_or(CyclicModelError::FormOverflow)
                })
            })
    }
}

/// One phase-owning leaf role in a nested ensemble operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComplementaryRole {
    name: String,
    phases: Vec<u32>,
    channel: u8,
    velocity_numerator: u16,
    velocity_denominator: u16,
}

impl ComplementaryRole {
    /// Construct a role using its source velocity unchanged.
    pub fn new(
        name: impl Into<String>,
        phases: impl Into<Vec<u32>>,
        channel: u8,
    ) -> Result<Self, CyclicModelError> {
        Self::with_velocity_ratio(name, phases, channel, 1, 1)
    }

    /// Construct a role with an exact output velocity scale.
    pub fn with_velocity_ratio(
        name: impl Into<String>,
        phases: impl Into<Vec<u32>>,
        channel: u8,
        velocity_numerator: u16,
        velocity_denominator: u16,
    ) -> Result<Self, CyclicModelError> {
        let name = nonempty("ensemble role", name)?;
        if channel > 15 {
            return Err(CyclicModelError::InvalidChannel {
                role: name,
                channel,
            });
        }
        if velocity_numerator == 0 || velocity_denominator == 0 {
            return Err(CyclicModelError::InvalidVelocityRatio { role: name });
        }
        let phases = phases.into();
        if phases.is_empty() {
            return Err(CyclicModelError::EmptyRole { role: name });
        }
        Ok(Self {
            name,
            phases,
            channel,
            velocity_numerator,
            velocity_denominator,
        })
    }

    /// Fully qualified leaf-role path.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Owned phases in the cycle ring.
    #[must_use]
    pub fn phases(&self) -> &[u32] {
        &self.phases
    }

    /// MIDI output channel used only by the concrete adapter.
    #[must_use]
    pub const fn channel(&self) -> u8 {
        self.channel
    }

    /// Exact numerator applied to source velocity.
    #[must_use]
    pub const fn velocity_numerator(&self) -> u16 {
        self.velocity_numerator
    }

    /// Exact denominator applied to source velocity.
    #[must_use]
    pub const fn velocity_denominator(&self) -> u16 {
        self.velocity_denominator
    }

    pub(crate) fn role_spec(&self) -> RoleSpec {
        RoleSpec {
            name: self.name.clone(),
            phases: self.phases.clone(),
            rule: RoleRule::ComplementPhases,
        }
    }

    pub(crate) fn scale_velocity(&self, velocity: u8) -> u8 {
        let scaled = u32::from(velocity).saturating_mul(u32::from(self.velocity_numerator))
            / u32::from(self.velocity_denominator);
        u8::try_from(scaled.clamp(1, 127)).expect("clamped velocity fits u8")
    }
}

/// One cycle punctuation event and its concrete output binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundaryStroke {
    role: String,
    phase: u32,
    level: u8,
    velocity: u8,
    pitch: u8,
    channel: u8,
}

impl BoundaryStroke {
    /// Construct a named punctuation role.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        role: impl Into<String>,
        phase: u32,
        level: u8,
        velocity: u8,
        pitch: u8,
        channel: u8,
    ) -> Result<Self, CyclicModelError> {
        let role = nonempty("boundary role", role)?;
        if velocity == 0 || velocity > 127 || pitch > 127 || channel > 15 {
            return Err(CyclicModelError::InvalidBoundaryOutput { role });
        }
        Ok(Self {
            role,
            phase,
            level,
            velocity,
            pitch,
            channel,
        })
    }

    /// Boundary role name.
    #[must_use]
    pub fn role(&self) -> &str {
        &self.role
    }

    /// Phase in the cycle ring.
    #[must_use]
    pub const fn phase(&self) -> u32 {
        self.phase
    }

    /// Hierarchical punctuation level.
    #[must_use]
    pub const fn level(&self) -> u8 {
        self.level
    }

    /// Concrete target velocity.
    #[must_use]
    pub const fn velocity(&self) -> u8 {
        self.velocity
    }

    /// Concrete target pitch.
    #[must_use]
    pub const fn pitch(&self) -> u8 {
        self.pitch
    }

    /// Concrete target channel.
    #[must_use]
    pub const fn channel(&self) -> u8 {
        self.channel
    }

    pub(crate) fn hit(&self) -> StrokeHit {
        StrokeHit {
            phase: self.phase,
            level: Some(self.level),
            stroke: self.role.clone(),
            velocity: self.velocity,
        }
    }

    pub(crate) fn binding(&self) -> StrokeBinding {
        StrokeBinding {
            stroke: self.role.clone(),
            pitch: self.pitch,
            channel: self.channel,
        }
    }
}

/// Complete abstract cyclic/interlocking ensemble plan.
#[derive(Clone, Debug, PartialEq)]
pub struct CyclicEnsemblePlan {
    cycle: CycleForm,
    form: CycleHierarchy,
    role_operation: EnsembleOp,
    roles: Vec<ComplementaryRole>,
    boundary: Vec<BoundaryStroke>,
    source_cycle: Pattern<MidiEvent>,
}

impl CyclicEnsemblePlan {
    /// Begin an ergonomic high-level plan.
    #[must_use]
    pub fn builder(cycle: CycleForm, source_cycle: Pattern<MidiEvent>) -> EnsemblePlanBuilder {
        EnsemblePlanBuilder {
            cycle,
            source_cycle,
            form: None,
            role_operation: None,
            roles: Vec::new(),
            boundary: Vec::new(),
        }
    }

    /// Pointed cycle used for every section.
    #[must_use]
    pub const fn cycle(&self) -> &CycleForm {
        &self.cycle
    }

    /// Hierarchical temporal form.
    #[must_use]
    pub const fn form(&self) -> &CycleHierarchy {
        &self.form
    }

    /// Nested role-splitting operation.
    #[must_use]
    pub const fn role_operation(&self) -> &EnsembleOp {
        &self.role_operation
    }

    /// Concrete leaf roles in operadic input order.
    #[must_use]
    pub fn roles(&self) -> &[ComplementaryRole] {
        &self.roles
    }

    /// Boundary/punctuation roles.
    #[must_use]
    pub fn boundary(&self) -> &[BoundaryStroke] {
        &self.boundary
    }

    /// Authored one-cycle source before density and role derivation.
    #[must_use]
    pub const fn source_cycle(&self) -> &Pattern<MidiEvent> {
        &self.source_cycle
    }

    /// Total realized span in ticks.
    pub fn span_ticks(&self) -> Result<i64, CyclicModelError> {
        self.cycle
            .cycle_ticks()
            .checked_mul(i64::from(self.form.total_cycles()?))
            .ok_or(CyclicModelError::FormOverflow)
    }

    pub(crate) fn role_scheme(&self) -> RoleScheme {
        RoleScheme {
            cycle: self.cycle.clone(),
            roles: self
                .roles
                .iter()
                .map(ComplementaryRole::role_spec)
                .collect(),
        }
    }
}

/// Builder for a [`CyclicEnsemblePlan`].
#[derive(Clone, Debug)]
pub struct EnsemblePlanBuilder {
    cycle: CycleForm,
    source_cycle: Pattern<MidiEvent>,
    form: Option<CycleHierarchy>,
    role_operation: Option<EnsembleOp>,
    roles: Vec<ComplementaryRole>,
    boundary: Vec<BoundaryStroke>,
}

impl EnsemblePlanBuilder {
    /// Supply the cycle hierarchy.
    #[must_use]
    pub fn form(mut self, form: CycleHierarchy) -> Self {
        self.form = Some(form);
        self
    }

    /// Supply the nested role operation and its leaf-role realizers.
    #[must_use]
    pub fn roles(
        mut self,
        operation: EnsembleOp,
        roles: impl Into<Vec<ComplementaryRole>>,
    ) -> Self {
        self.role_operation = Some(operation);
        self.roles = roles.into();
        self
    }

    /// Supply hierarchical cycle punctuation.
    #[must_use]
    pub fn boundary(mut self, boundary: impl Into<Vec<BoundaryStroke>>) -> Self {
        self.boundary = boundary.into();
        self
    }

    /// Validate and close the complete plan.
    pub fn build(self) -> Result<CyclicEnsemblePlan, CyclicModelError> {
        let form = self.form.ok_or(CyclicModelError::MissingForm)?;
        let role_operation = self
            .role_operation
            .ok_or(CyclicModelError::MissingRoleOperation)?;
        let role_paths = role_operation.role_paths();
        if role_paths.is_empty() {
            return Err(CyclicModelError::NoRoles);
        }
        let supplied_names = self
            .roles
            .iter()
            .map(|role| role.name.clone())
            .collect::<Vec<_>>();
        if supplied_names != role_paths {
            return Err(CyclicModelError::RoleOrderMismatch {
                operation: role_paths,
                supplied: supplied_names,
            });
        }
        validate_phase_partition(self.cycle.pulse_count(), &self.roles)?;
        validate_source(&self.cycle, &self.source_cycle)?;
        validate_density_complementarity(&self.cycle, &form, &self.roles, &self.source_cycle)?;
        validate_boundary(&self.cycle, &self.boundary)?;
        form.total_cycles()?;
        Ok(CyclicEnsemblePlan {
            cycle: self.cycle,
            form,
            role_operation,
            roles: self.roles,
            boundary: self.boundary,
            source_cycle: self.source_cycle,
        })
    }
}

fn validate_density_complementarity(
    cycle: &CycleForm,
    form: &CycleHierarchy,
    roles: &[ComplementaryRole],
    source: &Pattern<MidiEvent>,
) -> Result<(), CyclicModelError> {
    let scheme = RoleScheme {
        cycle: cycle.clone(),
        roles: roles.iter().map(ComplementaryRole::role_spec).collect(),
    };
    let derived = derive_roles(source, &scheme);
    let mut checked = BTreeSet::new();
    for section in form.ordered_sections() {
        let density = section.density();
        if !checked.insert((density.numerator(), density.denominator())) {
            continue;
        }
        let mut owners = std::collections::BTreeMap::<i64, &str>::new();
        for (name, role) in &derived {
            let realized = density_level(
                role,
                cycle,
                density.numerator(),
                density.denominator(),
                LevelMode::FixedCycle,
            );
            for event in realized.events() {
                if let Some(first) = owners.insert(event.start_tick(), name) {
                    return Err(CyclicModelError::DensityCollision {
                        level: density.name().to_owned(),
                        tick: event.start_tick(),
                        first: first.to_owned(),
                        second: name.clone(),
                    });
                }
            }
        }
    }
    Ok(())
}

fn validate_phase_partition(
    pulse_count: u32,
    roles: &[ComplementaryRole],
) -> Result<(), CyclicModelError> {
    let mut owner = vec![None::<&str>; pulse_count as usize];
    for role in roles {
        let mut local = BTreeSet::new();
        for phase in &role.phases {
            if *phase >= pulse_count {
                return Err(CyclicModelError::RolePhaseOutOfRange {
                    role: role.name.clone(),
                    phase: *phase,
                    pulse_count,
                });
            }
            if !local.insert(*phase) {
                return Err(CyclicModelError::DuplicateRolePhase {
                    role: role.name.clone(),
                    phase: *phase,
                });
            }
            if let Some(first) = owner[*phase as usize] {
                return Err(CyclicModelError::OverlappingRoles {
                    phase: *phase,
                    first: first.to_owned(),
                    second: role.name.clone(),
                });
            }
            owner[*phase as usize] = Some(&role.name);
        }
    }
    let uncovered = owner
        .iter()
        .enumerate()
        .filter_map(|(phase, owner)| owner.is_none().then_some(phase as u32))
        .collect::<Vec<_>>();
    if uncovered.is_empty() {
        Ok(())
    } else {
        Err(CyclicModelError::UncoveredPhases { uncovered })
    }
}

fn validate_source(cycle: &CycleForm, source: &Pattern<MidiEvent>) -> Result<(), CyclicModelError> {
    if source.is_empty() {
        return Err(CyclicModelError::EmptySource);
    }
    let cycle_ticks = cycle.cycle_ticks();
    if let Some(start_tick) = source
        .events()
        .iter()
        .map(MidiEvent::start_tick)
        .find(|start| *start >= cycle_ticks)
    {
        return Err(CyclicModelError::SourceOutsideCycle {
            start_tick,
            cycle_ticks,
        });
    }
    Ok(())
}

fn validate_boundary(
    cycle: &CycleForm,
    boundary: &[BoundaryStroke],
) -> Result<(), CyclicModelError> {
    if boundary.is_empty() {
        return Err(CyclicModelError::MissingBoundary);
    }
    let mut names = BTreeSet::new();
    for stroke in boundary {
        if stroke.phase >= cycle.pulse_count() {
            return Err(CyclicModelError::BoundaryPhaseOutOfRange {
                role: stroke.role.clone(),
                phase: stroke.phase,
                pulse_count: cycle.pulse_count(),
            });
        }
        if !names.insert(stroke.role.clone()) {
            return Err(CyclicModelError::DuplicateBoundaryRole {
                role: stroke.role.clone(),
            });
        }
    }
    if boundary.iter().any(|stroke| stroke.phase == cycle.anchor()) {
        Ok(())
    } else {
        Err(CyclicModelError::UnpunctuatedAnchor {
            anchor: cycle.anchor(),
        })
    }
}

fn nonempty(kind: &'static str, value: impl Into<String>) -> Result<String, CyclicModelError> {
    let value = value.into();
    if value.trim().is_empty() {
        Err(CyclicModelError::EmptyName { kind })
    } else {
        Ok(value)
    }
}

/// Invalid cyclic/interlocking structural value.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CyclicModelError {
    /// A stable user-facing name was empty.
    #[error("{kind} name must not be empty")]
    EmptyName {
        /// Kind of value being named.
        kind: &'static str,
    },
    /// Density must be a positive rational.
    #[error("density `{name}` must be positive, got {numerator}/{denominator}")]
    InvalidDensity {
        /// Level name.
        name: String,
        /// Supplied numerator.
        numerator: u32,
        /// Supplied denominator.
        denominator: u32,
    },
    /// A formal section had no cycles.
    #[error("cycle section `{name}` must contain at least one cycle")]
    EmptySection {
        /// Section name.
        name: String,
    },
    /// A hierarchy node had no children.
    #[error("cycle hierarchy `{label}` must contain at least one child")]
    EmptyHierarchy {
        /// Node label.
        label: String,
    },
    /// Total form length overflowed.
    #[error("cycle hierarchy duration overflowed")]
    FormOverflow,
    /// A role owned no phases.
    #[error("complementary role `{role}` must own at least one phase")]
    EmptyRole {
        /// Role name.
        role: String,
    },
    /// A concrete MIDI channel was invalid.
    #[error("role `{role}` uses invalid MIDI channel {channel}")]
    InvalidChannel {
        /// Role name.
        role: String,
        /// Invalid channel.
        channel: u8,
    },
    /// A velocity ratio was non-positive.
    #[error("role `{role}` velocity ratio must be positive")]
    InvalidVelocityRatio {
        /// Role name.
        role: String,
    },
    /// Boundary output coordinates were invalid.
    #[error("boundary role `{role}` has invalid MIDI output coordinates")]
    InvalidBoundaryOutput {
        /// Boundary role.
        role: String,
    },
    /// The plan omitted its cycle hierarchy.
    #[error("cyclic ensemble plan is missing its cycle hierarchy")]
    MissingForm,
    /// The plan omitted its role operation.
    #[error("cyclic ensemble plan is missing its ensemble-role operation")]
    MissingRoleOperation,
    /// The role operation contains no leaf roles.
    #[error("ensemble-role operation must contain at least one role")]
    NoRoles,
    /// Concrete roles did not exactly follow operadic leaf order.
    #[error(
        "role definitions must match operadic leaves; expected {operation:?}, got {supplied:?}"
    )]
    RoleOrderMismatch {
        /// Operadic role paths.
        operation: Vec<String>,
        /// Supplied role names.
        supplied: Vec<String>,
    },
    /// A role phase lies outside the cycle.
    #[error("role `{role}` phase {phase} is outside the {pulse_count}-pulse cycle")]
    RolePhaseOutOfRange {
        /// Role name.
        role: String,
        /// Invalid phase.
        phase: u32,
        /// Cycle pulse count.
        pulse_count: u32,
    },
    /// A role repeated a phase.
    #[error("role `{role}` repeats phase {phase}")]
    DuplicateRolePhase {
        /// Role name.
        role: String,
        /// Repeated phase.
        phase: u32,
    },
    /// Two complementary roles overlap.
    #[error("roles `{first}` and `{second}` both own phase {phase}")]
    OverlappingRoles {
        /// Overlapping phase.
        phase: u32,
        /// First role.
        first: String,
        /// Second role.
        second: String,
    },
    /// The role union left holes.
    #[error("complementary roles leave phases {uncovered:?} uncovered")]
    UncoveredPhases {
        /// Missing phases.
        uncovered: Vec<u32>,
    },
    /// A density action destroyed onset complementarity.
    #[error("density `{level}` makes roles `{first}` and `{second}` collide at tick {tick}")]
    DensityCollision {
        /// Density level.
        level: String,
        /// Colliding cycle-local tick.
        tick: i64,
        /// First role.
        first: String,
        /// Second role.
        second: String,
    },
    /// The authored source was empty.
    #[error("source cycle must contain at least one event")]
    EmptySource,
    /// A source onset was not in the single authored cycle.
    #[error("source onset {start_tick} lies outside cycle span {cycle_ticks}")]
    SourceOutsideCycle {
        /// Invalid onset.
        start_tick: i64,
        /// Exclusive cycle end.
        cycle_ticks: i64,
    },
    /// The plan omitted boundary punctuation.
    #[error("cyclic ensemble plan requires at least one boundary role")]
    MissingBoundary,
    /// A boundary phase lies outside the cycle.
    #[error("boundary role `{role}` phase {phase} is outside the {pulse_count}-pulse cycle")]
    BoundaryPhaseOutOfRange {
        /// Boundary role.
        role: String,
        /// Invalid phase.
        phase: u32,
        /// Cycle pulse count.
        pulse_count: u32,
    },
    /// Two boundary strokes used the same role name.
    #[error("boundary role `{role}` is duplicated")]
    DuplicateBoundaryRole {
        /// Duplicate role.
        role: String,
    },
    /// No punctuation landed at the pointed anchor.
    #[error("cycle anchor phase {anchor} has no boundary punctuation")]
    UnpunctuatedAnchor {
        /// Missing anchor phase.
        anchor: u32,
    },
}
