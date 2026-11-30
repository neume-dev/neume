//! Deterministic acceptance checks for the Pure Data vanilla reference edge.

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
use neume_rt::rosc::{OscPacket, OscType, decoder};
use neume_rt::{AudioDeviceCatalog, OscSink};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    schema_version: u32,
    integration_id: String,
    pd_contract: PdContract,
    network: Network,
    discovery: Discovery,
    neume_to_pd: Vec<EventRoute>,
    pd_to_neume: Vec<ControlRoute>,
    unsupported: Vec<Unsupported>,
    lifecycle: Lifecycle,
    artifacts: Artifacts,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PdContract {
    distribution: String,
    version: String,
    source_url: String,
    source_commit: String,
    verification: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Network {
    neume_osc_input: String,
    neume_oscquery_http: String,
    pd_event_input: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Discovery {
    protocol: String,
    host_info_url: String,
    namespace_url: String,
    identity_policy: String,
    pd_strategy: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EventRoute {
    osc_path: String,
    source_bus: String,
    pd_route: Vec<String>,
    arguments: Vec<EventArgument>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EventArgument {
    osc_type: String,
    semantic: String,
    minimum: f64,
    maximum: f64,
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
struct Unsupported {
    dimension: String,
    status: String,
    reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lifecycle {
    pd_restart: String,
    neume_restart: String,
    health_evidence: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifacts {
    patch: String,
    patch_sha256: String,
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
    workspace_root().join("examples/integrations/pure-data")
}

fn load_mapping() -> Mapping {
    let source = std::fs::read_to_string(integration_root().join("mapping.json"))
        .expect("Pure Data mapping is readable");
    serde_json::from_str(&source).expect("Pure Data mapping follows its closed schema")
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

#[test]
fn checked_mapping_matches_owner_projection_and_oscquery() {
    let mapping = load_mapping();
    assert_eq!(mapping.schema_version, 1);
    assert_eq!(mapping.integration_id, "pure-data-vanilla");
    assert_eq!(mapping.pd_contract.distribution, "Pure Data vanilla");
    assert_eq!(mapping.pd_contract.version, "0.56-5");
    assert_eq!(
        mapping.pd_contract.source_url,
        "https://github.com/pure-data/pure-data.git"
    );
    assert_eq!(
        mapping.pd_contract.source_commit,
        "f009fd8d7b537e209e09898d487fdf1bf547da2b"
    );
    assert_eq!(
        mapping.pd_contract.verification,
        "exact_source_build_loaded_patch_headlessly"
    );

    let osc_input = parse_address(&mapping.network.neume_osc_input);
    let oscquery = parse_address(&mapping.network.neume_oscquery_http);
    let pd_input = parse_address(&mapping.network.pd_event_input);
    assert_eq!(mapping.discovery.protocol, "OSCQuery 1.0");
    assert_eq!(
        mapping.discovery.host_info_url,
        format!("http://{oscquery}/?HOST_INFO")
    );
    assert_eq!(
        mapping.discovery.namespace_url,
        format!("http://{oscquery}/")
    );
    assert_eq!(
        mapping.discovery.identity_policy,
        "canonical_owner_paths_only"
    );
    assert_eq!(mapping.discovery.pd_strategy, "checked_mapping");

    let score_source = std::fs::read_to_string(integration_root().join("score.neu"))
        .expect("Pure Data score is readable");
    let program = neume_dsl::parse(&score_source).expect("Pure Data score parses");
    let session = neume_live::from_program(&program, "Pure Data mapping acceptance")
        .expect("Pure Data score lowers to one session");

    assert_eq!(mapping.neume_to_pd.len(), 1);
    let event_route = &mapping.neume_to_pd[0];
    assert_eq!(event_route.source_bus, "pd_events");
    assert_eq!(event_route.pd_route.join("/"), "neume/events/pulse");
    assert_eq!(
        format!("/{}", event_route.pd_route.join("/")),
        event_route.osc_path
    );
    assert_eq!(event_route.arguments.len(), 1);
    let gate = &event_route.arguments[0];
    assert_eq!(gate.osc_type, "f");
    assert_eq!(gate.semantic, "normalized_velocity_gate");
    assert_eq!((gate.minimum, gate.maximum), (0.0, 1.0));
    let expected_output = format!("osc:{pd_input}{}", event_route.osc_path);
    assert!(
        session
            .tracks
            .iter()
            .any(|track| track.output.as_str() == expected_output),
        "score and checked event mapping diverged"
    );

    let catalog = empty_catalog();
    let namespace = project_endpoint_namespace(&EndpointOwnerFacts {
        session: &session,
        typed_buses: &[],
        plugin_parameters: &[],
        resolved_devices: &[],
        program: &program,
        audio_catalog: &catalog,
    })
    .expect("score owner facts project to endpoint metadata");

    let expected_controls = ["play", "stop", "bpm", "cutoff_hz", "pan"];
    assert_eq!(
        mapping
            .pd_to_neume
            .iter()
            .map(|route| route.control.as_str())
            .collect::<Vec<_>>(),
        expected_controls
    );
    let mut paths = BTreeSet::new();
    for route in &mapping.pd_to_neume {
        let path = EndpointPath::from_str(&route.endpoint_path)
            .expect("mapping uses canonical endpoint identity");
        assert!(paths.insert(path.clone()), "control endpoint is unique");
        let descriptor = namespace
            .get(&path)
            .expect("mapped endpoint comes from current owner projection");
        let expected_kind = if route.osc_type_tags.is_empty() {
            EndpointValueKind::Trigger
        } else {
            assert_eq!(route.osc_type_tags, "f");
            EndpointValueKind::Float
        };
        assert_eq!(descriptor.value_kind(), &expected_kind);
        let expected_access = match route.access.as_str() {
            "write_only" => EndpointAccess::WriteOnly,
            "read_write" => EndpointAccess::ReadWrite,
            other => panic!("unknown mapping access `{other}`"),
        };
        assert_eq!(descriptor.access(), expected_access);
    }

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
    for route in &mapping.pd_to_neume {
        let metadata = http_get(server.local_addr(), &route.endpoint_path);
        assert_eq!(metadata["TYPE"], route.osc_type_tags);
        let expected_access = if route.access == "write_only" { 2 } else { 3 };
        assert_eq!(metadata["ACCESS"], expected_access);
    }
}

#[test]
fn patch_is_vanilla_readable_and_artifact_locked() {
    let mapping = load_mapping();
    let patch_path = integration_root().join(&mapping.artifacts.patch);
    let score_path = integration_root().join(&mapping.artifacts.score);
    assert_eq!(sha256(&patch_path), mapping.artifacts.patch_sha256);
    assert_eq!(sha256(&score_path), mapping.artifacts.score_sha256);

    let patch = std::fs::read_to_string(&patch_path).expect("Pd patch is UTF-8 text");
    assert!(patch.starts_with("#N canvas "));
    assert!(patch.ends_with('\n'));
    for required in [
        "netreceive -u -b 9011",
        "netsend -u -b",
        "oscparse",
        "oscformat transport play",
        "oscformat transport stop",
        "oscformat transport bpm",
        "oscformat synths neume_voice cutoff",
        "oscformat tracks neume_voice pan",
        "route neume",
        "route events",
        "route pulse",
        "line~",
        "dac~",
        "Pitch is fixed here",
        "bundle timing and tuning data are explicitly unsupported",
    ] {
        assert!(patch.contains(required), "patch is missing `{required}`");
    }
    assert!(!patch.contains("declare -lib"));

    let allowed_objects = BTreeSet::from([
        "*~",
        ">",
        "bng",
        "clip",
        "dac~",
        "line~",
        "list",
        "loadbang",
        "netreceive",
        "netsend",
        "oscformat",
        "oscparse",
        "osc~",
        "pack",
        "route",
        "tgl",
        "unpack",
    ]);
    let mut node_count = 0_usize;
    for line in patch.lines() {
        if line.starts_with("#X connect ") {
            let fields = line
                .trim_end_matches(';')
                .split_whitespace()
                .collect::<Vec<_>>();
            let source = fields[2].parse::<usize>().expect("connection source index");
            let target = fields[4].parse::<usize>().expect("connection target index");
            assert!(source < node_count, "connection source exists before use");
            assert!(
                target < node_count,
                "connection target stays inside the patch graph"
            );
        } else if line.starts_with("#X ") {
            if line.starts_with("#X obj ") {
                let object = line
                    .split_whitespace()
                    .nth(4)
                    .expect("object line has a class")
                    .trim_end_matches(';');
                assert!(
                    allowed_objects.contains(object),
                    "`{object}` is not in the vanilla object allow list"
                );
            }
            node_count += 1;
        }
    }
    assert_eq!(node_count, 44, "patch graph node count is stable");

    let dimensions = mapping
        .unsupported
        .iter()
        .map(|entry| entry.dimension.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        dimensions,
        BTreeSet::from(["event_pitch", "timing", "tuning"])
    );
    for entry in &mapping.unsupported {
        assert_eq!(entry.status, "not_represented");
        assert!(!entry.reason.trim().is_empty());
    }
    assert!(mapping.lifecycle.pd_restart.contains("9011"));
    assert!(mapping.lifecycle.neume_restart.contains("fixed ports"));
    assert!(mapping.lifecycle.health_evidence.contains("OSCQuery"));
}

#[test]
fn existing_osc_sink_emits_the_checked_pd_event_shape() {
    let mapping = load_mapping();
    let route = &mapping.neume_to_pd[0];
    let receiver = UdpSocket::bind("127.0.0.1:0").expect("loopback receiver binds");
    receiver
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("receiver timeout configures");
    let sink = OscSink::open("127.0.0.1:0", &receiver.local_addr().unwrap().to_string())
        .expect("existing OSC sink opens");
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
