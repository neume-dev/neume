//! Strudel-style "currently-playing" highlight for the source pane.
//!
//! As the audio thread advances the transport, this module computes
//! which voices have events firing at the current tick and returns
//! their source-byte spans. The source pane paints those spans with
//! a "now playing" style so the user sees their authored code
//! light up in sync with playback.
//!
//! ## Granularity
//!
//! Each span is the byte range of the entire `voice NAME on BUS =
//! BODY` declaration (the coarse granularity supplied by
//! [`neume_foreign::views::neume_view::extract_voice_spans`]). A
//! future refinement can split this into per-mini-token spans; the
//! return type does not need to change.
//!
//! ## No runtime modification
//!
//! The whole computation is TUI-side. It consumes the [`Schedule`]
//! that the runtime already publishes via the snapshot and the
//! transport tick that the audio thread publishes alongside it. No
//! per-event source-span tagging is required for this layer; the
//! event model in `neume-core` carries an optional [`SourceSpan`]
//! field for a future fine-grained refinement.

use std::collections::BTreeSet;

use neume_core::{Event, MidiEvent, Pattern, SourceSpan, ticks::Ticks};
use neume_dsl::Schedule;
use neume_dsl::voice_spans::VoiceEventSpans;

/// Compute the set of voice names whose patterns have at least one
/// event active at `tick`.
///
/// An event is "active" when `start_tick ≤ tick < start_tick +
/// duration_ticks`. A voice with no events overlapping the tick is
/// not included.
#[must_use]
pub fn active_voice_names(schedule: &Schedule, tick: Ticks) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (name, pattern) in &schedule.voices {
        if pattern_has_event_at(pattern, tick) {
            out.insert(name.clone());
        }
    }
    out
}

fn pattern_has_event_at(pattern: &Pattern<MidiEvent>, tick: Ticks) -> bool {
    pattern.events().iter().any(|ev| {
        let s = ev.start_tick();
        let d = ev.duration_ticks();
        s <= tick && tick < s + d
    })
}

/// Cross-reference [`active_voice_names`] with a precomputed
/// `voice_name → SourceSpan` table to produce the spans the source
/// pane should highlight.
#[must_use]
pub fn active_source_spans(
    schedule: &Schedule,
    voice_spans: &[(String, SourceSpan)],
    tick: Ticks,
) -> Vec<SourceSpan> {
    let active = active_voice_names(schedule, tick);
    voice_spans
        .iter()
        .filter_map(|(name, span)| {
            if active.contains(name) {
                Some(*span)
            } else {
                None
            }
        })
        .collect()
}

/// **Fine-grained** per-event source spans for the current
/// playhead, with voice-level fallback.
///
/// For every voice in the schedule that has at least one event
/// firing at `tick` (i.e. `start ≤ tick < start + duration`):
///
/// 1. If the voice has a per-event span table in `voice_event_spans`
///    (i.e. its body is a linear mini-notation literal, see
///    [`neume_dsl::voice_spans::voice_event_spans`]), emit the
///    fine-grained span for each currently-active event index.
///    The lookup uses **modular** indexing into the per-event span
///    table — `spans[event_idx % spans.len()]` — so repetitions
///    (`repeat(N)`, looped sections, scheduling multipliers) all
///    point back to the *same* source token each time it fires.
///    Strudel and Tidal display the same UX: the editor token
///    lights up every time any of its derived events plays.
///
/// 2. Otherwise (no per-event table for this voice — its body is
///    an expression, or uses non-linear mini-notation, or the
///    voice fell off the linear path for any reason), fall back
///    to the voice-level coarse span from `voice_spans`. The
///    whole `voice X on Y = ...` line lights up when any of its
///    events is active.
///
/// 3. Otherwise (no span at all known for this voice), the voice
///    contributes nothing to the highlight set. This can happen
///    when the source is mid-edit and tree-sitter recovery is
///    still figuring out where the voice declaration starts.
///
/// The returned vector is *unsorted* and may contain duplicates
/// (multiple voices with overlapping spans, or a voice whose
/// fine-grained spans happen to land on the same source token
/// twice). The caller (the source pane overlay) is responsible
/// for any normalisation it wants; for the byte-range-intersection
/// check it does, duplicates have no observable effect.
#[must_use]
pub fn active_event_spans(
    schedule: &Schedule,
    voice_event_spans: &VoiceEventSpans,
    voice_spans: &[(String, SourceSpan)],
    tick: Ticks,
) -> Vec<SourceSpan> {
    let mut out: Vec<SourceSpan> = Vec::new();
    for (name, pattern) in &schedule.voices {
        let active_indices = active_event_indices(pattern, tick);
        if active_indices.is_empty() {
            continue;
        }
        // Prefer fine-grained per-event spans.
        if let Some(spans) = voice_event_spans.get(name) {
            if !spans.is_empty() {
                for idx in &active_indices {
                    let pick = spans[idx % spans.len()];
                    out.push(pick);
                }
                continue;
            }
        }
        // Fallback: voice-level coarse span.
        if let Some((_, span)) = voice_spans.iter().find(|(n, _)| n == name) {
            out.push(*span);
        }
    }
    out
}

fn active_event_indices(pattern: &Pattern<MidiEvent>, tick: Ticks) -> Vec<usize> {
    let mut out = Vec::new();
    for (idx, ev) in pattern.events().iter().enumerate() {
        let s = ev.start_tick();
        let d = ev.duration_ticks();
        if s <= tick && tick < s + d {
            out.push(idx);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schedule_from(src: &str) -> Schedule {
        let prog = neume_dsl::parse(src).unwrap();
        neume_dsl::schedule(&prog).unwrap()
    }

    #[test]
    fn active_voice_names_at_a_tick_inside_an_event() {
        let src =
            "@bpm 120\nvoice kick on drums = \"bd ~ bd ~\"\nvoice snare on drums = \"~ sn ~ sn\"\n";
        let sched = schedule_from(src);
        // bd is at slots 0 and 2 of a quarter-of-BAR slotted pattern;
        // sn is at slots 1 and 3. So tick 0 should be inside kick's
        // first event; the snare's first event starts later.
        let active = active_voice_names(&sched, 0);
        assert!(
            active.contains("kick"),
            "tick 0 should be inside kick; got {active:?}"
        );
    }

    #[test]
    fn active_voice_names_at_a_silent_tick_is_empty_or_subset() {
        let src = "@bpm 120\nvoice kick on drums = \"bd ~ bd ~\"\n";
        let sched = schedule_from(src);
        // A tick way past the pattern's end has no overlapping events.
        let active = active_voice_names(&sched, 100_000_000);
        assert!(
            active.is_empty(),
            "expected no active voices way past end; got {active:?}"
        );
    }

    #[test]
    fn active_event_spans_returns_per_token_span_for_currently_firing_event() {
        // `"bd ~ bd ~"` materialises to 2 events at ticks 0 and
        // BAR/2 (= 1920 ticks at the default 480-PPQ × 4-beat bar).
        // The per-event span table has 2 entries pointing at the two
        // `bd` tokens. At tick 0 only the first event is active, so
        // only the first bd token's span should come back.
        let src = "voice kick on drums = \"bd ~ bd ~\"\n";
        let sched = schedule_from(src);
        let event_spans = neume_dsl::voice_spans::voice_event_spans(src);
        let voice_spans = neume_dsl::voice_spans::voice_spans(src);
        let active = active_event_spans(&sched, &event_spans, &voice_spans, 0);
        assert_eq!(
            active.len(),
            1,
            "exactly one fine-grained span at tick 0; got {active:?}"
        );
        let span = active[0];
        let slice = &src[span.byte_start as usize..span.byte_end as usize];
        assert_eq!(slice, "bd", "first bd token should be the only active span");
        // The first `bd` is at byte 23 (after `voice kick on drums = "`).
        let expected_start = src.find("\"bd ~ bd ~\"").unwrap() + 1;
        assert_eq!(span.byte_start as usize, expected_start);
    }

    #[test]
    fn active_event_spans_falls_back_to_voice_level_when_no_per_event_table() {
        // Voice with an expression body has no per-event span table.
        // The schedule still has events for it (via the let
        // expansion); the highlight should be the whole voice line.
        let src = "let kick_pat = \"bd ~ bd ~\"\nvoice kick on drums = kick_pat\n";
        let sched = schedule_from(src);
        let event_spans = neume_dsl::voice_spans::voice_event_spans(src);
        let voice_spans = neume_dsl::voice_spans::voice_spans(src);
        let active = active_event_spans(&sched, &event_spans, &voice_spans, 0);
        // Whole voice line, not per-token, because the body is an
        // expression (`kick_pat`), not a mini-string literal.
        assert_eq!(active.len(), 1);
        let slice = &src[active[0].byte_start as usize..active[0].byte_end as usize];
        assert!(
            slice.starts_with("voice kick"),
            "fallback should be voice-level; got {slice:?}"
        );
    }

    #[test]
    fn active_source_spans_filters_voice_spans_by_active_set() {
        let src =
            "@bpm 120\nvoice kick on drums = \"bd ~ bd ~\"\nvoice snare on drums = \"~ sn ~ sn\"\n";
        let sched = schedule_from(src);
        let voice_spans = vec![
            ("kick".to_owned(), SourceSpan::new(10, 30).unwrap()),
            ("snare".to_owned(), SourceSpan::new(40, 60).unwrap()),
            ("bass".to_owned(), SourceSpan::new(70, 90).unwrap()),
        ];
        let active = active_source_spans(&sched, &voice_spans, 0);
        // Tick 0: kick's first slot is firing; snare's first slot is
        // a rest; bass isn't in the schedule at all.
        assert!(active.contains(&SourceSpan::new(10, 30).unwrap()));
        assert!(!active.contains(&SourceSpan::new(70, 90).unwrap()));
    }
}
