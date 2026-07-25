//! Tuning-aware ornament expansion.
//!
//! [`realize_ornament_pattern`] is the complete bridge: it replaces each host
//! note with a finite sub-note gesture and returns the accompanying
//! [`PitchBendEvent`] stream separately so the scheduler can interleave it
//! through the runtime's existing pitch-bend path. [`Ornament`] implements the
//! ordinary MIDI-pattern lens trait and returns the discrete half; scheduler
//! integrations use the complete bridge.

use neume_core::{MidiEvent, Pattern, PitchBendEvent, Ticks};
use neume_ornament::OrnamentRegistry;
use neume_synth::TuningTable;

use crate::registry::{Lens, LensArg, LensCtx, LensError};

/// Complete result of realizing an ornament over a MIDI pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct OrnamentedPattern {
    /// Replacement note pattern.
    pub notes: Pattern<MidiEvent>,
    /// Pitch bends to interleave with the replacement notes.
    pub bends: Pattern<PitchBendEvent>,
}

/// Expand one ornament family over every host event in `pattern`.
///
/// The result directly reuses `PitchBendEvent`; callers can route `bends`
/// through `neume-rt` alongside the note pattern without translating through
/// an ornament-specific runtime representation.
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
) -> Result<OrnamentedPattern, LensError> {
    if registry.get(family).is_none() {
        return Err(LensError::Inapplicable {
            lens: "ornament".to_owned(),
            message: format!("unknown ornament family `{family}`"),
        });
    }
    let mut notes = Vec::new();
    let mut bends = Vec::new();
    for host in pattern.events() {
        let gesture = registry
            .realize(family, host, params, tuning, ppq)
            .expect("family presence was checked");
        bends.extend(OrnamentRegistry::chronological_bends(&gesture));
        notes.extend(gesture.notes);
    }
    notes.sort_by_key(|event| (neume_core::Event::start_tick(event), event.pitch()));
    bends.sort_by_key(|event| {
        (
            neume_core::Event::start_tick(event),
            event.channel(),
            event.value(),
        )
    });
    Ok(OrnamentedPattern {
        notes: Pattern::from_events(notes, pattern.name.clone()),
        bends: Pattern::from_events(bends, format!("{}:{family}:bends", pattern.name)),
    })
}

/// Registry lens `ornament(:family, :tuning?, params...)`.
///
/// Parameter arguments may be `(name, value)` tuples. Numeric positional
/// arguments map to `depth`, `rate`, `steps`, and `bend_range`, in that order.
/// The complete bend stream is available through
/// [`realize_ornament_pattern`]; the trait result is its discrete note pattern.
pub struct Ornament;

impl Lens for Ornament {
    fn name(&self) -> &'static str {
        "ornament"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[LensArg],
        ctx: &LensCtx,
    ) -> Result<(Pattern<MidiEvent>, Ticks), LensError> {
        let family = symbol_or_string(args, 0, self.name())?;
        let mut cursor = 1;
        let tuning = args
            .get(cursor)
            .and_then(lens_arg_text)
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

fn lens_arg_text(argument: &LensArg) -> Option<&str> {
    match argument {
        LensArg::Symbol(value) | LensArg::Str(value) => Some(value),
        LensArg::Int(_)
        | LensArg::UInt(_)
        | LensArg::Float(_)
        | LensArg::Expr(_)
        | LensArg::List(_)
        | LensArg::Tuple(_) => None,
    }
}

fn symbol_or_string<'a>(
    args: &'a [LensArg],
    position: usize,
    lens: &str,
) -> Result<&'a str, LensError> {
    args.get(position)
        .and_then(lens_arg_text)
        .ok_or_else(|| LensError::BadArg {
            lens: lens.to_owned(),
            position,
            message: "expected a symbol or string".to_owned(),
        })
}

fn numeric(argument: &LensArg) -> Option<f64> {
    match argument {
        LensArg::Int(value) => Some(f64::from(*value)),
        LensArg::UInt(value) => Some(f64::from(*value)),
        LensArg::Float(value) => Some(*value),
        LensArg::Str(_)
        | LensArg::Expr(_)
        | LensArg::Symbol(_)
        | LensArg::List(_)
        | LensArg::Tuple(_) => None,
    }
}

fn parse_params(
    args: &[LensArg],
    offset: usize,
    lens: &str,
) -> Result<Vec<(String, f64)>, LensError> {
    const POSITIONAL_NAMES: &[&str] = &["depth", "rate", "steps", "bend_range"];
    args.iter()
        .enumerate()
        .map(|(index, argument)| match argument {
            LensArg::Tuple(pair) if pair.len() == 2 => {
                let name = lens_arg_text(&pair[0]).ok_or_else(|| LensError::BadArg {
                    lens: lens.to_owned(),
                    position: offset + index,
                    message: "parameter tuple name must be a symbol or string".to_owned(),
                })?;
                let value = numeric(&pair[1])
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| LensError::BadArg {
                        lens: lens.to_owned(),
                        position: offset + index,
                        message: "parameter tuple value must be finite and numeric".to_owned(),
                    })?;
                Ok((name.to_owned(), value))
            }
            other => {
                let value = numeric(other)
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| LensError::BadArg {
                        lens: lens.to_owned(),
                        position: offset + index,
                        message: "expected a numeric value or (name, value) tuple".to_owned(),
                    })?;
                let name = POSITIONAL_NAMES
                    .get(index)
                    .ok_or_else(|| LensError::BadArg {
                        lens: lens.to_owned(),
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

    fn ctx() -> LensCtx {
        LensCtx {
            span: QUARTER,
            cycle: Meter::standard().to_cycle(),
            ppq: 480,
            channel: 0,
            voice_name: "voice".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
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
        assert!(realized.bends.events().iter().any(|bend| bend.value() != 0));
    }

    #[test]
    fn registered_lens_expands_discrete_ornament() {
        let (realized, span) = Ornament
            .apply(
                &pattern(),
                &[
                    LensArg::Symbol("trill".to_owned()),
                    LensArg::Symbol("12tet".to_owned()),
                    LensArg::Tuple(vec![
                        LensArg::Symbol("repeats".to_owned()),
                        LensArg::UInt(3),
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
            .apply(&pattern(), &[LensArg::Symbol("missing".to_owned())], &ctx())
            .unwrap_err();
        assert!(error.to_string().contains("unknown ornament family"));
    }
}
