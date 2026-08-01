//! Project persistence acceptance for bounded identity-checked plugin state.

use std::sync::{Arc, Mutex};

use neume_live::{
    AuthoredPluginFormat, LivePlugins, MAX_PROJECT_FILE_BYTES, PluginInstanceFingerprint,
    PluginStateDiagnostic, Project, ProjectError, Session, Track,
};
use neume_rt::{
    MAX_PLUGIN_STATE_BYTES, OpaquePluginState, PluginEvent, PluginHost, PluginHostError,
    PluginParam, PluginParamFlags, PluginStateFormat, PluginStateIdentity,
};

struct CooperativeHost {
    format: PluginStateFormat,
    native_id: String,
    state: Arc<Mutex<Vec<u8>>>,
    parameter: f32,
    supports_state: bool,
}

impl PluginHost for CooperativeHost {
    fn activate(&mut self, _: f32, _: usize) -> Result<(), PluginHostError> {
        self.state.lock().expect("state lock").clear();
        Ok(())
    }

    fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        _: &[PluginEvent],
    ) -> Result<(), PluginHostError> {
        output.copy_from_slice(input);
        Ok(())
    }

    fn deactivate(&mut self) {}

    fn params(&self) -> Vec<PluginParam> {
        vec![PluginParam {
            id: 7,
            name: "tone".to_owned(),
            min: 0.0,
            max: 1.0,
            default: 0.5,
            value: self.parameter,
            flags: PluginParamFlags::default(),
        }]
    }

    fn set_param(&mut self, id: u32, value: f32) -> Result<(), PluginHostError> {
        if id != 7 {
            return Err(PluginHostError::HostFailure("unknown parameter".to_owned()));
        }
        self.parameter = value;
        Ok(())
    }

    fn get_param(&self, id: u32) -> Option<f32> {
        (id == 7).then_some(self.parameter)
    }

    fn lookup_param_id(&self, name: &str) -> Option<u32> {
        (name == "tone").then_some(7)
    }

    fn plugin_name(&self) -> &'static str {
        "cooperative state fixture"
    }

    fn plugin_vendor(&self) -> &'static str {
        "neume tests"
    }

    fn capture_state(
        &mut self,
        max_bytes: usize,
    ) -> Result<Option<OpaquePluginState>, PluginHostError> {
        if !self.supports_state {
            return Ok(None);
        }
        let payload = self.state.lock().expect("state lock").clone();
        if payload.len() > max_bytes {
            return Err(PluginHostError::StateTooLarge {
                limit: max_bytes,
                actual: Some(payload.len()),
            });
        }
        Ok(Some(OpaquePluginState {
            identity: PluginStateIdentity {
                format: self.format,
                stable_id: self.native_id.clone(),
            },
            payload,
        }))
    }

    fn restore_state(
        &mut self,
        state: &OpaquePluginState,
        max_bytes: usize,
    ) -> Result<(), PluginHostError> {
        let expected = PluginStateIdentity {
            format: self.format,
            stable_id: self.native_id.clone(),
        };
        if state.identity != expected {
            return Err(PluginHostError::StateIdentityMismatch {
                expected,
                actual: state.identity.clone(),
            });
        }
        if state.payload.len() > max_bytes {
            return Err(PluginHostError::StateTooLarge {
                limit: max_bytes,
                actual: Some(state.payload.len()),
            });
        }
        self.state
            .lock()
            .expect("state lock")
            .clone_from(&state.payload);
        Ok(())
    }
}

fn fixture(
    clap_state: Arc<Mutex<Vec<u8>>>,
    vst3_state: Arc<Mutex<Vec<u8>>>,
    clap_id: &str,
) -> (Session, LivePlugins) {
    let mut session = Session::new("plugin state persistence");
    session.add_track(Track::midi("clap_voice", 0));
    session.add_track(Track::midi("vst3_voice", 1));
    let clap_fingerprint = PluginInstanceFingerprint::new(
        "clap_voice",
        "clap_bus",
        AuthoredPluginFormat::Clap,
        "/plugins/cooperative.clap",
        "org.neume.cooperative",
        None,
    );
    let vst3_fingerprint = PluginInstanceFingerprint::new(
        "vst3_voice",
        "vst3_bus",
        AuthoredPluginFormat::Vst3,
        "/plugins/Cooperative.vst3",
        "00112233445566778899aabbccddeeff",
        None,
    );
    let mut plugins = LivePlugins::empty_for(2);
    plugins.instruments = vec![
        Some(Box::new(CooperativeHost {
            format: PluginStateFormat::Clap,
            native_id: clap_id.to_owned(),
            state: clap_state,
            parameter: 0.25,
            supports_state: true,
        })),
        Some(Box::new(CooperativeHost {
            format: PluginStateFormat::Vst3,
            native_id: "00112233445566778899aabbccddeeff".to_owned(),
            state: vst3_state,
            parameter: 0.75,
            supports_state: true,
        })),
    ];
    plugins.plugin_instances = vec![clap_fingerprint, vst3_fingerprint];
    (session, plugins)
}

#[test]
fn cooperative_clap_and_vst3_state_round_trip_with_parameters() {
    let source_clap = Arc::new(Mutex::new(b"clap opaque state".to_vec()));
    let source_vst3 = Arc::new(Mutex::new(b"vst3 opaque state".to_vec()));
    let (session, mut source_plugins) = fixture(
        Arc::clone(&source_clap),
        Arc::clone(&source_vst3),
        "org.neume.cooperative",
    );
    let mut project = Project::from_session(
        &session,
        &source_plugins,
        "state.neu",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    );
    assert!(
        project
            .capture_plugin_states(&session, &mut source_plugins)
            .is_empty()
    );
    assert!((project.tracks[0].plugin_param_overrides[0].value - 0.25).abs() < f32::EPSILON);
    assert!((project.tracks[1].plugin_param_overrides[0].value - 0.75).abs() < f32::EPSILON);
    assert!(
        project
            .tracks
            .iter()
            .all(|track| track.plugin_state.is_some())
    );

    let directory = tempfile::tempdir().expect("temp directory");
    let path = directory.path().join("state.neume-project");
    project.save(&path).expect("bounded project saves");
    let loaded = Project::load(&path).expect("bounded project loads");

    let restored_clap = Arc::new(Mutex::new(Vec::new()));
    let restored_vst3 = Arc::new(Mutex::new(Vec::new()));
    let (_, mut target_plugins) = fixture(
        Arc::clone(&restored_clap),
        Arc::clone(&restored_vst3),
        "org.neume.cooperative",
    );
    assert!(
        loaded
            .restore_plugin_states(&session, &mut target_plugins)
            .is_empty()
    );
    assert_eq!(
        *restored_clap.lock().expect("state lock"),
        *source_clap.lock().expect("state lock")
    );
    assert_eq!(
        *restored_vst3.lock().expect("state lock"),
        *source_vst3.lock().expect("state lock")
    );
}

#[test]
fn changed_missing_and_incompatible_plugins_fail_visibly() {
    let (session, mut source_plugins) = fixture(
        Arc::new(Mutex::new(vec![1, 2, 3])),
        Arc::new(Mutex::new(vec![4, 5, 6])),
        "org.neume.cooperative",
    );
    let mut project = Project::from_session(&session, &source_plugins, "state.neu", "sha");
    assert!(
        project
            .capture_plugin_states(&session, &mut source_plugins)
            .is_empty()
    );

    let (_, mut changed) = fixture(
        Arc::new(Mutex::new(Vec::new())),
        Arc::new(Mutex::new(Vec::new())),
        "org.neume.cooperative",
    );
    changed.plugin_instances[0].path = "/plugins/changed.clap".to_owned();
    let diagnostics = project.restore_plugin_states(&session, &mut changed);
    assert!(diagnostics.iter().any(|diagnostic| matches!(
        diagnostic,
        PluginStateDiagnostic::IdentityMismatch { track, .. } if track == "clap_voice"
    )));

    let mut missing = LivePlugins::empty_for(session.tracks.len());
    let diagnostics = project.restore_plugin_states(&session, &mut missing);
    assert!(diagnostics.iter().any(|diagnostic| matches!(
        diagnostic,
        PluginStateDiagnostic::MissingPlugin { track } if track == "clap_voice"
    )));

    let (_, mut incompatible) = fixture(
        Arc::new(Mutex::new(Vec::new())),
        Arc::new(Mutex::new(Vec::new())),
        "org.neume.other",
    );
    let diagnostics = project.restore_plugin_states(&session, &mut incompatible);
    assert!(diagnostics.iter().any(|diagnostic| matches!(
        diagnostic,
        PluginStateDiagnostic::RestoreFailed { track, .. } if track == "clap_voice"
    )));
}

#[test]
fn restore_resolves_hosts_by_stable_track_name_after_reordering() {
    let (source_session, mut source_plugins) = fixture(
        Arc::new(Mutex::new(vec![1, 2, 3])),
        Arc::new(Mutex::new(vec![4, 5, 6])),
        "org.neume.cooperative",
    );
    let mut project = Project::from_session(&source_session, &source_plugins, "state.neu", "sha");
    assert!(
        project
            .capture_plugin_states(&source_session, &mut source_plugins)
            .is_empty()
    );

    let clap = Arc::new(Mutex::new(Vec::new()));
    let vst3 = Arc::new(Mutex::new(Vec::new()));
    let (mut reordered_session, mut reordered_plugins) = fixture(
        Arc::clone(&clap),
        Arc::clone(&vst3),
        "org.neume.cooperative",
    );
    reordered_session.tracks.swap(0, 1);
    reordered_plugins.instruments.swap(0, 1);

    assert!(
        project
            .restore_plugin_states(&reordered_session, &mut reordered_plugins)
            .is_empty()
    );
    assert_eq!(*clap.lock().expect("state lock"), [1, 2, 3]);
    assert_eq!(*vst3.lock().expect("state lock"), [4, 5, 6]);
}

#[test]
fn exact_device_recheck_does_not_erase_restored_native_state() {
    let (session, mut source_plugins) = fixture(
        Arc::new(Mutex::new(vec![1, 2, 3])),
        Arc::new(Mutex::new(vec![4, 5, 6])),
        "org.neume.cooperative",
    );
    let mut project = Project::from_session(&session, &source_plugins, "state.neu", "sha");
    assert!(
        project
            .capture_plugin_states(&session, &mut source_plugins)
            .is_empty()
    );

    let clap = Arc::new(Mutex::new(vec![99]));
    let vst3 = Arc::new(Mutex::new(vec![98]));
    let (_, mut target_plugins) = fixture(
        Arc::clone(&clap),
        Arc::clone(&vst3),
        "org.neume.cooperative",
    );
    target_plugins
        .prepare_for_device(session.tracks.len(), 48_000.0, 512)
        .unwrap();
    assert!(
        project
            .restore_plugin_states(&session, &mut target_plugins)
            .is_empty()
    );
    target_plugins
        .prepare_for_device(session.tracks.len(), 48_000.0, 512)
        .unwrap();

    assert_eq!(*clap.lock().expect("state lock"), [1, 2, 3]);
    assert_eq!(*vst3.lock().expect("state lock"), [4, 5, 6]);
}

#[test]
fn untrusted_or_oversized_state_never_reaches_restore() {
    let (session, mut plugins) = fixture(
        Arc::new(Mutex::new(vec![7, 8, 9])),
        Arc::new(Mutex::new(vec![10, 11, 12])),
        "org.neume.cooperative",
    );
    let mut project = Project::from_session(&session, &plugins, "state.neu", "sha");
    assert!(
        project
            .capture_plugin_states(&session, &mut plugins)
            .is_empty()
    );
    project.tracks[0]
        .plugin_state
        .as_mut()
        .expect("CLAP state")
        .payload_hex
        .replace_range(0..2, "ff");

    let directory = tempfile::tempdir().expect("temp directory");
    let path = directory.path().join("tampered.neume-project");
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&project).expect("serialize fixture"),
    )
    .expect("write fixture");
    assert!(matches!(
        Project::load(&path),
        Err(ProjectError::InvalidPluginState { .. })
    ));

    let oversized = Arc::new(Mutex::new(vec![0; MAX_PLUGIN_STATE_BYTES + 1]));
    let (_, mut oversized_plugins) = fixture(
        oversized,
        Arc::new(Mutex::new(Vec::new())),
        "org.neume.cooperative",
    );
    let mut bounded = Project::from_session(&session, &oversized_plugins, "state.neu", "sha");
    let diagnostics = bounded.capture_plugin_states(&session, &mut oversized_plugins);
    assert!(diagnostics.iter().any(|diagnostic| matches!(
        diagnostic,
        PluginStateDiagnostic::CaptureFailed { track, reason }
            if track == "clap_voice" && reason.contains("exceeding")
    )));
    assert!(bounded.tracks[0].plugin_state.is_none());
}

#[test]
fn oversized_project_is_rejected_before_json_allocation() {
    let directory = tempfile::tempdir().expect("temp directory");
    let path = directory.path().join("oversized.neume-project");
    let file = std::fs::File::create(&path).expect("create sparse fixture");
    file.set_len(MAX_PROJECT_FILE_BYTES + 1)
        .expect("size sparse fixture");

    assert!(matches!(
        Project::load(&path),
        Err(ProjectError::ProjectTooLarge { limit, actual })
            if limit == MAX_PROJECT_FILE_BYTES && actual == MAX_PROJECT_FILE_BYTES + 1
    ));
}
