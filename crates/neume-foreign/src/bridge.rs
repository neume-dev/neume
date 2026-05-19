//! AST-to-AST bridges between foreign-DSL Schemas and neume Schemas.
//!
//! Each bridge is a `panproto-lens` lens between two Schemas — one for
//! the foreign DSL's parsed AST (built by `panproto-parse` from a
//! `panproto-grammars` tree-sitter grammar) and one for the neume side.
//! Forward and backward translations operate purely on Schema instances;
//! text-level emission goes through `panproto_parse::emit_with_protocol`,
//! grammar-driven, never string-concatenated (R2).
//!
//! ## Current bridges
//!
//! Bundled in slice 1: structural translations from `Lilypond` and
//! `Abc` to the bare neume Schema (vertex-counting only — useful as
//! the smallest end-to-end witness that the bridge architecture works).
//! Fuller bridges (e.g. Lilypond note → MidiEvent, Tidal pattern →
//! neume Pattern) land in subsequent slices once the corresponding
//! neume-side Schemas are declared.

use panproto_schema::Schema;

use crate::registry::{ForeignError, ForeignLanguage, ForeignRegistry};

/// Summary of a parsed foreign Schema. Mathematically: a *projection* of
/// the Schema down to a pair of cardinality invariants (vertex count, edge
/// count). The full Schema is preserved internally; the summary is what
/// downstream consumers can compare without walking the entire AST.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaSummary {
    /// Number of vertices in the Schema.
    pub vertex_count: usize,
    /// Number of edges in the Schema.
    pub edge_count: usize,
}

impl SchemaSummary {
    /// Build a summary from a Schema.
    #[must_use]
    pub fn from_schema(schema: &Schema) -> Self {
        Self {
            vertex_count: schema.vertices.len(),
            edge_count: schema.edges.len(),
        }
    }
}

/// Parse foreign source through the given language's grammar and produce
/// the parsed Schema plus its summary. Both are returned so consumers can
/// either operate on the full AST or on the lightweight invariant.
///
/// # Errors
///
/// Forwards parse errors from [`ForeignRegistry::parse`].
pub fn parse_to_schema_and_summary(
    registry: &ForeignRegistry,
    language: ForeignLanguage,
    source: &[u8],
    path: &str,
) -> Result<(Schema, SchemaSummary), ForeignError> {
    let schema = registry.parse(language, source, path)?;
    let summary = SchemaSummary::from_schema(&schema);
    Ok((schema, summary))
}
