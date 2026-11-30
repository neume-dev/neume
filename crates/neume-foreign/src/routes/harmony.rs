//! Spelling-aware harmony routes over [`neume_tonal::TonalChord`].
//!
//! The route selects only explicitly authored harmony. A bounded Neume value
//! list of direct `chord_symbol` calls and structural MusicXML `<harmony>`
//! elements share an ordered collection of existing tonal-package chords.
//! Coincident notes are never inspected or reinterpreted as harmony.

use std::collections::BTreeMap;

use neume_dsl::ast::{Expr, PackageUse, Program, Span, Stmt};
use neume_structure::EntityId;
use neume_tonal::{ChordSymbol, TonalChord, TonalSonority};

use crate::Language;
use crate::bridges::{
    NotationHarmony, NotationVoice, StructuralMusicXmlProjection, emit_structural_musicxml,
    parse_structural_musicxml,
};

use super::score::{Projection, ScoreRouteError, ScoreSource, TranslationPolicy};

const MAX_HARMONY_CHORDS: usize = 4096;
const TONAL_PACKAGE: [&str; 4] = ["org", "neume", "tonal", "western"];

/// Ordered spelling-aware tonal chords.
pub type HarmonyFocus = Vec<TonalChord>;

/// One Neume source-order position with selected chord values removed.
#[derive(Clone, Debug, PartialEq)]
pub enum NeumeHarmonyItem {
    /// Statement outside the selected direct chord list.
    Retained(Box<Stmt>),
    /// Selected value declaration position, retaining only its binding name.
    ChordList {
        /// Native value binding name.
        name: String,
    },
}

/// MusicXML harmony identity and timing without a duplicated chord value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicXmlHarmonySlot {
    /// Stable harmony entity identity.
    pub entity: EntityId,
    /// Stable owning voice identity.
    pub voice: EntityId,
    /// Native onset in MusicXML divisions.
    pub onset: i64,
}

/// MusicXML structure required to place selected chords without inference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicXmlHarmonySkeleton {
    /// Divisions per quarter note.
    pub divisions: u32,
    /// Existing structural voices in authored order.
    pub voices: Vec<NotationVoice>,
    /// Harmony positions in authored order, with chord values removed.
    pub slots: Vec<MusicXmlHarmonySlot>,
}

/// State retained outside the selected ordered chord values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HarmonyComplement {
    /// Exact source for every visited harmony language.
    pub layouts: BTreeMap<Language, ScoreSource>,
    /// Ordered Neume AST skeleton with the chord list removed.
    pub neume_items: Vec<NeumeHarmonyItem>,
    /// MusicXML identity, voice, timing, and divisions without chord values.
    pub musicxml: Option<MusicXmlHarmonySkeleton>,
}

/// Native harmony source plus its typed complement.
#[derive(Clone, Debug, PartialEq)]
pub struct HarmonyDocument {
    /// Concrete source language.
    pub language: Language,
    /// Native text carrier.
    pub source: ScoreSource,
    /// State outside the selected chord collection.
    pub complement: HarmonyComplement,
}

impl HarmonyDocument {
    /// Construct a textual harmony document.
    #[must_use]
    pub fn text(
        language: Language,
        source: impl Into<String>,
        complement: HarmonyComplement,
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

/// Partial semantic lens for explicitly authored tonal harmony.
pub trait HarmonySemanticLens {
    /// Project native syntax into ordered tonal-package chords.
    fn project(
        &self,
        document: &HarmonyDocument,
    ) -> Result<Projection<HarmonyFocus, HarmonyComplement>, ScoreRouteError>;

    /// Replace the selected ordered chords.
    fn put(
        &self,
        original: &HarmonyDocument,
        replacement: &Projection<HarmonyFocus, HarmonyComplement>,
        policy: TranslationPolicy,
    ) -> Result<HarmonyDocument, ScoreRouteError>;
}

/// Constructor for one native harmony target.
pub trait HarmonyTarget {
    /// Target language.
    fn language(&self) -> Language;

    /// Construct native harmony without inventing identity or timing.
    fn create(
        &self,
        focus: &HarmonyFocus,
        complement: HarmonyComplement,
        policy: TranslationPolicy,
    ) -> Result<HarmonyDocument, ScoreRouteError>;
}

/// Neume direct `chord_symbol` list codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct NeumeHarmonyCodec;

/// Structural MusicXML `<harmony>` codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct MusicXmlHarmonyCodec;

macro_rules! impl_put {
    ($codec:ty) => {
        fn put(
            &self,
            original: &HarmonyDocument,
            replacement: &Projection<HarmonyFocus, HarmonyComplement>,
            policy: TranslationPolicy,
        ) -> Result<HarmonyDocument, ScoreRouteError> {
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

impl HarmonySemanticLens for NeumeHarmonyCodec {
    fn project(
        &self,
        document: &HarmonyDocument,
    ) -> Result<Projection<HarmonyFocus, HarmonyComplement>, ScoreRouteError> {
        ensure_language(document, Language::Neume)?;
        let program = neume_dsl::parse(document.text_source()?)
            .map_err(|error| syntax(Language::Neume, error))?;
        if !imports_chord_symbol(&program) {
            return Err(unsupported_source(
                Language::Neume,
                "direct chord_symbol calls require the canonical tonal package import",
            ));
        }
        let mut focus = None;
        let mut items = Vec::with_capacity(program.statements.len());
        for statement in program.statements {
            match statement {
                Stmt::ValueDecl {
                    name,
                    params,
                    value,
                    ..
                } => match chord_list(&value)? {
                    Some(chords) => {
                        if !params.is_empty() {
                            return Err(unsupported_source(
                                Language::Neume,
                                "harmony chord-list binding must not have parameters",
                            ));
                        }
                        if focus.replace(chords).is_some() {
                            return Err(unsupported_source(
                                Language::Neume,
                                "harmony route accepts exactly one direct chord_symbol list",
                            ));
                        }
                        items.push(NeumeHarmonyItem::ChordList { name });
                    }
                    None if is_direct_chord_call(&value) => {
                        return Err(unsupported_source(
                            Language::Neume,
                            "harmony route requires an ordered list, not a scalar chord_symbol value",
                        ));
                    }
                    None => items.push(NeumeHarmonyItem::Retained(Box::new(Stmt::ValueDecl {
                        span: Span::default(),
                        name,
                        params,
                        value,
                    }))),
                },
                statement => items.push(NeumeHarmonyItem::Retained(Box::new(statement))),
            }
        }
        let focus = focus.ok_or_else(|| {
            unsupported_source(
                Language::Neume,
                "harmony route requires one nonempty direct chord_symbol list",
            )
        })?;
        validate_focus(Language::Neume, &focus)?;
        let mut complement = document.complement.clone();
        complement.neume_items = items;
        complement
            .layouts
            .insert(Language::Neume, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!(NeumeHarmonyCodec);
}

impl HarmonyTarget for NeumeHarmonyCodec {
    fn language(&self) -> Language {
        Language::Neume
    }

    fn create(
        &self,
        focus: &HarmonyFocus,
        mut complement: HarmonyComplement,
        _policy: TranslationPolicy,
    ) -> Result<HarmonyDocument, ScoreRouteError> {
        validate_focus(Language::Neume, focus)?;
        if let Some(retained) = retained_harmony(self, focus, &complement) {
            return Ok(retained);
        }
        let chord_list = chord_list_expr(focus);
        let (program, skeleton) = if complement.neume_items.is_empty() {
            let import = canonical_tonal_import();
            let list = Stmt::ValueDecl {
                span: Span::default(),
                name: "harmony".into(),
                params: Vec::new(),
                value: chord_list,
            };
            (
                Program {
                    statements: vec![import.clone(), list],
                },
                vec![
                    NeumeHarmonyItem::Retained(Box::new(import)),
                    NeumeHarmonyItem::ChordList {
                        name: "harmony".into(),
                    },
                ],
            )
        } else {
            let slots = complement
                .neume_items
                .iter()
                .filter(|item| matches!(item, NeumeHarmonyItem::ChordList { .. }))
                .count();
            if slots != 1 {
                return Err(unsupported_focus(
                    Language::Neume,
                    "complement.neume_items",
                    "Neume harmony skeleton must contain exactly one chord-list slot",
                ));
            }
            let statements = complement
                .neume_items
                .iter()
                .map(|item| match item {
                    NeumeHarmonyItem::Retained(statement) => (**statement).clone(),
                    NeumeHarmonyItem::ChordList { name } => Stmt::ValueDecl {
                        span: Span::default(),
                        name: name.clone(),
                        params: Vec::new(),
                        value: chord_list.clone(),
                    },
                })
                .collect();
            (Program { statements }, complement.neume_items.clone())
        };
        if !imports_chord_symbol(&program) {
            return Err(unsupported_focus(
                Language::Neume,
                "complement.neume_items",
                "Neume harmony construction requires the canonical tonal package import",
            ));
        }
        let source = neume_dsl::unparse(&program);
        complement.neume_items = skeleton;
        complement
            .layouts
            .insert(Language::Neume, ScoreSource::text(source.clone()));
        let document = HarmonyDocument::text(Language::Neume, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

impl HarmonySemanticLens for MusicXmlHarmonyCodec {
    fn project(
        &self,
        document: &HarmonyDocument,
    ) -> Result<Projection<HarmonyFocus, HarmonyComplement>, ScoreRouteError> {
        ensure_language(document, Language::MusicXml)?;
        let imported = parse_structural_musicxml(document.text_source()?.as_bytes())
            .map_err(|error| syntax(Language::MusicXml, error))?;
        if !imported.audit().implementation_losses.is_empty() {
            return Err(unsupported_source(
                Language::MusicXml,
                "structural MusicXML import reported implementation loss",
            ));
        }
        let projection = imported.projection();
        let focus = projection
            .harmonies()
            .iter()
            .map(|harmony| harmony.chord().clone())
            .collect::<Vec<_>>();
        validate_focus(Language::MusicXml, &focus)?;
        let skeleton = MusicXmlHarmonySkeleton {
            divisions: projection.divisions(),
            voices: projection.voices().to_vec(),
            slots: projection
                .harmonies()
                .iter()
                .map(|harmony| MusicXmlHarmonySlot {
                    entity: harmony.entity(),
                    voice: harmony.voice(),
                    onset: harmony.onset(),
                })
                .collect(),
        };
        let mut complement = document.complement.clone();
        complement.musicxml = Some(skeleton);
        complement
            .layouts
            .insert(Language::MusicXml, document.source.clone());
        Ok(Projection { focus, complement })
    }

    impl_put!(MusicXmlHarmonyCodec);
}

impl HarmonyTarget for MusicXmlHarmonyCodec {
    fn language(&self) -> Language {
        Language::MusicXml
    }

    fn create(
        &self,
        focus: &HarmonyFocus,
        mut complement: HarmonyComplement,
        _policy: TranslationPolicy,
    ) -> Result<HarmonyDocument, ScoreRouteError> {
        validate_focus(Language::MusicXml, focus)?;
        if let Some(retained) = retained_harmony(self, focus, &complement) {
            return Ok(retained);
        }
        let skeleton = complement.musicxml.as_ref().ok_or_else(|| {
            unsupported_focus(
                Language::MusicXml,
                "musicxml.skeleton",
                "MusicXML harmony construction requires existing divisions, voices, entity identities, and onsets",
            )
        })?;
        if skeleton.slots.len() != focus.len() {
            return Err(unsupported_focus(
                Language::MusicXml,
                "harmony.arity",
                format!(
                    "{} chord values cannot fill {} existing MusicXML harmony slots",
                    focus.len(),
                    skeleton.slots.len()
                ),
            ));
        }
        let harmonies = skeleton
            .slots
            .iter()
            .zip(focus)
            .map(|(slot, chord)| {
                NotationHarmony::new(slot.entity, slot.voice, slot.onset, chord.clone())
                    .map_err(|error| syntax(Language::MusicXml, error))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let projection = StructuralMusicXmlProjection::new(
            skeleton.divisions,
            skeleton.voices.clone(),
            harmonies,
        )
        .map_err(|error| syntax(Language::MusicXml, error))?;
        let bytes = emit_structural_musicxml(&projection)
            .map_err(|error| syntax(Language::MusicXml, error))?;
        let source = String::from_utf8(bytes).map_err(|error| syntax(Language::MusicXml, error))?;
        complement
            .layouts
            .insert(Language::MusicXml, ScoreSource::text(source.clone()));
        let document = HarmonyDocument::text(Language::MusicXml, source, complement);
        ensure_constructor_projection(self, &document, focus)?;
        Ok(document)
    }
}

/// One registered explicit-harmony codec.
#[derive(Clone, Copy, Debug)]
pub enum HarmonyCodec {
    /// Neume direct chord-symbol lists.
    Neume(NeumeHarmonyCodec),
    /// Structural MusicXML harmony elements.
    MusicXml(MusicXmlHarmonyCodec),
}

/// Select an explicit-harmony codec.
#[must_use]
pub fn harmony_codec(language: Language) -> Option<HarmonyCodec> {
    match language {
        Language::Neume => Some(HarmonyCodec::Neume(NeumeHarmonyCodec)),
        Language::MusicXml => Some(HarmonyCodec::MusicXml(MusicXmlHarmonyCodec)),
        Language::Lilypond
        | Language::Abc
        | Language::SuperCollider
        | Language::Csound
        | Language::TidalMini
        | Language::Tidal
        | Language::Smf
        | Language::Scl => None,
    }
}

impl HarmonySemanticLens for HarmonyCodec {
    fn project(
        &self,
        document: &HarmonyDocument,
    ) -> Result<Projection<HarmonyFocus, HarmonyComplement>, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.project(document),
            Self::MusicXml(codec) => codec.project(document),
        }
    }

    fn put(
        &self,
        original: &HarmonyDocument,
        replacement: &Projection<HarmonyFocus, HarmonyComplement>,
        policy: TranslationPolicy,
    ) -> Result<HarmonyDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.put(original, replacement, policy),
            Self::MusicXml(codec) => codec.put(original, replacement, policy),
        }
    }
}

impl HarmonyTarget for HarmonyCodec {
    fn language(&self) -> Language {
        match self {
            Self::Neume(codec) => codec.language(),
            Self::MusicXml(codec) => codec.language(),
        }
    }

    fn create(
        &self,
        focus: &HarmonyFocus,
        complement: HarmonyComplement,
        policy: TranslationPolicy,
    ) -> Result<HarmonyDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.create(focus, complement, policy),
            Self::MusicXml(codec) => codec.create(focus, complement, policy),
        }
    }
}

/// Translate through explicitly authored spelling-aware harmony.
pub fn translate_harmony(
    source: &HarmonyDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<HarmonyDocument, ScoreRouteError> {
    let source_codec = harmony_codec(source.language).ok_or(ScoreRouteError::UnsupportedRoute {
        language: source.language,
        capability: "harmony",
    })?;
    let target_codec = harmony_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: "harmony",
    })?;
    let projection = source_codec.project(source)?;
    target_codec.create(&projection.focus, projection.complement, policy)
}

fn chord_list(expression: &Expr) -> Result<Option<HarmonyFocus>, ScoreRouteError> {
    let Expr::ListExpr { items } = expression else {
        return Ok(None);
    };
    let chord_calls = items
        .iter()
        .filter(|item| is_direct_chord_call(item))
        .count();
    if chord_calls == 0 {
        return Ok(None);
    }
    if chord_calls != items.len() {
        return Err(unsupported_source(
            Language::Neume,
            "chord_symbol list must contain only direct chord_symbol calls",
        ));
    }
    items
        .iter()
        .map(parse_chord_call)
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

fn is_direct_chord_call(expression: &Expr) -> bool {
    matches!(expression, Expr::Call { func, .. } if func == "chord_symbol")
}

fn parse_chord_call(expression: &Expr) -> Result<TonalChord, ScoreRouteError> {
    let Expr::Call {
        func, args, kwargs, ..
    } = expression
    else {
        return Err(unsupported_source(
            Language::Neume,
            "harmony list item is not a direct chord_symbol call",
        ));
    };
    let [Expr::StringLit { value }] = args.as_slice() else {
        return Err(unsupported_source(
            Language::Neume,
            "chord_symbol requires exactly one literal string argument",
        ));
    };
    if func != "chord_symbol" || !kwargs.is_empty() {
        return Err(unsupported_source(
            Language::Neume,
            "harmony list accepts direct chord_symbol('...') calls without keyword arguments",
        ));
    }
    match ChordSymbol::parse(value)
        .map_err(|error| unsupported_source(Language::Neume, error.to_string()))?
        .into_sonority()
    {
        TonalSonority::Chord(chord) => Ok(chord),
        TonalSonority::Polychord(_) => Err(unsupported_source(
            Language::Neume,
            "MusicXML harmony route does not claim tonal polychords",
        )),
    }
}

fn chord_list_expr(focus: &HarmonyFocus) -> Expr {
    Expr::ListExpr {
        items: focus
            .iter()
            .map(|chord| Expr::Call {
                span: Span::default(),
                func: "chord_symbol".into(),
                args: vec![Expr::StringLit {
                    value: ChordSymbol::from(chord.clone()).emit(),
                }],
                kwargs: Vec::new(),
            })
            .collect(),
    }
}

fn canonical_tonal_import() -> Stmt {
    Stmt::UseDecl(PackageUse {
        span: Span::default(),
        package: TONAL_PACKAGE.iter().map(ToString::to_string).collect(),
        alias: "tonal".into(),
        exposing: vec!["chord_symbol".into()],
    })
}

fn imports_chord_symbol(program: &Program) -> bool {
    program.statements.iter().any(|statement| {
        matches!(
            statement,
            Stmt::UseDecl(package)
                if package.package.iter().map(String::as_str).eq(TONAL_PACKAGE)
                    && package.exposing.iter().any(|name| name == "chord_symbol")
        )
    })
}

fn retained_harmony<C: HarmonySemanticLens + HarmonyTarget>(
    codec: &C,
    focus: &HarmonyFocus,
    complement: &HarmonyComplement,
) -> Option<HarmonyDocument> {
    let source = complement.layouts.get(&codec.language())?.clone();
    let document = HarmonyDocument {
        language: codec.language(),
        source,
        complement: complement.clone(),
    };
    codec
        .project(&document)
        .is_ok_and(|projection| projection.focus == *focus)
        .then_some(document)
}

fn ensure_constructor_projection<C: HarmonySemanticLens>(
    codec: &C,
    document: &HarmonyDocument,
    focus: &HarmonyFocus,
) -> Result<(), ScoreRouteError> {
    if codec.project(document)?.focus == *focus {
        Ok(())
    } else {
        Err(unsupported_focus(
            document.language,
            "constructor",
            "target grammar cannot represent this harmony exactly",
        ))
    }
}

fn validate_focus(language: Language, focus: &HarmonyFocus) -> Result<(), ScoreRouteError> {
    if focus.is_empty() {
        return Err(unsupported_source(
            language,
            "harmony route requires at least one explicitly authored chord",
        ));
    }
    if focus.len() > MAX_HARMONY_CHORDS {
        return Err(unsupported_focus(
            language,
            "harmony.arity",
            format!("harmony route is bounded to {MAX_HARMONY_CHORDS} chords"),
        ));
    }
    Ok(())
}

fn ensure_language(document: &HarmonyDocument, expected: Language) -> Result<(), ScoreRouteError> {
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
