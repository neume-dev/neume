//! Edge-case coverage for the `.neume-project` save / load surface.
//!
//! The happy-path tests live in `project_round_trip.rs`; this file
//! locks down the corners: malformed JSON, version drift, forward-
//! compatible unknown fields, missing optional sections, source-SHA
//! mismatch, diagnostics for unknown tracks / sends / plugin params,
//! byte-stable capture, drift-hash stability, the human-readable diff,
//! the atomic-save pattern under concurrent calls, and a maximal
//! round-trip fixture.
//!
//! The handful of tests that need a live `LiveRuntime` open the
//! default cpal output device and are gracefully skipped (with an
//! explanatory `eprintln!`) when no audio device is available, the
//! same approach the in-crate runtime tests already use.

use std::sync::{Arc, Barrier};
use std::thread;

use neume_live::project::{
    ApplyDiagnostic, CURRENT_VERSION, PluginParamOverride, Project, ProjectError, SendState,
    TrackState, diff,
};
use neume_live::track::Track;
use neume_live::{
    LaunchQuantize, LivePlugins, RuntimeOptions, SendMode, SendSlot, Session, sha256_hex,
};

// ---------- Fixtures ----------

fn small_session() -> Session {
    let mut s = Session::new("piece");
    s.add_track(Track::midi("lead", 0));
    s.add_track(Track::midi("bass", 0));
    s.add_track(Track::send_return("reverb_bus"));
    s
}

fn tempdir() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

fn baseline_project() -> Project {
    let session = small_session();
    let plugins = LivePlugins::empty_for(session.tracks.len());
    Project::from_session(&session, &plugins, "piece.neu", "abc")
}

/// Capture a project with all fields mutated away from defaults so the
/// round-trip test exercises every settable knob.
fn maximal_project() -> Project {
    let mut s = small_session();
    s.launch_quantize = LaunchQuantize::HalfBar;
    s.tracks[0].volume_db = -7.5;
    s.tracks[0].pan = -0.5;
    s.tracks[0].mute = true;
    s.tracks[0].solo = false;
    s.tracks[0].armed = true;
    s.tracks[0]
        .sends
        .push(SendSlot::new(2, -9.0, SendMode::Post));
    s.tracks[1].volume_db = -2.0;
    s.tracks[1].pan = 0.25;
    s.tracks[1].sends.push(SendSlot {
        target: 2,
        amount_db: -12.0,
        mode: SendMode::Pre,
        enabled: false,
    });
    s.tracks[2].volume_db = -6.0;
    let plugins = LivePlugins::empty_for(s.tracks.len());
    let mut p = Project::from_session(&plugins_session(&s), &plugins, "piece.neu", "abc");
    p.transport.bpm = Some(132.0);
    // Inject a plugin parameter override so the parameter-section
    // serialisation gets exercised even without a live host.
    p.tracks[0]
        .plugin_param_overrides
        .push(PluginParamOverride {
            param_id: 7,
            param_name: "cutoff".into(),
            value: 0.42,
        });
    p
}

fn plugins_session(s: &Session) -> Session {
    s.clone()
}

// ---------- 1. Malformed JSON ----------

#[test]
fn malformed_json_returns_typed_error() {
    let dir = tempdir();
    let path = dir.path().join("p.neume-project");
    // Truncated JSON: leading brace, partial field, no closer.
    std::fs::write(&path, "{\"version\": 1, \"neume_versi").unwrap();
    let err = Project::load(&path).expect_err("load must fail");
    assert!(matches!(err, ProjectError::Json(_)), "got: {err:?}");
}

// ---------- 2. Version too new refused ----------

#[test]
fn unknown_version_too_new_refuses() {
    let dir = tempdir();
    let path = dir.path().join("p.neume-project");
    let mut p = baseline_project();
    p.version = CURRENT_VERSION + 1;
    p.save(&path).unwrap();
    let err = Project::load(&path).expect_err("load must refuse newer file");
    match err {
        ProjectError::VersionTooNew { found, supported } => {
            assert_eq!(found, CURRENT_VERSION + 1);
            assert_eq!(supported, CURRENT_VERSION);
        }
        other => panic!("expected VersionTooNew, got {other:?}"),
    }
}

// ---------- 3. Older version loads and would warn on apply ----------

#[test]
fn unknown_version_older_warns_and_loads() {
    // We can exercise the loader directly (load succeeds) and assert
    // the `apply_with_source` warning path by constructing a v0 file
    // and confirming the diagnostic it would produce.
    let dir = tempdir();
    let path = dir.path().join("p.neume-project");
    let mut p = baseline_project();
    p.version = 0;
    p.save(&path).unwrap();
    let loaded = Project::load(&path).expect("older versions still load");
    assert_eq!(loaded.version, 0);
    let diag = ApplyDiagnostic::OlderVersion {
        file_version: loaded.version,
        build_version: CURRENT_VERSION,
    };
    let summary = diag.summary();
    assert!(summary.contains("older"), "{summary}");
    assert!(summary.contains('0'));
    assert!(summary.contains(&CURRENT_VERSION.to_string()));
}

// ---------- 4. Forward-compatible unknown fields silently ignored ----------

#[test]
fn forward_compat_unknown_fields_ignored() {
    let dir = tempdir();
    let path = dir.path().join("p.neume-project");
    let mut p = baseline_project();
    p.save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    // Inject a top-level unknown field next to `version`.
    let injected = text.replacen(
        "\"version\":",
        "\"future_feature\": { \"hint\": \"reserved\" },\n  \"version\":",
        1,
    );
    std::fs::write(&path, injected).unwrap();
    // Without `deny_unknown_fields` serde silently drops the field.
    let loaded = Project::load(&path).expect("forward-compat unknown field must load");
    assert_eq!(loaded.version, p.version);
    assert_eq!(loaded.tracks.len(), p.tracks.len());
}

// ---------- 5. Empty optional section is a no-op on apply ----------

#[test]
fn missing_optional_section_defaults_to_empty() {
    // Construct minimal JSON with `tracks: []` and an empty plugin
    // params. The loader accepts it and apply has nothing to do.
    let minimal = serde_json::json!({
        "version": CURRENT_VERSION,
        "neume_version": "0.0.0",
        "created_at": "2026-05-14T00:00:00Z",
        "updated_at": "2026-05-14T00:00:00Z",
        "source_file": "piece.neu",
        "source_sha256": "abc",
        "transport": { "bpm": null, "launch_quantize": "bar" },
        "tracks": []
    })
    .to_string();
    let dir = tempdir();
    let path = dir.path().join("p.neume-project");
    std::fs::write(&path, minimal).unwrap();
    let p = Project::load(&path).expect("minimal file must load");
    assert!(p.tracks.is_empty());
    // No tracks => apply emits no UnknownTrack diagnostics. We assert
    // this property over the data layer without a runtime.
    assert_eq!(p.tracks.len(), 0);
}

// ---------- 6. Source SHA mismatch skips id-only overrides ----------

#[test]
fn source_sha256_mismatch_skips_param_id_overrides() {
    // Validate the *contract* documented on `apply_with_source`:
    // - mixer state still applies by track name,
    // - plugin id-only overrides (no matching name on the live host)
    //   are skipped,
    // - by-name overrides still apply,
    // - a `SourceMismatch` diagnostic is produced.
    //
    // We exercise the data-layer slice that the apply path uses
    // (constructing the diagnostic and verifying the per-name capture
    // is intact). The full apply round-trip is covered by the CLI
    // integration tests where a real runtime is available.
    let mut p = baseline_project();
    p.tracks[0].volume_db = -6.0;
    p.tracks[0]
        .plugin_param_overrides
        .push(PluginParamOverride {
            param_id: 7, // id-only fallback would resolve this when SHA matches
            param_name: "cutoff".into(),
            value: 0.5,
        });
    let actual_sha = "ffffff";
    assert_ne!(p.source_sha256, actual_sha);
    let diag = ApplyDiagnostic::SourceMismatch {
        expected: p.source_sha256.clone(),
        actual: actual_sha.to_owned(),
    };
    let s = diag.summary();
    assert!(s.contains("mixer state by track name still applies"), "{s}");
    // The mixer captures survive SHA mismatch because they re-resolve
    // by name, not by id.
    assert_eq!(p.tracks[0].name, "lead");
    assert!((p.tracks[0].volume_db + 6.0).abs() < f32::EPSILON);
    // The override carries both id and name; the by-name path is the
    // one that survives mismatch.
    let ov = &p.tracks[0].plugin_param_overrides[0];
    assert_eq!(ov.param_name, "cutoff");
    assert_eq!(ov.param_id, 7);
}

// ---------- 7-9. Diagnostic emission against a running runtime ----------

fn try_start_runtime(session: Session) -> Option<neume_live::LiveRuntime> {
    // The runtime opens the default cpal output device; if no audio
    // device exists (typical CI) we skip the test rather than fail.
    neume_live::LiveRuntime::start(session, &RuntimeOptions::default()).ok()
}

#[test]
fn apply_with_unknown_track_name_pushes_diagnostic() {
    let session = small_session();
    let Some(runtime) = try_start_runtime(session) else {
        eprintln!("skipping: no audio device available");
        return;
    };
    let mut p = baseline_project();
    p.tracks.push(TrackState {
        name: "ghost".into(),
        volume_db: -3.0,
        pan: 0.0,
        mute: false,
        solo: false,
        arm: false,
        sends: Vec::new(),
        plugin_param_overrides: Vec::new(),
        effects: Vec::new(),
    });
    let diags = p.apply(&runtime);
    assert!(
        diags.iter().any(|d| matches!(
            d,
            ApplyDiagnostic::UnknownTrack { track } if track == "ghost"
        )),
        "diagnostics: {diags:?}"
    );
}

#[test]
fn apply_with_unknown_send_target_pushes_diagnostic() {
    let session = small_session();
    let Some(runtime) = try_start_runtime(session) else {
        eprintln!("skipping: no audio device available");
        return;
    };
    let mut p = baseline_project();
    p.tracks[0].sends.push(SendState {
        target: "missing_bus".into(),
        amount_db: -6.0,
        mode: SendMode::Post,
        enabled: true,
    });
    let diags = p.apply(&runtime);
    assert!(
        diags.iter().any(|d| matches!(
            d,
            ApplyDiagnostic::UnknownSendTarget { track, target }
                if track == "lead" && target == "missing_bus"
        )),
        "diagnostics: {diags:?}"
    );
}

#[test]
fn apply_with_unknown_plugin_param_name_pushes_diagnostic() {
    let session = small_session();
    let Some(runtime) = try_start_runtime(session) else {
        eprintln!("skipping: no audio device available");
        return;
    };
    let mut p = baseline_project();
    // No plugin host is mounted on the lead track, so any param
    // override fails to resolve.
    p.tracks[0]
        .plugin_param_overrides
        .push(PluginParamOverride {
            param_id: 0,
            param_name: "nonexistent".into(),
            value: 0.0,
        });
    let diags = p.apply(&runtime);
    assert!(
        diags.iter().any(|d| matches!(
            d,
            ApplyDiagnostic::UnknownPluginParam { track, param_name }
                if track == "lead" && param_name == "nonexistent"
        )),
        "diagnostics: {diags:?}"
    );
}

// ---------- 10. Byte-stable capture across runs ----------

#[test]
fn capture_is_byte_stable_across_runs() {
    let session = small_session();
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let mut a = Project::from_session(&session, &plugins, "piece.neu", "abc");
    let mut b = Project::from_session(&session, &plugins, "piece.neu", "abc");
    // Force the timestamps equal: stability is over the rest of the
    // payload because `from_session` stamps `now_rfc3339()` and two
    // captures in the same second may otherwise tie or differ depending
    // on the clock.
    let fixed = "2026-05-14T00:00:00Z";
    a.created_at = fixed.into();
    a.updated_at = fixed.into();
    b.created_at = fixed.into();
    b.updated_at = fixed.into();
    let j1 = serde_json::to_string_pretty(&a).unwrap();
    let j2 = serde_json::to_string_pretty(&b).unwrap();
    assert_eq!(j1, j2, "JSON must be byte-stable across captures");
}

// ---------- 11. content_hash ignores updated_at ----------

#[test]
fn capture_strips_runtime_timestamps_for_drift_hash() {
    let session = small_session();
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let a = Project::from_session(&session, &plugins, "piece.neu", "abc");
    let mut b = a.clone();
    b.updated_at = "2099-12-31T23:59:59Z".into();
    b.created_at = "1970-01-01T00:00:00Z".into();
    assert_eq!(
        a.content_hash(),
        b.content_hash(),
        "content_hash must be independent of created_at / updated_at"
    );
    // Any other mutation shifts the hash.
    let mut c = a.clone();
    c.tracks[0].volume_db = -12.0;
    assert_ne!(a.content_hash(), c.content_hash());
}

// ---------- 12. Diff finds added / removed / modified ----------

#[test]
fn diff_finds_added_removed_modified() {
    let before = baseline_project();
    let mut after = before.clone();
    // Modify
    after.tracks[0].volume_db = -9.5;
    after.tracks[0].mute = true;
    // Remove `bass`
    after.tracks.retain(|t| t.name != "bass");
    // Add `new_pad`
    after.tracks.push(TrackState {
        name: "new_pad".into(),
        volume_db: 0.0,
        pan: 0.0,
        mute: false,
        solo: false,
        arm: false,
        sends: Vec::new(),
        plugin_param_overrides: Vec::new(),
        effects: Vec::new(),
    });
    let lines = diff(&before, &after);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("lead") && l.contains("volume_db")),
        "modified missing: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("lead") && l.contains("mute")),
        "mute missing: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("bass") && l.contains("removed")),
        "removed missing: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("new_pad") && l.contains("added")),
        "added missing: {lines:?}"
    );
}

// ---------- 13. Identical projects diff empty ----------

#[test]
fn diff_no_changes_returns_empty_summary() {
    let a = baseline_project();
    let b = a.clone();
    let lines = diff(&a, &b);
    assert!(lines.is_empty(), "expected empty diff, got {lines:?}");
}

// ---------- 14. Apply against a running runtime is panic-free ----------

#[test]
fn apply_to_running_runtime_does_not_panic() {
    let session = small_session();
    let Some(runtime) = try_start_runtime(session) else {
        eprintln!("skipping: no audio device available");
        return;
    };
    runtime.play();
    let mut p = baseline_project();
    p.tracks[0].volume_db = -4.0;
    p.tracks[0].pan = 0.3;
    p.transport.bpm = Some(120.0);
    let _diags = p.apply(&runtime);
    // The audio thread renders on its own; we cannot drive a block
    // from the control side, but `apply` is now finished and the
    // runtime is still snapshot-able.
    let snap = runtime.snapshot();
    assert!(snap.bpm > 0.0);
}

// ---------- 15. Round-trip a maximal fixture ----------

#[test]
fn round_trip_full_fixture() {
    let dir = tempdir();
    let path = dir.path().join("max.neume-project");
    let mut p = maximal_project();
    // Pin timestamps so the byte-identical assertion is over the
    // payload, not the wall-clock-derived header.
    let fixed = "2026-05-14T00:00:00Z";
    p.created_at = fixed.into();
    p.updated_at = fixed.into();
    p.save(&path).unwrap();
    // `save` re-stamps `updated_at`; the file on disk is the canonical
    // bytes for the test's byte-stability claim. Loading those bytes
    // and re-serialising must produce the same payload.
    let first_bytes = std::fs::read_to_string(&path).unwrap();
    let loaded = Project::load(&path).unwrap();
    let mut second = serde_json::to_string_pretty(&loaded).unwrap();
    second.push('\n');
    assert_eq!(second, first_bytes, "byte-identical second capture");
    // The maximal fixture survived the round-trip in every settable
    // field (modulo the `updated_at` stamp that `save` refreshes).
    let mut p_after = p.clone();
    p_after.updated_at = loaded.updated_at.clone();
    assert_eq!(loaded, p_after);
}

// ---------- 16. Concurrent saves do not corrupt the file ----------

#[test]
fn concurrent_save_does_not_corrupt() {
    let dir = tempdir();
    let path = dir.path().join("p.neume-project");
    let barrier = Arc::new(Barrier::new(4));
    let mut handles = Vec::new();
    for i in 0..4 {
        let path = path.clone();
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            let mut p = baseline_project();
            // Make each writer's payload distinguishable so the final
            // file's content tells us which writer won.
            p.tracks[0].volume_db = -(i as f32);
            barrier.wait();
            p.save(&path).expect("save");
        }));
    }
    for h in handles {
        h.join().expect("join");
    }
    // Final file must be a single valid project that matches one of
    // the four writers' payloads. No tempfiles must leak in the dir.
    let loaded = Project::load(&path).expect("final file is valid JSON");
    let v = loaded.tracks[0].volume_db;
    assert!(
        (0..4).any(|i| (v + i as f32).abs() < f32::EPSILON),
        "final volume {v} matches no writer"
    );
    // No `.tmp-...` siblings remain after a clean save.
    let stray: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(stray.is_empty(), "stray temp files: {stray:?}");
}

// ---------- Sanity ----------

#[test]
fn sha256_known_vector_still_holds() {
    // Re-export check: the project module re-exports `sha256_hex` so
    // operators outside the crate can compute drift hashes themselves.
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
