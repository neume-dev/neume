//! Pure, non-authoritative CLI projections of typed live-runtime facts.

use neume_live::{
    LiveRuntime, RuntimeDegradationReason, RuntimeDiagnostic, RuntimeDiagnosticBatch,
    RuntimeDiagnosticRecord, RuntimeEndpointIdentity, RuntimeFallback, RuntimeGuiOperation,
    RuntimeGuiOutcome, RuntimePluginFailure, RuntimeStartupStage,
};
use serde_json::{Value, json};

use crate::DiagnosticEmitter;

/// Drain and emit every fact currently retained by the runtime.
pub(crate) fn drain(runtime: &LiveRuntime) {
    let batch = runtime.drain_diagnostics();
    for projection in project_batch(&batch) {
        projection.emit();
    }
}

fn project_batch(batch: &RuntimeDiagnosticBatch) -> Vec<ProjectedRuntimeDiagnostic> {
    let mut projections = Vec::with_capacity(batch.records.len().saturating_add(2));
    for record in &batch.records {
        projections.push(project_record(record));
    }

    if batch.overflowed_since_last_drain != 0 {
        projections.push(project_queue_health(
            "runtime_diagnostic_overflow",
            "overflowed",
            batch.overflowed_since_last_drain,
            batch.overflowed_total,
            batch,
        ));
    }
    if batch.coalesced_since_last_drain != 0 {
        projections.push(project_queue_health(
            "runtime_diagnostic_coalesced",
            "coalesced",
            batch.coalesced_since_last_drain,
            batch.coalesced_total,
            batch,
        ));
    }
    projections
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProjectionSeverity {
    Info,
    Warning,
}

#[derive(Debug)]
struct ProjectedRuntimeDiagnostic {
    severity: ProjectionSeverity,
    kind: &'static str,
    message: String,
    details: Value,
}

impl ProjectedRuntimeDiagnostic {
    fn emit(self) {
        let emitter = DiagnosticEmitter::current();
        match self.severity {
            ProjectionSeverity::Info => {
                emitter.status_with_details(self.kind, self.message, &self.details);
            }
            ProjectionSeverity::Warning => {
                emitter.warning_with_details(self.kind, self.message, &self.details);
            }
        }
    }
}

fn project_record(record: &RuntimeDiagnosticRecord) -> ProjectedRuntimeDiagnostic {
    match &record.diagnostic {
        RuntimeDiagnostic::EndpointDegraded {
            endpoint,
            stage,
            reason,
            fallback,
        } => {
            let endpoint = project_endpoint(endpoint);
            let stage = startup_stage_name(*stage);
            let reason = degradation_reason_name(*reason);
            let fallback = fallback_name(*fallback);
            ProjectedRuntimeDiagnostic {
                severity: ProjectionSeverity::Warning,
                kind: "runtime_endpoint_degraded",
                message: format!(
                    "neume runtime: sequence={} endpoint_degraded {} stage={stage} reason={reason} fallback={fallback}",
                    record.sequence, endpoint.text
                ),
                details: json!({
                    "sequence": record.sequence,
                    "endpoint": endpoint.details,
                    "stage": stage,
                    "reason": reason,
                    "fallback": fallback,
                }),
            }
        }
        RuntimeDiagnostic::GuiControl {
            operation,
            outcome,
            track_index,
            plugin_generation,
            window_id,
        } => {
            let operation = gui_operation_name(*operation);
            let outcome = gui_outcome_name(*outcome);
            let window_id = window_id.map(|id| id.0);
            ProjectedRuntimeDiagnostic {
                severity: if matches!(outcome, "attached" | "detached") {
                    ProjectionSeverity::Info
                } else {
                    ProjectionSeverity::Warning
                },
                kind: "runtime_gui_control",
                message: format!(
                    "neume runtime: sequence={} gui_control operation={operation} outcome={outcome} track_index={track_index} plugin_generation={plugin_generation} window_id={}",
                    record.sequence,
                    optional_u64(window_id),
                ),
                details: json!({
                    "sequence": record.sequence,
                    "operation": operation,
                    "outcome": outcome,
                    "track_index": track_index,
                    "plugin_generation": plugin_generation,
                    "window_id": window_id,
                }),
            }
        }
        RuntimeDiagnostic::PluginCallback {
            failure,
            track_index,
            plugin_generation,
            parameter_id,
        } => {
            let failure = plugin_failure_name(*failure);
            ProjectedRuntimeDiagnostic {
                severity: ProjectionSeverity::Warning,
                kind: "runtime_plugin_callback",
                message: format!(
                    "neume runtime: sequence={} plugin_callback failure={failure} track_index={track_index} plugin_generation={plugin_generation} parameter_id={}",
                    record.sequence,
                    optional_u32(*parameter_id),
                ),
                details: json!({
                    "sequence": record.sequence,
                    "failure": failure,
                    "track_index": track_index,
                    "plugin_generation": plugin_generation,
                    "parameter_id": parameter_id,
                }),
            }
        }
    }
}

struct EndpointProjection {
    text: String,
    details: Value,
}

fn project_endpoint(endpoint: &RuntimeEndpointIdentity) -> EndpointProjection {
    match endpoint {
        RuntimeEndpointIdentity::MidiOutput { requested_port } => EndpointProjection {
            text: format!(
                "endpoint=midi_output requested_port={}",
                json_string(requested_port)
            ),
            details: json!({
                "kind": "midi_output",
                "requested_port": requested_port,
            }),
        },
        RuntimeEndpointIdentity::MidiInput {
            source,
            requested_port,
        } => EndpointProjection {
            text: format!(
                "endpoint=midi_input source={} requested_port={}",
                json_string(source),
                json_string(requested_port)
            ),
            details: json!({
                "kind": "midi_input",
                "source": source,
                "requested_port": requested_port,
            }),
        },
        RuntimeEndpointIdentity::OscOutput { remote } => EndpointProjection {
            text: format!("endpoint=osc_output remote={}", json_string(remote)),
            details: json!({
                "kind": "osc_output",
                "remote": remote,
            }),
        },
        RuntimeEndpointIdentity::MidiClockOutput { requested_port } => EndpointProjection {
            text: format!(
                "endpoint=midi_clock_output requested_port={}",
                json_string(requested_port)
            ),
            details: json!({
                "kind": "midi_clock_output",
                "requested_port": requested_port,
            }),
        },
        RuntimeEndpointIdentity::MidiClockInput { requested_port } => EndpointProjection {
            text: format!(
                "endpoint=midi_clock_input requested_port={}",
                json_string(requested_port)
            ),
            details: json!({
                "kind": "midi_clock_input",
                "requested_port": requested_port,
            }),
        },
    }
}

fn project_queue_health(
    kind: &'static str,
    disposition: &'static str,
    count: u64,
    total: u64,
    batch: &RuntimeDiagnosticBatch,
) -> ProjectedRuntimeDiagnostic {
    ProjectedRuntimeDiagnostic {
        severity: ProjectionSeverity::Warning,
        kind,
        message: format!(
            "neume runtime: diagnostic_queue disposition={disposition} count={count} total={total} pending_before_drain={} capacity={}",
            batch.pending_before_drain, batch.capacity
        ),
        details: json!({
            "disposition": disposition,
            "count": count,
            "total": total,
            "pending_before_drain": batch.pending_before_drain,
            "capacity": batch.capacity,
        }),
    }
}

const fn startup_stage_name(stage: RuntimeStartupStage) -> &'static str {
    match stage {
        RuntimeStartupStage::Resolve => "resolve",
        RuntimeStartupStage::Initialize => "initialize",
        RuntimeStartupStage::Open => "open",
        RuntimeStartupStage::Connect => "connect",
    }
}

const fn degradation_reason_name(reason: RuntimeDegradationReason) -> &'static str {
    match reason {
        RuntimeDegradationReason::NoMatch => "no_match",
        RuntimeDegradationReason::SubsystemUnavailable => "subsystem_unavailable",
        RuntimeDegradationReason::OpenFailed => "open_failed",
        RuntimeDegradationReason::ConnectFailed => "connect_failed",
    }
}

const fn fallback_name(fallback: RuntimeFallback) -> &'static str {
    match fallback {
        RuntimeFallback::BuiltinSynth => "builtin_synth",
        RuntimeFallback::DropEvents => "drop_events",
        RuntimeFallback::Disabled => "disabled",
    }
}

const fn gui_operation_name(operation: RuntimeGuiOperation) -> &'static str {
    match operation {
        RuntimeGuiOperation::Open => "open",
        RuntimeGuiOperation::Attach => "attach",
        RuntimeGuiOperation::Close => "close",
    }
}

const fn gui_outcome_name(outcome: RuntimeGuiOutcome) -> &'static str {
    match outcome {
        RuntimeGuiOutcome::Attached => "attached",
        RuntimeGuiOutcome::Detached => "detached",
        RuntimeGuiOutcome::NoWindowManager => "no_window_manager",
        RuntimeGuiOutcome::PluginMissing => "plugin_missing",
        RuntimeGuiOutcome::Unsupported => "unsupported",
        RuntimeGuiOutcome::HostFailed => "host_failed",
        RuntimeGuiOutcome::RuntimeReplaced => "runtime_replaced",
        RuntimeGuiOutcome::WindowRequestRejected => "window_request_rejected",
    }
}

const fn plugin_failure_name(failure: RuntimePluginFailure) -> &'static str {
    match failure {
        RuntimePluginFailure::Process => "process",
        RuntimePluginFailure::ParameterDelivery => "parameter_delivery",
        RuntimePluginFailure::ParameterQueueFull => "parameter_queue_full",
    }
}

fn optional_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

fn optional_u32(value: Option<u32>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

fn json_string(value: &str) -> String {
    serde_json::to_string(value).expect("strings always serialize as JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_projection_retains_identity_and_stable_reason_fields() {
        let projection = project_record(&RuntimeDiagnosticRecord {
            sequence: 7,
            diagnostic: RuntimeDiagnostic::EndpointDegraded {
                endpoint: RuntimeEndpointIdentity::MidiInput {
                    source: "keys one".to_owned(),
                    requested_port: "controller A".to_owned(),
                },
                stage: RuntimeStartupStage::Open,
                reason: RuntimeDegradationReason::OpenFailed,
                fallback: RuntimeFallback::Disabled,
            },
        });

        assert_eq!(projection.kind, "runtime_endpoint_degraded");
        assert_eq!(projection.details["sequence"], 7);
        assert_eq!(projection.details["endpoint"]["kind"], "midi_input");
        assert_eq!(projection.details["endpoint"]["source"], "keys one");
        assert_eq!(
            projection.details["endpoint"]["requested_port"],
            "controller A"
        );
        assert_eq!(projection.details["stage"], "open");
        assert_eq!(projection.details["reason"], "open_failed");
        assert_eq!(projection.details["fallback"], "disabled");
    }

    #[test]
    fn destructive_batch_projects_records_and_queue_health_transitions() {
        let batch = RuntimeDiagnosticBatch {
            records: vec![RuntimeDiagnosticRecord {
                sequence: 9,
                diagnostic: RuntimeDiagnostic::PluginCallback {
                    failure: RuntimePluginFailure::ParameterQueueFull,
                    track_index: 3,
                    plugin_generation: 12,
                    parameter_id: Some(44),
                },
            }],
            capacity: 128,
            pending_before_drain: 2,
            overflowed_since_last_drain: 4,
            coalesced_since_last_drain: 5,
            overflowed_total: 4,
            coalesced_total: 5,
        };
        let first = project_batch(&batch);
        assert_eq!(first.len(), 3);
        assert_eq!(first[0].details["sequence"], 9);
        assert_eq!(first[1].details["count"], 4);
        assert_eq!(first[2].details["count"], 5);
    }

    #[test]
    fn batch_delta_projects_even_when_an_earlier_snapshot_was_stale() {
        let earlier_snapshot = neume_live::RuntimeDiagnosticHealth {
            pending: 0,
            capacity: 128,
            overflowed_total: 0,
            coalesced_total: 0,
        };
        let batch = RuntimeDiagnosticBatch {
            records: Vec::new(),
            capacity: 128,
            pending_before_drain: 128,
            overflowed_since_last_drain: 2,
            coalesced_since_last_drain: 3,
            overflowed_total: 12,
            coalesced_total: 23,
        };
        assert_eq!(earlier_snapshot.overflowed_total, 0);
        assert_eq!(earlier_snapshot.coalesced_total, 0);

        let projections = project_batch(&batch);
        assert_eq!(projections.len(), 2);
        assert_eq!(projections[0].details["count"], 2);
        assert_eq!(projections[0].details["total"], 12);
        assert_eq!(projections[0].details["pending_before_drain"], 128);
        assert_eq!(projections[1].details["count"], 3);
        assert_eq!(projections[1].details["total"], 23);
    }

    #[test]
    fn out_of_order_sequences_across_drains_are_both_projected() {
        let batch = |sequence| RuntimeDiagnosticBatch {
            records: vec![RuntimeDiagnosticRecord {
                sequence,
                diagnostic: RuntimeDiagnostic::GuiControl {
                    operation: RuntimeGuiOperation::Open,
                    outcome: RuntimeGuiOutcome::NoWindowManager,
                    track_index: usize::try_from(sequence).unwrap(),
                    plugin_generation: 3,
                    window_id: None,
                },
            }],
            capacity: 128,
            pending_before_drain: 1,
            ..RuntimeDiagnosticBatch::default()
        };

        let sequence_two = project_batch(&batch(2));
        let sequence_one = project_batch(&batch(1));
        assert_eq!(sequence_two.len(), 1);
        assert_eq!(sequence_two[0].details["sequence"], 2);
        assert_eq!(sequence_one.len(), 1);
        assert_eq!(sequence_one[0].details["sequence"], 1);
    }

    #[test]
    fn gui_projection_retains_track_generation_and_window_identity() {
        let projection = project_record(&RuntimeDiagnosticRecord {
            sequence: 13,
            diagnostic: RuntimeDiagnostic::GuiControl {
                operation: RuntimeGuiOperation::Attach,
                outcome: RuntimeGuiOutcome::HostFailed,
                track_index: 2,
                plugin_generation: 19,
                window_id: Some(neume_rt::WindowId(31)),
            },
        });

        assert_eq!(projection.severity, ProjectionSeverity::Warning);
        assert_eq!(projection.kind, "runtime_gui_control");
        assert_eq!(projection.details["operation"], "attach");
        assert_eq!(projection.details["outcome"], "host_failed");
        assert_eq!(projection.details["track_index"], 2);
        assert_eq!(projection.details["plugin_generation"], 19);
        assert_eq!(projection.details["window_id"], 31);
    }

    #[test]
    fn successful_plugin_host_lifecycle_uses_attached_and_detached() {
        for (sequence, operation, outcome, expected) in [
            (
                20,
                RuntimeGuiOperation::Attach,
                RuntimeGuiOutcome::Attached,
                "attached",
            ),
            (
                21,
                RuntimeGuiOperation::Close,
                RuntimeGuiOutcome::Detached,
                "detached",
            ),
        ] {
            let projection = project_record(&RuntimeDiagnosticRecord {
                sequence,
                diagnostic: RuntimeDiagnostic::GuiControl {
                    operation,
                    outcome,
                    track_index: 4,
                    plugin_generation: 8,
                    window_id: Some(neume_rt::WindowId(15)),
                },
            });

            assert_eq!(projection.severity, ProjectionSeverity::Info);
            assert_eq!(projection.details["outcome"], expected);
        }
    }
}
