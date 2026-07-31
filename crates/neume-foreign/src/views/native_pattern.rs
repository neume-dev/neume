//! Shared conversion between the view hub's mini-notation bodies and typed events.

use neume_core::ticks::{BAR, Ticks};
use neume_core::{MidiEvent, Pattern};

use crate::bridges::tidal_mini::{pattern_to_mini_string_for_bus, tidal_mini_to_pattern};
use crate::{Language, LanguageError, Registry};

#[derive(Clone, Debug)]
pub(crate) struct GridStep {
    pub(crate) duration_ticks: Ticks,
    pub(crate) event: Option<MidiEvent>,
}

pub(crate) fn body_to_pattern(
    language: Language,
    voice_name: &str,
    body: &str,
) -> Result<Pattern<MidiEvent>, LanguageError> {
    let trimmed = body.trim();
    let Some(mini) = trimmed
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
    else {
        return Err(LanguageError::UnencodableComplement {
            language,
            detail: format!(
                "voice `{voice_name}` uses an opaque Neume expression; this target requires executable mini-notation material"
            ),
        });
    };
    if neume_dsl::mini::linear_event_token_offsets(mini).is_none() {
        return Err(LanguageError::UnencodableComplement {
            language,
            detail: format!(
                "voice `{voice_name}` uses nonlinear mini-notation outside the executable common subset"
            ),
        });
    }
    let schema = Registry::global().parse(Language::TidalMini, mini.as_bytes(), "voice.mini")?;
    let pattern =
        tidal_mini_to_pattern(&schema).map_err(|error| LanguageError::Parse(error.to_string()))?;
    if pattern.is_empty() && !mini.trim().is_empty() {
        return Err(LanguageError::UnencodableComplement {
            language,
            detail: format!(
                "voice `{voice_name}` contains only rests, whose source grid is not retained by the event view"
            ),
        });
    }
    Ok(pattern)
}

pub(crate) fn require_native_program(
    language: Language,
    program: &super::ProgramView,
) -> Result<Vec<Pattern<MidiEvent>>, LanguageError> {
    if !program.complement.is_empty() {
        return Err(LanguageError::UnencodableComplement {
            language,
            detail: format!(
                "{} program-level complement entries have no native representation",
                program.complement.len()
            ),
        });
    }
    program
        .voices
        .iter()
        .map(|voice| body_to_pattern(language, &voice.name, &voice.body))
        .collect()
}

pub(crate) fn pattern_to_grid(pattern: &Pattern<MidiEvent>) -> Vec<GridStep> {
    if pattern.is_empty() {
        return vec![GridStep {
            duration_ticks: BAR,
            event: None,
        }];
    }
    let slot = pattern
        .events()
        .iter()
        .map(MidiEvent::duration_ticks)
        .min()
        .unwrap_or(BAR)
        .max(1);
    let slots = (BAR / slot).max(1);
    (0..slots)
        .map(|index| {
            let start = index * slot;
            GridStep {
                duration_ticks: slot,
                event: pattern
                    .events()
                    .iter()
                    .find(|event| event.start_tick() == start)
                    .copied(),
            }
        })
        .collect()
}

pub(crate) fn events_to_body(events: Vec<MidiEvent>, bus: &str) -> String {
    let pattern = Pattern::from_events(events, "foreign-native");
    format!("\"{}\"", pattern_to_mini_string_for_bus(&pattern, bus))
}

pub(crate) fn ticks_to_beats(ticks: Ticks) -> f64 {
    ticks as f64 / (BAR as f64 / 4.0)
}

pub(crate) fn beats_to_ticks(beats: f64) -> Ticks {
    (beats * (BAR as f64 / 4.0)).round() as Ticks
}
