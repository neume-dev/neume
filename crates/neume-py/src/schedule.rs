use neume_core::{MidiEvent, Pattern};
use neume_dsl::{AutomationPlan, CueBody, Program, Schedule};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::pattern::PyPattern;

fn cue_pattern(body: &CueBody) -> Option<Pattern<MidiEvent>> {
    match body {
        CueBody::Pattern(pattern) => Some(pattern.clone()),
        CueBody::Solver(_) => None,
        CueBody::Composite(bodies) => bodies
            .iter()
            .filter_map(cue_pattern)
            .reduce(|left, right| left.merge(&right)),
    }
}

/// Parsed neume syntax tree.
#[pyclass(module = "neume", name = "Program", frozen, skip_from_py_object)]
#[derive(Clone)]
pub(crate) struct PyProgram {
    pub(crate) inner: Program,
}

impl PyProgram {
    pub(crate) fn wrap(inner: Program) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyProgram {
    fn __repr__(&self) -> String {
        format!("Program(statements={})", self.inner.statements.len())
    }
}

/// A scheduled continuous-controller automation plan.
#[pyclass(module = "neume", name = "AutomationPlan", frozen, skip_from_py_object)]
#[derive(Clone)]
pub(crate) struct PyAutomationPlan {
    inner: AutomationPlan,
}

impl PyAutomationPlan {
    fn wrap(inner: AutomationPlan) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyAutomationPlan {
    #[getter]
    fn curve(&self) -> &str {
        &self.inner.curve
    }

    #[getter]
    fn from(&self) -> f64 {
        self.inner.from
    }

    #[getter]
    fn to(&self) -> f64 {
        self.inner.to
    }

    #[getter]
    fn span_ticks(&self) -> i64 {
        self.inner.span_ticks
    }

    #[getter]
    fn points(&self) -> Vec<(i64, u8)> {
        self.inner.points.clone()
    }

    #[getter]
    fn cc(&self) -> u8 {
        self.inner.cc
    }

    fn __repr__(&self) -> String {
        format!(
            "AutomationPlan(curve={:?}, from={}, to={}, span_ticks={}, cc={})",
            self.inner.curve, self.inner.from, self.inner.to, self.inner.span_ticks, self.inner.cc
        )
    }
}

/// Fully resolved patterns and metadata from `neume_dsl::schedule`.
#[pyclass(module = "neume", name = "Schedule", frozen, skip_from_py_object)]
#[derive(Clone)]
pub(crate) struct PySchedule {
    pub(crate) inner: Schedule,
}

impl PySchedule {
    pub(crate) fn wrap(inner: Schedule) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PySchedule {
    #[getter]
    fn bpm(&self) -> f64 {
        self.inner.bpm
    }

    #[getter]
    fn ppq(&self) -> u32 {
        self.inner.ppq
    }

    #[getter]
    fn voices<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let voices = PyDict::new(py);
        for (name, pattern) in &self.inner.voices {
            voices.set_item(name, Py::new(py, PyPattern::wrap(pattern.clone()))?)?;
        }
        Ok(voices)
    }

    #[getter]
    fn cues<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let cues = PyDict::new(py);
        for (name, body) in &self.inner.cues {
            if let Some(pattern) = cue_pattern(body) {
                cues.set_item(name, Py::new(py, PyPattern::wrap(pattern))?)?;
            }
        }
        Ok(cues)
    }

    #[getter]
    fn automations<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let automations = PyDict::new(py);
        for (name, plan) in &self.inner.automations {
            automations.set_item(name, Py::new(py, PyAutomationPlan::wrap(plan.clone()))?)?;
        }
        Ok(automations)
    }

    fn __repr__(&self) -> String {
        format!(
            "Schedule(bpm={}, ppq={}, voices={})",
            self.inner.bpm,
            self.inner.ppq,
            self.inner.voices.len()
        )
    }
}
