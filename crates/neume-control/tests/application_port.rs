//! Independent-client acceptance for the live application boundary.

use std::io::{BufReader, Cursor};
use std::sync::{Arc, Mutex};

use neume_bus::{EndpointNamespace, EndpointPath, EndpointValue};
use neume_control::{
    APPLICATION_PROTOCOL_VERSION, ApplicationCommand, ApplicationCommandEnvelope,
    ApplicationCommandOutcome, ApplicationError, ApplicationPortConfig, ApplicationRuntimeBoundary,
    JsonRpcApplicationAdapter, LiveApplicationPort, LocalAuthPolicy, LocalClientOrigin,
    LocalRequestContext, RuntimeLoadStatus, project_schedule,
};
use neume_live::{EndpointPublication, LivePlugins, RuntimeSnapshot, Session};
use neume_rt::AudioDeviceCatalog;
use serde_json::{Value, json};

const SOURCE_ONE: &str = "\
use org.neume.tonal.western exposing [chord_symbol, keyboard_voicing_plan]
bus synth : synth 'default'
plan = keyboard_voicing_plan([chord_symbol('Cmaj7')], texture=:shell, low=40, high=76, voices=3, doubling=:none, maximum_candidates=16)
voice pads on synth = plan
";

const SOURCE_TWO: &str = "\
use org.neume.tonal.western exposing [chord_symbol, keyboard_voicing_plan]
bus synth : synth 'default'
plan = keyboard_voicing_plan([chord_symbol('Dm7')], texture=:shell, low=40, high=76, voices=3, doubling=:none, maximum_candidates=16)
voice pads on synth = plan
";

#[derive(Clone)]
struct FakeReceipt(RuntimeLoadStatus);

struct FakeState {
    session: Session,
    snapshot: RuntimeSnapshot,
    endpoint_writes: Vec<(EndpointPath, EndpointValue)>,
    next_runtime_revision: u64,
}

struct FakeRuntime {
    state: Mutex<FakeState>,
}

impl FakeRuntime {
    fn new() -> Self {
        Self {
            state: Mutex::new(FakeState {
                session: Session::new("idle"),
                snapshot: RuntimeSnapshot {
                    bpm: 120.0,
                    ..RuntimeSnapshot::default()
                },
                endpoint_writes: Vec::new(),
                next_runtime_revision: 1,
            }),
        }
    }

    fn endpoint_writes(&self) -> Vec<(EndpointPath, EndpointValue)> {
        self.state.lock().unwrap().endpoint_writes.clone()
    }
}

impl ApplicationRuntimeBoundary for FakeRuntime {
    type LoadReceipt = FakeReceipt;

    fn snapshot(&self) -> RuntimeSnapshot {
        self.state.lock().unwrap().snapshot.clone()
    }

    fn session_snapshot(&self) -> Result<Session, String> {
        Ok(self.state.lock().unwrap().session.clone())
    }

    fn try_play(&self) -> bool {
        self.state.lock().unwrap().snapshot.playing = true;
        true
    }

    fn try_stop(&self) -> bool {
        self.state.lock().unwrap().snapshot.playing = false;
        true
    }

    fn write_endpoint(
        &self,
        namespace: &EndpointNamespace,
        path: &EndpointPath,
        value: &EndpointValue,
    ) -> Result<(), String> {
        let descriptor = namespace
            .get(path)
            .ok_or_else(|| format!("unknown endpoint `{path}`"))?;
        descriptor
            .validate_write(value)
            .map_err(|error| error.to_string())?;
        let mut state = self.state.lock().unwrap();
        if let ([family, track, field], EndpointValue::Float(db)) = (path.segments(), value)
            && family == "tracks"
            && field == "volume_db"
            && let Some(owner) = state
                .session
                .tracks
                .iter_mut()
                .find(|owner| owner.name == *track)
        {
            owner.volume_db = *db as f32;
        }
        state.endpoint_writes.push((path.clone(), value.clone()));
        Ok(())
    }

    fn admit_session_load(
        &self,
        session: Session,
        _plugins: LivePlugins,
    ) -> Result<Self::LoadReceipt, String> {
        let mut state = self.state.lock().unwrap();
        state.snapshot.track_count = session.tracks.len();
        state.session = session;
        let revision = state.next_runtime_revision;
        state.next_runtime_revision += 1;
        Ok(FakeReceipt(RuntimeLoadStatus::Committed {
            runtime_revision: revision,
        }))
    }

    fn load_status(&self, receipt: &Self::LoadReceipt) -> RuntimeLoadStatus {
        receipt.0.clone()
    }
}

fn catalog() -> AudioDeviceCatalog {
    AudioDeviceCatalog {
        schema_version: 1,
        devices: Vec::new(),
        issues: Vec::new(),
    }
}

fn application(config: ApplicationPortConfig) -> LiveApplicationPort<FakeRuntime> {
    let composition = Arc::new(neume_standard::standard().unwrap().clone());
    LiveApplicationPort::new(
        composition,
        FakeRuntime::new(),
        catalog(),
        Arc::new(EndpointPublication::new(EndpointNamespace::default())),
        config,
    )
    .unwrap()
}

fn command(
    app: &LiveApplicationPort<FakeRuntime>,
    revision: u64,
    command: ApplicationCommand,
) -> ApplicationCommandOutcome {
    app.execute(ApplicationCommandEnvelope {
        version: APPLICATION_PROTOCOL_VERSION,
        expected_revision: revision,
        command,
    })
    .unwrap()
}

fn applied_revision(outcome: ApplicationCommandOutcome) -> u64 {
    match outcome {
        ApplicationCommandOutcome::Applied { revision } => revision,
        ApplicationCommandOutcome::Pending { .. } => panic!("fake runtime commits immediately"),
    }
}

#[test]
fn independent_client_loads_plays_inspects_edits_maps_and_stops() {
    let app = application(ApplicationPortConfig::default());
    assert_eq!(
        app.negotiate(&[
            neume_control::ProtocolVersion { major: 9, minor: 0 },
            APPLICATION_PROTOCOL_VERSION,
        ])
        .unwrap(),
        APPLICATION_PROTOCOL_VERSION
    );

    let revision = applied_revision(command(
        &app,
        0,
        ApplicationCommand::LoadSource {
            label: "client.neu".to_owned(),
            source: SOURCE_ONE.to_owned(),
        },
    ));
    assert_eq!(revision, 1);
    let revision = applied_revision(command(&app, revision, ApplicationCommand::Play));
    assert_eq!(revision, 2);

    let first = app.snapshot(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert!(first.runtime.playing);
    let loaded = first.loaded.as_ref().unwrap();
    assert_eq!(loaded.inspection.len(), 1);
    let direct = neume_standard::standard()
        .unwrap()
        .schedule(loaded.program.as_ref())
        .unwrap();
    assert_eq!(loaded.inspection, project_schedule(&direct));
    let selected = direct.materializations["plan"].segments()[0]
        .plan()
        .realization();
    let cli = neume_cli::inspect::render_provenance(
        selected,
        None,
        neume_cli::inspect::InspectDetail::Concise,
    )
    .unwrap();
    assert!(cli.contains(&loaded.inspection[0].realization.id.to_string()));
    assert!(cli.contains(&loaded.inspection[0].candidate_diagram_id().to_string()));
    let mut tui = neume_tui::structure_view::StructureViewState::default();
    tui.refresh_from_schedule(Some(&direct));
    assert_eq!(tui.realization(), Some(&loaded.inspection[0].realization));
    assert_eq!(tui.derivation(), loaded.inspection[0].derivation.as_slice());
    assert_eq!(
        first.runtime.track_count,
        app.runtime().snapshot().track_count
    );

    let revision = applied_revision(command(
        &app,
        revision,
        ApplicationCommand::EditSource {
            source: SOURCE_TWO.to_owned(),
        },
    ));
    assert_eq!(revision, 3);
    let second = app.snapshot(APPLICATION_PROTOCOL_VERSION).unwrap();
    let loaded = second.loaded.as_ref().unwrap();
    let direct = neume_standard::standard()
        .unwrap()
        .schedule(loaded.program.as_ref())
        .unwrap();
    assert_eq!(loaded.inspection, project_schedule(&direct));
    assert_ne!(
        first.loaded.unwrap().source_sha256,
        loaded.source_sha256,
        "the two exact application revisions retain distinct source identity"
    );

    let path: EndpointPath = "/tracks/pads/volume_db".parse().unwrap();
    let revision = applied_revision(command(
        &app,
        revision,
        ApplicationCommand::WriteMappedEndpoint {
            path: path.clone(),
            value: EndpointValue::Float(-9.0),
        },
    ));
    assert_eq!(revision, 4);
    assert_eq!(app.runtime().endpoint_writes().len(), 1);
    assert_eq!(app.runtime().endpoint_writes()[0].0, path);

    let revision = applied_revision(command(&app, revision, ApplicationCommand::Stop));
    assert_eq!(revision, 5);
    assert!(
        !app.snapshot(APPLICATION_PROTOCOL_VERSION)
            .unwrap()
            .runtime
            .playing
    );

    let stale = app
        .execute(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_revision: 4,
            command: ApplicationCommand::Play,
        })
        .unwrap_err();
    assert!(matches!(
        stale,
        ApplicationError::StaleRevision {
            expected: 4,
            current: 5
        }
    ));
}

#[test]
fn invalid_edit_keeps_last_known_good_and_publishes_diagnostics() {
    let app = application(ApplicationPortConfig::default());
    let revision = applied_revision(command(
        &app,
        0,
        ApplicationCommand::LoadSource {
            label: "client.neu".to_owned(),
            source: SOURCE_ONE.to_owned(),
        },
    ));
    let before = app.snapshot(APPLICATION_PROTOCOL_VERSION).unwrap();
    let error = app
        .execute(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_revision: revision,
            command: ApplicationCommand::EditSource {
                source: "voice broken on keys = \"60\" |>".to_owned(),
            },
        })
        .unwrap_err();
    assert!(matches!(
        error,
        ApplicationError::SourceRejected { revision: 2, .. }
    ));
    let after = app.snapshot(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert_eq!(
        before.loaded.unwrap().source_sha256,
        after.loaded.unwrap().source_sha256
    );
    assert_eq!(after.diagnostics.len(), 1);
}

#[test]
fn slow_subscriber_is_finite_and_reports_every_drop() {
    let app = application(ApplicationPortConfig {
        subscription_capacity: 1,
        retained_delta_capacity: 16,
        maximum_subscribers: 2,
    });
    let subscription = app.subscribe(APPLICATION_PROTOCOL_VERSION, 0).unwrap();
    let revision = applied_revision(command(
        &app,
        0,
        ApplicationCommand::LoadSource {
            label: "client.neu".to_owned(),
            source: SOURCE_ONE.to_owned(),
        },
    ));
    let revision = applied_revision(command(&app, revision, ApplicationCommand::Play));
    let _ = command(&app, revision, ApplicationCommand::Stop);

    assert_eq!(subscription.report().dropped_updates, 2);
    let retained = subscription.try_recv().unwrap();
    assert_eq!(retained.revision, 1);
    assert!(matches!(
        subscription.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
    ));
}

fn framed_request(
    adapter: &JsonRpcApplicationAdapter<'_, FakeRuntime>,
    request: &Value,
    context: LocalRequestContext<'_>,
) -> Value {
    let mut input = Vec::new();
    neume_jsonrpc::write_message(&mut input, request).unwrap();
    let mut output = Vec::new();
    adapter
        .serve(Cursor::new(input), &mut output, context)
        .unwrap();
    neume_jsonrpc::read_message(&mut BufReader::new(Cursor::new(output)), 1024 * 1024)
        .unwrap()
        .unwrap()
}

#[test]
fn jsonrpc_edge_authenticates_locally_and_uses_shared_framing() {
    let app = application(ApplicationPortConfig::default());
    let adapter = JsonRpcApplicationAdapter::new(&app, LocalAuthPolicy::new("secret").unwrap());
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "neume/negotiate",
        "params": {"versions": [APPLICATION_PROTOCOL_VERSION]}
    });

    let remote = framed_request(
        &adapter,
        &request,
        LocalRequestContext {
            origin: LocalClientOrigin::Remote,
            bearer: Some("secret"),
        },
    );
    assert_eq!(remote["error"]["code"], -32001);
    let wrong_token = framed_request(
        &adapter,
        &request,
        LocalRequestContext {
            origin: LocalClientOrigin::Loopback,
            bearer: Some("wrong"),
        },
    );
    assert_eq!(wrong_token["error"]["code"], -32001);
    let accepted = framed_request(
        &adapter,
        &request,
        LocalRequestContext {
            origin: LocalClientOrigin::LocalProcess,
            bearer: Some("secret"),
        },
    );
    assert_eq!(accepted["result"], json!(APPLICATION_PROTOCOL_VERSION));
}

#[test]
fn jsonrpc_unsubscribe_releases_the_bounded_client_slot() {
    let app = application(ApplicationPortConfig {
        subscription_capacity: 1,
        retained_delta_capacity: 4,
        maximum_subscribers: 1,
    });
    let adapter = JsonRpcApplicationAdapter::new(&app, LocalAuthPolicy::new("secret").unwrap());
    let context = LocalRequestContext {
        origin: LocalClientOrigin::Loopback,
        bearer: Some("secret"),
    };
    let subscribe = |id| {
        framed_request(
            &adapter,
            &json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "neume/subscribe",
                "params": {
                    "version": APPLICATION_PROTOCOL_VERSION,
                    "after_revision": 0
                }
            }),
            context,
        )
    };

    let first = subscribe(1);
    let subscription_id = first["result"]["subscription_id"].as_u64().unwrap();
    assert_eq!(subscribe(2)["error"]["code"], -32020);

    let removed = framed_request(
        &adapter,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "neume/unsubscribe",
            "params": {
                "version": APPLICATION_PROTOCOL_VERSION,
                "subscription_id": subscription_id
            }
        }),
        context,
    );
    assert_eq!(removed["result"]["removed"], true);
    assert!(subscribe(4).get("result").is_some());
}

#[test]
fn public_command_json_has_no_callback_command_variants() {
    let value = serde_json::to_string(&ApplicationCommandEnvelope {
        version: APPLICATION_PROTOCOL_VERSION,
        expected_revision: 0,
        command: ApplicationCommand::Play,
    })
    .unwrap();
    for internal in [
        "CommitSessionLoad",
        "SetTempoMap",
        "LaunchClip",
        "SetPluginParamMapping",
    ] {
        assert!(!value.contains(internal));
    }
    assert!(value.contains("\"command\":\"play\""));
}
