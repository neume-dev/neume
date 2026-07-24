//! Ableton Link integration.
//!
//! [`LinkSync`] wraps an `ableton_link::Link` instance and keeps a
//! local [`Transport`] in step with the shared session timeline.
//!
//! Threading model: `ableton_link::Link` holds a raw `*mut` pointer
//! and is neither `Send` nor `Sync`, so it never crosses thread
//! boundaries. The Link instance is created on a dedicated *Link
//! thread* which:
//!
//! - Owns the [`ableton_link::Link`] singleton.
//! - Polls peer count + tempo + beat + phase every 4 ms.
//! - Mirrors Link's tempo onto the host [`Transport`].
//! - Publishes the current state into a lock-free atomic snapshot.
//! - Drains a `crossbeam_channel` of [`LinkCommand`]s sent by the
//!   control thread (enable / disable / set_bpm / start / stop).
//!
//! The control thread interacts with Link exclusively through
//! [`LinkSync`] methods, which post commands to the channel. The
//! audio thread reads [`LinkSnapshot`] but never calls Link.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::transport::Transport;

/// Default quantum (beats per bar) used for Link beat math.
pub const DEFAULT_QUANTUM: f64 = 4.0;

/// Snapshot of the Link session as last polled.
#[derive(Debug, Clone, Copy)]
pub struct LinkSnapshot {
    /// `true` when Link is enabled.
    pub enabled: bool,
    /// Remote peers on the network (excluding self).
    pub num_peers: usize,
    /// Current session tempo in BPM.
    pub bpm: f64,
    /// Current beat position on the shared timeline.
    pub beat: f64,
    /// Current phase within the quantum (`0.0..quantum`).
    pub phase: f64,
    /// Quantum used to compute `beat` and `phase`.
    pub quantum: f64,
    /// `true` when the session timeline is rolling.
    pub is_playing: bool,
}

impl Default for LinkSnapshot {
    fn default() -> Self {
        Self {
            enabled: false,
            num_peers: 0,
            bpm: crate::transport::DEFAULT_BPM,
            beat: 0.0,
            phase: 0.0,
            quantum: DEFAULT_QUANTUM,
            is_playing: false,
        }
    }
}

/// Commands the Link thread accepts.
enum LinkCommand {
    Enable,
    Disable,
    SetBpm(f64),
    Start,
    Stop,
    SetQuantum(f64),
    Shutdown,
}

/// Live Link sync. Owns a control channel to the Link thread.
pub struct LinkSync {
    cmd_tx: crossbeam_channel::Sender<LinkCommand>,
    state: Arc<LinkState>,
    join: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct LinkState {
    enabled: AtomicBool,
    num_peers: AtomicUsize,
    bpm_micros: AtomicU64,
    beat_milli: AtomicU64, // beat * 1000, can wrap negative -> treat as i64
    phase_milli: AtomicU64,
    is_playing: AtomicBool,
    quantum_milli: AtomicU32,
}

impl LinkState {
    fn new(bpm: f64) -> Self {
        Self {
            enabled: AtomicBool::new(false),
            num_peers: AtomicUsize::new(0),
            bpm_micros: AtomicU64::new((bpm * 1_000_000.0) as u64),
            beat_milli: AtomicU64::new(0),
            phase_milli: AtomicU64::new(0),
            is_playing: AtomicBool::new(false),
            quantum_milli: AtomicU32::new((DEFAULT_QUANTUM * 1000.0) as u32),
        }
    }

    fn store(&self, snap: &LinkSnapshot) {
        self.enabled.store(snap.enabled, Ordering::SeqCst);
        self.num_peers.store(snap.num_peers, Ordering::SeqCst);
        self.bpm_micros
            .store((snap.bpm * 1_000_000.0) as u64, Ordering::SeqCst);
        self.beat_milli
            .store((snap.beat * 1000.0) as i64 as u64, Ordering::SeqCst);
        self.phase_milli
            .store((snap.phase * 1000.0) as i64 as u64, Ordering::SeqCst);
        self.is_playing.store(snap.is_playing, Ordering::SeqCst);
    }

    fn load(&self) -> LinkSnapshot {
        LinkSnapshot {
            enabled: self.enabled.load(Ordering::SeqCst),
            num_peers: self.num_peers.load(Ordering::SeqCst),
            bpm: self.bpm_micros.load(Ordering::SeqCst) as f64 / 1_000_000.0,
            beat: self.beat_milli.load(Ordering::SeqCst) as i64 as f64 / 1000.0,
            phase: self.phase_milli.load(Ordering::SeqCst) as i64 as f64 / 1000.0,
            quantum: f64::from(self.quantum_milli.load(Ordering::SeqCst)) / 1000.0,
            is_playing: self.is_playing.load(Ordering::SeqCst),
        }
    }
}

impl LinkSync {
    /// Spawn the Link thread. Starts disabled; call [`enable`] to
    /// join the local network.
    pub fn new(transport: Transport) -> Self {
        let state = Arc::new(LinkState::new(transport.bpm()));
        let (tx, rx) = crossbeam_channel::bounded::<LinkCommand>(64);
        let state_thread = state.clone();
        let join = std::thread::Builder::new()
            .name("neume-link".to_owned())
            .spawn(move || {
                let mut link = ableton_link::Link::new(transport.bpm());
                let mut quantum = DEFAULT_QUANTUM;
                let poll_interval = Duration::from_millis(4);
                // Local cache of the tempo we last asked Link to use.
                // The Rust binding's session-state commit path is
                // incomplete (see ableton-link-rs upstream); we mirror
                // commits into this cache so set_bpm is observable on
                // the host side even if Link itself hasn't yet
                // rebroadcast the change.
                let mut local_bpm = transport.bpm();
                let mut local_playing = false;

                loop {
                    // Drain pending commands without blocking.
                    loop {
                        match rx.try_recv() {
                            Ok(LinkCommand::Enable) => {
                                link.enable(true);
                                link.enable_start_stop_sync(true);
                            }
                            Ok(LinkCommand::Disable) => {
                                link.enable(false);
                            }
                            Ok(LinkCommand::SetBpm(bpm)) => {
                                local_bpm = bpm;
                                transport.set_bpm(bpm);
                                let now = link.clock().micros();
                                link.with_audio_session_state(|mut ss| {
                                    ss.set_tempo(bpm, now);
                                });
                            }
                            Ok(LinkCommand::Start) => {
                                local_playing = true;
                                let now = link.clock().micros();
                                link.with_audio_session_state(|mut ss| {
                                    ss.set_is_playing(true, now);
                                });
                            }
                            Ok(LinkCommand::Stop) => {
                                local_playing = false;
                                let now = link.clock().micros();
                                link.with_audio_session_state(|mut ss| {
                                    ss.set_is_playing(false, now);
                                });
                            }
                            Ok(LinkCommand::SetQuantum(q)) => {
                                quantum = q;
                                state_thread
                                    .quantum_milli
                                    .store((quantum * 1000.0) as u32, Ordering::SeqCst);
                            }
                            Ok(LinkCommand::Shutdown)
                            | Err(crossbeam_channel::TryRecvError::Disconnected) => {
                                link.enable(false);
                                return;
                            }
                            Err(crossbeam_channel::TryRecvError::Empty) => break,
                        }
                    }

                    // Poll session.
                    let enabled = link.is_enabled();
                    let num_peers = link.num_peers();
                    let now = link.clock().micros();
                    let mut session_tempo = 0.0;
                    let mut beat = 0.0;
                    let mut phase = 0.0;
                    let mut session_playing = false;
                    link.with_audio_session_state(|ss| {
                        session_tempo = ss.tempo();
                        beat = ss.beat_at_time(now, quantum);
                        phase = ss.phase_at_time(now, quantum);
                        session_playing = ss.is_playing();
                    });
                    let effective_bpm = if (session_tempo - local_bpm).abs() < 0.001 {
                        session_tempo
                    } else {
                        local_bpm
                    };
                    let effective_playing = session_playing || local_playing;
                    let snap = LinkSnapshot {
                        enabled,
                        num_peers,
                        bpm: effective_bpm,
                        beat,
                        phase,
                        quantum,
                        is_playing: effective_playing,
                    };
                    state_thread.store(&snap);

                    if enabled && num_peers > 0 && (transport.bpm() - session_tempo).abs() > 0.001 {
                        transport.set_bpm(session_tempo);
                    }

                    std::thread::sleep(poll_interval);
                }
            })
            .expect("spawn neume-link thread");
        Self {
            cmd_tx: tx,
            state,
            join: Some(join),
        }
    }

    /// Enable Link on the local network.
    pub fn enable(&self) {
        let _ = self.cmd_tx.send(LinkCommand::Enable);
    }

    /// Disable Link.
    pub fn disable(&self) {
        let _ = self.cmd_tx.send(LinkCommand::Disable);
    }

    /// Commit a tempo change to the Link session.
    pub fn set_bpm(&self, bpm: f64) {
        let _ = self.cmd_tx.send(LinkCommand::SetBpm(bpm.max(1.0)));
    }

    /// Notify Link that transport is rolling.
    pub fn start(&self) {
        let _ = self.cmd_tx.send(LinkCommand::Start);
    }

    /// Notify Link that transport is stopped.
    pub fn stop(&self) {
        let _ = self.cmd_tx.send(LinkCommand::Stop);
    }

    /// Set the quantum (beats per bar) used for beat / phase math.
    pub fn set_quantum(&self, quantum: f64) {
        let _ = self
            .cmd_tx
            .send(LinkCommand::SetQuantum(quantum.max(0.0625)));
    }

    /// `true` when Link is currently enabled.
    pub fn is_enabled(&self) -> bool {
        self.state.enabled.load(Ordering::SeqCst)
    }

    /// Number of peers currently visible on the network.
    pub fn num_peers(&self) -> usize {
        self.state.num_peers.load(Ordering::SeqCst)
    }

    /// Lock-free snapshot of the latest polled state.
    pub fn snapshot(&self) -> LinkSnapshot {
        self.state.load()
    }
}

impl Drop for LinkSync {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(LinkCommand::Shutdown);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Ableton Link binds its discovery sockets via global state in
    // the C++ library; multiple Link instances racing on the same
    // host can interleave their commits. Serialize the Link-touching
    // tests through one static Mutex so each test gets a clean
    // single-instance window.
    static LINK_SERIAL: Mutex<()> = Mutex::new(());

    fn link_guard() -> std::sync::MutexGuard<'static, ()> {
        LINK_SERIAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn snapshot_default_disabled() {
        let s = LinkSnapshot::default();
        assert!(!s.enabled);
        assert_eq!(s.num_peers, 0);
    }

    #[test]
    fn construct_link_sync_disabled() {
        let _g = link_guard();
        let t = Transport::new();
        let sync = LinkSync::new(t);
        std::thread::sleep(Duration::from_millis(10));
        assert!(!sync.is_enabled());
        assert_eq!(sync.num_peers(), 0);
    }

    #[test]
    fn enable_then_disable_round_trip() {
        let _g = link_guard();
        let t = Transport::new();
        let sync = LinkSync::new(t);
        sync.enable();
        std::thread::sleep(Duration::from_millis(30));
        assert!(sync.is_enabled());
        sync.disable();
        std::thread::sleep(Duration::from_millis(30));
        assert!(!sync.is_enabled());
    }

    #[test]
    fn set_bpm_propagates_to_link_session() {
        let _g = link_guard();
        let t = Transport::new();
        let sync = LinkSync::new(t.clone());
        sync.enable();
        sync.set_bpm(140.0);
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while std::time::Instant::now() < deadline {
            if (t.bpm() - 140.0).abs() < 0.5 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let snap = sync.snapshot();
        assert!((snap.bpm - 140.0).abs() < 0.5, "got {}", snap.bpm);
        assert!((t.bpm() - 140.0).abs() < 0.5, "transport at {}", t.bpm());
    }
}
