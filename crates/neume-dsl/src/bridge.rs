//! Compile a neume DSL `lens` long-form declaration into a panproto
//! bridge: a triple of `(src_schema, tgt_schema, migration)`.
//!
//! The neume surface
//!
//! ```text
//! lens carnatic_to_western : raga -> diatonic where
//!     ra1 ↦ C
//!     ra2 ↦ D
//!     complement gamaka, alapana
//! ```
//!
//! denotes a `Protolens`-style natural transformation between two
//! theories with their object-language vertices `ra1, ra2, ...` on
//! the source side and `C, D, ...` on the target side. Each rule
//! `lhs ↦ rhs` is a vertex-mapping edge in the migration; the
//! `complement` clause names auxiliary sorts that the lens must
//! carry along to preserve information.
//!
//! [`Bridge::from_lens`] reads the AST and produces three panproto
//! values. Callers can then run [`panproto_mig::compile`] to obtain
//! a `CompiledMigration` (which feeds into `panproto_lens::Lens`).

use std::collections::HashMap;

use panproto_gat::Name;
use panproto_mig::Migration;
use panproto_schema::{EdgeRule, Protocol, Schema, SchemaBuilder, SchemaError};

use crate::ast::{LensBody, Stmt};
use crate::unparse::unparse_expr;

/// Three-piece bridge built from a long-form lens declaration.
#[derive(Debug, Clone)]
pub struct Bridge {
    /// Name of the lens (used as the migration label).
    pub name: String,
    /// Source-side schema: one vertex per rule LHS plus the named
    /// source-sort vertex, plus complement vertices.
    pub src_schema: Schema,
    /// Target-side schema: one vertex per rule RHS plus the named
    /// target-sort vertex.
    pub tgt_schema: Schema,
    /// Migration mapping each source vertex to its target.
    pub migration: Migration,
}

/// Errors raised while compiling a bridge.
#[derive(Debug, thiserror::Error)]
pub enum BridgeError {
    /// Underlying `SchemaBuilder` rejected a vertex or edge.
    #[error(transparent)]
    Schema(#[from] SchemaError),
    /// The given statement was not a long-form lens declaration.
    #[error("not a long-form lens declaration")]
    NotLensLong,
}

impl Bridge {
    /// Build a bridge from a `Stmt::LensDecl` whose body is
    /// `LensBody::Long`. Returns `NotLensLong` for short-form lens
    /// decls or other statements.
    ///
    /// This is the canonical entry point and routes the
    /// compilation through the unified Term/Handler pipeline.
    ///
    /// Internally constructs a single `Term` perform of
    /// `EffectFamily::Bridge / compile_stmt` and drives it through
    /// [`crate::handlers::DslBridgeDirectHandler`]. The Handler is
    /// the canonical execution path; this function is the only
    /// entry point from outside `neume-dsl`.
    pub fn from_lens(stmt: &Stmt) -> Result<Self, BridgeError> {
        use neume_effect::{Effect, EffectFamily, Term, run};
        use panproto_gat::ModelValue;

        let mut h = crate::handlers::DslBridgeDirectHandler::new(stmt.clone());
        let term: Term<()> = Term::perform(
            Effect::new(EffectFamily::Bridge, "compile_stmt", ModelValue::Null),
            |_| (),
        );
        match run(term, &mut h) {
            Ok(()) => h.last_bridge.take().ok_or(BridgeError::NotLensLong),
            Err(_) => h
                .last_error
                .take()
                .ok_or(BridgeError::NotLensLong)
                .and_then(Err),
        }
    }

    pub(crate) fn from_lens_impl(stmt: &Stmt) -> Result<Self, BridgeError> {
        let (name, body) = match stmt {
            Stmt::LensDecl { name, body, .. } => (name.clone(), body),
            _ => return Err(BridgeError::NotLensLong),
        };
        let (source_sort, target_sort, rules, complement) = match body {
            LensBody::Long {
                source,
                target,
                rules,
                complement,
            } => (source.clone(), target.clone(), rules, complement),
            LensBody::Short { .. } => return Err(BridgeError::NotLensLong),
        };

        let protocol = bridge_protocol(&name);
        let mut src_builder = SchemaBuilder::new(&protocol);
        let mut tgt_builder = SchemaBuilder::new(&protocol);

        // Top-level sort vertices.
        let src_sort_id = format!("sort.{source_sort}");
        let tgt_sort_id = format!("sort.{target_sort}");
        src_builder = src_builder.vertex(&src_sort_id, "sort", None)?;
        tgt_builder = tgt_builder.vertex(&tgt_sort_id, "sort", None)?;

        let mut vertex_map: HashMap<Name, Name> = HashMap::new();
        // Top-of-stack: source sort maps to target sort.
        vertex_map.insert(src_sort_id.clone().into(), tgt_sort_id.clone().into());

        // Each rule contributes a source vertex and a target vertex.
        for (i, rule) in rules.iter().enumerate() {
            let lhs_label = unparse_expr(&rule.lhs);
            let rhs_label = unparse_expr(&rule.rhs);
            let lhs_id = format!("rule.{i}.lhs.{}", sanitize_id(&lhs_label));
            let rhs_id = format!("rule.{i}.rhs.{}", sanitize_id(&rhs_label));
            src_builder = src_builder.vertex(&lhs_id, "vertex", None)?.edge(
                &src_sort_id,
                &lhs_id,
                "inhabits",
                Some(lhs_label.as_str()),
            )?;
            tgt_builder = tgt_builder.vertex(&rhs_id, "vertex", None)?.edge(
                &tgt_sort_id,
                &rhs_id,
                "inhabits",
                Some(rhs_label.as_str()),
            )?;
            vertex_map.insert(lhs_id.into(), rhs_id.into());
        }

        // Complement vertices live in the source schema only.
        for c in complement {
            let cid = format!("complement.{}", sanitize_id(c));
            src_builder = src_builder.vertex(&cid, "complement", None)?.edge(
                &src_sort_id,
                &cid,
                "carries",
                Some(c.as_str()),
            )?;
        }

        let src_schema = src_builder.build()?;
        let tgt_schema = tgt_builder.build()?;

        let mut migration = Migration::empty();
        migration.vertex_map = vertex_map;

        Ok(Self {
            name,
            src_schema,
            tgt_schema,
            migration,
        })
    }
}

fn bridge_protocol(name: &str) -> Protocol {
    Protocol {
        name: format!("neume.bridge.{name}"),
        schema_theory: "ThNeumeBridge".to_owned(),
        instance_theory: "ThNeumeBridgeModel".to_owned(),
        schema_composition: None,
        instance_composition: None,
        edge_rules: vec![
            EdgeRule {
                edge_kind: "inhabits".to_owned(),
                src_kinds: vec!["sort".to_owned()],
                tgt_kinds: vec!["vertex".to_owned()],
            },
            EdgeRule {
                edge_kind: "carries".to_owned(),
                src_kinds: vec!["sort".to_owned()],
                tgt_kinds: vec!["complement".to_owned()],
            },
        ],
        obj_kinds: vec![
            "sort".to_owned(),
            "vertex".to_owned(),
            "complement".to_owned(),
        ],
        constraint_sorts: Vec::new(),
        has_order: false,
        has_coproducts: false,
        has_recursion: false,
        has_causal: false,
        nominal_identity: true,
        has_defaults: false,
        has_coercions: true,
        has_mergers: false,
        has_policies: false,
    }
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn first_stmt(source: &str) -> Stmt {
        parse(source)
            .unwrap()
            .statements
            .into_iter()
            .next()
            .unwrap()
    }

    #[test]
    fn long_form_lens_compiles_to_bridge() {
        let stmt = first_stmt(
            "lens carnatic_to_western : raga -> diatonic where\n    ra1 \u{21A6} C\n    ra2 \u{21A6} D\n    complement gamaka\n",
        );
        let bridge = Bridge::from_lens(&stmt).unwrap();
        assert_eq!(bridge.name, "carnatic_to_western");
        assert!(bridge.src_schema.has_vertex("sort.raga"));
        assert!(bridge.tgt_schema.has_vertex("sort.diatonic"));
        assert!(bridge.src_schema.has_vertex("complement.gamaka"));
        assert_eq!(bridge.migration.vertex_map.len(), 3); // sort + 2 rules
        // Each lhs maps to a corresponding rhs in the migration.
        let src_rule0: Name = "rule.0.lhs.ra1".into();
        let tgt_rule0: Name = "rule.0.rhs.C".into();
        assert_eq!(
            bridge.migration.vertex_map.get(&src_rule0),
            Some(&tgt_rule0)
        );
    }

    #[test]
    fn short_form_lens_returns_not_lens_long() {
        let stmt = first_stmt("lens deep_tech = compose(a, b)\n");
        let err = Bridge::from_lens(&stmt).unwrap_err();
        assert!(matches!(err, BridgeError::NotLensLong));
    }

    #[test]
    fn rule_inhabits_edges_appear_on_source_sort() {
        let stmt = first_stmt("lens id : a -> a where\n    x \u{21A6} y\n");
        let bridge = Bridge::from_lens(&stmt).unwrap();
        let edges = bridge.src_schema.outgoing_edges("sort.a");
        let inhabits = edges.iter().filter(|e| e.kind == "inhabits").count();
        assert!(inhabits >= 1, "source sort lacks inhabits edge");
    }
}
