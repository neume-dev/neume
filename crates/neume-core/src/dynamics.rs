//! Dynamic marks along a timeline.
//!
//! A [`DynamicTimeline`] is a sorted list of [`DynamicMark`]s, where
//! each mark fixes a [`Dynamic`] symbol at an absolute tick position.
//! Discrete marks (`p`, `mf`, `f`, ...) name a velocity; gradual marks
//! (`crescendo`, `decrescendo`, `HairpinStart`/`HairpinEnd`) describe
//! linear ramps between the surrounding discrete values.
//!
//! ## Denotation
//!
//! [`DynamicTimeline::velocity_at`] realises the timeline as a function
//! `Tick → Velocity` by:
//!
//! 1. Locating the last *discrete* mark at or before the query tick.
//! 2. Locating the next discrete mark.
//! 3. If a `HairpinStart` precedes the query without an intervening
//!    discrete mark, linearly interpolating between the two surrounding
//!    discrete velocities.
//! 4. Otherwise, holding the last discrete velocity.
//!
//! Outside the timeline (before the first mark or after the last), the
//! velocity is the caller-supplied ambient default.
//!
//! ## Foreign-DSL coverage
//!
//! Lilypond `\p`, `\f`, `\<`, `\!`; ABC `!p!`, `!cresc(!`, `!cresc)!`;
//! MusicXML `<dynamics>`, `<wedge type="crescendo">`. Each foreign
//! grammar's bridge maps its dynamics inventory to [`Dynamic`]
//! constructors.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

use crate::ticks::Ticks;

/// Direction marker for hairpins (gradual loud/soft transitions).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    /// `<` crescendo (getting louder).
    Crescendo,
    /// `>` decrescendo (getting softer).
    Decrescendo,
}

/// A dynamic symbol — either a discrete level or a gradual transition.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dynamic {
    /// `pp` — pianissimo (very soft).
    Pianissimo,
    /// `p` — piano (soft).
    Piano,
    /// `mp` — mezzo-piano (moderately soft).
    MezzoPiano,
    /// `mf` — mezzo-forte (moderately loud).
    MezzoForte,
    /// `f` — forte (loud).
    Forte,
    /// `ff` — fortissimo (very loud).
    Fortissimo,
    /// `fff` — fortississimo (extremely loud).
    Fortississimo,
    /// Open a hairpin (linear ramp) in the named direction.
    HairpinStart(Direction),
    /// Close the most-recent hairpin.
    HairpinEnd,
}

impl Dynamic {
    /// Resolve a discrete dynamic to its MIDI velocity. Returns `None`
    /// for hairpin endpoints (which only delimit ramps, do not name
    /// velocities themselves).
    #[must_use]
    pub const fn discrete_velocity(self) -> Option<u8> {
        match self {
            Self::Pianissimo => Some(28),
            Self::Piano => Some(50),
            Self::MezzoPiano => Some(64),
            Self::MezzoForte => Some(80),
            Self::Forte => Some(96),
            Self::Fortissimo => Some(112),
            Self::Fortississimo => Some(127),
            Self::HairpinStart(_) | Self::HairpinEnd => None,
        }
    }
}

/// A dynamic mark at an absolute tick position.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DynamicMark {
    /// Absolute tick of the mark.
    pub tick: Ticks,
    /// The dynamic symbol.
    pub dynamic: Dynamic,
}

impl DynamicMark {
    /// Construct a mark.
    #[must_use]
    pub const fn new(tick: Ticks, dynamic: Dynamic) -> Self {
        Self { tick, dynamic }
    }
}

/// Ordered list of dynamic marks across a timeline.
///
/// Invariant: `marks` is sorted by `tick` ascending. Constructors
/// enforce sorting; mutators preserve it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicTimeline {
    marks: Vec<DynamicMark>,
}

impl DynamicTimeline {
    /// Empty timeline.
    #[must_use]
    pub const fn empty() -> Self {
        Self { marks: Vec::new() }
    }

    /// Build from an iterable of marks; sort by tick stably.
    pub fn from_marks<I>(marks: I) -> Self
    where
        I: IntoIterator<Item = DynamicMark>,
    {
        let mut v: Vec<DynamicMark> = marks.into_iter().collect();
        v.sort_by_key(|m| m.tick);
        Self { marks: v }
    }

    /// Read-only view of the marks, tick-ordered.
    #[must_use]
    pub fn marks(&self) -> &[DynamicMark] {
        &self.marks
    }

    /// Insert a mark, preserving sort order.
    pub fn push(&mut self, mark: DynamicMark) {
        let idx = self.marks.partition_point(|m| m.tick <= mark.tick);
        self.marks.insert(idx, mark);
    }

    /// Compute the realised velocity at `tick`, falling back to
    /// `ambient` outside the timeline. Linear interpolation runs
    /// between hairpin-bounded discrete marks.
    #[must_use]
    pub fn velocity_at(&self, tick: Ticks, ambient: u8) -> u8 {
        if self.marks.is_empty() {
            return ambient;
        }
        // Find the last mark at or before `tick`.
        let pos = self
            .marks
            .binary_search_by(|m| {
                if m.tick <= tick {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            })
            .err()
            .unwrap_or(self.marks.len());
        if pos == 0 {
            return ambient;
        }

        // Scan backwards from `pos - 1`. Match HairpinStart/HairpinEnd
        // as nested-bracket pairs: maintain `closed_depth` of unmatched
        // closes seen so far. When a HairpinStart's matching close is
        // already accounted for (`closed_depth > 0`), the start is
        // closed; otherwise the start is open at the query tick.
        let mut last_discrete: Option<(Ticks, u8)> = None;
        let mut hairpin_active = false;
        let mut closed_depth: u32 = 0;
        for m in self.marks[..pos].iter().rev() {
            if let Some(v) = m.dynamic.discrete_velocity() {
                last_discrete = Some((m.tick, v));
                break;
            }
            match m.dynamic {
                Dynamic::HairpinEnd => {
                    closed_depth += 1;
                }
                Dynamic::HairpinStart(_) => {
                    if closed_depth > 0 {
                        closed_depth -= 1;
                    } else {
                        hairpin_active = true;
                    }
                }
                _ => {}
            }
        }
        let Some((start_tick, start_v)) = last_discrete else {
            return ambient;
        };

        if hairpin_active {
            // Look forward for the next discrete mark to interpolate to.
            let next_discrete = self.marks[pos..]
                .iter()
                .find_map(|m| m.dynamic.discrete_velocity().map(|v| (m.tick, v)));
            if let Some((end_tick, end_v)) = next_discrete {
                if end_tick > start_tick {
                    let span = (end_tick - start_tick) as f64;
                    let progress = ((tick - start_tick) as f64 / span).clamp(0.0, 1.0);
                    let interp =
                        f64::from(start_v) + progress * (f64::from(end_v) - f64::from(start_v));
                    return interp.round().clamp(0.0, 127.0) as u8;
                }
            }
        }
        start_v
    }

    /// Whether the timeline has any marks.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    /// Number of marks.
    #[must_use]
    pub fn len(&self) -> usize {
        self.marks.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ticks::{BAR, QUARTER};

    #[test]
    fn discrete_velocity_table_covers_all_levels() {
        assert_eq!(Dynamic::Pianissimo.discrete_velocity(), Some(28));
        assert_eq!(Dynamic::Forte.discrete_velocity(), Some(96));
        assert_eq!(Dynamic::Fortississimo.discrete_velocity(), Some(127));
        assert_eq!(
            Dynamic::HairpinStart(Direction::Crescendo).discrete_velocity(),
            None
        );
        assert_eq!(Dynamic::HairpinEnd.discrete_velocity(), None);
    }

    #[test]
    fn empty_timeline_returns_ambient() {
        let t = DynamicTimeline::empty();
        assert_eq!(t.velocity_at(0, 100), 100);
        assert_eq!(t.velocity_at(BAR, 50), 50);
    }

    #[test]
    fn velocity_before_first_mark_uses_ambient() {
        let t = DynamicTimeline::from_marks([DynamicMark::new(BAR, Dynamic::Piano)]);
        assert_eq!(t.velocity_at(0, 100), 100);
    }

    #[test]
    fn velocity_at_or_after_discrete_holds() {
        let t = DynamicTimeline::from_marks([DynamicMark::new(0, Dynamic::MezzoForte)]);
        assert_eq!(t.velocity_at(0, 64), 80);
        assert_eq!(t.velocity_at(BAR, 64), 80);
    }

    #[test]
    fn hairpin_interpolates_linearly_between_discretes() {
        let t = DynamicTimeline::from_marks([
            DynamicMark::new(0, Dynamic::Piano), // 50
            DynamicMark::new(QUARTER, Dynamic::HairpinStart(Direction::Crescendo)),
            DynamicMark::new(BAR, Dynamic::Forte), // 96
        ]);
        // At 0: p (50).
        assert_eq!(t.velocity_at(0, 0), 50);
        // At BAR: forte (96).
        assert_eq!(t.velocity_at(BAR, 0), 96);
        // Midway between Piano(0) and Forte(BAR): roughly 73.
        let mid = t.velocity_at(BAR / 2, 0);
        assert!((70..=76).contains(&mid), "midway = {mid}, want ~73");
    }

    #[test]
    fn hairpin_ended_before_query_holds_at_start_value() {
        let t = DynamicTimeline::from_marks([
            DynamicMark::new(0, Dynamic::Piano),
            DynamicMark::new(QUARTER, Dynamic::HairpinStart(Direction::Crescendo)),
            DynamicMark::new(BAR / 2, Dynamic::HairpinEnd),
            DynamicMark::new(BAR, Dynamic::Forte),
        ]);
        // Query after HairpinEnd but before Forte mark: hairpin is
        // closed, so we hold the last discrete (Piano = 50) until the
        // Forte mark fires.
        let v = t.velocity_at(3 * BAR / 4, 0);
        assert_eq!(v, 50);
    }

    #[test]
    fn push_maintains_sort_order() {
        let mut t = DynamicTimeline::empty();
        t.push(DynamicMark::new(BAR, Dynamic::Forte));
        t.push(DynamicMark::new(0, Dynamic::Piano));
        t.push(DynamicMark::new(BAR / 2, Dynamic::MezzoForte));
        let ticks: Vec<Ticks> = t.marks().iter().map(|m| m.tick).collect();
        assert_eq!(ticks, vec![0, BAR / 2, BAR]);
    }
}
