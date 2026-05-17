//! Session model: tracks + scenes + clip-slot matrix.

use neume_core::ticks::{BAR, Ticks};
use serde::{Deserialize, Serialize};

use crate::clip::Clip;
use crate::kernel_runtime::RuntimeKernel;
use crate::track::Track;

/// One row in the session matrix maps to one Scene name. Scenes are
/// columns of clips; launching a scene fires every non-empty clip in
/// that column simultaneously (subject to quantization).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// Display name.
    pub name: String,
}

/// Quantization grid for clip launches: a clip-launch request waits
/// until the next grid boundary before actually firing.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchQuantize {
    /// Fire immediately.
    None,
    /// Fire on the next bar boundary.
    Bar,
    /// Fire on the next half-bar.
    HalfBar,
    /// Fire on the next beat.
    Beat,
    /// Fire on the next sixteenth.
    Sixteenth,
}

impl LaunchQuantize {
    /// Number of ticks per grid step under the project PPQ.
    #[must_use]
    pub fn step_ticks(self, ppq: u32) -> Ticks {
        match self {
            LaunchQuantize::None => 1,
            LaunchQuantize::Bar => Ticks::from(ppq) * 4,
            LaunchQuantize::HalfBar => Ticks::from(ppq) * 2,
            LaunchQuantize::Beat => Ticks::from(ppq),
            LaunchQuantize::Sixteenth => Ticks::from(ppq) / 4,
        }
    }

    /// Smallest `target_tick` not less than `now` that lies on the
    /// grid. With `None`, returns `now` unchanged.
    #[must_use]
    pub fn next_boundary(self, now: Ticks, ppq: u32) -> Ticks {
        let step = self.step_ticks(ppq).max(1);
        if matches!(self, LaunchQuantize::None) {
            return now;
        }
        let remainder = now.rem_euclid(step);
        if remainder == 0 {
            now
        } else {
            now + (step - remainder)
        }
    }
}

/// One section of the arrangement timeline. Sections fire once when
/// the transport reaches `start_bar`; their clips have
/// `loop_ticks = None` (one-shot). A session's `arrangement` is a
/// sequence of these in source order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrangementSection {
    /// Display name (matches the `section 'NAME'` literal).
    pub name: String,
    /// Section start, in bars.
    pub start_bar: u32,
    /// Section end (exclusive), in bars.
    pub end_bar: u32,
    /// Index into `Session::scenes`: the column the section's clips
    /// live in. The launcher fires every non-empty cell of that
    /// column at `start_bar * BAR`.
    pub scene_index: usize,
    /// `section ... strategy <id>` value. Empty when omitted.
    /// Strategy registries (e.g. drone, fill, ostinato) are honored
    /// by the launcher when known; unknown strategies are passed
    /// through verbatim so a future registry can pick them up.
    #[serde(default)]
    pub strategy: String,
    /// `section ... scene <id>` value. Empty when omitted. Carries
    /// the legacy scene tag from the source so downstream tooling
    /// can match against it.
    #[serde(default)]
    pub scene_tag: String,
    /// `section ... intensity <expr>` evaluated at schedule time.
    /// The launcher multiplies fired events' velocities by this
    /// value (clamped to `[0.0, 2.0]`) so a `intensity 0.6` section
    /// plays softer. `None` leaves the velocities untouched.
    #[serde(default)]
    pub intensity: Option<f64>,
}

/// The full session model. One `Session` corresponds to one Ableton
/// `.als` project (without the audio engine state).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    /// Display name.
    pub name: String,
    /// Tracks, in display order.
    pub tracks: Vec<Track>,
    /// Scenes (one per clip-slot column). Each scene is launchable
    /// independently from the session-view side of the runtime.
    pub scenes: Vec<Scene>,
    /// Arrangement timeline. When non-empty, the runtime auto-fires
    /// these sections in source order at their declared `start_bar`.
    /// When empty, the session is session-view only and the launcher
    /// fires nothing automatically.
    #[serde(default)]
    pub arrangement: Vec<ArrangementSection>,
    /// `true` if the launched session-view scenes should self-requeue
    /// every `Clip.loop_ticks`. `false` means scenes play once and
    /// stop. Arrangement sections always play once regardless.
    #[serde(default = "default_scene_loop")]
    pub scenes_loop: bool,
    /// `on cue 'name': body` handlers, pre-evaluated. Firing a cue
    /// schedules the bound pattern at the current transport tick.
    #[serde(default)]
    pub cues: std::collections::BTreeMap<String, neume_core::Pattern>,
    /// `cue 'name' = trigger_expr` declarations, pre-evaluated. The
    /// runtime watches these for events on every block; when an
    /// event fires, the matching `on cue 'name'` handler is
    /// auto-scheduled. Sessions without auto-fire can leave the map
    /// empty and use `LiveRuntime::fire_cue` for explicit
    /// triggering.
    #[serde(default)]
    pub cue_triggers: std::collections::BTreeMap<String, neume_core::Pattern>,
    /// `mod name = lfo ...` modulation plans. The live runtime
    /// samples each LFO once per audio block and emits CC events at
    /// the configured channel/CC.
    #[serde(default)]
    pub modulations: std::collections::BTreeMap<String, neume_dsl::ModulationPlan>,
    /// Live improv kernels, one per `improv kernel ...` declaration
    /// in the source program. The audio thread steps each kernel
    /// once per block and merges the emitted events into the
    /// dispatched batch. Not serialized: kernels are derived from
    /// the parsed program at session-load time.
    #[serde(default, skip)]
    pub kernels: Vec<RuntimeKernel>,
    /// Global launch quantization.
    pub launch_quantize: LaunchQuantize,
    /// Default loop length (ticks) used when creating new MIDI clips.
    pub default_loop_ticks: Ticks,
    /// `@midi-clock` declarations collapsed from the program. At most
    /// one Master and one Slave can be active at a time; later
    /// declarations of the same role replace earlier ones in
    /// `LiveRuntime::start`. Empty when the program is MIDI-clock-
    /// agnostic.
    #[serde(default)]
    pub midi_clocks: Vec<MidiClockSessionConfig>,
}

/// Serializable form of a `MidiClockConfig` for sessions. Mirrors
/// [`neume_rt::MidiClockConfig`] but lives here so the session module
/// owns its serialization story.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MidiClockSessionConfig {
    /// `"master"` or `"slave"`.
    pub role: String,
    /// Port substring.
    pub port: String,
    /// Send transport messages (master only).
    pub send_transport: bool,
    /// PLL bandwidth (slave only).
    pub pll_bandwidth: f32,
    /// Latency offset in milliseconds.
    pub offset_ms: f32,
}

impl MidiClockSessionConfig {
    /// Build from the runtime config form.
    #[must_use]
    pub fn from_runtime(cfg: &neume_rt::MidiClockConfig) -> Self {
        Self {
            role: match cfg.role {
                neume_rt::ClockRole::Master => "master".into(),
                neume_rt::ClockRole::Slave => "slave".into(),
            },
            port: cfg.port.clone(),
            send_transport: cfg.send_transport,
            pll_bandwidth: cfg.pll_bandwidth,
            offset_ms: cfg.offset_ms,
        }
    }

    /// Convert back into the runtime config form.
    #[must_use]
    pub fn to_runtime(&self) -> neume_rt::MidiClockConfig {
        neume_rt::MidiClockConfig {
            role: if self.role == "slave" {
                neume_rt::ClockRole::Slave
            } else {
                neume_rt::ClockRole::Master
            },
            port: self.port.clone(),
            send_transport: self.send_transport,
            pll_bandwidth: self.pll_bandwidth,
            offset_ms: self.offset_ms,
        }
    }
}

fn default_scene_loop() -> bool {
    true
}

impl Session {
    /// Empty session with the given name.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            tracks: Vec::new(),
            scenes: Vec::new(),
            arrangement: Vec::new(),
            scenes_loop: true,
            cues: std::collections::BTreeMap::new(),
            cue_triggers: std::collections::BTreeMap::new(),
            modulations: std::collections::BTreeMap::new(),
            kernels: Vec::new(),
            launch_quantize: LaunchQuantize::Bar,
            default_loop_ticks: BAR,
            midi_clocks: Vec::new(),
        }
    }

    /// Number of tracks.
    #[must_use]
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// Number of scenes (i.e. clip-slot columns).
    #[must_use]
    pub fn scene_count(&self) -> usize {
        self.scenes.len()
    }

    /// Add a track and return its index. Every existing scene gets
    /// a new empty clip slot for the track.
    pub fn add_track(&mut self, track: Track) -> usize {
        let mut t = track;
        // Pad clip_slots up to scene_count.
        t.clip_slots.resize(self.scenes.len(), None);
        let idx = self.tracks.len();
        self.tracks.push(t);
        idx
    }

    /// Add a scene and return its index. Every existing track gets
    /// a new empty clip slot in the new scene's column.
    pub fn add_scene(&mut self, name: &str) -> usize {
        let idx = self.scenes.len();
        self.scenes.push(Scene {
            name: name.to_owned(),
        });
        for t in &mut self.tracks {
            t.clip_slots.push(None);
        }
        idx
    }

    /// Place a clip in `tracks[track].clip_slots[scene]`.
    pub fn set_clip(&mut self, track: usize, scene: usize, clip: Clip) {
        if let Some(t) = self.tracks.get_mut(track) {
            if scene < t.clip_slots.len() {
                t.clip_slots[scene] = Some(clip);
            }
        }
    }

    /// Read a clip slot.
    #[must_use]
    pub fn clip(&self, track: usize, scene: usize) -> Option<&Clip> {
        self.tracks
            .get(track)
            .and_then(|t| t.clip_slots.get(scene))
            .and_then(Option::as_ref)
    }

    /// Convenience: count non-empty clip slots.
    #[must_use]
    pub fn clip_count(&self) -> usize {
        self.tracks
            .iter()
            .flat_map(|t| t.clip_slots.iter())
            .filter(|c| c.is_some())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_session() {
        let s = Session::new("piece");
        assert_eq!(s.track_count(), 0);
        assert_eq!(s.scene_count(), 0);
        assert_eq!(s.launch_quantize, LaunchQuantize::Bar);
    }

    #[test]
    fn add_track_pads_slots_for_existing_scenes() {
        let mut s = Session::new("p");
        s.add_scene("A");
        s.add_scene("B");
        let idx = s.add_track(Track::midi("kick", 0));
        assert_eq!(s.tracks[idx].clip_slots.len(), 2);
    }

    #[test]
    fn add_scene_pads_slots_for_existing_tracks() {
        let mut s = Session::new("p");
        // Track constructor slot count is informational; session
        // sizes slots to scene_count when the track is added.
        s.add_track(Track::midi("kick", 0));
        s.add_scene("A");
        assert_eq!(s.tracks[0].clip_slots.len(), 1);
        s.add_scene("B");
        assert_eq!(s.tracks[0].clip_slots.len(), 2);
    }

    #[test]
    fn quantize_to_bar() {
        // PPQ 480 => bar = 1920 ticks.
        assert_eq!(LaunchQuantize::Bar.next_boundary(0, 480), 0);
        assert_eq!(LaunchQuantize::Bar.next_boundary(100, 480), 1920);
        assert_eq!(LaunchQuantize::Bar.next_boundary(1920, 480), 1920);
        assert_eq!(LaunchQuantize::Bar.next_boundary(1921, 480), 3840);
    }

    #[test]
    fn quantize_none_passes_through() {
        assert_eq!(LaunchQuantize::None.next_boundary(123, 480), 123);
    }

    #[test]
    fn quantize_beat_and_sixteenth() {
        assert_eq!(LaunchQuantize::Beat.next_boundary(100, 480), 480);
        assert_eq!(LaunchQuantize::Sixteenth.next_boundary(10, 480), 120);
    }

    #[test]
    fn set_clip_then_clear_round_trip() {
        let mut s = Session::new("p");
        s.add_track(Track::midi("kick", 0));
        let scene = s.add_scene("A");
        let clip = Clip::Midi {
            name: "k".into(),
            pattern: neume_core::Pattern::from_events(
                [neume_core::Event::new(0, 240, 60, 100, 0).unwrap()],
                "k",
            ),
            loop_ticks: Some(1920),
        };
        s.set_clip(0, scene, clip);
        assert!(s.clip(0, scene).is_some());
        s.tracks[0].clear_clip(scene);
        assert!(s.clip(0, scene).is_none());
    }

    #[test]
    fn add_track_returns_incrementing_index() {
        let mut s = Session::new("p");
        let i0 = s.add_track(Track::midi("a", 0));
        let i1 = s.add_track(Track::midi("b", 0));
        let i2 = s.add_track(Track::midi("c", 0));
        assert_eq!((i0, i1, i2), (0, 1, 2));
    }

    #[test]
    fn add_scene_returns_incrementing_index() {
        let mut s = Session::new("p");
        let s0 = s.add_scene("A");
        let s1 = s.add_scene("B");
        let s2 = s.add_scene("C");
        assert_eq!((s0, s1, s2), (0, 1, 2));
    }

    #[test]
    fn scene_count_and_track_count_accessors() {
        let mut s = Session::new("p");
        assert_eq!(s.track_count(), 0);
        assert_eq!(s.scene_count(), 0);
        s.add_scene("A");
        s.add_scene("B");
        s.add_track(Track::midi("kick", 0));
        assert_eq!(s.track_count(), 1);
        assert_eq!(s.scene_count(), 2);
    }

    #[test]
    fn clip_accessor_some_and_none() {
        let mut s = Session::new("p");
        s.add_scene("A");
        s.add_track(Track::midi("kick", 0));
        assert!(s.clip(0, 0).is_none());
        let clip = Clip::Midi {
            name: "k".into(),
            pattern: neume_core::Pattern::from_events(
                [neume_core::Event::new(0, 240, 60, 100, 0).unwrap()],
                "k",
            ),
            loop_ticks: Some(1920),
        };
        s.set_clip(0, 0, clip);
        assert!(s.clip(0, 0).is_some());
        // Out-of-bounds returns None.
        assert!(s.clip(99, 0).is_none());
        assert!(s.clip(0, 99).is_none());
    }
}
