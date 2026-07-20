//! Probe: hand-build a Lilypond AbstractSchema with a `\new Voice =
//! "label" { music }` block and emit through `pretty_with_protocol`.
//! At v0.48.1 this dropped the `=` and `"label"` children silently;
//! v0.50.0 fixes the pretty driver, and this test pins the
//! corrected behaviour so the workspace catches a regression.

use neume_foreign::{Language, Registry};
use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, SchemaBuilder};

fn lily_protocol() -> Protocol {
    Protocol {
        name: "lilypond".into(),
        schema_theory: "ThLilypond".into(),
        instance_theory: "ThLilypondInstance".into(),
        ..Protocol::default()
    }
}

#[test]
fn handbuilt_new_voice_block_emits_with_assignment_and_string_label() {
    let proto = lily_protocol();
    let schema = SchemaBuilder::new(&proto)
        .vertex("root", "lilypond_program", None)
        .unwrap()
        // \new Voice = "kick" { c, 4 r 4 c, 4 }
        .vertex("nc", "named_context", None)
        .unwrap()
        .edge("root", "nc", "child_of", None)
        .unwrap()
        .vertex("ew_new", "escaped_word", None)
        .unwrap()
        .edge("nc", "ew_new", "child_of", None)
        .unwrap()
        .constraint("ew_new", "literal-value", "\\new")
        .vertex("sym_voice", "symbol", None)
        .unwrap()
        .edge("nc", "sym_voice", "child_of", None)
        .unwrap()
        .constraint("sym_voice", "literal-value", "Voice")
        .vertex("p_eq", "punctuation", None)
        .unwrap()
        .edge("nc", "p_eq", "child_of", None)
        .unwrap()
        .constraint("p_eq", "literal-value", "=")
        .vertex("str_label", "string", None)
        .unwrap()
        .edge("nc", "str_label", "child_of", None)
        .unwrap()
        .vertex("frag_label", "string_fragment", None)
        .unwrap()
        .edge("str_label", "frag_label", "child_of", None)
        .unwrap()
        .constraint("frag_label", "literal-value", "kick")
        .vertex("blk", "expression_block", None)
        .unwrap()
        .edge("root", "blk", "child_of", None)
        .unwrap()
        .vertex("c", "symbol", None)
        .unwrap()
        .edge("blk", "c", "child_of", None)
        .unwrap()
        .constraint("c", "literal-value", "c")
        .vertex("comma", "punctuation", None)
        .unwrap()
        .edge("blk", "comma", "child_of", None)
        .unwrap()
        .constraint("comma", "literal-value", ",")
        .vertex("d4", "unsigned_integer", None)
        .unwrap()
        .edge("blk", "d4", "child_of", None)
        .unwrap()
        .constraint("d4", "literal-value", "4")
        .build_abstract()
        .unwrap();

    let bytes = Registry::global()
        .inner()
        .pretty_with_protocol("lilypond", &schema, &LayoutPolicy::default())
        .unwrap();
    let text = String::from_utf8(bytes).unwrap();
    eprintln!("PRETTY:\n{text}");

    // `\new`, `Voice`, `=`, `"kick"`, `c`, `,`, `4` all need to surface.
    assert!(text.contains("\\new"), "expected \\new in:\n{text}");
    assert!(text.contains("Voice"), "expected Voice in:\n{text}");
    assert!(
        text.contains('='),
        "expected `=` punctuation in:\n{text} — this regressed in v0.48.1",
    );
    assert!(
        text.contains("kick"),
        "expected string label 'kick' in:\n{text} — this regressed in v0.48.1",
    );
    // The pretty driver separates the pitch symbol from its
    // octave-mark punctuation with a space (`c ,`).
    assert!(text.contains("c ,"), "expected pitch `c ,` in:\n{text}");
    assert!(text.contains('4'), "expected duration `4` in:\n{text}");

    // Re-parse the output through the same grammar; it should
    // produce a Schema with the same named_context vertex.
    let reparsed = Registry::global()
        .parse(Language::Lilypond, text.as_bytes(), "rt.ly")
        .unwrap();
    let saw_named_context = reparsed.vertices.values().any(|v| {
        let k: &str = v.kind.as_ref();
        k == "named_context"
    });
    assert!(
        saw_named_context,
        "re-parse did not yield named_context; pretty output not Lilypond-valid:\n{text}",
    );
}
