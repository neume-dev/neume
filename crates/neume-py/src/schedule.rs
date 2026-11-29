use neume_app::ApplicationCompositionRoot;
use neume_core::{MidiEvent, Pattern};
use neume_dsl::{AutomationPlan, CueBody, Program, Schedule, TracedSchedule};
use neume_realize::OutputReference;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use crate::pattern::{PyPattern, value_error};

pub(crate) fn standard_root() -> PyResult<&'static ApplicationCompositionRoot> {
    neume_standard::standard().map_err(value_error)
}

pub(crate) fn schedule_traced(program: &Program) -> PyResult<TracedSchedule> {
    standard_root()?
        .schedule_traced(program)
        .map_err(value_error)
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
struct EventIdentity {
    binding: String,
    segment_index: usize,
    offset_ticks: i64,
    event_index: usize,
    plan_id: String,
    concrete_entity_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProvenanceIdentity {
    binding: String,
    segment_index: usize,
    offset_ticks: i64,
    output_kind: &'static str,
    output_index: usize,
    plan_id: String,
    realization_result_id: String,
    package_id: String,
    package_version: String,
    operation: String,
    abstract_entity_ids: Vec<String>,
    concrete_entity_id: String,
    transform_step_id: String,
    correspondence_id: String,
    derivation_node_id: String,
    request_id: String,
    result_id: String,
}

fn provenance_identities(schedule: &Schedule) -> Vec<ProvenanceIdentity> {
    schedule
        .materializations
        .iter()
        .flat_map(|(binding, materialization)| {
            materialization.segments().iter().enumerate().flat_map(
                move |(segment_index, segment)| {
                    let plan = segment.plan();
                    let plan_id = plan.id().to_string();
                    let realization_result_id = plan.realization_result_id().to_string();
                    let provenance = plan.realization().provenance();
                    let package_id = provenance.package().key().to_owned();
                    let package_version = provenance.package().version().to_owned();
                    let operation = provenance.operation().as_str().to_owned();
                    plan.provenance().iter().map(move |output| {
                        let (output_kind, output_index) = match output.output() {
                            OutputReference::Event(index) => ("event", index),
                            OutputReference::Control(index) => ("control", index),
                        };
                        ProvenanceIdentity {
                            binding: binding.clone(),
                            segment_index,
                            offset_ticks: segment.offset_ticks(),
                            output_kind,
                            output_index,
                            plan_id: plan_id.clone(),
                            realization_result_id: realization_result_id.clone(),
                            package_id: package_id.clone(),
                            package_version: package_version.clone(),
                            operation: operation.clone(),
                            abstract_entity_ids: output
                                .abstract_entities()
                                .iter()
                                .map(ToString::to_string)
                                .collect(),
                            concrete_entity_id: output.concrete_entity().to_string(),
                            transform_step_id: output.transform_step_id().to_string(),
                            correspondence_id: output.correspondence_id().to_string(),
                            derivation_node_id: output.derivation_node_id().to_string(),
                            request_id: output.request_id().to_string(),
                            result_id: output.result_id().to_string(),
                        }
                    })
                },
            )
        })
        .collect()
}

fn event_identities(schedule: &Schedule) -> Vec<EventIdentity> {
    provenance_identities(schedule)
        .into_iter()
        .filter_map(|identity| {
            (identity.output_kind == "event").then_some(EventIdentity {
                binding: identity.binding,
                segment_index: identity.segment_index,
                offset_ticks: identity.offset_ticks,
                event_index: identity.output_index,
                plan_id: identity.plan_id,
                concrete_entity_id: identity.concrete_entity_id,
            })
        })
        .collect()
}

fn event_identity_dict<'py>(
    py: Python<'py>,
    identity: &EventIdentity,
) -> PyResult<Bound<'py, PyDict>> {
    let item = PyDict::new(py);
    item.set_item("binding", &identity.binding)?;
    item.set_item("segment_index", identity.segment_index)?;
    item.set_item("offset_ticks", identity.offset_ticks)?;
    item.set_item("event_index", identity.event_index)?;
    item.set_item("plan_id", &identity.plan_id)?;
    item.set_item("concrete_entity_id", &identity.concrete_entity_id)?;
    Ok(item)
}

fn provenance_identity_dict<'py>(
    py: Python<'py>,
    identity: &ProvenanceIdentity,
) -> PyResult<Bound<'py, PyDict>> {
    let item = PyDict::new(py);
    item.set_item("binding", &identity.binding)?;
    item.set_item("segment_index", identity.segment_index)?;
    item.set_item("offset_ticks", identity.offset_ticks)?;
    item.set_item("output_kind", identity.output_kind)?;
    item.set_item("output_index", identity.output_index)?;
    item.set_item("plan_id", &identity.plan_id)?;
    item.set_item("realization_result_id", &identity.realization_result_id)?;
    item.set_item("package_id", &identity.package_id)?;
    item.set_item("package_version", &identity.package_version)?;
    item.set_item("operation", &identity.operation)?;
    item.set_item("abstract_entity_ids", &identity.abstract_entity_ids)?;
    item.set_item("concrete_entity_id", &identity.concrete_entity_id)?;
    item.set_item("transform_step_id", &identity.transform_step_id)?;
    item.set_item("correspondence_id", &identity.correspondence_id)?;
    item.set_item("derivation_node_id", &identity.derivation_node_id)?;
    item.set_item("request_id", &identity.request_id)?;
    item.set_item("result_id", &identity.result_id)?;
    Ok(item)
}

/// Fully resolved patterns, metadata, trace, and structural identities from
/// the standard application composition root.
#[pyclass(module = "neume", name = "Schedule", frozen, skip_from_py_object)]
#[derive(Clone)]
pub(crate) struct PySchedule {
    inner: TracedSchedule,
    pub(crate) hook_source: Program,
    package_registry_id: String,
    package_registry_revision: u64,
    package_ids: Vec<String>,
}

impl PySchedule {
    pub(crate) fn wrap(inner: TracedSchedule, source: &Program) -> PyResult<Self> {
        let packages = standard_root()?.packages();
        Ok(Self {
            inner,
            hook_source: Program {
                statements: source
                    .statements
                    .iter()
                    .filter(|statement| matches!(statement, neume_dsl::Stmt::HookDecl { .. }))
                    .cloned()
                    .collect(),
            },
            package_registry_id: packages.id().as_str().to_owned(),
            package_registry_revision: packages.revision(),
            package_ids: packages
                .packages()
                .map(|package| package.id.as_str().to_owned())
                .collect(),
        })
    }

    pub(crate) const fn schedule(&self) -> &Schedule {
        &self.inner.schedule
    }
}

#[pymethods]
impl PySchedule {
    #[getter]
    fn bpm(&self) -> f64 {
        self.inner.schedule.bpm
    }

    #[getter]
    fn ppq(&self) -> u32 {
        self.inner.schedule.ppq
    }

    #[getter]
    fn voices<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let voices = PyDict::new(py);
        for (name, pattern) in &self.inner.schedule.voices {
            voices.set_item(name, Py::new(py, PyPattern::wrap(pattern.clone()))?)?;
        }
        Ok(voices)
    }

    #[getter]
    fn cues<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let cues = PyDict::new(py);
        for (name, body) in &self.inner.schedule.cues {
            if let Some(pattern) = cue_pattern(body) {
                cues.set_item(name, Py::new(py, PyPattern::wrap(pattern))?)?;
            }
        }
        Ok(cues)
    }

    #[getter]
    fn automations<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let automations = PyDict::new(py);
        for (name, plan) in &self.inner.schedule.automations {
            automations.set_item(name, Py::new(py, PyAutomationPlan::wrap(plan.clone()))?)?;
        }
        Ok(automations)
    }

    /// Identity of the frozen package registry used for this scheduling path.
    #[getter]
    fn package_registry_id(&self) -> &str {
        &self.package_registry_id
    }

    /// Revision of the frozen package registry used for this scheduling path.
    #[getter]
    fn package_registry_revision(&self) -> u64 {
        self.package_registry_revision
    }

    /// Canonically ordered package identities in the frozen standard snapshot.
    #[getter]
    fn package_ids(&self) -> Vec<String> {
        self.package_ids.clone()
    }

    /// Deterministic scheduling decisions from the shared traced path.
    #[getter]
    fn trace<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let trace = PyDict::new(py);
        let transforms = PyList::empty(py);
        for application in &self.inner.trace.transform_applications {
            let item = PyDict::new(py);
            item.set_item("voice", &application.voice)?;
            item.set_item("transform", &application.transform)?;
            item.set_item("args", &application.args)?;
            item.set_item("seed", application.seed)?;
            transforms.append(item)?;
        }
        trace.set_item("transform_applications", transforms)?;

        let colimits = PyList::empty(py);
        for colimit in &self.inner.trace.schema_colimits {
            let item = PyDict::new(py);
            item.set_item("inputs", &colimit.inputs)?;
            item.set_item("policy", &colimit.policy)?;
            colimits.append(item)?;
        }
        trace.set_item("schema_colimits", colimits)?;
        Ok(trace)
    }

    /// Stable identity linking each structural event to its retained plan.
    #[getter]
    fn event_identities<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let identities = PyList::empty(py);
        for identity in event_identities(&self.inner.schedule) {
            identities.append(event_identity_dict(py, &identity)?)?;
        }
        Ok(identities)
    }

    /// Exact structural provenance identities retained by the shared plan.
    #[getter]
    fn provenance_identities<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let identities = PyList::empty(py);
        for identity in provenance_identities(&self.inner.schedule) {
            identities.append(provenance_identity_dict(py, &identity)?)?;
        }
        Ok(identities)
    }

    fn __repr__(&self) -> String {
        format!(
            "Schedule(bpm={}, ppq={}, voices={})",
            self.inner.schedule.bpm,
            self.inner.schedule.ppq,
            self.inner.schedule.voices.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERIAL_SOURCE: &str = include_str!("../tests/fixtures/serial.neu");

    #[test]
    fn python_projection_matches_cli_facing_standard_schedule_identities() {
        let program = neume_dsl::parse(SERIAL_SOURCE).expect("serial fixture parses");
        let python = schedule_traced(&program).expect("Python boundary schedules fixture");
        let cli_facing = neume_standard::schedule_traced(&program)
            .expect("CLI-facing standard boundary schedules fixture");

        assert_eq!(python, cli_facing);
        assert_eq!(
            event_identities(&python.schedule),
            event_identities(&cli_facing.schedule)
        );
        assert_eq!(
            provenance_identities(&python.schedule),
            provenance_identities(&cli_facing.schedule)
        );

        let events = event_identities(&python.schedule);
        let provenance = provenance_identities(&python.schedule);
        assert_eq!(events.len(), 4);
        assert_eq!(provenance.len(), 4);
        assert!(
            provenance
                .iter()
                .all(|identity| identity.package_id == "org.neume.theory.pitch_class_set_serial")
        );
        assert!(
            provenance
                .iter()
                .all(|identity| identity.result_id == identity.realization_result_id)
        );
        assert!(events.iter().zip(&provenance).all(|(event, origin)| {
            event.binding == origin.binding
                && event.segment_index == origin.segment_index
                && event.event_index == origin.output_index
                && event.plan_id == origin.plan_id
                && event.concrete_entity_id == origin.concrete_entity_id
        }));
    }

    #[test]
    fn python_reads_the_single_frozen_standard_package_snapshot() {
        let root = standard_root().expect("standard package snapshot assembles");
        assert_eq!(
            root.packages().id().as_str(),
            "org.neume.application.standard"
        );
        assert_eq!(root.packages().revision(), 6);
        assert!(
            root.packages().packages().any(|package| {
                package.id.as_str() == "org.neume.theory.pitch_class_set_serial"
            })
        );
    }
}
