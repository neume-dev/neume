//! Tracks: rows in the session matrix.

use serde::{Deserialize, Serialize};

use crate::clip::Clip;
use crate::effect::EffectSlot;

/// Track kinds, mirroring Ableton's MIDI / Audio / Send / Master.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    /// MIDI track: routes MIDI events to a sink.
    Midi,
    /// Audio track: plays an audio clip through the mixer.
    Audio,
    /// Return / send track: receives audio from per-track sends.
    Send,
    /// Master: final stereo bus.
    Master,
}

/// One row in the session matrix. Holds `clip_slots` clip slots
/// (each independently empty or filled), plus mixer state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// Display name.
    pub name: String,
    /// MIDI / Audio / Send / Master.
    pub kind: TrackKind,
    /// Clip slots; `None` means the slot is empty.
    pub clip_slots: Vec<Option<Clip>>,
    /// Output destination identifier. For MIDI tracks this names a
    /// MIDI port substring; for audio tracks a sink id.
    pub output: String,
    /// MIDI channel `0..=15` (only consulted for MIDI tracks).
    pub midi_channel: u8,
    /// Volume in dB. `0.0` is unity.
    pub volume_db: f32,
    /// Pan, `-1.0` left to `1.0` right.
    pub pan: f32,
    /// `true` if currently muted.
    pub mute: bool,
    /// `true` if currently soloed.
    pub solo: bool,
    /// `true` if armed for recording.
    pub armed: bool,
    /// Per-send levels, indexed by send-track index.
    pub sends: Vec<f32>,
    /// Pre-fader effect chain. Effects process in slot order; each
    /// reads / writes the same stereo pair.
    #[serde(default)]
    pub effects: Vec<EffectSlot>,
}

impl Track {
    /// Construct an empty MIDI track with the given name and slot
    /// count. Output defaults to broadcast (`""`); channel to 0.
    #[must_use]
    pub fn midi(name: &str, slots: usize) -> Self {
        Self {
            name: name.to_owned(),
            kind: TrackKind::Midi,
            clip_slots: vec![None; slots],
            output: String::new(),
            midi_channel: 0,
            volume_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            armed: false,
            sends: Vec::new(),
            effects: Vec::new(),
        }
    }

    /// Construct an empty Audio track.
    #[must_use]
    pub fn audio(name: &str, slots: usize) -> Self {
        Self {
            name: name.to_owned(),
            kind: TrackKind::Audio,
            clip_slots: vec![None; slots],
            output: String::new(),
            midi_channel: 0,
            volume_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            armed: false,
            sends: Vec::new(),
            effects: Vec::new(),
        }
    }

    /// Place `clip` in slot `index`. Replaces any existing clip.
    pub fn set_clip(&mut self, index: usize, clip: Clip) {
        if index < self.clip_slots.len() {
            self.clip_slots[index] = Some(clip);
        }
    }

    /// Clear slot `index`.
    pub fn clear_clip(&mut self, index: usize) {
        if index < self.clip_slots.len() {
            self.clip_slots[index] = None;
        }
    }

    /// `true` if the slot has a clip.
    #[must_use]
    pub fn has_clip(&self, index: usize) -> bool {
        self.clip_slots.get(index).is_some_and(Option::is_some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::{Event, Pattern};

    #[test]
    fn midi_track_starts_empty() {
        let t = Track::midi("drums", 8);
        assert_eq!(t.kind, TrackKind::Midi);
        assert_eq!(t.clip_slots.len(), 8);
        assert!(t.clip_slots.iter().all(Option::is_none));
    }

    #[test]
    fn set_clip_inserts_into_slot() {
        let mut t = Track::midi("kick", 4);
        let p = Pattern::from_events([Event::new(0, 240, 36, 100, 9).unwrap()], "k");
        t.set_clip(
            2,
            Clip::Midi {
                name: "boom".into(),
                pattern: p,
                loop_ticks: 1920,
            },
        );
        assert!(t.has_clip(2));
        assert!(!t.has_clip(0));
    }

    #[test]
    fn clear_clip_empties_slot() {
        let mut t = Track::audio("loop", 4);
        t.set_clip(
            0,
            Clip::Audio {
                name: "snap".into(),
                samples: vec![0.0; 100],
                channels: 1,
                sample_rate: 48_000,
                warp: false,
            },
        );
        t.clear_clip(0);
        assert!(!t.has_clip(0));
    }
}
