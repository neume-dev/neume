//! SuperCollider view: fully grammar-driven emit.
//!
//! Canonical neume markers ride inside `// @neume voice ...`
//! single-line comments. Emit builds a
//! [`panproto_schema::AbstractSchema`] over the registered
//! `supercollider` grammar, one `line_comment` vertex per marker
//! line, and runs it through
//! [`panproto_parse::ParserRegistry::pretty_with_protocol`]. No
//! `format!`-as-codegen, no `push_str`. Building marker text into a
//! `literal-value` constraint is the explicit R2 exception (see
//! [`super`] docs).
//!
//! Parse re-uses the private `foreign_common::parse_foreign_view` helper, which
//! walks `line_comment` vertices by byte range and pipes their bodies
//! through the real neume grammar.

use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, SchemaBuilder};

use crate::registry::{Language, LanguageError, Registry};

use super::ProgramView;
#[cfg(test)]
use super::VoiceView;
use super::foreign_common::{ForeignViewSpec, parse_foreign_view};

const SPEC: ForeignViewSpec = ForeignViewSpec {
    language: Language::SuperCollider,
    comment_vertex_kinds: &["line_comment"],
    comment_prefixes: &["//"],
};

fn protocol() -> Protocol {
    Protocol {
        name: "supercollider".into(),
        schema_theory: "ThSupercollider".into(),
        instance_theory: "ThSupercolliderInstance".into(),
        ..Protocol::default()
    }
}

/// Emit a [`ProgramView`] as SuperCollider source via one
/// SchemaBuilder → `pretty_with_protocol` pass.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when schema construction or the
/// grammar's pretty pass fails.
pub fn emit(pv: &ProgramView) -> Result<String, LanguageError> {
    emit_inner(pv).map_err(LanguageError::Parse)
}

fn emit_inner(pv: &ProgramView) -> Result<String, String> {
    let proto = protocol();
    let mut lines: Vec<String> = Vec::new();
    if let Some(bpm) = pv.bpm {
        lines.push(format!("// @bpm {bpm}\n"));
    }
    for v in &pv.voices {
        lines.push(format!(
            "// @neume voice {name} on {bus} = {body}\n",
            name = v.name,
            bus = v.bus,
            body = v.body,
        ));
    }
    for cmpl in &pv.complement {
        lines.push(format!("// @neume-complement {cmpl}\n"));
    }
    let mut b = SchemaBuilder::new(&proto)
        .vertex("root", "source_file", None)
        .map_err(|e| format!("schema: {e}"))?;
    for (i, line) in lines.iter().enumerate() {
        let id = format!("c{i}");
        b = b
            .vertex(&id, "line_comment", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("root", &id, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?
            .constraint(&id, "literal-value", line);
    }
    let schema = b.build_abstract().map_err(|e| format!("build: {e}"))?;
    let reg = Registry::global();
    let bytes = reg
        .inner()
        .pretty_with_protocol("supercollider", &schema, &LayoutPolicy::default())
        .map_err(|e| format!("pretty: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("utf8: {e}"))
}

/// Parse SuperCollider source into a [`ProgramView`].
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the SuperCollider grammar
/// rejects `src`. Empty input yields `Ok(ProgramView::default())`.
pub fn parse(src: &str) -> Result<ProgramView, LanguageError> {
    parse_foreign_view(&SPEC, src)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_voice_with_expression_body() {
        let p = ProgramView {
            bpm: Some(140),
            voices: vec![VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                body: r"(kick_4ofloor |> repeat(80))".into(),
            }],
            complement: vec![],
        };
        assert_eq!(
            parse(&emit(&p).expect("emit supercollider")).expect("parse supercollider"),
            p
        );
    }
}
