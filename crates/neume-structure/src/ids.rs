//! Typed structural identity wrappers.

use core::fmt;
use core::str::FromStr;

use neume_core::{CanonicalBytes, IdentityDomain, ParseSemanticIdError, SemanticId};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Failure to parse a typed structural identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TypedIdParseError {
    /// The versioned type prefix did not match the requested ID kind.
    #[error("typed ID must begin with `{expected}`")]
    InvalidPrefix {
        /// Required versioned prefix.
        expected: &'static str,
    },
    /// The digest payload was not exactly 64 lowercase hexadecimal characters.
    #[error(transparent)]
    InvalidDigest(#[from] ParseSemanticIdError),
}

macro_rules! define_id {
    (
        $(#[$meta:meta])*
        $name:ident,
        $prefix:literal,
        $domain:literal
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(SemanticId);

        impl $name {
            /// Mint a root ID from canonically framed semantic content.
            #[must_use]
            pub fn from_canonical_bytes(canonical: &CanonicalBytes) -> Self {
                Self(SemanticId::from_content(
                    IdentityDomain::new($domain),
                    canonical,
                ))
            }

            /// Mint a root ID from an already canonical byte slice.
            ///
            /// Prefer [`CanonicalBytes`] when encoding multiple semantic
            /// fields.
            #[must_use]
            pub fn from_canonical_slice(canonical: &[u8]) -> Self {
                Self(SemanticId::from_canonical_slice(
                    IdentityDomain::new($domain),
                    canonical,
                ))
            }

            /// Mint a child ID from a parent ID and canonical semantic content.
            ///
            /// Parent identity is accepted from any typed structural ID. The
            /// child kind's own domain still separates otherwise equal inputs.
            #[must_use]
            pub fn from_parent<P>(
                parent: P,
                canonical: &CanonicalBytes,
            ) -> Self
            where
                P: Into<SemanticId>,
            {
                Self(SemanticId::from_parent(
                    IdentityDomain::new($domain),
                    parent.into(),
                    canonical,
                ))
            }

            /// Mint a child ID from a parent and an already canonical byte slice.
            ///
            /// Prefer [`CanonicalBytes`] when encoding multiple semantic
            /// fields.
            #[must_use]
            pub fn from_parent_canonical_slice<P>(
                parent: P,
                canonical: &[u8],
            ) -> Self
            where
                P: Into<SemanticId>,
            {
                Self(SemanticId::from_parent_canonical_slice(
                    IdentityDomain::new($domain),
                    parent.into(),
                    canonical,
                ))
            }

            /// Return the untyped semantic identity.
            #[must_use]
            pub const fn semantic_id(self) -> SemanticId {
                self.0
            }

            /// Return the versioned textual prefix for this ID kind.
            #[must_use]
            pub const fn prefix() -> &'static str {
                concat!($prefix, "1:")
            }
        }

        impl From<$name> for SemanticId {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(Self::prefix())?;
                let digest = self.0.to_string();
                formatter.write_str(
                    digest
                        .strip_prefix("sid1:")
                        .expect("SemanticId display uses the sid1 prefix"),
                )
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(self, formatter)
            }
        }

        impl FromStr for $name {
            type Err = TypedIdParseError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                let payload = value.strip_prefix(Self::prefix()).ok_or(
                    TypedIdParseError::InvalidPrefix {
                        expected: Self::prefix(),
                    },
                )?;
                SemanticId::from_hex(payload)
                    .map(Self)
                    .map_err(TypedIdParseError::from)
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                value.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

define_id!(
    /// Stable identity of a musical theory.
    TheoryId,
    "theory",
    "neume.structure.theory.v1"
);

define_id!(
    /// Stable identity of a concrete model of a theory.
    ModelId,
    "model",
    "neume.structure.model.v1"
);

define_id!(
    /// Stable identity of an explicit musical interpretation context.
    ContextId,
    "context",
    "neume.structure.context.v1"
);

define_id!(
    /// Stable identity of a finite musical diagram.
    DiagramId,
    "diagram",
    "neume.structure.diagram.v1"
);

define_id!(
    /// Stable identity of an entity in a musical diagram.
    EntityId,
    "entity",
    "neume.structure.entity.v1"
);

define_id!(
    /// Stable identity of a relation in a musical diagram.
    RelationId,
    "relation",
    "neume.structure.relation.v1"
);

define_id!(
    /// Stable identity of a temporal or hierarchical musical region.
    RegionId,
    "region",
    "neume.structure.region.v1"
);

define_id!(
    /// Stable identity of one contextual analysis.
    AnalysisId,
    "analysis",
    "neume.structure.analysis.v1"
);

define_id!(
    /// Stable identity of one step in a typed transformation.
    TransformStepId,
    "transform-step",
    "neume.structure.transform-step.v1"
);

define_id!(
    /// Stable identity of one realization request/result lineage.
    RealizationId,
    "realization",
    "neume.structure.realization.v1"
);

define_id!(
    /// Stable identity of a theory-neutral structural correspondence.
    CorrespondenceId,
    "correspondence",
    "neume.structure.correspondence.v1"
);

define_id!(
    /// Stable identity of a node in a semantic derivation graph.
    DerivationNodeId,
    "derivation-node",
    "neume.structure.derivation-node.v1"
);

#[cfg(test)]
mod tests {
    use super::*;

    fn semantic_note(source: &str) -> CanonicalBytes {
        let tokens = source.split_whitespace().collect::<Vec<_>>();
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0], "note");
        let mut canonical = CanonicalBytes::new();
        canonical.push_str("pitch", tokens[1]);
        canonical.push_str("duration", tokens[2]);
        canonical
    }

    fn named_entity(diagram: DiagramId, name: &str) -> EntityId {
        let mut canonical = CanonicalBytes::new();
        canonical.push_str("name", name);
        EntityId::from_parent(diagram, &canonical)
    }

    #[test]
    fn formatting_does_not_rename_semantically_equal_nodes() {
        let diagram = DiagramId::from_canonical_slice(b"formatting-fixture");
        let compact = EntityId::from_parent(diagram, &semantic_note("note C4 quarter"));
        let formatted = EntityId::from_parent(diagram, &semantic_note("  note   C4\n\tquarter  "));
        assert_eq!(compact, formatted);
    }

    #[test]
    fn unrelated_collection_insertion_does_not_rename_existing_nodes() {
        let diagram = DiagramId::from_canonical_slice(b"insertion-fixture");
        let before = ["soprano", "bass"].map(|name| (name, named_entity(diagram, name)));
        let after = ["alto", "soprano", "bass"].map(|name| (name, named_entity(diagram, name)));

        assert_eq!(before[0].1, after[1].1);
        assert_eq!(before[1].1, after[2].1);
    }

    #[test]
    fn equal_parent_and_semantic_inputs_reproduce_derived_ids() {
        let diagram = DiagramId::from_canonical_slice(b"parent-fixture");
        let canonical = semantic_note("note C4 quarter");
        assert_eq!(
            EntityId::from_parent(diagram, &canonical),
            EntityId::from_parent(diagram, &canonical)
        );
    }

    #[test]
    fn parent_and_kind_domains_are_identity_inputs() {
        let first_parent = DiagramId::from_canonical_slice(b"first");
        let second_parent = DiagramId::from_canonical_slice(b"second");
        let canonical = semantic_note("note C4 quarter");

        assert_ne!(
            EntityId::from_parent(first_parent, &canonical),
            EntityId::from_parent(second_parent, &canonical)
        );
        assert_ne!(
            EntityId::from_parent(first_parent, &canonical).semantic_id(),
            RegionId::from_parent(first_parent, &canonical).semantic_id()
        );
    }

    macro_rules! assert_text_and_serde {
        ($type:ty, $prefix:literal) => {{
            let id = <$type>::from_canonical_slice(b"round-trip");
            let text = id.to_string();
            assert!(text.starts_with(concat!($prefix, "1:")));
            assert_eq!(text.parse::<$type>().unwrap(), id);
            let json = serde_json::to_string(&id).unwrap();
            assert_eq!(serde_json::from_str::<$type>(&json).unwrap(), id);
        }};
    }

    #[test]
    fn every_typed_id_has_readable_strict_text_and_serde_forms() {
        assert_text_and_serde!(TheoryId, "theory");
        assert_text_and_serde!(ModelId, "model");
        assert_text_and_serde!(ContextId, "context");
        assert_text_and_serde!(DiagramId, "diagram");
        assert_text_and_serde!(EntityId, "entity");
        assert_text_and_serde!(RelationId, "relation");
        assert_text_and_serde!(RegionId, "region");
        assert_text_and_serde!(AnalysisId, "analysis");
        assert_text_and_serde!(TransformStepId, "transform-step");
        assert_text_and_serde!(RealizationId, "realization");
        assert_text_and_serde!(CorrespondenceId, "correspondence");
        assert_text_and_serde!(DerivationNodeId, "derivation-node");
    }

    #[test]
    fn typed_parsing_rejects_wrong_kind_uppercase_and_wrong_length() {
        let entity = EntityId::from_canonical_slice(b"strict");
        let text = entity.to_string();
        assert!(matches!(
            text.parse::<RegionId>(),
            Err(TypedIdParseError::InvalidPrefix {
                expected: "region1:"
            })
        ));
        assert!(matches!(
            text.to_ascii_uppercase().parse::<EntityId>(),
            Err(TypedIdParseError::InvalidPrefix {
                expected: "entity1:"
            })
        ));
        let uppercase_digest = format!(
            "entity1:{}",
            text.strip_prefix("entity1:").unwrap().to_ascii_uppercase()
        );
        assert!(matches!(
            uppercase_digest.parse::<EntityId>(),
            Err(TypedIdParseError::InvalidDigest(
                ParseSemanticIdError::InvalidHex { .. }
            ))
        ));
        assert!(matches!(
            "entity1:abcd".parse::<EntityId>(),
            Err(TypedIdParseError::InvalidDigest(
                ParseSemanticIdError::InvalidLength { .. }
            ))
        ));
    }
}
