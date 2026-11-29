//! Integration tests for the `neume` binary.

use std::io::{BufRead as _, BufReader};
use std::process::{Command as ProcessCommand, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use predicates::prelude::*;

fn run_json_diagnostic_command(arguments: &[&str]) -> (i32, Vec<serde_json::Value>) {
    let output = Command::cargo_bin("neume")
        .unwrap()
        .arg("--diagnostic-format=json")
        .args(arguments)
        .output()
        .unwrap();
    let records = String::from_utf8(output.stderr)
        .unwrap()
        .lines()
        .map(|line| {
            serde_json::from_str(line)
                .unwrap_or_else(|error| panic!("stderr line is not JSON: {line:?}: {error}"))
        })
        .collect();
    (output.status.code().unwrap(), records)
}

#[test]
fn parse_failure_can_be_consumed_as_json_lines() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("broken.neu");
    std::fs::write(&source, "voice lead on synth = \"60\" |>\n").unwrap();
    let output = Command::cargo_bin("neume")
        .unwrap()
        .args([
            "--diagnostic-format",
            "json",
            "parse",
            source.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
    let records = String::from_utf8(output.stderr)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["record"], "diagnostic");
    assert_eq!(records[0]["code"], "E_PARSE");
    assert_eq!(records[1]["record"], "error");
    assert_eq!(records[1]["exit_code"], 5);
}

#[test]
fn clap_failure_can_be_consumed_as_json() {
    let output = Command::cargo_bin("neume")
        .unwrap()
        .args(["--diagnostic-format=json", "not-a-command"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let value: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(value["record"], "argument_error");
    assert_eq!(value["exit_code"], 2);
}

#[test]
fn command_failure_families_use_only_the_json_lines_emitter() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("absent");
    let missing_text = missing.to_str().unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["project", "save", missing_text], "io"),
        (
            &[
                "project",
                "load",
                missing_text,
                "--audio-profile",
                missing_text,
            ],
            "io",
        ),
        (
            &["project", "metadata", missing_text],
            "project_specification",
        ),
        (&["plugin", "list", "absent.clap"], "plugin"),
        (
            &["play", missing_text, "--audio-profile", missing_text],
            "io",
        ),
    ];

    for (arguments, expected_kind) in cases {
        let (exit_code, records) = run_json_diagnostic_command(arguments);
        assert_ne!(
            exit_code, 0,
            "command unexpectedly succeeded: {arguments:?}"
        );
        assert_eq!(records.len(), 1, "unexpected records for {arguments:?}");
        assert_eq!(records[0]["schema_version"], 1);
        assert_eq!(records[0]["record"], "error");
        assert_eq!(records[0]["severity"], "error");
        assert_eq!(records[0]["kind"], *expected_kind);
    }
}

#[test]
fn play_lists_shared_audio_catalog_as_json() {
    let output = Command::cargo_bin("neume")
        .unwrap()
        .args(["play", "--list-devices", "--json"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "device listing failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let catalog: neume_rt::AudioDeviceCatalog = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        catalog.schema_version,
        neume_rt::AUDIO_DEVICE_CATALOG_SCHEMA_VERSION
    );

    let mut catalog_ids = catalog
        .devices
        .iter()
        .map(|device| device.catalog_id.as_str())
        .collect::<Vec<_>>();
    catalog_ids.sort_unstable();
    assert!(catalog_ids.windows(2).all(|pair| pair[0] != pair[1]));
}

fn available_live_audio_profile() -> Option<neume_rt::AudioProfile> {
    let catalog = neume_rt::enumerate_audio_devices();
    for device in catalog.devices {
        if device.availability != neume_rt::AudioAvailability::Available
            || device.identity_stability
                != neume_rt::AudioIdentityStability::BackendReportedPersistent
        {
            continue;
        }
        let Some(backend_device_id) = device.backend_device_id else {
            continue;
        };
        for configuration in device.configurations {
            if configuration.direction != neume_rt::AudioDirection::Output
                || configuration.channels < 2
            {
                continue;
            }
            let sample_format = match configuration.sample_format.as_str() {
                "f32" => neume_rt::AudioSampleFormat::F32,
                "i16" => neume_rt::AudioSampleFormat::I16,
                "u16" => neume_rt::AudioSampleFormat::U16,
                _ => continue,
            };
            let sample_rate_hz = 48_000_u32.clamp(
                configuration.min_sample_rate_hz,
                configuration.max_sample_rate_hz,
            );
            let (buffer_frames, buffer_size) = match configuration.buffer_range {
                neume_rt::AudioBufferRange::Range {
                    min_frames,
                    max_frames,
                } if min_frames != 0 && min_frames <= max_frames => (
                    512_u32.clamp(min_frames, max_frames),
                    neume_rt::BufferSizeFallback::Reject,
                ),
                _ => (512, neume_rt::BufferSizeFallback::BackendDefault),
            };
            return Some(neume_rt::AudioProfile {
                schema_version: neume_rt::AUDIO_PROFILE_SCHEMA_VERSION,
                id: "cli-runtime-diagnostic-test".to_owned(),
                output: neume_rt::AudioStreamRequest {
                    device: neume_rt::AudioDeviceIdentity {
                        backend: device.backend.clone(),
                        backend_device_id: backend_device_id.clone(),
                    },
                    sample_rate_hz,
                    buffer_frames,
                    sample_format,
                    channels: configuration.channels,
                    roles: vec![
                        neume_rt::AudioChannelRole {
                            channel: 0,
                            role: "left".to_owned(),
                            binding: None,
                        },
                        neume_rt::AudioChannelRole {
                            channel: 1,
                            role: "right".to_owned(),
                            binding: None,
                        },
                    ],
                },
                input: None,
                clock: None,
                fallback: neume_rt::AudioFallbackPolicy {
                    device: neume_rt::AudioDeviceFallback::Reject,
                    sample_rate: neume_rt::SampleRateFallback::Reject,
                    buffer_size,
                    sample_format: neume_rt::SampleFormatFallback::Reject,
                    channels: neume_rt::ChannelFallback::Reject,
                    input: neume_rt::AudioInputFallback::Reject,
                },
            });
        }
    }
    None
}

#[test]
fn real_runtime_degradation_keeps_every_stderr_record_json() {
    let Some(profile) = available_live_audio_profile() else {
        eprintln!("skipping live runtime diagnostic process test: no persistent output device");
        return;
    };
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("degradation.neu");
    let profile_path = directory.path().join("test.neume-audio.toml");
    std::fs::write(&source, "@bpm 120\nvoice lead on default = \"60 62\"\n").unwrap();
    std::fs::write(&profile_path, profile.to_canonical_toml().unwrap()).unwrap();

    let missing_port = "NEUME_CLI_GUARANTEED_MISSING_MIDI_OUTPUT_7f8c20";
    let mut child = ProcessCommand::new(env!("CARGO_BIN_EXE_neume"))
        .args([
            "--diagnostic-format=json",
            "play",
            source.to_str().unwrap(),
            "--audio-profile",
            profile_path.to_str().unwrap(),
            "--midi",
            missing_port,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stderr = child.stderr.take().unwrap();
    let (line_tx, line_rx) = mpsc::channel();
    let stderr_reader = std::thread::spawn(move || {
        let mut lines = Vec::new();
        for line in BufReader::new(stderr).lines() {
            let line = line.unwrap();
            let _ = line_tx.send(line.clone());
            lines.push(line);
        }
        lines
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(line) = line_rx.recv_timeout(Duration::from_millis(50))
            && serde_json::from_str::<serde_json::Value>(&line)
                .is_ok_and(|record| record["kind"] == "runtime_endpoint_degraded")
        {
            break;
        }
        if child.try_wait().unwrap().is_some() {
            break;
        }
    }
    if child.try_wait().unwrap().is_none() {
        child.kill().unwrap();
    }
    let _ = child.wait().unwrap();
    let stderr_lines = stderr_reader.join().unwrap();
    let records = stderr_lines
        .iter()
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line)
                .unwrap_or_else(|error| panic!("stderr line is not JSON: {line:?}: {error}"))
        })
        .collect::<Vec<_>>();
    let degradation = records
        .iter()
        .find(|record| record["kind"] == "runtime_endpoint_degraded")
        .unwrap_or_else(|| {
            panic!(
                "missing typed runtime degradation in: {}",
                stderr_lines.join("\n")
            )
        });
    assert_eq!(degradation["severity"], "warning");
    assert_eq!(degradation["details"]["endpoint"]["kind"], "midi_output");
    assert_eq!(
        degradation["details"]["endpoint"]["requested_port"],
        missing_port
    );
    let details = &degradation["details"];
    assert!(
        matches!(
            (details["stage"].as_str(), details["reason"].as_str()),
            (Some("resolve"), Some("no_match")) | (Some("open"), Some("open_failed"))
        ),
        "unexpected MIDI degradation: {details}"
    );
    assert_eq!(degradation["details"]["fallback"], "builtin_synth");
}

#[test]
fn source_provenance_inspects_the_retained_tonal_result() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("tonal.neu");
    std::fs::write(
        &source,
        "\
use org.neume.tonal.western exposing [chord_symbol, keyboard_voicing_plan]
bus synth : synth 'default'
plan = keyboard_voicing_plan([chord_symbol('Cmaj7')], texture=:shell, low=40, high=76, voices=3, doubling=:none, maximum_candidates=16)
voice pads on synth = plan
",
    )
    .unwrap();

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "inspect",
            "--detail",
            "expanded",
            "source-provenance",
            source.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "package=org.neume.tonal.western@1.0.0",
        ))
        .stdout(predicate::str::contains("source_sonority"))
        .stdout(predicate::str::contains(
            "neume.tonal.keyboard.policy.voice_leading",
        ))
        .stdout(predicate::str::contains("neume.tonal.realize.keyboard"))
        .stdout(predicate::str::contains("correspondence="));
}

#[test]
fn replay_help_documents_performance_source_and_output() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["replay", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("<PERFORMANCE>"))
        .stdout(predicate::str::contains("--source <SOURCE>"))
        .stdout(predicate::str::contains("--output <OUTPUT>"));
}

#[test]
fn replay_writes_identical_midi_and_prints_transcript() {
    let dir = tempfile::tempdir().unwrap();
    let source_path = dir.path().join("set.neu");
    let log_path = dir.path().join("set.neume-perf");
    let first_midi = dir.path().join("first.mid");
    let second_midi = dir.path().join("second.mid");
    let source = "@bpm 120\nvoice lead on default = \"60 62\"\n";
    std::fs::write(&source_path, source).unwrap();

    let mut log = neume_live::PerformanceLog::new(neume_live::LogHeader {
        source_hash: neume_live::sha256_hex(source.as_bytes()),
        project_hash: "cli-replay-test".to_owned(),
        seed: 7,
        head_revision: None,
        created_ns: 1,
    });
    for entry in [
        neume_live::LogEntry {
            tick: 0,
            wall_ns: 0,
            cmd: neume_live::LoggedCommand::Play,
        },
        neume_live::LogEntry {
            tick: 0,
            wall_ns: 1,
            cmd: neume_live::LoggedCommand::SetLaunchQuantize {
                quantize: neume_live::LaunchQuantize::None,
            },
        },
        neume_live::LogEntry {
            tick: 0,
            wall_ns: 2,
            cmd: neume_live::LoggedCommand::LaunchClip { track: 0, scene: 0 },
        },
        neume_live::LogEntry {
            tick: 480,
            wall_ns: 3,
            cmd: neume_live::LoggedCommand::SetVolume { track: 0, db: -6.0 },
        },
        neume_live::LogEntry {
            tick: 960,
            wall_ns: 4,
            cmd: neume_live::LoggedCommand::Stop,
        },
    ] {
        assert!(log.push_command(entry));
    }
    log.save(&log_path).unwrap();

    for output in [&first_midi, &second_midi] {
        Command::cargo_bin("neume")
            .unwrap()
            .args([
                "replay",
                log_path.to_str().unwrap(),
                "--source",
                source_path.to_str().unwrap(),
                "-o",
                output.to_str().unwrap(),
            ])
            .assert()
            .success()
            .stdout(predicate::str::contains("play"))
            .stdout(predicate::str::contains("launch clip 0:0"))
            .stdout(predicate::str::contains("volume 0 -6 dB"))
            .stdout(predicate::str::contains("stop"));
    }

    let first = std::fs::read(first_midi).unwrap();
    let second = std::fs::read(second_midi).unwrap();
    assert!(!first.is_empty());
    assert!(first.starts_with(b"MThd"));
    assert_eq!(first, second);
}

fn sample_pattern_json() -> String {
    r#"{
        "events": [
            {"start_tick": 0,   "duration_ticks": 240, "pitch": 60, "velocity": 100, "channel": 0},
            {"start_tick": 240, "duration_ticks": 240, "pitch": 62, "velocity": 100, "channel": 0},
            {"start_tick": 480, "duration_ticks": 240, "pitch": 64, "velocity": 100, "channel": 0}
        ],
        "name": "demo"
    }"#
    .to_owned()
}

#[test]
fn export_writes_a_midi_file_that_starts_with_mthd() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("p.json");
    std::fs::write(&input, sample_pattern_json()).unwrap();
    let output = dir.path().join("out.mid");

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--format",
            "midi",
            "--bpm",
            "120",
            "--ppq",
            "480",
        ])
        .assert()
        .success();

    let bytes = std::fs::read(&output).unwrap();
    assert!(bytes.starts_with(b"MThd"));
}

#[test]
fn export_lilypond_emits_score_and_notes() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("p.json");
    std::fs::write(&input, sample_pattern_json()).unwrap();
    let output = dir.path().join("out.ly");

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--format",
            "lilypond",
        ])
        .assert()
        .success();

    let body = std::fs::read_to_string(&output).unwrap();
    // Grammar-driven Lilypond emission via panproto-parse produces a
    // minimal `{ ... }` expression block holding symbol, octave, and
    // duration tokens. The exact interleaving is up to the grammar's
    // emit rules; we assert the structural envelope and that every
    // fixture pitch letter is present.
    assert!(body.contains('{') && body.contains('}'), "got: {body:?}");
    for letter in ['c', 'd', 'e'] {
        assert!(body.contains(letter), "missing `{letter}` in {body:?}");
    }
    assert!(
        body.contains('\''),
        "missing octave punctuation in {body:?}"
    );
}

fn sample_neume_score() -> &'static str {
    "@bpm 124\n@title 'CLI witness'\nvoice lead on synth = \"c4 d4 e4 f4\"\n"
}

#[test]
fn convert_neume_to_abc_uses_explicit_score_route() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("song.neu");
    std::fs::write(&input, sample_neume_score()).unwrap();

    let abc = Command::cargo_bin("neume")
        .unwrap()
        .args([
            "convert",
            "--from",
            "neume",
            "--to",
            "abc",
            "--capability",
            "score",
            input.to_str().unwrap(),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "convert",
            "--from",
            "abc",
            "--to",
            "neume",
            "--capability",
            "score",
        ])
        .write_stdin(abc)
        .assert()
        .success()
        .stdout(predicate::str::contains("voice lead on synth ="))
        .stdout(predicate::str::contains("c4 d4 e4 f4"));
}

#[test]
fn convert_reads_lilypond_from_stdin() {
    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "convert",
            "--from",
            "lilypond",
            "--to",
            "supercollider",
            "--capability",
            "score",
        ])
        .write_stdin(
            r#"\version "2.24.0"
\tempo 4 = 120
\time 4/4
<<
  \new Voice = "lead" { c'4 d'4 e'4 f'4 }
>>
"#,
        )
        .assert()
        .success()
        .stdout(predicate::str::is_empty().not());
}

#[test]
fn convert_writes_to_output_file() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("song.neu");
    std::fs::write(&input, sample_neume_score()).unwrap();
    let output = dir.path().join("song.abc");

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "convert",
            "--from",
            "neume",
            "--to",
            "abc",
            "--capability",
            "score",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
        ])
        .assert()
        .success();

    let body = std::fs::read_to_string(&output).unwrap();
    assert!(body.contains("Q:1/4=124"), "got: {body:?}");
    assert!(body.contains("c16 d16 e16 f16"), "got: {body:?}");
}

#[test]
fn convert_malformed_source_exits_non_zero() {
    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "convert",
            "--from",
            "lilypond",
            "--to",
            "supercollider",
            "--capability",
            "score",
        ])
        .write_stdin("} } )")
        .assert()
        .failure()
        .stderr(predicate::str::contains("lilypond -> supercollider"))
        .stderr(predicate::str::contains("outside the score route"));
}

#[test]
fn convert_requires_capability_when_routes_are_ambiguous() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["convert", "--from", "neume", "--to", "supercollider"])
        .write_stdin(sample_neume_score())
        .assert()
        .failure()
        .stderr(predicate::str::contains("ambiguous"))
        .stderr(predicate::str::contains("annotated score"))
        .stderr(predicate::str::contains("cyclic pattern"));
}

#[test]
fn convert_preserves_smf_bytes_exactly() {
    let dir = tempfile::tempdir().unwrap();
    let pattern = dir.path().join("pattern.json");
    let input = dir.path().join("input.mid");
    let output = dir.path().join("output.mid");
    std::fs::write(&pattern, sample_pattern_json()).unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "--input",
            pattern.to_str().unwrap(),
            "--output",
            input.to_str().unwrap(),
            "--format",
            "midi",
        ])
        .assert()
        .success();

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "convert",
            "--from",
            "smf",
            "--to",
            "smf",
            "--capability",
            "score",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
        ])
        .assert()
        .success();

    assert_eq!(
        std::fs::read(input).unwrap(),
        std::fs::read(output).unwrap()
    );
}

#[test]
fn convert_accepts_explicit_routing_automation_and_harmony_capabilities() {
    for (capability, source) in [
        (
            "routing",
            "bus synth : synth 'default'\nvoice lead on synth = \"c4 e4\"\n",
        ),
        (
            "automation",
            "bus synth : synth 'default'\nparam synth.gain = 0.5\n",
        ),
        (
            "harmony",
            "use org.neume.tonal.western exposing [chord_symbol]\nharmony = [chord_symbol('Dbmaj7'), chord_symbol('G7')]\n",
        ),
    ] {
        Command::cargo_bin("neume")
            .unwrap()
            .args([
                "convert",
                "--from",
                "neume",
                "--to",
                "neume",
                "--capability",
                capability,
            ])
            .write_stdin(source)
            .assert()
            .success()
            .stdout(predicate::eq(source));
    }
}

#[test]
fn export_invalid_json_exits_non_zero() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("bad.json");
    std::fs::write(&input, "not json").unwrap();
    let output = dir.path().join("out.mid");

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--format",
            "midi",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("parse error").or(predicate::str::contains("error:")));
}

#[test]
fn genres_list_prints_known_genre_names() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("western_12tet"))
        .stdout(predicate::str::contains("balinese_kebyar"))
        .stdout(predicate::str::contains("ambient"));
}

#[test]
fn genres_show_prints_axis_features_as_json() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "show", "spectral"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"name\": \"spectral\""))
        .stdout(predicate::str::contains("\"is_spectral\": true"));
}

#[test]
fn genres_show_unknown_name_exits_non_zero() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "show", "does-not-exist"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown genre"));
}

#[test]
fn recipes_list_groove_axis_includes_swing_and_shuffle() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["recipes", "-a", "groove", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("swing"))
        .stdout(predicate::str::contains("shuffle"))
        .stdout(predicate::str::contains("vinyl_drift"));
}

#[test]
fn recipes_show_groove_template_emits_offsets() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["recipes", "-a", "groove-templates", "show", "deep_tech"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"timing\""))
        .stdout(predicate::str::contains("\"velocity\""));
}

#[test]
fn genres_compose_merge_includes_both_parents() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "compose", "ambient", "techno"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"name\": \"ambient + techno\""))
        .stdout(predicate::str::contains("\"sectional_ambient\""))
        .stdout(predicate::str::contains("\"western_44\""));
}

#[test]
fn genres_compose_with_no_names_exits_non_zero() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "compose"])
        .assert()
        .failure();
}

#[test]
fn parse_subcommand_reports_statement_count_for_empty_source() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(&input, "").unwrap();

    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("0 statement(s)"));
}

#[test]
fn parse_json_dumps_walked_ast() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(&input, "voice kick on drums = mid\n").unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap(), "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"stmt\": \"voice\""))
        .stdout(predicate::str::contains("\"name\": \"kick\""));
}

#[test]
fn parse_summary_prints_metadata_for_titled_program() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(
        &input,
        "@bpm 120\n@title 'Piece'\n@composer 'Tester'\nvoice v on drums = \"60\"\n",
    )
    .unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("metadata:"))
        .stdout(predicate::str::contains("title             Piece"))
        .stdout(predicate::str::contains("composer          Tester"));
}

#[test]
fn parse_diagnostic_for_unknown_transform_includes_did_you_mean() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("bad.neu");
    std::fs::write(&input, "voice v on drums = \"60 62\" |> humaize(5)\n").unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("E_UNKNOWN_TRANSFORM"))
        .stderr(predicate::str::contains("did you mean `humanize`"));
}

#[test]
fn parse_consuming_commands_render_shared_diagnostic_on_bad_source() {
    // A dangling `|>` is a genuine parse (walk) error: the shared
    // source loader renders the rustc-grade diagnostic (byte offset,
    // caret, source line, error code) to stderr for every
    // parse-consuming handler, matching what `neume parse` shows.
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("bad.neu");
    std::fs::write(&input, "voice v on drums = \"60\" |>\n").unwrap();

    // `meta` routes through the shared loader.
    Command::cargo_bin("neume")
        .unwrap()
        .args(["meta", input.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("^"))
        .stderr(predicate::str::contains("E_"));

    // `export` routes its `.neu` input through the shared loader too.
    let out = dir.path().join("x.mid");
    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "-i",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
            "-f",
            "midi",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("^"))
        .stderr(predicate::str::contains("E_"));
}

#[test]
fn unparse_emits_canonical_source() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(&input, "@bpm 128\nvoice kick on drums = mid\n").unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args(["unparse", input.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("@bpm 128"))
        .stdout(predicate::str::contains("voice kick on drums = mid"));
}

#[test]
fn olog_concepts_lists_neume_core_concepts() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["olog", "concepts"])
        .assert()
        .success()
        .stdout(predicate::str::contains("midi_event"))
        .stdout(predicate::str::contains("pattern"))
        .stdout(predicate::str::contains("voice"))
        .stdout(predicate::str::contains("section"));
}

#[test]
fn olog_concepts_with_theories_includes_categorical_sorts() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["olog", "concepts", "--theories"])
        .assert()
        .success()
        // Group theory's Carrier sort and Functor's domain sorts
        // come from the theory projections.
        .stdout(predicate::str::contains("Carrier"));
}

#[test]
fn olog_dot_emits_valid_digraph_envelope() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["olog", "dot"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("digraph olog {\n"))
        .stdout(predicate::str::contains("midi_event"));
}

#[test]
fn olog_architecture_projection_and_named_paths_are_executable() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["olog", "concepts", "--architecture"])
        .assert()
        .success()
        .stdout(predicate::str::contains("musical_context"))
        .stdout(predicate::str::contains("analysis"))
        .stdout(predicate::str::contains("realization_result"))
        .stdout(predicate::str::contains("package_projection"));

    Command::cargo_bin("neume")
        .unwrap()
        .args(["olog", "architecture-path", "realization-to-provenance"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("realization_result\n"))
        .stdout(predicate::str::contains("structural_provenance\n"));
}

#[test]
fn history_log_emits_one_line_per_revision() {
    // Build a temp history with two commits using the library API,
    // then exercise the CLI against it.
    let dir = tempfile::tempdir().unwrap();
    {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        h.commit_schema(
            &neume_core::midi_event_schema().expect("midi"),
            "first commit",
            "alice",
        )
        .expect("c1");
        h.commit_schema(
            &neume_core::pattern_schema().expect("pattern"),
            "second commit",
            "bob",
        )
        .expect("c2");
    }

    Command::cargo_bin("neume")
        .unwrap()
        .args(["history", "log", "--dir", dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("first commit"))
        .stdout(predicate::str::contains("second commit"))
        .stdout(predicate::str::contains("alice"))
        .stdout(predicate::str::contains("bob"))
        .stdout(predicate::str::contains("genesis"));
}

#[test]
fn history_concepts_lists_olog_at_head() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        h.commit_schema(
            &neume_core::voice_schema().expect("voice"),
            "voice",
            "alice",
        )
        .expect("commit");
    }

    Command::cargo_bin("neume")
        .unwrap()
        .args(["history", "concepts", "--dir", dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("voice"))
        .stdout(predicate::str::contains("voice.name"));
}

#[test]
fn history_concepts_rejects_invalid_revision() {
    let dir = tempfile::tempdir().unwrap();
    neume_history::History::init(dir.path()).expect("init");
    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "concepts",
            "--dir",
            dir.path().to_str().unwrap(),
            "--rev",
            "not-a-hex",
        ])
        .assert()
        .failure();
}

#[test]
fn history_diff_reports_added_vertices() {
    let dir = tempfile::tempdir().unwrap();
    let (r1_hex, r2_hex) = {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        let r1 = h
            .commit_schema(
                &neume_core::midi_event_schema().expect("midi"),
                "midi",
                "alice",
            )
            .expect("c1");
        let r2 = h
            .commit_schema(&neume_core::voice_schema().expect("voice"), "voice", "bob")
            .expect("c2");
        (format!("{}", r1.object_id()), format!("{}", r2.object_id()))
    };

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "diff",
            "--dir",
            dir.path().to_str().unwrap(),
            "--from",
            &r1_hex,
            "--to",
            &r2_hex,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("+ vertex voice"));
}

#[test]
fn history_blame_attributes_vertex_to_introducing_author() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        h.commit_schema(
            &neume_core::voice_schema().expect("voice"),
            "introduce voice",
            "alice",
        )
        .expect("commit");
    }

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "blame",
            "--dir",
            dir.path().to_str().unwrap(),
            "--vertex",
            "voice",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("alice"))
        .stdout(predicate::str::contains("introduce voice"));
}

#[test]
fn history_blame_bar_uses_program_session_history() {
    let dir = tempfile::tempdir().unwrap();
    let revision = {
        let mut session =
            neume_history::session::SessionHistory::open(dir.path(), "alice").expect("open");
        let program = neume_dsl::parse("section 'verse' bars 4..8 voices all\n").expect("program");
        session
            .commit_program(&program, "introduce verse")
            .expect("commit")
    };

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "blame-bar",
            "--dir",
            dir.path().to_str().unwrap(),
            "--bar",
            "6",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(revision.object_id().to_string()));
}

#[test]
fn olog_dot_with_root_restricts_to_slice() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["olog", "dot", "--root", "midi_event"])
        .assert()
        .success()
        .stdout(predicate::str::contains("midi_event"))
        // Section vertex must NOT appear in the midi-event slice.
        .stdout(predicate::str::contains("\"section\"").not());
}

#[test]
fn olog_path_emits_a_directed_chain_or_empty() {
    // voice -> voice.pattern -> pattern is a directed chain in the
    // workspace olog: voice_schema cross-references pattern via a
    // `type` edge from voice.pattern to pattern.
    Command::cargo_bin("neume")
        .unwrap()
        .args(["olog", "path", "--from", "voice", "--to", "pattern"])
        .assert()
        .success()
        .stdout(predicate::str::contains("voice"))
        .stdout(predicate::str::contains("pattern"));
}

#[test]
fn olog_path_returns_empty_when_no_directed_route_exists() {
    // midi_event has no outgoing edges to album in the cross-ref
    // graph; the directed path is empty (assert no album line).
    let assertion = Command::cargo_bin("neume")
        .unwrap()
        .args(["olog", "path", "--from", "midi_event", "--to", "album"])
        .assert()
        .success();
    let out = String::from_utf8(assertion.get_output().stdout.clone()).unwrap();
    assert!(
        !out.contains("album"),
        "midi_event -> album should yield no directed path; got: {out}"
    );
}

#[test]
fn transforms_list_includes_well_known_built_ins() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["transforms", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("humanize"))
        .stdout(predicate::str::contains("swing"))
        .stdout(predicate::str::contains("density"))
        .stdout(predicate::str::contains("color"));
}

#[test]
fn old_lenses_subcommand_is_rejected_without_an_alias() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["lenses", "list"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand 'lenses'"));
}

#[test]
fn history_merge_base_finds_the_baseline_of_two_branches() {
    let dir = tempfile::tempdir().unwrap();
    let (baseline_hex, main_hex, alt_hex) = {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        let baseline = h
            .commit_schema(
                &neume_core::midi_event_schema().expect("midi"),
                "baseline",
                "a",
            )
            .expect("baseline");
        h.branch("alt", baseline).expect("branch");
        let main_tip = h
            .commit_schema(&neume_core::pattern_schema().expect("pattern"), "main", "a")
            .expect("main");
        h.checkout("alt").expect("checkout alt");
        let alt_tip = h
            .commit_schema(&neume_core::voice_schema().expect("voice"), "alt", "b")
            .expect("alt");
        (
            format!("{}", baseline.object_id()),
            format!("{}", main_tip.object_id()),
            format!("{}", alt_tip.object_id()),
        )
    };

    let assertion = Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "merge-base",
            "--dir",
            dir.path().to_str().unwrap(),
            "--a",
            &main_hex,
            "--b",
            &alt_hex,
        ])
        .assert()
        .success();
    let out = String::from_utf8(assertion.get_output().stdout.clone()).unwrap();
    assert!(
        out.trim() == baseline_hex,
        "expected baseline `{baseline_hex}`, got `{}`",
        out.trim()
    );
}

#[test]
fn history_is_ancestor_returns_zero_for_ancestor_relation() {
    let dir = tempfile::tempdir().unwrap();
    let (r1_hex, r2_hex) = {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        let r1 = h
            .commit_schema(&neume_core::midi_event_schema().expect("midi"), "c1", "a")
            .expect("c1");
        let r2 = h
            .commit_schema(&neume_core::pattern_schema().expect("pattern"), "c2", "a")
            .expect("c2");
        (format!("{}", r1.object_id()), format!("{}", r2.object_id()))
    };

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "is-ancestor",
            "--dir",
            dir.path().to_str().unwrap(),
            "--ancestor",
            &r1_hex,
            "--descendant",
            &r2_hex,
        ])
        .assert()
        .success();

    // And the reverse direction must fail: exit 1 (the silent shell
    // predicate) with no stdout or stderr.
    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "is-ancestor",
            "--dir",
            dir.path().to_str().unwrap(),
            "--ancestor",
            &r2_hex,
            "--descendant",
            &r1_hex,
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::is_empty());
}

#[test]
fn history_olog_at_head_lists_head_schema_concepts() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        h.commit_schema(&neume_core::voice_schema().expect("voice"), "voice", "a")
            .expect("commit");
    }
    Command::cargo_bin("neume")
        .unwrap()
        .args(["history", "olog", "--dir", dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("voice"))
        .stdout(predicate::str::contains("voice.pattern"));
}

#[test]
fn history_olog_union_aggregates_concepts_across_revisions() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        h.commit_schema(&neume_core::midi_event_schema().expect("midi"), "c1", "a")
            .expect("c1");
        h.commit_schema(&neume_core::voice_schema().expect("voice"), "c2", "a")
            .expect("c2");
    }
    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "olog",
            "--dir",
            dir.path().to_str().unwrap(),
            "--union",
        ])
        .assert()
        .success()
        // Both midi_event (from c1) and voice (from c2) appear in
        // the union olog, even though only the latter is in HEAD.
        .stdout(predicate::str::contains("midi_event"))
        .stdout(predicate::str::contains("voice"));
}

#[test]
fn history_olog_dot_format_emits_digraph_envelope() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut h = neume_history::History::init(dir.path()).expect("init");
        h.commit_schema(&neume_core::midi_event_schema().expect("midi"), "c", "a")
            .expect("commit");
    }
    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "history",
            "olog",
            "--dir",
            dir.path().to_str().unwrap(),
            "--format",
            "dot",
        ])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("digraph olog {\n"));
}
