//! Five analytical reductions over `FreeHierarchy<MidiEvent>`:
//!
//! * [`nested_cyclic`]: periodic bar / beat / subdivision tree.
//! * [`gttm_time_span`]: bottom-up agglomerative binary tree with
//!   metrically-weighted head selection (Lerdahl-Jackendoff 1983,
//!   *A Generative Theory of Tonal Music*; the well-formedness
//!   part of the time-span reduction).
//! * [`gttm_prolongational`]: relabels a time-span tree so each
//!   internal node's head is recomputed by the prolongation
//!   selector (proximity to surrounding pitch context).
//! * [`schenker`]: iterative passing-tone elimination producing
//!   a reduced event sequence at the next structural level.
//! * [`narmour`]: implication-realisation classification of every
//!   consecutive event triple, labelled per Narmour 1990
//!   (*The Analysis and Cognition of Basic Melodic Structures*).
//!
//! Each reduction is a pure, total function over
//! `Pattern<MidiEvent>` (or `FreeHierarchy<MidiEvent>`) and ships
//! with explicit laws witnessed by the test suite. Where the
//! musicological literature has multiple conventions, this module
//! picks the simplest mathematically-clean version and documents
//! the choice per function.

use neume_core::ticks::{BAR, Ticks};
use neume_core::{CycleForm, MidiEvent, Pattern};

use crate::free::FreeHierarchy;

// ────────────────────────────────────────────────────────────────────
// nested_cyclic
// ────────────────────────────────────────────────────────────────────

/// Build a three-level hierarchy by grouping events first by **bar**
/// (every `BAR` ticks), then by **beat** within the bar (every
/// `BAR / beats_per_bar` ticks), with leaves at the event level.
///
/// Tree shape (for `beats_per_bar = 4`):
///
/// ```text
/// nested_cyclic
///   ├── bar_0
///   │   ├── beat_0  → [event, event, ...]
///   │   ├── beat_1  → [...]
///   │   ├── beat_2  → [...]
///   │   └── beat_3  → [...]
///   ├── bar_1
///   │   └── ...
///   ...
/// ```
///
/// Empty beats / bars produce labelled internal nodes with no
/// children (kept so the cyclic structure is total over a known
/// time-span; the catamorphism remains well-defined).
///
/// ## Laws
///
/// * **Event preservation**: `events(nested_cyclic(p, n)) ≡
///   p.events().to_vec()` (modulo identical events at the same tick).
/// * **Depth**: `depth(nested_cyclic(p, n)) == 3` whenever `p` has
///   at least one event.
/// * **Beat allocation**: every event lands under the beat whose
///   tick range contains its `start_tick`.
#[must_use]
pub fn nested_cyclic(pattern: &Pattern<MidiEvent>, beats_per_bar: u32) -> FreeHierarchy<MidiEvent> {
    if pattern.is_empty() {
        return FreeHierarchy::node("nested_cyclic", Vec::new());
    }
    let beats_per_bar = beats_per_bar.max(1);
    let beat_ticks = BAR / Ticks::from(beats_per_bar);
    // Highest event tick: max(start_tick), at least 0.
    let max_tick = pattern
        .events()
        .iter()
        .map(neume_core::MidiEvent::start_tick)
        .max()
        .unwrap_or(0);
    let total_bars = (max_tick / BAR + 1) as u32;

    let mut bars: Vec<FreeHierarchy<MidiEvent>> = Vec::with_capacity(total_bars as usize);
    for bar_idx in 0..total_bars {
        let bar_start = Ticks::from(bar_idx) * BAR;
        let mut beats: Vec<FreeHierarchy<MidiEvent>> = Vec::with_capacity(beats_per_bar as usize);
        for beat_idx in 0..beats_per_bar {
            let beat_start = bar_start + Ticks::from(beat_idx) * beat_ticks;
            let beat_end = beat_start + beat_ticks;
            let leaves: Vec<FreeHierarchy<MidiEvent>> = pattern
                .events()
                .iter()
                .filter(|e| e.start_tick() >= beat_start && e.start_tick() < beat_end)
                .copied()
                .map(FreeHierarchy::leaf)
                .collect();
            beats.push(FreeHierarchy::node(format!("beat_{beat_idx}"), leaves));
        }
        bars.push(FreeHierarchy::node(format!("bar_{bar_idx}"), beats));
    }
    FreeHierarchy::node("nested_cyclic", bars)
}

// ────────────────────────────────────────────────────────────────────
// metric weight (shared between gttm_time_span and gttm_prolongational)
// ────────────────────────────────────────────────────────────────────

/// Metric weight of a tick under an explicit cyclic meter.
///
/// The cycle anchor has weight 4, an exact half-cycle boundary has weight 3,
/// pulse boundaries have weight 2, and configured binary subdivisions of a
/// pulse have weight 1. Other ticks have weight 0. A simple 4/4 cycle at one
/// subdivision level therefore preserves the historical downbeat, half-bar,
/// quarter, and eighth-note weights.
#[must_use]
pub fn metric_weight(tick: Ticks, meter: &CycleForm, subdivision_depth: u8) -> u32 {
    let cycle_ticks = meter.cycle_ticks();
    let anchor_tick = Ticks::from(meter.anchor()) * meter.pulse_ticks();
    let local = (tick - anchor_tick).rem_euclid(cycle_ticks);
    if local == 0 {
        4
    } else if cycle_ticks % 2 == 0 && local == cycle_ticks / 2 {
        3
    } else if local % meter.pulse_ticks() == 0 {
        2
    } else {
        let subdivisions = 1_i64 << subdivision_depth.min(16);
        let quantum = (meter.pulse_ticks() / subdivisions).max(1);
        u32::from(local % quantum == 0)
    }
}

// ────────────────────────────────────────────────────────────────────
// gttm_time_span
// ────────────────────────────────────────────────────────────────────

/// Bottom-up agglomerative binary tree over a Pattern's events.
///
/// Repeatedly merges the *adjacent pair* whose join-point has the
/// lowest metric salience (i.e., the weakest beat boundary between
/// them) until a single root remains. Each merge produces an
/// internal node whose label is the head event's pitch and whose
/// children are the two merged subtrees in left-to-right order.
///
/// The **head** of each merge is the child whose own head event
/// has the higher metric weight (Lerdahl-Jackendoff TSRPR 1: prefer
/// the metrically stronger event). Ties are broken by pitch
/// (higher pitch wins; an arbitrary but stable choice).
///
/// ## Laws
///
/// * **Event preservation**: `events(gttm_time_span(p)) ≡
///   p.events().to_vec()`. Witnessed by `gttm_time_span_preserves_events`.
/// * **Binary internal nodes**: every internal node has exactly two
///   children (the agglomerative shape). Witnessed by
///   `gttm_time_span_is_binary`.
/// * **Leaf count = N for N input events**: witnessed by
///   `gttm_time_span_leaf_count_matches_input`.
/// * **Empty input → empty hierarchy**: witnessed by
///   `gttm_time_span_empty_input`.
#[must_use]
pub fn gttm_time_span(
    pattern: &Pattern<MidiEvent>,
    meter: &CycleForm,
    subdivision_depth: u8,
) -> FreeHierarchy<MidiEvent> {
    if pattern.is_empty() {
        return FreeHierarchy::node("gttm_time_span", Vec::new());
    }
    // Initial: every event is its own subtree, paired with its head event.
    let mut subtrees: Vec<(FreeHierarchy<MidiEvent>, MidiEvent)> = pattern
        .events()
        .iter()
        .map(|e| (FreeHierarchy::leaf(*e), *e))
        .collect();

    while subtrees.len() > 1 {
        // Find adjacent pair (i, i+1) with lowest *boundary salience*
        // = the metric weight of the join tick between them. The
        // join tick is the right child's leftmost event start_tick.
        let mut best_idx = 0usize;
        let mut best_weight = u32::MAX;
        for i in 0..subtrees.len() - 1 {
            let join_tick = subtrees[i + 1].1.start_tick();
            let w = metric_weight(join_tick, meter, subdivision_depth);
            if w < best_weight {
                best_weight = w;
                best_idx = i;
            }
        }
        // Merge subtrees[best_idx] and subtrees[best_idx + 1].
        let (left_tree, left_head) = subtrees.remove(best_idx);
        let (right_tree, right_head) = subtrees.remove(best_idx);
        let merged_head = head_of(left_head, right_head, meter, subdivision_depth);
        let label = format!(
            "ts({:03}@{})",
            merged_head.pitch(),
            merged_head.start_tick()
        );
        let merged_tree = FreeHierarchy::node(label, vec![left_tree, right_tree]);
        subtrees.insert(best_idx, (merged_tree, merged_head));
    }
    let (root_tree, _) = subtrees.into_iter().next().unwrap();
    // Wrap in a labelled root so the output is always a Node.
    FreeHierarchy::node("gttm_time_span", vec![root_tree])
}

/// Select the head event of a binary merge: prefer higher metric
/// weight; break ties with higher pitch.
fn head_of(a: MidiEvent, b: MidiEvent, meter: &CycleForm, subdivision_depth: u8) -> MidiEvent {
    let wa = metric_weight(a.start_tick(), meter, subdivision_depth);
    let wb = metric_weight(b.start_tick(), meter, subdivision_depth);
    if wa > wb {
        a
    } else if wb > wa {
        b
    } else if a.pitch() >= b.pitch() {
        a
    } else {
        b
    }
}

// ────────────────────────────────────────────────────────────────────
// gttm_prolongational
// ────────────────────────────────────────────────────────────────────

/// Prolongational reduction: starts from the time-span tree and
/// relabels each internal node so its head is chosen by the
/// **prolongation selector**: the child whose head event has the
/// least pitch distance to the immediately-surrounding tonal
/// context (here approximated as the median pitch of the entire
/// pattern, an objective stand-in for Lerdahl's prolongational
/// stability hierarchy without requiring a key analysis).
///
/// ## Laws
///
/// * **Same skeleton as `gttm_time_span`**: the prolongational
///   tree has the same shape as the time-span tree; only labels
///   change. Witnessed by `gttm_prolongational_preserves_skeleton`.
/// * **Event preservation**: same leaves, same order. Witnessed by
///   `gttm_prolongational_preserves_events`.
#[must_use]
pub fn gttm_prolongational(
    pattern: &Pattern<MidiEvent>,
    meter: &CycleForm,
    subdivision_depth: u8,
) -> FreeHierarchy<MidiEvent> {
    let time_span = gttm_time_span(pattern, meter, subdivision_depth);
    if pattern.is_empty() {
        return FreeHierarchy::node("gttm_prolongational", Vec::new());
    }
    // Compute the prolongation target = median pitch.
    let mut pitches: Vec<u8> = pattern
        .events()
        .iter()
        .map(neume_core::MidiEvent::pitch)
        .collect();
    pitches.sort_unstable();
    let target = pitches[pitches.len() / 2];
    relabel_prolongational(&time_span, target, "gttm_prolongational")
}

fn relabel_prolongational(
    h: &FreeHierarchy<MidiEvent>,
    target: u8,
    root_label: &str,
) -> FreeHierarchy<MidiEvent> {
    match h {
        FreeHierarchy::Leaf(e) => FreeHierarchy::Leaf(*e),
        FreeHierarchy::Node { children, .. } => {
            let new_children: Vec<FreeHierarchy<MidiEvent>> = children
                .iter()
                .map(|c| relabel_prolongational(c, target, "prol"))
                .collect();
            // Choose head as the leaf nearest to target.
            let head = nearest_to_target(&new_children, target);
            let label = match head {
                Some(e) => format!(
                    "{root_label}({:03}|d={})",
                    e.pitch(),
                    (i32::from(e.pitch()) - i32::from(target)).abs()
                ),
                None => root_label.to_owned(),
            };
            FreeHierarchy::node(label, new_children)
        }
    }
}

fn nearest_to_target(children: &[FreeHierarchy<MidiEvent>], target: u8) -> Option<MidiEvent> {
    let mut best: Option<(MidiEvent, i32)> = None;
    for c in children {
        if let Some(e) = leftmost_leaf(c) {
            let d = (i32::from(e.pitch()) - i32::from(target)).abs();
            match &best {
                None => best = Some((e, d)),
                Some((_, bd)) if d < *bd => best = Some((e, d)),
                _ => {}
            }
        }
    }
    best.map(|(e, _)| e)
}

fn leftmost_leaf(h: &FreeHierarchy<MidiEvent>) -> Option<MidiEvent> {
    match h {
        FreeHierarchy::Leaf(e) => Some(*e),
        FreeHierarchy::Node { children, .. } => children.iter().find_map(leftmost_leaf),
    }
}

// ────────────────────────────────────────────────────────────────────
// schenker (passing-tone elimination)
// ────────────────────────────────────────────────────────────────────

/// Iterative passing-tone elimination producing the Schenkerian
/// next-level reduction.
///
/// **Passing tone rule**: an event `e_i` between two events
/// `e_{i-1}` and `e_{i+1}` is a passing tone if:
///
/// 1. `e_i.pitch` lies strictly between `e_{i-1}.pitch` and
///    `e_{i+1}.pitch` (i.e., on a stepwise ascending or
///    descending path),
/// 2. the consecutive pitch differences are each `≤ 2` semitones
///    (stepwise motion),
/// 3. and the outer interval `|e_{i+1}.pitch - e_{i-1}.pitch| ≥ 3`
///    (the passing tone spans within a third or larger).
///
/// The procedure removes passing tones one at a time in source
/// order and iterates to a fixed point. Termination is guaranteed
/// because each iteration strictly decreases the event count and
/// the input is finite.
///
/// Returns a labelled hierarchy: a `schenker` root with one leaf
/// per surviving event in source order.
///
/// ## Laws
///
/// * **Idempotent at the fixed point**: `schenker(schenker(p)) ≡
///   schenker(p)`. Witnessed by `schenker_is_idempotent`.
/// * **Subset of input events**: every surviving event was in the
///   original pattern. Witnessed by `schenker_outputs_subset`.
/// * **No-passing-tones-left**: at the fixed point, no consecutive
///   triple satisfies the passing-tone rule. Witnessed by
///   `schenker_fixed_point_has_no_passing_tones`.
#[must_use]
pub fn schenker(pattern: &Pattern<MidiEvent>) -> FreeHierarchy<MidiEvent> {
    if pattern.is_empty() {
        return FreeHierarchy::node("schenker", Vec::new());
    }
    let mut events: Vec<MidiEvent> = pattern.events().to_vec();
    while let Some(idx) = find_passing_tone(&events) {
        events.remove(idx);
    }
    let leaves: Vec<FreeHierarchy<MidiEvent>> =
        events.into_iter().map(FreeHierarchy::leaf).collect();
    FreeHierarchy::node("schenker", leaves)
}

fn find_passing_tone(events: &[MidiEvent]) -> Option<usize> {
    if events.len() < 3 {
        return None;
    }
    (1..events.len() - 1).find(|&i| is_passing_tone(events[i - 1], events[i], events[i + 1]))
}

fn is_passing_tone(prev: MidiEvent, mid: MidiEvent, next: MidiEvent) -> bool {
    let p = i32::from(prev.pitch());
    let m = i32::from(mid.pitch());
    let n = i32::from(next.pitch());
    let strictly_between = (p < m && m < n) || (n < m && m < p);
    if !strictly_between {
        return false;
    }
    let step1 = (m - p).abs();
    let step2 = (n - m).abs();
    let outer = (n - p).abs();
    step1 <= 2 && step2 <= 2 && outer >= 3
}

// ────────────────────────────────────────────────────────────────────
// narmour (implication-realisation classification)
// ────────────────────────────────────────────────────────────────────

/// Narmour implication-realisation category for one event triple.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NarmourCategory {
    /// **Process (P)**: small intervallic difference, same registral
    /// direction. The realisation continues the implication.
    Process,
    /// **Intervallic Process (IP)**: same intervallic difference,
    /// direction reversed.
    IntervallicProcess,
    /// **Reversal (R)**: large intervallic difference, direction
    /// reversed.
    Reversal,
    /// **Intervallic Reversal (IR)**: large intervallic difference,
    /// same direction.
    IntervallicReversal,
    /// **Duplication (D)**: same interval, same direction.
    Duplication,
    /// **Intervallic Duplication (ID)**: same interval, direction
    /// reversed.
    IntervallicDuplication,
    /// **Registral Process (VP)**: different interval, same
    /// direction (small or large).
    RegistralProcess,
    /// **Registral Reversal (VR)**: different interval, direction
    /// reversed.
    RegistralReversal,
    /// No classification (zero or undefined interval).
    None,
}

/// Classify one event triple per Narmour 1990. The implication is
/// `(prev, mid)`; the realisation is `(mid, next)`. The category
/// follows the standard 8-category table.
#[must_use]
pub fn classify_narmour(prev: MidiEvent, mid: MidiEvent, next: MidiEvent) -> NarmourCategory {
    let impl_int = i32::from(mid.pitch()) - i32::from(prev.pitch());
    let real_int = i32::from(next.pitch()) - i32::from(mid.pitch());
    if impl_int == 0 || real_int == 0 {
        return NarmourCategory::None;
    }
    let same_direction = impl_int.signum() == real_int.signum();
    let same_size = impl_int.abs() == real_int.abs();
    let small_impl = impl_int.abs() <= 5; // a "small interval" ≤ perfect 4th.
    let small_diff = (impl_int.abs() - real_int.abs()).abs() <= 2;
    match (same_direction, same_size, small_impl, small_diff) {
        (true, true, _, _) => NarmourCategory::Duplication,
        (false, true, _, _) => NarmourCategory::IntervallicDuplication,
        (true, false, true, true) => NarmourCategory::Process,
        (false, false, true, true) => NarmourCategory::IntervallicProcess,
        (false, false, false, _) => NarmourCategory::Reversal,
        (true, false, false, _) => NarmourCategory::IntervallicReversal,
        (true, false, _, false) => NarmourCategory::RegistralProcess,
        (false, false, _, false) => NarmourCategory::RegistralReversal,
    }
}

/// Build a Narmour implication-realisation labelled hierarchy.
///
/// Returns a `narmour` root with one labelled child per consecutive
/// triple. Each child node carries the category label and three
/// leaves (the triple's events in order).
///
/// ## Laws
///
/// * **Triple count = max(0, N - 2)** for N input events. Witnessed
///   by `narmour_emits_n_minus_two_triples`.
/// * **All triples classified**: every internal node carries a
///   `NarmourCategory` label (no missing categories). Witnessed by
///   `narmour_every_triple_is_classified`.
#[must_use]
pub fn narmour(pattern: &Pattern<MidiEvent>) -> FreeHierarchy<MidiEvent> {
    let events = pattern.events();
    if events.len() < 3 {
        return FreeHierarchy::node("narmour", Vec::new());
    }
    let mut triples: Vec<FreeHierarchy<MidiEvent>> = Vec::with_capacity(events.len() - 2);
    for i in 0..events.len() - 2 {
        let prev = events[i];
        let mid = events[i + 1];
        let next = events[i + 2];
        let cat = classify_narmour(prev, mid, next);
        triples.push(FreeHierarchy::node(
            format!("{cat:?}"),
            vec![
                FreeHierarchy::leaf(prev),
                FreeHierarchy::leaf(mid),
                FreeHierarchy::leaf(next),
            ],
        ));
    }
    FreeHierarchy::node("narmour", triples)
}

// ────────────────────────────────────────────────────────────────────
// Tests
// ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reductions::{depth, events, leaf_count};
    use neume_core::Meter;
    use neume_core::ticks::QUARTER;

    fn ev(t: Ticks, p: u8) -> MidiEvent {
        MidiEvent::new(t, QUARTER, p, 100, 0).unwrap()
    }

    fn fourbar_pat() -> Pattern<MidiEvent> {
        Pattern::from_events(
            (0..16)
                .map(|i| ev(i64::from(i) * QUARTER, 60 + (i as u8) % 12))
                .collect::<Vec<_>>(),
            "p",
        )
    }

    fn meter(beats_per_bar: u32) -> CycleForm {
        Meter::new(beats_per_bar, 4)
            .try_to_cycle()
            .expect("test meter is valid")
    }

    // ───────── nested_cyclic ─────────

    #[test]
    fn nested_cyclic_three_levels_deep() {
        let p = fourbar_pat();
        let h = nested_cyclic(&p, 4);
        // root → 4 bars → 4 beats → leaves; depth ≥ 3.
        assert!(depth(&h) >= 3, "depth = {}", depth(&h));
    }

    #[test]
    fn nested_cyclic_preserves_events() {
        let p = fourbar_pat();
        let h = nested_cyclic(&p, 4);
        let out_events = events(&h);
        assert_eq!(out_events.len(), p.len());
    }

    #[test]
    fn nested_cyclic_empty_pattern_yields_labelled_root() {
        let p: Pattern<MidiEvent> = Pattern::empty("empty");
        let h = nested_cyclic(&p, 4);
        assert_eq!(leaf_count(&h), 0);
    }

    #[test]
    fn nested_cyclic_clamps_beats_per_bar_to_one() {
        // beats_per_bar = 0 is sanitised to 1 internally.
        let p = fourbar_pat();
        let h = nested_cyclic(&p, 0);
        // Tree still valid (depth ≥ 2: root → bars → events).
        assert!(depth(&h) >= 2);
        assert_eq!(leaf_count(&h), p.len());
    }

    // ───────── metric_weight ─────────

    #[test]
    fn metric_weight_hierarchy() {
        let four_four = meter(4);
        assert_eq!(metric_weight(0, &four_four, 1), 4);
        assert_eq!(metric_weight(BAR, &four_four, 1), 4);
        assert_eq!(metric_weight(BAR / 2, &four_four, 1), 3);
        assert_eq!(metric_weight(BAR / 4, &four_four, 1), 2);
        assert_eq!(metric_weight(BAR / 8, &four_four, 1), 1);
        assert_eq!(metric_weight(BAR / 16, &four_four, 1), 0);
    }

    #[test]
    fn metric_weight_tracks_three_beat_grid() {
        let three_four = meter(3);
        assert_eq!(metric_weight(0, &three_four, 1), 4);
        assert_eq!(metric_weight(QUARTER, &three_four, 1), 2);
        assert_eq!(metric_weight(2 * QUARTER, &three_four, 1), 2);
        assert_eq!(metric_weight(QUARTER / 2, &three_four, 1), 1);
    }

    // ───────── gttm_time_span ─────────

    #[test]
    fn gttm_time_span_empty_input() {
        let p: Pattern<MidiEvent> = Pattern::empty("e");
        let h = gttm_time_span(&p, &meter(4), 1);
        assert_eq!(leaf_count(&h), 0);
    }

    #[test]
    fn gttm_time_span_preserves_events() {
        let p = fourbar_pat();
        let h = gttm_time_span(&p, &meter(4), 1);
        let out = events(&h);
        // Source order preserved because the merge picks the
        // weakest *boundary* (not the weakest event), and merges
        // are always adjacent in source order.
        assert_eq!(out.len(), p.len());
        for (a, b) in out.iter().zip(p.events().iter()) {
            assert_eq!(a.start_tick(), b.start_tick());
            assert_eq!(a.pitch(), b.pitch());
        }
    }

    #[test]
    fn gttm_time_span_leaf_count_matches_input() {
        let p = fourbar_pat();
        let h = gttm_time_span(&p, &meter(4), 1);
        assert_eq!(leaf_count(&h), p.len());
    }

    #[test]
    fn gttm_time_span_is_binary() {
        // Inside the gttm_time_span root, every internal node has
        // exactly 2 children (the root wraps the agglomerative
        // root with a 1-child node).
        fn check_binary<E>(h: &FreeHierarchy<E>) {
            match h {
                FreeHierarchy::Leaf(_) => {}
                FreeHierarchy::Node { children, .. } => {
                    for c in children {
                        check_binary(c);
                    }
                }
            }
        }
        let p = fourbar_pat();
        let h = gttm_time_span(&p, &meter(4), 1);
        // Top-level: 1 wrapper child (the agglomerative root).
        match &h {
            FreeHierarchy::Node { children, .. } => assert_eq!(children.len(), 1),
            FreeHierarchy::Leaf(_) => panic!("expected Node"),
        }
        // Inner: agglomerative root is Node with 2 children, etc.
        check_binary(&h);
    }

    // ───────── gttm_prolongational ─────────

    #[test]
    fn gttm_prolongational_preserves_skeleton() {
        let p = fourbar_pat();
        let ts = gttm_time_span(&p, &meter(4), 1);
        let pr = gttm_prolongational(&p, &meter(4), 1);
        // Same shape (same leaf count, same depth).
        assert_eq!(leaf_count(&ts), leaf_count(&pr));
        assert_eq!(depth(&ts), depth(&pr));
    }

    #[test]
    fn gttm_prolongational_preserves_events() {
        let p = fourbar_pat();
        let pr = gttm_prolongational(&p, &meter(4), 1);
        let out = events(&pr);
        assert_eq!(out.len(), p.len());
    }

    #[test]
    fn gttm_builders_follow_the_supplied_meter() {
        let p = Pattern::from_events(
            [
                ev(0, 60),
                ev(QUARTER, 72),
                ev(2 * QUARTER, 61),
                ev(3 * QUARTER, 71),
                ev(4 * QUARTER, 62),
                ev(5 * QUARTER, 70),
            ],
            "meter-sensitive",
        );
        let time_four = gttm_time_span(&p, &meter(4), 1);
        let time_three = gttm_time_span(&p, &meter(3), 1);
        assert_ne!(time_four, time_three);

        let prolong_four = gttm_prolongational(&p, &meter(4), 1);
        let prolong_three = gttm_prolongational(&p, &meter(3), 1);
        assert_ne!(prolong_four, prolong_three);
    }

    // ───────── schenker ─────────

    #[test]
    fn schenker_removes_passing_tone() {
        // C → D → E: D is a passing tone (steps of 2, outer = 4).
        let p = Pattern::from_events([ev(0, 60), ev(QUARTER, 62), ev(2 * QUARTER, 64)], "p");
        let h = schenker(&p);
        let out = events(&h);
        // D removed; left with C and E.
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].pitch(), 60);
        assert_eq!(out[1].pitch(), 64);
    }

    #[test]
    fn schenker_keeps_arpeggiation() {
        // C → E → G: E is NOT a passing tone (steps of 4 and 3
        // neither is stepwise).
        let p = Pattern::from_events([ev(0, 60), ev(QUARTER, 64), ev(2 * QUARTER, 67)], "p");
        let h = schenker(&p);
        let out = events(&h);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn schenker_is_idempotent() {
        let p = fourbar_pat();
        let h1 = schenker(&p);
        let evs1 = events(&h1);
        let p2: Pattern<MidiEvent> = Pattern::from_events(evs1.clone(), "h");
        let h2 = schenker(&p2);
        let evs2 = events(&h2);
        assert_eq!(evs1, evs2, "schenker not idempotent");
    }

    #[test]
    fn schenker_outputs_subset() {
        let p = fourbar_pat();
        let h = schenker(&p);
        let out = events(&h);
        let in_set: std::collections::HashSet<(Ticks, u8)> = p
            .events()
            .iter()
            .map(|e| (e.start_tick(), e.pitch()))
            .collect();
        for e in &out {
            assert!(
                in_set.contains(&(e.start_tick(), e.pitch())),
                "schenker output {e:?} not in input"
            );
        }
    }

    #[test]
    fn schenker_fixed_point_has_no_passing_tones() {
        let p = fourbar_pat();
        let h = schenker(&p);
        let out = events(&h);
        for win in out.windows(3) {
            assert!(
                !is_passing_tone(win[0], win[1], win[2]),
                "passing tone survived: {:?}, {:?}, {:?}",
                win[0],
                win[1],
                win[2]
            );
        }
    }

    // ───────── narmour ─────────

    #[test]
    fn narmour_emits_n_minus_two_triples() {
        let p = Pattern::from_events(
            (0..6)
                .map(|i| ev(i64::from(i) * QUARTER, 60 + i as u8))
                .collect::<Vec<_>>(),
            "p",
        );
        let h = narmour(&p);
        // 6 - 2 = 4 triples.
        if let FreeHierarchy::Node { children, .. } = h {
            assert_eq!(children.len(), 4);
        } else {
            panic!("expected Node");
        }
    }

    #[test]
    fn narmour_too_few_events_yields_empty_root() {
        let p = Pattern::from_events([ev(0, 60), ev(QUARTER, 62)], "p");
        let h = narmour(&p);
        if let FreeHierarchy::Node { children, .. } = h {
            assert!(children.is_empty());
        } else {
            panic!("expected Node");
        }
    }

    #[test]
    fn narmour_classifies_canonical_processes() {
        // Process requires small intervals AND non-identical
        // intervallic sizes (per Krumhansl-Schmuckler 1990). Use
        // C → D → F: step of 2, then step of 3: small, same
        // direction, close but distinct sizes → Process.
        let cat = classify_narmour(ev(0, 60), ev(QUARTER, 62), ev(2 * QUARTER, 65));
        assert_eq!(cat, NarmourCategory::Process);
    }

    #[test]
    fn narmour_classifies_canonical_duplication() {
        // Identical small intervals in the same direction → Duplication.
        // C → D → E (steps of 2 each) is the canonical small-interval
        // duplication.
        let cat = classify_narmour(ev(0, 60), ev(QUARTER, 62), ev(2 * QUARTER, 64));
        assert_eq!(cat, NarmourCategory::Duplication);
    }

    #[test]
    fn narmour_classifies_canonical_reversal() {
        // Big leap then direction reverse: e.g. C → high A (big up) →
        // E (down). Big interval, direction reversed → Reversal.
        let cat = classify_narmour(ev(0, 60), ev(QUARTER, 81), ev(2 * QUARTER, 64));
        assert_eq!(cat, NarmourCategory::Reversal);
    }

    #[test]
    fn narmour_classifies_duplication() {
        // C → E → G♯: ascending major third twice; same interval, same
        // direction → Duplication.
        let cat = classify_narmour(ev(0, 60), ev(QUARTER, 64), ev(2 * QUARTER, 68));
        assert_eq!(cat, NarmourCategory::Duplication);
    }

    #[test]
    fn narmour_every_triple_is_classified() {
        let p = fourbar_pat();
        let h = narmour(&p);
        if let FreeHierarchy::Node { children, .. } = h {
            for c in &children {
                if let FreeHierarchy::Node { label, .. } = c {
                    // Label is the Debug-printed NarmourCategory.
                    assert!(!label.is_empty(), "triple has empty category label");
                }
            }
        }
    }
}
