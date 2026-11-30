//! Capability-indexed document translation registry.
//!
//! Route selection probes the current native document against each semantic
//! capability. A target is exposed only when both projection and target
//! construction succeed under the requested loss policy.

use std::collections::BTreeSet;

use neume_transform::TransformExpression;
use serde::{Deserialize, Serialize};

use crate::Language;

use super::automation::{
    AutomationComplement, AutomationDocument, AutomationSemanticLens, AutomationTarget,
    automation_codec,
};
use super::harmony::{
    HarmonyComplement, HarmonyDocument, HarmonySemanticLens, HarmonyTarget, harmony_codec,
};
use super::pattern::{
    PatternComplement, PatternDocument, PatternSemanticLens, PatternTarget, pattern_codec,
};
use super::registry_score::{score_codec, translate_score};
use super::routing::{
    RoutingComplement, RoutingDocument, RoutingSemanticLens, RoutingTarget, routing_codec,
};
use super::score::{
    ScoreComplement, ScoreDocument, ScoreRouteError, ScoreSource, TranslationPolicy,
    TranslationResult,
};
use super::transform::{
    TransformComplement, TransformDocument, TransformSemanticLens, TransformTarget, transform_codec,
};
use super::tuning::{
    TuningComplement, TuningDocument, TuningSemanticLens, TuningTarget, tuning_codec,
};

/// One semantic route capability.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteCapability {
    /// Finite annotated score.
    Score,
    /// One-cycle named patterns.
    Pattern,
    /// Typed structural pattern transforms.
    Transform,
    /// Tuning intervals and reference state.
    Tuning,
    /// Typed bus routing and voice attachments.
    Routing,
    /// Parameter automation indexed by native addresses.
    Automation,
    /// Explicit spelling-aware tonal harmony.
    Harmony,
}

impl RouteCapability {
    /// Canonical exhaustive capability order.
    pub const ALL: [Self; 7] = [
        Self::Score,
        Self::Pattern,
        Self::Transform,
        Self::Tuning,
        Self::Routing,
        Self::Automation,
        Self::Harmony,
    ];

    /// Return every registered semantic capability.
    #[must_use]
    pub const fn all() -> [Self; 7] {
        Self::ALL
    }

    /// Stable user-facing capability name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Score => "annotated score",
            Self::Pattern => "cyclic pattern",
            Self::Transform => "structural transform",
            Self::Tuning => "tuning",
            Self::Routing => "typed routing",
            Self::Automation => "parameter automation",
            Self::Harmony => "spelling-aware harmony",
        }
    }
}

/// Native source before a semantic route has been selected.
#[derive(Clone, Debug, PartialEq)]
pub struct ForeignDocument {
    /// Concrete source language.
    pub language: Language,
    /// Native text or binary carrier.
    pub source: ScoreSource,
}

impl ForeignDocument {
    /// Construct a textual native document.
    #[must_use]
    pub fn text(language: Language, source: impl Into<String>) -> Self {
        Self {
            language,
            source: ScoreSource::text(source),
        }
    }

    /// Construct a binary native document.
    #[must_use]
    pub fn binary(language: Language, source: impl Into<Vec<u8>>) -> Self {
        Self {
            language,
            source: ScoreSource::binary(source),
        }
    }
}

/// A successfully constructed target document retaining its typed route.
#[derive(Clone, Debug, PartialEq)]
pub enum RoutedDocument {
    /// Score route with target-specific translation plan.
    Score(Box<TranslationResult>),
    /// Cyclic pattern route.
    Pattern(PatternDocument),
    /// Structural transform route.
    Transform(TransformDocument),
    /// Tuning route.
    Tuning(TuningDocument),
    /// Typed routing route.
    Routing(RoutingDocument),
    /// Parameter automation route.
    Automation(AutomationDocument),
    /// Explicit tonal harmony route.
    Harmony(HarmonyDocument),
}

impl RoutedDocument {
    /// Route capability selected for this document.
    #[must_use]
    pub const fn capability(&self) -> RouteCapability {
        match self {
            Self::Score(_) => RouteCapability::Score,
            Self::Pattern(_) => RouteCapability::Pattern,
            Self::Transform(_) => RouteCapability::Transform,
            Self::Tuning(_) => RouteCapability::Tuning,
            Self::Routing(_) => RouteCapability::Routing,
            Self::Automation(_) => RouteCapability::Automation,
            Self::Harmony(_) => RouteCapability::Harmony,
        }
    }

    /// Concrete target language.
    #[must_use]
    pub const fn language(&self) -> Language {
        match self {
            Self::Score(result) => result.document.language,
            Self::Pattern(document) => document.language,
            Self::Transform(document) => document.language,
            Self::Tuning(document) => document.language,
            Self::Routing(document) => document.language,
            Self::Automation(document) => document.language,
            Self::Harmony(document) => document.language,
        }
    }

    /// Native target carrier.
    #[must_use]
    pub const fn source(&self) -> &ScoreSource {
        match self {
            Self::Score(result) => &result.document.source,
            Self::Pattern(document) => &document.source,
            Self::Transform(document) => &document.source,
            Self::Tuning(document) => &document.source,
            Self::Routing(document) => &document.source,
            Self::Automation(document) => &document.source,
            Self::Harmony(document) => &document.source,
        }
    }

    /// Replace the concrete carrier after an editor mutation while retaining
    /// the route complement.
    pub fn replace_source(&mut self, source: ScoreSource) {
        match self {
            Self::Score(result) => result.document.source = source,
            Self::Pattern(document) => document.source = source,
            Self::Transform(document) => document.source = source,
            Self::Tuning(document) => document.source = source,
            Self::Routing(document) => document.source = source,
            Self::Automation(document) => document.source = source,
            Self::Harmony(document) => document.source = source,
        }
    }
}

/// One valid capability route for the current document and target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteDescriptor {
    /// Semantic capability.
    pub capability: RouteCapability,
    /// Concrete target language.
    pub target: Language,
}

/// Return every route that can faithfully construct a target from the current
/// document.
#[must_use]
pub fn available_document_routes(
    document: &ForeignDocument,
    policy: TranslationPolicy,
) -> Vec<RouteDescriptor> {
    let mut routes = Vec::new();
    for target in Language::all() {
        for capability in RouteCapability::all() {
            if translate_with_capability(document, target, capability, policy)
                .is_ok_and(|routed| route_is_semantically_selected(capability, &routed))
            {
                routes.push(RouteDescriptor { capability, target });
            }
        }
    }
    routes
}

/// Return unique target languages valid for the current document.
#[must_use]
pub fn available_document_targets(
    document: &ForeignDocument,
    policy: TranslationPolicy,
) -> Vec<Language> {
    available_document_routes(document, policy)
        .into_iter()
        .map(|route| route.target)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Translate when exactly one semantic route can construct the target.
///
/// Documents with several valid capabilities return an ambiguity diagnostic
/// so the caller can select a route explicitly.
pub fn translate_document(
    document: &ForeignDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    let descriptors = available_document_routes(document, policy)
        .into_iter()
        .filter(|route| route.target == target)
        .collect::<Vec<_>>();
    if descriptors.len() > 1 {
        return Err(ScoreRouteError::AmbiguousRoute {
            source_language: document.language,
            target,
            capabilities: descriptors
                .iter()
                .map(|route| route.capability.name())
                .collect(),
        });
    }
    if let Some(descriptor) = descriptors.first() {
        return translate_with_capability(document, target, descriptor.capability, policy);
    }
    Err(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: "valid translation for this document",
    })
}

/// Translate through one explicitly selected semantic capability.
pub fn translate_with_capability(
    document: &ForeignDocument,
    target: Language,
    capability: RouteCapability,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    match capability {
        RouteCapability::Score => translate_score_document(document, target, policy),
        RouteCapability::Pattern => translate_pattern_document(document, target, policy),
        RouteCapability::Transform => translate_transform_document(document, target, policy),
        RouteCapability::Tuning => translate_tuning_document(document, target, policy),
        RouteCapability::Routing => translate_routing_document(document, target, policy),
        RouteCapability::Automation => translate_automation_document(document, target, policy),
        RouteCapability::Harmony => translate_harmony_document(document, target, policy),
    }
}

/// Translate an already routed document while preserving its typed
/// complement. This is the stateful editor path.
pub fn translate_routed_document(
    document: &RoutedDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    match document {
        RoutedDocument::Score(result) => translate_score(&result.document, target, policy)
            .map(Box::new)
            .map(RoutedDocument::Score),
        RoutedDocument::Pattern(document) => {
            let source =
                pattern_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
                    language: document.language,
                    capability: RouteCapability::Pattern.name(),
                })?;
            let target_codec = pattern_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
                language: target,
                capability: RouteCapability::Pattern.name(),
            })?;
            let projection = source.project(document)?;
            target_codec
                .create(&projection.focus, projection.complement, policy)
                .map(RoutedDocument::Pattern)
        }
        RoutedDocument::Transform(document) => {
            let source =
                transform_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
                    language: document.language,
                    capability: RouteCapability::Transform.name(),
                })?;
            let target_codec =
                transform_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
                    language: target,
                    capability: RouteCapability::Transform.name(),
                })?;
            let projection = source.project(document)?;
            target_codec
                .create(&projection.focus, projection.complement, policy)
                .map(RoutedDocument::Transform)
        }
        RoutedDocument::Tuning(document) => {
            let source =
                tuning_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
                    language: document.language,
                    capability: RouteCapability::Tuning.name(),
                })?;
            let target_codec = tuning_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
                language: target,
                capability: RouteCapability::Tuning.name(),
            })?;
            let projection = source.project(document)?;
            target_codec
                .create(&projection.focus, projection.complement, policy)
                .map(RoutedDocument::Tuning)
        }
        RoutedDocument::Routing(document) => {
            let source =
                routing_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
                    language: document.language,
                    capability: RouteCapability::Routing.name(),
                })?;
            let target_codec = routing_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
                language: target,
                capability: RouteCapability::Routing.name(),
            })?;
            let projection = source.project(document)?;
            target_codec
                .create(&projection.focus, projection.complement, policy)
                .map(RoutedDocument::Routing)
        }
        RoutedDocument::Automation(document) => {
            let source =
                automation_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
                    language: document.language,
                    capability: RouteCapability::Automation.name(),
                })?;
            let target_codec =
                automation_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
                    language: target,
                    capability: RouteCapability::Automation.name(),
                })?;
            let projection = source.project(document)?;
            target_codec
                .create(&projection.focus, projection.complement, policy)
                .map(RoutedDocument::Automation)
        }
        RoutedDocument::Harmony(document) => {
            let source =
                harmony_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
                    language: document.language,
                    capability: RouteCapability::Harmony.name(),
                })?;
            let target_codec = harmony_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
                language: target,
                capability: RouteCapability::Harmony.name(),
            })?;
            let projection = source.project(document)?;
            target_codec
                .create(&projection.focus, projection.complement, policy)
                .map(RoutedDocument::Harmony)
        }
    }
}

fn translate_score_document(
    document: &ForeignDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    score_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
        language: document.language,
        capability: RouteCapability::Score.name(),
    })?;
    score_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: RouteCapability::Score.name(),
    })?;
    let source = ScoreDocument {
        language: document.language,
        source: document.source.clone(),
        complement: ScoreComplement::default(),
    };
    translate_score(&source, target, policy)
        .map(Box::new)
        .map(RoutedDocument::Score)
}

fn translate_pattern_document(
    document: &ForeignDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    let source_codec =
        pattern_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
            language: document.language,
            capability: RouteCapability::Pattern.name(),
        })?;
    let target_codec = pattern_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: RouteCapability::Pattern.name(),
    })?;
    let source = PatternDocument {
        language: document.language,
        source: document.source.clone(),
        complement: PatternComplement::default(),
    };
    let projection = source_codec.project(&source)?;
    target_codec
        .create(&projection.focus, projection.complement, policy)
        .map(RoutedDocument::Pattern)
}

fn translate_transform_document(
    document: &ForeignDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    let source_codec =
        transform_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
            language: document.language,
            capability: RouteCapability::Transform.name(),
        })?;
    let target_codec = transform_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: RouteCapability::Transform.name(),
    })?;
    let source = TransformDocument {
        language: document.language,
        source: document.source.clone(),
        complement: TransformComplement::default(),
    };
    let projection = source_codec.project(&source)?;
    target_codec
        .create(&projection.focus, projection.complement, policy)
        .map(RoutedDocument::Transform)
}

fn translate_tuning_document(
    document: &ForeignDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    let source_codec =
        tuning_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
            language: document.language,
            capability: RouteCapability::Tuning.name(),
        })?;
    let target_codec = tuning_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: RouteCapability::Tuning.name(),
    })?;
    let source = TuningDocument {
        language: document.language,
        source: document.source.clone(),
        complement: TuningComplement::default(),
    };
    let projection = source_codec.project(&source)?;
    target_codec
        .create(&projection.focus, projection.complement, policy)
        .map(RoutedDocument::Tuning)
}

fn translate_routing_document(
    document: &ForeignDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    let source_codec =
        routing_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
            language: document.language,
            capability: RouteCapability::Routing.name(),
        })?;
    let target_codec = routing_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: RouteCapability::Routing.name(),
    })?;
    let source = RoutingDocument {
        language: document.language,
        source: document.source.clone(),
        complement: RoutingComplement::default(),
    };
    let projection = source_codec.project(&source)?;
    target_codec
        .create(&projection.focus, projection.complement, policy)
        .map(RoutedDocument::Routing)
}

fn translate_automation_document(
    document: &ForeignDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    let source_codec =
        automation_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
            language: document.language,
            capability: RouteCapability::Automation.name(),
        })?;
    let target_codec = automation_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: RouteCapability::Automation.name(),
    })?;
    let source = AutomationDocument {
        language: document.language,
        source: document.source.clone(),
        complement: AutomationComplement::default(),
    };
    let projection = source_codec.project(&source)?;
    target_codec
        .create(&projection.focus, projection.complement, policy)
        .map(RoutedDocument::Automation)
}

fn translate_harmony_document(
    document: &ForeignDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<RoutedDocument, ScoreRouteError> {
    let source_codec =
        harmony_codec(document.language).ok_or(ScoreRouteError::UnsupportedRoute {
            language: document.language,
            capability: RouteCapability::Harmony.name(),
        })?;
    let target_codec = harmony_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: RouteCapability::Harmony.name(),
    })?;
    let source = HarmonyDocument {
        language: document.language,
        source: document.source.clone(),
        complement: HarmonyComplement::default(),
    };
    let projection = source_codec.project(&source)?;
    target_codec
        .create(&projection.focus, projection.complement, policy)
        .map(RoutedDocument::Harmony)
}

fn has_nonidentity_transform(document: &RoutedDocument) -> bool {
    let RoutedDocument::Transform(document) = document else {
        return false;
    };
    transform_codec(document.language).is_some_and(|codec| {
        codec.project(document).is_ok_and(|projection| {
            projection
                .focus
                .values()
                .any(|term| !matches!(term.expression(), TransformExpression::Identity))
        })
    })
}

fn route_is_semantically_selected(capability: RouteCapability, document: &RoutedDocument) -> bool {
    capability != RouteCapability::Transform || has_nonidentity_transform(document)
}
