//! Run the checked SuperCollider application edge over Neume's existing OSC event
//! output, control input, endpoint projection, and OSCQuery publication.

use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use neume_bus::EndpointPath;
use neume_live::{
    EndpointOwnerFacts, EndpointPublication, LiveRuntime, OscControlInput, OscControlInputConfig,
    OscQueryServer, OscQueryServerConfig, RuntimeOptions, project_endpoint_namespace,
};
use neume_project::{load_lock, verify_lock};
use neume_rt::{AudioProfile, OscInputConfig, enumerate_audio_devices};
use serde::Deserialize;

const SCORE: &str = include_str!("../../../examples/integrations/supercollider/score.neu");
const PROFILE: &str =
    include_str!("../../../examples/integrations/supercollider/adapter/profile.json");

#[derive(Deserialize)]
struct AdapterProfile {
    schema_version: u32,
    integration_id: String,
    supercollider_contract: SuperColliderContract,
    commands: Commands,
    network: Network,
    voices: Vec<VoiceRoute>,
    supercollider_to_neume: Vec<ControlRoute>,
    latency: LatencyPolicy,
    unsupported: Vec<Unsupported>,
}

#[derive(Deserialize)]
struct SuperColliderContract {
    distribution: String,
    version: String,
    source_url: String,
    source_tag: String,
    source_commit: String,
    verification: String,
}

#[derive(Deserialize)]
struct Commands {
    start: String,
    attach: String,
    external_server: String,
}

#[derive(Deserialize)]
struct Network {
    neume_osc_input: String,
    neume_oscquery_http: String,
    sclang_event_input: String,
    scsynth_server: String,
    transport: String,
    loopback_only: bool,
}

#[derive(Deserialize)]
struct VoiceRoute {
    voice: String,
    osc_path: String,
}

#[derive(Deserialize)]
struct ControlRoute {
    endpoint_path: String,
}

#[derive(Deserialize)]
struct LatencyPolicy {
    sclang_to_scsynth_seconds: f64,
}

#[derive(Deserialize)]
struct Unsupported {
    dimension: String,
    status: String,
    reason: String,
}

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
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

fn one_argument() -> Result<String, io::Error> {
    let mut arguments = std::env::args().skip(1);
    let path = arguments
        .next()
        .ok_or_else(|| invalid_data("usage: supercollider_edge <strict-audio-profile.toml>"))?;
    if arguments.next().is_some() {
        return Err(invalid_data(
            "supercollider_edge accepts exactly one audio profile path",
        ));
    }
    Ok(path)
}

fn parse_address(label: &str, source: &str) -> Result<SocketAddr, io::Error> {
    let address = source
        .parse::<SocketAddr>()
        .map_err(|error| invalid_data(format!("invalid {label} address `{source}`: {error}")))?;
    if !address.ip().is_loopback() {
        return Err(invalid_data(format!(
            "{label} must remain on loopback in this reference integration"
        )));
    }
    Ok(address)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let profile_path = one_argument()?;
    let profile_source = std::fs::read_to_string(Path::new(&profile_path))?;
    let audio_profile = AudioProfile::from_toml(&profile_source)?;

    let integration = integration_root();
    let specification_path = integration.join("project.neume-spec.toml");
    let lock = load_lock(&integration.join("project.neume-lock.json"))?;
    verify_lock(&specification_path, &lock)?;

    let profile: AdapterProfile = serde_json::from_str(PROFILE)?;
    let contract = &profile.supercollider_contract;
    if profile.schema_version != 1
        || profile.integration_id != "supercollider-3.14.1"
        || contract.distribution != "SuperCollider"
        || contract.version != "3.14.1"
        || contract.source_url != "https://github.com/supercollider/supercollider.git"
        || contract.source_tag != "Version-3.14.1"
        || contract.source_commit != "426edf6d8742e1cc3bd85b51ca0c4e595d37a903"
        || contract.verification != "official_release_pinned"
        || !profile.commands.start.ends_with(".scd start")
        || !profile.commands.attach.ends_with(".scd attach")
        || !profile
            .commands
            .external_server
            .starts_with("scsynth -u 57111")
        || profile.network.transport != "udp"
        || !profile.network.loopback_only
        || (profile.latency.sclang_to_scsynth_seconds - 0.050).abs() > f64::EPSILON
        || profile.unsupported.is_empty()
        || profile
            .unsupported
            .iter()
            .any(|loss| loss.status != "not_represented" || loss.reason.trim().is_empty())
    {
        return Err(invalid_data("unsupported SuperCollider adapter contract").into());
    }

    let osc_input_address = parse_address("Neume OSC input", &profile.network.neume_osc_input)?;
    let oscquery_address =
        parse_address("Neume OSCQuery HTTP", &profile.network.neume_oscquery_http)?;
    let sclang_event_address =
        parse_address("sclang event input", &profile.network.sclang_event_input)?;
    let scsynth_address = parse_address("scsynth server", &profile.network.scsynth_server)?;

    let program = neume_dsl::parse(SCORE)?;
    let mut session = neume_live::from_program(&program, "SuperCollider 3.14.1 reference")?;
    let plugins = neume_live::live_plugins::from_program(&program, &mut session);

    for route in &profile.voices {
        let expected_output = format!("osc:{sclang_event_address}{}", route.osc_path);
        let Some(track) = session
            .tracks
            .iter()
            .find(|track| track.name == route.voice)
        else {
            return Err(invalid_data(format!(
                "score has no checked SuperCollider voice `{}`",
                route.voice
            ))
            .into());
        };
        if track.output.as_str() != expected_output {
            return Err(invalid_data(format!(
                "SuperCollider route for `{}` expected `{expected_output}` but score lowered to `{}`",
                route.voice, track.output
            ))
            .into());
        }
    }

    let owner_session = session.clone();
    let audio_catalog = enumerate_audio_devices();
    let namespace = project_endpoint_namespace(&EndpointOwnerFacts {
        session: &owner_session,
        typed_buses: &[],
        plugin_parameters: &[],
        resolved_devices: &[],
        program: &program,
        audio_catalog: &audio_catalog,
    })?;
    for route in &profile.supercollider_to_neume {
        let path = EndpointPath::from_str(&route.endpoint_path)?;
        if namespace.get(&path).is_none() {
            return Err(invalid_data(format!(
                "checked SuperCollider control endpoint `{path}` is absent from owner projection"
            ))
            .into());
        }
    }

    let publication = Arc::new(EndpointPublication::new(namespace));
    let runtime = Arc::new(LiveRuntime::start_with_plugins(
        session,
        plugins,
        &RuntimeOptions {
            audio_profile: Some(audio_profile),
            initial_bpm: 96.0,
            ..RuntimeOptions::default()
        },
    )?);
    let input = OscControlInput::bind(
        Arc::clone(&runtime),
        Arc::clone(&publication),
        OscControlInputConfig {
            network: OscInputConfig {
                bind: osc_input_address,
                ..OscInputConfig::default()
            },
            ..OscControlInputConfig::default()
        },
    )?;
    let discovery = OscQueryServer::bind(
        &publication,
        OscQueryServerConfig {
            bind: oscquery_address,
            osc_address: input.local_addr(),
            host_name: "Neume SuperCollider 3.14.1 reference".to_owned(),
            ..OscQueryServerConfig::default()
        },
    )?;

    if !runtime.try_play() {
        return Err(invalid_data("runtime command queue rejected initial play").into());
    }
    println!("Checked project lock: {}", integration.display());
    println!("Neume OSC input: {}", input.local_addr());
    println!("Neume OSCQuery: http://{}/", discovery.local_addr());
    println!("sclang event input: {sclang_event_address}");
    println!("scsynth server: {scsynth_address}");
    println!(
        "Configured sclang to scsynth latency: {:.3} seconds",
        profile.latency.sclang_to_scsynth_seconds
    );
    println!("Start private server: {}", profile.commands.start);
    println!("Attach language edge: {}", profile.commands.attach);
    println!(
        "Start external server: {}",
        profile.commands.external_server
    );
    for loss in &profile.unsupported {
        println!("Unsupported {}: {}", loss.dimension, loss.reason);
    }
    println!("Type status for runtime counters or press Enter to stop Neume.");
    for line in io::stdin().lines() {
        if line?.trim() != "status" {
            break;
        }
        let state = runtime.snapshot();
        let osc = input.snapshot();
        let pan = runtime
            .with_world(|session, _| {
                session
                    .tracks
                    .iter()
                    .find(|track| track.name == "neume_voice")
                    .map(|track| track.pan)
            })
            .flatten()
            .ok_or_else(|| invalid_data("the reference built-in voice disappeared"))?;
        println!(
            "STATUS playing={} bpm={} blocks={} peak={} pan={pan} osc_writes={}",
            state.playing,
            state.bpm,
            state.block_count,
            state.peak_l.max(state.peak_r),
            osc.applied_writes,
        );
    }
    Ok(())
}
