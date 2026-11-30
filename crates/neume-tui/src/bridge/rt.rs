//! Wrap [`neume_rt::Engine`] / [`neume_engine::Transport`] so the UI side
//! can construct a runtime without leaking the underlying mutability.
//!
//! The TUI talks to the engine exclusively through the
//! [`crate::bridge::live`] command channel; this module owns the
//! engine handle and provides a `pump_block` helper used by the
//! offline / null-sink driver during tests and `:play`-without-audio.

use std::sync::Arc;

use neume_engine::Transport;
use neume_rt::Engine;

/// Build a transport at the default tempo / meter / PPQ.
#[must_use]
pub fn default_transport() -> Transport {
    Transport::new()
}

/// Build a transport with the requested tempo applied.
#[must_use]
pub fn transport_at(bpm: f64) -> Transport {
    let t = Transport::new();
    t.set_bpm(bpm);
    t
}

/// Construct an engine wrapped in an `Arc` so it can be shared with
/// the audio thread.
#[must_use]
pub fn make_engine(transport: Transport) -> Arc<Engine> {
    Arc::new(Engine::new(transport))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_pumps_empty_block() {
        let t = default_transport();
        t.play();
        let engine = make_engine(t);
        let batch = engine.pump_block(128);
        assert!(batch.is_empty());
    }
}
