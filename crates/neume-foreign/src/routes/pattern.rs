//! Cyclic pattern routes over the existing core pattern owner.
//!
//! This capability is distinct from finite scores. One route focus is a
//! source-ordered set of named, one-cycle annotated patterns. Structural
//! transforms are rejected here and handled by the transform route.

use std::collections::{BTreeMap, BTreeSet};

use neume_core::articulation::EventDecoration;
use neume_core::ticks::{BAR, Meter, Ticks};
use neume_core::{AnnotatedMidiEvent, Composition, Event, Pattern, Section, Voice};
use neume_dsl::ast::{Expr, Program, Span, Stmt};

use crate::bridges::tidal_full::{ChannelKind, TidalConnection, tidal_to_connections};
use crate::bridges::tidal_mini::{midi_pitch_to_pitched_name, midi_pitch_to_sample_name};
use crate::bridges::tidal_mini_full::tidal_mini_to_annotated_pattern;
use crate::views::tidal_view;
use crate::{Language, Registry};

use super::engine_score::SuperColliderScoreCodec;
use super::score::{
    Projection, ScoreComplement, ScoreDocument, ScoreRouteError, ScoreSemanticLens, ScoreSource,
    ScoreTarget, TranslationPolicy,
};

/// Existing core pattern values keyed by stable source identity.
pub type PatternFocus = BTreeMap<String, Pattern<AnnotatedMidiEvent>>;

/// State retained outside cyclic pattern syntax.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternComplement {
    /// Exact source for every visited pattern language.
    pub layouts: BTreeMap<Language, ScoreSource>,
    /// Stable source order, independent from map ordering.
    pub order: Vec<String>,
    /// Native or retained tempo.
    pub bpm: f64,
    /// Per-pattern execution bus.
    pub buses: BTreeMap<String, String>,
    /// Per-pattern MIDI channel.
    pub channels: BTreeMap<String, u8>,
    /// Tidal channel form.
    pub tidal_channels: BTreeMap<String, ChannelKind>,
    /// Tidal source function.
    pub tidal_source_functions: BTreeMap<String, String>,
    /// Cycle span in ticks.
    pub cycle_ticks: Ticks,
}

impl Default for PatternComplement {
    fn default() -> Self {
        Self {
            layouts: BTreeMap::new(),
            order: Vec::new(),
            bpm: 120.0,
            buses: BTreeMap::new(),
            channels: BTreeMap::new(),
            tidal_channels: BTreeMap::new(),
            tidal_source_functions: BTreeMap::new(),
            cycle_ticks: BAR,
        }
    }
}

/// Native pattern source plus typed complement.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternDocument {
    /// Concrete language.
    pub language: Language,
    /// Native carrier.
    pub source: ScoreSource,
    /// State outside the selected cyclic patterns.
    pub complement: PatternComplement,
}

impl PatternDocument {
    /// Construct a textual pattern document.
    #[must_use]
    pub fn text(
        language: Language,
        source: impl Into<String>,
        complement: PatternComplement,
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

/// Partial semantic lens for cyclic patterns.
pub trait PatternSemanticLens {
    /// Project native syntax into named core patterns.
    fn project(
        &self,
        document: &PatternDocument,
    ) -> Result<Projection<PatternFocus, PatternComplement>, ScoreRouteError>;

    /// Replace the selected patterns.
    fn put(
        &self,
        original: &PatternDocument,
        replacement: &Projection<PatternFocus, PatternComplement>,
        policy: TranslationPolicy,
    ) -> Result<PatternDocument, ScoreRouteError>;
}

/// Constructor for one cyclic pattern target.
pub trait PatternTarget {
    /// Target language.
    fn language(&self) -> Language;

    /// Construct native pattern syntax.
    fn create(
        &self,
        focus: &PatternFocus,
        complement: PatternComplement,
        policy: TranslationPolicy,
    ) -> Result<PatternDocument, ScoreRouteError>;
}

/// Native Neume literal-pattern codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct NeumePatternCodec;

/// Full Tidal base-pattern codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct TidalPatternCodec;

/// Tidal Mini single-pattern codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct TidalMiniPatternCodec;

/// Finite SuperCollider pattern-stream codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct SuperColliderPatternCodec;

macro_rules! impl_put {
    ($codec:ty) => {
        fn put(
            &self,
            original: &PatternDocument,
            replacement: &Projection<PatternFocus, PatternComplement>,
            policy: TranslationPolicy,
        ) -> Result<PatternDocument, ScoreRouteError> {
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

impl PatternSemanticLens for NeumePatternCodec {
    fn project(
        &self,
        document: &PatternDocument,
    ) -> Result<Projection<PatternFocus, PatternComplement>, ScoreRouteError> {
        ensure_language(document, Language::Neume)?;
        let source = document.text_source()?;
        let program = neume_dsl::parse(source).map_err(|error| syntax(Language::Neume, error))?;
        let mut focus = PatternFocus::new();
        let mut complement = document.complement.clone();
        complement.order.clear();
        for statement in &program.statements {
            match statement {
                Stmt::Directive { name, value, .. } if name == "@bpm" => {
                    complement.bpm = number(value).ok_or_else(|| {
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
                            "cyclic pattern route currently requires 4/4",
                        ));
                    }
                }
                Stmt::VoiceDecl {
                    name, bus, body, ..
                } => {
                    let Expr::MiniString { source } = body else {
                        return Err(unsupported_source(
                            Language::Neume,
                            "pattern route requires literal mini-pattern voices without transforms",
                        ));
                    };
                    if focus.contains_key(name) {
                        return Err(unsupported_source(Language::Neume, "duplicate voice name"));
                    }
                    let mut pattern = parse_mini(source)?;
                    pattern.name.clone_from(name);
                    complement.order.push(name.clone());
                    complement.buses.insert(name.clone(), bus.clone());
                    complement.channels.insert(
                        name.clone(),
                        pattern
                            .events()
                            .first()
                            .map_or(0, |event| event.event.channel()),
                    );
                    focus.insert(name.clone(), pattern);
                }
                _ => {
                    return Err(unsupported_source(
                        Language::Neume,
                        "program statements outside literal cyclic patterns belong to another route",
                    ));
                }
            }
        }
        require_nonempty(Language::Neume, &focus)?;
        complement.cycle_ticks = BAR;
        complement
            .layouts
            .insert(Language::Neume, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!(NeumePatternCodec);
}

impl PatternTarget for NeumePatternCodec {
    fn language(&self) -> Language {
        Language::Neume
    }

    fn create(
        &self,
        focus: &PatternFocus,
        mut complement: PatternComplement,
        _policy: TranslationPolicy,
    ) -> Result<PatternDocument, ScoreRouteError> {
        require_nonempty(Language::Neume, focus)?;
        if let Some(retained) = retained_pattern(self, focus, &complement) {
            return Ok(retained);
        }
        let mut statements = vec![Stmt::Directive {
            span: Span::default(),
            name: "@bpm".into(),
            value: number_expr(complement.bpm),
        }];
        for name in ordered_names(focus, &complement) {
            let pattern = &focus[&name];
            let bus = complement
                .buses
                .get(&name)
                .cloned()
                .unwrap_or_else(|| "synth".into());
            let mini = pattern_to_mini(pattern, &bus)?;
            statements.push(Stmt::VoiceDecl {
                span: Span::default(),
                name,
                bus,
                body: Expr::MiniString { source: mini },
            });
        }
        let source = neume_dsl::unparse(&Program { statements });
        complement
            .layouts
            .insert(Language::Neume, ScoreSource::text(source.clone()));
        let document = PatternDocument::text(Language::Neume, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

impl PatternSemanticLens for TidalPatternCodec {
    fn project(
        &self,
        document: &PatternDocument,
    ) -> Result<Projection<PatternFocus, PatternComplement>, ScoreRouteError> {
        ensure_language(document, Language::Tidal)?;
        let source = document.text_source()?;
        let connections = tidal_to_connections(source.as_bytes())
            .map_err(|error| syntax(Language::Tidal, error))?;
        let mut focus = PatternFocus::new();
        let mut complement = document.complement.clone();
        if let Some(bpm) = tidal_view::extract_bpm(source) {
            complement.bpm = bpm;
        }
        complement.order.clear();
        for connection in connections {
            if !connection.transforms.is_empty() || !connection.controls.is_empty() {
                return Err(unsupported_source(
                    Language::Tidal,
                    "Tidal transforms and controls belong to the transform route",
                ));
            }
            let name = connection_name(&connection.channel_kind);
            let mut pattern = connection.pattern;
            pattern.name.clone_from(&name);
            if focus.insert(name.clone(), pattern).is_some() {
                return Err(unsupported_source(
                    Language::Tidal,
                    "duplicate connection name",
                ));
            }
            complement.order.push(name.clone());
            complement.buses.insert(name.clone(), "drums".into());
            complement
                .tidal_channels
                .insert(name.clone(), connection.channel_kind);
            complement
                .tidal_source_functions
                .insert(name, connection.source_fn);
        }
        require_nonempty(Language::Tidal, &focus)?;
        complement.cycle_ticks = BAR;
        complement
            .layouts
            .insert(Language::Tidal, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!(TidalPatternCodec);
}

impl PatternTarget for TidalPatternCodec {
    fn language(&self) -> Language {
        Language::Tidal
    }

    fn create(
        &self,
        focus: &PatternFocus,
        mut complement: PatternComplement,
        _policy: TranslationPolicy,
    ) -> Result<PatternDocument, ScoreRouteError> {
        require_nonempty(Language::Tidal, focus)?;
        if let Some(retained) = retained_pattern(self, focus, &complement) {
            return Ok(retained);
        }
        let connections = ordered_names(focus, &complement)
            .into_iter()
            .map(|name| {
                let bus = complement
                    .buses
                    .get(&name)
                    .cloned()
                    .unwrap_or_else(|| "drums".into());
                let mini_source = pattern_to_mini(&focus[&name], &bus)?;
                let channel_kind = complement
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
                    pattern: focus[&name].clone(),
                    source_fn: complement
                        .tidal_source_functions
                        .get(&name)
                        .cloned()
                        .unwrap_or_else(|| "s".into()),
                    mini_source,
                    transforms: Vec::new(),
                    controls: BTreeMap::new(),
                })
            })
            .collect::<Result<Vec<_>, ScoreRouteError>>()?;
        let source = tidal_view::emit_connections(Some(complement.bpm), &connections)
            .map_err(|error| syntax(Language::Tidal, error))?;
        complement
            .layouts
            .insert(Language::Tidal, ScoreSource::text(source.clone()));
        let document = PatternDocument::text(Language::Tidal, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

impl PatternSemanticLens for TidalMiniPatternCodec {
    fn project(
        &self,
        document: &PatternDocument,
    ) -> Result<Projection<PatternFocus, PatternComplement>, ScoreRouteError> {
        ensure_language(document, Language::TidalMini)?;
        let mut pattern = parse_mini(document.text_source()?)?;
        let mut complement = document.complement.clone();
        let name = complement
            .order
            .first()
            .cloned()
            .unwrap_or_else(|| "pattern".into());
        pattern.name.clone_from(&name);
        complement.order = vec![name.clone()];
        complement.buses.insert(name.clone(), "drums".into());
        complement.cycle_ticks = BAR;
        complement
            .layouts
            .insert(Language::TidalMini, document.source.clone());
        Ok(Projection {
            focus: BTreeMap::from([(name, pattern)]),
            complement,
        })
    }

    impl_put!(TidalMiniPatternCodec);
}

impl PatternTarget for TidalMiniPatternCodec {
    fn language(&self) -> Language {
        Language::TidalMini
    }

    fn create(
        &self,
        focus: &PatternFocus,
        mut complement: PatternComplement,
        _policy: TranslationPolicy,
    ) -> Result<PatternDocument, ScoreRouteError> {
        if focus.len() != 1 {
            return Err(unsupported_focus(
                Language::TidalMini,
                "polyphony",
                "Tidal Mini document owns exactly one pattern",
            ));
        }
        if let Some(retained) = retained_pattern(self, focus, &complement) {
            return Ok(retained);
        }
        let (name, pattern) = focus.first_key_value().expect("length checked");
        let bus = complement.buses.get(name).map_or("drums", String::as_str);
        let source = pattern_to_mini(pattern, bus)?;
        complement
            .layouts
            .insert(Language::TidalMini, ScoreSource::text(source.clone()));
        let document = PatternDocument::text(Language::TidalMini, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

impl PatternSemanticLens for SuperColliderPatternCodec {
    fn project(
        &self,
        document: &PatternDocument,
    ) -> Result<Projection<PatternFocus, PatternComplement>, ScoreRouteError> {
        ensure_language(document, Language::SuperCollider)?;
        let mut score_complement = ScoreComplement {
            layouts: document.complement.layouts.clone(),
            voice_buses: document.complement.buses.clone(),
            voice_channels: document.complement.channels.clone(),
            ..ScoreComplement::default()
        };
        score_complement
            .retained_meters
            .insert(Language::SuperCollider, Meter::standard());
        let score = ScoreDocument {
            language: Language::SuperCollider,
            source: document.source.clone(),
            complement: score_complement,
        };
        let projection = SuperColliderScoreCodec.project(&score)?;
        if projection.focus.sections[0].duration_ticks != BAR {
            return Err(unsupported_source(
                Language::SuperCollider,
                "cyclic pattern route requires exactly one 4/4 cycle",
            ));
        }
        let mut complement = document.complement.clone();
        complement.bpm = projection.focus.bpm;
        complement.cycle_ticks = BAR;
        complement.order.clear();
        let mut focus = PatternFocus::new();
        for voice in &projection.focus.sections[0].voices {
            complement.order.push(voice.name.clone());
            complement.buses.insert(
                voice.name.clone(),
                projection
                    .complement
                    .voice_buses
                    .get(&voice.name)
                    .cloned()
                    .unwrap_or_else(|| "synth".into()),
            );
            complement
                .channels
                .insert(voice.name.clone(), voice.channel);
            let mut pattern = voice.pattern.clone();
            pattern.name.clone_from(&voice.name);
            focus.insert(voice.name.clone(), pattern);
        }
        complement
            .layouts
            .insert(Language::SuperCollider, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!(SuperColliderPatternCodec);
}

impl PatternTarget for SuperColliderPatternCodec {
    fn language(&self) -> Language {
        Language::SuperCollider
    }

    fn create(
        &self,
        focus: &PatternFocus,
        mut complement: PatternComplement,
        policy: TranslationPolicy,
    ) -> Result<PatternDocument, ScoreRouteError> {
        require_nonempty(Language::SuperCollider, focus)?;
        if let Some(retained) = retained_pattern(self, focus, &complement) {
            return Ok(retained);
        }
        let voices = ordered_names(focus, &complement)
            .into_iter()
            .map(|name| {
                let channel = complement.channels.get(&name).copied().unwrap_or(0);
                Voice::new(name.clone(), focus[&name].clone(), channel, "pattern")
            })
            .collect();
        let composition = Composition::new(
            "patterns",
            complement.bpm,
            Meter::standard(),
            vec![Section::new("cycle", 0, BAR, voices)],
        );
        let score_complement = ScoreComplement {
            layouts: complement.layouts.clone(),
            voice_buses: complement.buses.clone(),
            voice_channels: complement.channels.clone(),
            ..ScoreComplement::default()
        };
        let score = SuperColliderScoreCodec.create(&composition, score_complement, policy)?;
        complement
            .layouts
            .insert(Language::SuperCollider, score.source.clone());
        let document = PatternDocument {
            language: Language::SuperCollider,
            source: score.source,
            complement,
        };
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

/// One registered cyclic pattern codec.
#[derive(Clone, Copy, Debug)]
pub enum PatternCodec {
    /// Neume literal patterns.
    Neume(NeumePatternCodec),
    /// Full Tidal base patterns.
    Tidal(TidalPatternCodec),
    /// Tidal Mini single pattern.
    TidalMini(TidalMiniPatternCodec),
    /// Finite SuperCollider streams.
    SuperCollider(SuperColliderPatternCodec),
}

/// Select a cyclic pattern codec.
#[must_use]
pub fn pattern_codec(language: Language) -> Option<PatternCodec> {
    match language {
        Language::Neume => Some(PatternCodec::Neume(NeumePatternCodec)),
        Language::Tidal => Some(PatternCodec::Tidal(TidalPatternCodec)),
        Language::TidalMini => Some(PatternCodec::TidalMini(TidalMiniPatternCodec)),
        Language::SuperCollider => Some(PatternCodec::SuperCollider(SuperColliderPatternCodec)),
        Language::Lilypond
        | Language::Abc
        | Language::Csound
        | Language::MusicXml
        | Language::Smf
        | Language::Scl => None,
    }
}

impl PatternSemanticLens for PatternCodec {
    fn project(
        &self,
        document: &PatternDocument,
    ) -> Result<Projection<PatternFocus, PatternComplement>, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.project(document),
            Self::Tidal(codec) => codec.project(document),
            Self::TidalMini(codec) => codec.project(document),
            Self::SuperCollider(codec) => codec.project(document),
        }
    }

    fn put(
        &self,
        original: &PatternDocument,
        replacement: &Projection<PatternFocus, PatternComplement>,
        policy: TranslationPolicy,
    ) -> Result<PatternDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.put(original, replacement, policy),
            Self::Tidal(codec) => codec.put(original, replacement, policy),
            Self::TidalMini(codec) => codec.put(original, replacement, policy),
            Self::SuperCollider(codec) => codec.put(original, replacement, policy),
        }
    }
}

impl PatternTarget for PatternCodec {
    fn language(&self) -> Language {
        match self {
            Self::Neume(codec) => codec.language(),
            Self::Tidal(codec) => codec.language(),
            Self::TidalMini(codec) => codec.language(),
            Self::SuperCollider(codec) => codec.language(),
        }
    }

    fn create(
        &self,
        focus: &PatternFocus,
        complement: PatternComplement,
        policy: TranslationPolicy,
    ) -> Result<PatternDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.create(focus, complement, policy),
            Self::Tidal(codec) => codec.create(focus, complement, policy),
            Self::TidalMini(codec) => codec.create(focus, complement, policy),
            Self::SuperCollider(codec) => codec.create(focus, complement, policy),
        }
    }
}

/// Translate between languages sharing the cyclic pattern capability.
pub fn translate_pattern(
    source: &PatternDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<PatternDocument, ScoreRouteError> {
    let source_codec = pattern_codec(source.language).ok_or(ScoreRouteError::UnsupportedRoute {
        language: source.language,
        capability: "cyclic pattern",
    })?;
    let target_codec = pattern_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: "cyclic pattern",
    })?;
    let projection = source_codec.project(source)?;
    target_codec.create(&projection.focus, projection.complement, policy)
}

pub(crate) fn parse_mini(source: &str) -> Result<Pattern<AnnotatedMidiEvent>, ScoreRouteError> {
    let schema = Registry::global()
        .parse(
            Language::TidalMini,
            source.as_bytes(),
            "pattern-route.tidal",
        )
        .map_err(|error| syntax(Language::TidalMini, error))?;
    tidal_mini_to_annotated_pattern(&schema).map_err(|error| syntax(Language::TidalMini, error))
}

pub(crate) fn pattern_to_mini(
    pattern: &Pattern<AnnotatedMidiEvent>,
    bus: &str,
) -> Result<String, ScoreRouteError> {
    if pattern.events().is_empty() {
        return Ok("~".into());
    }
    let grid = pattern
        .events()
        .iter()
        .map(Event::duration_ticks)
        .min()
        .unwrap_or(BAR);
    if grid <= 0 || BAR % grid != 0 || BAR / grid > 4096 {
        return Err(unsupported_focus(
            Language::Neume,
            "timing.grid",
            "mini-pattern construction requires a positive bounded cycle grid",
        ));
    }
    let mut slots = BTreeMap::new();
    for event in pattern.events() {
        if event.start_tick() < 0
            || event.end_tick() > BAR
            || event.start_tick() % grid != 0
            || event.duration_ticks() != grid
            || slots.insert(event.start_tick() / grid, event).is_some()
            || event.decoration != EventDecoration::default()
            || !event.bends.is_empty()
            || event.source_span.is_some()
        {
            return Err(unsupported_focus(
                Language::Neume,
                "pattern.event",
                "mini-pattern construction requires undecorated nonoverlapping uniform-grid events",
            ));
        }
    }
    let percussion = is_percussive(bus);
    Ok((0..BAR / grid)
        .map(|slot| {
            slots.get(&slot).map_or_else(
                || "~".into(),
                |event| {
                    event.sample.as_ref().map_or_else(
                        || {
                            if percussion {
                                let sample = midi_pitch_to_sample_name(
                                    event.event.pitch(),
                                    event.event.channel(),
                                );
                                if sample == "?" {
                                    midi_pitch_to_pitched_name(event.event.pitch())
                                } else {
                                    sample.into()
                                }
                            } else {
                                midi_pitch_to_pitched_name(event.event.pitch())
                            }
                        },
                        |sample| match sample.index {
                            Some(index) => format!("{}:{index}", sample.name),
                            None => sample.name.clone(),
                        },
                    )
                },
            )
        })
        .collect::<Vec<_>>()
        .join(" "))
}

fn retained_pattern<C: PatternSemanticLens + PatternTarget>(
    codec: &C,
    focus: &PatternFocus,
    complement: &PatternComplement,
) -> Option<PatternDocument> {
    let source = complement.layouts.get(&codec.language())?.clone();
    let document = PatternDocument {
        language: codec.language(),
        source,
        complement: complement.clone(),
    };
    codec
        .project(&document)
        .is_ok_and(|projection| projection.focus == *focus)
        .then_some(document)
}

fn ensure_constructor_projection<C: PatternSemanticLens>(
    codec: &C,
    document: &PatternDocument,
    focus: &PatternFocus,
) -> Result<(), ScoreRouteError> {
    if codec.project(document)?.focus == *focus {
        Ok(())
    } else {
        Err(unsupported_focus(
            document.language,
            "constructor",
            "target grammar cannot represent this pattern exactly",
        ))
    }
}

pub(crate) fn ordered_names(focus: &PatternFocus, complement: &PatternComplement) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut names = Vec::with_capacity(focus.len());
    for name in &complement.order {
        if focus.contains_key(name) && seen.insert(name.clone()) {
            names.push(name.clone());
        }
    }
    for name in focus.keys() {
        if seen.insert(name.clone()) {
            names.push(name.clone());
        }
    }
    names
}

fn number(expression: &Expr) -> Option<f64> {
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

fn is_percussive(bus: &str) -> bool {
    let bus = bus.to_ascii_lowercase();
    bus.contains("drum") || bus.contains("perc") || bus.contains("beat") || bus.contains("kit")
}

fn ensure_language(document: &PatternDocument, expected: Language) -> Result<(), ScoreRouteError> {
    if document.language == expected {
        Ok(())
    } else {
        Err(ScoreRouteError::WrongLanguage {
            expected,
            actual: document.language,
        })
    }
}

fn require_nonempty(language: Language, focus: &PatternFocus) -> Result<(), ScoreRouteError> {
    if focus.is_empty() {
        Err(unsupported_focus(
            language,
            "patterns",
            "cyclic pattern route requires at least one pattern",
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
