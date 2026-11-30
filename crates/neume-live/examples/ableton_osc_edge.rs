//! Follow Live's play and stop changes through Neume's existing OSC input.

use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use neume_bus::{EndpointNamespace, EndpointPath, EndpointValue};
use neume_live::{
    EndpointOwnerFacts, EndpointPublication, LiveRuntime, OscControlInput, OscControlInputConfig,
    RuntimeOptions, project_endpoint_namespace,
};
use neume_rt::{AudioProfile, OscInputConfig, enumerate_audio_devices};

const SCORE: &str = include_str!("../../../examples/golden/synth_simple.neu");
const OSC_PORT: u16 = 9002;
const TRANSPORT_PATHS: [&str; 2] = ["/transport/play", "/transport/stop"];

fn transport_endpoints(
    namespace: &EndpointNamespace,
) -> Result<EndpointNamespace, Box<dyn std::error::Error>> {
    let mut endpoints = Vec::with_capacity(TRANSPORT_PATHS.len());
    for path in TRANSPORT_PATHS {
        let descriptor = namespace
            .get(&path.parse::<EndpointPath>()?)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("missing transport endpoint {path}"),
                )
            })?;
        descriptor.validate_write(&EndpointValue::Trigger)?;
        endpoints.push(descriptor.clone());
    }
    Ok(EndpointNamespace::new(endpoints)?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let [profile_path] = arguments.as_slice() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: ableton_osc_edge <audio-profile.toml>",
        )
        .into());
    };
    let profile = AudioProfile::from_toml(&std::fs::read_to_string(profile_path)?)?;
    let program = neume_dsl::parse(SCORE)?;
    let session = neume_live::from_program(&program, "Ableton Live transport example")?;
    let namespace = project_endpoint_namespace(&EndpointOwnerFacts {
        session: &session,
        typed_buses: &[],
        plugin_parameters: &[],
        resolved_devices: &[],
        program: &program,
        audio_catalog: &enumerate_audio_devices(),
    })?;
    let publication = EndpointPublication::new(transport_endpoints(&namespace)?);
    let runtime = LiveRuntime::start(
        session,
        &RuntimeOptions {
            audio_profile: Some(profile),
            ..RuntimeOptions::default()
        },
    )?;
    let input = OscControlInput::bind(
        Arc::new(runtime),
        Arc::new(publication),
        OscControlInputConfig {
            network: OscInputConfig {
                bind: SocketAddr::from((Ipv4Addr::LOCALHOST, OSC_PORT)),
                ..OscInputConfig::default()
            },
            ..OscControlInputConfig::default()
        },
    )?;

    println!("Neume OSC input at {}", input.local_addr());
    println!("Waiting for Live. Press Enter to show the OSC counters and exit.");
    io::stdin().read_line(&mut String::new())?;
    let snapshot = input.snapshot();
    println!(
        "Transport writes admitted to the runtime: {}",
        snapshot.applied_writes
    );
    println!("Wrong argument types: {}", snapshot.type_rejections);
    println!("Unknown endpoints: {}", snapshot.unknown_endpoints);
    Ok(())
}

#[cfg(test)]
mod tests {
    use neume_rt::{AUDIO_DEVICE_CATALOG_SCHEMA_VERSION, AudioDeviceCatalog};

    use super::*;

    #[test]
    fn host_advertises_only_the_two_writable_transport_triggers() {
        let program = neume_dsl::parse(SCORE).unwrap();
        let session = neume_live::from_program(&program, "Transport contract").unwrap();
        let namespace = project_endpoint_namespace(&EndpointOwnerFacts {
            session: &session,
            typed_buses: &[],
            plugin_parameters: &[],
            resolved_devices: &[],
            program: &program,
            audio_catalog: &AudioDeviceCatalog {
                schema_version: AUDIO_DEVICE_CATALOG_SCHEMA_VERSION,
                devices: Vec::new(),
                issues: Vec::new(),
            },
        })
        .unwrap();
        let endpoints = transport_endpoints(&namespace).unwrap();
        assert_eq!(endpoints.len(), TRANSPORT_PATHS.len());
        for path in TRANSPORT_PATHS {
            let descriptor = endpoints.get(&path.parse().unwrap()).unwrap();
            assert!(descriptor.validate_write(&EndpointValue::Trigger).is_ok());
            assert!(
                descriptor
                    .validate_write(&EndpointValue::Integer(1))
                    .is_err()
            );
        }
        assert!(endpoints.get(&"/transport/bpm".parse().unwrap()).is_none());
    }
}
