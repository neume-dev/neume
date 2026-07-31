//! Assembled acceptance proof for bounded OSC control input.

use std::net::UdpSocket;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neume_live::{
    EndpointOwnerFacts, LiveRuntime, OscControlInput, OscControlInputConfig, RuntimeOptions,
    Session, Track, project_endpoint_namespace,
};
use neume_rt::rosc::{OscBundle, OscMessage, OscPacket, OscTime, OscType, encoder};
use neume_rt::{
    AUDIO_PROFILE_SCHEMA_VERSION, AudioBufferRange, AudioDeviceFallback, AudioDeviceIdentity,
    AudioDirection, AudioFallbackPolicy, AudioInputFallback, AudioProfile, AudioSampleFormat,
    AudioStreamRequest, BufferSizeFallback, ChannelFallback, SampleFormatFallback,
    SampleRateFallback, enumerate_audio_devices,
};

const NTP_UNIX_EPOCH_OFFSET_SECONDS: u64 = 2_208_988_800;

fn available_output_profile() -> Option<AudioProfile> {
    let catalog = enumerate_audio_devices();
    let (device, configuration, sample_format) = catalog.devices.iter().find_map(|device| {
        let backend_device_id = device.backend_device_id.as_ref()?;
        let (configuration, sample_format) = device.configurations.iter().find_map(|config| {
            if config.direction != AudioDirection::Output || config.channels < 2 {
                return None;
            }
            let format = match config.sample_format.as_str() {
                "f32" => AudioSampleFormat::F32,
                "i16" => AudioSampleFormat::I16,
                "u16" => AudioSampleFormat::U16,
                _ => return None,
            };
            Some((config, format))
        })?;
        Some(((device, backend_device_id), configuration, sample_format))
    })?;

    let buffer_frames = match configuration.buffer_range {
        AudioBufferRange::Range { min_frames, .. } => min_frames.max(1),
        AudioBufferRange::Unknown => 256,
    };
    Some(AudioProfile {
        schema_version: AUDIO_PROFILE_SCHEMA_VERSION,
        id: "osc_control_input_acceptance".to_owned(),
        output: AudioStreamRequest {
            device: AudioDeviceIdentity {
                backend: device.0.backend.clone(),
                backend_device_id: device.1.clone(),
            },
            sample_rate_hz: configuration.min_sample_rate_hz,
            buffer_frames,
            sample_format,
            channels: configuration.channels,
            roles: Vec::new(),
        },
        input: None,
        fallback: AudioFallbackPolicy {
            device: AudioDeviceFallback::Reject,
            sample_rate: SampleRateFallback::NearestSupported,
            buffer_size: BufferSizeFallback::BackendDefault,
            sample_format: SampleFormatFallback::FirstSupported,
            channels: ChannelFallback::SmallestSupportingRoles,
            input: AudioInputFallback::DisableInput,
        },
    })
}

fn send_packet(socket: &UdpSocket, target: std::net::SocketAddr, packet: &OscPacket) {
    let bytes = encoder::encode(packet).expect("OSC packet encodes");
    socket
        .send_to(&bytes, target)
        .expect("loopback send succeeds");
}

fn bpm_message(bpm: f64) -> OscPacket {
    OscPacket::Message(OscMessage {
        addr: "/transport/bpm".to_owned(),
        args: vec![OscType::Double(bpm)],
    })
}

fn mute_message(muted: bool) -> OscPacket {
    OscPacket::Message(OscMessage {
        addr: "/tracks/control/mute".to_owned(),
        args: vec![OscType::Bool(muted)],
    })
}

fn ntp_timetag(time: SystemTime) -> OscTime {
    let unix = time
        .duration_since(UNIX_EPOCH)
        .expect("test timetag follows the Unix epoch");
    let seconds = unix.as_secs() + NTP_UNIX_EPOCH_OFFSET_SECONDS;
    let fractional = ((u64::from(unix.subsec_nanos()) << 32) / 1_000_000_000) as u32;
    OscTime {
        seconds: u32::try_from(seconds).expect("test timetag fits the OSC era"),
        fractional,
    }
}

fn wait_until(deadline: Instant, mut condition: impl FnMut() -> bool) {
    while !condition() {
        assert!(Instant::now() < deadline, "condition did not become true");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn loopback_message_and_future_bundle_reach_the_audio_callback() {
    let Some(audio_profile) = available_output_profile() else {
        eprintln!("skipping OSC live acceptance test because no persistent stereo output exists");
        return;
    };
    let mut session = Session::new("OSC control acceptance");
    session.add_track(Track::audio("control", 0));
    let owner_session = session.clone();
    let runtime = match LiveRuntime::start(
        session,
        &RuntimeOptions {
            audio_profile: Some(audio_profile),
            enable_builtin_synth: false,
            ..RuntimeOptions::default()
        },
    ) {
        Ok(runtime) => Arc::new(runtime),
        Err(error) => {
            eprintln!("skipping OSC live acceptance test because audio could not start: {error}");
            return;
        }
    };
    let program = neume_dsl::Program::default();
    let empty_catalog = neume_rt::AudioDeviceCatalog {
        schema_version: neume_rt::AUDIO_DEVICE_CATALOG_SCHEMA_VERSION,
        devices: Vec::new(),
        issues: Vec::new(),
    };
    let namespace = project_endpoint_namespace(&EndpointOwnerFacts {
        session: &owner_session,
        typed_buses: &[],
        plugin_parameters: &[],
        resolved_devices: &[],
        program: &program,
        audio_catalog: &empty_catalog,
    })
    .expect("transport endpoints project");
    let input = OscControlInput::bind(
        Arc::clone(&runtime),
        namespace,
        OscControlInputConfig::default(),
    )
    .expect("loopback OSC control input binds");
    let sender = UdpSocket::bind("127.0.0.1:0").expect("loopback sender binds");

    let initial_blocks = runtime.snapshot().block_count;
    send_packet(&sender, input.local_addr(), &bpm_message(150.0));
    wait_until(Instant::now() + Duration::from_secs(2), || {
        let snapshot = runtime.snapshot();
        snapshot.block_count > initial_blocks && (snapshot.bpm - 150.0).abs() < 1.0e-9
    });
    assert_eq!(input.snapshot().applied_writes, 1);

    send_packet(
        &sender,
        input.local_addr(),
        &OscPacket::Bundle(OscBundle {
            timetag: OscTime {
                seconds: 0,
                fractional: 1,
            },
            content: vec![mute_message(true), mute_message(true)],
        }),
    );
    wait_until(Instant::now() + Duration::from_secs(2), || {
        input.snapshot().applied_writes == 3
    });
    wait_until(Instant::now() + Duration::from_secs(2), || {
        runtime
            .with_world(|session, _| session.tracks[0].mute)
            .unwrap_or(false)
    });

    let due = SystemTime::now() + Duration::from_millis(250);
    send_packet(
        &sender,
        input.local_addr(),
        &OscPacket::Bundle(OscBundle {
            timetag: ntp_timetag(due),
            content: vec![bpm_message(90.0)],
        }),
    );
    wait_until(Instant::now() + Duration::from_secs(1), || {
        input.snapshot().scheduled_writes == 1
    });
    assert!((runtime.snapshot().bpm - 150.0).abs() < 1.0e-9);
    assert_eq!(input.snapshot().pending_writes, 1);

    wait_until(Instant::now() + Duration::from_secs(2), || {
        (runtime.snapshot().bpm - 90.0).abs() < 1.0e-9
    });
    let snapshot = input.snapshot();
    assert_eq!(snapshot.applied_writes, 4);
    assert_eq!(snapshot.pending_writes, 0);
    assert!(snapshot.last_translated_target_beat.is_some());
}
