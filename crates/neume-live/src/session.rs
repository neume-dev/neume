//! Session model: tracks + scenes + clip-slot matrix.

use neume_core::ticks::{BAR, Meter, Ticks};
use neume_core::{CycleForm, MidiEvent, Pattern, PitchBendEvent};
use serde::{Deserialize, Serialize};

use crate::anytime_runtime::{AnytimeRuntimeError, AnytimeVoice};
use crate::clip::Clip;
use crate::kernel_runtime::RuntimeKernel;
use crate::track::{SendMode, Track};

/// One `input <name> : midi '<port>' [channel N]` declaration lifted
/// into the session. The runtime opens the port at start and feeds the
/// resulting [`InputRoute`]s with channel-voice events from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InputSource {
    /// Local input name (matches `route <name> ...`).
    pub name: String,
    /// MIDI port substring; the runtime opens every port whose name
    /// contains this substring (case-insensitive).
    pub port: String,
    /// Optional source-level channel filter (`1..=16`). When set,
    /// channel-voice messages on other channels are dropped at the
    /// input boundary.
    pub channel: Option<u8>,
    /// Device-profile key for sources declared with `device`. `None`
    /// identifies an ad-hoc `input` declaration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// One named `device` declaration retained until runtime startup,
/// when its profile resolves to concrete MIDI port and channel data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceBinding {
    /// Local name used by routes and `device` bus targets.
    pub name: String,
    /// Slash-separated key in the device registry.
    pub profile: String,
    /// Optional explicit MIDI port override from the declaration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    /// Optional explicit source-level channel override (`1..=16`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<u8>,
}

/// One `route <source> [filter] -> <target>` declaration lifted into
/// the session. The runtime evaluates routes once per audio block
/// against the inbound input events.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InputRoute {
    /// Source name (matches an `InputSource::name`).
    pub source: String,
    /// Filter shape carried over from the AST.
    pub filter: neume_dsl::ast::RouteFilter,
    /// Destination shape carried over from the AST.
    pub target: neume_dsl::ast::RouteTarget,
}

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
    /// Number of ticks per grid step under the project PPQ and the
    /// session `meter`. `Bar` is a full session bar
    /// (`ppq * 4 * beats_per_bar / beat_unit`), `HalfBar` half of it,
    /// `Beat` one beat unit (`ppq * 4 / beat_unit`), and `Sixteenth` a
    /// quarter of a beat. At the default 4/4 meter these reduce to the
    /// familiar `ppq * 4`, `ppq * 2`, `ppq`, and `ppq / 4`.
    #[must_use]
    pub fn step_ticks(self, ppq: u32, meter: Meter) -> Ticks {
        let beat = Ticks::from(ppq) * 4 / Ticks::from(meter.beat_unit);
        let bar = beat * Ticks::from(meter.beats_per_bar);
        match self {
            LaunchQuantize::None => 1,
            LaunchQuantize::Bar => bar,
            LaunchQuantize::HalfBar => bar / 2,
            LaunchQuantize::Beat => beat,
            LaunchQuantize::Sixteenth => beat / 4,
        }
    }

    /// Smallest `target_tick` not less than `now` that lies on the
    /// grid under `meter`. With `None`, returns `now` unchanged.
    #[must_use]
    pub fn next_boundary(self, now: Ticks, ppq: u32, meter: Meter) -> Ticks {
        let step = self.step_ticks(ppq, meter).max(1);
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
    /// by the launcher when known; unknown strategies pass through
    /// verbatim for downstream interpretation.
    #[serde(default)]
    pub strategy: String,
    /// `section ... scene <id>` value. Empty when omitted. Carries
    /// the compatibility scene tag from the source so downstream tooling
    /// can match against it.
    #[serde(default)]
    pub scene_tag: String,
    /// `section ... intensity <expr>` evaluated at schedule time.
    /// The launcher multiplies fired events' velocities by this
    /// value (clamped to `[0.0, 2.0]`) so a `intensity 0.6` section
    /// plays softer. `None` leaves the velocities untouched.
    #[serde(default)]
    pub intensity: Option<f64>,
    /// Per-section click override. `Some(true)` forces the click on
    /// for this section, `Some(false)` forces it off, `None` follows
    /// the global default set by `@click`.
    #[serde(default)]
    pub click: Option<bool>,
}

/// One track / submix group: a VCA (default) or submix bus aggregating
/// any number of member tracks or sub-groups.
///
/// - **VCA semantics** (default, `submix == false`): the group's
///   fader / pan multiply through every member's signal on its way
///   to the master bus. Mute / solo propagate to every member.
///   The group does not occupy a routable bus.
/// - **Submix semantics** (`submix == true`): the group's members'
///   post-fader signals are summed into a private group bus; the
///   group's fader / pan apply to that sum, and the result both
///   replaces the members' direct-to-master contribution AND becomes
///   a routable source for [`SendRoute`] entries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    /// Group identifier (unique within the session).
    pub name: String,
    /// Member names: either a track's `name` or another group's `name`.
    pub members: Vec<String>,
    /// `true` for submix semantics; `false` for pure VCA.
    pub submix: bool,
    /// Group fader in dB. Multiplied through every member (VCA) or
    /// applied to the summed bus (submix).
    pub volume_db: f32,
    /// Group pan in `[-1, 1]`. Multiplied through every member (VCA)
    /// or applied to the summed bus (submix).
    pub pan: f32,
    /// Group mute. Mutes every member transitively.
    pub mute: bool,
    /// Group solo. Solos every member transitively.
    pub solo: bool,
    /// Submix-only: sends from the group bus to return tracks. The
    /// names in each `SendRoute` are resolved to track indices when
    /// the mix-down engine rebuilds.
    #[serde(default)]
    pub sends: Vec<SendRoute>,
}

/// One submix-group → return-bus route. Mirrors a per-track
/// [`SendSlot`] but the source is a submix group rather than a track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SendRoute {
    /// Name of the target return track (a `TrackKind::Send`).
    pub return_name: String,
    /// Send level in dB.
    pub amount_db: f32,
    /// Tap point in the group's signal chain.
    pub mode: SendMode,
}

impl Group {
    /// Construct a VCA group with default fader / pan / mute / solo.
    #[must_use]
    pub fn vca(name: impl Into<String>, members: Vec<String>) -> Self {
        Self {
            name: name.into(),
            members,
            submix: false,
            volume_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            sends: Vec::new(),
        }
    }

    /// Construct a submix group with default fader / pan / mute / solo.
    #[must_use]
    pub fn submix(name: impl Into<String>, members: Vec<String>) -> Self {
        let mut g = Self::vca(name, members);
        g.submix = true;
        g
    }
}

/// Per-track resolved group state computed by
/// [`Session::resolve_group_state`]. Indexed by absolute track index.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackGroupState {
    /// Cumulative VCA gain in dB contributed by every ancestor VCA
    /// group of this track (already excludes submix groups, whose
    /// fader applies at the summed-bus stage instead).
    pub vca_gain_db: f32,
    /// Cumulative VCA pan from ancestor VCA groups (clamped to
    /// `[-1, 1]` after summation).
    pub vca_pan: f32,
    /// `true` if any ancestor group has `mute = true`.
    pub ancestor_mute: bool,
    /// `true` if any ancestor group has `solo = true`.
    pub ancestor_solo: bool,
    /// `Some(group_index)` if the track is a direct or transitive
    /// member of a submix group; the group's index in
    /// [`Session::groups`]. `None` if the track does not belong to
    /// any submix group (it then routes direct-to-master as usual).
    pub submix_owner: Option<usize>,
}

/// Group-resolution failures.
#[derive(Debug, thiserror::Error)]
pub enum GroupError {
    /// A group's member name does not match any track or group.
    #[error("group `{group}` references unknown member `{member}`")]
    UnknownMember {
        /// Group that named the missing member.
        group: String,
        /// Missing member name.
        member: String,
    },
    /// A cycle was detected in the group membership graph.
    #[error("circular group membership starting at `{start}`")]
    CircularGroup {
        /// First group in the detected cycle.
        start: String,
    },
}

/// The full session model. One `Session` corresponds to one Ableton
/// `.als` project (without the audio engine state).
#[derive(Clone, Debug, PartialEq, Serialize)]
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
    pub cues: std::collections::BTreeMap<String, neume_core::Pattern<MidiEvent>>,
    /// Solver edits attached to named cue handlers.
    ///
    /// Commands remain as comparable descriptors until a cue fires, at
    /// which point the launcher lowers them to `neume_solve::Edit`s and
    /// stamps the session's next launch boundary.
    #[serde(default, skip)]
    pub solver_cues: std::collections::BTreeMap<String, Vec<neume_dsl::schedule::SolverCueCommand>>,
    /// `cue 'name' = trigger_expr` declarations, pre-evaluated. The
    /// runtime watches these for events on every block; when an
    /// event fires, the matching `on cue 'name'` handler is
    /// auto-scheduled. Sessions without auto-fire can leave the map
    /// empty and use `LiveRuntime::fire_cue` for explicit
    /// triggering.
    #[serde(default)]
    pub cue_triggers: std::collections::BTreeMap<String, neume_core::Pattern<MidiEvent>>,
    /// `mod name = lfo ...` modulation plans. The live runtime
    /// samples each LFO once per audio block and emits CC events at
    /// the configured channel/CC.
    #[serde(default)]
    pub modulations: std::collections::BTreeMap<String, neume_dsl::ModulationPlan>,
    /// Tuning-aware ornament bend streams keyed by voice/track name.
    ///
    /// The launcher submits the matching stream beside each MIDI clip so
    /// built-in synths, plugins, and external MIDI share the ordinary
    /// scheduler pitch-bend path.
    #[serde(default)]
    pub ornament_bends: std::collections::BTreeMap<String, Pattern<PitchBendEvent>>,
    /// Audible anytime solvers keyed by source voice.
    ///
    /// Each entry owns both the background solver handle and its
    /// coalgebraic runtime cursor. Like improv kernels these are derived
    /// from source and intentionally omitted from serialized projects.
    #[serde(default, skip)]
    pub anytime_solvers: Vec<AnytimeVoice>,
    /// Live improv kernels, one per `improv kernel ...` declaration
    /// in the source program. The audio thread steps each kernel
    /// once per block and merges the emitted events into the
    /// dispatched batch. Not serialized: kernels are derived from
    /// the parsed program at session-load time.
    #[serde(default, skip)]
    pub kernels: Vec<RuntimeKernel>,
    /// VCA and submix groups, in declaration order.
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Tempo automation map collected from `@bpm`, `@tempo`, and
    /// `tempo at bar ...` statements in the source program. The live
    /// runtime seeds the transport with this map at start; a live
    /// `:bpm N` command collapses it to a constant.
    #[serde(default)]
    pub tempo_map: SessionTempoMap,
    /// Global launch quantization.
    pub launch_quantize: LaunchQuantize,
    /// Session time signature from the program's `@meter`. Every
    /// bar-to-tick conversion in the launch grid and arrangement
    /// scheduler routes through [`Session::bar_ticks`] so a non-4/4
    /// piece quantizes launches and fires sections on its real bar
    /// grid. Defaults to 4/4 when the program declares no `@meter`.
    #[serde(default)]
    pub meter: Meter,
    /// Pointed, grouped cycle from the active meter or rhythm recipe.
    #[serde(default = "default_cycle", skip_serializing_if = "is_default_cycle")]
    pub cycle: CycleForm,
    /// PPQ at which the cycle's tick values were materialised.
    #[serde(default = "default_ppq_field", skip_serializing_if = "is_default_ppq")]
    pub cycle_ppq: u32,
    /// Global built-in-synth tuning table name from `@tuning`.
    #[serde(default)]
    pub tuning: Option<String>,
    /// Default loop length (ticks) used when creating new MIDI clips.
    pub default_loop_ticks: Ticks,
    /// Global click-track default from `@click on / off`. The
    /// effective per-block enabled state combines this with the
    /// active `ArrangementSection::click` override.
    #[serde(default)]
    pub click_default_enabled: bool,
    /// Count-in length in bars, from `@count-in N bars`. Zero when
    /// unset. The live runtime arms the transport's count-in on
    /// [`LiveRuntime::play`].
    #[serde(default)]
    pub count_in_bars: u32,
    /// `input ...` and `device ...` declarations that produce
    /// external MIDI input sources. The live runtime opens these at
    /// session start. A single source can represent either an ad-hoc
    /// port (`input <name> : midi '<port>'`) or a port + channel pair
    /// resolved from a device profile (`device <name> = ...`).
    #[serde(default)]
    pub inputs: Vec<InputSource>,
    /// Named device instances awaiting profile resolution at runtime
    /// startup. The registry itself stays runtime-owned and is not
    /// serialized into project/session data.
    #[serde(default)]
    pub devices: Vec<DeviceBinding>,
    /// `route ...` declarations: how to dispatch events from each
    /// input to bus / parameter / command / launch destinations.
    #[serde(default)]
    pub routes: Vec<InputRoute>,
    /// `@midi-clock` declarations collapsed from the program. At most
    /// one Master and one Slave can be active at a time; later
    /// declarations of the same role replace earlier ones in
    /// `LiveRuntime::start`. Empty when the program is MIDI-clock-
    /// agnostic.
    #[serde(default)]
    pub midi_clocks: Vec<MidiClockSessionConfig>,
}

#[derive(Deserialize)]
struct SessionWire {
    name: String,
    tracks: Vec<Track>,
    scenes: Vec<Scene>,
    #[serde(default)]
    arrangement: Vec<ArrangementSection>,
    #[serde(default = "default_scene_loop")]
    scenes_loop: bool,
    #[serde(default)]
    cues: std::collections::BTreeMap<String, neume_core::Pattern<MidiEvent>>,
    #[serde(default)]
    cue_triggers: std::collections::BTreeMap<String, neume_core::Pattern<MidiEvent>>,
    #[serde(default)]
    modulations: std::collections::BTreeMap<String, neume_dsl::ModulationPlan>,
    #[serde(default)]
    ornament_bends: std::collections::BTreeMap<String, Pattern<PitchBendEvent>>,
    #[serde(default)]
    groups: Vec<Group>,
    #[serde(default)]
    tempo_map: SessionTempoMap,
    launch_quantize: LaunchQuantize,
    #[serde(default)]
    meter: Meter,
    #[serde(default)]
    cycle: Option<CycleForm>,
    #[serde(default)]
    cycle_ppq: Option<u32>,
    #[serde(default)]
    tuning: Option<String>,
    default_loop_ticks: Ticks,
    #[serde(default)]
    click_default_enabled: bool,
    #[serde(default)]
    count_in_bars: u32,
    #[serde(default)]
    inputs: Vec<InputSource>,
    #[serde(default)]
    devices: Vec<DeviceBinding>,
    #[serde(default)]
    routes: Vec<InputRoute>,
    #[serde(default)]
    midi_clocks: Vec<MidiClockSessionConfig>,
}

impl<'de> Deserialize<'de> for Session {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = SessionWire::deserialize(deserializer)?;
        let cycle_ppq = wire.cycle_ppq.unwrap_or_else(default_ppq_field).max(1);
        let cycle = match wire.cycle {
            Some(cycle) => cycle,
            None => wire
                .meter
                .try_to_cycle_at_ppq(cycle_ppq)
                .map_err(serde::de::Error::custom)?,
        };
        Ok(Self {
            name: wire.name,
            tracks: wire.tracks,
            scenes: wire.scenes,
            arrangement: wire.arrangement,
            scenes_loop: wire.scenes_loop,
            cues: wire.cues,
            solver_cues: std::collections::BTreeMap::new(),
            cue_triggers: wire.cue_triggers,
            modulations: wire.modulations,
            ornament_bends: wire.ornament_bends,
            anytime_solvers: Vec::new(),
            kernels: Vec::new(),
            groups: wire.groups,
            tempo_map: wire.tempo_map,
            launch_quantize: wire.launch_quantize,
            meter: wire.meter,
            cycle,
            cycle_ppq,
            tuning: wire.tuning,
            default_loop_ticks: wire.default_loop_ticks,
            click_default_enabled: wire.click_default_enabled,
            count_in_bars: wire.count_in_bars,
            inputs: wire.inputs,
            devices: wire.devices,
            routes: wire.routes,
            midi_clocks: wire.midi_clocks,
        })
    }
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

fn default_cycle() -> CycleForm {
    cycle_for_meter(Meter::standard(), default_ppq_field())
}

fn cycle_for_meter(meter: Meter, ppq: u32) -> CycleForm {
    meter.try_to_cycle_at_ppq(ppq.max(1)).unwrap_or_else(|_| {
        Meter::standard()
            .try_to_cycle_at_ppq(ppq.max(1))
            .expect("the standard meter is a valid bounded session cycle")
    })
}

fn is_default_cycle(cycle: &CycleForm) -> bool {
    *cycle == default_cycle()
}

fn is_default_ppq(ppq: &u32) -> bool {
    *ppq == default_ppq_field()
}

/// Serializable form of a [`neume_rt::TempoMap`] carried on a Session.
///
/// We avoid a direct dependency on `neume_rt` here by mirroring the
/// shape; the live runtime translates this into a real `TempoMap` when
/// it seeds the transport.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionTempoMap {
    /// Pulses-per-quarter the map was built against.
    #[serde(default = "default_ppq_field")]
    pub ppq: u32,
    /// Tempo points in source order; each can carry an optional ramp.
    #[serde(default)]
    pub points: Vec<SessionTempoPoint>,
}

fn default_ppq_field() -> u32 {
    480
}

/// One control point on a [`SessionTempoMap`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionTempoPoint {
    /// Tick at which this BPM applies.
    pub tick: Ticks,
    /// BPM value at `tick`.
    pub bpm: f64,
    /// Outgoing ramp, when this point opens a tempo automation segment.
    #[serde(default)]
    pub ramp: Option<SessionTempoRamp>,
}

/// Outgoing ramp from a [`SessionTempoPoint`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionTempoRamp {
    /// Tick at which the ramp completes.
    pub target_tick: Ticks,
    /// BPM at `target_tick`.
    pub target_bpm: f64,
    /// Curve identifier (`hold`, `linear`, `ease-in`, `ease-out`, `ease-in-out`).
    pub curve: String,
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
            solver_cues: std::collections::BTreeMap::new(),
            cue_triggers: std::collections::BTreeMap::new(),
            modulations: std::collections::BTreeMap::new(),
            ornament_bends: std::collections::BTreeMap::new(),
            anytime_solvers: Vec::new(),
            kernels: Vec::new(),
            groups: Vec::new(),
            tempo_map: SessionTempoMap::default(),
            launch_quantize: LaunchQuantize::Bar,
            meter: Meter::standard(),
            cycle: default_cycle(),
            cycle_ppq: default_ppq_field(),
            tuning: None,
            default_loop_ticks: BAR,
            click_default_enabled: false,
            count_in_bars: 0,
            inputs: Vec::new(),
            devices: Vec::new(),
            routes: Vec::new(),
            midi_clocks: Vec::new(),
        }
    }

    /// Ticks in one bar under the session [`meter`](Self::meter),
    /// scaled to `ppq`. Computes `ppq * beats_per_bar * 4 / beat_unit`,
    /// which equals [`neume_core::ticks::BAR`] at the default 4/4 meter
    /// and PPQ 480. Every arrangement section start / end and every
    /// bar-based transport seek converts bars to ticks through this so
    /// a `@meter 3/4` or `@meter 7/8` session lands on real meter bars.
    #[must_use]
    pub fn bar_ticks(&self, ppq: u32) -> Ticks {
        let scaled = i128::from(self.cycle.cycle_ticks()) * i128::from(ppq)
            / i128::from(self.cycle_ppq.max(1));
        scaled.clamp(1, i128::from(Ticks::MAX)) as Ticks
    }

    /// Replace the session meter and its uniform cycle together.
    pub fn set_meter(&mut self, meter: Meter, ppq: u32) {
        self.meter = Meter::new(meter.beats_per_bar.max(1), meter.beat_unit.max(1));
        self.cycle = cycle_for_meter(self.meter, ppq);
        self.cycle_ppq = ppq.max(1);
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

    /// Register or replace an audible anytime solver for one voice.
    pub fn register_anytime_solver(&mut self, voice: AnytimeVoice) -> Option<AnytimeVoice> {
        crate::anytime_runtime::register(&mut self.anytime_solvers, voice)
    }

    /// Read a registered solver by source voice name.
    #[must_use]
    pub fn anytime_solver(&self, voice: &str) -> Option<&AnytimeVoice> {
        self.anytime_solvers
            .iter()
            .find(|candidate| candidate.voice() == voice)
    }

    /// Schedule a hard-constraint/objective edit at an absolute tick.
    pub fn edit_anytime_solver_at(
        &self,
        voice: &str,
        fire_at: Ticks,
        edit: neume_solve::Edit,
    ) -> Result<(), AnytimeRuntimeError> {
        crate::anytime_runtime::edit_at(&self.anytime_solvers, voice, fire_at, edit)
    }

    /// Advance every registered solver through `until`.
    ///
    /// Returns the number of realized note events submitted to the
    /// engine. Note-on and note-off events are each submitted separately
    /// by `StreamSource`.
    pub fn advance_anytime_solvers(&mut self, engine: &neume_rt::Engine, until: Ticks) -> usize {
        self.anytime_solvers
            .iter_mut()
            .map(|voice| voice.advance(engine, until))
            .sum()
    }

    /// Seek all live solver cursors without crossing an immutable prefix.
    pub fn seek_anytime_solvers(&mut self, to: Ticks) -> Result<(), AnytimeRuntimeError> {
        self.validate_anytime_seek(to)?;
        for voice in &mut self.anytime_solvers {
            // Validation above makes this mutation all-or-nothing across
            // the collection.
            voice
                .seek(to)
                .expect("all anytime seeks were validated before mutation");
        }
        Ok(())
    }

    /// Validate a solver seek without moving any stream cursor.
    pub fn validate_anytime_seek(&self, to: Ticks) -> Result<(), AnytimeRuntimeError> {
        for voice in &self.anytime_solvers {
            let frozen_up_to = voice.handle().frozen_up_to();
            if to < frozen_up_to {
                return Err(AnytimeRuntimeError::BackwardSeek {
                    voice: voice.voice().to_owned(),
                    requested: to,
                    frozen_up_to,
                });
            }
        }
        Ok(())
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

    /// Append a group, returning its index in [`Self::groups`].
    pub fn add_group(&mut self, group: Group) -> usize {
        let idx = self.groups.len();
        self.groups.push(group);
        idx
    }

    /// Remove the group at `index`. Higher-indexed groups shift down.
    /// No-op when `index` is out of range.
    pub fn remove_group(&mut self, index: usize) {
        if index < self.groups.len() {
            self.groups.remove(index);
        }
    }

    /// Find a group by name.
    #[must_use]
    pub fn group_index_by_name(&self, name: &str) -> Option<usize> {
        self.groups.iter().position(|g| g.name == name)
    }

    /// Resolve every group's transitive track membership and any
    /// per-track VCA / submix state. Returns one entry per track, in
    /// session-track order. Fails with `GroupError::CircularGroup` on
    /// a cycle and `GroupError::UnknownMember` on a dangling name.
    ///
    /// The audio thread calls this on every [`crate::runtime::Command::AddGroup`]
    /// / [`crate::runtime::Command::RemoveGroup`] (and on session load).
    pub fn resolve_group_state(&self) -> Result<Vec<TrackGroupState>, GroupError> {
        let mut state: Vec<TrackGroupState> = (0..self.tracks.len())
            .map(|_| TrackGroupState {
                vca_gain_db: 0.0,
                vca_pan: 0.0,
                ancestor_mute: false,
                ancestor_solo: false,
                submix_owner: None,
            })
            .collect();
        // Walk every group; for each, recursively enumerate the
        // tracks it transitively contains, accumulating VCA fader /
        // pan / mute / solo as we go. Detect cycles with a visited
        // set per traversal.
        for (gi, g) in self.groups.iter().enumerate() {
            let mut stack: Vec<String> = Vec::new();
            self.collect_group_tracks(gi, g, 0.0, 0.0, false, false, &mut state, &mut stack)?;
        }
        Ok(state)
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_group_tracks(
        &self,
        group_index: usize,
        group: &Group,
        ancestor_gain_db: f32,
        ancestor_pan: f32,
        ancestor_mute: bool,
        ancestor_solo: bool,
        state: &mut [TrackGroupState],
        path: &mut Vec<String>,
    ) -> Result<(), GroupError> {
        if path.iter().any(|n| n == &group.name) {
            return Err(GroupError::CircularGroup {
                start: group.name.clone(),
            });
        }
        path.push(group.name.clone());
        // For VCA groups, accumulate gain/pan into the descent.
        // For submix groups, the group's fader / pan apply once at
        // the summed-bus stage, not to each member individually --
        // so we do NOT add them to the ancestor accumulation here.
        let (next_gain, next_pan) = if group.submix {
            (ancestor_gain_db, ancestor_pan)
        } else {
            (
                ancestor_gain_db + group.volume_db,
                (ancestor_pan + group.pan).clamp(-1.0, 1.0),
            )
        };
        let next_mute = ancestor_mute || group.mute;
        let next_solo = ancestor_solo || group.solo;
        for member in &group.members {
            if let Some(track_idx) = self.tracks.iter().position(|t| &t.name == member) {
                if let Some(st) = state.get_mut(track_idx) {
                    // For VCA chains, take the maximum (most restrictive)
                    // gain reduction? No: VCA gains *multiply*. We
                    // accumulate additively in dB (== multiplicatively
                    // in linear). Since a track may be reached via
                    // multiple group paths in pathological setups, we
                    // sum the contributions (Ableton's behavior is
                    // single-ownership: a track belongs to one group
                    // at most). We pick "last writer wins" to model
                    // single ownership while still being deterministic.
                    st.vca_gain_db = next_gain;
                    st.vca_pan = next_pan;
                    st.ancestor_mute = st.ancestor_mute || next_mute;
                    st.ancestor_solo = st.ancestor_solo || next_solo;
                    if group.submix {
                        st.submix_owner = Some(group_index);
                    }
                }
            } else if let Some(child_index) = self.group_index_by_name(member) {
                let child = &self.groups[child_index];
                self.collect_group_tracks(
                    child_index,
                    child,
                    next_gain,
                    next_pan,
                    next_mute,
                    next_solo,
                    state,
                    path,
                )?;
            } else {
                return Err(GroupError::UnknownMember {
                    group: group.name.clone(),
                    member: member.clone(),
                });
            }
        }
        path.pop();
        Ok(())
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
        // PPQ 480, 4/4 => bar = 1920 ticks.
        let m = Meter::standard();
        assert_eq!(LaunchQuantize::Bar.next_boundary(0, 480, m), 0);
        assert_eq!(LaunchQuantize::Bar.next_boundary(100, 480, m), 1920);
        assert_eq!(LaunchQuantize::Bar.next_boundary(1920, 480, m), 1920);
        assert_eq!(LaunchQuantize::Bar.next_boundary(1921, 480, m), 3840);
    }

    #[test]
    fn quantize_none_passes_through() {
        assert_eq!(
            LaunchQuantize::None.next_boundary(123, 480, Meter::standard()),
            123
        );
    }

    #[test]
    fn quantize_beat_and_sixteenth() {
        let m = Meter::standard();
        assert_eq!(LaunchQuantize::Beat.next_boundary(100, 480, m), 480);
        assert_eq!(LaunchQuantize::Sixteenth.next_boundary(10, 480, m), 120);
    }

    #[test]
    fn bar_quantize_honors_three_four() {
        // Under 3/4 a bar is three quarter-beats: 3 * 480 = 1440 ticks
        // at PPQ 480. Launch-bar quantization snaps to multiples of
        // that, not the 4/4 1920.
        let m = Meter::new(3, 4);
        assert_eq!(LaunchQuantize::Bar.step_ticks(480, m), 1440);
        assert_eq!(LaunchQuantize::Bar.next_boundary(0, 480, m), 0);
        assert_eq!(LaunchQuantize::Bar.next_boundary(100, 480, m), 1440);
        assert_eq!(LaunchQuantize::Bar.next_boundary(1440, 480, m), 1440);
        assert_eq!(LaunchQuantize::Bar.next_boundary(1441, 480, m), 2880);
        // The beat unit is unchanged (still a quarter) so beat / half /
        // sixteenth grids stay put; only the bar count differs.
        assert_eq!(LaunchQuantize::Beat.step_ticks(480, m), 480);
        assert_eq!(LaunchQuantize::HalfBar.step_ticks(480, m), 720);
    }

    #[test]
    fn bar_ticks_reads_session_meter() {
        let mut s = Session::new("p");
        assert_eq!(s.bar_ticks(480), BAR);
        s.set_meter(Meter::new(3, 4), 480);
        assert_eq!(s.bar_ticks(480), 1440);
        s.set_meter(Meter::new(7, 8), 480);
        assert_eq!(s.bar_ticks(480), 7 * (BAR / 8));
    }

    #[test]
    fn legacy_json_derives_missing_cycle_from_stored_meter() {
        let mut original = Session::new("legacy");
        original.set_meter(Meter::new(7, 8), 480);
        let mut value = serde_json::to_value(&original).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("cycle");
        object.remove("cycle_ppq");
        let restored: Session = serde_json::from_value(value).unwrap();
        assert_eq!(restored.meter, Meter::new(7, 8));
        assert_eq!(restored.cycle.groups(), &[1, 1, 1, 1, 1, 1, 1]);
        assert_eq!(restored.bar_ticks(480), 7 * (BAR / 8));
    }

    #[test]
    fn legacy_json_rejects_huge_meter_before_cycle_allocation() {
        let original = Session::new("malicious");
        let mut value = serde_json::to_value(&original).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("cycle");
        object.remove("cycle_ppq");
        object.insert(
            "meter".into(),
            serde_json::json!({
                "beats_per_bar": u32::MAX,
                "beat_unit": 1
            }),
        );

        let error = serde_json::from_value::<Session>(value).unwrap_err();
        assert!(error.to_string().contains("maximum supported"));
    }

    #[test]
    fn set_clip_then_clear_round_trip() {
        let mut s = Session::new("p");
        s.add_track(Track::midi("kick", 0));
        let scene = s.add_scene("A");
        let clip = Clip::Midi {
            name: "k".into(),
            pattern: neume_core::Pattern::from_events(
                [neume_core::MidiEvent::new(0, 240, 60, 100, 0).unwrap()],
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
                [neume_core::MidiEvent::new(0, 240, 60, 100, 0).unwrap()],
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
