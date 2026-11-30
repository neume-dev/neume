//! Separately licensed Ableton Link provider for Neume.
//!
//! This crate is an independent GPL-2.0-or-later workspace. It adapts the
//! pinned [`rusty_link`] binding to Neume's provider-owned [`LinkProvider`]
//! port without adding Link to the default MIT dependency graph.

#![forbid(unsafe_code)]

use std::hint::spin_loop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

use neume_rt::{DEFAULT_QUANTUM, LinkProvider, LinkProviderError, LinkSnapshot};
use rusty_link::{AblLink, SessionState};

pub mod link_audio;

const COMMAND_CAPACITY: usize = 64;
const POLL_INTERVAL: Duration = Duration::from_millis(4);
const STOPPED_REASON: &str = "the separately licensed Link provider worker has stopped";

#[derive(Debug, Clone, Copy)]
enum Command {
    Enable,
    Disable,
    SetBpm(f64),
    Start,
    Stop,
    SetQuantum(f64),
    Shutdown,
}

#[derive(Debug)]
struct AtomicSnapshot {
    sequence: AtomicU64,
    enabled: AtomicBool,
    peers: AtomicUsize,
    bpm: AtomicU64,
    beat: AtomicU64,
    phase: AtomicU64,
    quantum: AtomicU64,
    playing: AtomicBool,
    host_time_micros: AtomicU64,
    alive: AtomicBool,
}

impl AtomicSnapshot {
    fn new(initial_bpm: f64) -> Self {
        Self {
            sequence: AtomicU64::new(0),
            enabled: AtomicBool::new(false),
            peers: AtomicUsize::new(0),
            bpm: AtomicU64::new(initial_bpm.to_bits()),
            beat: AtomicU64::new(0.0_f64.to_bits()),
            phase: AtomicU64::new(0.0_f64.to_bits()),
            quantum: AtomicU64::new(DEFAULT_QUANTUM.to_bits()),
            playing: AtomicBool::new(false),
            host_time_micros: AtomicU64::new(0),
            alive: AtomicBool::new(true),
        }
    }

    fn store(&self, snapshot: LinkSnapshot, host_time_micros: i64) {
        self.sequence.fetch_add(1, Ordering::AcqRel);
        self.enabled.store(snapshot.enabled, Ordering::Relaxed);
        self.peers.store(snapshot.num_peers, Ordering::Relaxed);
        self.bpm.store(snapshot.bpm.to_bits(), Ordering::Relaxed);
        self.beat.store(snapshot.beat.to_bits(), Ordering::Relaxed);
        self.phase
            .store(snapshot.phase.to_bits(), Ordering::Relaxed);
        self.quantum
            .store(snapshot.quantum.to_bits(), Ordering::Relaxed);
        self.playing.store(snapshot.is_playing, Ordering::Relaxed);
        self.host_time_micros
            .store(host_time_micros.cast_unsigned(), Ordering::Relaxed);
        self.sequence.fetch_add(1, Ordering::Release);
    }

    fn load(&self) -> ProviderSample {
        loop {
            let before = self.sequence.load(Ordering::Acquire);
            if !before.is_multiple_of(2) {
                spin_loop();
                continue;
            }
            let snapshot = LinkSnapshot {
                enabled: self.enabled.load(Ordering::Relaxed),
                num_peers: self.peers.load(Ordering::Relaxed),
                bpm: f64::from_bits(self.bpm.load(Ordering::Relaxed)),
                beat: f64::from_bits(self.beat.load(Ordering::Relaxed)),
                phase: f64::from_bits(self.phase.load(Ordering::Relaxed)),
                quantum: f64::from_bits(self.quantum.load(Ordering::Relaxed)),
                is_playing: self.playing.load(Ordering::Relaxed),
            };
            let host_time_micros = self.host_time_micros.load(Ordering::Relaxed).cast_signed();
            let after = self.sequence.load(Ordering::Acquire);
            if before == after {
                return ProviderSample {
                    snapshot,
                    host_time_micros,
                };
            }
        }
    }
}

/// One coherent provider snapshot and the Link host-clock time it represents.
///
/// Ordinary Neume timing consumers use [`LinkSnapshot`]. This additional
/// sample is exposed only so the installed provider's multi-process smoke test
/// can compare peer phase at one common Link-clock time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProviderSample {
    /// Provider-neutral session values.
    pub snapshot: LinkSnapshot,
    /// Link's monotonic host-clock value in microseconds at capture time.
    pub host_time_micros: i64,
}

/// Production provider backed by Ableton's official `abl_link` C wrapper.
///
/// One provider-owned worker owns all session-state capture and commit calls.
/// The application-facing controls use a fixed-capacity nonblocking queue and
/// [`snapshot`](LinkProvider::snapshot) reads a lock-free coherent snapshot.
pub struct RustyLinkProvider {
    commands: SyncSender<Command>,
    snapshot: Arc<AtomicSnapshot>,
    link: Arc<AblLink>,
    worker: Option<JoinHandle<()>>,
}

impl RustyLinkProvider {
    /// Start the provider worker with an initial tempo.
    pub fn new(initial_bpm: f64) -> Result<Self, LinkProviderError> {
        let initial_bpm = valid_bpm(initial_bpm);
        let snapshot = Arc::new(AtomicSnapshot::new(initial_bpm));
        let worker_snapshot = Arc::clone(&snapshot);
        let link = Arc::new(AblLink::new(initial_bpm));
        let worker_link = Arc::clone(&link);
        let (commands, receiver) = sync_channel(COMMAND_CAPACITY);
        let worker = std::thread::Builder::new()
            .name("neume-ableton-link".to_owned())
            .spawn(move || run_worker(worker_link, &receiver, &worker_snapshot))
            .map_err(|error| LinkProviderError::Provider {
                message: format!("could not start Link worker: {error}"),
            })?;
        Ok(Self {
            commands,
            snapshot,
            link,
            worker: Some(worker),
        })
    }

    /// Read the coherent snapshot with its provider capture time.
    pub fn timed_snapshot(&self) -> ProviderSample {
        self.snapshot.load()
    }

    /// Report whether this same provider can expose native Link Audio.
    ///
    /// Native publishers and subscribers use the exact Link object owned by
    /// this provider, never a parallel timing session.
    #[must_use]
    pub const fn link_audio_availability(&self) -> link_audio::LinkAudioNativeAvailability {
        link_audio::native_link_audio_availability()
    }

    /// Enable or disable Link Audio without changing ordinary Link enablement.
    pub fn enable_link_audio(&self, enabled: bool) {
        self.link.enable_link_audio(enabled);
    }

    /// Whether Link Audio is enabled on this provider's shared Link object.
    #[must_use]
    pub fn is_link_audio_enabled(&self) -> bool {
        self.link.is_link_audio_enabled()
    }

    /// Set the mutable local Link Audio peer name.
    pub fn set_link_audio_peer_name(
        &self,
        name: &link_audio::LinkAudioName,
    ) -> Result<(), link_audio::LinkAudioError> {
        self.link.set_link_audio_peer_name(name.as_str())?;
        Ok(())
    }

    /// Read the mutable local Link Audio peer name.
    pub fn link_audio_peer_name(
        &self,
    ) -> Result<link_audio::LinkAudioName, link_audio::LinkAudioError> {
        link_audio::LinkAudioName::new(self.link.link_audio_peer_name()?)
    }

    /// Copy the current persistent-ID channel catalog.
    pub fn link_audio_channels(
        &self,
    ) -> Result<Vec<link_audio::LinkAudioChannel>, link_audio::LinkAudioError> {
        self.link
            .link_audio_channels()?
            .into_iter()
            .map(|channel| {
                Ok(link_audio::LinkAudioChannel {
                    id: link_audio::LinkAudioChannelId::from_bytes(channel.id.bytes()),
                    name: link_audio::LinkAudioName::new(channel.name)?,
                    peer_id: link_audio::LinkAudioPeerId::from_bytes(channel.peer_id.bytes()),
                    peer_name: link_audio::LinkAudioName::new(channel.peer_name)?,
                })
            })
            .collect()
    }

    /// Announce one named native publisher with preallocated sample storage.
    pub fn create_link_audio_publisher(
        &self,
        name: &link_audio::LinkAudioName,
        max_samples: usize,
    ) -> Result<link_audio::NativeLinkAudioPublisher, link_audio::LinkAudioError> {
        link_audio::NativeLinkAudioPublisher::new(Arc::clone(&self.link), name, max_samples)
    }

    /// Subscribe to one exact persistent channel ID through a bounded callback queue.
    pub fn subscribe_link_audio(
        &self,
        channel_id: link_audio::LinkAudioChannelId,
        queue_capacity: usize,
        max_samples: usize,
        quantum: f64,
    ) -> Result<link_audio::NativeLinkAudioSubscriber, link_audio::LinkAudioError> {
        link_audio::NativeLinkAudioSubscriber::new(
            &self.link,
            channel_id,
            queue_capacity,
            max_samples,
            quantum,
        )
    }

    fn send(&self, command: Command) -> Result<(), LinkProviderError> {
        if !self.snapshot.alive.load(Ordering::Acquire) {
            return Err(LinkProviderError::Unavailable {
                reason: STOPPED_REASON,
            });
        }
        self.commands
            .try_send(command)
            .map_err(|error| match error {
                TrySendError::Full(_) => LinkProviderError::Provider {
                    message: format!(
                        "Link control queue is full (capacity {COMMAND_CAPACITY}); retry the control operation"
                    ),
                },
                TrySendError::Disconnected(_) => LinkProviderError::Unavailable {
                    reason: STOPPED_REASON,
                },
            })
    }
}

impl LinkProvider for RustyLinkProvider {
    fn is_available(&self) -> bool {
        self.snapshot.alive.load(Ordering::Acquire)
    }

    fn unavailable_reason(&self) -> Option<&'static str> {
        (!self.is_available()).then_some(STOPPED_REASON)
    }

    fn enable(&self) -> Result<(), LinkProviderError> {
        self.send(Command::Enable)
    }

    fn disable(&self) -> Result<(), LinkProviderError> {
        self.send(Command::Disable)
    }

    fn set_bpm(&self, bpm: f64) -> Result<(), LinkProviderError> {
        self.send(Command::SetBpm(valid_bpm(bpm)))
    }

    fn start(&self) -> Result<(), LinkProviderError> {
        self.send(Command::Start)
    }

    fn stop(&self) -> Result<(), LinkProviderError> {
        self.send(Command::Stop)
    }

    fn set_quantum(&self, quantum: f64) -> Result<(), LinkProviderError> {
        self.send(Command::SetQuantum(valid_quantum(quantum)))
    }

    fn snapshot(&self) -> LinkSnapshot {
        self.timed_snapshot().snapshot
    }
}

impl Drop for RustyLinkProvider {
    fn drop(&mut self) {
        let _ = self.commands.try_send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn valid_bpm(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(20.0, 999.0)
    } else {
        120.0
    }
}

fn valid_quantum(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(1.0, 16.0)
    } else {
        DEFAULT_QUANTUM
    }
}

fn run_worker(link: Arc<AblLink>, receiver: &Receiver<Command>, snapshot: &AtomicSnapshot) {
    let mut state = SessionState::new();
    let mut quantum = DEFAULT_QUANTUM;
    let mut running = true;

    while running {
        match receiver.recv_timeout(POLL_INTERVAL) {
            Ok(command) => running = apply(command, &link, &mut state, &mut quantum),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        while running {
            match receiver.try_recv() {
                Ok(command) => running = apply(command, &link, &mut state, &mut quantum),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    running = false;
                }
            }
        }
        if running {
            publish(&link, &mut state, quantum, snapshot);
        }
    }

    link.enable_link_audio(false);
    link.enable(false);
    let final_sample = snapshot.load();
    let mut final_snapshot = final_sample.snapshot;
    final_snapshot.enabled = false;
    final_snapshot.is_playing = false;
    snapshot.store(final_snapshot, final_sample.host_time_micros);
    snapshot.alive.store(false, Ordering::Release);
    drop(link);
}

fn apply(command: Command, link: &AblLink, state: &mut SessionState, quantum: &mut f64) -> bool {
    match command {
        Command::Enable => {
            link.enable_start_stop_sync(true);
            link.enable(true);
        }
        Command::Disable => link.enable(false),
        Command::SetBpm(bpm) => {
            link.capture_app_session_state(state);
            state.set_tempo(bpm, link.clock_micros());
            link.commit_app_session_state(state);
        }
        Command::Start => {
            link.capture_app_session_state(state);
            state.set_is_playing_and_request_beat_at_time(true, link.clock_micros(), 0.0, *quantum);
            link.commit_app_session_state(state);
        }
        Command::Stop => {
            link.capture_app_session_state(state);
            state.set_is_playing(false, link.clock_micros());
            link.commit_app_session_state(state);
        }
        Command::SetQuantum(value) => *quantum = value,
        Command::Shutdown => return false,
    }
    true
}

fn publish(link: &AblLink, state: &mut SessionState, quantum: f64, snapshot: &AtomicSnapshot) {
    link.capture_app_session_state(state);
    let now = link.clock_micros();
    snapshot.store(
        LinkSnapshot {
            enabled: link.is_enabled(),
            num_peers: usize::try_from(link.num_peers()).unwrap_or(usize::MAX),
            bpm: state.tempo(),
            beat: state.beat_at_time(now, quantum),
            phase: state.phase_at_time(now, quantum),
            quantum,
            is_playing: state.is_playing(),
        },
        now,
    );
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use neume_rt::LinkSync;

    use super::*;

    #[test]
    fn provider_implements_the_existing_neume_port() {
        let provider = Arc::new(RustyLinkProvider::new(123.0).unwrap());
        let sync = LinkSync::with_provider(provider);
        assert!(sync.is_available());
        sync.enable().unwrap();
        sync.set_quantum(3.0).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let current = sync.snapshot();
            if current.enabled && (current.quantum - 3.0).abs() < f64::EPSILON {
                assert!((current.bpm - 123.0).abs() < 0.001);
                break;
            }
            assert!(Instant::now() < deadline, "provider did not apply controls");
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    #[test]
    fn invalid_controls_are_normalized_before_the_worker() {
        assert!((valid_bpm(f64::NAN) - 120.0).abs() < f64::EPSILON);
        assert!((valid_bpm(1.0) - 20.0).abs() < f64::EPSILON);
        assert!((valid_quantum(f64::INFINITY) - DEFAULT_QUANTUM).abs() < f64::EPSILON);
        assert!((valid_quantum(0.1) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn native_audio_uses_the_providers_existing_link_object_and_exact_sink_id() {
        let provider = RustyLinkProvider::new(120.0).unwrap();
        assert!(provider.link_audio_availability().available);
        provider.enable_link_audio(true);
        assert!(provider.is_link_audio_enabled());

        let mut publisher = provider
            .create_link_audio_publisher(&link_audio::LinkAudioName::new("Master").unwrap(), 256)
            .unwrap();
        let id = publisher.id();
        assert_ne!(id, link_audio::LinkAudioChannelId::default());
        publisher
            .set_name(&link_audio::LinkAudioName::new("Main output").unwrap())
            .unwrap();
        assert_eq!(publisher.id(), id);
        assert_eq!(publisher.max_samples(), 256);

        let subscriber = provider.subscribe_link_audio(id, 2, 256, 4.0).unwrap();
        assert_eq!(subscriber.id(), id);
        assert!(subscriber.native_id_matches());
        provider.enable_link_audio(false);
    }

    #[test]
    fn seqlock_snapshot_never_exposes_a_mixed_generation() {
        let snapshot = Arc::new(AtomicSnapshot::new(0.0));
        snapshot.store(
            LinkSnapshot {
                enabled: true,
                num_peers: 0,
                bpm: 0.0,
                beat: 0.0,
                phase: 0.0,
                quantum: 0.0,
                is_playing: true,
            },
            0,
        );
        let writer_state = Arc::clone(&snapshot);
        let writer = std::thread::spawn(move || {
            for generation in 1..=10_000_u64 {
                let value = generation as f64;
                writer_state.store(
                    LinkSnapshot {
                        enabled: generation % 2 == 0,
                        num_peers: usize::try_from(generation).unwrap(),
                        bpm: value,
                        beat: value,
                        phase: value,
                        quantum: value,
                        is_playing: generation % 2 == 0,
                    },
                    generation.cast_signed(),
                );
            }
        });
        for _ in 0..10_000 {
            let sample = snapshot.load();
            let value = sample.snapshot;
            assert!((value.bpm - value.beat).abs() < f64::EPSILON);
            assert!((value.beat - value.phase).abs() < f64::EPSILON);
            assert!((value.phase - value.quantum).abs() < f64::EPSILON);
            assert_eq!(value.enabled, value.is_playing);
            assert!(sample.host_time_micros >= 0);
        }
        writer.join().unwrap();
    }
}
