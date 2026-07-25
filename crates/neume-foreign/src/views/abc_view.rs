//! ABC notation view: fully grammar-driven emit.
//!
//! ABC has no first-class comment node the pretty driver renders from
//! a hand-built `COMMENT` vertex (verified by the
//! [`crate::tests::foreign_comment_probe`] probe). Canonical neume
//! markers therefore ride inside ABC `N:` (Notes) tune-header lines.
//! Each marker becomes one `tune_header_info_line` vertex with a
//! `notes` type-edge and a `noCommentText` child_of carrying the
//! marker text as `literal-value`.
//!
//! Emit builds the full tune shape: `X:1` reference-number line, one
//! `N:` line per marker, and a closing `K:C` key line via
//! [`panproto_schema::SchemaBuilder`] and runs it through
//! [`panproto_parse::ParserRegistry::pretty_with_protocol`].
//!
//! Parse walks the resulting Schema for `noCommentText` vertices and
//! pipes their bodies (filtered for canonical-marker prefixes)
//! through the real neume grammar.

use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, SchemaBuilder};

use crate::registry::{Language, LanguageError, Registry};

use super::ProgramView;
#[cfg(test)]
use super::VoiceView;
use super::foreign_common::{ForeignViewSpec, parse_foreign_view};

/// The marker-carrier kind ABC uses is `noCommentText` (the body
/// child of an `N:` tune-header line). `parse_foreign_view` will
/// pull text from every `noCommentText` vertex; the canonical-marker
/// prefix filter (`@neume voice` / `@bpm` / `@neume-complement`)
/// skips the inevitable non-marker bodies such as the closing
/// `K:C` line's `noCommentText("C")`.
const SPEC: ForeignViewSpec = ForeignViewSpec {
    language: Language::Abc,
    comment_vertex_kinds: &["noCommentText"],
    comment_prefixes: &[],
};

fn protocol() -> Protocol {
    Protocol {
        name: "abc".into(),
        schema_theory: "ThAbc".into(),
        instance_theory: "ThAbcInstance".into(),
        ..Protocol::default()
    }
}

/// Emit a [`ProgramView`] as ABC notation source via one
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
    let mut markers: Vec<String> = Vec::new();
    if let Some(bpm) = pv.bpm {
        markers.push(format!("@bpm {bpm}"));
    }
    for v in &pv.voices {
        markers.push(format!(
            "@neume voice {name} on {bus} = {body}",
            name = v.name,
            bus = v.bus,
            body = v.body,
        ));
    }
    for cmpl in &pv.complement {
        markers.push(format!("@neume-complement {cmpl}"));
    }
    let mut b = SchemaBuilder::new(&proto)
        .vertex("root", "source_file", None)
        .map_err(|e| format!("schema: {e}"))?
        .vertex("fs", "file_structure", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge("root", "fs", "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .vertex("tune", "tune", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge("fs", "tune", "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .vertex("hdr", "tune_header", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge("tune", "hdr", "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .vertex("ref", "reference_number_line", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge("hdr", "ref", "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .constraint("ref", "literal-value", "X:1\n");
    for (i, marker) in markers.iter().enumerate() {
        let line_id = format!("nl{i}");
        let type_id = format!("nt{i}");
        let text_id = format!("nx{i}");
        b = b
            .vertex(&line_id, "tune_header_info_line", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("hdr", &line_id, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?
            .vertex(&type_id, "notes", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge(&line_id, &type_id, "type", None)
            .map_err(|e| format!("schema: {e}"))?
            .constraint(&type_id, "literal-value", "N:")
            .vertex(&text_id, "noCommentText", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge(&line_id, &text_id, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?
            .constraint(&text_id, "literal-value", &format!("{marker}\n"));
    }
    b = b
        .vertex("kl", "tune_header_info_line", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge("hdr", "kl", "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .vertex("kt", "key", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge("kl", "kt", "type", None)
        .map_err(|e| format!("schema: {e}"))?
        .constraint("kt", "literal-value", "K:")
        .vertex("kx", "noCommentText", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge("kl", "kx", "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .constraint("kx", "literal-value", "C");
    let schema = b.build_abstract().map_err(|e| format!("build: {e}"))?;
    let reg = Registry::global();
    let bytes = reg
        .inner()
        .pretty_with_protocol("abc", &schema, &LayoutPolicy::default())
        .map_err(|e| format!("pretty: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("utf8: {e}"))
}

/// Parse ABC notation source into a [`ProgramView`].
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the ABC grammar rejects
/// `src`. Empty input yields `Ok(ProgramView::default())`.
pub fn parse(src: &str) -> Result<ProgramView, LanguageError> {
    parse_foreign_view(&SPEC, src)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_voice_with_expression_body() {
        let p = ProgramView {
            bpm: Some(96),
            voices: vec![VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                body: r#"(kick_4ofloor |> repeat(80))"#.into(),
            }],
            complement: vec![],
        };
        assert_eq!(parse(&emit(&p).expect("emit abc")).expect("parse abc"), p);
    }
}
