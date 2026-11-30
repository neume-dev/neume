//! Compositional reasoning protocols.
//!
//! [`HarmonicContext`] is the abstract face of "what pitches are in"
//! at a tick: scales, chord progressions, Forte sets, Coleman axes,
//! and spectral overtone systems all implement it. [`RhythmicContext`]
//! is the abstract face of metric structure: 4/4, polymeter, Euclidean
//! grids, density arcs, and free time all implement it.
//!
//! These traits are intentionally object-safe so a composition can
//! carry a `Box<dyn HarmonicContext>` without specialising its body
//! to a particular implementation.

use crate::ticks::Ticks;

/// A model of which pitch classes are in at any tick.
pub trait HarmonicContext {
    /// Display name; surfaces in diagnostics and module imports.
    fn name(&self) -> &str;

    /// Pitch classes (0..=11) available at `tick`.
    fn pitch_classes_at(&self, tick: Ticks) -> Vec<u8>;

    /// Root pitch class (0..=11) at `tick`.
    fn root_at(&self, tick: Ticks) -> u8;

    /// Concrete MIDI pitches in `[octave_low, octave_high]` octaves
    /// that are admissible at `tick`.
    fn realize(&self, tick: Ticks, octave_low: i32, octave_high: i32) -> Vec<u8> {
        let pcs = self.pitch_classes_at(tick);
        let mut out = Vec::new();
        for octave in octave_low..=octave_high {
            for pc in &pcs {
                let p = octave * 12 + i32::from(*pc);
                if (0..=127).contains(&p) {
                    out.push(p as u8);
                }
            }
        }
        out
    }

    /// True iff `pitch` belongs to the harmonic context at `tick`.
    fn is_chord_tone(&self, pitch: u8, tick: Ticks) -> bool {
        self.pitch_classes_at(tick).contains(&(pitch % 12))
    }
}

/// A model of metric structure: where strong and weak positions fall.
pub trait RhythmicContext {
    /// Display name.
    fn name(&self) -> &str;

    /// Strong-beat tick positions in `[start_tick, end_tick)`.
    fn strong_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks>;

    /// Weak-beat tick positions in `[start_tick, end_tick)`.
    fn weak_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks>;

    /// Every grid position in `[start_tick, end_tick)`.
    fn grid_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks> {
        let mut out = self.strong_positions(start_tick, end_tick);
        out.extend(self.weak_positions(start_tick, end_tick));
        out.sort_unstable();
        out
    }

    /// Continuous metric weight at `tick`, in `[0.0, 1.0]`.
    fn metric_weight(&self, tick: Ticks) -> f64;
}
