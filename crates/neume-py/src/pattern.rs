use std::cell::RefCell;

use neume_core::{MidiEvent, Pattern};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList};

pub(crate) fn value_error(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn event_constructor(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    py.import("neume")?.getattr("Event")
}

fn event_record<'py>(
    constructor: &Bound<'py, PyAny>,
    event: MidiEvent,
) -> PyResult<Bound<'py, PyAny>> {
    constructor.call1((
        event.start_tick(),
        event.duration_ticks(),
        event.pitch(),
        event.velocity(),
        event.channel(),
    ))
}

fn field<'py>(value: &Bound<'py, PyAny>, name: &str, index: usize) -> PyResult<Bound<'py, PyAny>> {
    value.getattr(name).or_else(|_| value.get_item(index))
}

pub(crate) fn event_from_python(value: &Bound<'_, PyAny>) -> PyResult<MidiEvent> {
    let start_tick = field(value, "start_tick", 0)?.extract::<i64>()?;
    let duration_ticks = field(value, "duration_ticks", 1)?.extract::<i64>()?;
    let pitch = field(value, "pitch", 2)?.extract::<u8>()?;
    let velocity = field(value, "velocity", 3)?.extract::<u8>()?;
    let channel = field(value, "channel", 4)?.extract::<u8>()?;
    MidiEvent::new(start_tick, duration_ticks, pitch, velocity, channel).map_err(value_error)
}

fn map_pattern(
    pattern: &Pattern<MidiEvent>,
    transform: impl Fn(MidiEvent) -> MidiEvent,
) -> Pattern<MidiEvent> {
    pattern.map(transform)
}

fn filter_pattern(
    pattern: &Pattern<MidiEvent>,
    predicate: impl Fn(&MidiEvent) -> bool,
) -> Pattern<MidiEvent> {
    pattern.filter(predicate)
}

/// An immutable Python wrapper around `neume_core::Pattern<MidiEvent>`.
#[pyclass(module = "neume", name = "Pattern", frozen, skip_from_py_object)]
#[derive(Clone)]
pub(crate) struct PyPattern {
    pub(crate) inner: Pattern<MidiEvent>,
}

impl PyPattern {
    pub(crate) fn wrap(inner: Pattern<MidiEvent>) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyPattern {
    /// Construct a pattern from Event records, tuples, or objects with Event fields.
    #[staticmethod]
    #[pyo3(signature = (events, name = ""))]
    fn from_events(events: &Bound<'_, PyAny>, name: &str) -> PyResult<Self> {
        let marshalled = events
            .try_iter()?
            .map(|item| item.and_then(|value| event_from_python(&value)))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self::wrap(Pattern::from_events(marshalled, name)))
    }

    #[getter]
    fn name(&self) -> &str {
        &self.inner.name
    }

    #[getter]
    fn duration_ticks(&self) -> i64 {
        self.inner.duration_ticks()
    }

    fn __len__(&self) -> usize {
        self.inner.events().len()
    }

    fn __iter__(&self, py: Python<'_>) -> PyResult<Py<PyPatternIterator>> {
        Py::new(
            py,
            PyPatternIterator {
                events: self.inner.events().to_vec(),
                position: 0,
            },
        )
    }

    fn __or__(&self, other: &Self) -> Self {
        Self::wrap(self.inner.merge(&other.inner))
    }

    fn __rshift__(&self, ticks: i64) -> Self {
        Self::wrap(self.inner.shift(ticks))
    }

    /// Repeat using `pattern * (times, period_ticks)`.
    fn __mul__(&self, repetition: &Bound<'_, PyAny>) -> PyResult<Self> {
        let (times, period_ticks) = repetition.extract::<(u32, i64)>().map_err(|_| {
            PyTypeError::new_err("Pattern repetition expects a (times, period_ticks) tuple")
        })?;
        Ok(Self::wrap(self.inner.repeat(times, period_ticks)))
    }

    fn repeat(&self, times: u32, period_ticks: i64) -> Self {
        Self::wrap(self.inner.repeat(times, period_ticks))
    }

    fn map(&self, py: Python<'_>, callable: &Bound<'_, PyAny>) -> PyResult<Self> {
        if !callable.is_callable() {
            return Err(PyTypeError::new_err("map expects a callable"));
        }
        let constructor = event_constructor(py)?;
        let failure = RefCell::new(None);
        let mapped = map_pattern(&self.inner, |event| {
            if failure.borrow().is_some() {
                return event;
            }
            let result = event_record(&constructor, event)
                .and_then(|record| callable.call1((record,)))
                .and_then(|value| event_from_python(&value));
            match result {
                Ok(mapped_event) => mapped_event,
                Err(error) => {
                    *failure.borrow_mut() = Some(error);
                    event
                }
            }
        });
        if let Some(error) = failure.into_inner() {
            Err(error)
        } else {
            Ok(Self::wrap(mapped))
        }
    }

    fn transpose(&self, semitones: i32) -> Self {
        Self::wrap(self.inner.transpose(semitones))
    }

    fn filter(&self, py: Python<'_>, callable: &Bound<'_, PyAny>) -> PyResult<Self> {
        if !callable.is_callable() {
            return Err(PyTypeError::new_err("filter expects a callable"));
        }
        let constructor = event_constructor(py)?;
        let failure = RefCell::new(None);
        let filtered = filter_pattern(&self.inner, |event| {
            if failure.borrow().is_some() {
                return false;
            }
            let result = event_record(&constructor, *event)
                .and_then(|record| callable.call1((record,)))
                .and_then(|value| value.is_truthy());
            match result {
                Ok(keep) => keep,
                Err(error) => {
                    *failure.borrow_mut() = Some(error);
                    false
                }
            }
        });
        if let Some(error) = failure.into_inner() {
            Err(error)
        } else {
            Ok(Self::wrap(filtered))
        }
    }

    fn strip(&self, start_tick: i64, end_tick: i64) -> Self {
        Self::wrap(self.inner.strip(start_tick, end_tick))
    }

    /// Return the events as a NumPy structured array.
    fn events(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let records = PyList::new(
            py,
            self.inner.events().iter().map(|event| {
                (
                    event.start_tick(),
                    event.duration_ticks(),
                    event.pitch(),
                    event.velocity(),
                    event.channel(),
                )
            }),
        )?;
        let dtype = PyList::new(
            py,
            [
                ("start_tick", "<i8"),
                ("duration_ticks", "<i8"),
                ("pitch", "u1"),
                ("velocity", "u1"),
                ("channel", "u1"),
            ],
        )?;
        let kwargs = PyDict::new(py);
        kwargs.set_item("dtype", dtype)?;
        Ok(py
            .import("numpy")?
            .getattr("array")?
            .call((records,), Some(&kwargs))?
            .unbind())
    }

    fn __repr__(&self) -> String {
        format!(
            "Pattern(name={:?}, events={})",
            self.inner.name,
            self.inner.len()
        )
    }
}

/// Iterator that marshals stored Rust MIDI events into Event namedtuples.
#[pyclass(module = "neume")]
pub(crate) struct PyPatternIterator {
    events: Vec<MidiEvent>,
    position: usize,
}

#[pymethods]
impl PyPatternIterator {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        let Some(event) = self.events.get(self.position).copied() else {
            return Ok(None);
        };
        self.position += 1;
        Ok(Some(event_record(&event_constructor(py)?, event)?.unbind()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [
                MidiEvent::new(0, 120, 60, 90, 0).unwrap(),
                MidiEvent::new(240, 120, 64, 100, 1).unwrap(),
            ],
            "fixture",
        )
    }

    #[test]
    fn wrap_unwrap_round_trip_is_identity() {
        let rust = fixture();
        assert_eq!(PyPattern::wrap(rust.clone()).inner, rust);
    }

    #[test]
    fn merge_shift_transpose_strip_and_repeat_are_transparent() {
        let left = PyPattern::wrap(fixture());
        let right_pattern =
            Pattern::from_events([MidiEvent::new(480, 120, 67, 110, 0).unwrap()], "right");
        let right = PyPattern::wrap(right_pattern.clone());

        assert_eq!(left.__or__(&right).inner, left.inner.merge(&right_pattern));
        assert_eq!(left.__rshift__(96).inner, left.inner.shift(96));
        assert_eq!(left.transpose(7).inner, left.inner.transpose(7));
        assert_eq!(left.strip(200, 300).inner, left.inner.strip(200, 300));
        assert_eq!(left.repeat(3, 480).inner, left.inner.repeat(3, 480));
    }

    #[test]
    fn map_and_filter_helpers_are_transparent() {
        let pattern = fixture();
        let mapped = map_pattern(&pattern, |event| event.transpose(12));
        assert_eq!(mapped, pattern.map(|event| event.transpose(12)));

        let filtered = filter_pattern(&pattern, |event| event.velocity() >= 100);
        assert_eq!(filtered, pattern.filter(|event| event.velocity() >= 100));
    }
}
