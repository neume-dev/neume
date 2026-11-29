//! Independent-client acceptance for the live application boundary.

use std::io::{self, BufReader, Cursor, Write};
use std::sync::{Arc, Mutex};

use neume_app::actions::{
    self, ACTION_CATALOG, ActionAvailability, ActionContext, ActionId, ActionReason, ActionRoute,
    ActionSurface,
};
use neume_bus::{
    EndpointAccess, EndpointDescriptor, EndpointNamespace, EndpointPath, EndpointValue,
    EndpointValueKind,
};
use neume_control::{
    APPLICATION_PROTOCOL_VERSION, ApplicationChangeRequest, ApplicationChanges, ApplicationCommand,
    ApplicationCommandEnvelope, ApplicationCommandOutcome, ApplicationDeltaKind,
    ApplicationDiagnostic, ApplicationDocumentChunk, ApplicationDocumentRead,
    ApplicationDocumentSnapshot, ApplicationError, ApplicationEventChannel, ApplicationFamily,
    ApplicationFamilySupport, ApplicationNegotiation, ApplicationPageRequest,
    ApplicationPortConfig, ApplicationQuery, ApplicationQueryEnvelope, ApplicationQueryResult,
    ApplicationRuntimeBoundary, ApplicationSourceEdit, ApplicationSourceKind,
    ApplicationSubscriptionRequest, ApplicationSubscriptionUpdate, DocumentCommand,
    EndpointCommand, JsonRpcAdapterError, JsonRpcApplicationConnection,
    JsonRpcApplicationDispatcher, LiveApplicationPort, LocalAuthPolicy, LocalClientOrigin,
    LocalRequestContext, MAX_APPLICATION_MESSAGE_BYTES, MAX_APPLICATION_PAGE_BYTES,
    MAX_APPLICATION_PAGE_ITEMS, MAX_DOCUMENT_READ_BYTES, ProtocolVersion, RealizationDetailKind,
    RealizationDetailRequest, RuntimeLoadStatus, SubscriptionDelivery, TransportCommand,
    WebSocketApplicationConnection, WebSocketInput, WebSocketOutput, project_schedule, serve_stdio,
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
        expected_application_revision: revision,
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

fn query(
    app: &LiveApplicationPort<FakeRuntime>,
    query: ApplicationQuery,
) -> Result<ApplicationQueryResult, ApplicationError> {
    app.query(ApplicationQueryEnvelope {
        version: APPLICATION_PROTOCOL_VERSION,
        query,
    })
}

fn document(app: &LiveApplicationPort<FakeRuntime>) -> ApplicationDocumentSnapshot {
    let ApplicationQueryResult::Document(document) =
        query(app, ApplicationQuery::Document).unwrap()
    else {
        panic!("expected document view")
    };
    *document
}

fn diagnostics(
    app: &LiveApplicationPort<FakeRuntime>,
    revision: u64,
) -> Vec<ApplicationDiagnostic> {
    let ApplicationQueryResult::Diagnostics(page) =
        query(app, ApplicationQuery::Diagnostics(page(revision))).unwrap()
    else {
        panic!("expected diagnostics")
    };
    page.items
}

fn page(expected_revision: u64) -> ApplicationPageRequest {
    ApplicationPageRequest {
        expected_revision,
        offset: 0,
        limit: MAX_APPLICATION_PAGE_ITEMS,
    }
}

fn open(source: &str) -> ApplicationCommand {
    ApplicationCommand::Document(DocumentCommand::Open {
        label: "client.neu".into(),
        source: source.into(),
    })
}

fn replace(app: &LiveApplicationPort<FakeRuntime>, source: &str) -> ApplicationCommand {
    let expected_document_revision = document(app).draft.unwrap().document_revision;
    ApplicationCommand::Document(DocumentCommand::Replace {
        expected_document_revision,
        source: source.into(),
    })
}

fn play() -> ApplicationCommand {
    ApplicationCommand::Transport(TransportCommand::Play {})
}

fn stop() -> ApplicationCommand {
    ApplicationCommand::Transport(TransportCommand::Stop {})
}

#[test]
fn typed_catalog_consumer_discovers_and_runs_supported_actions() {
    let encoded = serde_json::to_value(ACTION_CATALOG).unwrap();
    let app = application(ApplicationPortConfig::default());
    let mut revision = applied_revision(command(&app, 0, open(SOURCE_ONE)));
    for (spelling, playing) in [("play", true), ("stop", false)] {
        let definition = actions::find_action(spelling).unwrap();
        let serialized = &encoded[definition.id as usize];
        let id: ActionId = serde_json::from_value(serialized["id"].clone()).unwrap();
        assert_eq!(id.definition(), definition);
        assert_eq!(serialized["route"]["kind"], "transport");
        assert_eq!(serialized["route"]["action"], spelling);
        assert_eq!(
            definition.availability(ActionSurface::Application, ActionContext::default()),
            ActionAvailability::Enabled
        );
        assert_eq!(
            definition.availability(
                ActionSurface::Application,
                ActionContext {
                    source_commit_pending: true,
                    ..ActionContext::default()
                }
            ),
            ActionAvailability::Disabled(ActionReason::SourceCommitPending)
        );
        let ActionRoute::Transport(action) = id.definition().route else {
            panic!("expected a typed transport route");
        };
        revision = applied_revision(command(
            &app,
            revision,
            ApplicationCommand::Transport(action.into()),
        ));
        assert_eq!(app.runtime().snapshot().playing, playing);
    }
    assert_eq!(
        ACTION_CATALOG
            .iter()
            .filter(|action| matches!(action.route, ActionRoute::Transport(_)))
            .count(),
        2
    );
}

#[test]
fn independent_client_loads_plays_inspects_edits_maps_and_stops() {
    let app = application(ApplicationPortConfig::default());
    let negotiated = app
        .negotiate(&[
            ProtocolVersion { major: 9, minor: 0 },
            APPLICATION_PROTOCOL_VERSION,
        ])
        .unwrap();
    assert_eq!(negotiated.version, APPLICATION_PROTOCOL_VERSION);
    assert_eq!(
        negotiated.capabilities.channels,
        [ApplicationEventChannel::Application]
    );
    assert!(
        negotiated
            .capabilities
            .families
            .iter()
            .any(|family| family.family == ApplicationFamily::Mixer
                && family.support == ApplicationFamilySupport::Unavailable)
    );

    let revision = applied_revision(command(&app, 0, open(SOURCE_ONE)));
    assert_eq!(revision, 1);
    let revision = applied_revision(command(&app, revision, play()));
    assert_eq!(revision, 2);
    let ApplicationQueryResult::Transport(transport) =
        query(&app, ApplicationQuery::Transport).unwrap()
    else {
        panic!("expected transport")
    };
    assert!(transport.playing);
    assert_eq!(transport.revision, revision);
    let first = document(&app).sounding.unwrap();
    let ApplicationQueryResult::Realizations(realizations) = query(
        &app,
        ApplicationQuery::Realizations(page(first.document_revision)),
    )
    .unwrap() else {
        panic!("expected realizations")
    };
    let ApplicationQueryResult::RealizationDerivation(derivation) = query(
        &app,
        ApplicationQuery::RealizationDetails(RealizationDetailRequest {
            realization_index: 0,
            kind: RealizationDetailKind::Derivation,
            page: page(first.document_revision),
        }),
    )
    .unwrap() else {
        panic!("expected realization derivation")
    };
    let ApplicationQueryResult::RealizationProvenance(provenance) = query(
        &app,
        ApplicationQuery::RealizationDetails(RealizationDetailRequest {
            realization_index: 0,
            kind: RealizationDetailKind::Provenance,
            page: page(first.document_revision),
        }),
    )
    .unwrap() else {
        panic!("expected realization provenance")
    };
    assert_eq!(realizations.items.len(), 1);
    let program = neume_dsl::parse(SOURCE_ONE).unwrap();
    let direct = neume_standard::standard()
        .unwrap()
        .schedule(&program)
        .unwrap();
    let direct_projection = project_schedule(&direct);
    assert_eq!(
        realizations.items[0].realization,
        direct_projection[0].realization
    );
    assert_eq!(derivation.items, direct_projection[0].derivation);
    assert_eq!(provenance.items, direct_projection[0].output_provenance);
    let selected = direct.materializations["plan"].segments()[0]
        .plan()
        .realization();
    let cli = neume_cli::inspect::render_provenance(
        selected,
        None,
        neume_cli::inspect::InspectDetail::Concise,
    )
    .unwrap();
    assert!(cli.contains(&realizations.items[0].realization.id.to_string()));
    assert!(cli.contains(&realizations.items[0].realization.diagram_id.to_string()));
    let mut tui = neume_tui::structure_view::StructureViewState::default();
    tui.refresh_from_schedule(Some(&direct));
    assert_eq!(tui.realization(), Some(&realizations.items[0].realization));
    assert_eq!(tui.derivation(), derivation.items.as_slice());
    assert_eq!(app.runtime().snapshot().track_count, 1);

    let revision = applied_revision(command(&app, revision, replace(&app, SOURCE_TWO)));
    assert_eq!(revision, 3);
    let second = document(&app).sounding.unwrap();
    assert_ne!(first.source_sha256, second.source_sha256);
    assert!(matches!(
        query(
            &app,
            ApplicationQuery::Realizations(page(first.document_revision))
        ),
        Err(ApplicationError::StaleDocumentRevision { .. })
    ));
    let ApplicationQueryResult::Realizations(realizations) = query(
        &app,
        ApplicationQuery::Realizations(page(second.document_revision)),
    )
    .unwrap() else {
        panic!("expected realizations")
    };
    let program = neume_dsl::parse(SOURCE_TWO).unwrap();
    let direct = neume_standard::standard()
        .unwrap()
        .schedule(&program)
        .unwrap();
    assert_eq!(
        realizations.items[0].realization,
        project_schedule(&direct)[0].realization
    );

    let ApplicationQueryResult::Application(identity) =
        query(&app, ApplicationQuery::Application).unwrap()
    else {
        panic!("expected application revisions")
    };
    let path: EndpointPath = "/tracks/pads/volume_db".parse().unwrap();
    let write = |expected_endpoint_revision| {
        ApplicationCommand::Endpoint(EndpointCommand::Write {
            expected_endpoint_revision,
            path: path.clone(),
            value: EndpointValue::Float(-9.0),
        })
    };
    let stale = app
        .execute(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_application_revision: revision,
            command: write(identity.endpoint_revision - 1),
        })
        .unwrap_err();
    assert_eq!(
        stale.current_endpoint_revision(),
        Some(identity.endpoint_revision)
    );
    assert!(app.runtime().endpoint_writes().is_empty());
    let revision = applied_revision(command(&app, revision, write(identity.endpoint_revision)));
    assert_eq!(revision, 4);
    assert_eq!(app.runtime().endpoint_writes().len(), 1);
    assert_eq!(app.runtime().endpoint_writes()[0].0, path);
    let revision = applied_revision(command(&app, revision, stop()));
    assert_eq!(revision, 5);
    let ApplicationQueryResult::Transport(transport) =
        query(&app, ApplicationQuery::Transport).unwrap()
    else {
        panic!("expected transport")
    };
    assert!(!transport.playing);
    let stale = app
        .execute(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_application_revision: 4,
            command: play(),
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
    let revision = applied_revision(command(&app, 0, open(SOURCE_ONE)));
    let before = document(&app);
    let error = app
        .execute(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_application_revision: revision,
            command: replace(&app, "voice broken on keys = \"60\" |>"),
        })
        .unwrap_err();
    assert!(matches!(
        error,
        ApplicationError::SourceRejected { revision: 2, .. }
    ));
    let after = document(&app);
    assert_eq!(before.sounding, after.sounding);
    assert_eq!(diagnostics(&app, after.revision).len(), 1);
}

#[test]
fn lifecycle_notices_follow_only_accepted_application_receipts() {
    let app = application(ApplicationPortConfig::default());
    let source = format!(
        "@on_load\n    let notice = perform report('loaded')\n\n@on_compile\n    let notice = perform report('compiled')\n\n{SOURCE_ONE}"
    );
    app.runtime().state.lock().unwrap().load_status_override = Some(RuntimeLoadStatus::Pending);
    let pending = command(&app, 0, open(&source));
    let draft = document(&app);
    assert_eq!(
        pending,
        ApplicationCommandOutcome::Pending {
            revision: 0,
            document_revision: draft.draft.as_ref().unwrap().document_revision
        }
    );
    assert!(diagnostics(&app, draft.revision).is_empty());
    assert_eq!(draft.draft, draft.compiled);
    assert!(draft.sounding.is_none());

    app.runtime().state.lock().unwrap().load_status_override = None;
    let loaded = document(&app);
    assert_eq!(loaded.compiled, loaded.sounding);
    assert_eq!(loaded.sounding_runtime_revision, Some(1));
    assert_eq!(
        diagnostics(&app, loaded.revision)
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect::<Vec<_>>(),
        ["@on_compile: compiled", "@on_load: loaded"]
    );
    let revision = applied_revision(command(
        &app,
        loaded.revision,
        replace(&app, &source.replace("Cmaj7", "Dm7")),
    ));
    let edited = document(&app);
    let messages = diagnostics(&app, revision);
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].message, "@on_compile: compiled");

    app.runtime().state.lock().unwrap().load_status_override = Some(RuntimeLoadStatus::Pending);
    let ApplicationCommandOutcome::Pending {
        document_revision, ..
    } = command(
        &app,
        revision,
        replace(&app, &source.replace("compiled", "discarded")),
    )
    else {
        panic!("expected runtime receipt")
    };
    app.runtime().state.lock().unwrap().load_status_override = Some(RuntimeLoadStatus::Rejected {
        reason: "rejected by runtime".into(),
    });
    let rejected_delta = app.refresh().unwrap().unwrap();
    assert_eq!(
        rejected_delta.change,
        ApplicationDeltaKind::SourceCommitRejected { document_revision }
    );
    let rejected = document(&app);
    let messages = diagnostics(&app, rejected.revision);
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].message, "rejected by runtime");
    assert_eq!(rejected.sounding, edited.sounding);
    assert_eq!(rejected.draft, rejected.compiled);
    assert_ne!(rejected.compiled, rejected.sounding);
    assert_eq!(rejected.sounding_runtime_revision, Some(2));
}

#[test]
fn invalid_draft_is_readable_and_can_be_repaired_by_an_exact_batch() {
    let app = application(ApplicationPortConfig::default());
    let source = format!("# β🎼\n{SOURCE_ONE}");
    let revision = applied_revision(command(&app, 0, open(&source)));
    let before = document(&app);
    let document_revision = before.draft.as_ref().unwrap().document_revision;
    let apply = |expected_revision, document_revision, edits| {
        app.execute(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_application_revision: expected_revision,
            command: ApplicationCommand::Document(DocumentCommand::ApplyEdits {
                expected_document_revision: document_revision,
                edits,
            }),
        })
    };
    let read = |kind, document_revision, offset, limit_bytes| {
        query(
            &app,
            ApplicationQuery::DocumentText(ApplicationDocumentRead {
                source: kind,
                document_revision,
                offset,
                limit_bytes,
            }),
        )
        .map(|result| {
            let ApplicationQueryResult::DocumentText(chunk) = result else {
                panic!("expected document text")
            };
            chunk
        })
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
    let stale_replacement = ApplicationCommand::Document(DocumentCommand::Replace {
        expected_document_revision: document_revision - 1,
        source: SOURCE_TWO.into(),
    });
    let stale = app
        .execute(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_application_revision: revision,
            command: stale_replacement,
        })
        .unwrap_err();
    assert_eq!(stale.current_document_revision(), Some(document_revision));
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
    assert_eq!(document(&app), before);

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
    let invalid = document(&app);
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
    let repaired = document(&app);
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
    let subscription = app
        .subscribe(ApplicationSubscriptionRequest {
            version: APPLICATION_PROTOCOL_VERSION,
            channel: ApplicationEventChannel::Application,
            after_revision: 0,
        })
        .unwrap();
    let revision = applied_revision(command(&app, 0, open(SOURCE_ONE)));
    let revision = applied_revision(command(&app, revision, play()));
    let _ = command(&app, revision, stop());

    assert_eq!(subscription.report().dropped_updates, 2);
    assert_eq!(
        subscription.next_update(),
        ApplicationSubscriptionUpdate::ResyncRequired { dropped_updates: 2 }
    );
}

#[test]
fn dropping_a_subscription_releases_an_idle_slot() {
    let app = application(ApplicationPortConfig {
        maximum_subscribers: 1,
        ..ApplicationPortConfig::default()
    });
    let request = ApplicationSubscriptionRequest {
        version: APPLICATION_PROTOCOL_VERSION,
        channel: ApplicationEventChannel::Application,
        after_revision: 0,
    };
    let first = app.subscribe(request).unwrap();
    assert!(matches!(
        app.subscribe(request),
        Err(ApplicationError::SubscriberLimit { limit: 1 })
    ));
    drop(first);
    assert!(app.subscribe(request).is_ok());
}

#[test]
fn change_windows_and_subscriptions_recover_from_eviction() {
    let app = application(ApplicationPortConfig {
        subscription_capacity: 2,
        retained_delta_capacity: 2,
        maximum_subscribers: 2,
    });
    let first = applied_revision(command(&app, 0, open(SOURCE_ONE)));
    let second = applied_revision(command(&app, first, play()));
    let last = applied_revision(command(&app, second, stop()));
    let changes = |after_revision| {
        let ApplicationQueryResult::Changes(changes) = query(
            &app,
            ApplicationQuery::Changes(ApplicationChangeRequest {
                channel: ApplicationEventChannel::Application,
                after_revision,
                limit: 1,
            }),
        )
        .unwrap() else {
            panic!("expected change window")
        };
        changes
    };
    assert_eq!(
        changes(0),
        ApplicationChanges::ResyncRequired {
            current_revision: last,
            oldest_available: first
        }
    );
    for (after, revision) in [(first, second), (second, last)] {
        let ApplicationChanges::Available {
            current_revision,
            changes,
        } = changes(after)
        else {
            panic!("expected retained delta")
        };
        assert_eq!(current_revision, last);
        assert_eq!(changes.len(), 1);
        assert_eq!(
            (changes[0].previous_revision, changes[0].revision),
            (after, revision)
        );
    }
    let subscriber = app
        .subscribe(ApplicationSubscriptionRequest {
            version: APPLICATION_PROTOCOL_VERSION,
            channel: ApplicationEventChannel::Application,
            after_revision: last,
        })
        .unwrap();
    assert_eq!(
        subscriber.next_update(),
        ApplicationSubscriptionUpdate::Pending {}
    );
    let next = applied_revision(command(&app, last, play()));
    let ApplicationSubscriptionUpdate::Change { delta } = subscriber.next_update() else {
        panic!("expected resumed delta")
    };
    assert_eq!((delta.previous_revision, delta.revision), (last, next));
}

#[test]
fn endpoint_pages_use_an_independent_revision_and_bound_encoded_bytes() {
    let descriptor = |path: &str, bytes| {
        EndpointDescriptor::new(
            path.parse().unwrap(),
            "x".repeat(bytes),
            EndpointValueKind::Float,
            EndpointAccess::ReadWrite,
        )
        .unwrap()
    };
    let namespace = EndpointNamespace::new(vec![
        descriptor("/b", MAX_APPLICATION_PAGE_BYTES / 2),
        descriptor("/a", MAX_APPLICATION_PAGE_BYTES / 2),
        descriptor("/c", MAX_APPLICATION_PAGE_BYTES + 1),
    ])
    .unwrap();
    let publication = Arc::new(EndpointPublication::new(EndpointNamespace::default()));
    publication.publish(19, namespace).unwrap();
    let app = LiveApplicationPort::new(
        Arc::new(neume_standard::standard().unwrap().clone()),
        FakeRuntime::new(),
        catalog(),
        publication,
        ApplicationPortConfig::default(),
    )
    .unwrap();
    let ApplicationQueryResult::Application(identity) =
        query(&app, ApplicationQuery::Application).unwrap()
    else {
        panic!("expected application identity")
    };
    assert_eq!((identity.revision, identity.endpoint_revision), (0, 19));
    for (offset, expected_path) in [(0, "/a"), (1, "/b")] {
        let request = ApplicationPageRequest { offset, ..page(19) };
        let ApplicationQueryResult::Endpoints(result) =
            query(&app, ApplicationQuery::Endpoints(request)).unwrap()
        else {
            panic!("expected endpoint page")
        };
        assert_eq!(result.items.len(), 1);
        assert_eq!(result.items[0].path().to_string(), expected_path);
        assert_eq!(result.next_offset, Some(offset + 1));
        assert!(serde_json::to_vec(&result.items).unwrap().len() <= MAX_APPLICATION_PAGE_BYTES);
    }
    assert!(matches!(
        query(
            &app,
            ApplicationQuery::Endpoints(ApplicationPageRequest {
                offset: 2,
                ..page(19)
            })
        ),
        Err(ApplicationError::ProjectionItemTooLarge)
    ));
    assert!(matches!(
        query(
            &app,
            ApplicationQuery::Endpoints(ApplicationPageRequest {
                limit: MAX_APPLICATION_PAGE_ITEMS + 1,
                ..page(19)
            })
        ),
        Err(ApplicationError::InvalidPageLimit)
    ));
    assert!(matches!(
        query(&app, ApplicationQuery::Endpoints(page(18))),
        Err(ApplicationError::StaleEndpointRevision {
            expected: 18,
            current: 19
        })
    ));
}

fn dispatcher(
    app: &LiveApplicationPort<FakeRuntime>,
) -> JsonRpcApplicationDispatcher<'_, FakeRuntime> {
    JsonRpcApplicationDispatcher::new(app, LocalAuthPolicy::new("secret").unwrap())
}

fn local_context() -> LocalRequestContext<'static> {
    LocalRequestContext {
        origin: LocalClientOrigin::Loopback,
        bearer: Some("secret"),
    }
}

fn rpc_request(method: &str, params: Value) -> Value {
    let mut request = json!({"jsonrpc": "2.0", "id": 1, "method": method});
    request["params"] = params;
    request
}

fn call(
    connection: &mut JsonRpcApplicationConnection<'_, FakeRuntime>,
    method: &str,
    params: Value,
) -> Value {
    connection.handle(&rpc_request(method, params)).unwrap()
}

fn subscription_request(after_revision: u64) -> Value {
    json!(ApplicationSubscriptionRequest {
        version: APPLICATION_PROTOCOL_VERSION,
        channel: ApplicationEventChannel::Application,
        after_revision,
    })
}

fn subscription_cursor(subscription_id: u64) -> Value {
    json!({"version": APPLICATION_PROTOCOL_VERSION, "subscription_id": subscription_id})
}

fn negotiate_request() -> Value {
    rpc_request(
        "neume/negotiate",
        json!({"versions": [APPLICATION_PROTOCOL_VERSION]}),
    )
}

fn framed_input(requests: &[Value]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for request in requests {
        neume_jsonrpc::write_message(&mut bytes, request).unwrap();
    }
    bytes
}

fn stdio_replies(
    dispatcher: &JsonRpcApplicationDispatcher<'_, FakeRuntime>,
    input: &[u8],
) -> Vec<Value> {
    let mut output = Vec::new();
    serve_stdio(
        dispatcher,
        input,
        &mut output,
        LocalRequestContext {
            origin: LocalClientOrigin::LocalProcess,
            ..local_context()
        },
    )
    .unwrap();
    let mut output = BufReader::new(Cursor::new(output));
    let mut replies = Vec::new();
    while let Some(reply) =
        neume_jsonrpc::read_message(&mut output, MAX_APPLICATION_MESSAGE_BYTES).unwrap()
    {
        replies.push(reply);
    }
    replies
}

fn websocket_reply(
    connection: &mut WebSocketApplicationConnection<'_, FakeRuntime>,
    payload: &[u8],
) -> Value {
    let Some(WebSocketOutput::Text(text)) = connection.receive(WebSocketInput::Text(payload))
    else {
        panic!("expected one JSON-RPC text frame")
    };
    serde_json::from_str(&text).unwrap()
}

#[test]
fn both_transports_authenticate_before_decoding() {
    let app = application(ApplicationPortConfig::default());
    let dispatcher = dispatcher(&app);
    let framed = framed_input(&[negotiate_request()]);
    for (context, expected) in [
        (
            LocalRequestContext {
                origin: LocalClientOrigin::Remote,
                ..local_context()
            },
            "remote",
        ),
        (
            LocalRequestContext {
                bearer: Some("wrong"),
                ..local_context()
            },
            "authentication",
        ),
    ] {
        let mut output = Vec::new();
        let error = serve_stdio(&dispatcher, framed.as_slice(), &mut output, context).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains(expected));
        assert!(output.is_empty());
        assert!(matches!(
            WebSocketApplicationConnection::connect(&dispatcher, context),
            Err(JsonRpcAdapterError::RemoteClientRejected | JsonRpcAdapterError::Unauthorized)
        ));
    }
}

#[test]
fn stdio_and_websocket_dispatch_the_same_json_rpc_payloads() {
    let app = application(ApplicationPortConfig::default());
    let dispatcher = dispatcher(&app);
    let requests = [
        negotiate_request(),
        rpc_request(
            "neume/query",
            json!(ApplicationQueryEnvelope {
                version: APPLICATION_PROTOCOL_VERSION,
                query: ApplicationQuery::Transport,
            }),
        ),
        rpc_request("neume/missing", json!({})),
    ];
    let stdio = stdio_replies(&dispatcher, &framed_input(&requests));
    let mut websocket =
        WebSocketApplicationConnection::connect(&dispatcher, local_context()).unwrap();
    let websocket: Vec<_> = requests
        .iter()
        .map(|request| websocket_reply(&mut websocket, &serde_json::to_vec(request).unwrap()))
        .collect();
    assert_eq!(stdio, websocket);
    let negotiated: ApplicationNegotiation =
        serde_json::from_value(stdio[0]["result"].clone()).unwrap();
    assert_eq!(negotiated.version, APPLICATION_PROTOCOL_VERSION);
    assert_eq!(
        serde_json::to_value(negotiated).unwrap(),
        stdio[0]["result"]
    );
    assert_eq!(stdio[2]["error"]["code"], -32601);
}

#[test]
fn jsonrpc_document_contract_checks_revisions_and_dto_fields() {
    let app = application(ApplicationPortConfig::default());
    let revision = applied_revision(command(&app, 0, open(SOURCE_ONE)));
    let dispatcher = dispatcher(&app);
    let mut connection = dispatcher
        .connect(local_context(), SubscriptionDelivery::Pull)
        .unwrap();
    let mut query = |name, read: Value| {
        call(
            &mut connection,
            "neume/query",
            json!({
                "version": APPLICATION_PROTOCOL_VERSION,
                "query": if read.is_null() { json!({"view":name}) } else { json!({"view":name,"request":read}) },
            }),
        )
    };
    let response = query("document", Value::Null);
    let snapshot: ApplicationDocumentSnapshot =
        serde_json::from_value(response["result"]["data"].clone()).unwrap();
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
        serde_json::from_value(response["result"]["data"].clone()).unwrap();
    assert_eq!(chunk.text, SOURCE_ONE[..16]);
    assert_eq!(chunk.next_offset, Some(16));
    let mut malformed = json!(request);
    malformed["unknown"] = json!(true);
    assert_eq!(query("document_text", malformed)["error"]["code"], -32602);
    let stale = call(
        &mut connection,
        "neume/command",
        json!({
            "version": APPLICATION_PROTOCOL_VERSION, "expected_application_revision": revision,
            "command": {"family":"document", "request": {
                "operation": "apply_edits", "expected_document_revision": document_revision - 1, "edits": []
            }},
        }),
    );
    assert_eq!(
        stale["error"]["data"]["current_document_revision"],
        document_revision
    );
    assert_eq!(stale["error"]["data"]["kind"], "stale_document_revision");
    assert_eq!(document(&app).revision, revision);
}

#[test]
fn generation_one_and_malformed_generation_two_requests_are_rejected() {
    let app = application(ApplicationPortConfig::default());
    let dispatcher = dispatcher(&app);
    let mut connection = dispatcher
        .connect(local_context(), SubscriptionDelivery::Pull)
        .unwrap();
    let mut request = |method, params| call(&mut connection, method, params);
    let legacy = ProtocolVersion { major: 1, minor: 0 };
    let unsupported = request("neume/negotiate", json!({"versions":[legacy]}));
    assert_eq!(
        unsupported["error"]["data"]["kind"],
        "unsupported_protocol_version"
    );
    let old_command = request(
        "neume/command",
        json!({"envelope":{"version":legacy,"expected_revision":0,"command":{"command":"play"}}}),
    );
    assert_eq!(old_command["error"]["code"], -32602);
    let mut command = json!(ApplicationCommandEnvelope {
        version: legacy,
        expected_application_revision: 0,
        command: play()
    });
    let unsupported = request("neume/command", command.clone());
    assert_eq!(
        unsupported["error"]["data"]["kind"],
        "unsupported_protocol_version"
    );
    command["version"] = json!(APPLICATION_PROTOCOL_VERSION);
    command["command"]["request"]["raw"] = json!("Play");
    assert_eq!(request("neume/command", command)["error"]["code"], -32602);
    let unsupported_family = request(
        "neume/command",
        json!({
            "version":APPLICATION_PROTOCOL_VERSION, "expected_application_revision":0,
            "command":{"family":"mixer","request":{"operation":"set_gain"}},
        }),
    );
    assert_eq!(unsupported_family["error"]["code"], -32602);
    let old_snapshot = request(
        "neume/query",
        json!({"version":APPLICATION_PROTOCOL_VERSION,"query":{"view":"snapshot"}}),
    );
    assert_eq!(old_snapshot["error"]["code"], -32602);
    assert_eq!(
        request("neume/subscriptionNext", json!({"subscription_id":1}))["error"]["code"],
        -32601
    );
    assert_eq!(
        request("neume/poll", json!({"subscription_id":1}))["error"]["code"],
        -32602
    );
    assert_eq!(document(&app).revision, 0);
    assert!(!app.runtime().snapshot().playing);
}

#[test]
fn connection_local_subscription_ownership_releases_slots() {
    let app = application(ApplicationPortConfig {
        maximum_subscribers: 1,
        ..ApplicationPortConfig::default()
    });
    let dispatcher = dispatcher(&app);
    let mut first = dispatcher
        .connect(local_context(), SubscriptionDelivery::Pull)
        .unwrap();
    let mut second = dispatcher
        .connect(local_context(), SubscriptionDelivery::Pull)
        .unwrap();
    let subscribed = call(&mut first, "neume/subscribe", subscription_request(0));
    let id = subscribed["result"]["subscription_id"].as_u64().unwrap();
    assert_eq!(
        call(&mut first, "neume/subscribe", subscription_request(0))["error"]["data"]["kind"],
        "subscription_already_active"
    );
    assert_eq!(
        call(&mut second, "neume/unsubscribe", subscription_cursor(id))["result"]["removed"],
        false
    );
    assert_eq!(
        call(&mut second, "neume/subscribe", subscription_request(0))["error"]["data"]["kind"],
        "subscriber_limit"
    );
    assert_eq!(
        call(&mut first, "neume/unsubscribe", subscription_cursor(id))["result"]["removed"],
        true
    );
    assert!(
        call(&mut second, "neume/subscribe", subscription_request(0))
            .get("result")
            .is_some()
    );
    second.close();
    assert!(second.handle(&negotiate_request()).is_none());
    assert!(
        call(&mut first, "neume/subscribe", subscription_request(0))
            .get("result")
            .is_some()
    );
}

#[test]
fn stdio_framing_retains_subscriptions_within_a_stream_and_cleans_up_at_eof() {
    let app = application(ApplicationPortConfig {
        maximum_subscribers: 1,
        ..ApplicationPortConfig::default()
    });
    let dispatcher = dispatcher(&app);
    let input = framed_input(&[
        rpc_request("neume/subscribe", subscription_request(0)),
        rpc_request("neume/poll", subscription_cursor(1)),
    ]);
    let replies = stdio_replies(&dispatcher, &input);
    assert_eq!(replies[0]["result"]["status"], "subscribed");
    assert_eq!(replies[1]["result"]["status"], "pending");
    let replies = stdio_replies(&dispatcher, &input);
    assert_eq!(replies[0]["result"]["status"], "subscribed");
    assert_eq!(replies[0]["result"]["subscription_id"], 2);
    assert_eq!(replies[1]["error"]["data"]["kind"], "unknown_subscription");
}

#[test]
fn jsonrpc_poll_settles_the_source_receipt_for_a_pull_connection() {
    let app = application(ApplicationPortConfig::default());
    let dispatcher = dispatcher(&app);
    let mut connection = dispatcher
        .connect(local_context(), SubscriptionDelivery::Pull)
        .unwrap();
    let subscription = call(&mut connection, "neume/subscribe", subscription_request(0));
    let id = subscription["result"]["subscription_id"].as_u64().unwrap();
    app.runtime().state.lock().unwrap().load_status_override = Some(RuntimeLoadStatus::Pending);
    let pending = call(
        &mut connection,
        "neume/command",
        json!(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_application_revision: 0,
            command: open(SOURCE_ONE),
        }),
    );
    assert_eq!(pending["result"]["status"], "pending");
    let document_revision = pending["result"]["document_revision"].as_u64().unwrap();
    assert_eq!(
        call(&mut connection, "neume/poll", subscription_cursor(id))["result"]["status"],
        "pending"
    );
    app.runtime().state.lock().unwrap().load_status_override = None;
    let settled = call(&mut connection, "neume/poll", subscription_cursor(id));
    assert_eq!(settled["result"]["status"], "change");
    assert_eq!(
        settled["result"]["delta"]["change"]["kind"],
        "source_loaded"
    );
    assert_eq!(
        settled["result"]["delta"]["change"]["document_revision"],
        document_revision
    );
    assert_eq!(
        call(&mut connection, "neume/poll", subscription_cursor(id))["result"]["status"],
        "pending"
    );
}

#[test]
fn malformed_json_stays_inside_its_frame_and_notifications_have_no_reply() {
    let app = application(ApplicationPortConfig::default());
    let dispatcher = dispatcher(&app);
    let mut notification = negotiate_request();
    notification.as_object_mut().unwrap().remove("id");
    let mut invalid_id = negotiate_request();
    invalid_id["id"] = json!(true);
    let mut input = b"Content-Length: 1\r\n\r\n{".to_vec();
    input.extend(framed_input(&[
        notification.clone(),
        invalid_id.clone(),
        negotiate_request(),
    ]));
    let replies = stdio_replies(&dispatcher, &input);
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert!(replies[0]["id"].is_null());
    assert_eq!(replies[1]["error"]["code"], -32600);
    assert!(replies[1]["id"].is_null());

    let mut websocket =
        WebSocketApplicationConnection::connect(&dispatcher, local_context()).unwrap();
    assert_eq!(websocket_reply(&mut websocket, b"{"), replies[0]);
    assert!(
        websocket
            .receive(WebSocketInput::Text(
                &serde_json::to_vec(&notification).unwrap()
            ))
            .is_none()
    );
    assert_eq!(
        websocket_reply(&mut websocket, &serde_json::to_vec(&invalid_id).unwrap()),
        replies[1]
    );
    assert_eq!(
        websocket_reply(
            &mut websocket,
            &serde_json::to_vec(&negotiate_request()).unwrap()
        ),
        replies[2]
    );
}

#[test]
fn transports_bound_messages_and_websocket_handles_control_events() {
    let app = application(ApplicationPortConfig::default());
    let dispatcher = dispatcher(&app);
    let oversized = format!(
        "Content-Length: {}\r\n\r\n",
        MAX_APPLICATION_MESSAGE_BYTES + 1
    );
    let mut output = Vec::new();
    let error = serve_stdio(
        &dispatcher,
        oversized.as_bytes(),
        &mut output,
        local_context(),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(output.is_empty());

    let oversized = vec![b' '; MAX_APPLICATION_MESSAGE_BYTES + 1];
    let invalid_control = [0; 126];
    for (input, code) in [
        (WebSocketInput::Text(&oversized), 1009),
        (WebSocketInput::Text(b"\xff"), 1007),
        (WebSocketInput::Binary, 1003),
        (WebSocketInput::Ping(&invalid_control), 1002),
        (WebSocketInput::Pong(&invalid_control), 1002),
    ] {
        let mut websocket =
            WebSocketApplicationConnection::connect(&dispatcher, local_context()).unwrap();
        assert_eq!(
            websocket.receive(input),
            Some(WebSocketOutput::Close(Some(code)))
        );
        assert!(websocket.receive(WebSocketInput::Ping(b"late")).is_none());
        assert!(websocket.next_outgoing().is_none());
    }

    let mut websocket =
        WebSocketApplicationConnection::connect(&dispatcher, local_context()).unwrap();
    assert_eq!(
        websocket.receive(WebSocketInput::Ping(b"Hello")),
        Some(WebSocketOutput::Pong(b"Hello".to_vec()))
    );
    assert!(websocket.receive(WebSocketInput::Pong(b"Hello")).is_none());
    assert_eq!(
        websocket.receive(WebSocketInput::Close(Some(1000))),
        Some(WebSocketOutput::Close(Some(1000)))
    );
    assert!(websocket.receive(WebSocketInput::Close(None)).is_none());
}

#[test]
fn websocket_push_settles_receipts_without_a_poll_request() {
    let app = application(ApplicationPortConfig::default());
    let dispatcher = dispatcher(&app);
    let mut websocket =
        WebSocketApplicationConnection::connect(&dispatcher, local_context()).unwrap();
    let subscribe = rpc_request("neume/subscribe", subscription_request(0));
    let subscribed = websocket_reply(&mut websocket, &serde_json::to_vec(&subscribe).unwrap());
    let id = subscribed["result"]["subscription_id"].as_u64().unwrap();
    let poll = rpc_request("neume/poll", subscription_cursor(id));
    let rejected_poll = websocket_reply(&mut websocket, &serde_json::to_vec(&poll).unwrap());
    assert_eq!(rejected_poll["error"]["code"], -32601);

    app.runtime().state.lock().unwrap().load_status_override = Some(RuntimeLoadStatus::Pending);
    let open = rpc_request(
        "neume/command",
        json!(ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_application_revision: 0,
            command: open(SOURCE_ONE),
        }),
    );
    let pending = websocket_reply(&mut websocket, &serde_json::to_vec(&open).unwrap());
    assert_eq!(pending["result"]["status"], "pending");
    assert!(websocket.next_outgoing().is_none());
    app.runtime().state.lock().unwrap().load_status_override = None;
    let Some(WebSocketOutput::Text(message)) = websocket.next_outgoing() else {
        panic!("expected a pushed receipt")
    };
    let message: Value = serde_json::from_str(&message).unwrap();
    assert_eq!(message["method"], "neume/change");
    assert!(message.get("id").is_none());
    assert_eq!(message["params"]["subscription_id"], id);
    assert_eq!(
        message["params"]["delta"]["change"]["document_revision"],
        pending["result"]["document_revision"]
    );
    assert!(websocket.next_outgoing().is_none());
}

#[test]
fn slow_websocket_writer_gets_one_terminal_resync_and_can_subscribe_again() {
    let app = application(ApplicationPortConfig {
        subscription_capacity: 1,
        maximum_subscribers: 1,
        ..ApplicationPortConfig::default()
    });
    let dispatcher = dispatcher(&app);
    let mut websocket =
        WebSocketApplicationConnection::connect(&dispatcher, local_context()).unwrap();
    let subscribe = |websocket: &mut WebSocketApplicationConnection<'_, FakeRuntime>, revision| {
        let request = rpc_request("neume/subscribe", subscription_request(revision));
        websocket_reply(websocket, &serde_json::to_vec(&request).unwrap())
    };
    let admitted = subscribe(&mut websocket, 0);
    let id = admitted["result"]["subscription_id"].as_u64().unwrap();

    // Simulate a blocked writer by leaving the adapter's outgoing side idle.
    let revision = applied_revision(command(&app, 0, open(SOURCE_ONE)));
    let revision = applied_revision(command(&app, revision, play()));
    let revision = applied_revision(command(&app, revision, stop()));
    let Some(WebSocketOutput::Text(message)) = websocket.next_outgoing() else {
        panic!("expected a terminal resync notification")
    };
    let message: Value = serde_json::from_str(&message).unwrap();
    assert_eq!(message["method"], "neume/resync_required");
    assert!(message.get("id").is_none());
    assert_eq!(
        message["params"],
        json!({"subscription_id": id, "dropped_updates": 2})
    );
    assert!(websocket.next_outgoing().is_none());
    assert_eq!(
        subscribe(&mut websocket, revision)["result"]["status"],
        "subscribed"
    );
    let revised = applied_revision(command(&app, revision, play()));
    let Some(WebSocketOutput::Text(message)) = websocket.next_outgoing() else {
        panic!("expected a current-revision change")
    };
    let message: Value = serde_json::from_str(&message).unwrap();
    assert_eq!(message["params"]["delta"]["revision"], revised);

    websocket.disconnect();
    assert!(websocket.next_outgoing().is_none());
    let mut fresh = WebSocketApplicationConnection::connect(&dispatcher, local_context()).unwrap();
    assert_eq!(
        subscribe(&mut fresh, revised)["result"]["status"],
        "subscribed"
    );
    assert_eq!(
        fresh.receive(WebSocketInput::Close(None)),
        Some(WebSocketOutput::Close(None))
    );
    let mut reopened =
        WebSocketApplicationConnection::connect(&dispatcher, local_context()).unwrap();
    assert_eq!(
        subscribe(&mut reopened, revised)["result"]["status"],
        "subscribed"
    );
}

#[test]
fn stdio_writer_failure_releases_the_subscription_slot() {
    struct DisconnectedWriter;
    impl Write for DisconnectedWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let app = application(ApplicationPortConfig {
        maximum_subscribers: 1,
        ..ApplicationPortConfig::default()
    });
    let dispatcher = dispatcher(&app);
    let input = framed_input(&[rpc_request("neume/subscribe", subscription_request(0))]);
    let error = serve_stdio(
        &dispatcher,
        input.as_slice(),
        DisconnectedWriter,
        local_context(),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(
        stdio_replies(&dispatcher, &input)[0]["result"]["status"],
        "subscribed"
    );
}

#[test]
fn stalled_stdio_writer_does_not_hold_the_application_gate() {
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    struct StalledWriter {
        started: Option<Sender<()>>,
        release: Receiver<()>,
    }

    impl Write for StalledWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if let Some(started) = self.started.take() {
                started.send(()).unwrap();
                self.release.recv().unwrap();
            }
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let app = application(ApplicationPortConfig::default());
    let dispatcher = dispatcher(&app);
    let input = framed_input(&[rpc_request("neume/subscribe", subscription_request(0))]);
    std::thread::scope(|scope| {
        let (started, writer_ready) = channel();
        let (release, write_pause) = channel();
        let writer = StalledWriter {
            started: Some(started),
            release: write_pause,
        };
        let dispatcher = &dispatcher;
        let input = input.as_slice();
        let serving = scope.spawn(move || serve_stdio(dispatcher, input, writer, local_context()));
        if let Err(error) = writer_ready.recv_timeout(Duration::from_secs(5)) {
            drop(release);
            panic!("stdio writer never started: {error}");
        }
        let (applied, outcome) = channel();
        let app = &app;
        scope.spawn(move || applied.send(command(app, 0, play())).unwrap());
        let result = outcome.recv_timeout(Duration::from_secs(5));
        release.send(()).unwrap();
        assert_eq!(applied_revision(result.unwrap()), 1);
        serving.join().unwrap().unwrap();
    });
}

#[test]
fn public_command_json_has_no_callback_command_variants() {
    let value = serde_json::to_string(&ApplicationCommandEnvelope {
        version: APPLICATION_PROTOCOL_VERSION,
        expected_application_revision: 0,
        command: play(),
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
    assert!(value.contains("\"operation\":\"play\""));
}

#[test]
fn generation_two_command_families_round_trip() {
    for command in [
        open(SOURCE_ONE),
        ApplicationCommand::Document(DocumentCommand::Replace {
            expected_document_revision: 8,
            source: SOURCE_TWO.into(),
        }),
        ApplicationCommand::Document(DocumentCommand::ApplyEdits {
            expected_document_revision: 8,
            edits: vec![ApplicationSourceEdit {
                start: 1,
                end: 3,
                replacement: "β".into(),
            }],
        }),
        play(),
        stop(),
        ApplicationCommand::Endpoint(EndpointCommand::Write {
            expected_endpoint_revision: 42,
            path: "/tracks/pads/volume_db".parse().unwrap(),
            value: EndpointValue::Float(-4.0),
        }),
    ] {
        let envelope = ApplicationCommandEnvelope {
            version: APPLICATION_PROTOCOL_VERSION,
            expected_application_revision: 9,
            command,
        };
        let encoded = serde_json::to_value(&envelope).unwrap();
        assert_eq!(
            serde_json::from_value::<ApplicationCommandEnvelope>(encoded).unwrap(),
            envelope
        );
    }
}
