//! Bindings from tonal evaluators into the shared executable transform registry.

use std::sync::Arc;

use neume_structure::{
    ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText, ExtensionValue,
};
use neume_transform::{
    PrimitiveAlternative, PrimitiveEvaluationContext, TransformClass, TransformDatum,
    TransformEvaluationError, TransformName, TransformPrimitive, TransformPrimitiveDeclaration,
    TransformRegistry, TransformSignature, TransformSort, TransformTerm, TransformValue,
};

use crate::{
    AlteredDegree, ChromaticInterval, DegreeAlteration, DegreeNumber, Direction, DiscoveryPolicy,
    EnharmonicPreference, PlrGenerator, SpelledPitchClass, TonalChord, TonalContext, TonalMode,
    TonalMorphism, TriadQuality, apply_tonal_transform, discover_transformations,
};

const DISCOVERY: &str = "neume.tonal.discovery.related_chords";

/// Failure while constructing or registering typed tonal transform terms.
#[derive(Debug, thiserror::Error)]
pub enum TonalRegistryError {
    /// Shared transform declaration or registration failed.
    #[error(transparent)]
    Transform(#[from] neume_transform::TransformError),
    /// Shared executable registry rejected the declaration.
    #[error(transparent)]
    Evaluation(#[from] TransformEvaluationError),
    /// Structural argument/evidence construction failed.
    #[error("invalid tonal transform payload: {0}")]
    Payload(String),
}

#[derive(Clone, Copy)]
enum PrimitiveFamily {
    Inversion,
    TritoneSubstitution,
    SecondaryDominant,
    ModalInterchange,
    ChromaticMediant,
    AxisReflection,
    Plr,
    Discovery,
}

impl PrimitiveFamily {
    const fn key(self) -> &'static str {
        match self {
            Self::Inversion => "neume.tonal.transform.inversion",
            Self::TritoneSubstitution => "neume.tonal.transform.tritone_substitution",
            Self::SecondaryDominant => "neume.tonal.transform.secondary_dominant",
            Self::ModalInterchange => "neume.tonal.transform.modal_interchange",
            Self::ChromaticMediant => "neume.tonal.transform.chromatic_mediant",
            Self::AxisReflection => "neume.tonal.transform.axis_reflection",
            Self::Plr => "neume.tonal.transform.plr",
            Self::Discovery => DISCOVERY,
        }
    }

    const fn class(self) -> TransformClass {
        match self {
            Self::Discovery => TransformClass::Relational,
            _ => TransformClass::Partial,
        }
    }

    const fn max_outputs(self) -> usize {
        match self {
            Self::Discovery => 32,
            _ => 1,
        }
    }
}

const FAMILIES: [PrimitiveFamily; 8] = [
    PrimitiveFamily::AxisReflection,
    PrimitiveFamily::ChromaticMediant,
    PrimitiveFamily::Inversion,
    PrimitiveFamily::ModalInterchange,
    PrimitiveFamily::Plr,
    PrimitiveFamily::SecondaryDominant,
    PrimitiveFamily::TritoneSubstitution,
    PrimitiveFamily::Discovery,
];

/// Register every tonal transform family into the shared typed runtime.
///
/// Deterministic operations use the `Partial` effect class because their
/// theory-specific applicability predicates are checked at evaluation time.
/// Discovery is `Relational` and returns a bounded ranked result set.
pub fn register_tonal_transform_primitives(
    registry: &mut TransformRegistry<TonalChord>,
    chord_sort: &TransformSort,
) -> Result<(), TonalRegistryError> {
    for family in FAMILIES {
        let signature =
            TransformSignature::new(chord_sort.clone(), chord_sort.clone(), family.class());
        let declaration = TransformPrimitiveDeclaration::new(
            transform_name(family.key())?,
            signature,
            family.max_outputs(),
        )?;
        registry.register(declaration, Arc::new(TonalPrimitive { family }))?;
    }
    Ok(())
}

/// Construct a shared-runtime primitive term for one deterministic morphism.
pub fn tonal_transform_term(
    chord_sort: TransformSort,
    morphism: &TonalMorphism,
) -> Result<TransformTerm, TonalRegistryError> {
    TransformTerm::primitive(
        TransformSignature::new(chord_sort.clone(), chord_sort, TransformClass::Partial),
        transform_name(morphism.key())?,
        encode_morphism(morphism)?,
        None,
    )
    .map_err(Into::into)
}

/// Construct a shared-runtime relational discovery term.
pub fn tonal_discovery_term(
    chord_sort: TransformSort,
    context: TonalContext,
    policy: DiscoveryPolicy,
) -> Result<TransformTerm, TonalRegistryError> {
    TransformTerm::primitive(
        TransformSignature::new(chord_sort.clone(), chord_sort, TransformClass::Relational),
        transform_name(DISCOVERY)?,
        payload([
            text_field("tonic", context.tonic().to_string())?,
            symbol_field("mode", mode_symbol(context.mode()))?,
            symbol_field("policy", discovery_symbol(policy))?,
        ])?,
        None,
    )
    .map_err(Into::into)
}

struct TonalPrimitive {
    family: PrimitiveFamily,
}

impl TransformPrimitive<TonalChord> for TonalPrimitive {
    fn evaluate(
        &self,
        input: &TransformDatum<TonalChord>,
        arguments: &ExtensionPayload,
        _context: PrimitiveEvaluationContext<'_>,
    ) -> Result<Vec<PrimitiveAlternative<TonalChord>>, String> {
        let TransformValue::Atom(source) = input.value() else {
            return Err("tonal primitives require an atomic chord datum".to_owned());
        };
        if matches!(self.family, PrimitiveFamily::Discovery) {
            return evaluate_discovery(source, arguments);
        }
        let morphism = decode_morphism(self.family, arguments)?;
        let step = apply_tonal_transform(source, morphism).map_err(|error| error.to_string())?;
        let evidence = step_evidence(&step).map_err(|error| error.to_string())?;
        let tie_key = step.target.realize().pitch_classes().into_iter().collect();
        Ok(vec![PrimitiveAlternative::value(
            TransformValue::Atom(step.target),
            evidence,
            tie_key,
        )])
    }
}

fn evaluate_discovery(
    source: &TonalChord,
    arguments: &ExtensionPayload,
) -> Result<Vec<PrimitiveAlternative<TonalChord>>, String> {
    exact_fields(arguments, &["mode", "policy", "tonic"])?;
    let context = TonalContext::new(
        text(arguments, "tonic")?
            .parse::<SpelledPitchClass>()
            .map_err(|error| error.to_string())?,
        parse_mode(symbol(arguments, "mode")?)?,
    );
    let policy = parse_discovery(symbol(arguments, "policy")?)?;
    discover_transformations(source, context, policy)
        .into_iter()
        .enumerate()
        .map(|(rank, candidate)| {
            let evidence = payload([
                symbol_field("operation", candidate.step.morphism.key())
                    .map_err(|error| error.to_string())?,
                text_field("explanation", candidate.step.explanation.clone())
                    .map_err(|error| error.to_string())?,
                symbol_field("discovery_policy", discovery_symbol(policy))
                    .map_err(|error| error.to_string())?,
                symbol_field("ranking_policy", "common_tones_then_root_motion")
                    .map_err(|error| error.to_string())?,
                count_field("rank", rank).map_err(|error| error.to_string())?,
                count_field("common_tones", usize::from(candidate.common_tones))
                    .map_err(|error| error.to_string())?,
                count_field("root_motion", usize::from(candidate.root_motion))
                    .map_err(|error| error.to_string())?,
                bool_field("contextual_root", candidate.contextual_root)
                    .map_err(|error| error.to_string())?,
                text_field("context_tonic", candidate.context.tonic().to_string())
                    .map_err(|error| error.to_string())?,
                symbol_field("context_mode", mode_symbol(candidate.context.mode()))
                    .map_err(|error| error.to_string())?,
            ])
            .map_err(|error| error.to_string())?;
            let rank = u64::try_from(rank).map_err(|_| "discovery rank overflow".to_owned())?;
            Ok(PrimitiveAlternative::value(
                TransformValue::Atom(candidate.step.target),
                evidence,
                rank.to_be_bytes().to_vec(),
            ))
        })
        .collect()
}

fn encode_morphism(morphism: &TonalMorphism) -> Result<ExtensionPayload, TonalRegistryError> {
    match morphism {
        TonalMorphism::Inversion { bass_degree } => degree_payload(*bass_degree),
        TonalMorphism::TritoneSubstitution { spelling } => {
            payload([symbol_field("spelling", spelling_symbol(*spelling))?])
        }
        TonalMorphism::SecondaryDominant { context, target } => payload([
            text_field("tonic", context.tonic().to_string())?,
            symbol_field("mode", mode_symbol(context.mode()))?,
            count_field("degree", usize::from(target.number().get()))?,
            integer_field("alteration", i64::from(target.alteration().semitones()))?,
        ]),
        TonalMorphism::ModalInterchange {
            tonic,
            primary_mode,
            borrowed_mode,
            degree,
            quality,
        } => payload([
            text_field("tonic", tonic.to_string())?,
            symbol_field("primary_mode", mode_symbol(*primary_mode))?,
            symbol_field("borrowed_mode", mode_symbol(*borrowed_mode))?,
            count_field("degree", usize::from(degree.get()))?,
            symbol_field("quality", quality_symbol(*quality))?,
        ]),
        TonalMorphism::ChromaticMediant {
            direction,
            interval,
            quality,
        } => payload([
            symbol_field("direction", direction_symbol(*direction))?,
            symbol_field("interval", interval_symbol(*interval))?,
            symbol_field("quality", quality_symbol(*quality))?,
        ]),
        TonalMorphism::AxisReflection { axis_sum, spelling } => payload([
            count_field("axis_sum", usize::from(*axis_sum))?,
            symbol_field("spelling", spelling_symbol(*spelling))?,
        ]),
        TonalMorphism::Plr {
            generator,
            spelling,
        } => payload([
            symbol_field("generator", plr_symbol(*generator))?,
            symbol_field("spelling", spelling_symbol(*spelling))?,
        ]),
    }
}

fn decode_morphism(
    family: PrimitiveFamily,
    arguments: &ExtensionPayload,
) -> Result<TonalMorphism, String> {
    match family {
        PrimitiveFamily::Inversion => {
            exact_fields(arguments, &["alteration", "degree"])?;
            Ok(TonalMorphism::Inversion {
                bass_degree: decode_degree(arguments)?,
            })
        }
        PrimitiveFamily::TritoneSubstitution => {
            exact_fields(arguments, &["spelling"])?;
            Ok(TonalMorphism::TritoneSubstitution {
                spelling: parse_spelling(symbol(arguments, "spelling")?)?,
            })
        }
        PrimitiveFamily::SecondaryDominant => {
            exact_fields(arguments, &["alteration", "degree", "mode", "tonic"])?;
            Ok(TonalMorphism::SecondaryDominant {
                context: TonalContext::new(
                    text(arguments, "tonic")?
                        .parse::<SpelledPitchClass>()
                        .map_err(|error| error.to_string())?,
                    parse_mode(symbol(arguments, "mode")?)?,
                ),
                target: decode_degree(arguments)?,
            })
        }
        PrimitiveFamily::ModalInterchange => {
            exact_fields(
                arguments,
                &[
                    "borrowed_mode",
                    "degree",
                    "primary_mode",
                    "quality",
                    "tonic",
                ],
            )?;
            Ok(TonalMorphism::ModalInterchange {
                tonic: text(arguments, "tonic")?
                    .parse::<SpelledPitchClass>()
                    .map_err(|error| error.to_string())?,
                primary_mode: parse_mode(symbol(arguments, "primary_mode")?)?,
                borrowed_mode: parse_mode(symbol(arguments, "borrowed_mode")?)?,
                degree: decode_degree_number(arguments)?,
                quality: parse_quality(symbol(arguments, "quality")?)?,
            })
        }
        PrimitiveFamily::ChromaticMediant => {
            exact_fields(arguments, &["direction", "interval", "quality"])?;
            Ok(TonalMorphism::ChromaticMediant {
                direction: parse_direction(symbol(arguments, "direction")?)?,
                interval: parse_interval(symbol(arguments, "interval")?)?,
                quality: parse_quality(symbol(arguments, "quality")?)?,
            })
        }
        PrimitiveFamily::AxisReflection => {
            exact_fields(arguments, &["axis_sum", "spelling"])?;
            let axis_sum = u8::try_from(count(arguments, "axis_sum")?)
                .map_err(|_| "axis_sum is outside u8".to_owned())?;
            Ok(TonalMorphism::AxisReflection {
                axis_sum,
                spelling: parse_spelling(symbol(arguments, "spelling")?)?,
            })
        }
        PrimitiveFamily::Plr => {
            exact_fields(arguments, &["generator", "spelling"])?;
            Ok(TonalMorphism::Plr {
                generator: parse_plr(symbol(arguments, "generator")?)?,
                spelling: parse_spelling(symbol(arguments, "spelling")?)?,
            })
        }
        PrimitiveFamily::Discovery => Err("discovery is not a deterministic morphism".to_owned()),
    }
}

fn step_evidence(step: &crate::TonalTransformStep) -> Result<ExtensionPayload, TonalRegistryError> {
    let mut fields = vec![
        symbol_field("operation", step.morphism.key())?,
        text_field("explanation", step.explanation.clone())?,
        text_field(
            "source",
            crate::ChordSymbol::from(step.source.clone()).emit(),
        )?,
        text_field(
            "target",
            crate::ChordSymbol::from(step.target.clone()).emit(),
        )?,
    ];
    if let Some(arrow) = step.plr_arrow {
        fields.extend([
            count_field("plr_source_root", usize::from(arrow.src.root))?,
            count_field("plr_target_root", usize::from(arrow.tgt.root))?,
        ]);
    }
    payload(fields)
}

fn degree_payload(degree: AlteredDegree) -> Result<ExtensionPayload, TonalRegistryError> {
    payload([
        count_field("degree", usize::from(degree.number().get()))?,
        integer_field("alteration", i64::from(degree.alteration().semitones()))?,
    ])
}

fn decode_degree(arguments: &ExtensionPayload) -> Result<AlteredDegree, String> {
    let number = decode_degree_number(arguments)?;
    let alteration = match integer(arguments, "alteration")? {
        -2 => DegreeAlteration::DoubleFlat,
        -1 => DegreeAlteration::Flat,
        0 => DegreeAlteration::Natural,
        1 => DegreeAlteration::Sharp,
        2 => DegreeAlteration::DoubleSharp,
        value => return Err(format!("degree alteration {value} is outside -2..=2")),
    };
    Ok(AlteredDegree::new(number, alteration))
}

fn decode_degree_number(arguments: &ExtensionPayload) -> Result<DegreeNumber, String> {
    let value =
        u8::try_from(count(arguments, "degree")?).map_err(|_| "degree is outside u8".to_owned())?;
    DegreeNumber::new(value).map_err(|error| error.to_string())
}

fn exact_fields(arguments: &ExtensionPayload, expected: &[&str]) -> Result<(), String> {
    let actual = arguments
        .iter()
        .map(|(key, _)| key.as_str())
        .collect::<Vec<_>>();
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "expected fields {}, found {}",
            expected.join(", "),
            actual.join(", ")
        ))
    }
}

fn field<'a>(arguments: &'a ExtensionPayload, name: &str) -> Result<&'a ExtensionValue, String> {
    arguments
        .get(&extension_key(name).map_err(|error| error.to_string())?)
        .ok_or_else(|| format!("missing argument `{name}`"))
}

fn symbol<'a>(arguments: &'a ExtensionPayload, name: &str) -> Result<&'a str, String> {
    match field(arguments, name)? {
        ExtensionValue::Symbol(value) => Ok(value.as_str()),
        _ => Err(format!("argument `{name}` must be a symbol")),
    }
}

fn text<'a>(arguments: &'a ExtensionPayload, name: &str) -> Result<&'a str, String> {
    match field(arguments, name)? {
        ExtensionValue::Text(value) => Ok(value.as_str()),
        _ => Err(format!("argument `{name}` must be text")),
    }
}

fn count(arguments: &ExtensionPayload, name: &str) -> Result<u64, String> {
    match field(arguments, name)? {
        ExtensionValue::Count(value) => Ok(*value),
        _ => Err(format!("argument `{name}` must be a count")),
    }
}

fn integer(arguments: &ExtensionPayload, name: &str) -> Result<i64, String> {
    match field(arguments, name)? {
        ExtensionValue::Integer(value) => Ok(*value),
        _ => Err(format!("argument `{name}` must be an integer")),
    }
}

fn payload(
    fields: impl IntoIterator<Item = ExtensionField>,
) -> Result<ExtensionPayload, TonalRegistryError> {
    ExtensionPayload::from_fields(fields)
        .map_err(|error| TonalRegistryError::Payload(error.to_string()))
}

fn text_field(name: &str, value: impl Into<String>) -> Result<ExtensionField, TonalRegistryError> {
    Ok(ExtensionField::new(
        extension_key(name)?,
        ExtensionValue::Text(
            ExtensionText::new(value)
                .map_err(|error| TonalRegistryError::Payload(error.to_string()))?,
        ),
    ))
}

fn symbol_field(name: &str, value: &str) -> Result<ExtensionField, TonalRegistryError> {
    Ok(ExtensionField::new(
        extension_key(name)?,
        ExtensionValue::Symbol(extension_key(value)?),
    ))
}

fn count_field(name: &str, value: usize) -> Result<ExtensionField, TonalRegistryError> {
    let value = u64::try_from(value)
        .map_err(|_| TonalRegistryError::Payload("count is outside u64".to_owned()))?;
    Ok(ExtensionField::new(
        extension_key(name)?,
        ExtensionValue::Count(value),
    ))
}

fn integer_field(name: &str, value: i64) -> Result<ExtensionField, TonalRegistryError> {
    Ok(ExtensionField::new(
        extension_key(name)?,
        ExtensionValue::Integer(value),
    ))
}

fn bool_field(name: &str, value: bool) -> Result<ExtensionField, TonalRegistryError> {
    Ok(ExtensionField::new(
        extension_key(name)?,
        ExtensionValue::Boolean(value),
    ))
}

fn extension_key(value: &str) -> Result<ExtensionKey, TonalRegistryError> {
    ExtensionKey::new(value).map_err(|error| TonalRegistryError::Payload(error.to_string()))
}

fn transform_name(value: &str) -> Result<TransformName, TonalRegistryError> {
    TransformName::new(value).map_err(Into::into)
}

const fn spelling_symbol(value: EnharmonicPreference) -> &'static str {
    match value {
        EnharmonicPreference::Sharps => "sharps",
        EnharmonicPreference::Flats => "flats",
    }
}

fn parse_spelling(value: &str) -> Result<EnharmonicPreference, String> {
    match value {
        "sharps" => Ok(EnharmonicPreference::Sharps),
        "flats" => Ok(EnharmonicPreference::Flats),
        _ => Err(format!("unknown spelling preference `{value}`")),
    }
}

const fn mode_symbol(value: TonalMode) -> &'static str {
    match value {
        TonalMode::Major => "major",
        TonalMode::NaturalMinor => "natural_minor",
        TonalMode::HarmonicMinor => "harmonic_minor",
        TonalMode::MelodicMinor => "melodic_minor",
        TonalMode::Dorian => "dorian",
        TonalMode::Mixolydian => "mixolydian",
    }
}

fn parse_mode(value: &str) -> Result<TonalMode, String> {
    match value {
        "major" => Ok(TonalMode::Major),
        "natural_minor" => Ok(TonalMode::NaturalMinor),
        "harmonic_minor" => Ok(TonalMode::HarmonicMinor),
        "melodic_minor" => Ok(TonalMode::MelodicMinor),
        "dorian" => Ok(TonalMode::Dorian),
        "mixolydian" => Ok(TonalMode::Mixolydian),
        _ => Err(format!("unknown mode `{value}`")),
    }
}

const fn quality_symbol(value: TriadQuality) -> &'static str {
    match value {
        TriadQuality::Major => "major",
        TriadQuality::Minor => "minor",
        TriadQuality::Diminished => "diminished",
        TriadQuality::Augmented => "augmented",
        TriadQuality::Power => "power",
    }
}

fn parse_quality(value: &str) -> Result<TriadQuality, String> {
    match value {
        "major" => Ok(TriadQuality::Major),
        "minor" => Ok(TriadQuality::Minor),
        "diminished" => Ok(TriadQuality::Diminished),
        "augmented" => Ok(TriadQuality::Augmented),
        "power" => Ok(TriadQuality::Power),
        _ => Err(format!("unknown quality `{value}`")),
    }
}

const fn direction_symbol(value: Direction) -> &'static str {
    match value {
        Direction::Up => "up",
        Direction::Down => "down",
    }
}

fn parse_direction(value: &str) -> Result<Direction, String> {
    match value {
        "up" => Ok(Direction::Up),
        "down" => Ok(Direction::Down),
        _ => Err(format!("unknown direction `{value}`")),
    }
}

const fn interval_symbol(value: ChromaticInterval) -> &'static str {
    match value {
        ChromaticInterval::MinorThird => "minor_third",
        ChromaticInterval::MajorThird => "major_third",
    }
}

fn parse_interval(value: &str) -> Result<ChromaticInterval, String> {
    match value {
        "minor_third" => Ok(ChromaticInterval::MinorThird),
        "major_third" => Ok(ChromaticInterval::MajorThird),
        _ => Err(format!("unknown chromatic interval `{value}`")),
    }
}

const fn plr_symbol(value: PlrGenerator) -> &'static str {
    match value {
        PlrGenerator::Parallel => "parallel",
        PlrGenerator::LeadingTone => "leading_tone",
        PlrGenerator::Relative => "relative",
    }
}

fn parse_plr(value: &str) -> Result<PlrGenerator, String> {
    match value {
        "parallel" => Ok(PlrGenerator::Parallel),
        "leading_tone" => Ok(PlrGenerator::LeadingTone),
        "relative" => Ok(PlrGenerator::Relative),
        _ => Err(format!("unknown PLR generator `{value}`")),
    }
}

const fn discovery_symbol(value: DiscoveryPolicy) -> &'static str {
    match value {
        DiscoveryPolicy::Compatible => "compatible",
        DiscoveryPolicy::Adventurous => "adventurous",
    }
}

fn parse_discovery(value: &str) -> Result<DiscoveryPolicy, String> {
    match value {
        "compatible" => Ok(DiscoveryPolicy::Compatible),
        "adventurous" => Ok(DiscoveryPolicy::Adventurous),
        _ => Err(format!("unknown discovery policy `{value}`")),
    }
}
