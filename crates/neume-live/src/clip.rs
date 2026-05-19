//! Clip data: the contents of one slot in the session matrix or
//! one cell in the arrangement timeline.

use neume_core::{MidiEvent, Pattern};
use neume_core::ticks::Ticks;
use neume_rt::clip_player::ClipSource;
use serde::{Deserialize, Serialize};

/// One playable clip. A clip's `loop_ticks` (or audio-derived
/// equivalent) is `Some(N)` when the launcher should requeue the
/// clip every `N` ticks, and `None` when the clip plays once and
/// stops. Session-view scenes produce `Some`; arrangement-view
/// sections produce `None` after pre-expanding the pattern to fill
/// the section's bar range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Clip {
    /// MIDI clip: an event-list `Pattern<MidiEvent>` plus an optional loop length.
    Midi {
        /// Display name.
        name: String,
        /// Note pattern.
        pattern: Pattern<MidiEvent>,
        /// Loop length in ticks. `Some(N)` means the launcher
        /// requeues this clip at `fire_at + N`; `None` means the
        /// clip plays once and stops.
        loop_ticks: Option<Ticks>,
    },
    /// Audio clip: an in-memory PCM buffer plus metadata.
    Audio {
        /// Display name.
        name: String,
        /// Interleaved float samples.
        samples: Vec<f32>,
        /// Channel count (1 = mono, 2 = stereo).
        channels: u16,
        /// Source sample rate.
        sample_rate: u32,
        /// `true` when warping is enabled (host time-stretches to
        /// match transport tempo).
        warp: bool,
        /// `true` if the launcher should requeue the clip at
        /// `fire_at + duration`; `false` for one-shot playback.
        looping: bool,
    },
    /// Automation clip: a stream of CC values sampled along a curve.
    /// Built by `eval_pattern_expr` from `automate :curve from FROM
    /// to TO over SPAN UNIT`. The launcher fires the samples as
    /// `SchedEvent::Cc` events at their tick offsets.
    Automation {
        /// Display name.
        name: String,
        /// MIDI channel the CC events target.
        channel: u8,
        /// CC number (0..=127). Default mapping: `mod_wheel = 1`.
        cc: u8,
        /// Sample points: `(tick_offset, value)` pairs in source
        /// order, with `tick_offset` measured from clip start.
        points: Vec<(Ticks, u8)>,
        /// Total span of the automation in ticks.
        span_ticks: Ticks,
        /// `Some(N)` if the launcher should requeue the clip at
        /// `fire_at + N` (looping automation); `None` for one-shot.
        loop_ticks: Option<Ticks>,
    },
}

impl Clip {
    /// Display name regardless of kind.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Clip::Midi { name, .. }
            | Clip::Audio { name, .. }
            | Clip::Automation { name, .. } => name,
        }
    }

    /// Loop period in ticks, or `None` for one-shot clips. The
    /// launcher consults this to decide whether to requeue a fired
    /// clip.
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub fn loop_ticks(&self, bpm: f64, ppq: u32) -> Option<Ticks> {
        match self {
            Clip::Midi { loop_ticks, .. } => *loop_ticks,
            Clip::Automation { loop_ticks, .. } => *loop_ticks,
            Clip::Audio {
                samples,
                channels,
                sample_rate,
                looping,
                ..
            } => {
                if !*looping {
                    return None;
                }
                let frames = (samples.len() / usize::from(*channels)) as f64;
                let seconds = frames / f64::from(*sample_rate);
                Some((seconds * bpm * f64::from(ppq) / 60.0).round() as Ticks)
            }
        }
    }

    /// `true` for MIDI clips.
    #[must_use]
    pub fn is_midi(&self) -> bool {
        matches!(self, Clip::Midi { .. })
    }

    /// `true` for audio clips.
    #[must_use]
    pub fn is_audio(&self) -> bool {
        matches!(self, Clip::Audio { .. })
    }

    /// Build an audio clip from a finalised `ClipSource` (e.g. the
    /// output of `LoopRecorder::stop`). Warping defaults to off,
    /// looping defaults to off (a recorded take is one-shot).
    #[must_use]
    pub fn from_audio_source(name: impl Into<String>, source: &ClipSource) -> Self {
        Clip::Audio {
            name: name.into(),
            samples: source.samples().to_vec(),
            channels: source.channels(),
            sample_rate: source.sample_rate(),
            warp: false,
            looping: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::MidiEvent;

    #[test]
    fn looping_midi_clip_reports_period() {
        let pattern =
            Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "k");
        let c = Clip::Midi {
            name: "kick".into(),
            pattern,
            loop_ticks: Some(1920),
        };
        assert_eq!(c.loop_ticks(120.0, 480), Some(1920));
        assert!(c.is_midi());
    }

    #[test]
    fn one_shot_midi_clip_reports_none() {
        let pattern =
            Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "k");
        let c = Clip::Midi {
            name: "phrase".into(),
            pattern,
            loop_ticks: None,
        };
        assert_eq!(c.loop_ticks(120.0, 480), None);
    }

    #[test]
    fn looping_audio_clip_reports_period_in_ticks() {
        // 48_000 samples / 48 kHz = 1 second = 2 beats at 120 BPM
        // = 960 ticks at 480 PPQ.
        let c = Clip::Audio {
            name: "loop".into(),
            samples: vec![0.0; 48_000],
            channels: 1,
            sample_rate: 48_000,
            warp: false,
            looping: true,
        };
        assert_eq!(c.loop_ticks(120.0, 480), Some(960));
        assert!(c.is_audio());
    }

    #[test]
    fn one_shot_audio_clip_reports_none() {
        let c = Clip::Audio {
            name: "take".into(),
            samples: vec![0.0; 48_000],
            channels: 1,
            sample_rate: 48_000,
            warp: false,
            looping: false,
        };
        assert_eq!(c.loop_ticks(120.0, 480), None);
    }

    #[test]
    fn midi_clip_serde_round_trip() {
        let pattern =
            Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "k");
        let c = Clip::Midi {
            name: "kick".into(),
            pattern,
            loop_ticks: Some(1920),
        };
        let json = serde_json::to_string(&c).unwrap();
        let back: Clip = serde_json::from_str(&json).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn audio_clip_serde_round_trip() {
        let c = Clip::Audio {
            name: "loop".into(),
            samples: vec![0.0, 0.25, -0.5, 1.0],
            channels: 2,
            sample_rate: 44_100,
            warp: true,
            looping: true,
        };
        let json = serde_json::to_string(&c).unwrap();
        let back: Clip = serde_json::from_str(&json).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn automation_clip_serde_round_trip() {
        let c = Clip::Automation {
            name: "filter".into(),
            channel: 2,
            cc: 74,
            points: vec![(0, 0), (480, 64), (960, 127)],
            span_ticks: 1920,
            loop_ticks: Some(1920),
        };
        let json = serde_json::to_string(&c).unwrap();
        let back: Clip = serde_json::from_str(&json).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn audio_loop_ticks_formula_holds_across_tempos() {
        // 48_000 frames at 48 kHz = 1 second.
        //   120 BPM, 480 PPQ -> 2 beats -> 960 ticks.
        //    60 BPM, 480 PPQ -> 1 beat  -> 480 ticks.
        //   120 BPM, 240 PPQ -> 2 beats -> 480 ticks.
        let c = Clip::Audio {
            name: "loop".into(),
            samples: vec![0.0; 48_000],
            channels: 1,
            sample_rate: 48_000,
            warp: false,
            looping: true,
        };
        assert_eq!(c.loop_ticks(120.0, 480), Some(960));
        assert_eq!(c.loop_ticks(60.0, 480), Some(480));
        assert_eq!(c.loop_ticks(120.0, 240), Some(480));
    }

    #[test]
    fn name_accessor_returns_variant_name() {
        let midi = Clip::Midi {
            name: "kick".into(),
            pattern: Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "k"),
            loop_ticks: None,
        };
        let audio = Clip::Audio {
            name: "loop".into(),
            samples: vec![],
            channels: 1,
            sample_rate: 48_000,
            warp: false,
            looping: false,
        };
        let auto = Clip::Automation {
            name: "filter".into(),
            channel: 0,
            cc: 1,
            points: vec![],
            span_ticks: 0,
            loop_ticks: None,
        };
        assert_eq!(midi.name(), "kick");
        assert_eq!(audio.name(), "loop");
        assert_eq!(auto.name(), "filter");
    }

    #[test]
    fn is_midi_and_is_audio_predicates() {
        let midi = Clip::Midi {
            name: "k".into(),
            pattern: Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "k"),
            loop_ticks: None,
        };
        let audio = Clip::Audio {
            name: "a".into(),
            samples: vec![],
            channels: 1,
            sample_rate: 48_000,
            warp: false,
            looping: false,
        };
        let auto = Clip::Automation {
            name: "f".into(),
            channel: 0,
            cc: 1,
            points: vec![],
            span_ticks: 0,
            loop_ticks: None,
        };
        assert!(midi.is_midi() && !midi.is_audio());
        assert!(audio.is_audio() && !audio.is_midi());
        assert!(!auto.is_midi() && !auto.is_audio());
    }
}
