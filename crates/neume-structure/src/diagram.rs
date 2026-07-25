//! Finite, theory-indexed musical diagrams.
//!
//! A diagram is a finite attributed hypergraph under one explicit theory,
//! model, and context. The structural layer deliberately does not reserve
//! entity or relation kinds for Western pitch, rhythm, or any other musical
//! domain. Libraries and theory packages introduce those meanings with
//! validated [`EntityKind`], [`RelationKind`], and [`ExtensionPayload`] values.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use neume_core::CanonicalBytes;
use serde::{Deserialize, Serialize};

use crate::reference::{ReferenceError, validate_reference};
use crate::{
    ContextId, DiagramId, EntityId, ModelId, MusicalContext, RelationId, TheoryId, TuningRatio,
};

macro_rules! define_stable_name {
    ($(#[$meta:meta])* $name:ident, $kind:literal) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Construct a validated stable name.
            ///
            /// # Errors
            ///
            /// Returns [`ReferenceError`] when the name is empty or contains
            /// whitespace or control characters.
            pub fn new(value: impl Into<String>) -> Result<Self, ReferenceError> {
                validate_reference($kind, value).map(Self)
            }

            /// Return the stable text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = ReferenceError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

define_stable_name!(
    /// Stable, package-defined kind of a musical entity.
    EntityKind,
    "entity kind"
);
define_stable_name!(
    /// Stable, package-defined kind of a musical relation.
    RelationKind,
    "relation kind"
);
define_stable_name!(
    /// Stable semantic key distinguishing an entity within a context.
    EntityKey,
    "entity key"
);
define_stable_name!(
    /// Stable semantic key distinguishing a relation within a context.
    RelationKey,
    "relation key"
);
define_stable_name!(
    /// Stable name of an extension field or relation-endpoint role.
    ExtensionKey,
    "extension key"
);

/// Validated human-readable extension text.
///
/// Unlike stable keys, text may contain spaces and may be empty. Control
/// characters are rejected so text has one portable semantic representation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ExtensionText(String);

impl ExtensionText {
    /// Construct validated extension text.
    ///
    /// # Errors
    ///
    /// Returns [`DiagramError::InvalidExtensionText`] when a control
    /// character is present.
    pub fn new(value: impl Into<String>) -> Result<Self, DiagramError> {
        let value = value.into();
        if let Some((index, character)) = value
            .char_indices()
            .find(|(_, character)| character.is_control())
        {
            return Err(DiagramError::InvalidExtensionText { index, character });
        }
        Ok(Self(value))
    }

    /// Return the text value.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ExtensionText {
    type Error = DiagramError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ExtensionText> for String {
    fn from(value: ExtensionText) -> Self {
        value.0
    }
}

/// One typed value in an open extension payload.
///
/// This closed set of data representations keeps every value Rust-validated
/// while the names and combinations of fields remain open to theory packages.
/// Exact ratios are used instead of ambiguous floating-point numbers.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ExtensionValue {
    /// Boolean property.
    Boolean(bool),
    /// Signed integer property.
    Integer(i64),
    /// Unsigned integer property.
    Count(u64),
    /// Positive, reduced exact ratio.
    Ratio(TuningRatio),
    /// Validated human-readable text.
    Text(ExtensionText),
    /// Stable symbolic value.
    Symbol(ExtensionKey),
    /// Ordered heterogeneous sequence.
    Sequence(Vec<ExtensionValue>),
    /// Nested, key-unique extension record.
    Record(ExtensionPayload),
}

/// One named extension field.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExtensionField {
    key: ExtensionKey,
    value: ExtensionValue,
}

impl ExtensionField {
    /// Construct a named extension field.
    #[must_use]
    pub const fn new(key: ExtensionKey, value: ExtensionValue) -> Self {
        Self { key, value }
    }

    /// Return the field name.
    #[must_use]
    pub const fn key(&self) -> &ExtensionKey {
        &self.key
    }

    /// Return the typed field value.
    #[must_use]
    pub const fn value(&self) -> &ExtensionValue {
        &self.value
    }
}

/// A deterministic, key-unique open extension payload.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "ExtensionPayloadWire", into = "ExtensionPayloadWire")]
pub struct ExtensionPayload {
    fields: BTreeMap<ExtensionKey, ExtensionValue>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ExtensionPayloadWire {
    fields: Vec<ExtensionField>,
}

impl ExtensionPayload {
    /// Construct an empty extension payload.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            fields: BTreeMap::new(),
        }
    }

    /// Construct a payload from named fields.
    ///
    /// Input order has no semantic effect.
    ///
    /// # Errors
    ///
    /// Returns [`DiagramError::DuplicateExtensionField`] when a key occurs
    /// more than once.
    pub fn from_fields(
        fields: impl IntoIterator<Item = ExtensionField>,
    ) -> Result<Self, DiagramError> {
        let mut payload = Self::new();
        for field in fields {
            payload.insert(field.key, field.value)?;
        }
        Ok(payload)
    }

    /// Insert one key-unique field.
    ///
    /// # Errors
    ///
    /// Returns [`DiagramError::DuplicateExtensionField`] when `key` already
    /// exists.
    pub fn insert(&mut self, key: ExtensionKey, value: ExtensionValue) -> Result<(), DiagramError> {
        if self.fields.contains_key(&key) {
            return Err(DiagramError::DuplicateExtensionField { key });
        }
        self.fields.insert(key, value);
        Ok(())
    }

    /// Return a field by stable name.
    #[must_use]
    pub fn get(&self, key: &ExtensionKey) -> Option<&ExtensionValue> {
        self.fields.get(key)
    }

    /// Iterate over fields in canonical key order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&ExtensionKey, &ExtensionValue)> {
        self.fields.iter()
    }

    /// Return the number of fields.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Return whether there are no fields.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// Return the canonical field/value encoding of this payload.
    ///
    /// Structural owner crates use these bytes when deriving stable identities
    /// without depending on a serialization format or debug representation.
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        canonical_payload(self)
    }
}

impl From<ExtensionPayload> for ExtensionPayloadWire {
    fn from(value: ExtensionPayload) -> Self {
        Self {
            fields: value
                .fields
                .into_iter()
                .map(|(key, value)| ExtensionField { key, value })
                .collect(),
        }
    }
}

impl TryFrom<ExtensionPayloadWire> for ExtensionPayload {
    type Error = DiagramError;

    fn try_from(value: ExtensionPayloadWire) -> Result<Self, Self::Error> {
        Self::from_fields(value.fields)
    }
}

/// Theory, model, and context identities shared by one diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DiagramScope {
    theory: TheoryId,
    model: ModelId,
    context: ContextId,
}

impl DiagramScope {
    /// Capture the explicit structural scope of a validated musical context.
    #[must_use]
    pub fn from_context(context: &MusicalContext) -> Self {
        Self {
            theory: context.theory().id(),
            model: context.model().id(),
            context: context.id(),
        }
    }

    /// Return the theory identity.
    #[must_use]
    pub const fn theory_id(self) -> TheoryId {
        self.theory
    }

    /// Return the model identity.
    #[must_use]
    pub const fn model_id(self) -> ModelId {
        self.model
    }

    /// Return the context identity.
    #[must_use]
    pub const fn context_id(self) -> ContextId {
        self.context
    }
}

/// One typed entity in a musical diagram.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "EntityWire", into = "EntityWire")]
pub struct Entity {
    id: EntityId,
    scope: DiagramScope,
    key: EntityKey,
    kind: EntityKind,
    payload: ExtensionPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct EntityWire {
    id: EntityId,
    scope: DiagramScope,
    key: EntityKey,
    kind: EntityKind,
    payload: ExtensionPayload,
}

impl Entity {
    /// Construct a typed entity under a validated context.
    #[must_use]
    pub fn new(
        context: &MusicalContext,
        key: EntityKey,
        kind: EntityKind,
        payload: ExtensionPayload,
    ) -> Self {
        Self::from_scope(DiagramScope::from_context(context), key, kind, payload)
    }

    fn from_scope(
        scope: DiagramScope,
        key: EntityKey,
        kind: EntityKind,
        payload: ExtensionPayload,
    ) -> Self {
        let id = derive_entity_id(scope, &key, &kind, &payload);
        Self {
            id,
            scope,
            key,
            kind,
            payload,
        }
    }

    /// Return the canonical entity identity.
    #[must_use]
    pub const fn id(&self) -> EntityId {
        self.id
    }

    /// Return the entity's theory/model/context scope.
    #[must_use]
    pub const fn scope(&self) -> DiagramScope {
        self.scope
    }

    /// Return the stable semantic key.
    #[must_use]
    pub const fn key(&self) -> &EntityKey {
        &self.key
    }

    /// Return the package-defined entity kind.
    #[must_use]
    pub const fn kind(&self) -> &EntityKind {
        &self.kind
    }

    /// Return the open typed payload.
    #[must_use]
    pub const fn payload(&self) -> &ExtensionPayload {
        &self.payload
    }
}

impl From<Entity> for EntityWire {
    fn from(value: Entity) -> Self {
        Self {
            id: value.id,
            scope: value.scope,
            key: value.key,
            kind: value.kind,
            payload: value.payload,
        }
    }
}

impl TryFrom<EntityWire> for Entity {
    type Error = DiagramError;

    fn try_from(value: EntityWire) -> Result<Self, Self::Error> {
        let entity = Self::from_scope(value.scope, value.key, value.kind, value.payload);
        if entity.id != value.id {
            return Err(DiagramError::StoredIdentityMismatch { carrier: "entity" });
        }
        Ok(entity)
    }
}

/// One role-labelled endpoint of a relation.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RelationEndpoint {
    role: ExtensionKey,
    entity_id: EntityId,
}

impl RelationEndpoint {
    /// Construct a role-labelled endpoint.
    #[must_use]
    pub const fn new(role: ExtensionKey, entity_id: EntityId) -> Self {
        Self { role, entity_id }
    }

    /// Return the package-defined endpoint role.
    #[must_use]
    pub const fn role(&self) -> &ExtensionKey {
        &self.role
    }

    /// Return the referenced entity.
    #[must_use]
    pub const fn entity_id(&self) -> EntityId {
        self.entity_id
    }
}

/// One typed, ordered hyper-relation in a musical diagram.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RelationWire", into = "RelationWire")]
pub struct Relation {
    id: RelationId,
    scope: DiagramScope,
    key: RelationKey,
    kind: RelationKind,
    endpoints: Vec<RelationEndpoint>,
    payload: ExtensionPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RelationWire {
    id: RelationId,
    scope: DiagramScope,
    key: RelationKey,
    kind: RelationKind,
    endpoints: Vec<RelationEndpoint>,
    payload: ExtensionPayload,
}

impl Relation {
    /// Construct a typed relation under a validated context.
    ///
    /// Endpoint existence is validated when the relation is inserted into a
    /// [`MusicalDiagram`].
    ///
    /// # Errors
    ///
    /// Returns [`DiagramError::EmptyRelation`] when no endpoints are supplied.
    pub fn new(
        context: &MusicalContext,
        key: RelationKey,
        kind: RelationKind,
        endpoints: impl Into<Vec<RelationEndpoint>>,
        payload: ExtensionPayload,
    ) -> Result<Self, DiagramError> {
        Self::from_scope(
            DiagramScope::from_context(context),
            key,
            kind,
            endpoints.into(),
            payload,
        )
    }

    fn from_scope(
        scope: DiagramScope,
        key: RelationKey,
        kind: RelationKind,
        endpoints: Vec<RelationEndpoint>,
        payload: ExtensionPayload,
    ) -> Result<Self, DiagramError> {
        if endpoints.is_empty() {
            return Err(DiagramError::EmptyRelation);
        }
        let id = derive_relation_id(scope, &key, &kind, &endpoints, &payload);
        Ok(Self {
            id,
            scope,
            key,
            kind,
            endpoints,
            payload,
        })
    }

    /// Return the canonical relation identity.
    #[must_use]
    pub const fn id(&self) -> RelationId {
        self.id
    }

    /// Return the relation's theory/model/context scope.
    #[must_use]
    pub const fn scope(&self) -> DiagramScope {
        self.scope
    }

    /// Return the stable semantic key.
    #[must_use]
    pub const fn key(&self) -> &RelationKey {
        &self.key
    }

    /// Return the package-defined relation kind.
    #[must_use]
    pub const fn kind(&self) -> &RelationKind {
        &self.kind
    }

    /// Return ordered, role-labelled endpoints.
    #[must_use]
    pub fn endpoints(&self) -> &[RelationEndpoint] {
        &self.endpoints
    }

    /// Return the open typed payload.
    #[must_use]
    pub const fn payload(&self) -> &ExtensionPayload {
        &self.payload
    }

    /// Return whether this relation references `entity_id`.
    #[must_use]
    pub fn touches(&self, entity_id: EntityId) -> bool {
        self.endpoints
            .iter()
            .any(|endpoint| endpoint.entity_id == entity_id)
    }
}

impl From<Relation> for RelationWire {
    fn from(value: Relation) -> Self {
        Self {
            id: value.id,
            scope: value.scope,
            key: value.key,
            kind: value.kind,
            endpoints: value.endpoints,
            payload: value.payload,
        }
    }
}

impl TryFrom<RelationWire> for Relation {
    type Error = DiagramError;

    fn try_from(value: RelationWire) -> Result<Self, Self::Error> {
        let relation = Self::from_scope(
            value.scope,
            value.key,
            value.kind,
            value.endpoints,
            value.payload,
        )?;
        if relation.id != value.id {
            return Err(DiagramError::StoredIdentityMismatch {
                carrier: "relation",
            });
        }
        Ok(relation)
    }
}

/// A validated finite musical hypergraph under one explicit scope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "MusicalDiagramWire", into = "MusicalDiagramWire")]
pub struct MusicalDiagram {
    id: DiagramId,
    scope: DiagramScope,
    entities: BTreeMap<EntityId, Entity>,
    relations: BTreeMap<RelationId, Relation>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MusicalDiagramWire {
    id: DiagramId,
    scope: DiagramScope,
    entities: Vec<Entity>,
    relations: Vec<Relation>,
}

impl MusicalDiagram {
    /// Start a validated diagram builder under `context`.
    #[must_use]
    pub fn builder(context: &MusicalContext) -> MusicalDiagramBuilder {
        MusicalDiagramBuilder::new(context)
    }

    /// Return the canonical diagram identity.
    #[must_use]
    pub const fn id(&self) -> DiagramId {
        self.id
    }

    /// Return the diagram's theory/model/context scope.
    #[must_use]
    pub const fn scope(&self) -> DiagramScope {
        self.scope
    }

    /// Iterate over entities in canonical identity order.
    pub fn entities(&self) -> impl ExactSizeIterator<Item = &Entity> {
        self.entities.values()
    }

    /// Iterate over relations in canonical identity order.
    pub fn relations(&self) -> impl ExactSizeIterator<Item = &Relation> {
        self.relations.values()
    }

    /// Return an entity by identity.
    #[must_use]
    pub fn entity(&self, id: EntityId) -> Option<&Entity> {
        self.entities.get(&id)
    }

    /// Return a relation by identity.
    #[must_use]
    pub fn relation(&self, id: RelationId) -> Option<&Relation> {
        self.relations.get(&id)
    }

    /// Iterate over every relation touching an entity.
    pub fn relations_touching(&self, entity_id: EntityId) -> impl Iterator<Item = &Relation> {
        self.relations
            .values()
            .filter(move |relation| relation.touches(entity_id))
    }

    /// Return directly adjacent entities in canonical identity order.
    ///
    /// Relations are treated as undirected hyperedges for structural
    /// adjacency. Endpoint roles remain available to callers that need
    /// directed or role-sensitive traversal.
    ///
    /// # Errors
    ///
    /// Returns [`DiagramError::MissingEntity`] when the source is absent.
    pub fn neighbors(&self, entity_id: EntityId) -> Result<Vec<EntityId>, DiagramError> {
        self.require_entity(entity_id)?;
        let mut neighbors = BTreeSet::new();
        for relation in self.relations_touching(entity_id) {
            for endpoint in &relation.endpoints {
                if endpoint.entity_id != entity_id {
                    neighbors.insert(endpoint.entity_id);
                }
            }
        }
        Ok(neighbors.into_iter().collect())
    }

    /// Breadth-first traverse the connected component containing `start`.
    ///
    /// Ties are resolved by canonical entity identity, so traversal is
    /// deterministic across insertion orders.
    ///
    /// # Errors
    ///
    /// Returns [`DiagramError::MissingEntity`] when `start` is absent.
    pub fn traverse_from(&self, start: EntityId) -> Result<Vec<EntityId>, DiagramError> {
        self.require_entity(start)?;
        let mut visited = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        let mut traversal = Vec::new();
        while let Some(entity_id) = queue.pop_front() {
            traversal.push(entity_id);
            for neighbor in self.neighbors(entity_id)? {
                if visited.insert(neighbor) {
                    queue.push_back(neighbor);
                }
            }
        }
        Ok(traversal)
    }

    /// Produce the induced restriction to a set of entities.
    ///
    /// A relation is retained exactly when all of its endpoints are selected.
    ///
    /// # Errors
    ///
    /// Returns [`DiagramError::MissingEntity`] if any requested entity is not
    /// present.
    pub fn restrict(
        &self,
        selected: impl IntoIterator<Item = EntityId>,
    ) -> Result<Self, DiagramError> {
        let selected = selected.into_iter().collect::<BTreeSet<_>>();
        for entity_id in &selected {
            self.require_entity(*entity_id)?;
        }
        let entities = self
            .entities
            .iter()
            .filter(|(id, _)| selected.contains(id))
            .map(|(id, entity)| (*id, entity.clone()))
            .collect();
        let relations = self
            .relations
            .iter()
            .filter(|(_, relation)| {
                relation
                    .endpoints
                    .iter()
                    .all(|endpoint| selected.contains(&endpoint.entity_id))
            })
            .map(|(id, relation)| (*id, relation.clone()))
            .collect();
        Self::from_maps(self.scope, entities, relations)
    }

    /// Form the set-theoretic union of two diagrams in the same scope.
    ///
    /// Equal canonical entities and relations are shared. A digest collision
    /// with unequal semantic content is reported rather than silently merged.
    ///
    /// # Errors
    ///
    /// Returns a typed scope or identity-collision diagnostic.
    pub fn union(&self, other: &Self) -> Result<Self, DiagramError> {
        validate_scope(self.scope, other.scope, DiagramCarrier::Diagram(other.id))?;
        let mut entities = self.entities.clone();
        for (id, entity) in &other.entities {
            if let Some(existing) = entities.get(id) {
                if existing != entity {
                    return Err(DiagramError::EntityIdentityCollision { id: *id });
                }
            } else {
                entities.insert(*id, entity.clone());
            }
        }
        let mut relations = self.relations.clone();
        for (id, relation) in &other.relations {
            if let Some(existing) = relations.get(id) {
                if existing != relation {
                    return Err(DiagramError::RelationIdentityCollision { id: *id });
                }
            } else {
                relations.insert(*id, relation.clone());
            }
        }
        Self::from_maps(self.scope, entities, relations)
    }

    /// Substitute one entity and rewrite every relation endpoint that names it.
    ///
    /// Relations are re-identified from their rewritten semantics. If
    /// substitution makes two formerly distinct relations identical, the
    /// result contains that relation once.
    ///
    /// # Errors
    ///
    /// Returns a typed missing-entity, scope, or identity-collision
    /// diagnostic.
    pub fn substitute(&self, target: EntityId, replacement: &Entity) -> Result<Self, DiagramError> {
        self.require_entity(target)?;
        validate_scope(
            self.scope,
            replacement.scope,
            DiagramCarrier::Entity(replacement.id),
        )?;

        let mut entities = self.entities.clone();
        entities.remove(&target);
        if let Some(existing) = entities.get(&replacement.id) {
            if existing != replacement {
                return Err(DiagramError::EntityIdentityCollision { id: replacement.id });
            }
        } else {
            entities.insert(replacement.id, replacement.clone());
        }

        let mut relations = BTreeMap::new();
        for relation in self.relations.values() {
            let endpoints = relation
                .endpoints
                .iter()
                .map(|endpoint| {
                    RelationEndpoint::new(
                        endpoint.role.clone(),
                        if endpoint.entity_id == target {
                            replacement.id
                        } else {
                            endpoint.entity_id
                        },
                    )
                })
                .collect();
            let rewritten = Relation::from_scope(
                relation.scope,
                relation.key.clone(),
                relation.kind.clone(),
                endpoints,
                relation.payload.clone(),
            )?;
            if let Some(existing) = relations.get(&rewritten.id) {
                if existing != &rewritten {
                    return Err(DiagramError::RelationIdentityCollision { id: rewritten.id });
                }
            } else {
                relations.insert(rewritten.id, rewritten);
            }
        }
        Self::from_maps(self.scope, entities, relations)
    }

    fn require_entity(&self, entity_id: EntityId) -> Result<(), DiagramError> {
        if self.entities.contains_key(&entity_id) {
            Ok(())
        } else {
            Err(DiagramError::MissingEntity { entity_id })
        }
    }

    fn from_maps(
        scope: DiagramScope,
        entities: BTreeMap<EntityId, Entity>,
        relations: BTreeMap<RelationId, Relation>,
    ) -> Result<Self, DiagramError> {
        validate_contents(scope, &entities, &relations)?;
        let id = derive_diagram_id(scope, entities.keys().copied(), relations.keys().copied());
        Ok(Self {
            id,
            scope,
            entities,
            relations,
        })
    }
}

impl From<MusicalDiagram> for MusicalDiagramWire {
    fn from(value: MusicalDiagram) -> Self {
        Self {
            id: value.id,
            scope: value.scope,
            entities: value.entities.into_values().collect(),
            relations: value.relations.into_values().collect(),
        }
    }
}

impl TryFrom<MusicalDiagramWire> for MusicalDiagram {
    type Error = DiagramError;

    fn try_from(value: MusicalDiagramWire) -> Result<Self, Self::Error> {
        let mut builder = MusicalDiagramBuilder::from_scope(value.scope);
        for entity in value.entities {
            builder.add_entity(entity)?;
        }
        for relation in value.relations {
            builder.add_relation(relation)?;
        }
        let diagram = builder.build()?;
        if diagram.id != value.id {
            return Err(DiagramError::StoredIdentityMismatch { carrier: "diagram" });
        }
        Ok(diagram)
    }
}

/// Incremental validated builder for a [`MusicalDiagram`].
#[derive(Clone, Debug)]
pub struct MusicalDiagramBuilder {
    scope: DiagramScope,
    entities: BTreeMap<EntityId, Entity>,
    relations: BTreeMap<RelationId, Relation>,
}

impl MusicalDiagramBuilder {
    /// Construct an empty builder under `context`.
    #[must_use]
    pub fn new(context: &MusicalContext) -> Self {
        Self::from_scope(DiagramScope::from_context(context))
    }

    fn from_scope(scope: DiagramScope) -> Self {
        Self {
            scope,
            entities: BTreeMap::new(),
            relations: BTreeMap::new(),
        }
    }

    /// Add one entity, checking scope and duplicate identity.
    ///
    /// Relations may be added before their endpoints. Existence is checked by
    /// [`Self::build`].
    ///
    /// # Errors
    ///
    /// Returns a typed scope, duplicate, or identity-collision diagnostic.
    pub fn add_entity(&mut self, entity: Entity) -> Result<(), DiagramError> {
        validate_scope(self.scope, entity.scope, DiagramCarrier::Entity(entity.id))?;
        if let Some(existing) = self.entities.get(&entity.id) {
            return if existing == &entity {
                Err(DiagramError::DuplicateEntity { id: entity.id })
            } else {
                Err(DiagramError::EntityIdentityCollision { id: entity.id })
            };
        }
        self.entities.insert(entity.id, entity);
        Ok(())
    }

    /// Add one relation, checking scope and duplicate identity.
    ///
    /// # Errors
    ///
    /// Returns a typed scope, duplicate, or identity-collision diagnostic.
    pub fn add_relation(&mut self, relation: Relation) -> Result<(), DiagramError> {
        validate_scope(
            self.scope,
            relation.scope,
            DiagramCarrier::Relation(relation.id),
        )?;
        if let Some(existing) = self.relations.get(&relation.id) {
            return if existing == &relation {
                Err(DiagramError::DuplicateRelation { id: relation.id })
            } else {
                Err(DiagramError::RelationIdentityCollision { id: relation.id })
            };
        }
        self.relations.insert(relation.id, relation);
        Ok(())
    }

    /// Validate all endpoints and derive the canonical diagram identity.
    ///
    /// # Errors
    ///
    /// Returns [`DiagramError::DanglingEndpoint`] for any endpoint not
    /// represented by an entity in this builder.
    pub fn build(self) -> Result<MusicalDiagram, DiagramError> {
        MusicalDiagram::from_maps(self.scope, self.entities, self.relations)
    }
}

/// Structural carrier named by a diagram diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagramCarrier {
    /// Entity carrier.
    Entity(EntityId),
    /// Relation carrier.
    Relation(RelationId),
    /// Another diagram.
    Diagram(DiagramId),
}

/// One component of a diagram scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeField {
    /// Musical theory.
    Theory,
    /// Concrete theory model.
    Model,
    /// Explicit interpretation context.
    Context,
}

/// Typed identity appearing in a scope diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeIdentity {
    /// Theory identity.
    Theory(TheoryId),
    /// Model identity.
    Model(ModelId),
    /// Context identity.
    Context(ContextId),
}

/// Diagram construction or operation diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DiagramError {
    /// Stable entity/relation/extension name was invalid.
    #[error(transparent)]
    Reference(#[from] ReferenceError),
    /// Human-readable extension text contained a control character.
    #[error("extension text contains control character {character:?} at byte index {index}")]
    InvalidExtensionText {
        /// Byte index of the invalid character.
        index: usize,
        /// Invalid control character.
        character: char,
    },
    /// The same field name occurred twice in one payload.
    #[error("extension field `{}` occurs more than once", key.as_str())]
    DuplicateExtensionField {
        /// Duplicated field key.
        key: ExtensionKey,
    },
    /// A relation did not name any endpoints.
    #[error("a musical relation must have at least one endpoint")]
    EmptyRelation,
    /// A carrier was indexed by another theory, model, or context.
    #[error("{carrier:?} has incompatible {field:?} scope: expected {expected:?}, got {actual:?}")]
    ScopeMismatch {
        /// Entity, relation, or diagram with incompatible scope.
        carrier: DiagramCarrier,
        /// Mismatched scope field.
        field: ScopeField,
        /// Required identity.
        expected: ScopeIdentity,
        /// Supplied identity.
        actual: ScopeIdentity,
    },
    /// An entity was inserted more than once.
    #[error("entity {id} occurs more than once")]
    DuplicateEntity {
        /// Duplicated entity identity.
        id: EntityId,
    },
    /// A relation was inserted more than once.
    #[error("relation {id} occurs more than once")]
    DuplicateRelation {
        /// Duplicated relation identity.
        id: RelationId,
    },
    /// Unequal entities unexpectedly shared one semantic digest.
    #[error("unequal entities share identity {id}")]
    EntityIdentityCollision {
        /// Colliding entity identity.
        id: EntityId,
    },
    /// Unequal relations unexpectedly shared one semantic digest.
    #[error("unequal relations share identity {id}")]
    RelationIdentityCollision {
        /// Colliding relation identity.
        id: RelationId,
    },
    /// A relation endpoint referenced no entity in its diagram.
    #[error(
        "relation {relation_id} endpoint {endpoint_index} references missing entity {entity_id}"
    )]
    DanglingEndpoint {
        /// Relation containing the endpoint.
        relation_id: RelationId,
        /// Zero-based endpoint index.
        endpoint_index: usize,
        /// Missing entity identity.
        entity_id: EntityId,
    },
    /// A requested entity was not present.
    #[error("diagram does not contain entity {entity_id}")]
    MissingEntity {
        /// Missing entity identity.
        entity_id: EntityId,
    },
    /// A serialized semantic identity did not match canonical content.
    #[error("stored {carrier} identity does not match canonical semantic content")]
    StoredIdentityMismatch {
        /// Carrier whose identity was invalid.
        carrier: &'static str,
    },
}

fn validate_scope(
    expected: DiagramScope,
    actual: DiagramScope,
    carrier: DiagramCarrier,
) -> Result<(), DiagramError> {
    if expected.theory != actual.theory {
        return Err(DiagramError::ScopeMismatch {
            carrier,
            field: ScopeField::Theory,
            expected: ScopeIdentity::Theory(expected.theory),
            actual: ScopeIdentity::Theory(actual.theory),
        });
    }
    if expected.model != actual.model {
        return Err(DiagramError::ScopeMismatch {
            carrier,
            field: ScopeField::Model,
            expected: ScopeIdentity::Model(expected.model),
            actual: ScopeIdentity::Model(actual.model),
        });
    }
    if expected.context != actual.context {
        return Err(DiagramError::ScopeMismatch {
            carrier,
            field: ScopeField::Context,
            expected: ScopeIdentity::Context(expected.context),
            actual: ScopeIdentity::Context(actual.context),
        });
    }
    Ok(())
}

fn validate_contents(
    scope: DiagramScope,
    entities: &BTreeMap<EntityId, Entity>,
    relations: &BTreeMap<RelationId, Relation>,
) -> Result<(), DiagramError> {
    for entity in entities.values() {
        validate_scope(scope, entity.scope, DiagramCarrier::Entity(entity.id))?;
    }
    for relation in relations.values() {
        validate_scope(scope, relation.scope, DiagramCarrier::Relation(relation.id))?;
        for (endpoint_index, endpoint) in relation.endpoints.iter().enumerate() {
            if !entities.contains_key(&endpoint.entity_id) {
                return Err(DiagramError::DanglingEndpoint {
                    relation_id: relation.id,
                    endpoint_index,
                    entity_id: endpoint.entity_id,
                });
            }
        }
    }
    Ok(())
}

fn derive_entity_id(
    scope: DiagramScope,
    key: &EntityKey,
    kind: &EntityKind,
    payload: &ExtensionPayload,
) -> EntityId {
    let mut canonical = CanonicalBytes::new();
    push_scope(&mut canonical, scope);
    canonical.push_str("key", key.as_str());
    canonical.push_str("kind", kind.as_str());
    canonical.push_bytes("payload", &canonical_payload(payload));
    EntityId::from_parent(scope.context, &canonical)
}

fn derive_relation_id(
    scope: DiagramScope,
    key: &RelationKey,
    kind: &RelationKind,
    endpoints: &[RelationEndpoint],
    payload: &ExtensionPayload,
) -> RelationId {
    let mut canonical = CanonicalBytes::new();
    push_scope(&mut canonical, scope);
    canonical.push_str("key", key.as_str());
    canonical.push_str("kind", kind.as_str());
    canonical.push_u64(
        "endpoint_count",
        u64::try_from(endpoints.len()).expect("endpoint count must fit u64"),
    );
    for endpoint in endpoints {
        canonical.push_str("endpoint_role", endpoint.role.as_str());
        canonical.push_id("endpoint_entity", endpoint.entity_id.semantic_id());
    }
    canonical.push_bytes("payload", &canonical_payload(payload));
    RelationId::from_parent(scope.context, &canonical)
}

fn derive_diagram_id(
    scope: DiagramScope,
    entities: impl Iterator<Item = EntityId>,
    relations: impl Iterator<Item = RelationId>,
) -> DiagramId {
    let entities = entities.collect::<Vec<_>>();
    let relations = relations.collect::<Vec<_>>();
    let mut canonical = CanonicalBytes::new();
    push_scope(&mut canonical, scope);
    canonical.push_u64(
        "entity_count",
        u64::try_from(entities.len()).expect("entity count must fit u64"),
    );
    for entity in entities {
        canonical.push_id("entity", entity.semantic_id());
    }
    canonical.push_u64(
        "relation_count",
        u64::try_from(relations.len()).expect("relation count must fit u64"),
    );
    for relation in relations {
        canonical.push_id("relation", relation.semantic_id());
    }
    DiagramId::from_parent(scope.context, &canonical)
}

fn push_scope(canonical: &mut CanonicalBytes, scope: DiagramScope) {
    canonical.push_id("theory", scope.theory.semantic_id());
    canonical.push_id("model", scope.model.semantic_id());
    canonical.push_id("context", scope.context.semantic_id());
}

pub(crate) fn canonical_payload(payload: &ExtensionPayload) -> Vec<u8> {
    let mut canonical = CanonicalBytes::new();
    canonical.push_u64(
        "field_count",
        u64::try_from(payload.fields.len()).expect("field count must fit u64"),
    );
    for (key, value) in &payload.fields {
        canonical.push_str("field_key", key.as_str());
        canonical.push_bytes("field_value", &canonical_value(value));
    }
    canonical.into_vec()
}

fn canonical_value(value: &ExtensionValue) -> Vec<u8> {
    let mut canonical = CanonicalBytes::new();
    match value {
        ExtensionValue::Boolean(value) => {
            canonical.push_str("type", "boolean");
            canonical.push_bool("value", *value);
        }
        ExtensionValue::Integer(value) => {
            canonical.push_str("type", "integer");
            canonical.push_i64("value", *value);
        }
        ExtensionValue::Count(value) => {
            canonical.push_str("type", "count");
            canonical.push_u64("value", *value);
        }
        ExtensionValue::Ratio(value) => {
            canonical.push_str("type", "ratio");
            canonical.push_u64("numerator", value.numerator());
            canonical.push_u64("denominator", value.denominator());
        }
        ExtensionValue::Text(value) => {
            canonical.push_str("type", "text");
            canonical.push_str("value", value.as_str());
        }
        ExtensionValue::Symbol(value) => {
            canonical.push_str("type", "symbol");
            canonical.push_str("value", value.as_str());
        }
        ExtensionValue::Sequence(values) => {
            canonical.push_str("type", "sequence");
            canonical.push_u64(
                "item_count",
                u64::try_from(values.len()).expect("item count must fit u64"),
            );
            for value in values {
                canonical.push_bytes("item", &canonical_value(value));
            }
        }
        ExtensionValue::Record(value) => {
            canonical.push_str("type", "record");
            canonical.push_bytes("value", &canonical_payload(value));
        }
    }
    canonical.into_vec()
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::{
        DeterministicSeedPath, ModelContextRequirements, ModelRef, TemporalContext, TheoryRef,
    };

    fn entity_kind(value: &str) -> EntityKind {
        EntityKind::new(value).unwrap()
    }

    fn relation_kind(value: &str) -> RelationKind {
        RelationKind::new(value).unwrap()
    }

    fn entity_key(value: &str) -> EntityKey {
        EntityKey::new(value).unwrap()
    }

    fn relation_key(value: &str) -> RelationKey {
        RelationKey::new(value).unwrap()
    }

    fn extension_key(value: &str) -> ExtensionKey {
        ExtensionKey::new(value).unwrap()
    }

    fn symbol(value: &str) -> ExtensionValue {
        ExtensionValue::Symbol(extension_key(value))
    }

    fn sequence(values: impl IntoIterator<Item = ExtensionValue>) -> ExtensionValue {
        ExtensionValue::Sequence(values.into_iter().collect())
    }

    fn payload(
        fields: impl IntoIterator<Item = (&'static str, ExtensionValue)>,
    ) -> ExtensionPayload {
        ExtensionPayload::from_fields(
            fields
                .into_iter()
                .map(|(key, value)| ExtensionField::new(extension_key(key), value)),
        )
        .unwrap()
    }

    fn context(theory_key: &str, model_key: &str, seed: u64) -> MusicalContext {
        let theory = TheoryRef::new(theory_key, "1").unwrap();
        let model =
            ModelRef::new(&theory, model_key, "1", ModelContextRequirements::default()).unwrap();
        MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(seed),
        )
        .build()
        .unwrap()
    }

    fn entity(
        context: &MusicalContext,
        key: &str,
        kind: &str,
        payload: ExtensionPayload,
    ) -> Entity {
        Entity::new(context, entity_key(key), entity_kind(kind), payload)
    }

    fn endpoint(role: &str, entity: &Entity) -> RelationEndpoint {
        RelationEndpoint::new(extension_key(role), entity.id())
    }

    fn relation(
        context: &MusicalContext,
        key: &str,
        kind: &str,
        endpoints: impl Into<Vec<RelationEndpoint>>,
    ) -> Relation {
        Relation::new(
            context,
            relation_key(key),
            relation_kind(kind),
            endpoints,
            ExtensionPayload::new(),
        )
        .unwrap()
    }

    fn diagram(
        context: &MusicalContext,
        entities: impl IntoIterator<Item = Entity>,
        relations: impl IntoIterator<Item = Relation>,
    ) -> MusicalDiagram {
        let mut builder = MusicalDiagram::builder(context);
        for entity in entities {
            builder.add_entity(entity).unwrap();
        }
        for relation in relations {
            builder.add_relation(relation).unwrap();
        }
        builder.build().unwrap()
    }

    #[test]
    fn contrasting_musical_domains_use_open_typed_payloads_without_core_cases() {
        let tonal_context = context("theory.tonal", "model.schenkerian", 1);
        let sonority = entity(
            &tonal_context,
            "sonority.I6",
            "tonal.sonority",
            payload([
                ("root", symbol("pitch-class.c")),
                ("quality", symbol("triad.major")),
                ("inversion", ExtensionValue::Count(1)),
            ]),
        );
        let pitch_class_set = entity(
            &tonal_context,
            "set.0",
            "pitch-class.set",
            payload([(
                "members",
                sequence([0_u64, 4, 7].map(ExtensionValue::Count)),
            )]),
        );
        let analysis = relation(
            &tonal_context,
            "analysis.I6-members",
            "analysis.has-content",
            vec![
                endpoint("whole", &sonority),
                endpoint("content", &pitch_class_set),
            ],
        );
        let tonal = diagram(
            &tonal_context,
            [sonority.clone(), pitch_class_set],
            [analysis],
        );
        assert_eq!(tonal.entities().len(), 2);
        assert_eq!(sonority.kind().as_str(), "tonal.sonority");

        let ratio_context = context("theory.just-intonation", "model.ratio-lattice", 2);
        let aggregate = entity(
            &ratio_context,
            "aggregate.4-5-6",
            "ratio.aggregate",
            payload([(
                "members",
                sequence([
                    ExtensionValue::Ratio(TuningRatio::new(1, 1).unwrap()),
                    ExtensionValue::Ratio(TuningRatio::new(5, 4).unwrap()),
                    ExtensionValue::Ratio(TuningRatio::new(3, 2).unwrap()),
                ]),
            )]),
        );
        let ratio = diagram(&ratio_context, [aggregate.clone()], []);
        assert_eq!(ratio.entities().next(), Some(&aggregate));

        let rhythm_context = context("theory.rhythm", "model.cycle-and-role", 3);
        let cycle = entity(
            &rhythm_context,
            "cycle.3-2-2",
            "rhythm.cycle",
            payload([
                ("groups", sequence([3_u64, 2, 2].map(ExtensionValue::Count))),
                ("anchor", ExtensionValue::Count(0)),
            ]),
        );
        let role = entity(
            &rhythm_context,
            "role.low-drum",
            "unpitched.structural-role",
            payload([
                ("function", symbol("function.cadential-marker")),
                (
                    "description",
                    ExtensionValue::Text(ExtensionText::new("low drum arrival").unwrap()),
                ),
            ]),
        );
        let marks = relation(
            &rhythm_context,
            "role-marks-cycle",
            "rhythm.marks",
            vec![endpoint("agent", &role), endpoint("cycle", &cycle)],
        );
        let rhythm = diagram(&rhythm_context, [cycle, role], [marks]);
        assert_eq!(rhythm.entities().len(), 2);
        assert_eq!(rhythm.relations().len(), 1);

        assert_ne!(tonal.scope().theory_id(), ratio.scope().theory_id());
        assert_ne!(ratio.scope().theory_id(), rhythm.scope().theory_id());
    }

    #[test]
    fn construction_rejects_duplicate_fields_empty_relations_and_dangling_endpoints() {
        let duplicate = ExtensionPayload::from_fields([
            ExtensionField::new(extension_key("value"), ExtensionValue::Count(1)),
            ExtensionField::new(extension_key("value"), ExtensionValue::Count(2)),
        ])
        .unwrap_err();
        assert!(matches!(
            duplicate,
            DiagramError::DuplicateExtensionField { .. }
        ));

        let context = context("theory.validation", "model.validation", 1);
        assert_eq!(
            Relation::new(
                &context,
                relation_key("empty"),
                relation_kind("relation.empty"),
                Vec::new(),
                ExtensionPayload::new(),
            )
            .unwrap_err(),
            DiagramError::EmptyRelation
        );

        let present = entity(&context, "present", "generic.node", ExtensionPayload::new());
        let absent = entity(&context, "absent", "generic.node", ExtensionPayload::new());
        let dangling = relation(
            &context,
            "dangling",
            "generic.edge",
            vec![endpoint("source", &present), endpoint("target", &absent)],
        );
        let relation_id = dangling.id();
        let mut builder = MusicalDiagram::builder(&context);
        builder.add_relation(dangling).unwrap();
        builder.add_entity(present).unwrap();
        assert_eq!(
            builder.build().unwrap_err(),
            DiagramError::DanglingEndpoint {
                relation_id,
                endpoint_index: 1,
                entity_id: absent.id(),
            }
        );
    }

    #[test]
    fn cross_theory_model_and_context_carriers_have_typed_scope_diagnostics() {
        let base = context("theory.scope", "model.base", 1);
        let other_theory = context("theory.other", "model.base", 1);
        let other_model = context("theory.scope", "model.other", 1);
        let other_context = context("theory.scope", "model.base", 2);

        let foreign_theory_entity = entity(
            &other_theory,
            "foreign-theory",
            "node",
            ExtensionPayload::new(),
        );
        let foreign_model_entity = entity(
            &other_model,
            "foreign-model",
            "node",
            ExtensionPayload::new(),
        );
        let foreign_context_entity = entity(
            &other_context,
            "foreign-context",
            "node",
            ExtensionPayload::new(),
        );

        let mut builder = MusicalDiagram::builder(&base);
        let error = builder.add_entity(foreign_theory_entity).unwrap_err();
        assert!(matches!(
            error,
            DiagramError::ScopeMismatch {
                field: ScopeField::Theory,
                ..
            }
        ));
        let error = builder.add_entity(foreign_model_entity).unwrap_err();
        assert!(matches!(
            error,
            DiagramError::ScopeMismatch {
                field: ScopeField::Model,
                ..
            }
        ));
        let error = builder.add_entity(foreign_context_entity).unwrap_err();
        assert!(matches!(
            error,
            DiagramError::ScopeMismatch {
                field: ScopeField::Context,
                ..
            }
        ));

        for (foreign, field) in [
            (&other_theory, ScopeField::Theory),
            (&other_model, ScopeField::Model),
            (&other_context, ScopeField::Context),
        ] {
            let node = entity(foreign, "foreign", "node", ExtensionPayload::new());
            let edge = relation(
                foreign,
                "foreign-edge",
                "edge",
                vec![endpoint("value", &node)],
            );
            let mut builder = MusicalDiagram::builder(&base);
            let error = builder.add_relation(edge).unwrap_err();
            assert!(matches!(
                error,
                DiagramError::ScopeMismatch {
                    carrier: DiagramCarrier::Relation(_),
                    field: actual,
                    ..
                } if actual == field
            ));
        }
    }

    #[test]
    fn identities_ignore_input_order_but_preserve_semantic_order() {
        let context = context("theory.identity", "model.identity", 1);
        let first_payload = payload([
            ("quality", symbol("major")),
            (
                "members",
                sequence([0_u64, 4, 7].map(ExtensionValue::Count)),
            ),
        ]);
        let second_payload = payload([
            (
                "members",
                sequence([0_u64, 4, 7].map(ExtensionValue::Count)),
            ),
            ("quality", symbol("major")),
        ]);
        let first = entity(&context, "chord", "sonority", first_payload);
        let second = entity(&context, "chord", "sonority", second_payload);
        assert_eq!(first.id(), second.id());

        let bass = entity(&context, "bass", "voice", ExtensionPayload::new());
        let edge = relation(
            &context,
            "contains",
            "contains",
            vec![endpoint("whole", &first), endpoint("part", &bass)],
        );
        let forward = diagram(&context, [first.clone(), bass.clone()], [edge.clone()]);
        let reverse = diagram(&context, [bass, second], [edge]);
        assert_eq!(forward.id(), reverse.id());
        assert_eq!(
            serde_json::from_str::<MusicalDiagram>(&serde_json::to_string(&forward).unwrap())
                .unwrap()
                .id(),
            forward.id()
        );

        let reordered_members = entity(
            &context,
            "chord",
            "sonority",
            payload([
                ("quality", symbol("major")),
                (
                    "members",
                    sequence([7_u64, 4, 0].map(ExtensionValue::Count)),
                ),
            ]),
        );
        assert_ne!(first.id(), reordered_members.id());
    }

    #[test]
    fn traversal_restriction_union_and_substitution_are_closed_and_deterministic() {
        let context = context("theory.operations", "model.graph", 1);
        let a = entity(&context, "a", "node", ExtensionPayload::new());
        let b = entity(&context, "b", "node", ExtensionPayload::new());
        let c = entity(&context, "c", "node", ExtensionPayload::new());
        let d = entity(&context, "d", "node", ExtensionPayload::new());
        let ab = relation(
            &context,
            "ab",
            "edge",
            vec![endpoint("from", &a), endpoint("to", &b)],
        );
        let bc = relation(
            &context,
            "bc",
            "edge",
            vec![endpoint("from", &b), endpoint("to", &c)],
        );
        let left = diagram(&context, [a.clone(), b.clone()], [ab.clone()]);
        let right = diagram(&context, [b.clone(), c.clone()], [bc]);
        let union = left.union(&right).unwrap();
        assert_eq!(union.entities().len(), 3);
        assert_eq!(union.relations().len(), 2);
        assert_eq!(union.traverse_from(a.id()).unwrap().len(), 3);
        assert_eq!(union.neighbors(b.id()).unwrap().len(), 2);

        let restricted = union.restrict([a.id(), b.id()]).unwrap();
        assert_eq!(restricted.entities().len(), 2);
        assert_eq!(restricted.relations().len(), 1);
        assert_eq!(restricted.relations().next().unwrap().id(), ab.id());
        assert!(matches!(
            union.restrict([d.id()]),
            Err(DiagramError::MissingEntity { .. })
        ));

        let substituted = union.substitute(b.id(), &d).unwrap();
        assert!(substituted.entity(b.id()).is_none());
        assert_eq!(substituted.entity(d.id()), Some(&d));
        assert!(
            substituted
                .relations()
                .all(|relation| !relation.touches(b.id()))
        );
        assert_eq!(
            substituted
                .relations()
                .filter(|relation| relation.touches(d.id()))
                .count(),
            2
        );
        assert_ne!(substituted.id(), union.id());

        let repeated = right.union(&left).unwrap();
        assert_eq!(repeated.id(), union.id());
        assert_eq!(
            repeated.traverse_from(a.id()).unwrap(),
            union.traverse_from(a.id()).unwrap()
        );
    }

    #[test]
    fn semantic_deserialization_rejects_tampering_and_duplicate_payload_keys() {
        let context = context("theory.serde", "model.serde", 1);
        let node = entity(
            &context,
            "node",
            "typed.node",
            payload([("weight", ExtensionValue::Integer(3))]),
        );
        let other = entity(
            &context,
            "other",
            "typed.node",
            payload([("weight", ExtensionValue::Integer(5))]),
        );
        let link = relation(
            &context,
            "link",
            "typed.link",
            vec![endpoint("value", &node)],
        );
        let diagram = diagram(&context, [node, other.clone()], [link]);

        let mut tampered_entity = serde_json::to_value(&diagram).unwrap();
        tampered_entity["entities"][0]["payload"]["fields"][0]["value"]["value"] = Value::from(4);
        let error = serde_json::from_value::<MusicalDiagram>(tampered_entity).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("stored entity identity does not match")
        );

        let mut tampered_relation = serde_json::to_value(&diagram).unwrap();
        tampered_relation["relations"][0]["endpoints"][0]["entity_id"] =
            Value::String(other.id().to_string());
        let error = serde_json::from_value::<MusicalDiagram>(tampered_relation).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("stored relation identity does not match")
        );

        let mut tampered_diagram = serde_json::to_value(&diagram).unwrap();
        tampered_diagram["id"] =
            Value::String(DiagramId::from_canonical_slice(b"tampered").to_string());
        let error = serde_json::from_value::<MusicalDiagram>(tampered_diagram).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("stored diagram identity does not match")
        );

        let mut duplicate_payload =
            serde_json::to_value(payload([("weight", ExtensionValue::Integer(3))])).unwrap();
        let duplicate = duplicate_payload["fields"][0].clone();
        duplicate_payload["fields"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        let error = serde_json::from_value::<ExtensionPayload>(duplicate_payload).unwrap_err();
        assert!(error.to_string().contains("occurs more than once"));
    }
}
