//! Bindings into the shared typed transform runtime.

use crate::{OrderedSeries, PitchClassSet, SerialError};
use neume_structure::{ExtensionField, ExtensionKey, ExtensionPayload, ExtensionValue};
use neume_transform::{
    PrimitiveAlternative, PrimitiveEvaluationContext, TransformClass, TransformDatum,
    TransformEvaluationError, TransformName, TransformPrimitive, TransformPrimitiveDeclaration,
    TransformRegistry, TransformSignature, TransformSort, TransformTerm, TransformValue,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const SET_TRANSPOSE: &str = "neume.serial.set.transpose";
const SET_INVERT: &str = "neume.serial.set.invert";
const SET_MULTIPLY: &str = "neume.serial.set.multiply";
const SERIES_TRANSPOSE: &str = "neume.serial.series.transpose";
const SERIES_INVERT: &str = "neume.serial.series.invert";
const SERIES_MULTIPLY: &str = "neume.serial.series.multiply";
const SERIES_RETROGRADE: &str = "neume.serial.series.retrograde";

/// Disjoint host-value universe used by one shared set/series registry.
///
/// Exact [`TransformSort`] declarations distinguish the two variants before a
/// primitive is called. The evaluator checks the enum variant as a second
/// boundary against a forged sort/value pairing.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "sort", content = "value", rename_all = "snake_case")]
pub enum SerialValue {
    /// Unordered pitch-class set.
    Set(PitchClassSet),
    /// Ordered pitch-class series.
    Series(OrderedSeries),
}

/// One typed transform on an unordered set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SetTransform {
    /// Transpose by a pitch-class interval.
    Transpose(u8),
    /// Invert about a pitch-class sum.
    Invert(u8),
    /// Multiply by a unit modulo twelve.
    Multiply(u8),
}

impl SetTransform {
    const fn name(self) -> &'static str {
        match self {
            Self::Transpose(_) => SET_TRANSPOSE,
            Self::Invert(_) => SET_INVERT,
            Self::Multiply(_) => SET_MULTIPLY,
        }
    }

    const fn class(self) -> TransformClass {
        match self {
            Self::Multiply(_) => TransformClass::Partial,
            Self::Transpose(_) | Self::Invert(_) => TransformClass::TotalDeterministicPure,
        }
    }

    const fn parameter(self) -> u8 {
        match self {
            Self::Transpose(value) | Self::Invert(value) | Self::Multiply(value) => value,
        }
    }
}

/// One typed transform on an ordered series.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeriesTransform {
    /// Transpose by a pitch-class interval.
    Transpose(u8),
    /// Invert about a pitch-class sum.
    Invert(u8),
    /// Multiply by a unit modulo twelve.
    Multiply(u8),
    /// Reverse tuple order.
    Retrograde,
}

impl SeriesTransform {
    const fn name(self) -> &'static str {
        match self {
            Self::Transpose(_) => SERIES_TRANSPOSE,
            Self::Invert(_) => SERIES_INVERT,
            Self::Multiply(_) => SERIES_MULTIPLY,
            Self::Retrograde => SERIES_RETROGRADE,
        }
    }

    const fn class(self) -> TransformClass {
        match self {
            Self::Multiply(_) => TransformClass::Partial,
            Self::Transpose(_) | Self::Invert(_) | Self::Retrograde => {
                TransformClass::TotalDeterministicPure
            }
        }
    }

    const fn parameter(self) -> Option<u8> {
        match self {
            Self::Transpose(value) | Self::Invert(value) | Self::Multiply(value) => Some(value),
            Self::Retrograde => None,
        }
    }
}

/// Failure to construct or install typed serial operations.
#[derive(Debug, thiserror::Error)]
pub enum SerialRegistryError {
    /// A shared transform term or name was invalid.
    #[error(transparent)]
    Transform(#[from] neume_transform::TransformError),
    /// The executable registry rejected a declaration.
    #[error(transparent)]
    Evaluation(#[from] TransformEvaluationError),
    /// A structural extension payload could not be constructed.
    #[error("invalid serial transform payload: {0}")]
    Payload(String),
}

/// Register set and series operations with exact, distinct sorts.
///
/// Transpose, inversion, and series retrograde are total invertible maps.
/// Multiplication is partial because only units modulo twelve belong to the
/// existing affine serial-operation group.
pub fn register_serial_transform_primitives(
    registry: &mut TransformRegistry<SerialValue>,
    set_sort: &TransformSort,
    series_sort: &TransformSort,
) -> Result<(), SerialRegistryError> {
    for declaration in [
        PrimitiveDeclaration::new(
            SET_TRANSPOSE,
            set_sort,
            TransformClass::TotalDeterministicPure,
            PrimitiveKind::SetTranspose,
        ),
        PrimitiveDeclaration::new(
            SET_INVERT,
            set_sort,
            TransformClass::TotalDeterministicPure,
            PrimitiveKind::SetInvert,
        ),
        PrimitiveDeclaration::new(
            SET_MULTIPLY,
            set_sort,
            TransformClass::Partial,
            PrimitiveKind::SetMultiply,
        ),
        PrimitiveDeclaration::new(
            SERIES_TRANSPOSE,
            series_sort,
            TransformClass::TotalDeterministicPure,
            PrimitiveKind::SeriesTranspose,
        ),
        PrimitiveDeclaration::new(
            SERIES_INVERT,
            series_sort,
            TransformClass::TotalDeterministicPure,
            PrimitiveKind::SeriesInvert,
        ),
        PrimitiveDeclaration::new(
            SERIES_MULTIPLY,
            series_sort,
            TransformClass::Partial,
            PrimitiveKind::SeriesMultiply,
        ),
        PrimitiveDeclaration::new(
            SERIES_RETROGRADE,
            series_sort,
            TransformClass::TotalDeterministicPure,
            PrimitiveKind::SeriesRetrograde,
        ),
    ] {
        let operation = transform_name(declaration.name)?;
        let signature = TransformSignature::new(
            declaration.sort.clone(),
            declaration.sort,
            declaration.class,
        );
        registry.register(
            TransformPrimitiveDeclaration::new(operation, signature, 1)?,
            Arc::new(SerialPrimitive {
                kind: declaration.kind,
            }),
        )?;
    }
    Ok(())
}

/// Build one sort-preserving set transform term.
pub fn set_transform_term(
    set_sort: TransformSort,
    transform: SetTransform,
) -> Result<TransformTerm, SerialRegistryError> {
    primitive_term(
        set_sort,
        transform.name(),
        transform.class(),
        Some(transform.parameter()),
    )
}

/// Build one sort-preserving ordered-series transform term.
pub fn series_transform_term(
    series_sort: TransformSort,
    transform: SeriesTransform,
) -> Result<TransformTerm, SerialRegistryError> {
    primitive_term(
        series_sort,
        transform.name(),
        transform.class(),
        transform.parameter(),
    )
}

struct PrimitiveDeclaration {
    name: &'static str,
    sort: TransformSort,
    class: TransformClass,
    kind: PrimitiveKind,
}

impl PrimitiveDeclaration {
    fn new(
        name: &'static str,
        sort: &TransformSort,
        class: TransformClass,
        kind: PrimitiveKind,
    ) -> Self {
        Self {
            name,
            sort: sort.clone(),
            class,
            kind,
        }
    }
}

#[derive(Clone, Copy)]
enum PrimitiveKind {
    SetTranspose,
    SetInvert,
    SetMultiply,
    SeriesTranspose,
    SeriesInvert,
    SeriesMultiply,
    SeriesRetrograde,
}

struct SerialPrimitive {
    kind: PrimitiveKind,
}

impl TransformPrimitive<SerialValue> for SerialPrimitive {
    fn evaluate(
        &self,
        input: &TransformDatum<SerialValue>,
        arguments: &ExtensionPayload,
        _context: PrimitiveEvaluationContext<'_>,
    ) -> Result<Vec<PrimitiveAlternative<SerialValue>>, String> {
        match self.kind {
            PrimitiveKind::SetTranspose => {
                let source = expect_set(input)?;
                let parameter = exact_parameter(arguments)?;
                Ok(one(
                    SerialValue::Set(source.transpose(parameter)),
                    evidence(SET_TRANSPOSE, "total", inverse_translation(parameter))?,
                ))
            }
            PrimitiveKind::SetInvert => {
                let source = expect_set(input)?;
                let parameter = exact_parameter(arguments)?;
                Ok(one(
                    SerialValue::Set(source.invert(parameter)),
                    evidence(SET_INVERT, "total", parameter)?,
                ))
            }
            PrimitiveKind::SetMultiply => {
                let source = expect_set(input)?;
                let parameter = exact_parameter(arguments)?;
                partial(
                    source.multiply(parameter).map(SerialValue::Set),
                    SET_MULTIPLY,
                    parameter,
                )
            }
            PrimitiveKind::SeriesTranspose => {
                let source = expect_series(input)?;
                let parameter = exact_parameter(arguments)?;
                Ok(one(
                    SerialValue::Series(source.transpose(parameter)),
                    evidence(SERIES_TRANSPOSE, "total", inverse_translation(parameter))?,
                ))
            }
            PrimitiveKind::SeriesInvert => {
                let source = expect_series(input)?;
                let parameter = exact_parameter(arguments)?;
                Ok(one(
                    SerialValue::Series(source.invert(parameter)),
                    evidence(SERIES_INVERT, "total", parameter)?,
                ))
            }
            PrimitiveKind::SeriesMultiply => {
                let source = expect_series(input)?;
                let parameter = exact_parameter(arguments)?;
                partial(
                    source.multiply(parameter).map(SerialValue::Series),
                    SERIES_MULTIPLY,
                    parameter,
                )
            }
            PrimitiveKind::SeriesRetrograde => {
                exact_empty(arguments)?;
                let source = expect_series(input)?;
                Ok(one(
                    SerialValue::Series(source.retrograde()),
                    evidence(SERIES_RETROGRADE, "total", 0)?,
                ))
            }
        }
    }
}

fn primitive_term(
    sort: TransformSort,
    name: &'static str,
    class: TransformClass,
    parameter: Option<u8>,
) -> Result<TransformTerm, SerialRegistryError> {
    TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, class),
        transform_name(name)?,
        match parameter {
            Some(parameter) => parameter_payload(parameter)?,
            None => ExtensionPayload::new(),
        },
        None,
    )
    .map_err(Into::into)
}

fn expect_set(input: &TransformDatum<SerialValue>) -> Result<&PitchClassSet, String> {
    match input.value() {
        TransformValue::Atom(SerialValue::Set(set)) => Ok(set),
        TransformValue::Atom(SerialValue::Series(_)) => {
            Err("set transform received an ordered-series value".to_owned())
        }
        TransformValue::Tensor(_) => Err("serial primitives require an atomic datum".to_owned()),
    }
}

fn expect_series(input: &TransformDatum<SerialValue>) -> Result<&OrderedSeries, String> {
    match input.value() {
        TransformValue::Atom(SerialValue::Series(series)) => Ok(series),
        TransformValue::Atom(SerialValue::Set(_)) => {
            Err("series transform received an unordered-set value".to_owned())
        }
        TransformValue::Tensor(_) => Err("serial primitives require an atomic datum".to_owned()),
    }
}

fn partial(
    result: Result<SerialValue, SerialError>,
    operation: &'static str,
    parameter: u8,
) -> Result<Vec<PrimitiveAlternative<SerialValue>>, String> {
    match result {
        Ok(value) => {
            let inverse = modular_inverse(parameter % 12, 12)
                .ok_or_else(|| "a successful multiplication must have an inverse".to_owned())?;
            Ok(one(
                value,
                evidence(operation, "unit_modulo_twelve", inverse)?,
            ))
        }
        Err(SerialError::NonUnitMultiplier(_)) => Ok(Vec::new()),
        Err(error) => Err(error.to_string()),
    }
}

fn one(value: SerialValue, evidence: ExtensionPayload) -> Vec<PrimitiveAlternative<SerialValue>> {
    let tie_key = match &value {
        SerialValue::Set(set) => set.bits().to_be_bytes().to_vec(),
        SerialValue::Series(series) => series.pitch_classes(),
    };
    vec![PrimitiveAlternative::value(
        TransformValue::Atom(value),
        evidence,
        tie_key,
    )]
}

fn evidence(
    operation: &'static str,
    applicability: &'static str,
    inverse_parameter: u8,
) -> Result<ExtensionPayload, String> {
    ExtensionPayload::from_fields([
        field(
            "operation",
            ExtensionValue::Symbol(extension_key(operation)?),
        )?,
        field("applicable", ExtensionValue::Boolean(true))?,
        field("invertible", ExtensionValue::Boolean(true))?,
        field(
            "applicability",
            ExtensionValue::Symbol(extension_key(applicability)?),
        )?,
        field(
            "inverse_parameter",
            ExtensionValue::Count(u64::from(inverse_parameter)),
        )?,
    ])
    .map_err(|error| error.to_string())
}

fn parameter_payload(parameter: u8) -> Result<ExtensionPayload, SerialRegistryError> {
    ExtensionPayload::from_fields([ExtensionField::new(
        ExtensionKey::new("parameter")
            .map_err(|error| SerialRegistryError::Payload(error.to_string()))?,
        ExtensionValue::Count(u64::from(parameter)),
    )])
    .map_err(|error| SerialRegistryError::Payload(error.to_string()))
}

fn exact_parameter(arguments: &ExtensionPayload) -> Result<u8, String> {
    if arguments.len() != 1 {
        return Err("expected exactly the field parameter".to_owned());
    }
    let key = extension_key("parameter")?;
    match arguments.get(&key) {
        Some(ExtensionValue::Count(value)) => u8::try_from(*value)
            .map_err(|_| "parameter is outside the supported u8 range".to_owned()),
        Some(_) => Err("parameter must be an unsigned count".to_owned()),
        None => Err("expected exactly the field parameter".to_owned()),
    }
}

fn exact_empty(arguments: &ExtensionPayload) -> Result<(), String> {
    if arguments.is_empty() {
        Ok(())
    } else {
        Err("retrograde accepts no arguments".to_owned())
    }
}

fn field(name: &str, value: ExtensionValue) -> Result<ExtensionField, String> {
    Ok(ExtensionField::new(extension_key(name)?, value))
}

fn extension_key(value: &str) -> Result<ExtensionKey, String> {
    ExtensionKey::new(value).map_err(|error| error.to_string())
}

fn transform_name(value: &str) -> Result<TransformName, neume_transform::TransformError> {
    TransformName::new(value)
}

const fn inverse_translation(value: u8) -> u8 {
    (12 - value % 12) % 12
}

fn modular_inverse(value: u8, modulus: u8) -> Option<u8> {
    (0..modulus)
        .find(|candidate| (u16::from(value) * u16::from(*candidate)) % u16::from(modulus) == 1)
}
