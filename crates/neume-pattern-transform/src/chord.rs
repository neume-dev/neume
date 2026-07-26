//! Harmonic-field pitch quantisation.

use neume_core::ticks::Ticks;
use neume_core::{MidiEvent, Pattern};

use crate::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

/// `chord(:field)` -- map every event to the nearest tone in a harmonic field.
pub struct Chord;

impl PatternTransform for Chord {
    fn name(&self) -> &str {
        "chord"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let field = match args.first() {
            Some(PatternTransformArg::Symbol(field)) => field,
            _ => {
                return Err(PatternTransformError::BadArg {
                    transform: self.name().to_owned(),
                    position: 0,
                    message: "expected a harmonic field symbol such as `:changes`".to_owned(),
                });
            }
        };
        let harmony =
            ctx.harmonic_context
                .as_ref()
                .ok_or_else(|| PatternTransformError::Inapplicable {
                    transform: self.name().to_owned(),
                    message: "the requested harmonic field is not defined".to_owned(),
                })?;
        if harmony.name() != field {
            return Err(PatternTransformError::Inapplicable {
                transform: self.name().to_owned(),
                message: format!(
                    "requested field `{field}` but context contains `{}`",
                    harmony.name()
                ),
            });
        }
        let mapped = pattern.map(|event| {
            let pitch = event.pitch();
            let nearest = harmony
                .realize(event.start_tick(), 0, 10)
                .into_iter()
                .min_by_key(|candidate| {
                    (
                        (i16::from(*candidate) - i16::from(pitch)).unsigned_abs(),
                        *candidate,
                    )
                })
                .unwrap_or(pitch);
            event.with_pitch(nearest)
        });
        Ok((mapped, ctx.span))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::{Meter, PPQ};
    use neume_harmony::{HarmonicTimeline, parse_chord_symbol};
    use neume_stoch::SeedPath;

    #[test]
    fn maps_each_onset_against_the_chord_in_force() {
        let harmony = HarmonicTimeline::from_chords(
            "changes",
            vec![
                parse_chord_symbol("C").unwrap(),
                parse_chord_symbol("G7").unwrap(),
            ],
            480,
        )
        .unwrap();
        let pattern = Pattern::from_events(
            [
                MidiEvent::new(0, 120, 61, 100, 0).unwrap(),
                MidiEvent::new(480, 120, 61, 100, 0).unwrap(),
            ],
            "melody",
        );
        let ctx = PatternTransformContext {
            span: 960,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ as u32,
            channel: 0,
            voice_name: "melody".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: Some(std::sync::Arc::new(harmony)),
        };
        let (result, _) = Chord
            .apply(
                &pattern,
                &[PatternTransformArg::Symbol("changes".to_owned())],
                &ctx,
            )
            .unwrap();
        assert_eq!(
            result
                .events()
                .iter()
                .map(MidiEvent::pitch)
                .collect::<Vec<_>>(),
            vec![60, 62]
        );

        let error = Chord
            .apply(
                &pattern,
                &[PatternTransformArg::Symbol("wrong".to_owned())],
                &ctx,
            )
            .unwrap_err();
        assert!(matches!(error, PatternTransformError::Inapplicable { .. }));
    }
}
