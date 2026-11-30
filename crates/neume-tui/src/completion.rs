//! Contextual source-completion protocol shared by the TUI and editors.

use std::collections::BTreeSet;

use neume_dsl::{Program, Stmt};
use neume_package::{
    CompletionApplicability, CompletionQuery, PackageId, ParameterValueKind, RegistrySnapshot,
    StableKey, completion_items,
};
use serde::Serialize;

/// Current typed musical context at a source cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceCompletionContext {
    /// Sort inferred for the value before the cursor.
    pub inferred_sort: Option<StableKey>,
    /// Capabilities proven available by elaboration/analysis.
    pub available_capabilities: BTreeSet<StableKey>,
    /// Keep sort mismatches as explicit bridge-required entries.
    pub include_requires_bridge: bool,
}

impl Default for SourceCompletionContext {
    fn default() -> Self {
        Self {
            inferred_sort: None,
            available_capabilities: BTreeSet::new(),
            include_requires_bridge: true,
        }
    }
}

impl SourceCompletionContext {
    /// Build the package query for a parsed program.
    ///
    /// Explicit `use` declarations restrict completion to the active
    /// packages. A program with no package imports retains registry-wide
    /// discovery, matching [`CompletionQuery`]'s empty-set convention.
    #[must_use]
    pub fn query(&self, program: Option<&Program>) -> CompletionQuery {
        let active_packages = program
            .into_iter()
            .flat_map(|program| &program.statements)
            .filter_map(|statement| {
                let Stmt::UseDecl(package_use) = statement else {
                    return None;
                };
                PackageId::new(package_use.package.join(".")).ok()
            })
            .collect();
        CompletionQuery {
            active_packages,
            inferred_sort: self.inferred_sort.clone(),
            available_capabilities: self.available_capabilities.clone(),
            include_requires_bridge: self.include_requires_bridge,
        }
    }
}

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
    /// Package-authored explanation of the musical domain.
    pub applicability_explanation: String,
    /// Package-authored corrective action.
    pub remediation: String,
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

/// Selection queued by the TUI for source insertion/editor handling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionSelection {
    /// Zero-based row selected in the response.
    pub index: usize,
    /// Complete package-authored completion metadata.
    pub record: CompletionRecord,
}

/// Stateful TUI completion menu backed by an immutable registry snapshot.
#[derive(Clone, Debug)]
pub struct SourceCompletionState {
    context: SourceCompletionContext,
    response: CompletionResponse,
    selected: usize,
    open: bool,
    pending: Option<CompletionSelection>,
}

impl Default for SourceCompletionState {
    fn default() -> Self {
        Self {
            context: SourceCompletionContext::default(),
            response: CompletionResponse {
                version: COMPLETION_PROTOCOL_VERSION,
                items: Vec::new(),
            },
            selected: 0,
            open: false,
            pending: None,
        }
    }
}

impl SourceCompletionState {
    /// Mutable typed cursor context supplied by elaboration/analysis.
    pub const fn context_mut(&mut self) -> &mut SourceCompletionContext {
        &mut self.context
    }

    /// Current typed cursor context.
    #[must_use]
    pub const fn context(&self) -> &SourceCompletionContext {
        &self.context
    }

    /// Requery package metadata for the active program and open the menu.
    pub fn open(&mut self, registry: &RegistrySnapshot, program: Option<&Program>) {
        self.response = contextual_completion_response(registry, program, &self.context);
        self.selected = 0;
        self.open = !self.response.items.is_empty();
    }

    /// Close the menu without accepting a record.
    pub const fn close(&mut self) {
        self.open = false;
    }

    /// Whether the menu currently owns input.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Current response records.
    #[must_use]
    pub const fn response(&self) -> &CompletionResponse {
        &self.response
    }

    /// Zero-based menu selection.
    #[must_use]
    pub const fn selected(&self) -> usize {
        self.selected
    }

    /// Move selection toward the beginning.
    pub const fn select_previous(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    /// Move selection toward the end.
    pub fn select_next(&mut self) {
        if !self.response.items.is_empty() {
            self.selected = (self.selected + 1).min(self.response.items.len() - 1);
        }
    }

    /// Queue the selected metadata record for the editor/host.
    pub fn accept_selected(&mut self) -> Option<CompletionSelection> {
        let record = self.response.items.get(self.selected)?.clone();
        let selection = CompletionSelection {
            index: self.selected,
            record,
        };
        self.pending = Some(selection.clone());
        self.open = false;
        Some(selection)
    }

    /// Drain one accepted source-completion record.
    pub const fn take_pending(&mut self) -> Option<CompletionSelection> {
        self.pending.take()
    }
}

/// Breaking prerelease protocol revision.
pub const COMPLETION_PROTOCOL_VERSION: u32 = 2;

/// Query the immutable package registry for source completions.
#[must_use]
pub fn completion_response(
    registry: &RegistrySnapshot,
    query: &CompletionQuery,
) -> CompletionResponse {
    CompletionResponse {
        version: COMPLETION_PROTOCOL_VERSION,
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
                applicability_explanation: item.applicability_explanation,
                remediation: item.remediation,
            })
            .collect(),
    }
}

/// Query completions using active imports and a typed source cursor context.
#[must_use]
pub fn contextual_completion_response(
    registry: &RegistrySnapshot,
    program: Option<&Program>,
    context: &SourceCompletionContext,
) -> CompletionResponse {
    completion_response(registry, &context.query(program))
}

fn parameter_kind(kind: &ParameterValueKind) -> String {
    match kind {
        ParameterValueKind::Boolean => "boolean".to_owned(),
        ParameterValueKind::Integer => "integer".to_owned(),
        ParameterValueKind::Text => "text".to_owned(),
        ParameterValueKind::Sort(sort) => format!("sort:{}", sort.as_str()),
    }
}
