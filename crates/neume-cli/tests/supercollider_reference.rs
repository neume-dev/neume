//! Deterministic acceptance checks for the SuperCollider 3.14.1 application edge.
//!
//! The executable integration requires `sclang` and `scsynth`. These tests
//! check the repository-owned contract without pretending to execute missing
//! external binaries.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use neume_bus::{EndpointAccess, EndpointPath, EndpointValueKind};
use neume_live::{
    EndpointOwnerFacts, EndpointPublication, OscQueryServer, OscQueryServerConfig,
    project_endpoint_namespace,
};
use neume_project::{ContentKind, generate_lock, load_lock, load_specification, verify_lock};
use neume_rt::rosc::{OscPacket, OscType, decoder};
use neume_rt::{AudioDeviceCatalog, OscSink};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AdapterProfile {
    schema_version: u32,
    integration_id: String,
    supercollider_contract: SuperColliderContract,
    commands: Commands,
    network: Network,
    discovery: Discovery,
    server: ServerPolicy,
    voices: Vec<VoiceRoute>,
    supercollider_to_neume: Vec<ControlRoute>,
    tuning_policy: TuningPolicy,
    gesture_policy: GesturePolicy,
    latency: LatencyPolicy,
    lifecycle: Lifecycle,
    unsupported: Vec<Unsupported>,
    artifacts: Artifacts,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SuperColliderContract {
    distribution: String,
    version: String,
    source_url: String,
    source_tag: String,
    source_commit: String,
    verification: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Commands {
    start: String,
    attach: String,
    external_server: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Network {
    neume_osc_input: String,
    neume_oscquery_http: String,
    sclang_event_input: String,
    scsynth_server: String,
    transport: String,
    loopback_only: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Discovery {
    protocol: String,
    host_info_url: String,
    namespace_url: String,
    identity_policy: String,
    supercollider_strategy: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ServerPolicy {
    mode_argument_default: String,
    supported_modes: Vec<String>,
    protocol: String,
    block_size_frames: u32,
    input_bus_channels: u32,
    output_bus_channels: u32,
    max_logins: u32,
    client_id: u32,
    group_id: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VoiceRoute {
    voice: String,
    source_bus: String,
    osc_path: String,
    synthdef: String,
    node_id: u32,
    group_id: u32,
    frequency_hz: f64,
    pitch: String,
    gain: f64,
    pan: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlRoute {
    control: String,
    endpoint_path: String,
    osc_type_tags: String,
    access: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TuningPolicy {
    system: String,
    reference: String,
    realization: String,
    agreement_rule: String,
    mismatch_policy: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GesturePolicy {
    input: String,
    note_on: String,
    note_off: String,
    pitch_change: String,
    continuous_articulation: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LatencyPolicy {
    neume_to_sclang: String,
    sclang_to_scsynth_seconds: f64,
    scsynth_bundle_policy: String,
    server_block_frames: u32,
    measurement_policy: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lifecycle {
    start: String,
    attach: String,
    server_restart_start_mode: String,
    server_restart_attach_mode: String,
    neume_restart: String,
    shutdown: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Unsupported {
    dimension: String,
    status: String,
    reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifacts {
    support_code: String,
    support_code_sha256: String,
    score: String,
    score_sha256: String,
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("neume-live is directly under the workspace crates directory")
        .to_owned()
}

fn integration_root() -> PathBuf {
    workspace_root().join("examples/integrations/supercollider")
}

fn load_profile() -> AdapterProfile {
    let source = std::fs::read_to_string(integration_root().join("adapter/profile.json"))
        .expect("SuperCollider profile is readable");
    serde_json::from_str(&source).expect("SuperCollider profile follows its closed schema")
}

fn sha256(path: &Path) -> String {
    let bytes = std::fs::read(path).expect("artifact is readable");
    format!("{:x}", Sha256::digest(bytes))
}

fn parse_address(source: &str) -> SocketAddr {
    let address: SocketAddr = source.parse().expect("checked address is a socket address");
    assert!(
        address.ip().is_loopback(),
        "reference edge stays on loopback"
    );
    assert_ne!(address.port(), 0, "reference edge uses a fixed port");
    address
}

fn empty_catalog() -> AudioDeviceCatalog {
    AudioDeviceCatalog {
        schema_version: neume_rt::AUDIO_DEVICE_CATALOG_SCHEMA_VERSION,
        devices: Vec::new(),
        issues: Vec::new(),
    }
}

fn http_get(address: SocketAddr, target: &str) -> serde_json::Value {
    let mut stream = TcpStream::connect(address).expect("OSCQuery client connects");
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    )
    .expect("OSCQuery request writes");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("OSCQuery response reads");
    let (headers, body) = response
        .split_once("\r\n\r\n")
        .expect("OSCQuery response has a header boundary");
    assert!(headers.starts_with("HTTP/1.1 200 OK"), "{headers}");
    serde_json::from_str(body).expect("OSCQuery response body is JSON")
}

fn midi_frequency(midi_note: f64) -> f64 {
    440.0 * 2.0_f64.powf((midi_note - 69.0) / 12.0)
}

#[test]
fn checked_project_locks_the_score_and_adapter_directory() {
    let root = integration_root();
    let specification_path = root.join("project.neume-spec.toml");
    let lock_path = root.join("project.neume-lock.json");
    let specification = load_specification(&specification_path).expect("project specification");
    assert_eq!(specification.module_roots.len(), 1);
    assert_eq!(specification.adapters.len(), 1);
    assert_eq!(specification.adapters[0].id, "supercollider-3.14.1");
    assert_eq!(specification.adapters[0].permissions, ["network_loopback"]);

    let checked = load_lock(&lock_path).expect("checked project lock");
    verify_lock(&specification_path, &checked).expect("checked lock matches all local bytes");
    assert_eq!(generate_lock(&specification_path).unwrap(), checked);
    assert_eq!(
        checked.module_roots[0].content_kind.value,
        ContentKind::File
    );
    assert_eq!(
        checked.adapters[0].content_kind.value,
        ContentKind::Directory
    );
    assert_eq!(
        checked.module_roots[0].content_sha256.value,
        sha256(&root.join("score.neu"))
    );
}

#[test]
fn profile_names_exact_release_server_policy_and_artifacts() {
    let profile = load_profile();
    assert_eq!(profile.schema_version, 1);
    assert_eq!(profile.integration_id, "supercollider-3.14.1");
    let contract = &profile.supercollider_contract;
    assert_eq!(contract.distribution, "SuperCollider");
    assert_eq!(contract.version, "3.14.1");
    assert_eq!(
        contract.source_url,
        "https://github.com/supercollider/supercollider.git"
    );
    assert_eq!(contract.source_tag, "Version-3.14.1");
    assert_eq!(
        contract.source_commit,
        "426edf6d8742e1cc3bd85b51ca0c4e595d37a903"
    );
    assert_eq!(contract.verification, "official_release_pinned");

    assert!(profile.commands.start.ends_with(".scd start"));
    assert!(profile.commands.attach.ends_with(".scd attach"));
    assert!(
        profile
            .commands
            .external_server
            .starts_with("scsynth -u 57111")
    );
    assert_eq!(profile.network.transport, "udp");
    assert!(profile.network.loopback_only);
    assert_eq!(profile.server.mode_argument_default, "start");
    assert_eq!(profile.server.supported_modes, ["start", "attach"]);
    assert_eq!(profile.server.protocol, "udp");
    assert_eq!(profile.server.block_size_frames, 64);
    assert_eq!(profile.server.input_bus_channels, 0);
    assert_eq!(profile.server.output_bus_channels, 2);
    assert_eq!(profile.server.max_logins, 1);
    assert_eq!(profile.server.client_id, 0);
    assert_eq!(profile.server.group_id, 2000);

    let root = integration_root();
    assert_eq!(
        sha256(&root.join("adapter").join(&profile.artifacts.support_code)),
        profile.artifacts.support_code_sha256
    );
    assert_eq!(profile.artifacts.score, "../score.neu");
    assert_eq!(
        sha256(&root.join("score.neu")),
        profile.artifacts.score_sha256
    );
}

#[test]
fn score_lowering_matches_every_explicit_synth_node_and_tuning_route() {
    let profile = load_profile();
    let score =
        std::fs::read_to_string(integration_root().join("score.neu")).expect("score is readable");
    let program = neume_dsl::parse(&score).expect("score parses");
    let session = neume_live::from_program(&program, "SuperCollider mapping acceptance")
        .expect("score lowers to one session");
    let event_address = parse_address(&profile.network.sclang_event_input);

    assert_eq!(profile.voices.len(), 3);
    let expected = [
        (
            "sc_bass",
            "sc_bass_events",
            "/neume/sc/bass",
            "neumeBass",
            2101,
            48.0,
        ),
        (
            "sc_bell",
            "sc_bell_events",
            "/neume/sc/bell",
            "neumeBell",
            2102,
            55.0,
        ),
        (
            "sc_air",
            "sc_air_events",
            "/neume/sc/air",
            "neumeAir",
            2103,
            64.0,
        ),
    ];
    let support =
        std::fs::read_to_string(integration_root().join("adapter/neume-supercollider.scd"))
            .expect("support code is readable");
    let mut node_ids = BTreeSet::new();
    for (route, (voice, bus, path, synthdef, node_id, midi)) in profile.voices.iter().zip(expected)
    {
        assert_eq!(route.voice, voice);
        assert_eq!(route.source_bus, bus);
        assert_eq!(route.osc_path, path);
        assert_eq!(route.synthdef, synthdef);
        assert_eq!(route.node_id, node_id);
        assert_eq!(route.group_id, profile.server.group_id);
        assert!(node_ids.insert(route.node_id));
        assert!((route.frequency_hz - midi_frequency(midi)).abs() < 0.000_001);
        assert!((0.0..=1.0).contains(&route.gain));
        assert!((-1.0..=1.0).contains(&route.pan));
        assert!(!route.pitch.is_empty());

        let track = session
            .tracks
            .iter()
            .find(|track| track.name == route.voice)
            .expect("profile voice is a lowered track");
        assert_eq!(
            track.output.as_str(),
            format!("osc:{event_address}{}", route.osc_path)
        );
        for literal in [
            route.osc_path.clone(),
            format!("\\{}", route.synthdef),
            route.node_id.to_string(),
            route.frequency_hz.to_string(),
        ] {
            assert!(
                support.contains(&literal),
                "support code is missing `{literal}`"
            );
        }
    }
    assert_eq!(node_ids.len(), 3);
}

#[test]
fn canonical_controls_are_owner_projected_and_published_once() {
    let profile = load_profile();
    let score = std::fs::read_to_string(integration_root().join("score.neu")).unwrap();
    let program = neume_dsl::parse(&score).unwrap();
    let session = neume_live::from_program(&program, "SuperCollider controls").unwrap();
    let catalog = empty_catalog();
    let namespace = project_endpoint_namespace(&EndpointOwnerFacts {
        session: &session,
        typed_buses: &[],
        plugin_parameters: &[],
        resolved_devices: &[],
        program: &program,
        audio_catalog: &catalog,
    })
    .expect("owner facts project to endpoints");

    let expected_controls = ["play", "stop", "bpm", "cutoff_hz", "pan"];
    assert_eq!(
        profile
            .supercollider_to_neume
            .iter()
            .map(|route| route.control.as_str())
            .collect::<Vec<_>>(),
        expected_controls
    );
    let mut paths = BTreeSet::new();
    for route in &profile.supercollider_to_neume {
        let path = EndpointPath::from_str(&route.endpoint_path).expect("canonical endpoint path");
        assert!(
            paths.insert(path.clone()),
            "mapped endpoint identity is unique"
        );
        let descriptor = namespace
            .get(&path)
            .expect("endpoint comes from owner projection");
        let kind = if route.osc_type_tags.is_empty() {
            EndpointValueKind::Trigger
        } else {
            assert_eq!(route.osc_type_tags, "f");
            EndpointValueKind::Float
        };
        assert_eq!(descriptor.value_kind(), &kind);
        let access = match route.access.as_str() {
            "write_only" => EndpointAccess::WriteOnly,
            "read_write" => EndpointAccess::ReadWrite,
            other => panic!("unknown profile access `{other}`"),
        };
        assert_eq!(descriptor.access(), access);
    }

    let osc_input = parse_address(&profile.network.neume_osc_input);
    let oscquery = parse_address(&profile.network.neume_oscquery_http);
    assert_eq!(profile.discovery.protocol, "OSCQuery 1.0");
    assert_eq!(
        profile.discovery.host_info_url,
        format!("http://{oscquery}/?HOST_INFO")
    );
    assert_eq!(
        profile.discovery.namespace_url,
        format!("http://{oscquery}/")
    );
    assert_eq!(
        profile.discovery.identity_policy,
        "canonical_owner_paths_only"
    );
    assert_eq!(profile.discovery.supercollider_strategy, "checked_profile");

    let publication = Arc::new(EndpointPublication::new(namespace));
    let server = OscQueryServer::bind(
        &publication,
        OscQueryServerConfig {
            osc_address: osc_input,
            ..OscQueryServerConfig::default()
        },
    )
    .expect("OSCQuery binds for the checked projection");
    let host_info = http_get(server.local_addr(), "/?HOST_INFO");
    assert_eq!(host_info["OSC_PORT"], u64::from(osc_input.port()));
    for route in &profile.supercollider_to_neume {
        let metadata = http_get(server.local_addr(), &route.endpoint_path);
        assert_eq!(metadata["TYPE"], route.osc_type_tags);
        let access = if route.access == "write_only" { 2 } else { 3 };
        assert_eq!(metadata["ACCESS"], access);
    }
}

#[test]
fn support_code_composes_server_lifecycle_latency_and_existing_osc_contract() {
    let profile = load_profile();
    let source =
        std::fs::read_to_string(integration_root().join("adapter/neume-supercollider.scd"))
            .expect("support code is readable");
    for required in [
        "Main.version != requiredVersion",
        "Server.remote(",
        "server.startAliveThread(0)",
        "server.waitForBoot",
        "server.doWhenBooted",
        "ServerBoot.add",
        "ServerQuit.add",
        "statusWatcher.notified = false",
        "if(server.unresponsive",
        "server.sendBundle(",
        "\\s_new",
        "\\n_set",
        "thisProcess.openUDPPort",
        "OSCdef(",
        "Dropped Neume event",
        "Attach mode does not restart a server it does not own",
        "~neume[\\reconnect].value",
        "~neume[\\shuttingDown] = true",
        "~neume[\\shutdown]",
    ] {
        assert!(
            source.contains(required),
            "support code is missing `{required}`"
        );
    }
    for route in &profile.supercollider_to_neume {
        assert!(source.contains(&format!("\"{}\"", route.endpoint_path)));
    }
    assert!(source.contains(profile.network.neume_osc_input.split(':').next().unwrap()));
    assert!(
        source.contains(
            &parse_address(&profile.network.sclang_event_input)
                .port()
                .to_string()
        )
    );
    assert!(
        source.contains(
            &parse_address(&profile.network.scsynth_server)
                .port()
                .to_string()
        )
    );

    assert_eq!(profile.tuning_policy.system, "12-EDO");
    assert_eq!(profile.tuning_policy.reference, "A4=440Hz");
    assert_eq!(
        profile.tuning_policy.realization,
        "fixed_frequency_per_profile_voice"
    );
    assert!(
        profile
            .tuning_policy
            .agreement_rule
            .contains("profile_pitch")
    );
    assert_eq!(
        profile.tuning_policy.mismatch_policy,
        "reject_in_acceptance_test"
    );
    assert_eq!(profile.gesture_policy.input, "normalized_velocity_gate");
    assert!(profile.gesture_policy.note_on.contains("gate_one"));
    assert!(profile.gesture_policy.note_off.contains("gate_zero"));
    assert_eq!(profile.gesture_policy.pitch_change, "not_represented");
    assert_eq!(
        profile.gesture_policy.continuous_articulation,
        "not_represented"
    );
    assert_eq!(
        profile.latency.neume_to_sclang,
        "immediate_udp_without_timetag"
    );
    assert!((profile.latency.sclang_to_scsynth_seconds - 0.050).abs() < f64::EPSILON);
    assert_eq!(
        profile.latency.scsynth_bundle_policy,
        "consistent_server_sendBundle_latency"
    );
    assert_eq!(
        profile.latency.server_block_frames,
        profile.server.block_size_frames
    );
    assert!(
        profile
            .latency
            .measurement_policy
            .contains("not_unmeasured_round_trip")
    );
}

#[test]
fn lifecycle_and_losses_are_explicit() {
    let profile = load_profile();
    assert!(profile.lifecycle.start.contains("owns"));
    assert!(profile.lifecycle.attach.contains("never quits"));
    assert!(
        profile
            .lifecycle
            .server_restart_start_mode
            .contains("ServerQuit")
    );
    assert!(
        profile
            .lifecycle
            .server_restart_start_mode
            .contains("reconnect")
    );
    assert!(
        profile
            .lifecycle
            .server_restart_attach_mode
            .contains("reported lost")
    );
    assert!(
        profile
            .lifecycle
            .server_restart_attach_mode
            .contains("fresh registration")
    );
    assert!(
        profile
            .lifecycle
            .neume_restart
            .contains("fixed loopback ports")
    );
    assert!(profile.lifecycle.shutdown.contains("only in start mode"));

    let dimensions = profile
        .unsupported
        .iter()
        .map(|entry| entry.dimension.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        dimensions,
        BTreeSet::from([
            "event_pitch",
            "event_timetag",
            "server_value_reflection",
            "tuning_identity",
        ])
    );
    for entry in &profile.unsupported {
        assert_eq!(entry.status, "not_represented");
        assert!(!entry.reason.trim().is_empty());
    }
}

#[test]
fn existing_osc_sink_emits_every_checked_supercollider_event_shape() {
    let profile = load_profile();
    let receiver = UdpSocket::bind("127.0.0.1:0").expect("loopback receiver binds");
    receiver
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("receiver timeout configures");
    let sink = OscSink::open("127.0.0.1:0", &receiver.local_addr().unwrap().to_string())
        .expect("existing OSC sink opens");

    for route in &profile.voices {
        sink.send_float(&route.osc_path, 0.625)
            .expect("checked event enters existing bounded OSC worker");
        let mut bytes = [0_u8; 256];
        let (length, _) = receiver.recv_from(&mut bytes).expect("OSC event arrives");
        let (remaining, packet) = decoder::decode_udp(&bytes[..length]).expect("OSC event decodes");
        assert!(remaining.is_empty());
        let OscPacket::Message(message) = packet else {
            panic!("checked event is one OSC message");
        };
        assert_eq!(message.addr, route.osc_path);
        assert_eq!(message.args.len(), 1);
        let OscType::Float(value) = message.args[0] else {
            panic!("checked event carries one OSC float");
        };
        assert!((value - 0.625).abs() < f32::EPSILON);
    }
}
