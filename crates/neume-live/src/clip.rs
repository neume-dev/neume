//! Clip data: the contents of one slot in the session matrix.

use neume_core::Pattern;
use neume_core::ticks::Ticks;
use neume_rt::clip_player::ClipSource;
use serde::{Deserialize, Serialize};

/// One playable clip in the session view. Matches Ableton's
/// "clip" concept: a named, loopable region of musical content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Clip {
    /// MIDI clip: an event-list `Pattern` plus loop bounds.
    Midi {
        /// Display name.
        name: String,
        /// Note pattern.
        pattern: Pattern,
        /// Loop length in ticks. The pattern wraps modulo this.
        loop_ticks: Ticks,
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
    },
}

impl Clip {
    /// Display name regardless of kind.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Clip::Midi { name, .. } | Clip::Audio { name, .. } => name,
        }
    }

    /// Loop length in ticks; for audio clips this is approximated as
    /// (samples / sample_rate * BPM * PPQ / 60).
    #[must_use]
    pub fn loop_ticks(&self, bpm: f64, ppq: u32) -> Ticks {
        match self {
            Clip::Midi { loop_ticks, .. } => *loop_ticks,
            Clip::Audio {
                samples,
                channels,
                sample_rate,
                ..
            } => {
                let frames = (samples.len() / usize::from(*channels)) as f64;
                let seconds = frames / f64::from(*sample_rate);
                (seconds * bpm * f64::from(ppq) / 60.0).round() as Ticks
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
    /// output of `LoopRecorder::stop`). Warping defaults to off so
    /// the recorded length plays back literally.
    #[must_use]
    pub fn from_audio_source(name: impl Into<String>, source: &ClipSource) -> Self {
        Clip::Audio {
            name: name.into(),
            samples: source.samples().to_vec(),
            channels: source.channels(),
            sample_rate: source.sample_rate(),
            warp: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::Event;

    #[test]
    fn midi_clip_loop_length() {
        let pattern =
            Pattern::from_events([Event::new(0, 240, 60, 100, 0).unwrap()], "k");
        let c = Clip::Midi {
            name: "kick".into(),
            pattern,
            loop_ticks: 1920,
        };
        assert_eq!(c.loop_ticks(120.0, 480), 1920);
        assert!(c.is_midi());
    }

    #[test]
    fn audio_clip_loop_length_in_ticks() {
        // 48_000 samples / 48 kHz = 1 second = 2 beats at 120 BPM
        // = 960 ticks at 480 PPQ.
        let c = Clip::Audio {
            name: "loop".into(),
            samples: vec![0.0; 48_000],
            channels: 1,
            sample_rate: 48_000,
            warp: false,
        };
        assert_eq!(c.loop_ticks(120.0, 480), 960);
        assert!(c.is_audio());
    }
}
