use neume_core::ticks::Meter;
use neume_lens::{LensArg, LensCtx};
use neume_stoch::SeedPath;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyList, PyTuple};

use crate::pattern::{PyPattern, value_error};

fn lens_arg(value: &Bound<'_, PyAny>) -> PyResult<LensArg> {
    if let Ok(integer) = value.extract::<i32>() {
        return Ok(LensArg::Int(integer));
    }
    if let Ok(integer) = value.extract::<u32>() {
        return Ok(LensArg::UInt(integer));
    }
    if let Ok(float) = value.extract::<f64>() {
        return Ok(LensArg::Float(float));
    }
    if let Ok(string) = value.extract::<String>() {
        return Ok(string.strip_prefix(':').map_or_else(
            || LensArg::Str(string.clone()),
            |symbol| LensArg::Symbol(symbol.to_owned()),
        ));
    }
    if let Ok(list) = value.cast::<PyList>() {
        return list
            .iter()
            .map(|item| lens_arg(&item))
            .collect::<PyResult<Vec<_>>>()
            .map(LensArg::List);
    }
    if let Ok(tuple) = value.cast::<PyTuple>() {
        return tuple
            .iter()
            .map(|item| lens_arg(&item))
            .collect::<PyResult<Vec<_>>>()
            .map(LensArg::Tuple);
    }
    Err(PyTypeError::new_err(format!(
        "unsupported lens argument type: {}",
        value.get_type().name()?
    )))
}

/// Apply one registered Rust lens to a pattern.
#[pyfunction(signature = (pattern, name, args, *, ppq = 480, channel = None, seed = 0))]
pub(crate) fn apply_lens(
    pattern: &PyPattern,
    name: &str,
    args: &Bound<'_, PyAny>,
    ppq: u32,
    channel: Option<u8>,
    seed: u64,
) -> PyResult<PyPattern> {
    let marshalled = args
        .try_iter()?
        .map(|item| item.and_then(|value| lens_arg(&value)))
        .collect::<PyResult<Vec<_>>>()?;
    let cycle = Meter::standard()
        .try_to_cycle_at_ppq(ppq)
        .map_err(value_error)?;
    let resolved_channel = channel
        .or_else(|| {
            pattern
                .inner
                .events()
                .first()
                .map(neume_core::MidiEvent::channel)
        })
        .unwrap_or(0);
    let context = LensCtx {
        span: pattern.inner.duration_ticks(),
        cycle,
        ppq,
        channel: resolved_channel,
        voice_name: pattern.inner.name.clone(),
        seed_path: SeedPath::root(seed),
        seed_occurrence: 0,
        seed_override: None,
        harmonic_context: None,
    };
    let (transformed, _) = neume_lens::default_registry()
        .apply(name, &pattern.inner, &marshalled, &context)
        .map_err(value_error)?;
    Ok(PyPattern::wrap(transformed))
}
