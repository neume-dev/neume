//! Projection into Neume's shared diagrams, regions, and analysis overlays.

use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisError, AnalysisFrameRef, AnalysisKind, AnalysisMethod,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DiagramError, Entity, EntityId, EntityKey,
    EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText, ExtensionValue,
    FiniteInterval, HierarchyNode, MusicalContext, MusicalDiagram, MusicalRegion, PackageRef,
    ProvenanceSource, ReferenceError, RegionError, RegionSupport, Relation, RelationEndpoint,
    RelationKey, RelationKind, SourceReference,
};

use crate::{
    DirectionalFramework, FrameworkError, MelodicDirection, MelodicPosition, MelodicRoute,
    MovementKind, RouteDiagnostic, RouteMovement,
};

const ENTITY_MOVEMENT: &str = "neume.modal.entity.route_movement";
const RELATION_PRECEDES: &str = "neume.modal.relation.precedes";
const PACKAGE_KEY: &str = "org.neume.theory.directional_modal";
const PACKAGE_VERSION: &str = "1.0.0";

/// Shared structural representation of one high-level melodic route.
#[derive(Clone, Debug)]
pub struct RouteProjection {
    diagram: MusicalDiagram,
    route_region: MusicalRegion,
    movement_regions: Vec<MusicalRegion>,
    movement_entities: Vec<EntityId>,
}

impl RouteProjection {
    /// Return the immutable structural diagram.
    #[must_use]
    pub const fn diagram(&self) -> &MusicalDiagram {
        &self.diagram
    }

    /// Return the hierarchical region spanning the complete route.
    #[must_use]
    pub const fn route_region(&self) -> &MusicalRegion {
        &self.route_region
    }

    /// Return one hierarchical child region per movement.
    #[must_use]
    pub fn movement_regions(&self) -> &[MusicalRegion] {
        &self.movement_regions
    }

    /// Return the entity corresponding to each route movement, in route order.
    #[must_use]
    pub fn movement_entities(&self) -> &[EntityId] {
        &self.movement_entities
    }
}

/// Route projection paired with an explicit prescriptive analysis.
#[derive(Clone, Debug)]
pub struct RouteStructuralAnalysis {
    projection: RouteProjection,
    analysis: Analysis,
    diagnostics: Vec<RouteDiagnostic>,
}

impl RouteStructuralAnalysis {
    /// Return the projected diagram and regions.
    #[must_use]
    pub const fn projection(&self) -> &RouteProjection {
        &self.projection
    }

    /// Return the prescriptive analysis over the route region.
    #[must_use]
    pub const fn analysis(&self) -> &Analysis {
        &self.analysis
    }

    /// Return exact typed diagnostics retained alongside the analysis payload.
    #[must_use]
    pub fn diagnostics(&self) -> &[RouteDiagnostic] {
        &self.diagnostics
    }
}

/// Project a high-level route into shared entities, relations, and regions.
///
/// Each movement remains one entity with a typed payload containing its
/// function, register constraint, and complete register-aware position
/// sequence. Ordered `precedes` relations preserve the route. Hierarchical
/// child regions make movement boundaries available to later analyses.
///
/// # Errors
///
/// Returns a typed structural diagnostic if a stable key, payload, diagram,
/// hierarchy, or finite support cannot be constructed.
pub fn project_route(
    context: &MusicalContext,
    route: &MelodicRoute,
) -> Result<RouteProjection, RouteProjectionError> {
    let mut builder = MusicalDiagram::builder(context);
    let mut entities = Vec::with_capacity(route.movements.len());
    for (index, movement) in route.movements.iter().enumerate() {
        let entity = Entity::new(
            context,
            EntityKey::new(format!(
                "{}.movement.{index}.{}",
                route.name, movement.label
            ))?,
            EntityKind::new(ENTITY_MOVEMENT)?,
            movement_payload(&route.name, index, movement)?,
        );
        builder.add_entity(entity.clone())?;
        entities.push(entity);
    }
    let mut relation_ids = Vec::with_capacity(entities.len().saturating_sub(1));
    for (index, pair) in entities.windows(2).enumerate() {
        let relation = Relation::new(
            context,
            RelationKey::new(format!("{}.precedes.{index}", route.name))?,
            RelationKind::new(RELATION_PRECEDES)?,
            vec![
                RelationEndpoint::new(ExtensionKey::new("before")?, pair[0].id()),
                RelationEndpoint::new(ExtensionKey::new("after")?, pair[1].id()),
            ],
            ExtensionPayload::new(),
        )?;
        relation_ids.push(relation.id());
        builder.add_relation(relation)?;
    }
    let diagram = builder.build()?;
    let entity_ids = entities.iter().map(Entity::id).collect::<Vec<_>>();
    let route_end =
        i64::try_from(entities.len()).map_err(|_| RouteProjectionError::RouteTooLong {
            movements: entities.len(),
        })?;
    let extent = RegionSupport::Interval(FiniteInterval::new(0, route_end)?);
    let root = HierarchyNode::root(route.name.clone(), extent)?;
    let route_region = MusicalRegion::new(
        &diagram,
        RegionSupport::Hierarchy(root.clone()),
        entity_ids.iter().copied(),
        relation_ids,
    )?;
    let movement_regions = entities
        .iter()
        .enumerate()
        .map(|(index, entity)| {
            let start = i64::try_from(index).map_err(|_| RouteProjectionError::RouteTooLong {
                movements: entities.len(),
            })?;
            let end = start
                .checked_add(1)
                .ok_or(RouteProjectionError::RouteTooLong {
                    movements: entities.len(),
                })?;
            let child = HierarchyNode::child(
                &root,
                route.movements[index].label.clone(),
                RegionSupport::Interval(FiniteInterval::new(start, end)?),
            )?;
            MusicalRegion::new(&diagram, RegionSupport::Hierarchy(child), [entity.id()], [])
                .map_err(RouteProjectionError::from)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RouteProjection {
        diagram,
        route_region,
        movement_regions,
        movement_entities: entity_ids,
    })
}

/// Decode a route projected by [`project_route`].
///
/// # Errors
///
/// Returns a precise malformed-payload diagnostic rather than inventing
/// defaults when candidate data has lost movement, register, or function
/// information.
pub fn decode_route(diagram: &MusicalDiagram) -> Result<MelodicRoute, RouteProjectionError> {
    let expected_kind = EntityKind::new(ENTITY_MOVEMENT)?;
    let mut decoded = diagram
        .entities()
        .filter(|entity| entity.kind() == &expected_kind)
        .map(decode_movement)
        .collect::<Result<Vec<_>, _>>()?;
    if decoded.is_empty() {
        return Err(RouteProjectionError::Malformed(
            "diagram contains no modal route movements".into(),
        ));
    }
    decoded.sort_by_key(|movement| movement.0);
    for (expected, (actual, _, _)) in decoded.iter().enumerate() {
        if *actual != expected {
            return Err(RouteProjectionError::Malformed(format!(
                "movement indices must be contiguous from zero; expected {expected}, found {actual}"
            )));
        }
    }
    let route_name = decoded[0].1.clone();
    if decoded.iter().any(|(_, name, _)| *name != route_name) {
        return Err(RouteProjectionError::Malformed(
            "movement entities disagree about route identity".into(),
        ));
    }
    MelodicRoute::new(
        route_name,
        decoded
            .into_iter()
            .map(|(_, _, movement)| movement)
            .collect::<Vec<_>>(),
    )
    .map_err(RouteProjectionError::from)
}

/// Project and analyze a route using shared prescriptive analysis carriers.
///
/// Diagnostic codes and movement indices are preserved in the open analysis
/// payload. The full typed diagnostics remain available on the returned
/// bundle.
///
/// # Errors
///
/// Returns a typed framework or structural construction error.
pub fn analyze_route<const N: u32>(
    context: &MusicalContext,
    framework: &DirectionalFramework<N>,
    route: &MelodicRoute,
) -> Result<RouteStructuralAnalysis, RouteProjectionError> {
    let projection = project_route(context, route)?;
    let diagnostics = framework.diagnose(route);
    let payload = ExtensionPayload::from_fields([
        field(
            "framework",
            ExtensionValue::Text(ExtensionText::new(framework.name())?),
        )?,
        field(
            "diagnostics",
            ExtensionValue::Sequence(
                diagnostics
                    .iter()
                    .map(diagnostic_value)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        )?,
    ])?;
    let analysis = Analysis::new(
        context,
        projection.route_region(),
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.modal.directional_route", "1")?,
            AnalysisKind::new("neume.modal.route_admissibility")?,
            payload,
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.modal.framework_diagnostics")?,
                PackageRef::new(PACKAGE_KEY, PACKAGE_VERSION)?,
                [
                    ProvenanceSource::whole(SourceReference::new(
                        "neume.book.tutorials.hindustani.yaman",
                    )?),
                    ProvenanceSource::whole(SourceReference::new(
                        "neume.modal.directional_sub_gis",
                    )?),
                ],
                ExtensionPayload::new(),
            )?,
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )?;
    Ok(RouteStructuralAnalysis {
        projection,
        analysis,
        diagnostics,
    })
}

fn movement_payload(
    route_name: &str,
    index: usize,
    movement: &RouteMovement,
) -> Result<ExtensionPayload, RouteProjectionError> {
    let (kind, reference, direction) = encode_kind(&movement.kind);
    let mut fields = vec![
        field(
            "route_name",
            ExtensionValue::Text(ExtensionText::new(route_name)?),
        )?,
        field("movement_index", ExtensionValue::Count(index as u64))?,
        field(
            "movement_label",
            ExtensionValue::Text(ExtensionText::new(&movement.label)?),
        )?,
        field("movement_kind", symbol(kind)?)?,
        field(
            "positions",
            ExtensionValue::Sequence(
                movement
                    .positions
                    .iter()
                    .copied()
                    .map(position_value)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        )?,
    ];
    if let Some(reference) = reference {
        fields.push(field("movement_reference", symbol(reference)?)?);
    }
    if let Some(direction) = direction {
        fields.push(field("direction", symbol(direction)?)?);
    }
    if let Some(register_band) = &movement.register_band {
        fields.push(field("register_band", symbol(register_band)?)?);
    }
    ExtensionPayload::from_fields(fields).map_err(RouteProjectionError::from)
}

fn encode_kind(kind: &MovementKind) -> (&'static str, Option<&str>, Option<&'static str>) {
    match kind {
        MovementKind::Establish { pole } => ("establish", Some(pole), None),
        MovementKind::Approach { pole } => ("approach", Some(pole), None),
        MovementKind::Dwell { pole } => ("dwell", Some(pole), None),
        MovementKind::Traverse { direction } => (
            "traverse",
            None,
            Some(match direction {
                MelodicDirection::Ascending => "ascending",
                MelodicDirection::Descending => "descending",
            }),
        ),
        MovementKind::Gesture { gesture } => ("gesture", Some(gesture), None),
        MovementKind::Cadence { cadence } => ("cadence", Some(cadence), None),
    }
}

fn decode_movement(
    entity: &Entity,
) -> Result<(usize, String, RouteMovement), RouteProjectionError> {
    let payload = entity.payload();
    let route_name = text_value(payload, "route_name")?.to_owned();
    let index = usize::try_from(count_value(payload, "movement_index")?)
        .map_err(|_| RouteProjectionError::Malformed("movement index exceeds usize".into()))?;
    let label = text_value(payload, "movement_label")?.to_owned();
    let kind_name = symbol_value(payload, "movement_kind")?;
    let reference = optional_symbol_value(payload, "movement_reference")?;
    let direction = optional_symbol_value(payload, "direction")?;
    let kind = match kind_name {
        "establish" => MovementKind::Establish {
            pole: required_reference(reference, kind_name)?,
        },
        "approach" => MovementKind::Approach {
            pole: required_reference(reference, kind_name)?,
        },
        "dwell" => MovementKind::Dwell {
            pole: required_reference(reference, kind_name)?,
        },
        "gesture" => MovementKind::Gesture {
            gesture: required_reference(reference, kind_name)?,
        },
        "cadence" => MovementKind::Cadence {
            cadence: required_reference(reference, kind_name)?,
        },
        "traverse" => MovementKind::Traverse {
            direction: match direction {
                Some("ascending") => MelodicDirection::Ascending,
                Some("descending") => MelodicDirection::Descending,
                _ => {
                    return Err(RouteProjectionError::Malformed(
                        "traverse movement has no valid direction".into(),
                    ));
                }
            },
        },
        other => {
            return Err(RouteProjectionError::Malformed(format!(
                "unknown movement kind `{other}`"
            )));
        }
    };
    let positions = match value(payload, "positions")? {
        ExtensionValue::Sequence(values) => values
            .iter()
            .map(decode_position)
            .collect::<Result<Vec<_>, _>>()?,
        _ => {
            return Err(RouteProjectionError::Malformed(
                "`positions` is not a sequence".into(),
            ));
        }
    };
    let mut movement = RouteMovement::new(label, kind, positions)?;
    movement.register_band = optional_symbol_value(payload, "register_band")?.map(str::to_owned);
    Ok((index, route_name, movement))
}

fn position_value(position: MelodicPosition) -> Result<ExtensionValue, RouteProjectionError> {
    Ok(ExtensionValue::Record(ExtensionPayload::from_fields([
        field("degree", ExtensionValue::Count(u64::from(position.degree)))?,
        field(
            "register",
            ExtensionValue::Integer(i64::from(position.register)),
        )?,
    ])?))
}

fn decode_position(encoded: &ExtensionValue) -> Result<MelodicPosition, RouteProjectionError> {
    let ExtensionValue::Record(payload) = encoded else {
        return Err(RouteProjectionError::Malformed(
            "route position is not a record".into(),
        ));
    };
    let degree = u32::try_from(count_value(payload, "degree")?)
        .map_err(|_| RouteProjectionError::Malformed("degree exceeds u32".into()))?;
    let register = match value(payload, "register")? {
        ExtensionValue::Integer(value) => i16::try_from(*value)
            .map_err(|_| RouteProjectionError::Malformed("register exceeds i16".into()))?,
        _ => {
            return Err(RouteProjectionError::Malformed(
                "`register` is not an integer".into(),
            ));
        }
    };
    Ok(MelodicPosition::new(degree, register))
}

fn diagnostic_value(diagnostic: &RouteDiagnostic) -> Result<ExtensionValue, RouteProjectionError> {
    Ok(ExtensionValue::Record(ExtensionPayload::from_fields([
        field("code", symbol(diagnostic.code())?)?,
        field(
            "movement_index",
            ExtensionValue::Count(diagnostic.movement() as u64),
        )?,
    ])?))
}

fn field(key: &str, value: ExtensionValue) -> Result<ExtensionField, RouteProjectionError> {
    Ok(ExtensionField::new(ExtensionKey::new(key)?, value))
}

fn symbol(value: &str) -> Result<ExtensionValue, RouteProjectionError> {
    Ok(ExtensionValue::Symbol(ExtensionKey::new(value)?))
}

fn value<'a>(
    payload: &'a ExtensionPayload,
    key: &str,
) -> Result<&'a ExtensionValue, RouteProjectionError> {
    let key = ExtensionKey::new(key)?;
    payload.get(&key).ok_or_else(|| {
        RouteProjectionError::Malformed(format!("missing route payload field `{}`", key.as_str()))
    })
}

fn text_value<'a>(
    payload: &'a ExtensionPayload,
    key: &str,
) -> Result<&'a str, RouteProjectionError> {
    match value(payload, key)? {
        ExtensionValue::Text(value) => Ok(value.as_str()),
        _ => Err(RouteProjectionError::Malformed(format!(
            "`{key}` is not text"
        ))),
    }
}

fn count_value(payload: &ExtensionPayload, key: &str) -> Result<u64, RouteProjectionError> {
    match value(payload, key)? {
        ExtensionValue::Count(value) => Ok(*value),
        _ => Err(RouteProjectionError::Malformed(format!(
            "`{key}` is not a count"
        ))),
    }
}

fn symbol_value<'a>(
    payload: &'a ExtensionPayload,
    key: &str,
) -> Result<&'a str, RouteProjectionError> {
    match value(payload, key)? {
        ExtensionValue::Symbol(value) => Ok(value.as_str()),
        _ => Err(RouteProjectionError::Malformed(format!(
            "`{key}` is not a symbol"
        ))),
    }
}

fn optional_symbol_value<'a>(
    payload: &'a ExtensionPayload,
    key: &str,
) -> Result<Option<&'a str>, RouteProjectionError> {
    let extension_key = ExtensionKey::new(key)?;
    match payload.get(&extension_key) {
        Some(ExtensionValue::Symbol(value)) => Ok(Some(value.as_str())),
        Some(_) => Err(RouteProjectionError::Malformed(format!(
            "`{key}` is not a symbol"
        ))),
        None => Ok(None),
    }
}

fn required_reference(reference: Option<&str>, kind: &str) -> Result<String, RouteProjectionError> {
    reference.map(str::to_owned).ok_or_else(|| {
        RouteProjectionError::Malformed(format!("`{kind}` movement has no reference"))
    })
}

/// Structural route projection failure.
#[derive(Debug, thiserror::Error)]
pub enum RouteProjectionError {
    /// Stable structural name was invalid.
    #[error(transparent)]
    Reference(#[from] ReferenceError),
    /// Extension payload or diagram construction failed.
    #[error(transparent)]
    Diagram(#[from] DiagramError),
    /// Region or hierarchy construction failed.
    #[error(transparent)]
    Region(#[from] RegionError),
    /// Analysis construction failed.
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    /// Route construction failed.
    #[error(transparent)]
    Framework(#[from] FrameworkError),
    /// Route length could not be represented in the shared finite interval.
    #[error("route with {movements} movements is too long for structural support")]
    RouteTooLong {
        /// Movement count.
        movements: usize,
    },
    /// A projected candidate payload was incomplete or ill-typed.
    #[error("malformed projected route: {0}")]
    Malformed(String),
}

#[cfg(test)]
mod tests {
    use neume_structure::{
        DeterministicSeedPath, ModelContextRequirements, ModelRef, TemporalContext, TheoryRef,
    };

    use super::*;
    use crate::{pedagogical_yaman, pedagogical_yaman_opening};

    fn context() -> MusicalContext {
        let theory = TheoryRef::new("directional_melodic", "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "pedagogical_yaman",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(47),
        )
        .build()
        .unwrap()
    }

    #[test]
    fn route_round_trips_without_erasing_movements_or_register() {
        let route = pedagogical_yaman_opening().unwrap();
        let projection = project_route(&context(), &route).unwrap();
        assert_eq!(decode_route(projection.diagram()).unwrap(), route);
        assert_eq!(projection.movement_entities().len(), route.movements.len());
        assert_eq!(projection.movement_regions().len(), route.movements.len());
        assert_eq!(
            projection.diagram().relations().count(),
            route.movements.len() - 1
        );
    }

    #[test]
    fn prescriptive_analysis_uses_shared_region_and_retains_diagnostics() {
        let framework = pedagogical_yaman().unwrap();
        let route = pedagogical_yaman_opening().unwrap();
        let bundle = analyze_route(&context(), &framework, &route).unwrap();
        assert!(bundle.diagnostics().is_empty());
        assert_eq!(
            bundle.analysis().region_id(),
            bundle.projection().route_region().id()
        );
        assert_eq!(bundle.analysis().status(), AnalysisStatus::Prescriptive);
    }

    #[test]
    fn wrong_direction_reaches_shared_analysis_as_structured_evidence() {
        let framework = pedagogical_yaman().unwrap();
        let route = MelodicRoute::new(
            "wrong.direction",
            vec![
                RouteMovement::new(
                    "claimed.ascent",
                    MovementKind::Traverse {
                        direction: MelodicDirection::Ascending,
                    },
                    vec![MelodicPosition::new(20, 0), MelodicPosition::new(13, 0)],
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let bundle = analyze_route(&context(), &framework, &route).unwrap();
        assert_eq!(
            bundle.diagnostics(),
            [RouteDiagnostic::DeclaredDirectionViolation {
                movement: 0,
                transition: 0,
                declared: MelodicDirection::Ascending,
                actual: MelodicDirection::Descending,
            }]
        );
        let key = ExtensionKey::new("diagnostics").unwrap();
        assert!(matches!(
            bundle.analysis().payload().get(&key),
            Some(ExtensionValue::Sequence(values)) if values.len() == 1
        ));
    }
}
