//! Parameter-automation routes over [`neume_effect::ParamAutomation`].
//!
//! This route deliberately does not introduce a universal automation AST.
//! Native parameter addresses index the existing effect value, while native
//! program structure stays in typed complements. Neume currently contributes
//! unitless scalar `param` mappings. Tidal contributes numeric control mini
//! patterns over one cycle. Constructs whose semantics cannot be recovered by
//! those existing owners are rejected.

use std::collections::{BTreeMap, BTreeSet};

use neume_core::ticks::BAR;
use neume_dsl::ast::{Expr, Program, Span, Stmt};
use neume_effect::ParamAutomation;

use crate::Language;
use crate::bridges::tidal_controls::control_to_param_automation_named;
use crate::bridges::tidal_full::{
    ChannelKind, TidalConnection, connections_to_tidal_source, tidal_to_connections,
};
use crate::views::tidal_view;

use super::score::{Projection, ScoreRouteError, ScoreSource, TranslationPolicy};

/// Typed native owner of an automated parameter.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutomationOwner {
    /// A declared Neume bus, instrument, or send host.
    NeumeHost(String),
    /// A Tidal connection carrying a SuperDirt event control.
    TidalConnection(String),
}

impl AutomationOwner {
    /// Borrow the native owner identity without erasing its address semantics.
    #[must_use]
    pub fn native_name(&self) -> &str {
        match self {
            Self::NeumeHost(name) | Self::TidalConnection(name) => name,
        }
    }
}

/// Stable native address of one automated parameter.
///
/// The address is only an index. [`ParamAutomation`] remains the semantic
/// owner of every value in the route focus.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationAddress {
    /// Typed native host or connection identity.
    pub owner: AutomationOwner,
    /// Native parameter or control name.
    pub parameter: String,
}

impl AutomationAddress {
    /// Construct an address in the declared Neume host space.
    #[must_use]
    pub fn neume_host(owner: impl Into<String>, parameter: impl Into<String>) -> Self {
        Self {
            owner: AutomationOwner::NeumeHost(owner.into()),
            parameter: parameter.into(),
        }
    }

    /// Construct an address in the Tidal connection-control space.
    #[must_use]
    pub fn tidal_connection(owner: impl Into<String>, parameter: impl Into<String>) -> Self {
        Self {
            owner: AutomationOwner::TidalConnection(owner.into()),
            parameter: parameter.into(),
        }
    }
}

/// Existing parameter-automation values keyed by stable native identity.
pub type AutomationFocus = BTreeMap<AutomationAddress, ParamAutomation>;

/// State retained outside the selected automation syntax.
#[derive(Clone, Debug, Default)]
pub struct AutomationComplement {
    /// Exact source for every visited automation language.
    pub layouts: BTreeMap<Language, ScoreSource>,
    /// Neume statements that are not parameter mappings.
    pub neume_program: Option<Program>,
    /// Tidal connections with their selected control maps removed.
    pub tidal_connections: Vec<TidalConnection>,
    /// Native Tidal tempo, retained independently of control automation.
    pub tidal_bpm: Option<f64>,
}

impl PartialEq for AutomationComplement {
    fn eq(&self, other: &Self) -> bool {
        self.layouts == other.layouts
            && self.neume_program == other.neume_program
            && connections_to_tidal_source(&self.tidal_connections)
                == connections_to_tidal_source(&other.tidal_connections)
            && self.tidal_bpm == other.tidal_bpm
    }
}

/// Native automation source plus its typed complement.
#[derive(Clone, Debug, PartialEq)]
pub struct AutomationDocument {
    /// Concrete source language.
    pub language: Language,
    /// Native text carrier.
    pub source: ScoreSource,
    /// State outside the selected parameter automations.
    pub complement: AutomationComplement,
}

impl AutomationDocument {
    /// Construct a textual automation document.
    #[must_use]
    pub fn text(
        language: Language,
        source: impl Into<String>,
        complement: AutomationComplement,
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

/// Partial semantic lens for parameter automation.
pub trait AutomationSemanticLens {
    /// Project native syntax into existing parameter-automation values.
    fn project(
        &self,
        document: &AutomationDocument,
    ) -> Result<Projection<AutomationFocus, AutomationComplement>, ScoreRouteError>;

    /// Replace the selected parameter automations.
    fn put(
        &self,
        original: &AutomationDocument,
        replacement: &Projection<AutomationFocus, AutomationComplement>,
        policy: TranslationPolicy,
    ) -> Result<AutomationDocument, ScoreRouteError>;
}

/// Constructor for one native automation target.
pub trait AutomationTarget {
    /// Target language.
    fn language(&self) -> Language;

    /// Construct native automation syntax without discarding unsupported state.
    fn create(
        &self,
        focus: &AutomationFocus,
        complement: AutomationComplement,
        policy: TranslationPolicy,
    ) -> Result<AutomationDocument, ScoreRouteError>;
}

/// Neume scalar parameter-mapping codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct NeumeAutomationCodec;

/// Tidal numeric control-pattern codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct TidalAutomationCodec;

macro_rules! impl_put {
    ($codec:ty) => {
        fn put(
            &self,
            original: &AutomationDocument,
            replacement: &Projection<AutomationFocus, AutomationComplement>,
            policy: TranslationPolicy,
        ) -> Result<AutomationDocument, ScoreRouteError> {
            let current = self.project(original)?;
            if current.focus == replacement.focus {
                let mut document = original.clone();
                document.complement = replacement.complement.clone();
                document
                    .complement
                    .layouts
                    .insert(self.language(), original.source.clone());
                return Ok(document);
            }
            self.create(&replacement.focus, replacement.complement.clone(), policy)
        }
    };
}

impl AutomationSemanticLens for NeumeAutomationCodec {
    fn project(
        &self,
        document: &AutomationDocument,
    ) -> Result<Projection<AutomationFocus, AutomationComplement>, ScoreRouteError> {
        ensure_language(document, Language::Neume)?;
        let program = neume_dsl::parse(document.text_source()?)
            .map_err(|error| syntax(Language::Neume, error))?;
        let mut focus = AutomationFocus::new();
        let mut retained = Vec::new();
        for statement in program.statements {
            match statement {
                Stmt::ParamMapping {
                    host, param, expr, ..
                } => {
                    let value = scalar_param(&expr).ok_or_else(|| {
                        unsupported_source(
                            Language::Neume,
                            "automation route accepts only finite unitless numeric param mappings",
                        )
                    })?;
                    let address = AutomationAddress::neume_host(host, param);
                    if focus
                        .insert(address, ParamAutomation::empty().with_ambient(value))
                        .is_some()
                    {
                        return Err(unsupported_source(
                            Language::Neume,
                            "duplicate parameter address",
                        ));
                    }
                }
                statement => retained.push(statement),
            }
        }
        require_nonempty(Language::Neume, &focus)?;
        let retained_program = Program {
            statements: retained,
        };
        let declared_hosts = declared_neume_hosts(&retained_program);
        if let Some(address) = focus.keys().find(|address| match &address.owner {
            AutomationOwner::NeumeHost(owner) => !declared_hosts.contains(owner.as_str()),
            AutomationOwner::TidalConnection(_) => true,
        }) {
            return Err(unsupported_source(
                Language::Neume,
                format!(
                    "parameter host `{}` is not a declared bus, instrument, or send",
                    address.owner.native_name()
                ),
            ));
        }
        let mut complement = document.complement.clone();
        complement.neume_program = Some(retained_program);
        complement
            .layouts
            .insert(Language::Neume, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!(NeumeAutomationCodec);
}

impl AutomationTarget for NeumeAutomationCodec {
    fn language(&self) -> Language {
        Language::Neume
    }

    fn create(
        &self,
        focus: &AutomationFocus,
        mut complement: AutomationComplement,
        _policy: TranslationPolicy,
    ) -> Result<AutomationDocument, ScoreRouteError> {
        require_nonempty(Language::Neume, focus)?;
        if let Some(retained) = retained_automation(self, focus, &complement) {
            return Ok(retained);
        }
        let mut program = complement.neume_program.clone().unwrap_or_default();
        if program
            .statements
            .iter()
            .any(|statement| matches!(statement, Stmt::ParamMapping { .. }))
        {
            return Err(unsupported_focus(
                Language::Neume,
                "complement.neume_program",
                "retained program must not contain selected param mappings",
            ));
        }
        let declared_hosts = declared_neume_hosts(&program);
        for (address, automation) in focus {
            let AutomationOwner::NeumeHost(owner) = &address.owner else {
                return Err(unsupported_focus(
                    Language::Neume,
                    format!("{}.{}", address.owner.native_name(), address.parameter),
                    "Tidal connection controls and Neume parameter hosts require an explicit typed address lens; matching strings are not equivalent",
                ));
            };
            if !declared_hosts.contains(owner.as_str()) {
                return Err(unsupported_focus(
                    Language::Neume,
                    format!("{}.{}", owner, address.parameter),
                    "Neume param mappings require a declared bus, instrument, or send host; no address mapping may be inferred from a foreign connection",
                ));
            }
            let value = constant_value(automation).ok_or_else(|| {
                unsupported_focus(
                    Language::Neume,
                    format!("{}.{}", owner, address.parameter),
                    "Neume automation construction currently supports only finite constants",
                )
            })?;
            program.statements.push(Stmt::ParamMapping {
                span: Span::default(),
                host: owner.clone(),
                param: address.parameter.clone(),
                expr: number_expr(value),
            });
        }
        let source = neume_dsl::unparse(&program);
        complement.neume_program = Some(Program {
            statements: program
                .statements
                .iter()
                .filter(|statement| !matches!(statement, Stmt::ParamMapping { .. }))
                .cloned()
                .collect(),
        });
        complement
            .layouts
            .insert(Language::Neume, ScoreSource::text(source.clone()));
        let document = AutomationDocument::text(Language::Neume, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

impl AutomationSemanticLens for TidalAutomationCodec {
    fn project(
        &self,
        document: &AutomationDocument,
    ) -> Result<Projection<AutomationFocus, AutomationComplement>, ScoreRouteError> {
        ensure_language(document, Language::Tidal)?;
        let source = document.text_source()?;
        let connections = tidal_to_connections(source.as_bytes())
            .map_err(|error| syntax(Language::Tidal, error))?;
        if connections.is_empty() {
            return Err(unsupported_source(
                Language::Tidal,
                "automation route requires at least one Tidal connection",
            ));
        }
        let mut owners = BTreeSet::new();
        let mut focus = AutomationFocus::new();
        let mut carriers = Vec::with_capacity(connections.len());
        for mut connection in connections {
            let owner = connection_name(&connection.channel_kind);
            if !owners.insert(owner.clone()) {
                return Err(unsupported_source(
                    Language::Tidal,
                    "duplicate connection identity",
                ));
            }
            let controls = std::mem::take(&mut connection.controls);
            for (name, mini) in controls {
                if name == "vowel" {
                    return Err(unsupported_source(
                        Language::Tidal,
                        "vowel controls have a symbolic domain not owned by ParamAutomation<f64>",
                    ));
                }
                let automation = control_to_param_automation_named(&name, &mini, BAR)
                    .map_err(|error| unsupported_source(Language::Tidal, error.to_string()))?;
                if automation.segments().is_empty() {
                    return Err(unsupported_source(
                        Language::Tidal,
                        format!("control `{name}` has no numeric events"),
                    ));
                }
                let automation = canonicalize_tidal_constant(automation);
                if !finite_automation(&automation) {
                    return Err(unsupported_source(
                        Language::Tidal,
                        format!("control `{name}` contains a non-finite value"),
                    ));
                }
                let address = AutomationAddress::tidal_connection(owner.clone(), name);
                if focus.insert(address, automation).is_some() {
                    return Err(unsupported_source(
                        Language::Tidal,
                        "duplicate control address",
                    ));
                }
            }
            carriers.push(connection);
        }
        require_nonempty(Language::Tidal, &focus)?;
        let mut complement = document.complement.clone();
        complement.tidal_connections = carriers;
        complement.tidal_bpm = tidal_view::extract_bpm(source);
        complement
            .layouts
            .insert(Language::Tidal, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!(TidalAutomationCodec);
}

impl AutomationTarget for TidalAutomationCodec {
    fn language(&self) -> Language {
        Language::Tidal
    }

    fn create(
        &self,
        focus: &AutomationFocus,
        mut complement: AutomationComplement,
        _policy: TranslationPolicy,
    ) -> Result<AutomationDocument, ScoreRouteError> {
        require_nonempty(Language::Tidal, focus)?;
        if let Some(retained) = retained_automation(self, focus, &complement) {
            return Ok(retained);
        }
        if complement.tidal_connections.is_empty() {
            return Err(unsupported_focus(
                Language::Tidal,
                "connection",
                "Tidal controls require an existing typed base-pattern connection carrier",
            ));
        }
        let mut owners = BTreeMap::new();
        for (index, connection) in complement.tidal_connections.iter().enumerate() {
            if !connection.controls.is_empty() {
                return Err(unsupported_focus(
                    Language::Tidal,
                    "complement.tidal_connections",
                    "retained Tidal connections must not contain selected controls",
                ));
            }
            let owner = connection_name(&connection.channel_kind);
            if owners.insert(owner, index).is_some() {
                return Err(unsupported_focus(
                    Language::Tidal,
                    "connection.identity",
                    "retained Tidal connection identities must be unique",
                ));
            }
        }
        let mut connections = complement.tidal_connections.clone();
        for (address, automation) in focus {
            let AutomationOwner::TidalConnection(owner) = &address.owner else {
                return Err(unsupported_focus(
                    Language::Tidal,
                    format!("{}.{}", address.owner.native_name(), address.parameter),
                    "Neume parameter hosts and Tidal connection controls require an explicit typed address lens; matching strings are not equivalent",
                ));
            };
            let Some(index) = owners.get(owner).copied() else {
                return Err(unsupported_focus(
                    Language::Tidal,
                    format!("{}.{}", owner, address.parameter),
                    "automation cannot invent a Tidal base-pattern connection",
                ));
            };
            if address.parameter == "vowel" {
                return Err(unsupported_focus(
                    Language::Tidal,
                    format!("{}.{}", owner, address.parameter),
                    "symbolic vowel controls cannot be reconstructed from ParamAutomation<f64>",
                ));
            }
            let mini = automation_to_tidal_mini(automation).ok_or_else(|| {
                unsupported_focus(
                    Language::Tidal,
                    format!("{}.{}", owner, address.parameter),
                    "Tidal construction requires a finite constant or a contiguous uniform one-cycle partition",
                )
            })?;
            connections[index]
                .controls
                .insert(address.parameter.clone(), mini);
        }
        let source = tidal_view::emit_connections(complement.tidal_bpm, &connections)
            .map_err(|error| syntax(Language::Tidal, error))?;
        complement.tidal_connections = connections
            .iter()
            .cloned()
            .map(|mut connection| {
                connection.controls.clear();
                connection
            })
            .collect();
        complement
            .layouts
            .insert(Language::Tidal, ScoreSource::text(source.clone()));
        let document = AutomationDocument::text(Language::Tidal, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

/// One registered parameter-automation codec.
#[derive(Clone, Copy, Debug)]
pub enum AutomationCodec {
    /// Neume scalar parameter mappings.
    Neume(NeumeAutomationCodec),
    /// Tidal numeric control patterns.
    Tidal(TidalAutomationCodec),
}

/// Select a parameter-automation codec.
#[must_use]
pub fn automation_codec(language: Language) -> Option<AutomationCodec> {
    match language {
        Language::Neume => Some(AutomationCodec::Neume(NeumeAutomationCodec)),
        Language::Tidal => Some(AutomationCodec::Tidal(TidalAutomationCodec)),
        Language::Lilypond
        | Language::Abc
        | Language::SuperCollider
        | Language::Csound
        | Language::TidalMini
        | Language::MusicXml
        | Language::Smf
        | Language::Scl => None,
    }
}

impl AutomationSemanticLens for AutomationCodec {
    fn project(
        &self,
        document: &AutomationDocument,
    ) -> Result<Projection<AutomationFocus, AutomationComplement>, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.project(document),
            Self::Tidal(codec) => codec.project(document),
        }
    }

    fn put(
        &self,
        original: &AutomationDocument,
        replacement: &Projection<AutomationFocus, AutomationComplement>,
        policy: TranslationPolicy,
    ) -> Result<AutomationDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.put(original, replacement, policy),
            Self::Tidal(codec) => codec.put(original, replacement, policy),
        }
    }
}

impl AutomationTarget for AutomationCodec {
    fn language(&self) -> Language {
        match self {
            Self::Neume(codec) => codec.language(),
            Self::Tidal(codec) => codec.language(),
        }
    }

    fn create(
        &self,
        focus: &AutomationFocus,
        complement: AutomationComplement,
        policy: TranslationPolicy,
    ) -> Result<AutomationDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.create(focus, complement, policy),
            Self::Tidal(codec) => codec.create(focus, complement, policy),
        }
    }
}

/// Translate between languages sharing parameter-automation semantics.
pub fn translate_automation(
    source: &AutomationDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<AutomationDocument, ScoreRouteError> {
    let source_codec =
        automation_codec(source.language).ok_or(ScoreRouteError::UnsupportedRoute {
            language: source.language,
            capability: "automation",
        })?;
    let target_codec = automation_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: "automation",
    })?;
    let projection = source_codec.project(source)?;
    target_codec.create(&projection.focus, projection.complement, policy)
}

fn retained_automation<C: AutomationSemanticLens + AutomationTarget>(
    codec: &C,
    focus: &AutomationFocus,
    complement: &AutomationComplement,
) -> Option<AutomationDocument> {
    let source = complement.layouts.get(&codec.language())?.clone();
    let document = AutomationDocument {
        language: codec.language(),
        source,
        complement: complement.clone(),
    };
    codec
        .project(&document)
        .is_ok_and(|projection| projection.focus == *focus)
        .then_some(document)
}

fn ensure_constructor_projection<C: AutomationSemanticLens>(
    codec: &C,
    document: &AutomationDocument,
    focus: &AutomationFocus,
) -> Result<(), ScoreRouteError> {
    if codec.project(document)?.focus == *focus {
        Ok(())
    } else {
        Err(unsupported_focus(
            document.language,
            "constructor",
            "target grammar cannot represent this automation exactly",
        ))
    }
}

fn scalar_param(expression: &Expr) -> Option<f64> {
    match expression {
        Expr::Number { value, unit, .. } if unit.is_empty() && value.is_finite() => Some(*value),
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

fn declared_neume_hosts(program: &Program) -> BTreeSet<String> {
    program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Stmt::BusDecl { name, .. }
            | Stmt::InstrumentDecl { name, .. }
            | Stmt::SendDecl { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

fn constant_value(automation: &ParamAutomation) -> Option<f64> {
    (automation.segments().is_empty() && automation.ambient().is_finite())
        .then_some(automation.ambient())
}

fn finite_automation(automation: &ParamAutomation) -> bool {
    automation.ambient().is_finite()
        && automation
            .segments()
            .iter()
            .all(|segment| segment.value.is_finite())
}

fn canonicalize_tidal_constant(automation: ParamAutomation) -> ParamAutomation {
    match automation.segments() {
        [segment] if segment.range.start == 0 && segment.range.end == BAR => {
            ParamAutomation::empty().with_ambient(segment.value)
        }
        _ => automation,
    }
}

fn automation_to_tidal_mini(automation: &ParamAutomation) -> Option<String> {
    if let Some(value) = constant_value(automation) {
        return Some(format_number(value));
    }
    let segments = automation.segments();
    let first = segments.first()?;
    let width = first.range.length();
    if width <= 0
        || automation.ambient() != 0.0
        || first.range.start != 0
        || segments.last()?.range.end != BAR
        || segments.iter().any(|segment| {
            segment.range.length() != width || segment.value.is_nan() || !segment.value.is_finite()
        })
        || segments
            .windows(2)
            .any(|pair| pair[0].range.end != pair[1].range.start)
    {
        return None;
    }
    Some(
        segments
            .iter()
            .map(|segment| format_number(segment.value))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn format_number(value: f64) -> String {
    if value == 0.0 {
        "0".into()
    } else {
        value.to_string()
    }
}

fn connection_name(channel: &ChannelKind) -> String {
    match channel {
        ChannelKind::Dn(name) | ChannelKind::PName(name) => name.clone(),
    }
}

fn ensure_language(
    document: &AutomationDocument,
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

fn require_nonempty(language: Language, focus: &AutomationFocus) -> Result<(), ScoreRouteError> {
    if focus.is_empty() {
        Err(unsupported_source(
            language,
            "automation route requires at least one selected parameter",
        ))
    } else {
        Ok(())
    }
}

fn syntax(language: Language, error: impl std::fmt::Display) -> ScoreRouteError {
    ScoreRouteError::Syntax {
        language,
        detail: error.to_string(),
    }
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
