//! Tradition-neutral directional melodic structures.

use std::collections::BTreeSet;

use neume_cat::instances::modal_frame::{DirectedSubGis, ModalSubGisError};
use neume_pattern_transform::{
    ModalDirection, ModalFrameView, ModalNeighborResolver, traverse_pitch,
};
use serde::{Deserialize, Serialize};

/// One pitch position in an equal-step ambient tuning.
///
/// `degree` names a member of one period and `register` records which copy of
/// that period is intended. Keeping the register prevents a descending upper
/// tonic from becoming indistinguishable from an ascending lower tonic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MelodicPosition {
    /// Zero-based tuning degree inside one period.
    pub degree: u32,
    /// Signed period displacement from the reference register.
    pub register: i16,
}

impl MelodicPosition {
    /// Construct a register-aware tuning position.
    #[must_use]
    pub const fn new(degree: u32, register: i16) -> Self {
        Self { degree, register }
    }

    fn absolute<const N: u32>(self) -> i64 {
        i64::from(self.register) * i64::from(N) + i64::from(self.degree)
    }
}

/// Direction declared by a melodic movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MelodicDirection {
    /// Absolute pitch must not decrease.
    Ascending,
    /// Absolute pitch must not increase.
    Descending,
}

impl From<MelodicDirection> for ModalDirection {
    fn from(value: MelodicDirection) -> Self {
        match value {
            MelodicDirection::Ascending => Self::Ascending,
            MelodicDirection::Descending => Self::Descending,
        }
    }
}

/// Tradition-neutral functional description of a melodic pole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoleFunction {
    /// Primary point of departure and return.
    Foundation,
    /// Most strongly emphasized non-foundational pole.
    Primary,
    /// Complementary structural pole.
    Secondary,
    /// Pivot that connects regions or registers.
    Pivot,
    /// Boundary or registral goal.
    Boundary,
}

/// One named hierarchical melodic pole.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MelodicPole {
    /// Stable package-local name.
    pub name: String,
    /// Degree inside the framework's ambient period.
    pub degree: u32,
    /// Structural function without assuming a chord.
    pub function: PoleFunction,
}

/// A named admissible register interval, inclusive at both ends.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RegisterBand {
    /// Stable package-local name.
    pub name: String,
    /// Lowest admitted period displacement.
    pub lowest: i16,
    /// Highest admitted period displacement.
    pub highest: i16,
}

/// A named register-aware interval contour.
///
/// Intervals are signed ambient tuning steps. This records approach and
/// contour, not merely membership in a pitch collection.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CharacteristicGesture {
    /// Stable package-local name.
    pub name: String,
    /// Signed intervals between consecutive positions.
    pub intervals: Vec<i32>,
    /// Optional direction required of the complete gesture.
    pub direction: Option<MelodicDirection>,
}

/// One named cadence condition.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Cadence {
    /// Stable package-local name.
    pub name: String,
    /// Pole on which the route must finish.
    pub final_pole: String,
    /// Optional characteristic gesture required as a suffix.
    pub suffix_gesture: Option<String>,
}

/// A validated direction-sensitive melodic framework in `N` equal steps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectionalFramework<const N: u32> {
    name: String,
    tuning_reference: String,
    ascent: Vec<u32>,
    descent: Vec<u32>,
    poles: Vec<MelodicPole>,
    gestures: Vec<CharacteristicGesture>,
    register_bands: Vec<RegisterBand>,
    cadences: Vec<Cadence>,
}

impl<const N: u32> DirectionalFramework<N> {
    /// Construct and validate a directional framework.
    ///
    /// Directional carriers are canonicalized through the existing
    /// [`DirectedSubGis`], retaining its octave-closure and ambient-GIS
    /// semantics.
    ///
    /// # Errors
    ///
    /// Returns a typed error for an invalid name, carrier, degree, range, or
    /// cross-reference.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        tuning_reference: impl Into<String>,
        ascent: impl IntoIterator<Item = u32>,
        descent: impl IntoIterator<Item = u32>,
        poles: impl Into<Vec<MelodicPole>>,
        gestures: impl Into<Vec<CharacteristicGesture>>,
        register_bands: impl Into<Vec<RegisterBand>>,
        cadences: impl Into<Vec<Cadence>>,
    ) -> Result<Self, FrameworkError> {
        if N == 0 {
            return Err(FrameworkError::ZeroAmbientPeriod);
        }
        let name = valid_name("framework", name.into())?;
        let tuning_reference = valid_text("tuning reference", tuning_reference.into())?;
        let carrier = DirectedSubGis::<N>::new(ascent, descent)?;
        carrier
            .certify(&name)
            .map_err(FrameworkError::CategoricalCertification)?;
        let ascent = carrier
            .ascent()
            .iter()
            .map(|degree| degree.value())
            .collect();
        let descent = carrier
            .descent()
            .iter()
            .map(|degree| degree.value())
            .collect();
        let mut poles = poles.into();
        let mut gestures = gestures.into();
        let mut register_bands = register_bands.into();
        let mut cadences = cadences.into();
        validate_poles::<N>(&mut poles)?;
        validate_gestures(&mut gestures)?;
        validate_register_bands(&mut register_bands)?;
        validate_cadences(&mut cadences, &poles, &gestures)?;
        Ok(Self {
            name,
            tuning_reference,
            ascent,
            descent,
            poles,
            gestures,
            register_bands,
            cadences,
        })
    }

    /// Return the stable framework name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Return the explicitly named tuning approximation or reference.
    #[must_use]
    pub fn tuning_reference(&self) -> &str {
        &self.tuning_reference
    }

    /// Return the canonical ascending carrier.
    #[must_use]
    pub fn ascent(&self) -> &[u32] {
        &self.ascent
    }

    /// Return the canonical descending carrier.
    #[must_use]
    pub fn descent(&self) -> &[u32] {
        &self.descent
    }

    /// Return every declared melodic pole.
    #[must_use]
    pub fn poles(&self) -> &[MelodicPole] {
        &self.poles
    }

    /// Return every characteristic gesture.
    #[must_use]
    pub fn gestures(&self) -> &[CharacteristicGesture] {
        &self.gestures
    }

    /// Return every named register band.
    #[must_use]
    pub fn register_bands(&self) -> &[RegisterBand] {
        &self.register_bands
    }

    /// Return every declared cadence.
    #[must_use]
    pub fn cadences(&self) -> &[Cadence] {
        &self.cadences
    }

    /// Recover the existing categorical carrier and its certification.
    ///
    /// # Errors
    ///
    /// Returns an error only if serialized state did not satisfy construction
    /// invariants.
    pub fn directed_sub_gis(&self) -> Result<DirectedSubGis<N>, FrameworkError> {
        let carrier = DirectedSubGis::new(self.ascent.clone(), self.descent.clone())?;
        carrier
            .certify(&self.name)
            .map_err(FrameworkError::CategoricalCertification)?;
        Ok(carrier)
    }

    /// Find one named pole.
    #[must_use]
    pub fn pole(&self, name: &str) -> Option<&MelodicPole> {
        self.poles.iter().find(|pole| pole.name == name)
    }

    /// Find one named gesture.
    #[must_use]
    pub fn gesture(&self, name: &str) -> Option<&CharacteristicGesture> {
        self.gestures.iter().find(|gesture| gesture.name == name)
    }

    /// Find one named cadence.
    #[must_use]
    pub fn cadence(&self, name: &str) -> Option<&Cadence> {
        self.cadences.iter().find(|cadence| cadence.name == name)
    }

    /// Validate a high-level route without lowering away its movements.
    #[must_use]
    pub fn diagnose(&self, route: &MelodicRoute) -> Vec<RouteDiagnostic> {
        let mut diagnostics = Vec::new();
        let mut previous = None;
        for (movement_index, movement) in route.movements.iter().enumerate() {
            self.diagnose_movement(movement_index, movement, previous, &mut diagnostics);
            previous = movement.positions.last().copied().or(previous);
        }
        diagnostics
    }

    fn diagnose_movement(
        &self,
        movement_index: usize,
        movement: &RouteMovement,
        previous: Option<MelodicPosition>,
        diagnostics: &mut Vec<RouteDiagnostic>,
    ) {
        for (position_index, position) in movement.positions.iter().copied().enumerate() {
            if position.degree >= N {
                diagnostics.push(RouteDiagnostic::DegreeOutsideAmbientPeriod {
                    movement: movement_index,
                    position: position_index,
                    degree: position.degree,
                    period: N,
                });
            }
        }
        if let Some(band_name) = &movement.register_band {
            match self
                .register_bands
                .iter()
                .find(|band| band.name == *band_name)
            {
                Some(band) => {
                    for (position_index, position) in movement.positions.iter().copied().enumerate()
                    {
                        if position.register < band.lowest || position.register > band.highest {
                            diagnostics.push(RouteDiagnostic::RegisterOutsideBand {
                                movement: movement_index,
                                position: position_index,
                                band: band.name.clone(),
                                register: position.register,
                            });
                        }
                    }
                }
                None => diagnostics.push(RouteDiagnostic::UnknownRegisterBand {
                    movement: movement_index,
                    band: band_name.clone(),
                }),
            }
        }
        let mut positions =
            Vec::with_capacity(movement.positions.len() + usize::from(previous.is_some()));
        if let Some(position) = previous {
            positions.push(position);
        }
        positions.extend(movement.positions.iter().copied());
        self.diagnose_directional_carriers(movement_index, movement, &positions, diagnostics);
        self.diagnose_function(movement_index, movement, diagnostics);
    }

    fn diagnose_directional_carriers(
        &self,
        movement_index: usize,
        movement: &RouteMovement,
        positions: &[MelodicPosition],
        diagnostics: &mut Vec<RouteDiagnostic>,
    ) {
        for (pair_index, pair) in positions.windows(2).enumerate() {
            let difference = pair[1].absolute::<N>() - pair[0].absolute::<N>();
            if difference == 0 {
                continue;
            }
            let actual = if difference > 0 {
                MelodicDirection::Ascending
            } else {
                MelodicDirection::Descending
            };
            let admitted = match actual {
                MelodicDirection::Ascending => self.ascent.contains(&pair[1].degree),
                MelodicDirection::Descending => self.descent.contains(&pair[1].degree),
            };
            if !admitted {
                diagnostics.push(RouteDiagnostic::DirectionalCarrierViolation {
                    movement: movement_index,
                    transition: pair_index,
                    direction: actual,
                    arrival: pair[1],
                });
            }
            if let Some(declared) = movement.kind.declared_direction()
                && declared != actual
            {
                diagnostics.push(RouteDiagnostic::DeclaredDirectionViolation {
                    movement: movement_index,
                    transition: pair_index,
                    declared,
                    actual,
                });
            }
        }
    }

    fn diagnose_function(
        &self,
        movement_index: usize,
        movement: &RouteMovement,
        diagnostics: &mut Vec<RouteDiagnostic>,
    ) {
        match &movement.kind {
            MovementKind::Establish { pole }
            | MovementKind::Approach { pole }
            | MovementKind::Dwell { pole } => match self.pole(pole) {
                Some(expected) => {
                    if movement.positions.last().map(|position| position.degree)
                        != Some(expected.degree)
                    {
                        diagnostics.push(RouteDiagnostic::PoleNotReached {
                            movement: movement_index,
                            pole: pole.clone(),
                        });
                    }
                }
                None => diagnostics.push(RouteDiagnostic::UnknownPole {
                    movement: movement_index,
                    pole: pole.clone(),
                }),
            },
            MovementKind::Gesture { gesture } => match self.gesture(gesture) {
                Some(expected) => {
                    let actual = route_intervals::<N>(&movement.positions);
                    if actual != expected.intervals {
                        diagnostics.push(RouteDiagnostic::GestureMismatch {
                            movement: movement_index,
                            gesture: gesture.clone(),
                            expected: expected.intervals.clone(),
                            actual,
                        });
                    }
                    if let Some(direction) = expected.direction {
                        diagnose_complete_direction::<N>(
                            movement_index,
                            direction,
                            &movement.positions,
                            diagnostics,
                        );
                    }
                }
                None => diagnostics.push(RouteDiagnostic::UnknownGesture {
                    movement: movement_index,
                    gesture: gesture.clone(),
                }),
            },
            MovementKind::Cadence { cadence } => match self.cadence(cadence) {
                Some(expected) => {
                    let final_degree = self.pole(&expected.final_pole).map(|pole| pole.degree);
                    if movement.positions.last().map(|position| position.degree) != final_degree {
                        diagnostics.push(RouteDiagnostic::CadenceDoesNotResolve {
                            movement: movement_index,
                            cadence: cadence.clone(),
                            final_pole: expected.final_pole.clone(),
                        });
                    }
                    if let Some(gesture_name) = &expected.suffix_gesture
                        && let Some(gesture) = self.gesture(gesture_name)
                    {
                        let actual = route_intervals::<N>(&movement.positions);
                        if !actual.ends_with(&gesture.intervals) {
                            diagnostics.push(RouteDiagnostic::CadenceSuffixMismatch {
                                movement: movement_index,
                                cadence: cadence.clone(),
                                gesture: gesture_name.clone(),
                            });
                        }
                    }
                }
                None => diagnostics.push(RouteDiagnostic::UnknownCadence {
                    movement: movement_index,
                    cadence: cadence.clone(),
                }),
            },
            MovementKind::Traverse { .. } => {}
        }
    }
}

impl<const N: u32> ModalFrameView for DirectionalFramework<N> {
    fn frame_name(&self) -> &str {
        &self.name
    }

    fn degree_count(&self) -> u32 {
        N
    }

    fn ascent_degrees(&self) -> &[u32] {
        &self.ascent
    }

    fn descent_degrees(&self) -> &[u32] {
        &self.descent
    }
}

impl<const N: u32> ModalNeighborResolver for DirectionalFramework<N> {
    fn neighbor(&self, pitch: u8, degree_steps: i32) -> u8 {
        let direction = if degree_steps < 0 {
            ModalDirection::Descending
        } else {
            ModalDirection::Ascending
        };
        traverse_pitch(pitch, degree_steps.unsigned_abs(), direction, self)
    }
}

/// Functional role of one phrase movement.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MovementKind {
    /// Establish a pole through arrival or repetition.
    Establish {
        /// Named pole.
        pole: String,
    },
    /// Approach and arrive at a pole.
    Approach {
        /// Named pole.
        pole: String,
    },
    /// Sustain or circle around a pole, ending on it.
    Dwell {
        /// Named pole.
        pole: String,
    },
    /// Move under an explicit contour direction.
    Traverse {
        /// Required direction.
        direction: MelodicDirection,
    },
    /// Instantiate a named characteristic contour.
    Gesture {
        /// Named gesture.
        gesture: String,
    },
    /// Close according to a named cadence.
    Cadence {
        /// Named cadence.
        cadence: String,
    },
}

impl MovementKind {
    fn declared_direction(&self) -> Option<MelodicDirection> {
        match self {
            Self::Traverse { direction } => Some(*direction),
            _ => None,
        }
    }
}

/// One structural phrase movement and its intended positions.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RouteMovement {
    /// Stable label retained in diagnostics and structural projection.
    pub label: String,
    /// High-level phrase function.
    pub kind: MovementKind,
    /// Register-aware melodic positions.
    pub positions: Vec<MelodicPosition>,
    /// Optional named register constraint.
    pub register_band: Option<String>,
}

impl RouteMovement {
    /// Construct one nonempty named movement.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid label or empty position sequence.
    pub fn new(
        label: impl Into<String>,
        kind: MovementKind,
        positions: impl Into<Vec<MelodicPosition>>,
    ) -> Result<Self, FrameworkError> {
        let label = valid_name("route movement", label.into())?;
        let positions = positions.into();
        if positions.is_empty() {
            return Err(FrameworkError::EmptyMovement { label });
        }
        Ok(Self {
            label,
            kind,
            positions,
            register_band: None,
        })
    }

    /// Constrain this movement to a named framework register band.
    #[must_use]
    pub fn in_register(mut self, band: impl Into<String>) -> Self {
        self.register_band = Some(band.into());
        self
    }
}

/// A nonempty ordered route of high-level melodic movements.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MelodicRoute {
    /// Stable route name.
    pub name: String,
    /// Ordered movements; boundaries remain explicit.
    pub movements: Vec<RouteMovement>,
}

impl MelodicRoute {
    /// Construct a nonempty route.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid name, no movements, or duplicate
    /// movement labels.
    pub fn new(
        name: impl Into<String>,
        movements: impl Into<Vec<RouteMovement>>,
    ) -> Result<Self, FrameworkError> {
        let name = valid_name("melodic route", name.into())?;
        let movements = movements.into();
        if movements.is_empty() {
            return Err(FrameworkError::EmptyRoute);
        }
        unique_names(
            "route movement",
            movements.iter().map(|movement| movement.label.as_str()),
        )?;
        Ok(Self { name, movements })
    }

    /// Iterate all positions without erasing movement boundaries.
    pub fn positions(&self) -> impl Iterator<Item = MelodicPosition> + '_ {
        self.movements
            .iter()
            .flat_map(|movement| movement.positions.iter().copied())
    }
}

/// Structured route diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RouteDiagnostic {
    /// A route position was not in the ambient tuning period.
    DegreeOutsideAmbientPeriod {
        /// Movement index.
        movement: usize,
        /// Position index.
        position: usize,
        /// Invalid degree.
        degree: u32,
        /// Ambient period size.
        period: u32,
    },
    /// Arrival pitch was absent from the direction-specific carrier.
    DirectionalCarrierViolation {
        /// Movement index.
        movement: usize,
        /// Transition index, including the incoming boundary transition.
        transition: usize,
        /// Direction inferred from register-aware pitch.
        direction: MelodicDirection,
        /// Rejected arrival.
        arrival: MelodicPosition,
    },
    /// A traverse contradicted its declared direction.
    DeclaredDirectionViolation {
        /// Movement index.
        movement: usize,
        /// Transition index.
        transition: usize,
        /// Declared direction.
        declared: MelodicDirection,
        /// Actual direction.
        actual: MelodicDirection,
    },
    /// A named pole was not declared by the framework.
    UnknownPole {
        /// Movement index.
        movement: usize,
        /// Unknown name.
        pole: String,
    },
    /// A pole-oriented movement did not end at the pole.
    PoleNotReached {
        /// Movement index.
        movement: usize,
        /// Expected pole.
        pole: String,
    },
    /// A named gesture was not declared.
    UnknownGesture {
        /// Movement index.
        movement: usize,
        /// Unknown name.
        gesture: String,
    },
    /// A gesture's exact interval contour did not match.
    GestureMismatch {
        /// Movement index.
        movement: usize,
        /// Gesture name.
        gesture: String,
        /// Declared contour.
        expected: Vec<i32>,
        /// Route contour.
        actual: Vec<i32>,
    },
    /// A complete gesture contradicted its declared direction.
    GestureDirectionViolation {
        /// Movement index.
        movement: usize,
        /// Declared direction.
        direction: MelodicDirection,
    },
    /// A named register band was not declared.
    UnknownRegisterBand {
        /// Movement index.
        movement: usize,
        /// Unknown band.
        band: String,
    },
    /// A position fell outside the movement's register band.
    RegisterOutsideBand {
        /// Movement index.
        movement: usize,
        /// Position index.
        position: usize,
        /// Register band.
        band: String,
        /// Rejected register.
        register: i16,
    },
    /// A named cadence was not declared.
    UnknownCadence {
        /// Movement index.
        movement: usize,
        /// Unknown cadence.
        cadence: String,
    },
    /// A cadence did not reach its final pole.
    CadenceDoesNotResolve {
        /// Movement index.
        movement: usize,
        /// Cadence name.
        cadence: String,
        /// Required final pole.
        final_pole: String,
    },
    /// A cadence omitted its required characteristic suffix.
    CadenceSuffixMismatch {
        /// Movement index.
        movement: usize,
        /// Cadence name.
        cadence: String,
        /// Required gesture.
        gesture: String,
    },
}

impl RouteDiagnostic {
    /// Return the stable package diagnostic code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::DegreeOutsideAmbientPeriod { .. } => "modal.degree.outside_period",
            Self::DirectionalCarrierViolation { .. } => "modal.direction.carrier",
            Self::DeclaredDirectionViolation { .. } => "modal.direction.contour",
            Self::UnknownPole { .. } => "modal.pole.unknown",
            Self::PoleNotReached { .. } => "modal.pole.not_reached",
            Self::UnknownGesture { .. } => "modal.gesture.unknown",
            Self::GestureMismatch { .. } => "modal.gesture.contour",
            Self::GestureDirectionViolation { .. } => "modal.gesture.direction",
            Self::UnknownRegisterBand { .. } => "modal.register.unknown",
            Self::RegisterOutsideBand { .. } => "modal.register.outside_band",
            Self::UnknownCadence { .. } => "modal.cadence.unknown",
            Self::CadenceDoesNotResolve { .. } => "modal.cadence.unresolved",
            Self::CadenceSuffixMismatch { .. } => "modal.cadence.suffix",
        }
    }

    /// Return the zero-based movement index attached to this diagnostic.
    #[must_use]
    pub const fn movement(&self) -> usize {
        match self {
            Self::DegreeOutsideAmbientPeriod { movement, .. }
            | Self::DirectionalCarrierViolation { movement, .. }
            | Self::DeclaredDirectionViolation { movement, .. }
            | Self::UnknownPole { movement, .. }
            | Self::PoleNotReached { movement, .. }
            | Self::UnknownGesture { movement, .. }
            | Self::GestureMismatch { movement, .. }
            | Self::GestureDirectionViolation { movement, .. }
            | Self::UnknownRegisterBand { movement, .. }
            | Self::RegisterOutsideBand { movement, .. }
            | Self::UnknownCadence { movement, .. }
            | Self::CadenceDoesNotResolve { movement, .. }
            | Self::CadenceSuffixMismatch { movement, .. } => *movement,
        }
    }
}

/// Framework or route construction failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FrameworkError {
    /// Ambient equal division must be positive.
    #[error("directional framework ambient period must be positive")]
    ZeroAmbientPeriod,
    /// Existing categorical carrier construction failed.
    #[error(transparent)]
    Carrier(#[from] ModalSubGisError),
    /// Existing categorical certification failed.
    #[error("categorical carrier certification failed: {0}")]
    CategoricalCertification(String),
    /// A name was empty or contained whitespace/control characters.
    #[error("invalid {kind} name `{value}`")]
    InvalidName {
        /// Name kind.
        kind: &'static str,
        /// Invalid value.
        value: String,
    },
    /// Descriptive text contained a control character.
    #[error("invalid {kind} text")]
    InvalidText {
        /// Text kind.
        kind: &'static str,
    },
    /// A stable name occurred more than once.
    #[error("duplicate {kind} name `{name}`")]
    DuplicateName {
        /// Name kind.
        kind: &'static str,
        /// Duplicate name.
        name: String,
    },
    /// A declared pole lies outside the ambient period.
    #[error("pole `{name}` degree {degree} is outside 0..{period}")]
    PoleDegreeOutsidePeriod {
        /// Pole name.
        name: String,
        /// Invalid degree.
        degree: u32,
        /// Period size.
        period: u32,
    },
    /// A characteristic gesture has no transitions.
    #[error("gesture `{name}` must contain at least one interval")]
    EmptyGesture {
        /// Gesture name.
        name: String,
    },
    /// Register band endpoints were reversed.
    #[error("register band `{name}` has reversed bounds {lowest}..{highest}")]
    ReversedRegisterBand {
        /// Band name.
        name: String,
        /// Lowest register.
        lowest: i16,
        /// Highest register.
        highest: i16,
    },
    /// Cadence references an unknown pole.
    #[error("cadence `{cadence}` references unknown final pole `{pole}`")]
    CadenceUnknownPole {
        /// Cadence name.
        cadence: String,
        /// Unknown pole.
        pole: String,
    },
    /// Cadence references an unknown gesture.
    #[error("cadence `{cadence}` references unknown suffix gesture `{gesture}`")]
    CadenceUnknownGesture {
        /// Cadence name.
        cadence: String,
        /// Unknown gesture.
        gesture: String,
    },
    /// Route has no movements.
    #[error("melodic route must contain at least one movement")]
    EmptyRoute,
    /// Movement has no positions.
    #[error("route movement `{label}` must contain at least one position")]
    EmptyMovement {
        /// Movement label.
        label: String,
    },
}

fn validate_poles<const N: u32>(poles: &mut [MelodicPole]) -> Result<(), FrameworkError> {
    for pole in poles.iter_mut() {
        pole.name = valid_name("pole", std::mem::take(&mut pole.name))?;
        if pole.degree >= N {
            return Err(FrameworkError::PoleDegreeOutsidePeriod {
                name: pole.name.clone(),
                degree: pole.degree,
                period: N,
            });
        }
    }
    unique_names("pole", poles.iter().map(|pole| pole.name.as_str()))
}

fn validate_gestures(gestures: &mut [CharacteristicGesture]) -> Result<(), FrameworkError> {
    for gesture in gestures.iter_mut() {
        gesture.name = valid_name("gesture", std::mem::take(&mut gesture.name))?;
        if gesture.intervals.is_empty() {
            return Err(FrameworkError::EmptyGesture {
                name: gesture.name.clone(),
            });
        }
    }
    unique_names(
        "gesture",
        gestures.iter().map(|gesture| gesture.name.as_str()),
    )
}

fn validate_register_bands(bands: &mut [RegisterBand]) -> Result<(), FrameworkError> {
    for band in bands.iter_mut() {
        band.name = valid_name("register band", std::mem::take(&mut band.name))?;
        if band.lowest > band.highest {
            return Err(FrameworkError::ReversedRegisterBand {
                name: band.name.clone(),
                lowest: band.lowest,
                highest: band.highest,
            });
        }
    }
    unique_names("register band", bands.iter().map(|band| band.name.as_str()))
}

fn validate_cadences(
    cadences: &mut [Cadence],
    poles: &[MelodicPole],
    gestures: &[CharacteristicGesture],
) -> Result<(), FrameworkError> {
    for cadence in cadences.iter_mut() {
        cadence.name = valid_name("cadence", std::mem::take(&mut cadence.name))?;
        cadence.final_pole = valid_name("pole", std::mem::take(&mut cadence.final_pole))?;
        if !poles.iter().any(|pole| pole.name == cadence.final_pole) {
            return Err(FrameworkError::CadenceUnknownPole {
                cadence: cadence.name.clone(),
                pole: cadence.final_pole.clone(),
            });
        }
        if let Some(gesture) = cadence.suffix_gesture.as_mut() {
            *gesture = valid_name("gesture", std::mem::take(gesture))?;
            if !gestures.iter().any(|known| known.name == *gesture) {
                return Err(FrameworkError::CadenceUnknownGesture {
                    cadence: cadence.name.clone(),
                    gesture: gesture.clone(),
                });
            }
        }
    }
    unique_names(
        "cadence",
        cadences.iter().map(|cadence| cadence.name.as_str()),
    )
}

fn valid_name(kind: &'static str, value: String) -> Result<String, FrameworkError> {
    if value.is_empty() || value.chars().any(char::is_whitespace) {
        return Err(FrameworkError::InvalidName { kind, value });
    }
    Ok(value)
}

fn valid_text(kind: &'static str, value: String) -> Result<String, FrameworkError> {
    if value.chars().any(char::is_control) {
        return Err(FrameworkError::InvalidText { kind });
    }
    Ok(value)
}

fn unique_names<'a>(
    kind: &'static str,
    names: impl IntoIterator<Item = &'a str>,
) -> Result<(), FrameworkError> {
    let mut seen = BTreeSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(FrameworkError::DuplicateName {
                kind,
                name: name.to_owned(),
            });
        }
    }
    Ok(())
}

fn route_intervals<const N: u32>(positions: &[MelodicPosition]) -> Vec<i32> {
    positions
        .windows(2)
        .map(|pair| {
            let interval = pair[1].absolute::<N>() - pair[0].absolute::<N>();
            i32::try_from(interval).unwrap_or(if interval < 0 { i32::MIN } else { i32::MAX })
        })
        .collect()
}

fn diagnose_complete_direction<const N: u32>(
    movement: usize,
    direction: MelodicDirection,
    positions: &[MelodicPosition],
    diagnostics: &mut Vec<RouteDiagnostic>,
) {
    let violates = positions.windows(2).any(|pair| {
        let difference = pair[1].absolute::<N>() - pair[0].absolute::<N>();
        match direction {
            MelodicDirection::Ascending => difference < 0,
            MelodicDirection::Descending => difference > 0,
        }
    });
    if violates {
        diagnostics.push(RouteDiagnostic::GestureDirectionViolation {
            movement,
            direction,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asymmetric_framework() -> DirectionalFramework<12> {
        DirectionalFramework::new(
            "test.directional",
            "12-edo-test",
            [0, 2, 4, 5, 7, 9, 11],
            [0, 2, 3, 5, 7, 8, 10],
            vec![MelodicPole {
                name: "home".into(),
                degree: 0,
                function: PoleFunction::Foundation,
            }],
            vec![CharacteristicGesture {
                name: "close".into(),
                intervals: vec![-2],
                direction: Some(MelodicDirection::Descending),
            }],
            vec![RegisterBand {
                name: "middle".into(),
                lowest: 0,
                highest: 0,
            }],
            vec![Cadence {
                name: "home.close".into(),
                final_pole: "home".into(),
                suffix_gesture: Some("close".into()),
            }],
        )
        .unwrap()
    }

    #[test]
    fn existing_directional_sub_gis_is_retained_and_certified() {
        let framework = asymmetric_framework();
        let carrier = framework.directed_sub_gis().unwrap();
        assert!(carrier.contains_ascent(11));
        assert!(!carrier.contains_descent(11));
        assert!(carrier.contains_descent(10));
        carrier.certify("test.directional").unwrap();
    }

    #[test]
    fn direction_changes_route_diagnostics() {
        let framework = asymmetric_framework();
        let legal = MelodicRoute::new(
            "legal",
            vec![
                RouteMovement::new(
                    "rise",
                    MovementKind::Traverse {
                        direction: MelodicDirection::Ascending,
                    },
                    vec![MelodicPosition::new(9, 0), MelodicPosition::new(11, 0)],
                )
                .unwrap(),
                RouteMovement::new(
                    "fall",
                    MovementKind::Traverse {
                        direction: MelodicDirection::Descending,
                    },
                    vec![MelodicPosition::new(10, 0), MelodicPosition::new(8, 0)],
                )
                .unwrap(),
            ],
        )
        .unwrap();
        assert!(framework.diagnose(&legal).is_empty());

        let wrong_direction = MelodicRoute::new(
            "wrong",
            vec![
                RouteMovement::new(
                    "fall.to.ascending-only",
                    MovementKind::Traverse {
                        direction: MelodicDirection::Descending,
                    },
                    vec![MelodicPosition::new(0, 1), MelodicPosition::new(11, 0)],
                )
                .unwrap(),
            ],
        )
        .unwrap();
        assert!(matches!(
            framework.diagnose(&wrong_direction).as_slice(),
            [RouteDiagnostic::DirectionalCarrierViolation {
                direction: MelodicDirection::Descending,
                ..
            }]
        ));
    }

    #[test]
    fn cadence_checks_pole_register_and_gesture_suffix() {
        let framework = asymmetric_framework();
        let movement = RouteMovement::new(
            "cadence",
            MovementKind::Cadence {
                cadence: "home.close".into(),
            },
            vec![MelodicPosition::new(2, 1), MelodicPosition::new(0, 1)],
        )
        .unwrap()
        .in_register("middle");
        let route = MelodicRoute::new("bad.register", vec![movement]).unwrap();
        assert_eq!(
            framework.diagnose(&route),
            vec![
                RouteDiagnostic::RegisterOutsideBand {
                    movement: 0,
                    position: 0,
                    band: "middle".into(),
                    register: 1,
                },
                RouteDiagnostic::RegisterOutsideBand {
                    movement: 0,
                    position: 1,
                    band: "middle".into(),
                    register: 1,
                },
            ]
        );
    }

    #[test]
    fn existing_pattern_transform_seams_use_directed_carriers() {
        let framework = asymmetric_framework();
        assert_eq!(framework.neighbor(69, 1) % 12, 11);
        assert_eq!(framework.neighbor(69, -1) % 12, 7);
    }

    #[test]
    fn duplicate_framework_names_are_rejected() {
        let error = DirectionalFramework::<12>::new(
            "duplicate",
            "12-edo",
            [0],
            [0],
            vec![
                MelodicPole {
                    name: "same".into(),
                    degree: 0,
                    function: PoleFunction::Foundation,
                },
                MelodicPole {
                    name: "same".into(),
                    degree: 0,
                    function: PoleFunction::Primary,
                },
            ],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            FrameworkError::DuplicateName { kind: "pole", .. }
        ));
    }
}
