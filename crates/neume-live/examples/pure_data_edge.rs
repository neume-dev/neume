//! Run the checked Pure Data vanilla integration over Neume's existing OSC
//! input, OSC event output, endpoint projection, and OSCQuery publication.

use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;

use neume_bus::EndpointPath;
use neume_live::{
    EndpointOwnerFacts, EndpointPublication, LiveRuntime, OscControlInput, OscControlInputConfig,
    OscQueryServer, OscQueryServerConfig, RuntimeOptions, project_endpoint_namespace,
};
use neume_rt::{AudioProfile, OscInputConfig, enumerate_audio_devices};
use serde::Deserialize;

const SCORE: &str = include_str!("../../../examples/integrations/pure-data/score.neu");
const MAPPING: &str = include_str!("../../../examples/integrations/pure-data/mapping.json");

#[derive(Deserialize)]
struct Mapping {
    schema_version: u32,
    pd_contract: PdContract,
    network: Network,
    neume_to_pd: Vec<EventRoute>,
    pd_to_neume: Vec<ControlRoute>,
}

#[derive(Deserialize)]
struct PdContract {
    distribution: String,
    version: String,
    source_url: String,
    source_commit: String,
    verification: String,
}

#[derive(Deserialize)]
struct Network {
    neume_osc_input: String,
    neume_oscquery_http: String,
    pd_event_input: String,
}

#[derive(Deserialize)]
struct EventRoute {
    osc_path: String,
}

#[derive(Deserialize)]
struct ControlRoute {
    endpoint_path: String,
}

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn one_argument() -> Result<String, io::Error> {
    let mut arguments = std::env::args().skip(1);
    let path = arguments
        .next()
        .ok_or_else(|| invalid_data("usage: pure_data_edge <strict-audio-profile.toml>"))?;
    if arguments.next().is_some() {
        return Err(invalid_data(
            "pure_data_edge accepts exactly one audio profile path",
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

    let mapping: Mapping = serde_json::from_str(MAPPING)?;
    if mapping.schema_version != 1
        || mapping.pd_contract.distribution != "Pure Data vanilla"
        || mapping.pd_contract.version != "0.56-5"
        || mapping.pd_contract.source_url != "https://github.com/pure-data/pure-data.git"
        || mapping.pd_contract.source_commit != "f009fd8d7b537e209e09898d487fdf1bf547da2b"
        || mapping.pd_contract.verification != "exact_source_build_loaded_patch_headlessly"
    {
        return Err(invalid_data("unsupported or unverified Pure Data mapping contract").into());
    }
    let osc_input_address = parse_address("Neume OSC input", &mapping.network.neume_osc_input)?;
    let oscquery_address =
        parse_address("Neume OSCQuery HTTP", &mapping.network.neume_oscquery_http)?;
    let pd_event_address = parse_address("Pd event input", &mapping.network.pd_event_input)?;

    let program = neume_dsl::parse(SCORE)?;
    let mut session = neume_live::from_program(&program, "Pure Data vanilla reference")?;
    let plugins = neume_live::live_plugins::from_program(&program, &mut session);

    for route in &mapping.neume_to_pd {
        let expected_output = format!("osc:{pd_event_address}{}", route.osc_path);
        if !session
            .tracks
            .iter()
            .any(|track| track.output.as_str() == expected_output)
        {
            return Err(invalid_data(format!(
                "score has no track for checked Pd event route `{expected_output}`"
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
    for route in &mapping.pd_to_neume {
        let path = EndpointPath::from_str(&route.endpoint_path)?;
        if namespace.get(&path).is_none() {
            return Err(invalid_data(format!(
                "checked Pd control endpoint `{path}` is absent from owner projection"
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
            initial_bpm: 112.0,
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
            host_name: "Neume Pure Data reference".to_owned(),
            ..OscQueryServerConfig::default()
        },
    )?;

    if !runtime.try_play() {
        return Err(invalid_data("runtime command queue rejected initial play").into());
    }
    println!("Neume OSC input: {}", input.local_addr());
    println!("Neume OSCQuery: http://{}/", discovery.local_addr());
    println!("Pure Data event input: {pd_event_address}");
    println!("Press Enter to stop.");
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(())
}
