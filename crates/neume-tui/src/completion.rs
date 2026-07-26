//! JSON protocol for source completions shared by the TUI and editors.

use neume_package::{
    CompletionApplicability, CompletionQuery, ParameterValueKind, RegistrySnapshot,
    completion_items,
};
use serde::Serialize;

/// Versioned response returned to a TUI source pane or editor client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CompletionResponse {
    /// Protocol version.
    pub version: u32,
    /// Canonically ordered completion records.
    pub items: Vec<CompletionRecord>,
}

/// Serializable completion record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CompletionRecord {
    /// Owning package identity.
    pub package: String,
    /// Stable operation identity.
    pub key: String,
    /// Public component category.
    pub kind: String,
    /// Optional input sort.
    pub input_sort: Option<String>,
    /// Optional output sort.
    pub output_sort: Option<String>,
    /// Named typed parameters.
    pub parameters: Vec<ParameterRecord>,
    /// Package-level theory requirements.
    pub theory_requirements: Vec<String>,
    /// Component-level capability requirements.
    pub capability_requirements: Vec<String>,
    /// Cursor applicability.
    pub applicability: ApplicabilityRecord,
    /// Human-readable summary.
    pub summary: String,
}

/// Serializable component parameter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParameterRecord {
    /// Stable parameter identity.
    pub key: String,
    /// Stable value-kind description.
    pub value_kind: String,
    /// Whether the caller must supply the parameter.
    pub required: bool,
    /// Human-readable purpose and constraints.
    pub summary: String,
}

/// Serializable applicability label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ApplicabilityRecord {
    /// Operation applies directly.
    Applicable,
    /// Operation needs an explicit bridge between sorts.
    RequiresBridge {
        /// Inferred source sort.
        from: String,
        /// Required input sort.
        to: String,
    },
}

/// Query the immutable package registry for source completions.
#[must_use]
pub fn completion_response(
    registry: &RegistrySnapshot,
    query: &CompletionQuery,
) -> CompletionResponse {
    CompletionResponse {
        version: 1,
        items: completion_items(registry, query)
            .into_iter()
            .map(|item| CompletionRecord {
                package: item.package.as_str().to_owned(),
                key: item.key.as_str().to_owned(),
                kind: item.kind.as_str().to_owned(),
                input_sort: item.input_sort.map(|sort| sort.as_str().to_owned()),
                output_sort: item.output_sort.map(|sort| sort.as_str().to_owned()),
                parameters: item
                    .parameters
                    .into_iter()
                    .map(|parameter| ParameterRecord {
                        key: parameter.key.as_str().to_owned(),
                        value_kind: parameter_kind(&parameter.value_kind),
                        required: parameter.required,
                        summary: parameter.summary,
                    })
                    .collect(),
                theory_requirements: item
                    .theory_requirements
                    .into_iter()
                    .map(|theory| theory.as_str().to_owned())
                    .collect(),
                capability_requirements: item
                    .capability_requirements
                    .into_iter()
                    .map(|capability| capability.as_str().to_owned())
                    .collect(),
                applicability: match item.applicability {
                    CompletionApplicability::Applicable => ApplicabilityRecord::Applicable,
                    CompletionApplicability::RequiresBridge { from, to } => {
                        ApplicabilityRecord::RequiresBridge {
                            from: from.as_str().to_owned(),
                            to: to.as_str().to_owned(),
                        }
                    }
                },
                summary: item.summary,
            })
            .collect(),
    }
}

fn parameter_kind(kind: &ParameterValueKind) -> String {
    match kind {
        ParameterValueKind::Boolean => "boolean".to_owned(),
        ParameterValueKind::Integer => "integer".to_owned(),
        ParameterValueKind::Text => "text".to_owned(),
        ParameterValueKind::Sort(sort) => format!("sort:{}", sort.as_str()),
    }
}
