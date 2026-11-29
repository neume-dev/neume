//! Portable musical timing and audio primitives shared by Neume runtimes.
//!
//! The transport and tempo map convert between musical ticks and audio frames.
//! The scheduler places timestamped events inside audio blocks, and the bounded
//! real-time scheduler keeps admission and dispatch suitable for audio threads.
//! Click synthesis and clip playback use the supplied output buffer, sample rate,
//! and transport positions. Native device discovery and I/O live at the host
//! edge.

pub mod click;
pub mod clip_player;
pub mod effect;
pub mod frame_timeline;
pub mod kernel;
pub mod mix_bus;
pub mod mix_topology;
pub mod render_batch;
pub mod scheduler;
pub mod signal_events;
pub mod synth;
pub mod tempo_map;
pub mod transport;

pub use click::{ClickParams, ClickSynth, ClickVoice, db_to_linear};
pub use kernel::AudioKernel;
pub use scheduler::{
    Destination, DispatchEntry, DispatchedEvent, EventProvenance, MaterializedNoteIds, SchedEvent,
    ScheduleEntry, Scheduler,
};
pub use signal_events::{signal_to_cc, signal_to_channel_pressure, signal_to_pitch_bend};
pub use tempo_map::{ActiveRamp, RampSegment, TempoMap, TempoPoint};
pub use transport::{
    BlockAdvance, DEFAULT_BPM, DEFAULT_PPQ, DEFAULT_SAMPLE_RATE, PreparedTempoMap, Transport,
    frames_to_ticks, ticks_to_frames,
};
