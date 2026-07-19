//! Source-byte provenance for events.
//!
//! Each [`crate::AnnotatedMidiEvent`] may carry an optional
//! [`SourceSpan`] pointing at the byte range in the original `.neu`
//! source that produced it. The runtime uses this to drive a
//! strudel-style "currently playing" overlay in the TUI: as the
//! audio thread fires an event, its [`SourceSpan`] is published into
//! the runtime snapshot, and the TUI source pane paints those byte
//! ranges as active.
//!
//! Granularity is up to the scheduler. The current implementation
//! attaches each voice's declaration span (`voice NAME on BUS =
//! BODY`) to every event the voice emits, so when any of the voice's
//! events fire the whole voice line lights up. A future refinement
//! can stamp finer spans per mini-notation token; the data shape
//! does not need to change.

use serde::{Deserialize, Serialize};

/// A half-open byte range `[start, end)` in some authoring source.
///
/// `start` and `end` are byte offsets into the `.neu` text the
/// runtime is playing. The pair is independent of any line/column
/// representation; the TUI converts to row/column when rendering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceSpan {
    /// Inclusive start byte.
    pub byte_start: u32,
    /// Exclusive end byte.
    pub byte_end: u32,
}

impl SourceSpan {
    /// Construct a span. Returns `None` when `end <= start`.
    #[must_use]
    pub const fn new(byte_start: u32, byte_end: u32) -> Option<Self> {
        if byte_end <= byte_start {
            None
        } else {
            Some(Self {
                byte_start,
                byte_end,
            })
        }
    }

    /// True if `byte` is inside `[start, end)`.
    #[must_use]
    pub const fn contains(&self, byte: u32) -> bool {
        byte >= self.byte_start && byte < self.byte_end
    }

    /// Length of the span in bytes.
    #[must_use]
    pub const fn len(&self) -> u32 {
        self.byte_end - self.byte_start
    }

    /// True if the span has zero length (impossible to construct via
    /// [`Self::new`]; only reachable via serde-deserialised malformed
    /// data).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.byte_end == self.byte_start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_rejects_empty_and_inverted() {
        assert!(SourceSpan::new(0, 0).is_none());
        assert!(SourceSpan::new(5, 5).is_none());
        assert!(SourceSpan::new(7, 3).is_none());
    }

    #[test]
    fn contains_is_half_open() {
        let s = SourceSpan::new(3, 7).unwrap();
        assert!(s.contains(3));
        assert!(s.contains(6));
        assert!(!s.contains(7));
        assert!(!s.contains(2));
    }
}
