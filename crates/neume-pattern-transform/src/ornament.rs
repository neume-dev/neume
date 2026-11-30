//! Tuning-aware ornament expansion.
//!
//! [`realize_ornament_pattern`] is the complete bridge: it replaces each host
//! note with a finite sub-note gesture and returns the accompanying
//! target-independent [`PitchGesture`] stream separately. [`Ornament`]
//! implements the ordinary MIDI-pattern transform trait and returns the
//! discrete half. Scheduler and output integrations explicitly realize the
//! continuous half against target capabilities.

use neume_core::{
    MidiEvent, Pattern, PitchBendEvent, PitchGesture, PitchGestureApproximation, PitchGestureError,
    PitchGestureEvidence, PitchGestureTarget, Ticks,
};
use neume_ornament::OrnamentRegistry;
use neume_synth::TuningTable;

use crate::registry::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

/// Complete result of realizing an ornament over a MIDI pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct OrnamentedPattern {
    /// Replacement note pattern.
    pub notes: Pattern<MidiEvent>,
    /// Target-independent pitch intentions.
    pub pitch_gestures: Vec<PitchGesture>,
}

/// Target-specific ornament pitch stream and its audit evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct RealizedOrnamentPitch {
    /// Pitch bends to interleave with the replacement notes.
    pub bends: Pattern<PitchBendEvent>,
    /// One stable evidence record per source pitch gesture.
    pub evidence: Vec<PitchGestureEvidence>,
}

impl OrnamentedPattern {
    /// Realize every pitch intention against capabilities selected by the
    /// caller.
    ///
    /// The callback makes channel allocation and target choice explicit. In
    /// particular, ordinary MIDI callers must construct
    /// [`PitchGestureTarget::midi`] with an explicit channel sharing scope.
    pub fn realize_pitch<F>(
        &self,
        approximation: PitchGestureApproximation,
        mut target_for: F,
    ) -> Result<RealizedOrnamentPitch, PitchGestureError>
    where
        F: FnMut(&PitchGesture) -> Result<PitchGestureTarget, PitchGestureError>,
    {
        let mut bends = Vec::new();
        let mut evidence = Vec::with_capacity(self.pitch_gestures.len());
        for gesture in &self.pitch_gestures {
            let target = target_for(gesture)?;
            let realized = gesture.realize(&target, approximation)?;
            let (gesture_bends, gesture_evidence) = realized.into_parts();
            bends.extend(gesture_bends);
            evidence.push(gesture_evidence);
        }
        bends.sort_by_key(|event| {
            (
                neume_core::Event::start_tick(event),
                event.channel(),
                event.value(),
            )
        });
        Ok(RealizedOrnamentPitch {
            bends: Pattern::from_events(bends, format!("{}:ornament:bends", self.notes.name)),
            evidence,
        })
    }
}

/// Expand one ornament family over every host event in `pattern`.
///
/// The result retains continuous pitch meaning. A target adapter can later
/// sample it without forcing MIDI constraints into ornament semantics.
///
/// # Errors
///
/// Returns an error when `family` is not present in the registry.
pub fn realize_ornament_pattern(
    pattern: &Pattern<MidiEvent>,
    family: &str,
    params: &[(String, f64)],
    tuning: &TuningTable,
    ppq: u32,
    registry: &OrnamentRegistry,
) -> Result<OrnamentedPattern, PatternTransformError> {
    if registry.get(family).is_none() {
        return Err(PatternTransformError::Inapplicable {
            transform: "ornament".to_owned(),
            message: format!("unknown ornament family `{family}`"),
        });
    }
    let mut notes = Vec::new();
    let mut pitch_gestures = Vec::new();
    for host in pattern.events() {
        let gesture = registry
            .realize(family, host, params, tuning, ppq)
            .expect("family presence was checked");
        pitch_gestures.extend(OrnamentRegistry::chronological_pitch_gestures(&gesture));
        notes.extend(gesture.notes);
    }
    notes.sort_by_key(|event| (neume_core::Event::start_tick(event), event.pitch()));
    pitch_gestures.sort_by_key(PitchGesture::start_tick);
    Ok(OrnamentedPattern {
        notes: Pattern::from_events(notes, pattern.name.clone()),
        pitch_gestures,
    })
}

/// Registry transform `ornament(:family, :tuning?, params...)`.
///
/// Parameter arguments may be `(name, value)` tuples. Numeric positional
/// arguments map to `depth` and `rate`, in that order. The continuous pitch
/// stream is available through
/// [`realize_ornament_pattern`]; the trait result is its discrete note pattern.
pub struct Ornament;

impl PatternTransform for Ornament {
    fn name(&self) -> &'static str {
        "ornament"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let family = symbol_or_string(args, 0, self.name())?;
        let mut cursor = 1;
        let tuning = args
            .get(cursor)
            .and_then(transform_arg_text)
            .and_then(TuningTable::named)
            .map_or_else(
                || TuningTable::edo(12).with_name("12tet"),
                |resolved| {
                    cursor += 1;
                    resolved
                },
            );
        let params = parse_params(&args[cursor..], cursor, self.name())?;
        let registry = OrnamentRegistry::with_builtins();
        let realized =
            realize_ornament_pattern(pattern, family, &params, &tuning, ctx.ppq, &registry)?;
        Ok((realized.notes, ctx.span))
    }
}

fn transform_arg_text(argument: &PatternTransformArg) -> Option<&str> {
    match argument {
        PatternTransformArg::Symbol(value) | PatternTransformArg::Str(value) => Some(value),
        PatternTransformArg::Int(_)
        | PatternTransformArg::UInt(_)
        | PatternTransformArg::Float(_)
        | PatternTransformArg::Expr(_)
        | PatternTransformArg::List(_)
        | PatternTransformArg::Tuple(_) => None,
    }
}

fn symbol_or_string<'a>(
    args: &'a [PatternTransformArg],
    position: usize,
    transform: &str,
) -> Result<&'a str, PatternTransformError> {
    args.get(position)
        .and_then(transform_arg_text)
        .ok_or_else(|| PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position,
            message: "expected a symbol or string".to_owned(),
        })
}

fn numeric(argument: &PatternTransformArg) -> Option<f64> {
    match argument {
        PatternTransformArg::Int(value) => Some(f64::from(*value)),
        PatternTransformArg::UInt(value) => Some(f64::from(*value)),
        PatternTransformArg::Float(value) => Some(*value),
        PatternTransformArg::Str(_)
        | PatternTransformArg::Expr(_)
        | PatternTransformArg::Symbol(_)
        | PatternTransformArg::List(_)
        | PatternTransformArg::Tuple(_) => None,
    }
}

fn parse_params(
    args: &[PatternTransformArg],
    offset: usize,
    transform: &str,
) -> Result<Vec<(String, f64)>, PatternTransformError> {
    const POSITIONAL_NAMES: &[&str] = &["depth", "rate"];
    args.iter()
        .enumerate()
        .map(|(index, argument)| match argument {
            PatternTransformArg::Tuple(pair) if pair.len() == 2 => {
                let name =
                    transform_arg_text(&pair[0]).ok_or_else(|| PatternTransformError::BadArg {
                        transform: transform.to_owned(),
                        position: offset + index,
                        message: "parameter tuple name must be a symbol or string".to_owned(),
                    })?;
                let value = numeric(&pair[1])
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| PatternTransformError::BadArg {
                        transform: transform.to_owned(),
                        position: offset + index,
                        message: "parameter tuple value must be finite and numeric".to_owned(),
                    })?;
                Ok((name.to_owned(), value))
            }
            other => {
                let value = numeric(other)
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| PatternTransformError::BadArg {
                        transform: transform.to_owned(),
                        position: offset + index,
                        message: "expected a numeric value or (name, value) tuple".to_owned(),
                    })?;
                let name =
                    POSITIONAL_NAMES
                        .get(index)
                        .ok_or_else(|| PatternTransformError::BadArg {
                            transform: transform.to_owned(),
                            position: offset + index,
                            message: "too many positional ornament parameters".to_owned(),
                        })?;
                Ok(((*name).to_owned(), value))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use neume_core::MidiEvent;
    use neume_core::ticks::{Meter, QUARTER};
    use neume_stoch::SeedPath;

    use super::*;

    fn pattern() -> Pattern<MidiEvent> {
        Pattern::from_events([MidiEvent::new(0, QUARTER, 69, 100, 0).unwrap()], "host")
    }

    fn ctx() -> PatternTransformContext {
        PatternTransformContext {
            span: QUARTER,
            cycle: Meter::standard().to_cycle(),
            ppq: 480,
            channel: 0,
            voice_name: "voice".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
        }
    }

    #[test]
    fn complete_bridge_retains_pitch_bends() {
        let realized = realize_ornament_pattern(
            &pattern(),
            "kampita",
            &[("depth".to_owned(), 1.0), ("rate".to_owned(), 5.0)],
            &TuningTable::sruti_22(),
            480,
            &OrnamentRegistry::with_builtins(),
        )
        .unwrap();
        assert_eq!(realized.notes.len(), 1);
        assert_eq!(realized.pitch_gestures.len(), 1);
        let target =
            PitchGestureTarget::built_in_synth(0, neume_core::PitchBendRange::new(2.0).unwrap())
                .unwrap();
        let pitch = realized
            .realize_pitch(
                PitchGestureApproximation::new(16, neume_core::PitchRangeOverflow::Reject).unwrap(),
                |_| Ok(target.clone()),
            )
            .unwrap();
        assert!(pitch.bends.events().iter().any(|bend| bend.value() != 0));
        assert_eq!(pitch.evidence.len(), 1);
    }

    #[test]
    fn registered_transform_expands_discrete_ornament() {
        let (realized, span) = Ornament
            .apply(
                &pattern(),
                &[
                    PatternTransformArg::Symbol("trill".to_owned()),
                    PatternTransformArg::Symbol("12tet".to_owned()),
                    PatternTransformArg::Tuple(vec![
                        PatternTransformArg::Symbol("repeats".to_owned()),
                        PatternTransformArg::UInt(3),
                    ]),
                ],
                &ctx(),
            )
            .unwrap();
        assert_eq!(realized.len(), 6);
        assert_eq!(span, QUARTER);
    }

    #[test]
    fn unknown_family_is_rejected() {
        let error = Ornament
            .apply(
                &pattern(),
                &[PatternTransformArg::Symbol("missing".to_owned())],
                &ctx(),
            )
            .unwrap_err();
        assert!(error.to_string().contains("unknown ornament family"));
    }
}
