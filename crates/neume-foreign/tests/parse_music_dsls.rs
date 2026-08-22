//! Tests for the neume-foreign bridge architecture, exercising real
//! grammar-driven parsing of each bundled music DSL.
//!
//! The grammars come from the upstream Panproto GitHub repository (tag v0.71.0
//! via Cargo git dep), which bundles the actual tree-sitter binaries for
//! Lilypond, ABC, SuperCollider, Csound, and Tidal-mini.

use neume_foreign::{Language, Registry, bridge::SchemaSummary};
use panproto_schema::{Protocol, SchemaBuilder};

#[test]
fn registry_constructs_without_panic() {
    let _reg = Registry::global();
}

#[test]
fn every_foreign_language_has_a_canonical_protocol_name() {
    for lang in Language::all() {
        let name = lang.protocol_name();
        assert!(!name.is_empty(), "{lang:?} has empty protocol_name");
        assert!(
            name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{lang:?} protocol_name `{name}` should be snake_case ASCII"
        );
    }
}

#[test]
fn schema_summary_counts_vertices_and_edges() {
    let protocol = Protocol {
        name: "test".into(),
        schema_theory: "ThTest".into(),
        instance_theory: "ThTestInstance".into(),
        ..Protocol::default()
    };
    let schema = SchemaBuilder::new(&protocol)
        .vertex("root", "record", None)
        .unwrap()
        .vertex("root.a", "primitive", None)
        .unwrap()
        .vertex("root.b", "primitive", None)
        .unwrap()
        .edge("root", "root.a", "prop", Some("a"))
        .unwrap()
        .edge("root", "root.b", "prop", Some("b"))
        .unwrap()
        .build()
        .unwrap();
    let summary = SchemaSummary::from_schema(&schema);
    assert_eq!(summary.vertex_count, 3);
    assert_eq!(summary.edge_count, 2);
}

#[test]
fn foreign_language_round_trips_through_serde() {
    for lang in Language::all() {
        let json = serde_json::to_string(&lang).unwrap();
        let back: Language = serde_json::from_str(&json).unwrap();
        assert_eq!(back, lang);
    }
}

#[test]
fn lilypond_parses_into_a_non_trivial_schema() {
    let reg = Registry::global();
    let source = b"\\version \"2.24.0\"\n\\score { { c'4 d'4 e'4 f'4 } }\n";
    let schema = reg.parse(Language::Lilypond, source, "x.ly").unwrap();
    let summary = SchemaSummary::from_schema(&schema);
    assert!(summary.vertex_count > 0);
    assert!(summary.edge_count > 0);
}

#[test]
fn abc_parses_a_simple_tune() {
    let reg = Registry::global();
    let source = b"X:1\nT:Test\nM:4/4\nK:C\nCDEF GABc|\n";
    let schema = reg.parse(Language::Abc, source, "tune.abc").unwrap();
    let summary = SchemaSummary::from_schema(&schema);
    assert!(summary.vertex_count > 0);
    assert!(summary.edge_count > 0);
}

#[test]
fn supercollider_parses_a_simple_synthdef() {
    let reg = Registry::global();
    let source = b"SynthDef(\\test, { |freq=440| Out.ar(0, SinOsc.ar(freq, 0, 0.1)) }).add;\n";
    let schema = reg.parse(Language::SuperCollider, source, "x.scd").unwrap();
    let summary = SchemaSummary::from_schema(&schema);
    assert!(summary.vertex_count > 0);
    assert!(summary.edge_count > 0);
}

#[test]
fn csound_parses_a_simple_orc_file() {
    let reg = Registry::global();
    let source = b"instr 1\n  a1 oscili 0.1, 440, 1\n  out a1\nendin\n";
    let schema = reg.parse(Language::Csound, source, "x.orc").unwrap();
    let summary = SchemaSummary::from_schema(&schema);
    assert!(summary.vertex_count > 0);
    assert!(summary.edge_count > 0);
}

#[test]
fn tidal_mini_parses_a_simple_pattern() {
    let reg = Registry::global();
    let source = b"bd ~ bd ~";
    let schema = reg.parse(Language::TidalMini, source, "x.tidal").unwrap();
    let summary = SchemaSummary::from_schema(&schema);
    assert!(summary.vertex_count > 0);
    assert!(summary.edge_count > 0);
}

#[test]
fn distinct_grammars_produce_distinct_summaries_on_distinct_input() {
    let reg = Registry::global();
    let lily = reg
        .parse(Language::Lilypond, b"\\version \"2.24.0\"\n", "a.ly")
        .map(|s| SchemaSummary::from_schema(&s))
        .unwrap();
    let abc = reg
        .parse(Language::Abc, b"X:1\nT:T\nK:C\nC|\n", "a.abc")
        .map(|s| SchemaSummary::from_schema(&s))
        .unwrap();
    assert_ne!(lily, abc, "lily {lily:?} unexpectedly equals abc {abc:?}");
}
