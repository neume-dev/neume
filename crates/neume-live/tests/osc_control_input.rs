//! Assembled acceptance proof for shared OSCQuery discovery and OSC control.

use std::io::{Read, Write};
use std::net::{TcpStream, UdpSocket};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neume_bus::{EndpointNamespace, EndpointPath};
use neume_live::builtin_synth_host::BuiltinSynthHost;
use neume_live::{
    EndpointOwnerFacts, EndpointPublication, LivePlugins, LiveRuntime, OscControlInput,
    OscControlInputConfig, OscQueryServer, OscQueryServerConfig, PluginParameterOwner,
    RuntimeOptions, Session, Track, project_endpoint_namespace,
};
use neume_rt::plugin_host::PluginHost;
use neume_rt::rosc::{OscBundle, OscMessage, OscPacket, OscTime, OscType, encoder};
use neume_rt::{
    AUDIO_PROFILE_SCHEMA_VERSION, AudioBufferRange, AudioDeviceFallback, AudioDeviceIdentity,
    AudioDirection, AudioFallbackPolicy, AudioInputFallback, AudioProfile, AudioSampleFormat,
    AudioStreamRequest, BufferSizeFallback, ChannelFallback, SampleFormatFallback,
    SampleRateFallback, enumerate_audio_devices,
};

const NTP_UNIX_EPOCH_OFFSET_SECONDS: u64 = 2_208_988_800;

fn http_get(address: std::net::SocketAddr, target: &str) -> (String, serde_json::Value) {
    let mut stream = TcpStream::connect(address).expect("OSCQuery HTTP client connects");
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    )
    .expect("OSCQuery request writes");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("OSCQuery response reads");
    let (_, body) = response
        .split_once("\r\n\r\n")
        .expect("OSCQuery response has a header boundary");
    let json = if body.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_str(body).expect("OSCQuery response is JSON")
    };
    (response, json)
}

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
        addr: "/tracks/live%20lead/mute".to_owned(),
        args: vec![OscType::Bool(muted)],
    })
}

fn float_message(path: &str, value: f64) -> OscPacket {
    OscPacket::Message(OscMessage {
        addr: path.to_owned(),
        args: vec![OscType::Double(value)],
    })
}

fn trigger_message(path: &str) -> OscPacket {
    OscPacket::Message(OscMessage {
        addr: path.to_owned(),
        args: Vec::new(),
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
fn discovered_metadata_and_osc_writes_share_one_atomic_endpoint_revision() {
    let Some(audio_profile) = available_output_profile() else {
        eprintln!("skipping OSC live acceptance test because no persistent stereo output exists");
        return;
    };
    let mut session = Session::new("OSCQuery and OSC control acceptance");
    let mut track = Track::midi("live lead", 0);
    track.output = "synth:soft_lead".into();
    track.midi_channel = 2;
    session.add_track(track);
    let owner_session = session.clone();
    let host = BuiltinSynthHost::new("soft_lead", 2).expect("registered built-in synth preset");
    let parameters = host.params();
    let cutoff = parameters
        .iter()
        .find(|parameter| parameter.name == "cutoff")
        .expect("built-in host exposes cutoff")
        .clone();
    let plugins = LivePlugins {
        instruments: vec![Some(Box::new(host))],
        param_mappings: Vec::new(),
        drum_mod_mappings: Vec::new(),
        plugin_instances: Vec::new(),
        diagnostics: Vec::new(),
    };
    let runtime = match LiveRuntime::start_with_plugins(
        session,
        plugins,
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
    let plugin_parameters = [PluginParameterOwner {
        track_name: "live lead",
        parameters: &parameters,
    }];
    let empty_catalog = neume_rt::AudioDeviceCatalog {
        schema_version: neume_rt::AUDIO_DEVICE_CATALOG_SCHEMA_VERSION,
        devices: Vec::new(),
        issues: Vec::new(),
    };
    let namespace = project_endpoint_namespace(&EndpointOwnerFacts {
        session: &owner_session,
        typed_buses: &[],
        plugin_parameters: &plugin_parameters,
        resolved_devices: &[],
        program: &program,
        audio_catalog: &empty_catalog,
    })
    .expect("transport endpoints project");
    let publication = Arc::new(EndpointPublication::new(namespace));
    let input = OscControlInput::bind(
        Arc::clone(&runtime),
        Arc::clone(&publication),
        OscControlInputConfig::default(),
    )
    .expect("loopback OSC control input binds");
    let discovery = OscQueryServer::bind(
        &publication,
        OscQueryServerConfig {
            osc_address: input.local_addr(),
            ..OscQueryServerConfig::default()
        },
    )
    .expect("loopback OSCQuery HTTP edge binds");
    let sender = UdpSocket::bind("127.0.0.1:0").expect("loopback sender binds");

    let (_, host_info) = http_get(discovery.local_addr(), "/?HOST_INFO");
    assert_eq!(
        host_info["OSC_PORT"],
        serde_json::json!(input.local_addr().port())
    );
    let extensions = host_info["EXTENSIONS"]
        .as_object()
        .expect("HOST_INFO extensions are an object");
    assert!(!extensions.contains_key("VALUE"));
    assert!(!extensions.contains_key("LISTEN"));
    assert!(!extensions.contains_key("PATH_CHANGED"));

    let mapped_path = "/synths/live%20lead/cutoff";
    let (_, mapped_metadata) = http_get(discovery.local_addr(), mapped_path);
    assert_eq!(mapped_metadata["TYPE"], "f");
    assert_eq!(mapped_metadata["ACCESS"], 3);
    assert_eq!(mapped_metadata["RANGE"][0]["MIN"], f64::from(cutoff.min));
    assert_eq!(mapped_metadata["RANGE"][0]["MAX"], f64::from(cutoff.max));

    let plugin_path = format!("/plugins/live%20lead/{}", cutoff.id);
    let (_, plugin_metadata) = http_get(discovery.local_addr(), &plugin_path);
    assert_eq!(plugin_metadata["TYPE"], "f");
    assert_eq!(plugin_metadata["ACCESS"], 3);
    assert_eq!(plugin_metadata["RANGE"][0]["MIN"], f64::from(cutoff.min));
    assert_eq!(plugin_metadata["RANGE"][0]["MAX"], f64::from(cutoff.max));

    let (_, play_metadata) = http_get(discovery.local_addr(), "/transport/play");
    assert_eq!(play_metadata["TYPE"], "");
    assert_eq!(play_metadata["ACCESS"], 2);

    send_packet(
        &sender,
        input.local_addr(),
        &trigger_message("/transport/play"),
    );
    wait_until(Instant::now() + Duration::from_secs(2), || {
        runtime.snapshot().playing
    });

    send_packet(
        &sender,
        input.local_addr(),
        &float_message(mapped_path, 2_200.0),
    );
    wait_until(Instant::now() + Duration::from_secs(2), || {
        runtime.plugin_params(0).is_some_and(|parameters| {
            parameters.iter().any(|parameter| {
                parameter.id == cutoff.id && (parameter.value - 2_200.0).abs() < 0.01
            })
        })
    });

    send_packet(
        &sender,
        input.local_addr(),
        &float_message(&plugin_path, 1_800.0),
    );
    wait_until(Instant::now() + Duration::from_secs(2), || {
        runtime.plugin_params(0).is_some_and(|parameters| {
            parameters.iter().any(|parameter| {
                parameter.id == cutoff.id && (parameter.value - 1_800.0).abs() < 0.01
            })
        })
    });
    assert_eq!(input.snapshot().applied_writes, 3);

    send_packet(&sender, input.local_addr(), &bpm_message(150.0));
    wait_until(Instant::now() + Duration::from_secs(2), || {
        (runtime.snapshot().bpm - 150.0).abs() < 1.0e-9
    });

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
    assert_eq!(input.snapshot().pending_writes, 0);
    assert!(input.snapshot().last_translated_target_beat.is_some());

    let removed = EndpointPath::from_str(&plugin_path).expect("plugin path is canonical");
    let next_namespace = EndpointNamespace::new(
        publication
            .snapshot()
            .namespace()
            .endpoints()
            .iter()
            .filter(|descriptor| descriptor.path() != &removed)
            .cloned()
            .collect(),
    )
    .expect("removing one descriptor preserves namespace laws");
    publication.publish(1, next_namespace).unwrap();

    let (missing, body) = http_get(discovery.local_addr(), &plugin_path);
    assert!(missing.starts_with("HTTP/1.1 404 Not Found"));
    assert!(missing.contains("ETag: W/\"neume-1\""));
    assert_eq!(body, serde_json::Value::Null);

    let before_removed_write = input.snapshot();
    send_packet(
        &sender,
        input.local_addr(),
        &float_message(&plugin_path, 900.0),
    );
    wait_until(Instant::now() + Duration::from_secs(2), || {
        input.snapshot().unknown_endpoints > before_removed_write.unknown_endpoints
    });
    let after_removed_write = input.snapshot();
    assert_eq!(
        after_removed_write.applied_writes,
        before_removed_write.applied_writes
    );
    assert!(runtime.plugin_params(0).is_some_and(|parameters| {
        parameters
            .iter()
            .any(|parameter| parameter.id == cutoff.id && (parameter.value - 1_800.0).abs() < 0.01)
    }));
}
