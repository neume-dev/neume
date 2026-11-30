use std::io::Write as _;
use std::path::PathBuf;

use neume_core::ticks::Meter;
use neume_dsl::lifecycle::{HookPhase, HookPlan};
use neume_output::{MidiMetadata, MusicXmlOptions};
use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyAny;

use crate::pattern::PyPattern;
use crate::schedule_bindings::{PyProgram, PySchedule};

#[derive(Copy, Clone)]
enum OutputFormat {
    Midi,
    MusicXml,
}

impl OutputFormat {
    fn parse(value: &str) -> PyResult<Self> {
        match value.to_ascii_lowercase().as_str() {
            "midi" | "mid" => Ok(Self::Midi),
            "musicxml" | "xml" | "mxl" => Ok(Self::MusicXml),
            _ => Err(PyValueError::new_err(format!(
                "unsupported output format {value:?}; expected 'midi' or 'musicxml'"
            ))),
        }
    }

    fn infer(path: &std::path::Path) -> PyResult<Self> {
        let extension = path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or_default();
        Self::parse(extension)
    }
}

fn path_from_python(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<PathBuf> {
    let path = py.import("os")?.getattr("fspath")?.call1((value,))?;
    Ok(PathBuf::from(path.extract::<String>()?))
}

fn output_error(error: impl std::fmt::Display) -> PyErr {
    PyRuntimeError::new_err(error.to_string())
}

fn write_pattern(
    pattern: &neume_core::Pattern<neume_core::MidiEvent>,
    path: &std::path::Path,
    format: OutputFormat,
    bpm: f64,
    ppq: u32,
    track_name: &str,
) -> PyResult<()> {
    match format {
        OutputFormat::Midi => {
            neume_output::write_midi(pattern, path, bpm, ppq, track_name, &[], None)
                .map_err(output_error)
        }
        OutputFormat::MusicXml => {
            let meter = Meter::standard();
            let options = MusicXmlOptions {
                part_name: if track_name.is_empty() {
                    "neume"
                } else {
                    track_name
                },
                part_id: "P1",
                divisions: ppq,
                ppq,
                bar_ticks: meter.ticks_per_bar() * i64::from(ppq) / 480,
                meter,
                work_title: "",
            };
            neume_output::write_musicxml(pattern, path, &options).map_err(output_error)
        }
    }
}

/// Write one pattern through `neume-output`.
#[pyfunction(name = "export", signature = (pattern, path, format, *, bpm = 120.0, ppq = 480, track_name = None))]
pub(crate) fn export_pattern(
    py: Python<'_>,
    pattern: &PyPattern,
    path: &Bound<'_, PyAny>,
    format: &str,
    bpm: f64,
    ppq: u32,
    track_name: Option<&str>,
) -> PyResult<()> {
    let destination = path_from_python(py, path)?;
    write_pattern(
        &pattern.inner,
        &destination,
        OutputFormat::parse(format)?,
        bpm,
        ppq,
        track_name.unwrap_or(&pattern.inner.name),
    )
}

fn render_schedule(
    schedule: &neume_dsl::Schedule,
    path: &std::path::Path,
    format: OutputFormat,
) -> PyResult<()> {
    if schedule.voices.is_empty() {
        return Err(PyValueError::new_err(
            "cannot render a schedule with no voices",
        ));
    }
    let voices = schedule
        .voices
        .iter()
        .map(|(name, pattern)| (name.as_str(), pattern))
        .collect::<Vec<_>>();
    let meter = neume_dsl::schedule_meter(schedule.meter);
    let bar_ticks = schedule.cycle.cycle_ticks();

    match (format, voices.as_slice()) {
        (OutputFormat::Midi, [(name, pattern)]) => {
            let tempo = [];
            let metadata = MidiMetadata {
                title: &schedule.title,
                composer: &schedule.composer,
                album: &schedule.album,
                meter,
                cycle: Some(&schedule.cycle),
                tempo: &tempo,
            };
            let resolved_name = if schedule.title.is_empty() {
                *name
            } else {
                &schedule.title
            };
            neume_output::write_midi_with_metadata(
                pattern,
                path,
                schedule.bpm,
                schedule.ppq,
                resolved_name,
                &[],
                None,
                &metadata,
            )
            .map_err(output_error)
        }
        (OutputFormat::Midi, _) => {
            let tempo = [];
            let metadata = MidiMetadata {
                title: &schedule.title,
                composer: &schedule.composer,
                album: &schedule.album,
                meter,
                cycle: Some(&schedule.cycle),
                tempo: &tempo,
            };
            let empty_controls: &[neume_output::ControlPattern] = &[];
            let controls = vec![empty_controls; voices.len()];
            neume_output::write_multi_voice_midi(
                &voices,
                path,
                schedule.bpm,
                schedule.ppq,
                &controls,
                &metadata,
                None,
            )
            .map_err(output_error)
        }
        (OutputFormat::MusicXml, [(name, pattern)]) => {
            let options = MusicXmlOptions {
                part_name: name,
                part_id: "P1",
                divisions: schedule.ppq,
                ppq: schedule.ppq,
                bar_ticks,
                meter,
                work_title: &schedule.title,
            };
            neume_output::write_musicxml_with_composer(pattern, path, &options, &schedule.composer)
                .map_err(output_error)
        }
        (OutputFormat::MusicXml, _) => {
            let title = if schedule.title.is_empty() {
                "neume"
            } else {
                &schedule.title
            };
            let options = MusicXmlOptions {
                part_name: title,
                part_id: "P1",
                divisions: schedule.ppq,
                ppq: schedule.ppq,
                bar_ticks,
                meter,
                work_title: &schedule.title,
            };
            neume_output::write_multi_voice_musicxml(&voices, path, &options).map_err(output_error)
        }
    }
}

/// Render a Program or Schedule using its scheduled voices and metadata.
#[pyfunction(signature = (source, path, format = None))]
pub(crate) fn render(
    py: Python<'_>,
    source: &Bound<'_, PyAny>,
    path: &Bound<'_, PyAny>,
    format: Option<&str>,
) -> PyResult<()> {
    let (schedule, hooks) = if let Ok(schedule) = source.extract::<PyRef<'_, PySchedule>>() {
        (
            schedule.schedule().clone(),
            stage_render_hooks(&schedule.hook_source)?,
        )
    } else if let Ok(program) = source.extract::<PyRef<'_, PyProgram>>() {
        let schedule = crate::schedule_bindings::schedule_traced(&program.inner)?.schedule;
        (schedule, stage_render_hooks(&program.inner)?)
    } else {
        return Err(PyTypeError::new_err(
            "render expects a neume.Program or neume.Schedule",
        ));
    };
    let destination = path_from_python(py, path)?;
    let resolved_format =
        format.map_or_else(|| OutputFormat::infer(&destination), OutputFormat::parse)?;
    render_schedule(&schedule, &destination, resolved_format)?;
    if !hooks.is_empty() {
        let mut stderr = std::io::stderr().lock();
        hooks.emit(|phase, message| {
            let _ = writeln!(stderr, "{phase}: {message}");
        });
    }
    Ok(())
}

fn stage_render_hooks(program: &neume_dsl::Program) -> PyResult<HookPlan> {
    HookPlan::stage(program, &[HookPhase::Compile, HookPhase::Export])
        .map_err(|error| PyValueError::new_err(error.to_string()))
}
