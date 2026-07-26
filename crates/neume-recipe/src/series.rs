//! Object-safe recipe adapter for ordered EDO series.
//!
//! The categorical implementation remains generic over the modulus in
//! `neume-cat`. [`DynSeries`] erases that const parameter for recipe registries
//! and keeps the matching [`TuningTable`] attached to realization.

use std::sync::Arc;

use neume_cat::instances::series::{SerialOp, Series};
use neume_cat::traits::{Group, GroupAction};
use neume_synth::TuningTable;
use serde::Serialize;

/// Recipe-browser description of one certified serial operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SeriesOperationDescriptor {
    /// Registry spelling accepted by the `series` transform.
    pub name: &'static str,
    /// Whether the operation takes an integer argument.
    pub argument: Option<&'static str>,
    /// Short action description.
    pub description: &'static str,
}

/// Certified operations exposed by CLI/TUI recipe browsers.
pub const SERIES_OPERATIONS: &[SeriesOperationDescriptor] = &[
    SeriesOperationDescriptor {
        name: "t",
        argument: Some("offset"),
        description: "translate every series member",
    },
    SeriesOperationDescriptor {
        name: "i",
        argument: Some("axis"),
        description: "invert every member about an axis",
    },
    SeriesOperationDescriptor {
        name: "r",
        argument: None,
        description: "reverse series order",
    },
    SeriesOperationDescriptor {
        name: "ri",
        argument: Some("axis"),
        description: "invert about an axis, then reverse",
    },
    SeriesOperationDescriptor {
        name: "m",
        argument: Some("unit"),
        description: "multiply by a unit of the active EDO ring",
    },
];

/// Resolve a recipe-browser serial operation descriptor.
#[must_use]
pub fn series_operation(name: &str) -> Option<&'static SeriesOperationDescriptor> {
    SERIES_OPERATIONS
        .iter()
        .find(|operation| operation.name == name)
}

/// A serial transformation independent of a concrete EDO modulus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesTransform {
    /// Translate all pitch classes.
    Transpose(u32),
    /// Invert about an axis.
    Invert(u32),
    /// Reverse tuple order.
    Retrograde,
    /// Invert about an axis, then reverse tuple order.
    RetrogradeInversion(u32),
    /// Multiply by a unit of the active pitch-class ring.
    Multiply(u32),
}

/// Object-safe view of a certified ordered-series action and its tuning.
pub trait DynSeries: Send + Sync {
    /// Recipe and tuning registry name.
    fn name(&self) -> &str;

    /// Number of equal divisions in the repeating period.
    fn modulus(&self) -> u32;

    /// Apply one checked serial transformation to an ordered row.
    ///
    /// # Errors
    ///
    /// Returns an error when multiplication uses a non-unit.
    fn apply(&self, row: &[u32], transform: SeriesTransform) -> Result<Vec<u32>, String>;

    /// Realize ordered row members as frequencies through the attached table.
    ///
    /// # Errors
    ///
    /// Returns an error when a pitch-class offset does not fit `i32`.
    fn realize_hz(&self, row: &[u32], base_degree: i32) -> Result<Vec<f32>, String>;

    /// Clone the table used by runtime playback.
    fn tuning_table(&self) -> Arc<TuningTable>;
}

/// Const-generic EDO implementation of [`DynSeries`].
pub struct EdoSeriesAdapter<const N: u32> {
    name: String,
    tuning: Arc<TuningTable>,
}

impl<const N: u32> EdoSeriesAdapter<N> {
    /// Pair a series carrier with a table containing exactly `N` degrees.
    ///
    /// # Errors
    ///
    /// Returns an error for zero modulus or a table with the wrong degree count.
    pub fn new(name: impl Into<String>, tuning: TuningTable) -> Result<Self, String> {
        if N == 0 {
            return Err("a series modulus must be positive".to_owned());
        }
        if tuning.cents.len() != N as usize {
            return Err(format!(
                "Series<{N}> needs an {N}-degree tuning table, got {} degrees",
                tuning.cents.len()
            ));
        }
        Ok(Self {
            name: name.into(),
            tuning: Arc::new(tuning),
        })
    }

    /// Construct the canonical equal-division adapter.
    #[must_use]
    pub fn edo() -> Self {
        Self::new(format!("{N}edo"), TuningTable::edo(N))
            .expect("an N-EDO table has exactly N degrees")
    }
}

impl<const N: u32> DynSeries for EdoSeriesAdapter<N> {
    fn name(&self) -> &str {
        &self.name
    }

    fn modulus(&self) -> u32 {
        N
    }

    fn apply(&self, row: &[u32], transform: SeriesTransform) -> Result<Vec<u32>, String> {
        let row = Series::<N>::from_values(row.iter().copied());
        let operation = match transform {
            SeriesTransform::Transpose(amount) => SerialOp::translation(amount),
            SeriesTransform::Invert(axis) => SerialOp::inversion(axis),
            SeriesTransform::Retrograde => SerialOp::retrograde(),
            SeriesTransform::RetrogradeInversion(axis) => {
                SerialOp::inversion(axis).op(&SerialOp::retrograde())
            }
            SeriesTransform::Multiply(unit) => {
                SerialOp::multiplication(unit).map_err(|error| error.to_string())?
            }
        };
        Ok(row
            .act(&operation)
            .pitches()
            .iter()
            .map(|pitch| pitch.value())
            .collect())
    }

    fn realize_hz(&self, row: &[u32], base_degree: i32) -> Result<Vec<f32>, String> {
        row.iter()
            .map(|pitch| {
                let pitch = i32::try_from(*pitch % N)
                    .map_err(|_| format!("pitch class {} does not fit i32", *pitch % N))?;
                let degree = base_degree
                    .checked_add(pitch)
                    .ok_or_else(|| "series degree overflows i32".to_owned())?;
                Ok(self.tuning.degree_to_hz(degree))
            })
            .collect()
    }

    fn tuning_table(&self) -> Arc<TuningTable> {
        Arc::clone(&self.tuning)
    }
}

/// Resolve the built-in EDO series carriers exposed by the recipe registry.
#[must_use]
pub fn resolve_series(name: &str) -> Option<Arc<dyn DynSeries>> {
    match name {
        "12tet" | "12edo" => Some(Arc::new(
            EdoSeriesAdapter::<12>::new("12tet", TuningTable::edo(12).with_name("12tet")).ok()?,
        )),
        "19edo" => Some(Arc::new(EdoSeriesAdapter::<19>::edo())),
        "22edo" => Some(Arc::new(EdoSeriesAdapter::<22>::edo())),
        "24edo" | "maqam_24edo" => Some(Arc::new(
            EdoSeriesAdapter::<24>::new(name, TuningTable::edo(24).with_name(name)).ok()?,
        )),
        "31edo" => Some(Arc::new(EdoSeriesAdapter::<31>::edo())),
        "53edo" | "makam_53edo" => Some(Arc::new(
            EdoSeriesAdapter::<53>::new(name, TuningTable::edo(53).with_name(name)).ok()?,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_adapter_preserves_serial_operation_order() {
        let adapter = resolve_series("12tet").unwrap();
        let row = [0, 2, 7, 3];
        assert_eq!(
            adapter
                .apply(&row, SeriesTransform::RetrogradeInversion(5))
                .unwrap(),
            vec![2, 10, 3, 5]
        );
    }

    #[test]
    fn twenty_four_edo_row_sounds_through_its_tuning_table() {
        let adapter = resolve_series("24edo").unwrap();
        let frequencies = adapter.realize_hz(&[0, 1, 2, 23], 0).unwrap();
        let table = adapter.tuning_table();
        assert_eq!(adapter.modulus(), 24);
        assert_eq!(table.cents.len(), 24);
        assert_eq!(
            frequencies,
            vec![
                table.degree_to_hz(0),
                table.degree_to_hz(1),
                table.degree_to_hz(2),
                table.degree_to_hz(23),
            ]
        );
        assert!((table.degree_to_cents(1) - 50.0).abs() < f64::EPSILON);
    }

    #[test]
    fn dynamic_adapter_rejects_nonunit_multiplication() {
        let adapter = resolve_series("12tet").unwrap();
        let error = adapter
            .apply(&[0, 1, 2], SeriesTransform::Multiply(6))
            .unwrap_err();
        assert!(error.contains("not a unit"));
    }
}
