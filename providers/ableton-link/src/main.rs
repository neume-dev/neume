//! Executable two-peer acceptance smoke for the separately licensed provider.

#![forbid(unsafe_code)]

use std::error::Error;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use neume_ableton_link_provider::link_audio::{
    LinkAudioBeatMapping, LinkAudioBufferLease, LinkAudioChannel, LinkAudioChannelId,
    LinkAudioFormat, LinkAudioName, NativeLinkAudioPublisher, NativeLinkAudioSubscriber,
};
use neume_ableton_link_provider::{ProviderSample, RustyLinkProvider};
use neume_rt::{
    AsyncBridgeConsumer, AsyncBridgeProducer, AsyncBridgeTuning, LinkProvider, LinkSync,
    bounded_async_audio_bridge,
};

const DEFAULT_BPM: f64 = 137.0;
const DEFAULT_QUANTUM: f64 = 4.0;
const DEFAULT_TIMEOUT_SECS: u64 = 15;
const PHASE_TOLERANCE_BEATS: f64 = 0.08;
const AUDIO_POLL_INTERVAL: Duration = Duration::from_millis(4);
// Ableton's PCM encoder flushes a stereo datagram at 125 frames under its RFC
// 791-sized payload ceiling. Fill a packet so the sender doesn't cache it.
const AUDIO_PACKET_FRAMES: usize = 125;
const AUDIO_CHANNELS: usize = 2;
const AUDIO_INPUT_HZ: u32 = 48_000;
const AUDIO_OUTPUT_HZ: u32 = 44_100;
const AUDIO_TARGET_FILL: usize = 256;
const AUDIO_OUTPUT_BLOCKS: [usize; 3] = [64, 96, 80];
const AUDIO_WARMUP_PACKET: [i16; AUDIO_PACKET_FRAMES * AUDIO_CHANNELS] =
    [1_935; AUDIO_PACKET_FRAMES * AUDIO_CHANNELS];

fn main() {
    if let Err(error) = run() {
        eprintln!("neume Link smoke failed: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    match arguments.first().map(String::as_str) {
        None | Some("two-peer") => {
            let bpm = parse_or(&arguments, 1, DEFAULT_BPM)?;
            let quantum = parse_or(&arguments, 2, DEFAULT_QUANTUM)?;
            let timeout = Duration::from_secs(parse_or(&arguments, 3, DEFAULT_TIMEOUT_SECS)?);
            run_two_peer(bpm, quantum, timeout)
        }
        Some("peer") => run_peer(&arguments),
        Some("audio-localhost") => {
            let timeout = Duration::from_secs(parse_or(&arguments, 1, DEFAULT_TIMEOUT_SECS)?);
            run_audio_localhost(timeout)
        }
        Some(other) => Err(format!(
            "unknown mode `{other}`; use `two-peer [BPM] [QUANTUM] [TIMEOUT_SECONDS]` or `audio-localhost [TIMEOUT_SECONDS]`"
        )
        .into()),
    }
}

fn run_audio_localhost(timeout: Duration) -> Result<(), Box<dyn Error>> {
    const BUFFERS: usize = 16;

    let publisher_provider = Arc::new(RustyLinkProvider::new(120.0)?);
    let subscriber_provider = Arc::new(RustyLinkProvider::new(120.0)?);
    publisher_provider.set_link_audio_peer_name(&LinkAudioName::new("Neume publisher")?)?;
    subscriber_provider.set_link_audio_peer_name(&LinkAudioName::new("Neume subscriber")?)?;

    let mut publisher = publisher_provider.create_link_audio_publisher(
        &LinkAudioName::new("Neume localhost master")?,
        AUDIO_PACKET_FRAMES * AUDIO_CHANNELS,
    )?;
    let channel_id = publisher.id();

    let publisher_link = LinkSync::with_provider(publisher_provider.clone());
    let subscriber_link = LinkSync::with_provider(subscriber_provider.clone());
    publisher_link.enable()?;
    subscriber_link.enable()?;
    publisher_provider.enable_link_audio(true);
    subscriber_provider.enable_link_audio(true);

    let deadline = Instant::now() + timeout;
    let discovered = wait_for_audio_channel(&subscriber_provider, channel_id, deadline)?;
    if discovered.name.as_str() != "Neume localhost master" {
        return Err("discovered Link Audio channel name did not match publisher".into());
    }

    let subscriber = subscriber_provider.subscribe_link_audio(
        channel_id,
        4,
        AUDIO_PACKET_FRAMES * AUDIO_CHANNELS,
        DEFAULT_QUANTUM,
    )?;
    let expected = (10_000..)
        .take(AUDIO_PACKET_FRAMES)
        .flat_map(|sample| [sample, -sample])
        .collect::<Vec<_>>();
    let format = LinkAudioFormat {
        frames: AUDIO_PACKET_FRAMES,
        channels: u16::try_from(AUDIO_CHANNELS)?,
        sample_rate_hz: AUDIO_INPUT_HZ,
    };
    let tuning = AsyncBridgeTuning {
        capacity_frames: 768,
        target_fill_frames: AUDIO_TARGET_FILL,
        ..AsyncBridgeTuning::default()
    };
    let config = format.adaptation_config(AUDIO_OUTPUT_HZ, tuning)?;
    let (mut ingress, mut output, bridge) = bounded_async_audio_bridge(config)?;
    let mut rendered_blocks = 0;
    let mut latencies = Vec::with_capacity(BUFFERS);
    let warmup_packets = confirm_audio_delivery(&mut publisher, &subscriber, format, deadline)?;
    let initial = subscriber.telemetry().snapshot();

    for sequence in 0..BUFFERS {
        let (latency, received) = exchange_audio_buffer(
            &mut publisher,
            &subscriber,
            format,
            &expected,
            deadline,
            sequence,
        )?;
        latencies.push(latency);
        adapt_audio_packet(
            received.samples(),
            &mut ingress,
            &mut output,
            &mut rendered_blocks,
        )?;
    }

    let minimum = latencies.iter().copied().min().unwrap_or_default();
    let maximum = latencies.iter().copied().max().unwrap_or_default();
    let jitter = maximum.saturating_sub(minimum);
    let telemetry = subscriber.telemetry().snapshot();
    if telemetry.dropout_events != initial.dropout_events
        || telemetry.overflow_buffers != initial.overflow_buffers
        || telemetry.out_of_order_buffers != initial.out_of_order_buffers
    {
        return Err(format!("Link Audio localhost telemetry reported loss: {telemetry:?}").into());
    }
    let bridge = bridge.snapshot();
    if bridge.accepted_input_frames != (BUFFERS * AUDIO_PACKET_FRAMES) as u64
        || rendered_blocks < AUDIO_OUTPUT_BLOCKS.len()
        || bridge.overrun_frames != 0
        || bridge.underrun_frames != 0
    {
        return Err(format!("Link Audio localhost bridge was incomplete: {bridge:?}").into());
    }
    println!(
        "PASS link_audio buffers={BUFFERS} channel={channel_id} peer={} latency_min_us={} latency_max_us={} jitter_us={} dropouts=0 overflows=0 startup_packets={warmup_packets}",
        discovered.peer_id,
        minimum.as_micros(),
        maximum.as_micros(),
        jitter.as_micros()
    );
    println!(
        "PASS link_audio_bridge input_hz={AUDIO_INPUT_HZ} output_hz={AUDIO_OUTPUT_HZ} input_frames={} output_frames={} blocks={rendered_blocks} fill_frames={} correction_ppm={} underruns=0 overruns=0",
        bridge.accepted_input_frames,
        bridge.output_frames,
        bridge.fill_frames,
        bridge.correction_ppm,
    );
    Ok(())
}

fn adapt_audio_packet(
    pcm: &[i16],
    ingress: &mut AsyncBridgeProducer,
    output: &mut AsyncBridgeConsumer,
    rendered_blocks: &mut usize,
) -> Result<(), Box<dyn Error>> {
    let mut converted = [0.0; AUDIO_PACKET_FRAMES * AUDIO_CHANNELS];
    for (sample, pcm) in converted.iter_mut().zip(pcm) {
        *sample = f32::from(*pcm) / 32_768.0;
    }
    let pushed = ingress.push_interleaved(&converted)?;
    if pushed.accepted_frames != AUDIO_PACKET_FRAMES || pushed.dropped_frames != 0 {
        return Err("Link Audio bridge dropped a received packet".into());
    }

    let mut rendered = [0.0; 96 * AUDIO_CHANNELS];
    loop {
        let frames = AUDIO_OUTPUT_BLOCKS[*rendered_blocks % AUDIO_OUTPUT_BLOCKS.len()];
        let source_frames = (frames as u32 * AUDIO_INPUT_HZ).div_ceil(AUDIO_OUTPUT_HZ) as usize;
        if output.fill_frames() < AUDIO_TARGET_FILL + source_frames {
            return Ok(());
        }
        let block = &mut rendered[..frames * AUDIO_CHANNELS];
        output.render_interleaved(block)?;
        if block.chunks_exact(AUDIO_CHANNELS).any(|stereo| {
            !(0.30..0.31).contains(&stereo[0]) || !(-0.31..-0.30).contains(&stereo[1])
        }) {
            return Err(
                format!("Link Audio bridge distorted output block {rendered_blocks}").into(),
            );
        }
        if *rendered_blocks == 0 {
            // The ramp fits inside one input packet, before its next reset.
            let actual_source_steps = (block[(frames - 1) * AUDIO_CHANNELS] - block[0]) * 32_768.0;
            let nominal_source_steps =
                (frames - 1) as f32 * AUDIO_INPUT_HZ as f32 / AUDIO_OUTPUT_HZ as f32;
            if (actual_source_steps - nominal_source_steps).abs() > 1.0 {
                return Err("Link Audio bridge played the ramp at the wrong sample rate".into());
            }
        }
        *rendered_blocks += 1;
    }
}

fn wait_for_audio_channel(
    provider: &RustyLinkProvider,
    channel_id: LinkAudioChannelId,
    deadline: Instant,
) -> Result<LinkAudioChannel, Box<dyn Error>> {
    loop {
        if let Some(channel) = provider
            .link_audio_channels()?
            .into_iter()
            .find(|channel| channel.id == channel_id)
        {
            return Ok(channel);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "Link Audio subscriber did not discover persistent channel {channel_id}"
            )
            .into());
        }
        std::thread::sleep(AUDIO_POLL_INTERVAL);
    }
}

fn publish_audio_packet(
    publisher: &mut NativeLinkAudioPublisher,
    format: LinkAudioFormat,
    pcm: &[i16],
    deadline: Instant,
) -> Result<Instant, Box<dyn Error>> {
    let mut write = loop {
        if let Some(write) = publisher.begin_buffer(DEFAULT_QUANTUM)? {
            break write;
        }
        if Instant::now() >= deadline {
            return Err("Link Audio publisher never observed its exact subscriber".into());
        }
        std::thread::sleep(AUDIO_POLL_INTERVAL);
    };
    write.samples_mut()[..pcm.len()].copy_from_slice(pcm);
    let sent_at = Instant::now();
    write.commit(format)?;
    Ok(sent_at)
}

fn confirm_audio_delivery(
    publisher: &mut NativeLinkAudioPublisher,
    subscriber: &NativeLinkAudioSubscriber,
    format: LinkAudioFormat,
    deadline: Instant,
) -> Result<usize, Box<dyn Error>> {
    // A native buffer can be retained before the first datagram reaches the
    // subscribed source. Require a known packet before measuring delivery.
    let mut packets = 0;
    while Instant::now() < deadline {
        let sent_at = publish_audio_packet(publisher, format, &AUDIO_WARMUP_PACKET, deadline)?;
        packets += 1;
        let next_probe = (sent_at + Duration::from_millis(200)).min(deadline);
        while Instant::now() < next_probe {
            if let Some(probe) = subscriber.try_receive() {
                if probe.samples() != AUDIO_WARMUP_PACKET || probe.metadata().format != format {
                    return Err("Link Audio warmup packet changed shape or samples".into());
                }
                if matches!(
                    probe.metadata().beat_mapping,
                    LinkAudioBeatMapping::Mapped { .. }
                ) {
                    return Ok(packets);
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Err("Link Audio subscription never delivered a mapped startup packet".into())
}

fn exchange_audio_buffer<'subscriber>(
    publisher: &mut NativeLinkAudioPublisher,
    subscriber: &'subscriber NativeLinkAudioSubscriber,
    format: LinkAudioFormat,
    expected: &[i16],
    deadline: Instant,
    sequence: usize,
) -> Result<(Duration, LinkAudioBufferLease<'subscriber>), Box<dyn Error>> {
    let sent_at = publish_audio_packet(publisher, format, expected, deadline)?;
    let received = loop {
        if let Some(received) = subscriber.try_receive()
            && received.samples() != AUDIO_WARMUP_PACKET
        {
            break received;
        }
        if Instant::now() >= deadline {
            return Err(format!("Link Audio buffer {sequence} was not received").into());
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    let latency = sent_at.elapsed();
    if received.samples() != expected
        || received.metadata().channel_id != publisher.id()
        || received.metadata().format != format
    {
        return Err(format!("Link Audio buffer {sequence} changed shape or samples").into());
    }
    if !matches!(
        received.metadata().beat_mapping,
        LinkAudioBeatMapping::Mapped { .. }
    ) {
        return Err(format!("Link Audio buffer {sequence} did not map into local beats").into());
    }
    Ok((latency, received))
}

fn parse_or<T>(arguments: &[String], index: usize, fallback: T) -> Result<T, Box<dyn Error>>
where
    T: std::str::FromStr,
    T::Err: Error + 'static,
{
    arguments
        .get(index)
        .map_or(Ok(fallback), |value| value.parse().map_err(Into::into))
}

fn run_two_peer(bpm: f64, quantum: f64, timeout: Duration) -> Result<(), Box<dyn Error>> {
    let executable = std::env::current_exe()?;
    let timeout_millis = timeout.as_millis().to_string();
    let mut leader = Command::new(&executable)
        .args([
            "peer",
            "leader",
            &bpm.to_string(),
            &quantum.to_string(),
            &timeout_millis,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut follower = Command::new(&executable)
        .args([
            "peer",
            "follower",
            &bpm.to_string(),
            &quantum.to_string(),
            &timeout_millis,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let mut leader_stdout = BufReader::new(leader.stdout.take().ok_or("leader stdout is absent")?);
    let mut follower_stdout =
        BufReader::new(follower.stdout.take().ok_or("follower stdout is absent")?);
    read_ready("leader", &mut leader, &mut leader_stdout)?;
    read_ready("follower", &mut follower, &mut follower_stdout)?;
    request_sample("leader", &mut leader)?;
    request_sample("follower", &mut follower)?;
    let leader_result = read_sample("leader", &mut leader_stdout)?;
    let follower_result = read_sample("follower", &mut follower_stdout)?;
    check_child("leader", &mut leader)?;
    check_child("follower", &mut follower)?;
    let leader = leader_result;
    let follower = follower_result;
    verify_pair(&leader, &follower, bpm, quantum)?;

    println!(
        "PASS peers=2 bpm={:.3} quantum={:.3} phase_error_beats={:.6}",
        bpm,
        quantum,
        common_phase_error(&leader, &follower)
    );
    Ok(())
}

fn read_ready(
    role: &str,
    child: &mut Child,
    stdout: &mut BufReader<ChildStdout>,
) -> Result<(), Box<dyn Error>> {
    let mut line = String::new();
    if stdout.read_line(&mut line)? == 0 {
        check_child(role, child)?;
        return Err(format!("{role} exited without reporting readiness").into());
    }
    let expected = format!("READY {role}");
    if line.trim() != expected {
        return Err(format!("expected `{expected}`, received `{}`", line.trim()).into());
    }
    Ok(())
}

fn request_sample(role: &str, child: &mut Child) -> Result<(), Box<dyn Error>> {
    let stdin = child
        .stdin
        .as_mut()
        .ok_or_else(|| format!("{role} stdin is absent"))?;
    stdin.write_all(b"sample\n")?;
    stdin.flush()?;
    Ok(())
}

fn read_sample(
    role: &str,
    stdout: &mut BufReader<ChildStdout>,
) -> Result<PeerResult, Box<dyn Error>> {
    let mut line = String::new();
    if stdout.read_line(&mut line)? == 0 {
        return Err(format!("{role} exited without a phase sample").into());
    }
    PeerResult::parse(line.trim())
}

fn check_child(role: &str, child: &mut Child) -> Result<(), Box<dyn Error>> {
    let status = child.wait()?;
    if status.success() {
        return Ok(());
    }
    let mut stderr = String::new();
    if let Some(stream) = child.stderr.as_mut() {
        stream.read_to_string(&mut stderr)?;
    }
    Err(format!("{role} exited with {status}; stderr: {stderr}").into())
}

fn run_peer(arguments: &[String]) -> Result<(), Box<dyn Error>> {
    let role = arguments
        .get(1)
        .ok_or("peer mode requires `leader` or `follower`")?;
    if role != "leader" && role != "follower" {
        return Err(format!("invalid peer role `{role}`").into());
    }
    let bpm = parse_required(arguments, 2, "BPM")?;
    let quantum = parse_required(arguments, 3, "quantum")?;
    let timeout_millis = parse_required(arguments, 4, "timeout milliseconds")?;
    let timeout = Duration::from_millis(timeout_millis);

    let provider = Arc::new(RustyLinkProvider::new(bpm)?);
    let link = LinkSync::with_provider(provider.clone());
    link.set_quantum(quantum)?;
    link.enable()?;

    let deadline = Instant::now() + timeout;
    let mut published = false;
    let mut converged_at = None;
    loop {
        let snapshot = provider.snapshot();
        if role == "leader" && snapshot.num_peers >= 1 && !published {
            link.set_bpm(bpm)?;
            link.start()?;
            published = true;
        }
        let converged = snapshot.enabled
            && snapshot.num_peers >= 1
            && (snapshot.bpm - bpm).abs() <= 0.05
            && snapshot.is_playing
            && (snapshot.quantum - quantum).abs() <= f64::EPSILON;
        if converged {
            let since = converged_at.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_millis(200) {
                println!("READY {role}");
                std::io::stdout().flush()?;
                let mut request = String::new();
                if std::io::stdin().read_line(&mut request)? == 0 || request.trim() != "sample" {
                    return Err("coordinator did not request the final phase sample".into());
                }
                print_sample(role, provider.timed_snapshot());
                return Ok(());
            }
        } else {
            converged_at = None;
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "{role} timed out waiting for peer, tempo, phase, and transport convergence; last snapshot: {snapshot:?}"
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

fn parse_required<T>(arguments: &[String], index: usize, label: &str) -> Result<T, Box<dyn Error>>
where
    T: std::str::FromStr,
    T::Err: Error + 'static,
{
    arguments
        .get(index)
        .ok_or_else(|| format!("peer mode requires {label}"))?
        .parse()
        .map_err(Into::into)
}

fn print_sample(role: &str, sample: ProviderSample) {
    let snapshot = sample.snapshot;
    println!(
        "SAMPLE {role} {} {:.12} {:.12} {:.12} {:.12} {} {}",
        snapshot.num_peers,
        snapshot.bpm,
        snapshot.beat,
        snapshot.phase,
        snapshot.quantum,
        u8::from(snapshot.is_playing),
        sample.host_time_micros
    );
}

#[derive(Clone, Debug)]
struct PeerResult {
    role: String,
    peers: usize,
    bpm: f64,
    beat: f64,
    phase: f64,
    quantum: f64,
    playing: bool,
    host_time_micros: i64,
}

impl PeerResult {
    fn parse(line: &str) -> Result<Self, Box<dyn Error>> {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 9 || fields[0] != "SAMPLE" {
            return Err(format!("invalid peer result `{line}`").into());
        }
        Ok(Self {
            role: fields[1].to_owned(),
            peers: fields[2].parse()?,
            bpm: fields[3].parse()?,
            beat: fields[4].parse()?,
            phase: fields[5].parse()?,
            quantum: fields[6].parse()?,
            playing: fields[7] == "1",
            host_time_micros: fields[8].parse()?,
        })
    }
}

fn verify_pair(
    leader: &PeerResult,
    follower: &PeerResult,
    requested_bpm: f64,
    requested_quantum: f64,
) -> Result<(), Box<dyn Error>> {
    for (expected_role, result) in [("leader", leader), ("follower", follower)] {
        if result.role != expected_role {
            return Err(
                format!("expected {expected_role} result, received {}", result.role).into(),
            );
        }
        if result.peers < 1 || !result.playing {
            return Err(
                format!("{} did not observe a playing peer: {result:?}", result.role).into(),
            );
        }
        if (result.bpm - requested_bpm).abs() > 0.05 {
            return Err(format!("{} did not converge to requested tempo", result.role).into());
        }
        if (result.quantum - requested_quantum).abs() > f64::EPSILON {
            return Err(format!("{} did not retain requested quantum", result.role).into());
        }
        let local_phase = result.beat.rem_euclid(result.quantum);
        if circular_distance(local_phase, result.phase, result.quantum) > 0.000_001 {
            return Err(format!("{} reported incoherent beat and phase", result.role).into());
        }
    }
    if (leader.bpm - follower.bpm).abs() > 0.05 {
        return Err("peer tempos differ after convergence".into());
    }
    let phase_error = common_phase_error(leader, follower);
    if phase_error > PHASE_TOLERANCE_BEATS {
        return Err(format!(
            "peer phases differ by {phase_error:.6} beats at a common Link host time"
        )
        .into());
    }
    Ok(())
}

fn common_phase_error(left: &PeerResult, right: &PeerResult) -> f64 {
    let common_time = left.host_time_micros.max(right.host_time_micros);
    let left_phase = extrapolated_phase(left, common_time);
    let right_phase = extrapolated_phase(right, common_time);
    circular_distance(left_phase, right_phase, left.quantum)
}

fn extrapolated_phase(result: &PeerResult, host_time_micros: i64) -> f64 {
    let elapsed_micros = host_time_micros.saturating_sub(result.host_time_micros);
    let elapsed_beats = elapsed_micros as f64 * result.bpm / 60_000_000.0;
    (result.phase + elapsed_beats).rem_euclid(result.quantum)
}

fn circular_distance(left: f64, right: f64, quantum: f64) -> f64 {
    let direct = (left - right).abs();
    direct.min((quantum - direct).abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_parser_and_common_time_phase_comparison_are_deterministic() {
        let leader = PeerResult::parse("SAMPLE leader 1 120 4 0 4 1 1000000").unwrap();
        let follower = PeerResult::parse("SAMPLE follower 1 120 4.01 0.01 4 1 1005000").unwrap();
        verify_pair(&leader, &follower, 120.0, 4.0).unwrap();
        assert!(common_phase_error(&leader, &follower) < 0.000_001);
    }

    #[test]
    fn phase_comparison_rejects_unsynchronized_peers() {
        let leader = PeerResult::parse("SAMPLE leader 1 120 4 0 4 1 1000000").unwrap();
        let follower = PeerResult::parse("SAMPLE follower 1 120 4.5 0.5 4 1 1000000").unwrap();
        let error = verify_pair(&leader, &follower, 120.0, 4.0).unwrap_err();
        assert!(error.to_string().contains("phases differ"));
    }

    #[test]
    fn invalid_result_shape_is_rejected() {
        let error = PeerResult::parse("PASS maybe").unwrap_err();
        assert!(error.to_string().contains("invalid peer result"));
    }

    #[test]
    fn io_error_converts_for_main_result_type() {
        let value: Result<(), Box<dyn Error>> = Err(std::io::Error::other("test").into());
        assert!(value.is_err());
    }
}
