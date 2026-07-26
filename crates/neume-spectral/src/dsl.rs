//! Compile-time package values and executable DSL components.

use std::collections::BTreeMap;

use neume_package::{
    ComponentError, ComponentImplementation, ComponentRequest, PackageDefinition, PackageValue,
    StableKey,
};
use neume_structure::TuningRatio;

use crate::{
    PartialSpectrum, RatioSonority, RetuningPoint, RetuningTrajectory, SpectralModelError,
    SpectralPackageError, SpectralPartial, SpectralRealizationPlan,
};

const RATIO_TAG: &str = "neume.spectral.value.exact_ratio";
const SONORITY_TAG: &str = "neume.spectral.value.ratio_sonority";
const PARTIAL_TAG: &str = "neume.spectral.value.partial";
const SPECTRUM_TAG: &str = "neume.spectral.value.partial_spectrum";
const POINT_TAG: &str = "neume.spectral.value.retuning_point";
const TRAJECTORY_TAG: &str = "neume.spectral.value.retuning_trajectory";
const PLAN_TAG: &str = "neume.spectral.value.realization_plan";

pub(crate) const CONSTRUCT_RATIO: &str = "neume.spectral.constructor.ratio";
pub(crate) const CONSTRUCT_SONORITY: &str = "neume.spectral.constructor.ratio_sonority";
pub(crate) const CONSTRUCT_PARTIAL: &str = "neume.spectral.constructor.partial";
pub(crate) const CONSTRUCT_SPECTRUM: &str = "neume.spectral.constructor.partial_spectrum";
pub(crate) const CONSTRUCT_POINT: &str = "neume.spectral.constructor.retuning_point";
pub(crate) const CONSTRUCT_TRAJECTORY: &str = "neume.spectral.constructor.retuning_trajectory";
pub(crate) const CONSTRUCT_PLAN: &str = "neume.spectral.constructor.realization_plan";
pub(crate) const ANALYZE_FREQUENCIES: &str = "neume.spectral.analysis.partial_frequencies";
pub(crate) const TRANSFORM_RETUNE: &str = "neume.spectral.transform.with_retuning";
pub(crate) const REALIZE_EXACT: &str = "neume.spectral.realizer.exact_ratio";
pub(crate) const REALIZE_MIDI: &str = "neume.spectral.realizer.midi_approximation";

#[derive(Clone, Copy)]
pub(crate) enum SpectralComponent {
    Ratio,
    Sonority,
    Partial,
    Spectrum,
    Point,
    Trajectory,
    Plan,
    Frequencies,
    Retune,
    ExactRealizer,
    MidiRealizer,
}

impl SpectralComponent {
    pub(crate) const fn all() -> [Self; 11] {
        [
            Self::Ratio,
            Self::Sonority,
            Self::Partial,
            Self::Spectrum,
            Self::Point,
            Self::Trajectory,
            Self::Plan,
            Self::Frequencies,
            Self::Retune,
            Self::ExactRealizer,
            Self::MidiRealizer,
        ]
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Ratio => CONSTRUCT_RATIO,
            Self::Sonority => CONSTRUCT_SONORITY,
            Self::Partial => CONSTRUCT_PARTIAL,
            Self::Spectrum => CONSTRUCT_SPECTRUM,
            Self::Point => CONSTRUCT_POINT,
            Self::Trajectory => CONSTRUCT_TRAJECTORY,
            Self::Plan => CONSTRUCT_PLAN,
            Self::Frequencies => ANALYZE_FREQUENCIES,
            Self::Retune => TRANSFORM_RETUNE,
            Self::ExactRealizer => REALIZE_EXACT,
            Self::MidiRealizer => REALIZE_MIDI,
        }
    }
}

impl ComponentImplementation for SpectralComponent {
    fn key(&self) -> StableKey {
        key(self.name())
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        validate_parameters(*self, request)?;
        match self {
            Self::Ratio => {
                let numerator = positive_u64(&request.input, "ratio numerator")?;
                let denominator = positive_u64(parameter(request, "over")?, "ratio denominator")?;
                TuningRatio::new(numerator, denominator)
                    .map(encode_ratio)
                    .map_err(component_error)
            }
            Self::Sonority => ratio_list(&request.input)
                .and_then(|ratios| RatioSonority::new(ratios).map_err(component_error))
                .map(|sonority| encode_sonority(&sonority)),
            Self::Partial => {
                let frequency = decode_ratio(&request.input)?;
                let index = positive_u32(parameter(request, "index")?, "partial index")?;
                let amplitude = decode_ratio(parameter(request, "amplitude")?)?;
                SpectralPartial::new(index, frequency, amplitude)
                    .map(encode_partial)
                    .map_err(component_error)
            }
            Self::Spectrum => partial_list(&request.input)
                .and_then(|partials| PartialSpectrum::new(partials).map_err(component_error))
                .map(|spectrum| encode_spectrum(&spectrum)),
            Self::Point => {
                let tick = integer(parameter(request, "tick")?, "retuning tick")?;
                RetuningPoint::new(tick, ratio_list(&request.input)?)
                    .map(|point| encode_point(&point))
                    .map_err(component_error)
            }
            Self::Trajectory => point_list(&request.input)
                .and_then(|points| RetuningTrajectory::new(points).map_err(component_error))
                .map(|trajectory| encode_trajectory(&trajectory)),
            Self::Plan => {
                let reference =
                    bounded_u8(parameter(request, "reference_midi")?, "reference_midi")?;
                decode_plan_source(&request.input, reference).map(|plan| encode_plan(&plan))
            }
            Self::Frequencies => decode_spectrum(&request.input)
                .and_then(|spectrum| spectrum.ratio_sonority().map_err(component_error))
                .map(|sonority| encode_sonority(&sonority)),
            Self::Retune => {
                let plan = decode_plan(&request.input)?;
                let trajectory = decode_trajectory(parameter(request, "trajectory")?)?;
                plan.with_retuning(trajectory)
                    .map(|plan| encode_plan(&plan))
                    .map_err(component_error)
            }
            Self::ExactRealizer | Self::MidiRealizer => {
                decode_plan(&request.input).map(|plan| encode_plan(&plan))
            }
        }
    }
}

pub(crate) fn with_components(mut definition: PackageDefinition) -> PackageDefinition {
    for component in SpectralComponent::all() {
        definition = definition.with_component(component);
    }
    definition
}

/// Encode an exact structural spectral realization plan.
#[must_use]
pub fn encode_spectral_realization_plan(plan: &SpectralRealizationPlan) -> PackageValue {
    encode_plan(plan)
}

/// Decode and fully revalidate an exact structural spectral realization plan.
pub fn decode_spectral_realization_plan(
    value: &PackageValue,
) -> Result<SpectralRealizationPlan, SpectralPackageError> {
    decode_plan(value).map_err(|error| SpectralPackageError::Wire(error.detail))
}

fn decode_plan_source(
    value: &PackageValue,
    reference: u8,
) -> Result<SpectralRealizationPlan, ComponentError> {
    match variant_tag(value) {
        Some(SPECTRUM_TAG) => {
            SpectralRealizationPlan::from_spectrum(&decode_spectrum(value)?, reference)
                .map_err(component_error)
        }
        Some(SONORITY_TAG) => {
            let sonority = decode_sonority(value)?;
            Ok(SpectralRealizationPlan::new(sonority, reference))
        }
        _ => Err(component_error(
            "realization_plan expects a partial spectrum or exact ratio sonority",
        )),
    }
}

fn encode_plan(plan: &SpectralRealizationPlan) -> PackageValue {
    variant(
        PLAN_TAG,
        record([
            ("sonority", encode_sonority(plan.sonority())),
            (
                "amplitudes",
                PackageValue::List(
                    plan.amplitudes()
                        .iter()
                        .copied()
                        .map(encode_ratio)
                        .collect(),
                ),
            ),
            (
                "reference_midi",
                PackageValue::Integer(i64::from(plan.reference_midi())),
            ),
            (
                "criterion",
                PackageValue::Text(
                    match plan.approximation_criterion() {
                        crate::ApproximationCriterion::NearestTwelveEdoSemitone => {
                            "nearest_twelve_edo_semitone"
                        }
                    }
                    .to_owned(),
                ),
            ),
            (
                "retuning",
                plan.retuning()
                    .map_or(PackageValue::Unit, encode_trajectory),
            ),
        ]),
    )
}

fn decode_plan(value: &PackageValue) -> Result<SpectralRealizationPlan, ComponentError> {
    let fields = tagged_record(value, PLAN_TAG)?;
    let sonority = decode_sonority(field(fields, "sonority")?)?;
    let amplitudes = ratio_list(field(fields, "amplitudes")?)?;
    let reference = bounded_u8(field(fields, "reference_midi")?, "reference_midi")?;
    let criterion = text(field(fields, "criterion")?, "criterion")?;
    if criterion != "nearest_twelve_edo_semitone" {
        return Err(component_error(format!(
            "unsupported approximation criterion `{criterion}`"
        )));
    }
    let mut plan = SpectralRealizationPlan::from_exact_parts(sonority, amplitudes, reference)
        .map_err(component_error)?;
    if !matches!(field(fields, "retuning")?, PackageValue::Unit) {
        plan = plan
            .with_retuning(decode_trajectory(field(fields, "retuning")?)?)
            .map_err(component_error)?;
    }
    Ok(plan)
}

fn encode_ratio(ratio: TuningRatio) -> PackageValue {
    variant(
        RATIO_TAG,
        record([
            (
                "numerator",
                PackageValue::Integer(i64::try_from(ratio.numerator()).unwrap_or(i64::MAX)),
            ),
            (
                "denominator",
                PackageValue::Integer(i64::try_from(ratio.denominator()).unwrap_or(i64::MAX)),
            ),
        ]),
    )
}

fn decode_ratio(value: &PackageValue) -> Result<TuningRatio, ComponentError> {
    let fields = tagged_record(value, RATIO_TAG)?;
    TuningRatio::new(
        positive_u64(field(fields, "numerator")?, "ratio numerator")?,
        positive_u64(field(fields, "denominator")?, "ratio denominator")?,
    )
    .map_err(component_error)
}

fn encode_sonority(sonority: &RatioSonority) -> PackageValue {
    variant(
        SONORITY_TAG,
        PackageValue::List(
            sonority
                .ratios()
                .iter()
                .copied()
                .map(encode_ratio)
                .collect(),
        ),
    )
}

fn decode_sonority(value: &PackageValue) -> Result<RatioSonority, ComponentError> {
    RatioSonority::new(ratio_list(tagged_value(value, SONORITY_TAG)?)?).map_err(component_error)
}

fn encode_partial(partial: SpectralPartial) -> PackageValue {
    variant(
        PARTIAL_TAG,
        record([
            ("index", PackageValue::Integer(i64::from(partial.index()))),
            ("frequency", encode_ratio(partial.frequency_ratio())),
            ("amplitude", encode_ratio(partial.amplitude_ratio())),
        ]),
    )
}

fn decode_partial(value: &PackageValue) -> Result<SpectralPartial, ComponentError> {
    let fields = tagged_record(value, PARTIAL_TAG)?;
    SpectralPartial::new(
        positive_u32(field(fields, "index")?, "partial index")?,
        decode_ratio(field(fields, "frequency")?)?,
        decode_ratio(field(fields, "amplitude")?)?,
    )
    .map_err(component_error)
}

fn encode_spectrum(spectrum: &PartialSpectrum) -> PackageValue {
    variant(
        SPECTRUM_TAG,
        PackageValue::List(
            spectrum
                .partials()
                .iter()
                .copied()
                .map(encode_partial)
                .collect(),
        ),
    )
}

fn decode_spectrum(value: &PackageValue) -> Result<PartialSpectrum, ComponentError> {
    PartialSpectrum::new(partial_list(tagged_value(value, SPECTRUM_TAG)?)?).map_err(component_error)
}

fn encode_point(point: &RetuningPoint) -> PackageValue {
    variant(
        POINT_TAG,
        record([
            ("tick", PackageValue::Integer(point.tick)),
            (
                "ratios",
                PackageValue::List(point.ratios().iter().copied().map(encode_ratio).collect()),
            ),
        ]),
    )
}

fn decode_point(value: &PackageValue) -> Result<RetuningPoint, ComponentError> {
    let fields = tagged_record(value, POINT_TAG)?;
    RetuningPoint::new(
        integer(field(fields, "tick")?, "retuning tick")?,
        ratio_list(field(fields, "ratios")?)?,
    )
    .map_err(component_error)
}

fn encode_trajectory(trajectory: &RetuningTrajectory) -> PackageValue {
    variant(
        TRAJECTORY_TAG,
        PackageValue::List(trajectory.points().iter().map(encode_point).collect()),
    )
}

fn decode_trajectory(value: &PackageValue) -> Result<RetuningTrajectory, ComponentError> {
    RetuningTrajectory::new(point_list(tagged_value(value, TRAJECTORY_TAG)?)?)
        .map_err(component_error)
}

fn ratio_list(value: &PackageValue) -> Result<Vec<TuningRatio>, ComponentError> {
    list(value, "exact ratio list")?
        .iter()
        .map(decode_ratio)
        .collect()
}

fn partial_list(value: &PackageValue) -> Result<Vec<SpectralPartial>, ComponentError> {
    list(value, "partial list")?
        .iter()
        .map(decode_partial)
        .collect()
}

fn point_list(value: &PackageValue) -> Result<Vec<RetuningPoint>, ComponentError> {
    list(value, "retuning point list")?
        .iter()
        .map(decode_point)
        .collect()
}

fn list<'a>(value: &'a PackageValue, name: &str) -> Result<&'a [PackageValue], ComponentError> {
    match value {
        PackageValue::List(values) => Ok(values),
        _ => Err(component_error(format!("{name} must be a list"))),
    }
}

fn tagged_value<'a>(
    value: &'a PackageValue,
    expected: &str,
) -> Result<&'a PackageValue, ComponentError> {
    let PackageValue::Variant { tag, value } = value else {
        return Err(component_error(format!(
            "expected tagged `{expected}` value"
        )));
    };
    if tag.as_str() != expected {
        return Err(component_error(format!(
            "expected tag `{expected}`, found `{tag}`"
        )));
    }
    Ok(value)
}

fn tagged_record<'a>(
    value: &'a PackageValue,
    expected: &str,
) -> Result<&'a BTreeMap<StableKey, PackageValue>, ComponentError> {
    match tagged_value(value, expected)? {
        PackageValue::Record(fields) => Ok(fields),
        _ => Err(component_error(format!(
            "tagged `{expected}` value must contain a record"
        ))),
    }
}

fn variant_tag(value: &PackageValue) -> Option<&str> {
    match value {
        PackageValue::Variant { tag, .. } => Some(tag.as_str()),
        _ => None,
    }
}

fn field<'a>(
    fields: &'a BTreeMap<StableKey, PackageValue>,
    name: &str,
) -> Result<&'a PackageValue, ComponentError> {
    fields
        .get(&key(name))
        .ok_or_else(|| component_error(format!("missing field `{name}`")))
}

fn parameter<'a>(
    request: &'a ComponentRequest,
    name: &str,
) -> Result<&'a PackageValue, ComponentError> {
    request
        .parameters
        .get(&key(name))
        .ok_or_else(|| component_error(format!("missing parameter `{name}`")))
}

fn integer(value: &PackageValue, name: &str) -> Result<i64, ComponentError> {
    match value {
        PackageValue::Integer(value) => Ok(*value),
        _ => Err(component_error(format!("{name} must be an integer"))),
    }
}

fn positive_u64(value: &PackageValue, name: &str) -> Result<u64, ComponentError> {
    let value = integer(value, name)?;
    u64::try_from(value)
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| component_error(format!("{name} must be positive")))
}

fn positive_u32(value: &PackageValue, name: &str) -> Result<u32, ComponentError> {
    u32::try_from(positive_u64(value, name)?)
        .map_err(|_| component_error(format!("{name} is outside u32")))
}

fn bounded_u8(value: &PackageValue, name: &str) -> Result<u8, ComponentError> {
    u8::try_from(integer(value, name)?)
        .map_err(|_| component_error(format!("{name} is outside 0..127")))
        .and_then(|value| {
            (value <= 127)
                .then_some(value)
                .ok_or_else(|| component_error(format!("{name} is outside 0..127")))
        })
}

fn text<'a>(value: &'a PackageValue, name: &str) -> Result<&'a str, ComponentError> {
    match value {
        PackageValue::Text(value) => Ok(value),
        _ => Err(component_error(format!("{name} must be text"))),
    }
}

fn validate_parameters(
    component: SpectralComponent,
    request: &ComponentRequest,
) -> Result<(), ComponentError> {
    let expected: &[&str] = match component {
        SpectralComponent::Ratio => &["over"],
        SpectralComponent::Partial => &["amplitude", "index"],
        SpectralComponent::Point => &["tick"],
        SpectralComponent::Plan => &["reference_midi"],
        SpectralComponent::Retune => &["trajectory"],
        SpectralComponent::Sonority
        | SpectralComponent::Spectrum
        | SpectralComponent::Trajectory
        | SpectralComponent::Frequencies
        | SpectralComponent::ExactRealizer
        | SpectralComponent::MidiRealizer => &[],
    };
    let actual = request
        .parameters
        .keys()
        .map(StableKey::as_str)
        .collect::<Vec<_>>();
    if actual == expected {
        Ok(())
    } else {
        Err(component_error(format!(
            "{} expects parameters [{}], found [{}]",
            component.name(),
            expected.join(", "),
            actual.join(", ")
        )))
    }
}

fn record<const N: usize>(fields: [(&str, PackageValue); N]) -> PackageValue {
    PackageValue::Record(
        fields
            .into_iter()
            .map(|(name, value)| (key(name), value))
            .collect(),
    )
}

fn variant(tag: &str, value: PackageValue) -> PackageValue {
    PackageValue::Variant {
        tag: key(tag),
        value: Box::new(value),
    }
}

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("built-in spectral key is valid")
}

fn component_error(error: impl ToString) -> ComponentError {
    let detail = error.to_string();
    drop(error);
    ComponentError::new(key("neume.spectral.diagnostic.invalid_request"), detail)
}

impl From<ComponentError> for SpectralPackageError {
    fn from(error: ComponentError) -> Self {
        Self::Wire(error.detail)
    }
}

impl From<SpectralModelError> for SpectralPackageError {
    fn from(error: SpectralModelError) -> Self {
        Self::Wire(error.to_string())
    }
}
