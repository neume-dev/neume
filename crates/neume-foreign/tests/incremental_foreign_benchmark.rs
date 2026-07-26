//! Repeatable benchmark for FGN-005 local foreign edits.
//!
//! Run with:
//! `cargo test -p neume-foreign --test incremental_foreign_benchmark -- --ignored --nocapture`

use std::hint::black_box;
use std::time::Instant;

use neume_foreign::views::voice_spans::{
    extract_voice_event_spans_for_language, extract_voice_spans_for_language,
};
use neume_foreign::{IncrementalForeignDocument, Language};

const EDITS: usize = 128;
const SOURCE_A: &str = concat!(
    "p \"kick\" $ s \"bd sd bd sd\"\n",
    "p \"hat\" $ s \"hh ~ hh ~\"\n",
    "p \"perc\" $ s \"cp ~ rs ~\"\n",
    "p \"bass\" $ n \"c2 e2 g2 e2\"\n",
);
const SOURCE_B: &str = concat!(
    "p \"kick\" $ s \"bd hh bd sd\"\n",
    "p \"hat\" $ s \"hh ~ hh ~\"\n",
    "p \"perc\" $ s \"cp ~ rs ~\"\n",
    "p \"bass\" $ n \"c2 e2 g2 e2\"\n",
);

#[test]
#[ignore = "wall-clock benchmark; run explicitly in release mode for measurements"]
fn repeated_local_foreign_edits_reuse_a_bounded_projection() {
    let baseline_start = Instant::now();
    for edit in 0..EDITS {
        let source = if edit % 2 == 0 { SOURCE_B } else { SOURCE_A };
        black_box(extract_voice_spans_for_language(Language::Tidal, source));
        black_box(extract_voice_event_spans_for_language(
            Language::Tidal,
            source,
        ));
    }
    let baseline = baseline_start.elapsed();

    let mut document = IncrementalForeignDocument::new(Language::Tidal, SOURCE_A).unwrap();
    let incremental_start = Instant::now();
    for edit in 0..EDITS {
        let source = if edit % 2 == 0 { SOURCE_B } else { SOURCE_A };
        black_box(document.update(source).unwrap());
    }
    let incremental = incremental_start.elapsed();
    let stats = document.stats();

    assert_eq!(stats.edits, EDITS);
    assert_eq!(stats.local_projection_updates, EDITS);
    assert_eq!(stats.full_projection_rebuilds, 0);
    assert!(
        stats.reused_event_projections >= EDITS * 9,
        "each edit must reuse every event projection except the edited token"
    );

    eprintln!("baseline complete projection time: {baseline:?}");
    eprintln!("retained incremental time: {incremental:?}");
    eprintln!(
        "bounded work: {} local updates, {} full rebuilds, {} reused event projections",
        stats.local_projection_updates,
        stats.full_projection_rebuilds,
        stats.reused_event_projections
    );
}
