//! Focused regressions for grammar-driven canonical pretty emission.

use neume_foreign::{Language, Registry};
use panproto_parse::{edge_multiset, kind_multiset, strip_complement};

const ABC_BEAMS: &[u8] = b"X:1\nT:Test\nM:4/4\nK:C\nCDEF GABc|\n";
const TIDAL_APPLICATIONS: &[u8] = b"d1 $ s \"bd ~ bd ~\" # gain \"0.8\"\n";

#[test]
fn abc_canonical_pretty_preserves_beam_multiplicity() {
    let registry = Registry::new();
    let bridge = registry
        .grammar_bridge(Language::Abc, &panproto_parse::LayoutPolicy::default())
        .expect("registered ABC grammar bridge");
    let mut expected = bridge.runtime().parse(ABC_BEAMS).expect("parse ABC");
    let canonical = bridge
        .emit_canonical(&expected)
        .expect("emit canonical ABC");

    assert!(
        String::from_utf8_lossy(&canonical).contains("CD EF GABc"),
        "canonical output must retain all three beam boundaries"
    );

    strip_complement(&mut expected);
    let mut actual = bridge
        .runtime()
        .parse(&canonical)
        .expect("reparse canonical ABC");
    strip_complement(&mut actual);
    assert_eq!(kind_multiset(&actual), kind_multiset(&expected));
    assert_eq!(edge_multiset(&actual), edge_multiset(&expected));
    bridge
        .check_source(ABC_BEAMS)
        .expect("ABC bridge law holds after canonical repair");
}

#[test]
fn haskell_canonical_pretty_preserves_tidal_applications() {
    let registry = Registry::new();
    let bridge = registry
        .grammar_bridge(Language::Tidal, &panproto_parse::LayoutPolicy::default())
        .expect("registered Haskell grammar bridge");
    let mut expected = bridge
        .runtime()
        .parse(TIDAL_APPLICATIONS)
        .expect("parse Tidal");
    let canonical = bridge
        .emit_canonical(&expected)
        .expect("emit canonical Tidal");

    assert_eq!(
        String::from_utf8_lossy(&canonical).trim(),
        r#"d1 $ s "bd ~ bd ~" # gain "0.8""#,
        "canonical output must retain both application functions"
    );

    strip_complement(&mut expected);
    let mut actual = bridge
        .runtime()
        .parse(&canonical)
        .expect("reparse canonical Tidal");
    strip_complement(&mut actual);
    assert_eq!(kind_multiset(&actual), kind_multiset(&expected));
    assert_eq!(edge_multiset(&actual), edge_multiset(&expected));
    bridge
        .check_source(TIDAL_APPLICATIONS)
        .expect("Tidal bridge law holds after canonical repair");
}
