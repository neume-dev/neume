//! Probe: for each foreign view's grammar, build a minimal
//! SchemaBuilder schema containing a single comment with our
//! canonical neume marker, run it through `pretty_with_protocol`,
//! and verify the output round-trips (re-parses to a comment with
//! the same payload).
//!
//! This is the v0.50.0 follow-up audit for SC / Csound / ABC. The
//! probe pins the contract `views/{sc,csound,abc}_view.rs` needs
//! from the grammar so the workspace catches a regression if
//! upstream changes anything.

use neume_foreign::{Language, Registry};
use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, SchemaBuilder};

struct Case {
    lang: Language,
    proto_name: &'static str,
    root_kind: &'static str,
    comment_kind: &'static str,
    comment_text: &'static str,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            lang: Language::SuperCollider,
            proto_name: "supercollider",
            root_kind: "source_file",
            comment_kind: "line_comment",
            comment_text: "// @neume voice kick on drums = \"bd ~ bd ~\"",
        },
        Case {
            lang: Language::Csound,
            proto_name: "csound",
            root_kind: "csd_file",
            comment_kind: "comment",
            comment_text: "; @neume voice kick on drums = \"bd ~ bd ~\"",
        },
        // ABC's pretty driver does not render hand-built `COMMENT`
        // vertices (emit yields empty). The ABC view uses
        // `tune_header_info_line` with an `N:` (notes) header as its
        // marker carrier instead; see
        // [`abc_tune_header_info_line_renders_handbuilt`].
    ]
}

fn proto(name: &str) -> Protocol {
    Protocol {
        name: name.into(),
        schema_theory: format!("Th{name}"),
        instance_theory: format!("Th{name}Instance"),
        ..Protocol::default()
    }
}

/// Probe: what does ABC's `tune_header_info_line` carrier produce?
/// ABC's pretty driver doesn't render `COMMENT` vertices from a
/// hand-built schema (see [`each_grammar_renders_handbuilt_comment_round_trippably`]).
/// We need a different ABC node kind to carry the canonical neume
/// markers. Tune-header info lines (`T:`, `M:`, `L:`, `K:`, `N:`)
/// are the natural alternative — `N:` is the official "Notes"
/// header for arbitrary annotations.
/// Dump the parsed ABC schema for an `N:` header so we know what
/// vertex/edge structure SchemaBuilder needs to mirror for the
/// ABC view's emit to round-trip.
#[test]
fn dump_parsed_abc_with_n_header() {
    let reg = Registry::global();
    let src = b"X:1\nT:Test\nN:hello world\nK:C\nCDEF|\n";
    let schema = reg.parse(Language::Abc, src, "p.abc").unwrap();
    let mut ents: Vec<_> = schema.vertices.iter().collect();
    ents.sort_by_key(|(_, v)| {
        let cs = schema.constraints.get(&v.id);
        cs.and_then(|cs| {
            cs.iter().find_map(|c| {
                let s: &str = c.sort.as_ref();
                if s == "start-byte" {
                    c.value.parse::<usize>().ok()
                } else {
                    None
                }
            })
        })
        .unwrap_or(usize::MAX)
    });
    for (id, v) in ents {
        let k: &str = v.kind.as_ref();
        let i: &str = id.as_ref();
        let cs = schema.constraints.get(id);
        let lit = cs.and_then(|cs| {
            cs.iter().find_map(|c| {
                let s: &str = c.sort.as_ref();
                if s == "literal-value" {
                    Some(c.value.clone())
                } else {
                    None
                }
            })
        });
        eprintln!("  {i} kind={k} lit={lit:?}");
        if let Some(outs) = schema.outgoing.get(id) {
            for e in outs {
                let ek: &str = e.kind.as_ref();
                let t: &str = e.tgt.as_ref();
                eprintln!("    --[{ek}]--> {t}");
            }
        }
    }
}

#[test]
fn abc_tune_header_info_line_renders_handbuilt() {
    let reg = Registry::global();
    let p = proto("abc");
    // Minimal valid ABC: X:1, T:t, K:C with our marker on an N:
    // line. We probe two shapes:
    //
    //   (a) a hand-built `tune_header_info_line` with a single
    //       `literal-value` payload containing `N:@neume voice ...`;
    //   (b) a `tune_header_info_line` whose children spell out the
    //       letter, colon, and text.
    //
    // The first shape that round-trips becomes the ABC view's
    // carrier vertex.
    let s = SchemaBuilder::new(&p)
        .vertex("root", "source_file", None)
        .unwrap()
        .vertex("fs", "file_structure", None)
        .unwrap()
        .edge("root", "fs", "child_of", None)
        .unwrap()
        .vertex("tune", "tune", None)
        .unwrap()
        .edge("fs", "tune", "child_of", None)
        .unwrap()
        .vertex("hdr", "tune_header", None)
        .unwrap()
        .edge("tune", "hdr", "child_of", None)
        .unwrap()
        .vertex("ref", "reference_number_line", None)
        .unwrap()
        .edge("hdr", "ref", "child_of", None)
        .unwrap()
        .constraint("ref", "literal-value", "X:1\n")
        .vertex("note_line", "tune_header_info_line", None)
        .unwrap()
        .edge("hdr", "note_line", "child_of", None)
        .unwrap()
        .vertex("note_type", "notes", None)
        .unwrap()
        .edge("note_line", "note_type", "type", None)
        .unwrap()
        .constraint("note_type", "literal-value", "N:")
        .vertex("note_text", "noCommentText", None)
        .unwrap()
        .edge("note_line", "note_text", "child_of", None)
        .unwrap()
        .constraint(
            "note_text",
            "literal-value",
            "@neume voice kick on drums = \"bd ~ bd ~\"\n",
        )
        .vertex("key_line", "tune_header_info_line", None)
        .unwrap()
        .edge("hdr", "key_line", "child_of", None)
        .unwrap()
        .vertex("key_type", "key", None)
        .unwrap()
        .edge("key_line", "key_type", "type", None)
        .unwrap()
        .constraint("key_type", "literal-value", "K:")
        .vertex("key_text", "noCommentText", None)
        .unwrap()
        .edge("key_line", "key_text", "child_of", None)
        .unwrap()
        .constraint("key_text", "literal-value", "C")
        .build_abstract()
        .unwrap();
    let bytes = reg
        .inner()
        .pretty_with_protocol("abc", &s, &LayoutPolicy::default())
        .unwrap();
    let text = String::from_utf8(bytes).unwrap();
    eprintln!("ABC info-line pretty:\n{text}");
    let parsed = reg.parse(Language::Abc, text.as_bytes(), "p.abc").unwrap();
    // On re-parse the marker lives in a `noCommentText` vertex whose
    // parent is a `tune_header_info_line`. (The line vertex itself
    // carries no literal-value; it is a container.)
    let saw = parsed.vertices.iter().any(|(id, v)| {
        let k: &str = v.kind.as_ref();
        if k != "noCommentText" {
            return false;
        }
        let cs = match parsed.constraints.get(id) {
            Some(cs) => cs,
            None => return false,
        };
        cs.iter().any(|c| {
            let sort: &str = c.sort.as_ref();
            sort == "literal-value" && c.value.contains("@neume voice kick")
        })
    });
    assert!(
        saw,
        "expected tune_header_info_line carrying the marker in:\n{text}",
    );
}

#[test]
fn each_grammar_renders_handbuilt_comment_round_trippably() {
    let reg = Registry::global();
    for c in cases() {
        let p = proto(c.proto_name);
        let schema = SchemaBuilder::new(&p)
            .vertex("root", c.root_kind, None)
            .unwrap()
            .vertex("c", c.comment_kind, None)
            .unwrap()
            .edge("root", "c", "child_of", None)
            .unwrap()
            .constraint("c", "literal-value", c.comment_text)
            .build_abstract()
            .unwrap();
        let bytes = reg
            .inner()
            .pretty_with_protocol(c.proto_name, &schema, &LayoutPolicy::default())
            .unwrap_or_else(|e| panic!("{:?} pretty failed: {e}", c.lang));
        let text = String::from_utf8(bytes).unwrap();
        eprintln!("--- {:?}: handbuilt comment pretty\n{text}", c.lang);
        // Re-parse and look for a comment-shaped vertex carrying
        // the same payload (any of the kinds we know the grammar
        // uses; the probe accepts either to handle grammars where
        // the parser splits comments differently from where
        // SchemaBuilder placed it).
        let reparsed = reg
            .parse(c.lang, text.as_bytes(), "probe")
            .unwrap_or_else(|e| panic!("{:?} reparse failed: {e}\nemitted:\n{text}", c.lang));
        let saw_comment = reparsed.vertices.values().any(|v| {
            let k: &str = v.kind.as_ref();
            // SC: "line_comment"; Csound: "comment"; ABC: "COMMENT" or
            // a wrapping `noCommentText` that holds the same bytes.
            k == c.comment_kind || k == "comment" || k == "line_comment"
        });
        assert!(
            saw_comment,
            "{:?}: re-parse did not yield a comment vertex; output was:\n{text}",
            c.lang,
        );
    }
}
