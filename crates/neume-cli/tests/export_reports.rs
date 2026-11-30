//! End-to-end laws for the machine-readable `neume export` report.

use assert_cmd::Command;
use midly::{Format as SmfFormat, MidiMessage, Smf, TrackEventKind};
use neume_output::{ExportReport, ExportSupportStatus, ExportTarget};

const TWO_VOICES: &str = "voice a on drums = \"60 62\"\nvoice b on drums = \"64 65\"\n";

fn export(format: &str, extension: &str) -> (ExportReport, Vec<u8>, Vec<u8>) {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("two.neu");
    let output = directory.path().join(format!("out.{extension}"));
    std::fs::write(&input, TWO_VOICES).unwrap();
    let result = Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "-i",
            input.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            "-f",
            format,
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "export {format} failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report = serde_json::from_slice::<ExportReport>(&result.stdout).unwrap();
    (report, std::fs::read(output).unwrap(), result.stdout)
}

fn rejected_lilypond_export() -> (ExportReport, Vec<u8>, bool) {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("two.neu");
    let output = directory.path().join("out.ly");
    std::fs::write(&input, TWO_VOICES).unwrap();
    let result = Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "-i",
            input.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            "-f",
            "lilypond",
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(8));
    let report = serde_json::from_slice::<ExportReport>(&result.stdout).unwrap();
    let explains_selection =
        String::from_utf8_lossy(&result.stderr).contains("pass `--track-name <NAME>`");
    (
        report,
        result.stdout,
        !output.exists() && explains_selection,
    )
}

#[test]
fn successful_cli_reports_account_for_every_voice() {
    for (format, extension, target) in [
        ("midi", "mid", ExportTarget::Midi),
        ("mpe", "mid", ExportTarget::Mpe),
        ("musicxml", "musicxml", ExportTarget::MusicXml),
        ("rpp", "rpp", ExportTarget::ReaperRpp),
    ] {
        let (report, _, _) = export(format, extension);
        assert_eq!(report.target, target);
        assert_eq!(report.support_status, ExportSupportStatus::Supported);
        assert_eq!(report.voices.requested, ["a", "b"]);
        assert_eq!(report.voices.exported, ["a", "b"]);
        assert!(!report.diagnostics.is_empty());
        report.validate().unwrap();
    }
}

#[test]
fn multi_voice_artifacts_retain_every_requested_note() {
    let (_, midi_bytes, _) = export("midi", "mid");
    let midi = Smf::parse(&midi_bytes).unwrap();
    assert_eq!(midi.header.format, SmfFormat::Parallel);
    assert_eq!(midi.tracks.len(), 3);
    assert_eq!(note_on_count(&midi), 4);

    let (_, mpe_bytes, _) = export("mpe", "mid");
    let mpe = Smf::parse(&mpe_bytes).unwrap();
    assert_eq!(mpe.header.format, SmfFormat::SingleTrack);
    assert_eq!(note_on_count(&mpe), 4);

    let (_, musicxml_bytes, _) = export("musicxml", "musicxml");
    let musicxml = String::from_utf8(musicxml_bytes).unwrap();
    assert_eq!(musicxml.matches("<part-name>").count(), 2);
    assert_eq!(musicxml.matches("<note>").count(), 4);

    let (_, rpp_bytes, _) = export("rpp", "rpp");
    let rpp = String::from_utf8(rpp_bytes).unwrap();
    assert_eq!(rpp.matches("<TRACK").count(), 2);
    assert_eq!(rpp_note_on_count(&rpp), 4);
}

#[test]
fn lilypond_voice_limit_is_json_visible_before_failure() {
    let (report, _, clean_rejection) = rejected_lilypond_export();
    assert!(clean_rejection, "rejection was partial or unexplained");
    assert_eq!(report.target, ExportTarget::Lilypond);
    assert_eq!(report.support_status, ExportSupportStatus::Unsupported);
    assert_eq!(report.voices.requested, ["a", "b"]);
    assert!(report.voices.exported.is_empty());
    let limit = report.voices.limit.unwrap();
    assert_eq!(limit.maximum_voices, 1);
    assert_eq!(limit.reason.code, "lilypond.cli.single_voice_limit");
}

#[test]
fn report_json_is_deterministic_for_all_five_target_mappings() {
    for (format, extension) in [
        ("midi", "mid"),
        ("mpe", "mid"),
        ("musicxml", "musicxml"),
        ("rpp", "rpp"),
    ] {
        let (_, _, first) = export(format, extension);
        let (_, _, second) = export(format, extension);
        assert_eq!(first, second, "unstable {format} JSON report");
    }
    let (_, first, _) = rejected_lilypond_export();
    let (_, second, _) = rejected_lilypond_export();
    assert_eq!(first, second, "unstable lilypond JSON report");
}

fn note_on_count(smf: &Smf<'_>) -> usize {
    smf.tracks
        .iter()
        .flat_map(|track| track.iter())
        .filter(|event| {
            matches!(
                event.kind,
                TrackEventKind::Midi {
                    message: MidiMessage::NoteOn { vel, .. },
                    ..
                } if vel.as_int() > 0
            )
        })
        .count()
}

fn rpp_note_on_count(source: &str) -> usize {
    source
        .lines()
        .filter(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 5 || fields[0] != "E" {
                return false;
            }
            let status = u8::from_str_radix(fields[2], 16).ok();
            let velocity = u8::from_str_radix(fields[4], 16).ok();
            status.is_some_and(|status| status & 0xf0 == 0x90)
                && velocity.is_some_and(|velocity| velocity > 0)
        })
        .count()
}
