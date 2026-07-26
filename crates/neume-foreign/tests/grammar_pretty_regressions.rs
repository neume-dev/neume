//! Focused regressions for grammar-driven canonical pretty emission.

use neume_foreign::{Language, Registry};
use panproto_parse::{edge_multiset, kind_multiset, strip_complement};

const ABC_BEAMS: &[u8] = b"X:1\nT:Test\nM:4/4\nK:C\nCDEF GABc|\n";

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
