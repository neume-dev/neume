//! Emit the pinned downstream corpus or the current revision 8 manifest.

use std::env;

use neume_core::ticks::{BAR, QUARTER};
use neume_core::{AnnotatedMidiEvent, Composition, MidiEvent, Pattern, Section, Voice};
use neume_foreign::routes::{
    CsoundScoreCodec, LilypondScoreCodec, PatternComplement, PatternDocument, ScoreComplement,
    ScoreTarget, SuperColliderScoreCodec, TranslationPolicy, translate_pattern,
};
use neume_foreign::{Language, Registry};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        [command] if command == "manifest" => {
            println!(
                "{}",
                serde_json::to_string_pretty(Registry::new().evidence())?
            );
        }
        [command, profile] if command == "emit" => {
            print!("{}", emit_profile(profile)?);
        }
        _ => {
            return Err(
                "usage: downstream_bridge manifest | downstream_bridge emit PROFILE".into(),
            );
        }
    }
    Ok(())
}

fn emit_profile(profile: &str) -> Result<String, Box<dyn std::error::Error>> {
    let output = match profile {
        "tidal" => translate_pattern(
            &tidal_source(),
            Language::Tidal,
            TranslationPolicy::default(),
        )?
        .source
        .as_text()
        .ok_or("Tidal pattern route returned a binary carrier")?
        .to_owned(),
        "supercollider" => SuperColliderScoreCodec
            .create(
                &representative_score(),
                score_complement(),
                TranslationPolicy::default(),
            )?
            .text_source()?
            .to_owned(),
        "lilypond" => LilypondScoreCodec
            .create(
                &notation_score(),
                score_complement(),
                TranslationPolicy::default(),
            )?
            .text_source()?
            .to_owned(),
        "csound" => CsoundScoreCodec
            .create(
                &representative_score(),
                score_complement(),
                TranslationPolicy::default(),
            )?
            .text_source()?
            .to_owned(),
        _ => return Err(format!("unknown downstream profile `{profile}`").into()),
    };
    Ok(normalize_fixture_source(&output))
}

fn normalize_fixture_source(source: &str) -> String {
    format!(
        "{}\n",
        source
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
