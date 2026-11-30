//! Weighted proportional rhythm trees.
//!
//! A [`TimeTree`] keeps the nesting that flat event patterns necessarily
//! discard.  Realisation interprets that tree over a concrete tick span:
//! each internal node allocates its span among its children in proportion
//! to their integer weights, using largest-remainder apportionment so the
//! child boundaries cover the parent exactly.

use std::collections::BTreeMap;

use neume_core::{Event, Pattern, TickRange, Ticks};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::FreeHierarchy;

/// A weighted position in a proportional rhythm tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeTree<E> {
    /// Relative weight of this position within its parent.
    pub weight: u32,
    /// Event, silence, tie, or a nested subdivision.
    pub node: TimeTreeNode<E>,
}

/// The four kinds of position represented by a [`TimeTree`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeTreeNode<E> {
    /// An event payload interpreted over the position's realised span.
    Event(E),
    /// Silent time.
    Rest,
    /// Continuation of the preceding event; emits no separate event.
    Tie,
    /// Ordered proportional subdivision.
    Node(Vec<TimeTree<E>>),
}

/// Errors from checked rhythm-tree operations.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum TimeTreeError {
    /// A child index in a graft path did not exist.
    #[error("time-tree graft path is out of range at depth {depth}: child index {index}")]
    InvalidPath {
        /// Zero-based depth of the invalid path component.
        depth: usize,
        /// Child index requested at that depth.
        index: usize,
    },
}

impl<E> TimeTree<E> {
    /// Construct an event leaf.
    #[must_use]
    pub const fn event(weight: u32, event: E) -> Self {
        Self {
            weight,
            node: TimeTreeNode::Event(event),
        }
    }

    /// Construct a rest leaf.
    #[must_use]
    pub const fn rest(weight: u32) -> Self {
        Self {
            weight,
            node: TimeTreeNode::Rest,
        }
    }

    /// Construct a tie leaf.
    #[must_use]
    pub const fn tie(weight: u32) -> Self {
        Self {
            weight,
            node: TimeTreeNode::Tie,
        }
    }

    /// Construct an internal subdivision.
    #[must_use]
    pub const fn node(weight: u32, children: Vec<Self>) -> Self {
        Self {
            weight,
            node: TimeTreeNode::Node(children),
        }
    }
}

/// Realise a weighted rhythm tree over the half-open tick `span`.
///
/// Event payloads are retimed with [`Event::with_timing`].  A tie extends
/// the immediately preceding realised event through the tie span; a rest
/// breaks that continuation.  Empty nodes and leading ties are silent.
#[must_use]
pub fn realise<E: Event>(tree: &TimeTree<E>, span: TickRange) -> Pattern<E> {
    let mut slots = Vec::new();
    collect_slots(tree, span, &mut slots);

    let mut events: Vec<E> = Vec::new();
    let mut tie_target: Option<usize> = None;
    for slot in slots {
        match slot {
            RealisedSlot::Event(event, event_span) => {
                events.push(event.with_timing(event_span.start, event_span.length()));
                tie_target = Some(events.len() - 1);
            }
            RealisedSlot::Rest => tie_target = None,
            RealisedSlot::Tie(tie_span) => {
                if let Some(index) = tie_target {
                    let start = events[index].start_tick();
                    let duration = tie_span.end.saturating_sub(start);
                    events[index] = events[index].with_timing(start, duration);
                }
            }
        }
    }
    Pattern::from_events(events, "")
}

enum RealisedSlot<E> {
    Event(E, TickRange),
    Rest,
    Tie(TickRange),
}

fn collect_slots<E: Clone>(tree: &TimeTree<E>, span: TickRange, out: &mut Vec<RealisedSlot<E>>) {
    match &tree.node {
        TimeTreeNode::Event(event) => out.push(RealisedSlot::Event(event.clone(), span)),
        TimeTreeNode::Rest => out.push(RealisedSlot::Rest),
        TimeTreeNode::Tie => out.push(RealisedSlot::Tie(span)),
        TimeTreeNode::Node(children) => {
            let weights: Vec<u32> = children.iter().map(|child| child.weight).collect();
            for (child, child_span) in children.iter().zip(allocate_weighted_spans(span, &weights))
            {
                collect_slots(child, child_span, out);
            }
        }
    }
}

/// Divide `span` among integer `weights` by deterministic largest remainder.
///
/// Returned ranges are adjacent, preserve source order, start at
/// `span.start`, and end exactly at `span.end`.  Equal remainders award the
/// spare tick to the earlier child.  If every weight is zero, all children
/// are treated as weight one; individual zero weights otherwise receive a
/// zero-length span.
#[must_use]
pub fn allocate_weighted_spans(span: TickRange, weights: &[u32]) -> Vec<TickRange> {
    let mut cursor = span.start;
    largest_remainder_lengths(span.length(), weights)
        .into_iter()
        .map(|length| {
            let start = cursor;
            cursor = cursor.saturating_add(length);
            TickRange::new(start, cursor)
        })
        .collect()
}

fn largest_remainder_lengths(length: Ticks, weights: &[u32]) -> Vec<Ticks> {
    if weights.is_empty() {
        return Vec::new();
    }
    let length = length.max(0) as u128;
    let all_zero = weights.iter().all(|weight| *weight == 0);
    let effective: Vec<u128> = weights
        .iter()
        .map(|weight| if all_zero { 1 } else { u128::from(*weight) })
        .collect();
    let total: u128 = effective.iter().sum();

    let mut allocations: Vec<u128> = effective
        .iter()
        .map(|weight| length.saturating_mul(*weight) / total)
        .collect();
    let mut remaining = length.saturating_sub(allocations.iter().sum());
    let mut order: Vec<(usize, u128)> = effective
        .iter()
        .enumerate()
        .map(|(index, weight)| (index, length.saturating_mul(*weight) % total))
        .collect();
    order.sort_by(|(left_index, left_rem), (right_index, right_rem)| {
        right_rem
            .cmp(left_rem)
            .then_with(|| left_index.cmp(right_index))
    });
    for (index, _) in order {
        if remaining == 0 {
            break;
        }
        allocations[index] += 1;
        remaining -= 1;
    }

    allocations
        .into_iter()
        .map(|ticks| i64::try_from(ticks).unwrap_or(i64::MAX))
        .collect()
}

/// Substitute `subtree` at `path`, returning an unchanged clone when the
/// path is invalid.
///
/// The empty path replaces the root.  For callers that need to distinguish
/// an invalid path from a no-op, use [`try_graft`].
#[must_use]
pub fn graft<E: Clone>(host: &TimeTree<E>, path: &[usize], subtree: TimeTree<E>) -> TimeTree<E> {
    try_graft(host, path, subtree).unwrap_or_else(|_| host.clone())
}

/// Checked form of [`graft`].
///
/// # Errors
///
/// Returns [`TimeTreeError::InvalidPath`] when a path component addresses a
/// leaf or a child index that does not exist.
pub fn try_graft<E: Clone>(
    host: &TimeTree<E>,
    path: &[usize],
    subtree: TimeTree<E>,
) -> Result<TimeTree<E>, TimeTreeError> {
    try_graft_at(host, path, subtree, 0)
}

fn try_graft_at<E: Clone>(
    host: &TimeTree<E>,
    path: &[usize],
    subtree: TimeTree<E>,
    depth: usize,
) -> Result<TimeTree<E>, TimeTreeError> {
    let Some((&index, rest)) = path.split_first() else {
        return Ok(subtree);
    };
    let TimeTreeNode::Node(children) = &host.node else {
        return Err(TimeTreeError::InvalidPath { depth, index });
    };
    let Some(child) = children.get(index) else {
        return Err(TimeTreeError::InvalidPath { depth, index });
    };
    let mut replaced = children.clone();
    replaced[index] = try_graft_at(child, rest, subtree, depth + 1)?;
    Ok(TimeTree::node(host.weight, replaced))
}

/// Quantise an event pattern to a flat weighted rhythm tree.
///
/// Onsets are snapped to the nearest positive `grid` boundary.  Grid cells
/// covered by an event after its onset become ties, and uncovered cells
/// become rests.  The result has depth one (and therefore satisfies every
/// `max_depth >= 1`).  With `max_depth == 0`, the structural limit cannot
/// represent a sequence, so only the first event is retained.
#[must_use]
pub fn quantize<E: Event>(pattern: &Pattern<E>, grid: Ticks, max_depth: usize) -> TimeTree<E> {
    if max_depth == 0 {
        return pattern
            .events()
            .first()
            .cloned()
            .map_or_else(|| TimeTree::rest(1), |event| TimeTree::event(1, event));
    }

    let grid = grid.checked_abs().unwrap_or(i64::MAX).max(1);
    let mut onsets: BTreeMap<usize, E> = BTreeMap::new();
    let mut occupied_until: BTreeMap<usize, usize> = BTreeMap::new();
    let mut slot_count = ceil_div(pattern.duration_ticks().max(0), grid) as usize;

    for event in pattern.events() {
        let snapped = snap_to_grid(event.start_tick().max(0), grid);
        let onset_slot = (snapped / grid) as usize;
        let duration_slots = ceil_div(event.duration_ticks().max(1), grid).max(1) as usize;
        onsets.entry(onset_slot).or_insert_with(|| event.clone());
        occupied_until
            .entry(onset_slot)
            .and_modify(|end| *end = (*end).max(onset_slot.saturating_add(duration_slots)))
            .or_insert_with(|| onset_slot.saturating_add(duration_slots));
        slot_count = slot_count.max(onset_slot.saturating_add(duration_slots));
    }

    if slot_count == 0 {
        return TimeTree::node(1, Vec::new());
    }

    let children = (0..slot_count)
        .map(|slot| {
            if let Some(event) = onsets.get(&slot) {
                TimeTree::event(1, event.clone())
            } else if occupied_until
                .iter()
                .any(|(onset, end)| *onset < slot && slot < *end)
            {
                TimeTree::tie(1)
            } else {
                TimeTree::rest(1)
            }
        })
        .collect();
    TimeTree::node(1, children)
}

fn ceil_div(value: Ticks, divisor: Ticks) -> Ticks {
    if value <= 0 {
        0
    } else {
        1 + (value - 1) / divisor
    }
}

fn snap_to_grid(tick: Ticks, grid: Ticks) -> Ticks {
    let quotient = tick / grid;
    let remainder = tick % grid;
    let rounded = quotient.saturating_add(i64::from(remainder >= grid - remainder));
    rounded.saturating_mul(grid)
}

/// Forget timing while preserving the weighted tree skeleton.
///
/// Every weighted position becomes a labelled [`FreeHierarchy`] node.
/// Event positions contain one leaf; rests and ties become empty nodes, so
/// the existing [`crate::events`] projection recovers exactly the event
/// leaf sequence while structural reductions remain total.
#[must_use]
pub fn skeleton<E: Clone>(tree: &TimeTree<E>) -> FreeHierarchy<E> {
    let kind = match tree.node {
        TimeTreeNode::Event(_) => "event",
        TimeTreeNode::Rest => "rest",
        TimeTreeNode::Tie => "tie",
        TimeTreeNode::Node(_) => "node",
    };
    let children = match &tree.node {
        TimeTreeNode::Event(event) => vec![FreeHierarchy::leaf(event.clone())],
        TimeTreeNode::Rest | TimeTreeNode::Tie => Vec::new(),
        TimeTreeNode::Node(children) => children.iter().map(skeleton).collect(),
    };
    FreeHierarchy::node(format!("weight={}:{}", tree.weight, kind), children)
}

#[cfg(test)]
mod tests {
    use neume_core::{MidiEvent, QUARTER};
    use proptest::prelude::*;

    use super::*;
    use crate::{collapse_unary_chains, events, prune_to_depth};

    fn note(pitch: u8) -> MidiEvent {
        MidiEvent::new(0, QUARTER, pitch, 100, 0).unwrap()
    }

    proptest! {
        #[test]
        fn largest_remainder_allocation_covers_parent_exactly(
            length in 0_i64..20_000,
            weights in proptest::collection::vec(0_u32..1_000, 1..32),
        ) {
            let allocations = largest_remainder_lengths(length, &weights);
            prop_assert_eq!(allocations.len(), weights.len());
            prop_assert_eq!(allocations.iter().sum::<Ticks>(), length);
            prop_assert!(allocations.iter().all(|ticks| *ticks >= 0));
        }
    }

    #[test]
    fn weighted_boundaries_are_deterministic_and_exact() {
        let tree = TimeTree::node(
            1,
            vec![
                TimeTree::event(1, note(60)),
                TimeTree::event(1, note(62)),
                TimeTree::event(1, note(64)),
            ],
        );
        let realised = realise(&tree, TickRange::new(0, 10));
        let timing: Vec<_> = realised
            .events()
            .iter()
            .map(|event| (event.start_tick(), event.duration_ticks()))
            .collect();
        assert_eq!(timing, vec![(0, 4), (4, 3), (7, 3)]);
    }

    #[test]
    fn public_allocator_returns_an_adjacent_exact_partition() {
        let spans = allocate_weighted_spans(TickRange::new(100, 110), &[1, 1, 1]);
        assert_eq!(
            spans,
            vec![
                TickRange::new(100, 104),
                TickRange::new(104, 107),
                TickRange::new(107, 110),
            ]
        );
    }

    #[test]
    fn ties_extend_preceding_event_and_rests_emit_nothing() {
        let tree = TimeTree::node(
            1,
            vec![
                TimeTree::event(1, note(60)),
                TimeTree::tie(2),
                TimeTree::rest(1),
                TimeTree::event(1, note(64)),
            ],
        );
        let realised = realise(&tree, TickRange::new(0, 500));
        assert_eq!(realised.events().len(), 2);
        assert_eq!(realised.events()[0].start_tick(), 0);
        assert_eq!(realised.events()[0].duration_ticks(), 300);
        assert_eq!(realised.events()[1].start_tick(), 400);
        assert_eq!(realised.events()[1].duration_ticks(), 100);
    }

    #[test]
    fn a_rest_breaks_tie_continuation() {
        let tree = TimeTree::node(
            1,
            vec![
                TimeTree::event(1, note(60)),
                TimeTree::rest(1),
                TimeTree::tie(1),
            ],
        );
        let realised = realise(&tree, TickRange::new(0, 300));
        assert_eq!(realised.events()[0].duration_ticks(), 100);
    }

    #[test]
    fn graft_replaces_valid_path_and_invalid_path_is_noop() {
        let host = TimeTree::node(
            1,
            vec![
                TimeTree::event(1, note(60)),
                TimeTree::node(1, vec![TimeTree::event(1, note(62))]),
            ],
        );
        let replacement = TimeTree::event(3, note(67));
        let grafted = graft(&host, &[1, 0], replacement.clone());
        let TimeTreeNode::Node(children) = grafted.node else {
            panic!("expected root node");
        };
        let TimeTreeNode::Node(nested) = &children[1].node else {
            panic!("expected nested node");
        };
        assert_eq!(nested[0], replacement);
        assert_eq!(graft(&host, &[9], TimeTree::rest(1)), host);
        assert!(matches!(
            try_graft(&host, &[1, 9], TimeTree::rest(1)),
            Err(TimeTreeError::InvalidPath { depth: 1, index: 9 })
        ));
    }

    #[test]
    fn quantize_realise_round_trip_recovers_grid_aligned_events() {
        let input = Pattern::from_events(
            [
                note(60).with_timing(0, QUARTER),
                note(64).with_timing(2 * QUARTER, QUARTER),
            ],
            "quantized",
        );
        let tree = quantize(&input, QUARTER, 1);
        let output = realise(&tree, TickRange::new(0, 3 * QUARTER));
        assert_eq!(output.events(), input.events());
    }

    #[test]
    fn skeleton_activates_existing_hierarchy_reductions() {
        let tree = TimeTree::node(
            5,
            vec![
                TimeTree::event(2, note(60)),
                TimeTree::rest(1),
                TimeTree::node(
                    3,
                    vec![TimeTree::event(1, note(62)), TimeTree::event(1, note(64))],
                ),
            ],
        );
        let hierarchy = skeleton(&tree);
        let pitches: Vec<_> = events(&hierarchy)
            .into_iter()
            .map(|event| event.pitch())
            .collect();
        assert_eq!(pitches, vec![60, 62, 64]);
        assert!(format!("{hierarchy:?}").contains("weight=5:node"));
        assert!(prune_to_depth(&hierarchy, 2).is_ok());
        let collapsed = collapse_unary_chains(&hierarchy);
        assert_eq!(events(&collapsed).len(), 3);
    }

    #[test]
    fn time_tree_round_trips_through_serde() {
        let tree = TimeTree::node(2, vec![TimeTree::event(3, note(60)), TimeTree::tie(1)]);
        let json = serde_json::to_string(&tree).unwrap();
        let decoded: TimeTree<MidiEvent> = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, tree);
    }
}
