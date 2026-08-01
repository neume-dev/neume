//! Repository contracts for optional pinned downstream runners.

use std::collections::HashSet;

use neume_core::ticks::{BAR, QUARTER};
use neume_core::{AnnotatedMidiEvent, Composition, MidiEvent, Pattern, Section, Voice};
use neume_foreign::routes::{
    CsoundScoreCodec, LilypondScoreCodec, PatternComplement, PatternDocument, ScoreComplement,
    ScoreTarget, SuperColliderScoreCodec, TranslationPolicy, csound_score_profile,
    translate_pattern,
};
use neume_foreign::{DownstreamEvidence, EVIDENCE_REVISION, Language, Registry};
use serde::Deserialize;

const PROFILES: &str = include_str!("../../../bridges/downstream/profiles.json");
const LOCAL_NOT_RUN: &str = include_str!("../../../bridges/downstream/evidence/local-not-run.json");
const CSOUND_GOLDEN: &str = include_str!("../../../bridges/downstream/fixtures/csound/golden.json");

#[derive(Deserialize)]
struct ProfilesDocument {
    evidence_revision: u32,
    profiles: Vec<RunnerProfile>,
}

#[derive(Deserialize)]
struct RunnerProfile {
    id: String,
    language: Language,
    generator_profile: String,
    runner: RunnerIdentity,
}

#[derive(Deserialize)]
struct RunnerIdentity {
    identity: String,
    version: String,
}

#[derive(Deserialize)]
struct LocalNotRun {
    evidence_revision: u32,
    canonical_manifest_updated: bool,
    profiles: Vec<LocalRecord>,
}

#[derive(Deserialize)]
struct LocalRecord {
    language: Language,
    invocation_profile: String,
    downstream_parse: DownstreamEvidence,
    downstream_execute: DownstreamEvidence,
}

#[derive(Deserialize)]
struct GoldenContract {
    score_profile: GoldenScoreProfile,
}

#[derive(Deserialize)]
struct GoldenScoreProfile {
    native: Vec<String>,
    normalized: Vec<String>,
    retained: Vec<String>,
    rejected: Vec<String>,
}

#[test]
fn profiles_pin_four_independent_runners_at_evidence_revision_eight() {
    let document: ProfilesDocument = serde_json::from_str(PROFILES).expect("profile document");
    assert_eq!(document.evidence_revision, EVIDENCE_REVISION);
    assert_eq!(document.profiles.len(), 4);
    let languages = document
        .profiles
        .iter()
        .map(|profile| profile.language)
        .collect::<HashSet<_>>();
    assert_eq!(
        languages,
        HashSet::from([
            Language::Tidal,
            Language::SuperCollider,
            Language::Csound,
            Language::Lilypond,
        ])
    );
    assert!(document.profiles.iter().any(|profile| {
        profile.id == "tidal-1.10.1-ghci-v1"
            && profile.runner.identity == "tidal-ghci"
            && profile.runner.version == "Tidal 1.10.1 with GHC 9.8.2"
    }));
    assert!(document.profiles.iter().any(|profile| {
        profile.id == "supercollider-3.14.1-sclang-v1"
            && profile.runner.identity == "sclang"
            && profile.runner.version == "3.14.1"
    }));
    assert!(document.profiles.iter().any(|profile| {
        profile.id == "csound-6.18.1-render-v1"
            && profile.runner.identity == "csound"
            && profile.runner.version == "1:6.18.1+dfsg-1ubuntu4"
    }));
    assert!(document.profiles.iter().any(|profile| {
        profile.id == "lilypond-2.24.4-engrave-v1"
            && profile.runner.identity == "lilypond"
            && profile.runner.version == "2.24.4"
    }));
}

#[test]
fn representative_fixtures_are_emitted_by_the_existing_corpus_abstractions() {
    let document: ProfilesDocument = serde_json::from_str(PROFILES).expect("profile document");
    for profile in document.profiles {
        let actual = emit_profile(&profile.generator_profile);
        let expected = match profile.language {
            Language::Tidal => {
                include_str!("../../../bridges/downstream/fixtures/tidal/representative.hs")
            }
            Language::SuperCollider => include_str!(
                "../../../bridges/downstream/fixtures/supercollider/representative.scd"
            ),
            Language::Csound => {
                include_str!("../../../bridges/downstream/fixtures/csound/representative.csd")
            }
            Language::Lilypond => {
                include_str!("../../../bridges/downstream/fixtures/lilypond/representative.ly")
            }
            language => panic!("unexpected downstream profile language: {language:?}"),
        };
        assert_eq!(actual, expected, "{} fixture drifted", profile.id);
    }
}

#[test]
fn supplemental_runner_contract_does_not_upgrade_builtin_bridge_claims() {
    let registry = Registry::new();
    for language in [
        Language::Tidal,
        Language::SuperCollider,
        Language::Csound,
        Language::Lilypond,
    ] {
        let evidence = registry.bridge_evidence(language).expect("bridge evidence");
        assert!(matches!(
            evidence.downstream_parse,
            DownstreamEvidence::NotRun { .. }
        ));
        assert!(matches!(
            evidence.downstream_execute,
            DownstreamEvidence::NotRun { .. }
        ));
    }
}

#[test]
fn checked_local_evidence_is_complete_and_honestly_not_run() {
    let evidence: LocalNotRun = serde_json::from_str(LOCAL_NOT_RUN).expect("local evidence");
    assert_eq!(evidence.evidence_revision, EVIDENCE_REVISION);
    assert!(!evidence.canonical_manifest_updated);
    assert_eq!(evidence.profiles.len(), 4);
    for record in evidence.profiles {
        assert!(!record.invocation_profile.is_empty());
        assert!(matches!(
            record.downstream_parse,
            DownstreamEvidence::NotRun { reason } if !reason.is_empty()
        ));
        assert!(matches!(
            record.downstream_execute,
            DownstreamEvidence::NotRun { reason } if !reason.is_empty()
        ));
        assert!(matches!(
            record.language,
            Language::Tidal | Language::SuperCollider | Language::Csound | Language::Lilypond
        ));
    }
}

#[test]
fn csound_golden_loss_contract_is_the_authoritative_score_target_profile() {
    let golden: GoldenContract = serde_json::from_str(CSOUND_GOLDEN).expect("golden contract");
    let profile = csound_score_profile();
    assert_eq!(golden.score_profile.native, profile.native);
    assert_eq!(golden.score_profile.normalized, profile.normalized);
    assert_eq!(golden.score_profile.retained, profile.retained);
    assert_eq!(golden.score_profile.rejected, profile.rejected);
}

fn emit_profile(profile: &str) -> String {
    let output = match profile {
        "tidal" => translate_pattern(
            &tidal_source(),
            Language::Tidal,
            TranslationPolicy::default(),
        )
        .expect("translate Tidal pattern")
        .source
        .as_text()
        .expect("Tidal text source")
        .to_owned(),
        "supercollider" => SuperColliderScoreCodec
            .create(
                &representative_score(),
                score_complement(),
                TranslationPolicy::default(),
            )
            .expect("create SuperCollider score")
            .text_source()
            .expect("SuperCollider text source")
            .to_owned(),
        "lilypond" => LilypondScoreCodec
            .create(
                &notation_score(),
                score_complement(),
                TranslationPolicy::default(),
            )
            .expect("create LilyPond score")
            .text_source()
            .expect("LilyPond text source")
            .to_owned(),
        "csound" => CsoundScoreCodec
            .create(
                &representative_score(),
                score_complement(),
                TranslationPolicy::default(),
            )
            .expect("create Csound score")
            .text_source()
            .expect("Csound text source")
            .to_owned(),
        _ => panic!("unknown generator profile: {profile}"),
    };
    format!(
        "{}\n",
        output
            .lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
    )
}

fn tidal_source() -> PatternDocument {
    PatternDocument::text(
        Language::Neume,
        "@bpm 120\nvoice lead on synth = \"a4 ~ c5 e5\"\n",
        PatternComplement::default(),
    )
}

fn representative_score() -> Composition<AnnotatedMidiEvent> {
    score_with_velocities([100, 80, 60])
}

fn notation_score() -> Composition<AnnotatedMidiEvent> {
    score_with_velocities([100, 100, 100])
}

fn score_with_velocities(velocities: [u8; 3]) -> Composition<AnnotatedMidiEvent> {
    Composition::new(
        "Downstream Csound Golden",
        120.0,
        neume_core::ticks::Meter::standard(),
        vec![Section::new(
            "golden",
            0,
            BAR,
            vec![Voice::new(
                "lead",
                Pattern::from_events(
                    vec![
                        note(0, 69, velocities[0]),
                        note(2 * QUARTER, 72, velocities[1]),
                        note(3 * QUARTER, 76, velocities[2]),
                    ],
                    "downstream-csound-golden",
                ),
                0,
                "melody",
            )],
        )],
    )
}

fn note(start: i64, pitch: u8, velocity: u8) -> AnnotatedMidiEvent {
    AnnotatedMidiEvent::from_midi(
        MidiEvent::new(start, QUARTER, pitch, velocity, 0).expect("valid golden event"),
    )
}

fn score_complement() -> ScoreComplement {
    let mut complement = ScoreComplement::default();
    complement
        .voice_buses
        .insert("lead".to_owned(), "synth".to_owned());
    complement
}
