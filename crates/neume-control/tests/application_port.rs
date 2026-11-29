//! Independent-client acceptance for the live application boundary.

use std::io::{BufReader, Cursor};
use std::sync::{Arc, Mutex};

use neume_bus::{EndpointNamespace, EndpointPath, EndpointValue};
use neume_control::{
    APPLICATION_PROTOCOL_VERSION, ApplicationCommand, ApplicationCommandEnvelope,
    ApplicationCommandOutcome, ApplicationDocumentChunk, ApplicationDocumentRead,
    ApplicationDocumentSnapshot, ApplicationError, ApplicationPortConfig,
    ApplicationRuntimeBoundary, ApplicationSourceEdit, ApplicationSourceKind,
    JsonRpcApplicationAdapter, LiveApplicationPort, LocalAuthPolicy, LocalClientOrigin,
    LocalRequestContext, MAX_DOCUMENT_READ_BYTES, RuntimeLoadStatus, project_schedule,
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
    load_status_override: Option<RuntimeLoadStatus>,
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
                load_status_override: None,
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
        self.state
            .lock()
            .unwrap()
            .load_status_override
            .clone()
            .unwrap_or_else(|| receipt.0.clone())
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
fn lifecycle_notices_follow_only_accepted_application_receipts() {
    let app = application(ApplicationPortConfig::default());
    let source = format!(
        "@on_load\n    let notice = perform report('loaded')\n\n@on_compile\n    let notice = perform report('compiled')\n\n{SOURCE_ONE}"
    );
    app.runtime().state.lock().unwrap().load_status_override = Some(RuntimeLoadStatus::Pending);
    assert!(matches!(
        command(
            &app,
            0,
            ApplicationCommand::LoadSource {
                label: "client.neu".to_owned(),
                source: source.clone(),
            }
        ),
        ApplicationCommandOutcome::Pending { .. }
    ));
    let pending = app.snapshot(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert!(pending.loaded.is_none());
    assert!(pending.diagnostics.is_empty());
    let document = app.document(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert!(document.draft.is_some());
    assert_eq!(document.draft, document.compiled);
    assert!(document.sounding.is_none());

    app.runtime().state.lock().unwrap().load_status_override = None;
    let loaded = app.snapshot(APPLICATION_PROTOCOL_VERSION).unwrap();
    let document = app.document(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert_eq!(document.compiled, document.sounding);
    assert_eq!(document.sounding_runtime_revision, Some(1));
    assert_eq!(
        loaded
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect::<Vec<_>>(),
        ["@on_compile: compiled", "@on_load: loaded"]
    );
    let revision = applied_revision(command(
        &app,
        loaded.revision,
        ApplicationCommand::EditSource {
            source: source.replace("Cmaj7", "Dm7"),
        },
    ));
    let edited = app.snapshot(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert_eq!(edited.diagnostics.len(), 1);
    assert_eq!(edited.diagnostics[0].message, "@on_compile: compiled");

    app.runtime().state.lock().unwrap().load_status_override = Some(RuntimeLoadStatus::Pending);
    assert!(matches!(
        command(
            &app,
            revision,
            ApplicationCommand::EditSource {
                source: source.replace("compiled", "discarded"),
            }
        ),
        ApplicationCommandOutcome::Pending { .. }
    ));
    app.runtime().state.lock().unwrap().load_status_override = Some(RuntimeLoadStatus::Rejected {
        reason: "rejected by runtime".into(),
    });
    let rejected = app.snapshot(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert_eq!(rejected.diagnostics.len(), 1);
    assert_eq!(rejected.diagnostics[0].message, "rejected by runtime");
    assert_eq!(
        rejected.loaded.unwrap().source_sha256,
        edited.loaded.unwrap().source_sha256
    );
    let document = app.document(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert_eq!(document.draft, document.compiled);
    assert_ne!(document.compiled, document.sounding);
    assert_eq!(document.sounding_runtime_revision, Some(2));
}

#[test]
fn invalid_draft_is_readable_and_can_be_repaired_by_an_exact_batch() {
    let app = application(ApplicationPortConfig::default());
    let source = format!("# β🎼\n{SOURCE_ONE}");
    let revision = applied_revision(command(
        &app,
        0,
        ApplicationCommand::LoadSource {
            label: "client.neu".into(),
            source: source.clone(),
        },
    ));
    let before = app.document(APPLICATION_PROTOCOL_VERSION).unwrap();
    let document_revision = before.draft.as_ref().unwrap().document_revision;
    let apply = |expected_revision, document_revision, edits| {
        app.execute(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_revision,
            command: ApplicationCommand::ApplySourceEdits {
                document_revision,
                edits,
            },
        })
    };
    let read = |kind, document_revision, offset, limit_bytes| {
        app.document_text(
            APPLICATION_PROTOCOL_VERSION,
            ApplicationDocumentRead {
                source: kind,
                document_revision,
                offset,
                limit_bytes,
            },
        )
    };
    let chunk = read(ApplicationSourceKind::Draft, document_revision, 2, 4).unwrap();
    assert_eq!(chunk.text, "β");
    assert_eq!(chunk.next_offset, Some(4));
    let chunk = read(ApplicationSourceKind::Draft, document_revision, 4, 4).unwrap();
    assert_eq!(chunk.text, "🎼");
    assert_eq!(chunk.next_offset, Some(8));
    assert!(matches!(
        read(
            ApplicationSourceKind::Draft,
            document_revision,
            0,
            MAX_DOCUMENT_READ_BYTES + 1
        ),
        Err(ApplicationError::InvalidDocumentReadSize)
    ));
    assert!(matches!(
        read(ApplicationSourceKind::Draft, document_revision, 3, 4),
        Err(ApplicationError::Document(
            neume_app::document::DocumentError::InvalidRange { .. }
        ))
    ));

    assert!(matches!(
        apply(revision - 1, document_revision, Vec::new()),
        Err(ApplicationError::StaleRevision { .. })
    ));
    assert!(matches!(
        apply(revision, document_revision - 1, Vec::new()),
        Err(ApplicationError::StaleDocumentRevision { .. })
    ));
    assert!(matches!(
        apply(
            revision,
            document_revision,
            vec![ApplicationSourceEdit {
                start: 3,
                end: 4,
                replacement: String::new()
            }]
        ),
        Err(ApplicationError::Document(
            neume_app::document::DocumentError::InvalidRange { .. }
        ))
    ));
    let insert = ApplicationSourceEdit {
        start: 0,
        end: 0,
        replacement: "#\n".into(),
    };
    assert!(matches!(
        apply(
            revision,
            document_revision,
            vec![insert.clone(), insert.clone()]
        ),
        Err(ApplicationError::Document(
            neume_app::document::DocumentError::OverlappingEdits(0)
        ))
    ));
    assert!(matches!(
        apply(
            revision,
            document_revision,
            vec![insert; neume_app::document::MAX_SOURCE_EDITS + 1]
        ),
        Err(ApplicationError::Document(
            neume_app::document::DocumentError::TooManyEdits
        ))
    ));
    assert_eq!(app.document(APPLICATION_PROTOCOL_VERSION).unwrap(), before);

    let bad_tail = "\nvoice broken on pads = \"60\" |>\n";
    let rejected = apply(
        revision,
        document_revision,
        vec![ApplicationSourceEdit {
            start: source.len(),
            end: source.len(),
            replacement: bad_tail.into(),
        }],
    )
    .unwrap_err();
    assert!(matches!(rejected, ApplicationError::SourceRejected { .. }));
    let invalid = app.document(APPLICATION_PROTOCOL_VERSION).unwrap();
    let invalid_revision = invalid.draft.as_ref().unwrap().document_revision;
    assert!(invalid_revision > document_revision);
    assert!(invalid.modified);
    assert_eq!(invalid.compiled, before.compiled);
    assert_eq!(invalid.sounding, before.sounding);
    assert_eq!(invalid.diagnostic.as_ref().unwrap().code, "E_PARSE");
    assert_eq!(
        read(
            ApplicationSourceKind::Draft,
            invalid_revision,
            0,
            MAX_DOCUMENT_READ_BYTES
        )
        .unwrap()
        .text,
        format!("{source}{bad_tail}")
    );
    assert_eq!(
        read(
            ApplicationSourceKind::Sounding,
            document_revision,
            0,
            MAX_DOCUMENT_READ_BYTES
        )
        .unwrap()
        .text,
        source
    );

    let note = source.find("Cmaj7").unwrap();
    let applied = apply(
        invalid.revision,
        invalid_revision,
        vec![
            ApplicationSourceEdit {
                start: source.len(),
                end: source.len() + bad_tail.len(),
                replacement: String::new(),
            },
            ApplicationSourceEdit {
                start: note,
                end: note + 5,
                replacement: "Dm7".into(),
            },
        ],
    )
    .unwrap();
    let repaired = app.document(APPLICATION_PROTOCOL_VERSION).unwrap();
    assert_eq!(repaired.revision, applied_revision(applied));
    assert!(repaired.diagnostic.is_none());
    assert_eq!(repaired.draft, repaired.compiled);
    assert_eq!(repaired.draft, repaired.sounding);
    let final_revision = repaired.draft.as_ref().unwrap().document_revision;
    assert_eq!(
        read(
            ApplicationSourceKind::Compiled,
            final_revision,
            0,
            MAX_DOCUMENT_READ_BYTES
        )
        .unwrap()
        .text,
        source.replace("Cmaj7", "Dm7")
    );
    assert_eq!(
        applied_revision(apply(repaired.revision, final_revision, Vec::new()).unwrap()),
        repaired.revision
    );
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
fn jsonrpc_document_contract_checks_revisions_and_dto_fields() {
    let app = application(ApplicationPortConfig::default());
    let revision = applied_revision(command(
        &app,
        0,
        ApplicationCommand::LoadSource {
            label: "client.neu".into(),
            source: SOURCE_ONE.into(),
        },
    ));
    let adapter = JsonRpcApplicationAdapter::new(&app, LocalAuthPolicy::new("secret").unwrap());
    let context = LocalRequestContext {
        origin: LocalClientOrigin::LocalProcess,
        bearer: Some("secret"),
    };
    let query = |name, read| {
        framed_request(
            &adapter,
            &json!({
                "jsonrpc": "2.0", "id": 1, "method": "neume/query",
                "params": {"version": APPLICATION_PROTOCOL_VERSION, "query": name, "read": read},
            }),
            context,
        )
    };
    let response = query("document", Value::Null);
    let snapshot: ApplicationDocumentSnapshot =
        serde_json::from_value(response["result"].clone()).unwrap();
    assert_eq!(snapshot.revision, revision);
    let document_revision = snapshot.draft.unwrap().document_revision;
    let request = ApplicationDocumentRead {
        source: ApplicationSourceKind::Draft,
        document_revision,
        offset: 0,
        limit_bytes: 16,
    };
    let response = query("document_text", json!(request));
    let chunk: ApplicationDocumentChunk =
        serde_json::from_value(response["result"].clone()).unwrap();
    assert_eq!(chunk.text, SOURCE_ONE[..16]);
    assert_eq!(chunk.next_offset, Some(16));
    let mut malformed = json!(request);
    malformed["unknown"] = json!(true);
    assert_eq!(query("document_text", malformed)["error"]["code"], -32602);

    let stale = framed_request(
        &adapter,
        &json!({
            "jsonrpc": "2.0", "id": 1, "method": "neume/command",
            "params": {"envelope": {
                "version": APPLICATION_PROTOCOL_VERSION, "expected_revision": revision,
                "command": {"command":"apply_source_edits", "document_revision": document_revision - 1, "edits": []},
            }},
        }),
        context,
    );
    assert_eq!(
        stale["error"]["data"]["current_document_revision"],
        document_revision
    );
    assert_eq!(
        app.document(APPLICATION_PROTOCOL_VERSION).unwrap().revision,
        revision
    );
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
