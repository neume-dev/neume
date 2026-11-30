//! Commit a stopped session reload, then exchange actual live-runtime audio over Link.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use neume_ableton_link_provider::RustyLinkProvider;
use neume_ableton_link_provider::link_audio::{
    LinkAudioBeatMapping, LinkAudioFormat, LinkAudioName, NativeLinkAudioPublisher,
    NativeLinkAudioSubscriber,
};
use neume_live::{LiveAudioOutputTap, LiveRuntime, RuntimeOptions, Session, SessionLoadStatus};
use neume_rt::{AudioProfile, ClockAuthority, LinkProvider, LinkSync};

type AnyError = Box<dyn Error>;

const BEFORE: &str = "\
@bpm 120
bus guide : synth 'default'
voice guide on guide = \"48 48 48 48\"
section 'Guide' bars 0..1 voices [guide]
";
const AFTER: &str = "\
@bpm 120
bus guide : synth 'default'
bus lead : synth 'default'
voice guide on guide = \"48 48 48 48\"
voice edited_lead on lead = \"69 69 69 69\"
section 'Edited lead' bars 0..2 voices [edited_lead]
";
const EDITED_TRACK: &str = "edited_lead";
const CHANNEL: &str = "Neume stopped edit master";
const BPM: f64 = 137.0;
const QUANTUM: f64 = 4.0;
const MAX_SAMPLES: usize = 8192;
const TIMEOUT: Duration = Duration::from_secs(15);

fn compile_session(
    source: &str,
) -> Result<(Session, neume_live::live_plugins::LivePlugins), AnyError> {
    let program = neume_dsl::parse(source)?;
    let mut session = neume_live::from_program(&program, "Stopped Link structural edit")?;
    let plugins = neume_live::live_plugins::from_program(&program, &mut session);
    Ok((session, plugins))
}

fn wait_for<T>(
    description: &str,
    mut check: impl FnMut() -> Result<Option<T>, AnyError>,
) -> Result<T, AnyError> {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        if let Some(result) = check()? {
            return Ok(result);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Err(format!("timed out waiting for {description}").into())
}

fn edit_stopped(runtime: &LiveRuntime) -> Result<u64, AnyError> {
    if runtime.snapshot().playing {
        return Err("the edit requires stopped transport".into());
    }
    let (candidate, plugins) = compile_session(AFTER)?;
    let prepared = runtime.prepare_session_load(candidate, plugins, None)?;
    let receipt = runtime.commit_session_load(prepared)?;
    let revision = wait_for("the structural edit receipt", || match receipt.status() {
        SessionLoadStatus::Pending => Ok(None),
        SessionLoadStatus::Committed => Ok(receipt.committed_revision()),
        status => Err(format!("the structural edit failed with {status:?}").into()),
    })?;
    let new_track = runtime.with_world(|session, _| {
        session
            .tracks
            .iter()
            .any(|track| track.name == EDITED_TRACK && track.has_clip(0))
    });
    if runtime.snapshot().playing
        || revision != receipt.expected_revision() + 1
        || new_track != Some(true)
    {
        return Err("the stopped edit did not publish its new track and revision".into());
    }
    Ok(revision)
}

fn link_output_tap(
    mut publisher: NativeLinkAudioPublisher,
    sample_rate_hz: u32,
    failed: Arc<AtomicBool>,
) -> LiveAudioOutputTap {
    Box::new(move |block| {
        let frames = block.window().frames as usize;
        // Retain the same native session-state capture through the actual
        // render and PCM commit. Skip publication while the sink is detached.
        let mut write = match publisher.begin_buffer(QUANTUM) {
            Ok(Some(write)) => write,
            Ok(None) => return,
            Err(_) => {
                failed.store(true, Ordering::Relaxed);
                return;
            }
        };
        let samples = block.render();
        if samples.len() != frames * 2 || samples.len() > write.samples_mut().len() {
            failed.store(true, Ordering::Relaxed);
            return;
        }
        for (pcm, sample) in write.samples_mut().iter_mut().zip(samples) {
            *pcm = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
        }
        if write
            .commit(LinkAudioFormat {
                frames,
                channels: 2,
                sample_rate_hz,
            })
            .is_err()
        {
            failed.store(true, Ordering::Relaxed);
        }
    })
}

fn verify_playback(
    runtime: &LiveRuntime,
    peer: &RustyLinkProvider,
    subscriber: &NativeLinkAudioSubscriber,
    sample_rate: u32,
    failed: &AtomicBool,
) -> Result<u32, AnyError> {
    let mut sounding_packets = 0;
    wait_for("the edited session and its mapped Link Audio", || {
        if failed.load(Ordering::Relaxed) || runtime.audio_stream_failed() {
            return Err("the native audio callback failed to publish".into());
        }
        while let Some(packet) = subscriber.try_receive() {
            let info = packet.metadata();
            if info.channel_id != subscriber.id()
                || info.format.channels != 2
                || info.format.sample_rate_hz != sample_rate
            {
                return Err("Link Audio changed the edited session's channel or format".into());
            }
            if peer.snapshot().is_playing
                && (info.tempo - BPM).abs() < 0.05
                && matches!(info.beat_mapping, LinkAudioBeatMapping::Mapped { begin_beat, end_beat }
                    if end_beat > begin_beat)
                && packet
                    .samples()
                    .iter()
                    .any(|sample| sample.unsigned_abs() > 100)
            {
                sounding_packets += 1;
            }
        }
        Ok((sounding_packets >= 8 && runtime.snapshot().playing).then_some(sounding_packets))
    })
}

fn wait_for_local_pair(
    primary: &RustyLinkProvider,
    peer: &RustyLinkProvider,
) -> Result<(), AnyError> {
    wait_for("the isolated local Link peer", || {
        let sender = primary.snapshot();
        let receiver = peer.snapshot();
        if sender.num_peers > 1
            || receiver.num_peers > 1
            || sender.is_playing
            || receiver.is_playing
        {
            return Err(
                "run the example with an idle local Link session containing only its two peers"
                    .into(),
            );
        }
        Ok(
            (sender.num_peers == 1
                && receiver.num_peers == 1
                && sender.enabled
                && receiver.enabled)
                .then_some(()),
        )
    })
}

fn wait_for_stopped_audio(
    peer: &RustyLinkProvider,
    subscriber: &NativeLinkAudioSubscriber,
    tempo: f64,
) -> Result<(), AnyError> {
    wait_for(
        "the remote stopped Link tempo and native audio subscription",
        || {
            let pulse = peer.snapshot();
            let mut silent = false;
            while let Some(packet) = subscriber.try_receive() {
                silent |= packet.samples().iter().all(|sample| *sample == 0)
                    && matches!(
                        packet.metadata().beat_mapping,
                        LinkAudioBeatMapping::Mapped { .. }
                    );
            }
            Ok(
                (pulse.enabled && !pulse.is_playing && (pulse.bpm - tempo).abs() < 0.05 && silent)
                    .then_some(()),
            )
        },
    )
}

fn main() -> Result<(), AnyError> {
    let Some(path) = std::env::args_os().nth(1) else {
        return Err("usage: stopped_link_performance <stereo-audio-profile.toml>".into());
    };
    let profile = AudioProfile::from_toml(&std::fs::read_to_string(path)?)?;
    let primary = Arc::new(RustyLinkProvider::new(120.0)?);
    let peer = RustyLinkProvider::new(120.0)?;
    primary.set_link_audio_peer_name(&LinkAudioName::new("Neume edit runtime")?)?;
    peer.set_link_audio_peer_name(&LinkAudioName::new("Neume edit receiver")?)?;
    let publisher =
        primary.create_link_audio_publisher(&LinkAudioName::new(CHANNEL)?, MAX_SAMPLES)?;
    let channel_id = publisher.id();
    let link: Arc<dyn LinkProvider> = primary.clone();
    let (initial, plugins) = compile_session(BEFORE)?;
    let runtime = LiveRuntime::start_with_link(
        initial,
        plugins,
        &RuntimeOptions {
            audio_profile: Some(profile),
            auto_start_arrangement: false,
            ..RuntimeOptions::default()
        },
        Arc::new(LinkSync::with_provider(link)),
    )?;
    let output = runtime.audio_report().negotiated.output;
    if output.channels != 2 {
        return Err("the example requires a stereo output profile".into());
    }
    runtime.enable_link()?;
    peer.enable()?;
    primary.enable_link_audio(true);
    peer.enable_link_audio(true);
    wait_for_local_pair(&primary, &peer)?;
    wait_for("the exact Link Audio channel", || {
        Ok(peer
            .link_audio_channels()?
            .into_iter()
            .any(|channel| channel.id == channel_id)
            .then_some(()))
    })?;
    let subscriber = peer.subscribe_link_audio(channel_id, 64, MAX_SAMPLES, QUANTUM)?;
    let callback_failed = Arc::new(AtomicBool::new(false));
    drop(runtime.replace_audio_output_tap(Some(link_output_tap(
        publisher,
        output.sample_rate_hz,
        callback_failed.clone(),
    ))));
    wait_for_stopped_audio(&peer, &subscriber, 120.0)?;
    let revision = edit_stopped(&runtime)?;
    if runtime.clock_authority() != ClockAuthority::Link || !runtime.try_set_bpm(BPM) {
        return Err("the runtime did not accept Link timing and tempo".into());
    }
    wait_for_stopped_audio(&peer, &subscriber, BPM)?;
    runtime.launch_scene(0);
    if !runtime.try_play() {
        return Err("the runtime rejected play".into());
    }
    let playback = verify_playback(
        &runtime,
        &peer,
        &subscriber,
        output.sample_rate_hz,
        &callback_failed,
    );
    if !runtime.try_stop() {
        return Err("the runtime rejected stop".into());
    }
    let stopped = wait_for("the local runtime and Link peer to stop", || {
        Ok((!runtime.snapshot().playing && !peer.snapshot().is_playing).then_some(()))
    });
    drop(runtime.replace_audio_output_tap(None));
    let packets = playback?;
    stopped?;
    println!(
        "PASS stopped_link_performance revision={revision} bpm={BPM} channel={channel_id} sounding_packets={packets} sample_rate_hz={} remote_stop=true",
        output.sample_rate_hz
    );
    Ok(())
}
