//! Stable-ABI Python bindings for neume.
//!
//! This crate contains boundary marshalling only. Musical operations are
//! delegated to the standard application composition root and the public APIs
//! of `neume-core`, `neume-transform`, and `neume-output`.

mod io;
mod pattern;
#[path = "schedule.rs"]
mod schedule_bindings;
mod transform;

// Keep the Rust NumPy ABI dependency explicit; structured arrays are
// constructed through NumPy's Python callable because their dtype is dynamic.
use numpy as _;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::io::{export_pattern, render};
use crate::pattern::PyPattern;
use crate::schedule_bindings::{PyAutomationPlan, PyProgram, PySchedule};
use crate::transform::apply_transform;

/// Parse neume source through `neume_dsl::parse`.
#[pyfunction]
fn parse(source: &str) -> PyResult<PyProgram> {
    neume_dsl::parse(source)
        .map(PyProgram::wrap)
        .map_err(|error| PyValueError::new_err(error.to_string()))
}

/// Schedule a parsed Program through the shared standard composition root.
#[pyfunction]
fn schedule(program: &PyProgram) -> PyResult<PySchedule> {
    PySchedule::wrap(
        schedule_bindings::schedule_traced(&program.inner)?,
        &program.inner,
    )
}

/// The `neume` Python extension module.
#[pymodule]
fn neume(py: Python<'_>, module: &Bound<'_, PyModule>) -> PyResult<()> {
    let event = py
        .import("collections")?
        .getattr("namedtuple")?
        .call1(("Event", "start_tick duration_ticks pitch velocity channel"))?;
    event.setattr("__module__", "neume")?;
    module.add("Event", event)?;

    module.add_class::<PyPattern>()?;
    module.add_class::<PyProgram>()?;
    module.add_class::<PySchedule>()?;
    module.add_class::<PyAutomationPlan>()?;
    module.add_function(wrap_pyfunction!(parse, module)?)?;
    module.add_function(wrap_pyfunction!(schedule, module)?)?;
    module.add_function(wrap_pyfunction!(apply_transform, module)?)?;
    module.add_function(wrap_pyfunction!(export_pattern, module)?)?;
    module.add_function(wrap_pyfunction!(render, module)?)?;
    Ok(())
}
