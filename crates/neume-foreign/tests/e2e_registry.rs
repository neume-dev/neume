//! End-to-end coverage of `Registry`: grammar registration, parse
//! through every registered grammar, panproto `Protolens` accessor,
//! the `has` probe, and singleton sharing semantics.

use neume_foreign::{Language, Registry};
use panproto_parse::LayoutPolicy;

#[test]
fn every_registered_language_is_visible_via_has() {
    let reg = Registry::global();
    for lang in Language::all() {
        assert!(
            reg.has(lang),
            "{lang:?} should report as registered but did not",
        );
    }
}

#[test]
fn every_registered_language_parses_a_minimal_program_into_a_schema() {
    let reg = Registry::global();
    // Per-language minimal valid input. The exact source text was
    // chosen to be the smallest program each grammar accepts without
    // emitting an ERROR node.
    let cases: &[(Language, &[u8], &str)] = &[
        (Language::Neume, b"@bpm 120\n", "neume"),
        (Language::Lilypond, b"\\version \"2.24.0\"\n", "lilypond"),
        (Language::Abc, b"X:1\nT:t\nK:C\n", "abc"),
        (Language::SuperCollider, b"// hello\n", "supercollider"),
        (Language::Csound, b"; hello\n", "csound"),
        (Language::TidalMini, b"bd", "tidal_mini"),
        (Language::Tidal, b"d1 $ s \"bd\"\n", "haskell"),
    ];
    for (lang, src, expected_protocol) in cases {
        let schema = reg
            .parse(*lang, src, "audit")
            .unwrap_or_else(|e| panic!("{lang:?} failed minimal parse: {e}"));
        assert_eq!(
            &schema.protocol, expected_protocol,
            "{lang:?} protocol mismatch",
        );
        assert!(
            !schema.vertices.is_empty(),
            "{lang:?} returned empty schema for {:?}",
            std::str::from_utf8(src).unwrap_or("<bytes>"),
        );
    }
}

#[test]
fn parse_emit_protolens_is_constructible_for_every_grammar() {
    let reg = Registry::global();
    let policy = LayoutPolicy::default();
    for lang in Language::grammar_all() {
        let res = reg.parse_emit_protolens(lang, &policy);
        assert!(
            res.is_ok(),
            "Protolens construction failed for {lang:?}: {:?}",
            res.err(),
        );
    }
}

#[test]
fn global_returns_a_stable_singleton_reference() {
    let a = Registry::global();
    let b = Registry::global();
    let a_ptr = std::ptr::from_ref::<Registry>(a);
    let b_ptr = std::ptr::from_ref::<Registry>(b);
    assert_eq!(
        a_ptr, b_ptr,
        "Registry::global() must return the same process-wide instance"
    );
}

#[test]
fn neume_grammar_walks_voice_decl_with_name_bus_and_body_fields() {
    let reg = Registry::global();
    let src = b"@bpm 122\nvoice kick on drums = \"bd ~ bd ~\"\n";
    let schema = reg.parse(Language::Neume, src, "kick.neu").unwrap();
    // Find the voice_decl vertex.
    let voice_decl_vid = schema
        .vertices
        .iter()
        .find_map(|(id, v)| {
            let k: &str = v.kind.as_ref();
            if k == "voice_decl" {
                Some(id.clone())
            } else {
                None
            }
        })
        .expect("neume grammar should produce a voice_decl vertex");
    // Outgoing edges should expose name / bus / body as edge.kind.
    let outs = schema
        .outgoing
        .get(&voice_decl_vid)
        .expect("voice_decl has outgoing edges");
    let kinds: std::collections::BTreeSet<String> = outs
        .iter()
        .map(|e| {
            let s: &str = e.kind.as_ref();
            s.to_string()
        })
        .collect();
    for required in &["name", "bus", "body"] {
        assert!(
            kinds.contains(*required),
            "voice_decl missing `{required}` edge; saw: {kinds:?}",
        );
    }
}

#[test]
fn unknown_language_via_protocol_name_returns_unknownlanguage_error() {
    let reg = Registry::global();
    let res = reg
        .inner()
        .parse_with_protocol("definitely-not-a-language", b"", "probe");
    assert!(
        matches!(res, Err(panproto_parse::ParseError::UnknownLanguage { .. })),
        "expected UnknownLanguage for bogus protocol name; got {res:?}",
    );
}

#[test]
fn neume_grammar_distinguishes_voice_decl_from_directive() {
    let reg = Registry::global();
    let src = b"@bpm 120\nvoice kick on drums = \"bd\"\n";
    let schema = reg.parse(Language::Neume, src, "audit.neu").unwrap();
    let mut kind_counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for v in schema.vertices.values() {
        let k: &str = v.kind.as_ref();
        *kind_counts.entry(k.to_string()).or_insert(0) += 1;
    }
    assert_eq!(
        kind_counts.get("voice_decl").copied().unwrap_or(0),
        1,
        "expected one voice_decl in schema; got kinds {kind_counts:?}",
    );
    assert_eq!(
        kind_counts.get("directive").copied().unwrap_or(0),
        1,
        "expected one directive in schema for `@bpm`; got kinds {kind_counts:?}",
    );
}
