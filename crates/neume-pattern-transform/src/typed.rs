//! Typed-registry adapters for generic pattern operations.
//!
//! These adapters call the established [`PatternTransform`] implementations;
//! they do not reimplement transpose, repeat, temporal shift, or event
//! mapping. The older registry remains the open implementation store while
//! [`neume_transform::TransformRegistry`] becomes the typed dispatch and
//! derivation boundary.

use std::sync::Arc;

use neume_core::{MidiEvent, Pattern};
use neume_structure::{
    ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText, ExtensionValue,
};
use neume_transform::{
    GenericTransformFamily, PrimitiveAlternative, PrimitiveEvaluationContext, TransformClass,
    TransformDatum, TransformEvaluationError, TransformRegistry, TransformSignature, TransformSort,
    TransformValue, generic_primitive_declaration,
};
use serde::{Deserialize, Serialize};

use crate::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformRegistry,
    default_registry,
};

/// Pattern plus its declared span, kept together across typed transformation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatternTransformValue {
    /// Concrete immutable MIDI event pattern.
    pub pattern: Pattern<MidiEvent>,
    /// Declared span used by repeat and temporal operations.
    pub span: neume_core::Ticks,
}

impl PatternTransformValue {
    /// Construct a typed pattern value.
    #[must_use]
    pub const fn new(pattern: Pattern<MidiEvent>, span: neume_core::Ticks) -> Self {
        Self { pattern, span }
    }
}

/// Adapt the established pattern registry into the generic typed families
/// supported by `Pattern<MidiEvent>`.
///
/// Registered families:
///
/// - `Transpose` delegates to `transpose`;
/// - `Repeat` delegates to `repeat`;
/// - `TemporalShift` delegates to `delay`; and
/// - `Map` delegates to `channel` after requiring `mapper = :midi-channel`.
///
/// Arguments use an `args` sequence in the primitive payload. Map additionally
/// requires a `mapper` symbol so a pointwise operation is never inferred from
/// the event carrier.
pub fn typed_generic_pattern_registry(
    sort: TransformSort,
    context: PatternTransformContext,
) -> Result<TransformRegistry<PatternTransformValue>, TransformEvaluationError> {
    typed_generic_pattern_registry_from(&sort, &context, &Arc::new(default_registry()))
}

fn typed_generic_pattern_registry_from(
    sort: &TransformSort,
    context: &PatternTransformContext,
    implementations: &Arc<PatternTransformRegistry>,
) -> Result<TransformRegistry<PatternTransformValue>, TransformEvaluationError> {
    let mut registry = TransformRegistry::new();
    for (family, implementation_name, mapper) in [
        (GenericTransformFamily::Transpose, "transpose", None),
        (GenericTransformFamily::Repeat, "repeat", None),
        (GenericTransformFamily::TemporalShift, "delay", None),
        (GenericTransformFamily::Map, "channel", Some("midi-channel")),
    ] {
        let implementation = implementations
            .get(implementation_name)
            .expect("default registry contains every typed generic adapter")
            .clone();
        let declaration = generic_primitive_declaration(
            family,
            TransformSignature::new(
                sort.clone(),
                sort.clone(),
                TransformClass::TotalDeterministicPure,
            ),
            1,
        )?;
        registry.register(
            declaration,
            Arc::new(PatternPrimitiveAdapter {
                implementation,
                context: context.clone(),
                mapper,
            }),
        )?;
    }
    Ok(registry)
}

struct PatternPrimitiveAdapter {
    implementation: Arc<dyn PatternTransform>,
    context: PatternTransformContext,
    mapper: Option<&'static str>,
}

impl neume_transform::TransformPrimitive<PatternTransformValue> for PatternPrimitiveAdapter {
    fn evaluate(
        &self,
        input: &TransformDatum<PatternTransformValue>,
        arguments: &ExtensionPayload,
        _context: PrimitiveEvaluationContext<'_>,
    ) -> Result<Vec<PrimitiveAlternative<PatternTransformValue>>, String> {
        let TransformValue::Atom(value) = input.value() else {
            return Err("pattern generic operation requires an atomic pattern value".to_owned());
        };
        if let Some(expected) = self.mapper {
            let mapper = arguments
                .get(&key("mapper"))
                .and_then(|value| match value {
                    ExtensionValue::Symbol(value) => Some(value.as_str()),
                    _ => None,
                })
                .ok_or_else(|| {
                    format!(
                        "generic map requires `mapper = :{expected}` before its typed arguments"
                    )
                })?;
            if mapper != expected {
                return Err(format!(
                    "generic map `{mapper}` is not supported by the `{expected}` adapter"
                ));
            }
        }
        let args = decode_args(arguments)?;
        let mut context = self.context.clone();
        context.span = value.span;
        let (pattern, span) = self
            .implementation
            .apply(&value.pattern, &args, &context)
            .map_err(|error| error.to_string())?;
        Ok(vec![PrimitiveAlternative::value(
            TransformValue::Atom(PatternTransformValue::new(pattern, span)),
            adapter_evidence(self.implementation.name()),
            Vec::new(),
        )])
    }
}

fn decode_args(payload: &ExtensionPayload) -> Result<Vec<PatternTransformArg>, String> {
    match payload.get(&key("args")) {
        None => Ok(Vec::new()),
        Some(ExtensionValue::Sequence(values)) => values.iter().map(decode_argument).collect(),
        Some(other) => Err(format!(
            "typed pattern transform `args` must be a sequence, got {other:?}"
        )),
    }
}

fn decode_argument(value: &ExtensionValue) -> Result<PatternTransformArg, String> {
    match value {
        ExtensionValue::Boolean(value) => Ok(PatternTransformArg::Symbol(value.to_string())),
        ExtensionValue::Integer(value) => i32::try_from(*value)
            .map(PatternTransformArg::Int)
            .map_err(|_| format!("signed transform argument {value} does not fit i32")),
        ExtensionValue::Count(value) => u32::try_from(*value)
            .map(PatternTransformArg::UInt)
            .map_err(|_| format!("count transform argument {value} does not fit u32")),
        ExtensionValue::Ratio(value) => Ok(PatternTransformArg::Float(
            value.numerator() as f64 / value.denominator() as f64,
        )),
        ExtensionValue::Text(value) => Ok(PatternTransformArg::Str(value.as_str().to_owned())),
        ExtensionValue::Symbol(value) => Ok(PatternTransformArg::Symbol(value.as_str().to_owned())),
        ExtensionValue::Sequence(values) => values
            .iter()
            .map(decode_argument)
            .collect::<Result<Vec<_>, _>>()
            .map(PatternTransformArg::List),
        ExtensionValue::Record(_) => {
            Err("nested record is not a positional pattern-transform argument".to_owned())
        }
    }
}

fn adapter_evidence(implementation: &str) -> ExtensionPayload {
    ExtensionPayload::from_fields([
        ExtensionField::new(
            key("adapter"),
            ExtensionValue::Symbol(key("neume.pattern-transform")),
        ),
        ExtensionField::new(
            key("implementation"),
            ExtensionValue::Text(
                ExtensionText::new(implementation.to_owned())
                    .expect("built-in implementation names are valid text"),
            ),
        ),
    ])
    .expect("built-in adapter evidence keys are unique")
}

fn key(value: &str) -> ExtensionKey {
    ExtensionKey::new(value).expect("built-in typed pattern key is valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::Ticks;
    use neume_core::ticks::{BAR, Meter, PPQ};
    use neume_stoch::SeedPath;
    use neume_structure::{ModelContextRequirements, ModelRef, PackageRef, TheoryRef};
    use neume_transform::{TransformName, TransformTerm};

    fn sort() -> TransformSort {
        let theory = TheoryRef::new("test.pattern.theory", "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "test.pattern.model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        TransformSort::atom(neume_transform::TransformSortRef::new(
            PackageRef::new("test.pattern.package", "1").unwrap(),
            &model,
            neume_transform::TransformSortName::new("midi-pattern").unwrap(),
        ))
    }

    fn context() -> PatternTransformContext {
        PatternTransformContext {
            span: BAR,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ as u32,
            channel: 0,
            voice_name: "typed-test".to_owned(),
            seed_path: SeedPath::root(9),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
        }
    }

    fn args(values: Vec<ExtensionValue>) -> ExtensionPayload {
        ExtensionPayload::from_fields([ExtensionField::new(
            key("args"),
            ExtensionValue::Sequence(values),
        )])
        .unwrap()
    }

    fn term(family: GenericTransformFamily, arguments: ExtensionPayload) -> TransformTerm {
        TransformTerm::primitive(
            TransformSignature::new(sort(), sort(), TransformClass::TotalDeterministicPure),
            TransformName::new(family.key()).unwrap(),
            arguments,
            None,
        )
        .unwrap()
    }

    fn input() -> TransformDatum<PatternTransformValue> {
        let event = MidiEvent::new(0, 120, 60, 100, 0).unwrap();
        TransformDatum::atom(
            sort(),
            PatternTransformValue::new(Pattern::from_events([event], "typed"), BAR),
        )
    }

    fn output(
        evaluation: &neume_transform::TransformEvaluation<PatternTransformValue>,
    ) -> &PatternTransformValue {
        let TransformValue::Atom(value) = evaluation.outputs()[0].datum().value() else {
            panic!("typed pattern adapter returns an atom");
        };
        value
    }

    #[test]
    fn existing_transpose_repeat_and_delay_implement_generic_families() {
        let registry = typed_generic_pattern_registry(sort(), context()).unwrap();

        let transpose = registry
            .evaluate(
                &term(
                    GenericTransformFamily::Transpose,
                    args(vec![ExtensionValue::Integer(7)]),
                ),
                input(),
                &neume_transform::TransformExecutionEnvironment::offline(1, 8).unwrap(),
            )
            .unwrap();
        assert_eq!(output(&transpose).pattern.events()[0].pitch(), 67);

        let repeat = registry
            .evaluate(
                &term(
                    GenericTransformFamily::Repeat,
                    args(vec![ExtensionValue::Count(2)]),
                ),
                input(),
                &neume_transform::TransformExecutionEnvironment::offline(1, 8).unwrap(),
            )
            .unwrap();
        assert_eq!(output(&repeat).pattern.len(), 2);
        assert_eq!(output(&repeat).span, BAR * Ticks::from(2));

        let shift = registry
            .evaluate(
                &term(
                    GenericTransformFamily::TemporalShift,
                    args(vec![
                        ExtensionValue::Integer(1),
                        ExtensionValue::Symbol(key("beats")),
                    ]),
                ),
                input(),
                &neume_transform::TransformExecutionEnvironment::offline(1, 8).unwrap(),
            )
            .unwrap();
        assert_eq!(
            output(&shift).pattern.events()[0].start_tick(),
            Ticks::from(PPQ)
        );
    }

    #[test]
    fn generic_map_requires_an_explicit_pointwise_mapper() {
        let registry = typed_generic_pattern_registry(sort(), context()).unwrap();
        let mut valid = args(vec![ExtensionValue::Count(5)]);
        valid
            .insert(key("mapper"), ExtensionValue::Symbol(key("midi-channel")))
            .unwrap();
        let mapped = registry
            .evaluate(
                &term(GenericTransformFamily::Map, valid),
                input(),
                &neume_transform::TransformExecutionEnvironment::offline(1, 8).unwrap(),
            )
            .unwrap();
        assert_eq!(output(&mapped).pattern.events()[0].channel(), 5);

        let error = registry
            .evaluate(
                &term(
                    GenericTransformFamily::Map,
                    args(vec![ExtensionValue::Count(5)]),
                ),
                input(),
                &neume_transform::TransformExecutionEnvironment::offline(1, 8).unwrap(),
            )
            .unwrap_err();
        assert!(error.to_string().contains("mapper = :midi-channel"));
    }
}
