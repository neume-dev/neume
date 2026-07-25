//! Onset-union sweep with sustained-note carryover.

use std::collections::{BTreeMap, BTreeSet};

use neume_core::{Event, MidiEvent, Pattern, Ticks};

use crate::{Simultaneity, VoiceId};

#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub simultaneity: Simultaneity,
    pub onsets: BTreeSet<VoiceId>,
}

/// Build simultaneities at the union of every voice's onset ticks.
///
/// Notes whose half-open sounding span contains a later onset are carried
/// into that simultaneity. Zero-duration events sound at their own onset only.
#[must_use]
pub fn simultaneities(voices: &BTreeMap<String, Pattern<MidiEvent>>) -> Vec<Simultaneity> {
    frames(voices)
        .into_iter()
        .map(|frame| frame.simultaneity)
        .collect()
}

pub(crate) fn frames(voices: &BTreeMap<String, Pattern<MidiEvent>>) -> Vec<Frame> {
    let ticks: BTreeSet<Ticks> = voices
        .values()
        .flat_map(|pattern| pattern.events().iter().map(MidiEvent::start_tick))
        .collect();

    ticks
        .into_iter()
        .map(|tick| {
            let mut notes = Vec::new();
            let mut onsets = BTreeSet::new();
            for (name, pattern) in voices {
                let voice = VoiceId::new(name);
                let mut pitches = Vec::new();
                for event in pattern.events() {
                    if event.start_tick() == tick {
                        onsets.insert(voice.clone());
                    }
                    let sounds_now = event.start_tick() == tick
                        || (event.start_tick() < tick && Event::end_tick(event) > tick);
                    if sounds_now {
                        pitches.push(event.pitch());
                    }
                }
                pitches.sort_unstable();
                pitches.dedup();
                notes.extend(pitches.into_iter().map(|pitch| (voice.clone(), pitch)));
            }
            Frame {
                simultaneity: Simultaneity { tick, notes },
                onsets,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(tick: Ticks, duration: Ticks, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, duration, pitch, 100, 0).unwrap()
    }

    #[test]
    fn sustained_chord_is_carried_under_a_moving_voice() {
        let voices = BTreeMap::from([
            (
                "alto".into(),
                Pattern::from_events([event(0, 960, 64)], "alto"),
            ),
            (
                "bass".into(),
                Pattern::from_events([event(0, 960, 48)], "bass"),
            ),
            (
                "lead".into(),
                Pattern::from_events(
                    [event(0, 240, 72), event(240, 240, 74), event(480, 240, 76)],
                    "lead",
                ),
            ),
        ]);
        let actual = simultaneities(&voices);
        assert_eq!(
            actual,
            vec![
                Simultaneity {
                    tick: 0,
                    notes: vec![
                        (VoiceId::from("alto"), 64),
                        (VoiceId::from("bass"), 48),
                        (VoiceId::from("lead"), 72),
                    ],
                },
                Simultaneity {
                    tick: 240,
                    notes: vec![
                        (VoiceId::from("alto"), 64),
                        (VoiceId::from("bass"), 48),
                        (VoiceId::from("lead"), 74),
                    ],
                },
                Simultaneity {
                    tick: 480,
                    notes: vec![
                        (VoiceId::from("alto"), 64),
                        (VoiceId::from("bass"), 48),
                        (VoiceId::from("lead"), 76),
                    ],
                },
            ]
        );
    }
}
