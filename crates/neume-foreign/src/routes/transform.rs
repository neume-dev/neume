//! Structural transform routes over the existing typed transform owner.
//!
//! The focus is a named map of [`neume_transform::TransformTerm`] values.
//! Base patterns and concrete layout remain in the typed complement. This
//! keeps pattern data and transform declarations in their established owners.

use std::collections::{BTreeMap, BTreeSet};

use neume_dsl::ast::{Expr, Program, Span, Stmt};
use neume_structure::{
    ExtensionField, ExtensionKey, ExtensionPayload, ExtensionValue, ModelContextRequirements,
    ModelRef, PackageRef, TheoryRef, TuningRatio,
};
use neume_transform::{
    TransformClass, TransformExpression, TransformName, TransformProfile, TransformSignature,
    TransformSort, TransformSortName, TransformSortRef, TransformTerm,
};

use crate::Language;
use crate::bridges::tidal_full::{
    ChannelKind, PatternTransform, TidalConnection, tidal_to_connections,
};
use crate::views::tidal_view;

use super::pattern::{
    PatternComplement, PatternDocument, PatternFocus, PatternSemanticLens, PatternTarget,
    SuperColliderPatternCodec, ordered_names, parse_mini, pattern_to_mini,
};
use super::score::{Projection, ScoreRouteError, ScoreSource, TranslationPolicy};

/// Typed structural transform term for each stable pattern identity.
pub type TransformFocus = BTreeMap<String, TransformTerm>;

/// Base patterns and native state outside the selected transforms.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransformComplement {
    /// Base cyclic patterns.
    pub patterns: PatternFocus,
    /// Pattern-route complement, including retained native layouts.
    pub pattern: PatternComplement,
}

/// Concrete transformed-pattern document plus its complement.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformDocument {
    /// Concrete language.
    pub language: Language,
    /// Native source carrier.
    pub source: ScoreSource,
    /// Base patterns and retained concrete state.
    pub complement: TransformComplement,
}

impl TransformDocument {
    /// Construct a textual transformed-pattern document.
    #[must_use]
    pub fn text(
        language: Language,
        source: impl Into<String>,
        complement: TransformComplement,
    ) -> Self {
        Self {
            language,
            source: ScoreSource::text(source),
            complement,
        }
    }

    fn text_source(&self) -> Result<&str, ScoreRouteError> {
        self.source.as_text().ok_or(ScoreRouteError::WrongCarrier {
            language: self.language,
            expected: "text",
            actual: "binary",
        })
    }
}

/// Partial semantic lens for structural transforms.
pub trait TransformSemanticLens {
    /// Project native syntax into typed transform terms.
    fn project(
        &self,
        document: &TransformDocument,
    ) -> Result<Projection<TransformFocus, TransformComplement>, ScoreRouteError>;

    /// Replace the selected transform terms.
    fn put(
        &self,
        original: &TransformDocument,
        replacement: &Projection<TransformFocus, TransformComplement>,
        policy: TranslationPolicy,
    ) -> Result<TransformDocument, ScoreRouteError>;
}

/// Constructor for one transformed-pattern target.
pub trait TransformTarget {
    /// Target language.
    fn language(&self) -> Language;

    /// Construct native syntax from typed terms and base patterns.
    fn create(
        &self,
        focus: &TransformFocus,
        complement: TransformComplement,
        policy: TranslationPolicy,
    ) -> Result<TransformDocument, ScoreRouteError>;
}

/// Neume pipe-transform codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct NeumeTransformCodec;

/// Tidal structural-transform codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct TidalTransformCodec;

/// Identity-only finite SuperCollider transform codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct SuperColliderTransformCodec;

macro_rules! impl_put {
    () => {
        fn put(
            &self,
            original: &TransformDocument,
            replacement: &Projection<TransformFocus, TransformComplement>,
            policy: TranslationPolicy,
        ) -> Result<TransformDocument, ScoreRouteError> {
            let current = self.project(original)?;
            if current.focus == replacement.focus {
                let mut document = original.clone();
                document.complement = replacement.complement.clone();
                document
                    .complement
                    .pattern
                    .layouts
                    .insert(self.language(), original.source.clone());
                return Ok(document);
            }
            self.create(&replacement.focus, replacement.complement.clone(), policy)
        }
    };
}

impl TransformSemanticLens for NeumeTransformCodec {
    fn project(
        &self,
        document: &TransformDocument,
    ) -> Result<Projection<TransformFocus, TransformComplement>, ScoreRouteError> {
        ensure_language(document, Language::Neume)?;
        let program = neume_dsl::parse(document.text_source()?)
            .map_err(|error| syntax(Language::Neume, error))?;
        let mut complement = document.complement.clone();
        complement.pattern.order.clear();
        complement.patterns.clear();
        let mut focus = TransformFocus::new();
        for statement in &program.statements {
            match statement {
                Stmt::Directive { name, value, .. } if name == "@bpm" => {
                    complement.pattern.bpm = expr_number(value).ok_or_else(|| {
                        unsupported_source(Language::Neume, "@bpm must be numeric")
                    })?;
                }
                Stmt::Directive { name, .. } if matches!(name.as_str(), "@title" | "@ppq") => {}
                Stmt::Directive { name, value, .. } if name == "@meter" => {
                    if !matches!(
                        value,
                        Expr::Fraction {
                            numerator: 4,
                            denominator: 4
                        }
                    ) {
                        return Err(unsupported_source(
                            Language::Neume,
                            "transform route currently requires 4/4",
                        ));
                    }
                }
                Stmt::VoiceDecl {
                    name, bus, body, ..
                } => {
                    let mut transforms = Vec::new();
                    let base = flatten_neume_pipe(body, &mut transforms)?;
                    let Expr::MiniString { source } = base else {
                        return Err(unsupported_source(
                            Language::Neume,
                            "transform route requires a literal mini-pattern base",
                        ));
                    };
                    let mut pattern = parse_mini(source)?;
                    pattern.name.clone_from(name);
                    if complement.patterns.insert(name.clone(), pattern).is_some() {
                        return Err(unsupported_source(Language::Neume, "duplicate voice name"));
                    }
                    complement.pattern.order.push(name.clone());
                    complement.pattern.buses.insert(name.clone(), bus.clone());
                    focus.insert(name.clone(), transforms_to_term(&transforms)?);
                }
                _ => {
                    return Err(unsupported_source(
                        Language::Neume,
                        "statements outside transformed cyclic patterns belong to another route",
                    ));
                }
            }
        }
        require_matching(Language::Neume, &focus, &complement.patterns)?;
        complement
            .pattern
            .layouts
            .insert(Language::Neume, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!();
}

impl TransformTarget for NeumeTransformCodec {
    fn language(&self) -> Language {
        Language::Neume
    }

    fn create(
        &self,
        focus: &TransformFocus,
        mut complement: TransformComplement,
        _policy: TranslationPolicy,
    ) -> Result<TransformDocument, ScoreRouteError> {
        require_matching(Language::Neume, focus, &complement.patterns)?;
        if let Some(document) = retained(self, focus, &complement) {
            return Ok(document);
        }
        let mut statements = vec![Stmt::Directive {
            span: Span::default(),
            name: "@bpm".into(),
            value: number_expr(complement.pattern.bpm),
        }];
        for name in ordered_names(&complement.patterns, &complement.pattern) {
            let bus = complement
                .pattern
                .buses
                .get(&name)
                .cloned()
                .unwrap_or_else(|| "synth".into());
            let mini = pattern_to_mini(&complement.patterns[&name], &bus)?;
            let mut body = Expr::MiniString { source: mini };
            for transform in term_to_transforms(&focus[&name])? {
                body = Expr::Pipe {
                    span: Span::default(),
                    left: Box::new(body),
                    right: Box::new(transform_to_neume_expr(&transform)),
                };
            }
            statements.push(Stmt::VoiceDecl {
                span: Span::default(),
                name,
                bus,
                body,
            });
        }
        let source = neume_dsl::unparse(&Program { statements });
        complement
            .pattern
            .layouts
            .insert(Language::Neume, ScoreSource::text(source.clone()));
        let document = TransformDocument::text(Language::Neume, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

impl TransformSemanticLens for TidalTransformCodec {
    fn project(
        &self,
        document: &TransformDocument,
    ) -> Result<Projection<TransformFocus, TransformComplement>, ScoreRouteError> {
        ensure_language(document, Language::Tidal)?;
        let connections = tidal_to_connections(document.text_source()?.as_bytes())
            .map_err(|error| syntax(Language::Tidal, error))?;
        let mut complement = document.complement.clone();
        if let Some(bpm) = tidal_view::extract_bpm(document.text_source()?) {
            complement.pattern.bpm = bpm;
        }
        complement.pattern.order.clear();
        complement.patterns.clear();
        let mut focus = TransformFocus::new();
        for connection in connections {
            if !connection.controls.is_empty() {
                return Err(unsupported_source(
                    Language::Tidal,
                    "target controls are not structural pattern transforms",
                ));
            }
            let name = connection_name(&connection.channel_kind);
            let mut pattern = connection.pattern;
            pattern.name.clone_from(&name);
            if complement.patterns.insert(name.clone(), pattern).is_some() {
                return Err(unsupported_source(
                    Language::Tidal,
                    "duplicate connection name",
                ));
            }
            complement.pattern.order.push(name.clone());
            complement
                .pattern
                .buses
                .insert(name.clone(), "drums".into());
            complement
                .pattern
                .tidal_channels
                .insert(name.clone(), connection.channel_kind);
            complement
                .pattern
                .tidal_source_functions
                .insert(name.clone(), connection.source_fn);
            focus.insert(name, transforms_to_term(&connection.transforms)?);
        }
        require_matching(Language::Tidal, &focus, &complement.patterns)?;
        complement
            .pattern
            .layouts
            .insert(Language::Tidal, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!();
}

impl TransformTarget for TidalTransformCodec {
    fn language(&self) -> Language {
        Language::Tidal
    }

    fn create(
        &self,
        focus: &TransformFocus,
        mut complement: TransformComplement,
        _policy: TranslationPolicy,
    ) -> Result<TransformDocument, ScoreRouteError> {
        require_matching(Language::Tidal, focus, &complement.patterns)?;
        if let Some(document) = retained(self, focus, &complement) {
            return Ok(document);
        }
        let connections = ordered_names(&complement.patterns, &complement.pattern)
            .into_iter()
            .map(|name| {
                let bus = complement
                    .pattern
                    .buses
                    .get(&name)
                    .map_or("drums", String::as_str);
                let channel_kind = complement
                    .pattern
                    .tidal_channels
                    .get(&name)
                    .cloned()
                    .unwrap_or_else(|| ChannelKind::PName(name.clone()));
                let channel = match &channel_kind {
                    ChannelKind::Dn(value) => value.clone(),
                    ChannelKind::PName(value) => format!("p {value}"),
                };
                Ok(TidalConnection {
                    channel,
                    channel_kind,
                    pattern: complement.patterns[&name].clone(),
                    source_fn: complement
                        .pattern
                        .tidal_source_functions
                        .get(&name)
                        .cloned()
                        .unwrap_or_else(|| "s".into()),
                    mini_source: pattern_to_mini(&complement.patterns[&name], bus)?,
                    transforms: term_to_transforms(&focus[&name])?,
                    controls: BTreeMap::new(),
                })
            })
            .collect::<Result<Vec<_>, ScoreRouteError>>()?;
        let source = tidal_view::emit_connections(Some(complement.pattern.bpm), &connections)
            .map_err(|error| syntax(Language::Tidal, error))?;
        complement
            .pattern
            .layouts
            .insert(Language::Tidal, ScoreSource::text(source.clone()));
        let document = TransformDocument::text(Language::Tidal, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

impl TransformSemanticLens for SuperColliderTransformCodec {
    fn project(
        &self,
        document: &TransformDocument,
    ) -> Result<Projection<TransformFocus, TransformComplement>, ScoreRouteError> {
        ensure_language(document, Language::SuperCollider)?;
        let pattern_document = PatternDocument {
            language: document.language,
            source: document.source.clone(),
            complement: document.complement.pattern.clone(),
        };
        let projection = SuperColliderPatternCodec.project(&pattern_document)?;
        let focus = projection
            .focus
            .keys()
            .map(|name| (name.clone(), TransformTerm::identity(pattern_sort())))
            .collect();
        Ok(Projection {
            focus,
            complement: TransformComplement {
                patterns: projection.focus,
                pattern: projection.complement,
            },
        })
    }

    impl_put!();
}

impl TransformTarget for SuperColliderTransformCodec {
    fn language(&self) -> Language {
        Language::SuperCollider
    }

    fn create(
        &self,
        focus: &TransformFocus,
        complement: TransformComplement,
        policy: TranslationPolicy,
    ) -> Result<TransformDocument, ScoreRouteError> {
        require_matching(Language::SuperCollider, focus, &complement.patterns)?;
        if focus.values().any(|term| !is_identity(term)) {
            return Err(unsupported_focus(
                Language::SuperCollider,
                "transform",
                "finite SuperCollider route supports the identity transform only",
            ));
        }
        let pattern = SuperColliderPatternCodec.create(
            &complement.patterns,
            complement.pattern.clone(),
            policy,
        )?;
        Ok(TransformDocument {
            language: Language::SuperCollider,
            source: pattern.source,
            complement: TransformComplement {
                patterns: complement.patterns,
                pattern: pattern.complement,
            },
        })
    }
}

/// One registered structural transform codec.
#[derive(Clone, Copy, Debug)]
pub enum TransformCodec {
    /// Neume pipe transforms.
    Neume(NeumeTransformCodec),
    /// Tidal structural transforms.
    Tidal(TidalTransformCodec),
    /// Finite SuperCollider identity transform.
    SuperCollider(SuperColliderTransformCodec),
}

/// Select a structural transform codec.
#[must_use]
pub fn transform_codec(language: Language) -> Option<TransformCodec> {
    match language {
        Language::Neume => Some(TransformCodec::Neume(NeumeTransformCodec)),
        Language::Tidal => Some(TransformCodec::Tidal(TidalTransformCodec)),
        Language::SuperCollider => Some(TransformCodec::SuperCollider(SuperColliderTransformCodec)),
        Language::TidalMini
        | Language::Lilypond
        | Language::Abc
        | Language::Csound
        | Language::MusicXml
        | Language::Smf
        | Language::Scl => None,
    }
}

impl TransformSemanticLens for TransformCodec {
    fn project(
        &self,
        document: &TransformDocument,
    ) -> Result<Projection<TransformFocus, TransformComplement>, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.project(document),
            Self::Tidal(codec) => codec.project(document),
            Self::SuperCollider(codec) => codec.project(document),
        }
    }

    fn put(
        &self,
        original: &TransformDocument,
        replacement: &Projection<TransformFocus, TransformComplement>,
        policy: TranslationPolicy,
    ) -> Result<TransformDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.put(original, replacement, policy),
            Self::Tidal(codec) => codec.put(original, replacement, policy),
            Self::SuperCollider(codec) => codec.put(original, replacement, policy),
        }
    }
}

impl TransformTarget for TransformCodec {
    fn language(&self) -> Language {
        match self {
            Self::Neume(codec) => codec.language(),
            Self::Tidal(codec) => codec.language(),
            Self::SuperCollider(codec) => codec.language(),
        }
    }

    fn create(
        &self,
        focus: &TransformFocus,
        complement: TransformComplement,
        policy: TranslationPolicy,
    ) -> Result<TransformDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.create(focus, complement, policy),
            Self::Tidal(codec) => codec.create(focus, complement, policy),
            Self::SuperCollider(codec) => codec.create(focus, complement, policy),
        }
    }
}

/// Translate between languages sharing structural transform capability.
pub fn translate_transform(
    source: &TransformDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<TransformDocument, ScoreRouteError> {
    let source_codec =
        transform_codec(source.language).ok_or(ScoreRouteError::UnsupportedRoute {
            language: source.language,
            capability: "structural transform",
        })?;
    let target_codec = transform_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: "structural transform",
    })?;
    let projection = source_codec.project(source)?;
    target_codec.create(&projection.focus, projection.complement, policy)
}

fn flatten_neume_pipe<'a>(
    expression: &'a Expr,
    transforms: &mut Vec<PatternTransform>,
) -> Result<&'a Expr, ScoreRouteError> {
    if let Expr::Pipe { left, right, .. } = expression {
        let base = flatten_neume_pipe(left, transforms)?;
        transforms.push(neume_expr_to_transform(right)?);
        Ok(base)
    } else {
        Ok(expression)
    }
}

fn neume_expr_to_transform(expression: &Expr) -> Result<PatternTransform, ScoreRouteError> {
    match expression {
        Expr::Identifier { name, .. } if name == "rev" => Ok(PatternTransform::Rev),
        Expr::Identifier { name, .. } if name == "degrade" => Ok(PatternTransform::Degrade),
        Expr::Call {
            func, args, kwargs, ..
        } if kwargs.is_empty() => match (func.as_str(), args.as_slice()) {
            ("fast", [value]) => Ok(PatternTransform::Fast(required_number(value)?)),
            ("slow", [value]) => Ok(PatternTransform::Slow(required_number(value)?)),
            ("ply", [value]) => Ok(PatternTransform::Ply(required_count(value)?)),
            ("chop", [value]) => Ok(PatternTransform::Chop(required_count(value)?)),
            ("striate", [value]) => Ok(PatternTransform::Striate(required_count(value)?)),
            ("degradeBy", [value]) => Ok(PatternTransform::DegradeBy(required_number(value)?)),
            ("every", [period, inner]) => Ok(PatternTransform::Every {
                period: required_count(period)?,
                inner: Box::new(neume_expr_to_transform(inner)?),
            }),
            ("jux", [inner]) => Ok(PatternTransform::Jux(Box::new(neume_expr_to_transform(
                inner,
            )?))),
            ("sometimes", [inner]) => Ok(PatternTransform::Sometimes(Box::new(
                neume_expr_to_transform(inner)?,
            ))),
            ("often", [inner]) => Ok(PatternTransform::Often(Box::new(neume_expr_to_transform(
                inner,
            )?))),
            ("rarely", [inner]) => Ok(PatternTransform::Rarely(Box::new(neume_expr_to_transform(
                inner,
            )?))),
            _ => Err(unsupported_source(
                Language::Neume,
                format!("unsupported structural transform `{func}`"),
            )),
        },
        _ => Err(unsupported_source(
            Language::Neume,
            "pipe right-hand side is not a supported structural transform",
        )),
    }
}

fn transform_to_neume_expr(transform: &PatternTransform) -> Expr {
    match transform {
        PatternTransform::Rev | PatternTransform::Degrade => Expr::Identifier {
            span: Span::default(),
            name: transform_name(transform).into(),
        },
        PatternTransform::Fast(value)
        | PatternTransform::Slow(value)
        | PatternTransform::DegradeBy(value) => {
            call(transform_name(transform), vec![number_expr(*value)])
        }
        PatternTransform::Ply(value)
        | PatternTransform::Chop(value)
        | PatternTransform::Striate(value) => call(
            transform_name(transform),
            vec![number_expr(f64::from(*value))],
        ),
        PatternTransform::Every { period, inner } => call(
            "every",
            vec![
                number_expr(f64::from(*period)),
                transform_to_neume_expr(inner),
            ],
        ),
        PatternTransform::Jux(inner)
        | PatternTransform::Sometimes(inner)
        | PatternTransform::Often(inner)
        | PatternTransform::Rarely(inner) => call(
            transform_name(transform),
            vec![transform_to_neume_expr(inner)],
        ),
        PatternTransform::Unknown { .. } => unreachable!("unknown transforms are rejected"),
    }
}

fn call(func: &str, args: Vec<Expr>) -> Expr {
    Expr::Call {
        span: Span::default(),
        func: func.into(),
        args,
        kwargs: Vec::new(),
    }
}

fn transforms_to_term(transforms: &[PatternTransform]) -> Result<TransformTerm, ScoreRouteError> {
    let terms = transforms
        .iter()
        .map(transform_to_term)
        .collect::<Result<Vec<_>, _>>()?;
    match terms.as_slice() {
        [] => Ok(TransformTerm::identity(pattern_sort())),
        [term] => Ok(term.clone()),
        _ => {
            let signature = TransformSignature::new(
                pattern_sort(),
                pattern_sort(),
                TransformClass::TotalDeterministicPure,
            )
            .with_profile(TransformProfile::join(
                terms.iter().map(|term| term.signature().profile()),
            ));
            TransformTerm::sequential(signature, terms)
                .map_err(|error| unsupported_transform(error.to_string()))
        }
    }
}

fn transform_to_term(transform: &PatternTransform) -> Result<TransformTerm, ScoreRouteError> {
    if matches!(transform, PatternTransform::Unknown { .. }) {
        return Err(unsupported_transform(
            "unknown Tidal transforms have no registered structural meaning",
        ));
    }
    let class = match transform {
        PatternTransform::Degrade
        | PatternTransform::DegradeBy(_)
        | PatternTransform::Sometimes(_)
        | PatternTransform::Often(_)
        | PatternTransform::Rarely(_) => TransformClass::Relational,
        PatternTransform::Jux(_) => TransformClass::Partial,
        _ => TransformClass::TotalDeterministicPure,
    };
    let payload = transform_payload(transform)?;
    TransformTerm::primitive(
        TransformSignature::new(pattern_sort(), pattern_sort(), class),
        TransformName::new(transform_name(transform))
            .map_err(|error| unsupported_transform(error.to_string()))?,
        payload,
        None,
    )
    .map_err(|error| unsupported_transform(error.to_string()))
}

fn term_to_transforms(term: &TransformTerm) -> Result<Vec<PatternTransform>, ScoreRouteError> {
    match term.expression() {
        TransformExpression::Identity => Ok(Vec::new()),
        TransformExpression::Primitive {
            operation,
            arguments,
            ..
        } => Ok(vec![payload_to_transform(operation.as_str(), arguments)?]),
        TransformExpression::Sequential(terms) => {
            let mut transforms = Vec::new();
            for term in terms {
                transforms.extend(term_to_transforms(term)?);
            }
            Ok(transforms)
        }
        _ => Err(unsupported_transform(
            "target route supports identity, primitive, and sequential pattern terms",
        )),
    }
}

fn transform_payload(transform: &PatternTransform) -> Result<ExtensionPayload, ScoreRouteError> {
    let mut fields = Vec::new();
    match transform {
        PatternTransform::Fast(value)
        | PatternTransform::Slow(value)
        | PatternTransform::DegradeBy(value) => fields.push(ExtensionField::new(
            key("value"),
            numeric_extension(*value)?,
        )),
        PatternTransform::Ply(value)
        | PatternTransform::Chop(value)
        | PatternTransform::Striate(value) => fields.push(ExtensionField::new(
            key("value"),
            ExtensionValue::Count(u64::from(*value)),
        )),
        PatternTransform::Every { period, inner } => {
            fields.push(ExtensionField::new(
                key("period"),
                ExtensionValue::Count(u64::from(*period)),
            ));
            fields.push(inner_field(inner)?);
        }
        PatternTransform::Jux(inner)
        | PatternTransform::Sometimes(inner)
        | PatternTransform::Often(inner)
        | PatternTransform::Rarely(inner) => fields.push(inner_field(inner)?),
        PatternTransform::Rev | PatternTransform::Degrade => {}
        PatternTransform::Unknown { .. } => {
            return Err(unsupported_transform("unknown transform"));
        }
    }
    ExtensionPayload::from_fields(fields).map_err(|error| unsupported_transform(error.to_string()))
}

fn inner_field(inner: &PatternTransform) -> Result<ExtensionField, ScoreRouteError> {
    let mut payload = transform_payload(inner)?;
    payload
        .insert(
            key("operation"),
            ExtensionValue::Symbol(key(transform_name(inner))),
        )
        .map_err(|error| unsupported_transform(error.to_string()))?;
    Ok(ExtensionField::new(
        key("inner"),
        ExtensionValue::Record(payload),
    ))
}

fn payload_to_transform(
    operation: &str,
    payload: &ExtensionPayload,
) -> Result<PatternTransform, ScoreRouteError> {
    let value = || required_payload_number(payload, "value");
    let count = || required_payload_count(payload, "value");
    let inner = || nested_transform(payload, "inner");
    match operation {
        "fast" => Ok(PatternTransform::Fast(value()?)),
        "slow" => Ok(PatternTransform::Slow(value()?)),
        "rev" => Ok(PatternTransform::Rev),
        "ply" => Ok(PatternTransform::Ply(count()?)),
        "chop" => Ok(PatternTransform::Chop(count()?)),
        "striate" => Ok(PatternTransform::Striate(count()?)),
        "degrade" => Ok(PatternTransform::Degrade),
        "degradeBy" => Ok(PatternTransform::DegradeBy(value()?)),
        "every" => Ok(PatternTransform::Every {
            period: required_payload_count(payload, "period")?,
            inner: Box::new(inner()?),
        }),
        "jux" => Ok(PatternTransform::Jux(Box::new(inner()?))),
        "sometimes" => Ok(PatternTransform::Sometimes(Box::new(inner()?))),
        "often" => Ok(PatternTransform::Often(Box::new(inner()?))),
        "rarely" => Ok(PatternTransform::Rarely(Box::new(inner()?))),
        _ => Err(unsupported_transform(format!(
            "unregistered transform operation `{operation}`"
        ))),
    }
}

fn nested_transform(
    payload: &ExtensionPayload,
    field: &str,
) -> Result<PatternTransform, ScoreRouteError> {
    let ExtensionValue::Record(inner) = payload
        .get(&key(field))
        .ok_or_else(|| unsupported_transform(format!("missing `{field}`")))?
    else {
        return Err(unsupported_transform(format!("`{field}` must be a record")));
    };
    let ExtensionValue::Symbol(operation) = inner
        .get(&key("operation"))
        .ok_or_else(|| unsupported_transform("nested transform lacks `operation`"))?
    else {
        return Err(unsupported_transform(
            "nested transform `operation` must be a symbol",
        ));
    };
    payload_to_transform(operation.as_str(), inner)
}

fn numeric_extension(value: f64) -> Result<ExtensionValue, ScoreRouteError> {
    if !value.is_finite() || value < 0.0 {
        return Err(unsupported_transform(
            "transform scalars must be finite and nonnegative",
        ));
    }
    if value == 0.0 {
        return Ok(ExtensionValue::Count(0));
    }
    let scale = 1_000_000_000_u64;
    let scaled = (value * scale as f64).round();
    if scaled <= 0.0 || scaled > u64::MAX as f64 {
        return Err(unsupported_transform("transform scalar is out of range"));
    }
    let ratio = TuningRatio::new(scaled as u64, scale)
        .map_err(|error| unsupported_transform(error.to_string()))?;
    Ok(ExtensionValue::Ratio(ratio))
}

fn required_payload_number(
    payload: &ExtensionPayload,
    field: &str,
) -> Result<f64, ScoreRouteError> {
    match payload.get(&key(field)) {
        Some(ExtensionValue::Ratio(value)) => {
            Ok(value.numerator() as f64 / value.denominator() as f64)
        }
        Some(ExtensionValue::Count(value)) => Ok(*value as f64),
        Some(ExtensionValue::Integer(value)) => Ok(*value as f64),
        _ => Err(unsupported_transform(format!(
            "missing numeric transform field `{field}`"
        ))),
    }
}

fn required_payload_count(payload: &ExtensionPayload, field: &str) -> Result<u32, ScoreRouteError> {
    let Some(ExtensionValue::Count(value)) = payload.get(&key(field)) else {
        return Err(unsupported_transform(format!(
            "missing count transform field `{field}`"
        )));
    };
    u32::try_from(*value).map_err(|_| unsupported_transform(format!("`{field}` exceeds u32")))
}

fn pattern_sort() -> TransformSort {
    let theory = TheoryRef::new("neume.pattern", "1").expect("stable theory reference");
    let model = ModelRef::new(
        &theory,
        "neume.pattern.cycle",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("stable model reference");
    TransformSort::atom(TransformSortRef::new(
        PackageRef::new("neume.pattern-transform", "1").expect("stable package reference"),
        &model,
        TransformSortName::new("annotated-midi-pattern").expect("stable transform sort"),
    ))
}

fn transform_name(transform: &PatternTransform) -> &str {
    match transform {
        PatternTransform::Fast(_) => "fast",
        PatternTransform::Slow(_) => "slow",
        PatternTransform::Rev => "rev",
        PatternTransform::Every { .. } => "every",
        PatternTransform::Jux(_) => "jux",
        PatternTransform::Ply(_) => "ply",
        PatternTransform::Chop(_) => "chop",
        PatternTransform::Striate(_) => "striate",
        PatternTransform::Sometimes(_) => "sometimes",
        PatternTransform::Often(_) => "often",
        PatternTransform::Rarely(_) => "rarely",
        PatternTransform::Degrade => "degrade",
        PatternTransform::DegradeBy(_) => "degradeBy",
        PatternTransform::Unknown { name, .. } => name,
    }
}

fn retained<C: TransformSemanticLens + TransformTarget>(
    codec: &C,
    focus: &TransformFocus,
    complement: &TransformComplement,
) -> Option<TransformDocument> {
    let source = complement.pattern.layouts.get(&codec.language())?.clone();
    let document = TransformDocument {
        language: codec.language(),
        source,
        complement: complement.clone(),
    };
    codec
        .project(&document)
        .is_ok_and(|projection| {
            projection.focus == *focus && projection.complement.patterns == complement.patterns
        })
        .then_some(document)
}

fn ensure_constructor_projection<C: TransformSemanticLens>(
    codec: &C,
    document: &TransformDocument,
    focus: &TransformFocus,
) -> Result<(), ScoreRouteError> {
    if codec.project(document)?.focus == *focus {
        Ok(())
    } else {
        Err(unsupported_focus(
            document.language,
            "constructor",
            "target grammar cannot represent these transform terms exactly",
        ))
    }
}

fn is_identity(term: &TransformTerm) -> bool {
    matches!(term.expression(), TransformExpression::Identity)
}

fn require_matching(
    language: Language,
    focus: &TransformFocus,
    patterns: &PatternFocus,
) -> Result<(), ScoreRouteError> {
    let transform_names = focus.keys().collect::<BTreeSet<_>>();
    let pattern_names = patterns.keys().collect::<BTreeSet<_>>();
    if !focus.is_empty() && transform_names == pattern_names {
        Ok(())
    } else {
        Err(unsupported_focus(
            language,
            "identity",
            "every base pattern requires exactly one transform term",
        ))
    }
}

fn required_number(expression: &Expr) -> Result<f64, ScoreRouteError> {
    expr_number(expression)
        .ok_or_else(|| unsupported_source(Language::Neume, "transform argument must be numeric"))
}

fn required_count(expression: &Expr) -> Result<u32, ScoreRouteError> {
    let value = required_number(expression)?;
    if value.fract() != 0.0 || value < 0.0 || value > f64::from(u32::MAX) {
        return Err(unsupported_source(
            Language::Neume,
            "transform count must be a nonnegative u32",
        ));
    }
    Ok(value as u32)
}

fn expr_number(expression: &Expr) -> Option<f64> {
    match expression {
        Expr::Number { value, .. } => Some(*value),
        _ => None,
    }
}

fn number_expr(value: f64) -> Expr {
    Expr::Number {
        value,
        is_float: value.fract() != 0.0,
        unit: String::new(),
    }
}

fn connection_name(channel: &ChannelKind) -> String {
    match channel {
        ChannelKind::Dn(name) | ChannelKind::PName(name) => name.clone(),
    }
}

fn key(value: &str) -> ExtensionKey {
    ExtensionKey::new(value).expect("built-in transform key is valid")
}

fn ensure_language(
    document: &TransformDocument,
    expected: Language,
) -> Result<(), ScoreRouteError> {
    if document.language == expected {
        Ok(())
    } else {
        Err(ScoreRouteError::WrongLanguage {
            expected,
            actual: document.language,
        })
    }
}

fn syntax(language: Language, error: impl std::fmt::Display) -> ScoreRouteError {
    ScoreRouteError::Syntax {
        language,
        detail: error.to_string(),
    }
}

fn unsupported_transform(detail: impl Into<String>) -> ScoreRouteError {
    unsupported_focus(Language::Tidal, "transform", detail)
}

fn unsupported_source(language: Language, detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::UnsupportedSource {
        language,
        detail: detail.into(),
    }
}

fn unsupported_focus(
    language: Language,
    field: impl Into<String>,
    detail: impl Into<String>,
) -> ScoreRouteError {
    ScoreRouteError::UnsupportedFocus {
        language,
        field: field.into(),
        detail: detail.into(),
    }
}
