//! Registry of every DSL parser the workspace knows about.
//!
//! Backed by `panproto_parse::ParserRegistry`. The five music foreign
//! DSLs and the Tidal host (`lang-haskell`) auto-populate from the
//! `panproto-grammars` group-music feature; the native neume grammar
//! is registered explicitly at construction time via
//! [`ParserRegistry::register_external_grammar`], using the
//! `tree_sitter::Language` exported by `neume-grammar` together with
//! the grammar's vendored `grammar.json` / `node-types.json`.
//!
//! Registration is the gateway that makes everything else
//! panproto-native: once `parse_with_protocol("neume", …)` returns a
//! real `panproto_schema::Schema`, voice extraction, cross-language
//! translation, and lens-law-checked bridges all become operations on
//! Schemas instead of strings.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use panproto_parse::ParserRegistry;
use panproto_schema::Schema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tree_sitter::{ParseOptions, Parser};

use crate::evidence::{
    BridgeCapabilities, BridgeEvidence, CapabilityEvidence, DownstreamEvidence, EVIDENCE_REVISION,
    EvidenceEquivalence, EvidenceError, EvidenceManifest, OpticBinding, PANPROTO_EVIDENCE_VERSION,
    SemanticRouteEvidence, StructuralLossEvidence,
};
use crate::routes::RouteCapability;

/// Wall-clock budget for a single grammar parse.
///
/// Certain malformed inputs put a tree-sitter LR parser into an
/// error-recovery state that fans out across hundreds of alternatives
/// per byte and never terminates in practical time, while every
/// well-formed input finishes in microseconds. A parse that exceeds
/// this budget is cancelled and reported as [`LanguageError::Parse`].
/// The value mirrors the native neume walker's watchdog in
/// `neume_dsl::walk::parse`.
const PARSE_BUDGET: Duration = Duration::from_millis(500);

/// Every source language and score format the workspace can parse and emit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Native neume `.neu` source.
    Neume,
    /// Lilypond music notation.
    Lilypond,
    /// ABC notation.
    Abc,
    /// SuperCollider audio language.
    SuperCollider,
    /// Csound audio DSL.
    Csound,
    /// Tidal Cycles mini-notation: the island grammar inside `s "..."`
    /// / `n "..."` / `note "..."` strings.
    TidalMini,
    /// Full Tidal Cycles: Haskell host language with embedded
    /// mini-notation strings.
    Tidal,
    /// MusicXML partwise score interchange.
    MusicXml,
    /// Standard MIDI File score interchange.
    Smf,
    /// Scala tuning scale.
    Scl,
}

impl Language {
    /// The panproto-grammars protocol name for this language.
    #[must_use]
    pub fn protocol_name(self) -> &'static str {
        match self {
            Self::Neume => "neume",
            Self::Lilypond => "lilypond",
            Self::Abc => "abc",
            Self::SuperCollider => "supercollider",
            Self::Csound => "csound",
            Self::TidalMini => "tidal_mini",
            Self::Tidal => "haskell",
            Self::MusicXml => "musicxml",
            Self::Smf => "smf",
            Self::Scl => "scl",
        }
    }

    /// All languages in canonical order.
    #[must_use]
    pub fn all() -> [Self; 10] {
        [
            Self::Neume,
            Self::Lilypond,
            Self::Abc,
            Self::SuperCollider,
            Self::Csound,
            Self::TidalMini,
            Self::Tidal,
            Self::MusicXml,
            Self::Smf,
            Self::Scl,
        ]
    }

    /// Grammar-backed textual languages supported by [`crate::views`].
    #[must_use]
    pub fn grammar_all() -> [Self; 7] {
        [
            Self::Neume,
            Self::Lilypond,
            Self::Abc,
            Self::SuperCollider,
            Self::Csound,
            Self::TidalMini,
            Self::Tidal,
        ]
    }

    const fn uses_dedicated_parser(self) -> bool {
        matches!(self, Self::MusicXml | Self::Smf | Self::Scl)
    }
}

/// Errors raised by [`Registry`].
#[derive(Debug, Error)]
pub enum LanguageError {
    /// The requested language isn't registered.
    #[error("foreign language `{0:?}` is not registered")]
    LanguageNotRegistered(Language),
    /// A parse failed.
    #[error("parse error: {0}")]
    Parse(String),
    /// Registration of an external grammar failed.
    #[error("grammar registration failed: {0}")]
    Register(String),
    /// Claimed bridge evidence was absent or stale.
    #[error(transparent)]
    Evidence(#[from] EvidenceError),
    /// A state-based language view could not preserve its typed complement.
    #[error("state bridge error: {0}")]
    StateBridge(String),
    /// A standalone projection would silently discard typed complement state.
    #[error("{language:?} standalone projection warning: {detail}")]
    UnencodableComplement {
        /// Lossy standalone language.
        language: Language,
        /// State that requires the state-based bridge.
        detail: String,
    },
}

/// `'static` bytes for `neume-grammar`'s vendored grammar artifacts.
///
/// `include_bytes!` materialises file contents into rodata at compile
/// time, so the slices have a `'static` lifetime, which is what
/// [`ParserRegistry::register_external_grammar`] requires.
const NEUME_GRAMMAR_JSON: &[u8] = include_bytes!("../../neume-grammar/src/grammar.json");
const NEUME_NODE_TYPES_JSON: &[u8] = include_bytes!("../../neume-grammar/src/node-types.json");

/// A registry wrapping [`panproto_parse::ParserRegistry`] with every
/// music DSL parser (including native neume) preselected.
pub struct Registry {
    inner: ParserRegistry,
    evidence: EvidenceManifest,
    /// The `tree_sitter::Language` behind each protocol name, keyed by
    /// the same name [`Language::protocol_name`] returns.
    ///
    /// [`ParserRegistry`] parses through a `Box<dyn AstParser>` that
    /// exposes no cancellation hook, so a hostile input can spin the
    /// calling thread indefinitely. This side table lets [`Self::parse`]
    /// pre-flight the same grammar on the same bytes under a wall-clock
    /// watchdog (`parse_with_options` + a progress callback that
    /// cancels at [`PARSE_BUDGET`]) before delegating to the registry,
    /// bounding every parse without a fork of panproto.
    grammars: HashMap<&'static str, tree_sitter::Language>,
}

/// One grammar runtime bound to its exact schema optic and evidence.
///
/// The [`panproto_lens::Protolens`] is the schema-level descriptor.
/// The [`panproto_parse::ParseEmitLens`] is the operational byte/schema
/// relationship on which Panproto's law checker runs. Keeping both in
/// one value prevents callers from accidentally reporting a law result
/// for a different protocol or layout witness.
pub struct GrammarBridge<'registry> {
    language: Language,
    evidence: &'registry BridgeEvidence,
    optic: panproto_lens::Protolens,
    runtime: panproto_parse::ParseEmitLens<'registry>,
}

impl GrammarBridge<'_> {
    /// Language and protocol governed by this bridge.
    #[must_use]
    pub const fn language(&self) -> Language {
        self.language
    }

    /// Exact evidence record accepted by the registry.
    #[must_use]
    pub const fn evidence(&self) -> &BridgeEvidence {
        self.evidence
    }

    /// Schema-level parse/decorate/emit witness.
    #[must_use]
    pub const fn optic(&self) -> &panproto_lens::Protolens {
        &self.optic
    }

    /// Operational byte/schema runtime for this same protocol.
    #[must_use]
    pub const fn runtime(&self) -> &panproto_parse::ParseEmitLens<'_> {
        &self.runtime
    }

    /// Emit the canonical representative used by this bridge's law checker.
    ///
    /// Panproto supplies the grammar-driven emitter. The bridge then applies
    /// narrow structural repairs for known upstream emitter defects. Repairs
    /// are derived from the parsed schema rather than from the original
    /// source bytes, so this remains a canonical section rather than syntax
    /// preservation.
    ///
    /// # Errors
    ///
    /// Returns Panproto's parse error if the grammar cannot emit the schema.
    pub fn emit_canonical(&self, schema: &Schema) -> Result<Vec<u8>, panproto_parse::ParseError> {
        let repair = CanonicalRepair::from_schema(self.language, schema);
        let mut stripped = schema.clone();
        panproto_parse::strip_complement(&mut stripped);
        self.runtime
            .emit(&stripped)
            .map(|bytes| repair.apply(bytes))
    }

    /// Run the bridge's `ParseEmit` law check on `source`.
    ///
    /// # Errors
    ///
    /// Returns Panproto's typed law violation when canonical emission
    /// changes the parsed kind/edge shape or an operation fails.
    pub fn check_source(&self, source: &[u8]) -> Result<(), panproto_parse::ParseEmitLawViolation> {
        let parsed = self.runtime.parse(source)?;
        self.check_schema(&parsed)
    }

    /// Run the bridge's `EmitParse` law check on `schema`.
    ///
    /// # Errors
    ///
    /// Returns Panproto's typed law violation when canonical emission
    /// changes the schema's kind/edge shape or an operation fails.
    pub fn check_schema(
        &self,
        schema: &Schema,
    ) -> Result<(), panproto_parse::ParseEmitLawViolation> {
        let mut expected = schema.clone();
        panproto_parse::strip_complement(&mut expected);
        let expected_kinds = panproto_parse::kind_multiset(&expected);
        let expected_edges = panproto_parse::edge_multiset(&expected);

        let bytes = self.emit_canonical(schema)?;
        let mut actual = self.runtime.parse(&bytes)?;
        panproto_parse::strip_complement(&mut actual);
        let actual_kinds = panproto_parse::kind_multiset(&actual);
        let actual_edges = panproto_parse::edge_multiset(&actual);

        if expected_kinds != actual_kinds {
            return Err(panproto_parse::ParseEmitLawViolation::EmitParse {
                protocol: self.language.protocol_name().to_owned(),
                detail: format!(
                    "vertex-kind multiset mismatch: expected {} distinct kinds, got {}",
                    expected_kinds.len(),
                    actual_kinds.len()
                ),
            });
        }
        if expected_edges != actual_edges {
            return Err(panproto_parse::ParseEmitLawViolation::EmitParse {
                protocol: self.language.protocol_name().to_owned(),
                detail: format!(
                    "edge-shape multiset mismatch: expected {} distinct edge shapes, got {}",
                    expected_edges.len(),
                    actual_edges.len()
                ),
            });
        }
        Ok(())
    }
}

#[derive(Default)]
struct CanonicalRepair {
    abc_beams: Vec<String>,
    haskell_applications: Vec<ApplicationRepair>,
}

struct ApplicationRepair {
    function: String,
    argument_anchor: String,
}

impl CanonicalRepair {
    fn from_schema(language: Language, schema: &Schema) -> Self {
        match language {
            Language::Abc => Self {
                abc_beams: abc_beam_fragments(schema),
                ..Self::default()
            },
            Language::Tidal => Self {
                haskell_applications: haskell_application_repairs(schema),
                ..Self::default()
            },
            _ => Self::default(),
        }
    }

    fn apply(self, bytes: Vec<u8>) -> Vec<u8> {
        if self.abc_beams.len() < 2 && self.haskell_applications.is_empty() {
            return bytes;
        }
        let mut source = match String::from_utf8(bytes) {
            Ok(source) => source,
            Err(error) => return error.into_bytes(),
        };
        if self.abc_beams.len() >= 2 {
            let collapsed = self.abc_beams.concat();
            let separated = self.abc_beams.join(" ");
            if let Some(offset) = source.find(&collapsed) {
                source.replace_range(offset..offset + collapsed.len(), &separated);
                let beam_end = offset + separated.len();
                let trailing_spaces = source[beam_end..]
                    .bytes()
                    .take_while(|byte| matches!(byte, b' ' | b'\t'))
                    .count();
                let after_spaces = beam_end + trailing_spaces;
                if trailing_spaces > 0
                    && source
                        .as_bytes()
                        .get(after_spaces)
                        .is_some_and(|byte| matches!(byte, b'|' | b':' | b']'))
                {
                    source.replace_range(beam_end..after_spaces, "");
                }
            }
        }
        let mut search_start = 0;
        for application in self.haskell_applications {
            let Some(relative) = source[search_start..].find(&application.argument_anchor) else {
                continue;
            };
            let offset = search_start + relative;
            let prefix = &source[..offset];
            if prefix.split_whitespace().next_back() == Some(application.function.as_str()) {
                search_start = offset + application.argument_anchor.len();
            } else {
                let insertion = format!("{} ", application.function);
                source.insert_str(offset, &insertion);
                search_start = offset + insertion.len() + application.argument_anchor.len();
            }
        }
        source.into_bytes()
    }
}

fn abc_beam_fragments(schema: &Schema) -> Vec<String> {
    let mut beams = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "beam")
        .collect::<Vec<_>>();
    beams.sort_by_key(|vertex| vertex_position(schema, vertex.id.as_ref()));
    beams
        .into_iter()
        .map(|beam| literal_fragment(schema, beam.id.as_ref()))
        .filter(|fragment| !fragment.is_empty())
        .collect()
}

fn haskell_application_repairs(schema: &Schema) -> Vec<ApplicationRepair> {
    let mut applications = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "apply")
        .collect::<Vec<_>>();
    applications.sort_by_key(|vertex| vertex_position(schema, vertex.id.as_ref()));
    applications
        .into_iter()
        .filter_map(|application| {
            let edges = schema.outgoing.get(application.id.as_ref())?;
            let function = edges.iter().find(|edge| edge.kind.as_ref() == "function")?;
            let argument = edges.iter().find(|edge| edge.kind.as_ref() == "argument")?;
            let function = constraint_value(schema, function.tgt.as_ref(), "literal-value")?;
            let argument_anchor = first_literal(schema, argument.tgt.as_ref())?;
            Some(ApplicationRepair {
                function: function.to_owned(),
                argument_anchor,
            })
        })
        .collect()
}

fn first_literal(schema: &Schema, root: &str) -> Option<String> {
    let mut leaves = Vec::new();
    collect_literal_leaves(schema, root, &mut leaves);
    leaves.sort_by_key(|(position, _)| *position);
    leaves.into_iter().next().map(|(_, literal)| literal)
}

fn literal_fragment(schema: &Schema, root: &str) -> String {
    let mut leaves = Vec::new();
    collect_literal_leaves(schema, root, &mut leaves);
    leaves.sort_by_key(|(position, _)| *position);
    leaves.into_iter().map(|(_, literal)| literal).collect()
}

fn collect_literal_leaves(schema: &Schema, vertex_id: &str, leaves: &mut Vec<(usize, String)>) {
    if let Some(value) = constraint_value(schema, vertex_id, "literal-value") {
        leaves.push((vertex_position(schema, vertex_id), value.to_owned()));
        return;
    }
    let Some(edges) = schema.outgoing.get(vertex_id) else {
        return;
    };
    let mut children = edges.iter().collect::<Vec<_>>();
    children.sort_by_key(|edge| vertex_position(schema, edge.tgt.as_ref()));
    for edge in children {
        collect_literal_leaves(schema, edge.tgt.as_ref(), leaves);
    }
}

fn constraint_value<'schema>(
    schema: &'schema Schema,
    vertex_id: &str,
    sort: &str,
) -> Option<&'schema str> {
    schema
        .constraints
        .get(vertex_id)?
        .iter()
        .find(|constraint| constraint.sort.as_ref() == sort)
        .map(|constraint| constraint.value.as_str())
}

fn vertex_position(schema: &Schema, vertex_id: &str) -> usize {
    constraint_value(schema, vertex_id, "start-byte")
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| {
            vertex_id
                .rsplit_once('$')
                .and_then(|(_, suffix)| suffix.parse().ok())
                .unwrap_or(usize::MAX)
        })
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    /// Build a registry from the default panproto-parse `ParserRegistry`
    /// (which auto-populates the music languages enabled by this crate's
    /// feature flags) and register the native neume grammar on top.
    ///
    /// Native registration uses
    /// [`ParserRegistry::register_external_grammar`] with the
    /// `tree_sitter::Language` exported by `neume-grammar` plus the
    /// crate's vendored `grammar.json` / `node-types.json`. Panicking
    /// on registration failure is intentional: a build whose neume
    /// grammar can't register would not parse a single `.neu` file
    /// anywhere downstream, so failing loudly at the registry's first
    /// use surfaces the misconfiguration immediately.
    #[must_use]
    pub fn new() -> Self {
        Self::try_new().expect("construct foreign registry with current optic evidence")
    }

    /// Build a registry and its current built-in evidence manifest.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError`] if grammar registration or optic
    /// descriptor construction fails.
    pub fn try_new() -> Result<Self, LanguageError> {
        let (inner, grammars) = Self::build_runtime()?;
        let evidence = Self::current_evidence(&inner)?;
        Ok(Self {
            inner,
            evidence,
            grammars,
        })
    }

    /// Build a registry only if `claimed` exactly matches this build's
    /// optic descriptors and checked capability matrix.
    ///
    /// This is the deserialization boundary for cached evidence. A
    /// missing language, old evidence revision, changed Protolens
    /// descriptor, or altered capability result is rejected before the
    /// registry can parse or emit.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError::Evidence`] for absent or stale claims,
    /// or a registration error if the runtime cannot be constructed.
    pub fn with_evidence(claimed: EvidenceManifest) -> Result<Self, LanguageError> {
        let (inner, grammars) = Self::build_runtime()?;
        let current = Self::current_evidence(&inner)?;
        claimed.validate_against(&current)?;
        Ok(Self {
            inner,
            evidence: claimed,
            grammars,
        })
    }

    fn build_runtime()
    -> Result<(ParserRegistry, HashMap<&'static str, tree_sitter::Language>), LanguageError> {
        let mut inner = ParserRegistry::new();
        let language: tree_sitter::Language = neume_grammar::LANGUAGE.into();
        inner
            .register_external_grammar(
                "neume",
                vec!["neu"],
                language.clone(),
                NEUME_NODE_TYPES_JSON,
                None,
                Some(NEUME_GRAMMAR_JSON),
            )
            .map_err(|error| LanguageError::Register(error.to_string()))?;

        // Build the watchdog side table. `ParserRegistry::new`
        // populates the foreign music grammars from the same
        // `panproto_grammars::grammars()` source, keyed by
        // `grammar.name`; that name is exactly the protocol name
        // `parse_with_protocol` looks up, so it is also what
        // `Language::protocol_name` returns. The native neume grammar
        // is registered above rather than through that source, so it
        // is inserted here explicitly.
        let mut grammars: HashMap<&'static str, tree_sitter::Language> = HashMap::new();
        grammars.insert("neume", language);
        for grammar in panproto_grammars::grammars() {
            grammars.insert(grammar.name, grammar.language);
        }

        Ok((inner, grammars))
    }

    fn current_evidence(inner: &ParserRegistry) -> Result<EvidenceManifest, LanguageError> {
        let policy = panproto_parse::LayoutPolicy::default();
        let mut bridges = Vec::with_capacity(Language::all().len());
        for language in Language::all() {
            let optic = if language.uses_dedicated_parser() {
                structural_optic_for(language)
            } else {
                let optic = inner
                    .parse_emit_protolens(language.protocol_name(), &policy)
                    .map_err(|error| LanguageError::Parse(error.to_string()))?;
                OpticBinding::PanprotoProtolens {
                    panproto_version: PANPROTO_EVIDENCE_VERSION.to_owned(),
                    protocol: language.protocol_name().to_owned(),
                    name: optic.name.to_string(),
                    descriptor_json: optic
                        .to_json()
                        .map_err(|error| LanguageError::Parse(error.to_string()))?,
                }
            };
            bridges.push(BridgeEvidence {
                language,
                optic,
                capabilities: capabilities_for(language),
                downstream_parse: downstream_not_run(),
                downstream_execute: downstream_not_run(),
                structural_losses: structural_losses_for(language),
            });
        }
        Ok(EvidenceManifest {
            revision: EVIDENCE_REVISION,
            bridges,
        })
    }

    /// Process-wide singleton initialised on first use.
    ///
    /// Constructing a fresh [`ParserRegistry`] auto-populates every
    /// grammar enabled by the active feature set (200+ tree-sitter
    /// languages); doing that per-call inside view parsers makes
    /// every translation O(grammar_count). Callers that just want
    /// `parse`/`emit` should reuse the singleton via this accessor.
    #[must_use]
    pub fn global() -> &'static Self {
        static G: OnceLock<Registry> = OnceLock::new();
        G.get_or_init(Self::new)
    }

    /// Borrow the underlying [`ParserRegistry`] for callers that need
    /// methods (`parse_emit_protolens`, `pretty_with_protocol`, ...)
    /// not surfaced on `Registry` directly.
    #[must_use]
    pub fn inner(&self) -> &ParserRegistry {
        &self.inner
    }

    pub(crate) fn grammar_language(&self, language: Language) -> Option<tree_sitter::Language> {
        self.grammars.get(language.protocol_name()).cloned()
    }

    /// The validated evidence governing every runtime bridge.
    #[must_use]
    pub const fn evidence(&self) -> &EvidenceManifest {
        &self.evidence
    }

    /// Evidence for one registered runtime bridge.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError::Evidence`] if the manifest has no
    /// record for `language`. A normally constructed registry cannot
    /// reach this state; the error keeps the invariant explicit at the
    /// operational boundary.
    pub fn bridge_evidence(&self, language: Language) -> Result<&BridgeEvidence, LanguageError> {
        self.evidence
            .get(language)
            .ok_or(EvidenceError::MissingLanguage(language).into())
    }

    /// Bind one grammar's operational parse/emit lens to its exact
    /// schema-level Protolens and accepted law evidence.
    ///
    /// Dedicated MusicXML, SMF, and SCL decoders return
    /// [`LanguageError::LanguageNotRegistered`] because callers must
    /// request their typed [`Self::structural_bridge`] instead.
    ///
    /// # Errors
    ///
    /// Returns an evidence error if the runtime optic descriptor no
    /// longer matches the accepted witness, or a registration/parse
    /// error if Panproto cannot construct the optic.
    pub fn grammar_bridge(
        &self,
        language: Language,
        policy: &panproto_parse::LayoutPolicy,
    ) -> Result<GrammarBridge<'_>, LanguageError> {
        let evidence = self.bridge_evidence(language)?;
        let OpticBinding::PanprotoProtolens {
            panproto_version,
            protocol,
            name,
            descriptor_json,
        } = &evidence.optic
        else {
            return Err(LanguageError::LanguageNotRegistered(language));
        };
        let optic = self
            .inner
            .parse_emit_protolens(language.protocol_name(), policy)
            .map_err(|error| LanguageError::Parse(error.to_string()))?;
        if panproto_version != PANPROTO_EVIDENCE_VERSION
            || protocol != language.protocol_name()
            || name != &optic.name.to_string()
            || descriptor_json
                != &optic
                    .to_json()
                    .map_err(|error| LanguageError::Parse(error.to_string()))?
        {
            return Err(EvidenceError::StaleOptic(language).into());
        }
        Ok(GrammarBridge {
            language,
            evidence,
            optic,
            runtime: panproto_parse::ParseEmitLens::new(&self.inner, language.protocol_name()),
        })
    }

    /// Bind a dedicated MusicXML, SMF, or Scala codec to its typed structural
    /// view and scoped loss evidence.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError::LanguageNotRegistered`] for grammar-backed
    /// languages or stale evidence errors for an invalid manifest.
    pub fn structural_bridge(
        &self,
        language: Language,
    ) -> Result<crate::structural_lenses::StructuralBridge<'_>, LanguageError> {
        let evidence = self.bridge_evidence(language)?;
        if !matches!(evidence.optic, OpticBinding::StructuralLens { .. })
            || evidence.structural_losses.is_none()
        {
            return Err(LanguageError::LanguageNotRegistered(language));
        }
        Ok(crate::structural_lenses::StructuralBridge::new(
            self, language, evidence,
        ))
    }

    /// The parse / decorate / emit
    /// [`panproto_lens::Protolens`] for `language` under the given
    /// layout policy. This is the schema-level dependent optic that
    /// describes layout enrichment for the language's abstract Schema.
    /// It composes with other protolenses for schema-level reasoning,
    /// but it is not by itself proof of byte or semantic-view laws.
    ///
    /// Operational round-trip still goes through
    /// [`Self::parse`] / [`Self::emit`] / [`Self::pretty`]; the
    /// `Protolens` returned here is the descriptive surface, not the
    /// runtime driver.
    pub fn parse_emit_protolens(
        &self,
        language: Language,
        policy: &panproto_parse::LayoutPolicy,
    ) -> Result<panproto_lens::Protolens, LanguageError> {
        self.grammar_bridge(language, policy)
            .map(|bridge| bridge.optic)
    }

    /// Grammar-driven pretty emission. Delegates to
    /// [`ParserRegistry::pretty_with_protocol`] with the language's
    /// protocol name.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    pub fn pretty(
        &self,
        language: Language,
        schema: &panproto_schema::AbstractSchema,
        policy: &panproto_parse::LayoutPolicy,
    ) -> Result<Vec<u8>, LanguageError> {
        self.bridge_evidence(language)?;
        if language.uses_dedicated_parser() {
            return Err(LanguageError::LanguageNotRegistered(language));
        }
        self.inner
            .pretty_with_protocol(language.protocol_name(), schema, policy)
            .map_err(|e| LanguageError::Parse(format!("{e}")))
    }

    /// Parse foreign source bytes through the named language's grammar,
    /// producing a [`panproto_schema::Schema`] (the parsed AST).
    ///
    /// The parse is wall-clock bounded: before delegating to the
    /// underlying registry (whose `AstParser` exposes no cancellation
    /// hook) this runs the same grammar over the same bytes under a
    /// `PARSE_BUDGET` watchdog. Adversarial input that would drive
    /// tree-sitter's error recovery into a non-terminating blowup is
    /// cancelled and reported as [`LanguageError::Parse`] instead of
    /// hanging the calling thread. Well-formed input clears the
    /// watchdog in microseconds, so the delegated parse that follows is
    /// guaranteed to terminate just as quickly on the identical bytes.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError::Parse`] if parsing fails or exceeds the
    /// time budget, or [`LanguageError::LanguageNotRegistered`] if the
    /// underlying grammar crate didn't pull in that feature.
    pub fn parse(
        &self,
        language: Language,
        source: &[u8],
        path: &str,
    ) -> Result<Schema, LanguageError> {
        self.bridge_evidence(language)?;
        match language {
            Language::MusicXml => {
                return crate::importers::parse_musicxml(source)
                    .map_err(|error| LanguageError::Parse(error.to_string()));
            }
            Language::Smf => {
                return crate::importers::parse_smf(source)
                    .map_err(|error| LanguageError::Parse(error.to_string()));
            }
            Language::Scl => {
                return crate::importers::parse_scl(source)
                    .map_err(|error| LanguageError::Parse(error.to_string()));
            }
            _ => {}
        }
        self.guard_parse_budget(language, source)?;
        self.inner
            .parse_with_protocol(language.protocol_name(), source, path)
            .map_err(|e| LanguageError::Parse(format!("{e}")))
    }

    /// Cancel a runaway grammar parse before it reaches the registry.
    ///
    /// Constructs a private `tree_sitter::Parser` over `language`'s
    /// grammar and parses `source` under a progress callback that
    /// breaks once [`PARSE_BUDGET`] elapses. Tree-sitter returns `None`
    /// when the callback cancels the parse; that maps to
    /// [`LanguageError::Parse`]. A completed parse (`Some`) returns
    /// `Ok(())`, licensing the delegated parse in [`Self::parse`] to run
    /// the identical, now-proven-terminating work.
    ///
    /// If the grammar is absent from the watchdog table (an
    /// unregistered language), the guard is a no-op: [`Self::parse`]'s
    /// delegation surfaces the real registration error.
    fn guard_parse_budget(&self, language: Language, source: &[u8]) -> Result<(), LanguageError> {
        let Some(ts_language) = self.grammars.get(language.protocol_name()) else {
            return Ok(());
        };
        let mut parser = Parser::new();
        if parser.set_language(ts_language).is_err() {
            // The delegated parse installs the same grammar and will
            // report the failure; do not mask it as a timeout here.
            return Ok(());
        }
        let deadline = Instant::now() + PARSE_BUDGET;
        let mut watchdog = move |_state: &tree_sitter::ParseState| -> ControlFlow<()> {
            if Instant::now() >= deadline {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        };
        let opts = ParseOptions::new().progress_callback(&mut watchdog);
        match parser.parse_with_options(
            &mut |off, _pos| source.get(off..).unwrap_or(&[]),
            None,
            Some(opts),
        ) {
            Some(_) => Ok(()),
            None => Err(LanguageError::Parse(
                "parse exceeded time budget".to_owned(),
            )),
        }
    }

    /// Emit a [`Schema`] back to source bytes through the named
    /// language's grammar-driven emitter.
    ///
    /// This is the operational reverse of [`parse`](Self::parse).
    /// Exact or canonical preservation depends on the language and is
    /// stated by [`Self::bridge_evidence`], rather than inferred merely
    /// from the presence of a Protolens.
    ///
    /// # Errors
    ///
    /// As [`parse`](Self::parse).
    pub fn emit(&self, language: Language, schema: &Schema) -> Result<Vec<u8>, LanguageError> {
        self.bridge_evidence(language)?;
        if language == Language::Scl {
            return crate::importers::emit_scl(schema)
                .map_err(|error| LanguageError::Parse(error.to_string()));
        }
        if matches!(language, Language::MusicXml | Language::Smf) {
            return crate::importers::schema::emit_score_source(schema, language.protocol_name())
                .map_err(|error| LanguageError::Parse(error.to_string()));
        }
        self.inner
            .emit_with_protocol(language.protocol_name(), schema)
            .map_err(|e| LanguageError::Parse(format!("{e}")))
    }

    /// True iff the language's parser is registered.
    ///
    /// Implemented via [`ParserRegistry::detect_language`] on the
    /// language's canonical file extension: a registered language's
    /// extension shows up in the extension map and an unregistered
    /// one does not. No tree-sitter parser is invoked, which avoids
    /// the pathological memory consumption a few grammars exhibit
    /// when handed degenerate probes.
    #[must_use]
    pub fn has(&self, language: Language) -> bool {
        // Canonical file extensions for each grammar, taken from
        // panproto-grammars' grammar table. These are the
        // extensions the grammar advertises to
        // `ParserRegistry::detect_language`; using the wrong
        // extension makes `has` falsely return `false` even when
        // the grammar is registered. Verified against
        // `target/{debug,release}/build/panproto-grammars-*/out/grammar_table.rs`.
        let ext = match language {
            Language::Neume => "neu",
            Language::Lilypond => "ly",
            Language::Abc => "abc",
            Language::SuperCollider => "scd",
            // Csound advertises `orc`/`udo`/`sco`; the workspace's
            // common file shape is the orchestra (`.orc`).
            Language::Csound => "orc",
            // Tidal-mini advertises the hyphenated `tidal-mini`
            // extension; the underscore form is the protocol name
            // (used by `parse_with_protocol`) but not the
            // filesystem extension.
            Language::TidalMini => "tidal-mini",
            Language::Tidal => "hs",
            Language::MusicXml | Language::Smf | Language::Scl => return true,
        };
        let path = std::path::Path::new("probe").with_extension(ext);
        self.inner.detect_language(&path).is_some()
    }
}

fn verified(equivalence: EvidenceEquivalence, corpus: &str, cases: usize) -> CapabilityEvidence {
    CapabilityEvidence::Verified {
        equivalence,
        corpus: corpus.to_owned(),
        cases,
    }
}

fn unsupported(reason: &str) -> CapabilityEvidence {
    CapabilityEvidence::Unsupported {
        reason: reason.to_owned(),
    }
}

fn counterexample(
    equivalence: EvidenceEquivalence,
    witness: &str,
    detail: &str,
) -> CapabilityEvidence {
    CapabilityEvidence::Counterexample {
        equivalence,
        witness: witness.to_owned(),
        detail: detail.to_owned(),
    }
}

fn downstream_not_run() -> DownstreamEvidence {
    DownstreamEvidence::NotRun {
        reason: "no pinned downstream runner result is bundled for this bridge".to_owned(),
    }
}

fn capabilities_for(language: Language) -> BridgeCapabilities {
    use EvidenceEquivalence::{ExactSourceBytes, PanprotoKindsAndEdges};

    let exact_source_round_trip = match language {
        Language::Scl => counterexample(
            ExactSourceBytes,
            "score-io-v1/scl-canonical-layout",
            "SCL preserves the checked schema section but canonicalizes comments and layout",
        ),
        _ => verified(
            ExactSourceBytes,
            &format!("foreign-syntax-v1/{}", language.protocol_name()),
            1,
        ),
    };
    let grammar_round_trip = match language {
        Language::Abc => verified(
            PanprotoKindsAndEdges,
            "panproto-v0.69/abc-beam-adapter-v1",
            1,
        ),
        Language::Tidal => verified(
            PanprotoKindsAndEdges,
            "panproto-v0.69/haskell-apply-adapter-v1",
            1,
        ),
        Language::MusicXml | Language::Smf | Language::Scl => {
            unsupported("dedicated structural decoder/encoder has no Panproto ParseEmitLens")
        }
        _ => verified(
            PanprotoKindsAndEdges,
            &format!("panproto-v0.69/{}", language.protocol_name()),
            1,
        ),
    };
    BridgeCapabilities {
        grammar_round_trip,
        exact_source_round_trip,
        semantic_routes: RouteCapability::all()
            .into_iter()
            .map(|capability| semantic_route_evidence(language, capability))
            .collect(),
    }
}

fn semantic_route_evidence(
    language: Language,
    capability: RouteCapability,
) -> SemanticRouteEvidence {
    use EvidenceEquivalence::SemanticRouteLaws;
    use RouteCapability::{Automation, Harmony, Pattern, Routing, Score, Transform, Tuning};

    let supported = match capability {
        Score => matches!(
            language,
            Language::Neume
                | Language::Lilypond
                | Language::Abc
                | Language::SuperCollider
                | Language::Csound
                | Language::MusicXml
                | Language::Smf
        ),
        Pattern => matches!(
            language,
            Language::Neume | Language::TidalMini | Language::Tidal | Language::SuperCollider
        ),
        Transform => matches!(language, Language::Neume | Language::Tidal),
        Tuning => language == Language::Scl,
        Harmony => matches!(language, Language::Neume | Language::MusicXml),
        Routing | Automation => matches!(language, Language::Neume | Language::Tidal),
    };
    let route_laws = if supported {
        verified(
            SemanticRouteLaws,
            &format!(
                "semantic-route-v1/{}/{}",
                route_capability_id(capability),
                language.protocol_name()
            ),
            1,
        )
    } else {
        unsupported(route_unsupported_reason(language, capability))
    };
    SemanticRouteEvidence {
        capability,
        route_laws,
        retained_complement: if supported {
            route_complement_fields(capability)
        } else {
            Vec::new()
        },
        losses: if supported && capability == Score {
            structural_losses_for(language).unwrap_or_default()
        } else {
            StructuralLossEvidence::default()
        },
    }
}

const fn route_capability_id(capability: RouteCapability) -> &'static str {
    match capability {
        RouteCapability::Score => "score",
        RouteCapability::Pattern => "pattern",
        RouteCapability::Transform => "transform",
        RouteCapability::Tuning => "tuning",
        RouteCapability::Harmony => "harmony",
        RouteCapability::Routing => "routing",
        RouteCapability::Automation => "automation",
    }
}

fn route_unsupported_reason(language: Language, capability: RouteCapability) -> &'static str {
    if language == Language::SuperCollider && capability == RouteCapability::Transform {
        "the finite SuperCollider constructor accepts identity only and is not advertised as a structural transform route"
    } else {
        "the language has no registered route for this semantic capability"
    }
}

fn route_complement_fields(capability: RouteCapability) -> Vec<String> {
    let fields: &[&str] = match capability {
        RouteCapability::Score => &[
            "exact visited source carriers",
            "voice bus, channel, role, and pattern identity",
            "retained meters and composition or section metadata",
        ],
        RouteCapability::Pattern => &[
            "exact visited source carriers and stable pattern order",
            "tempo, cycle extent, bus, channel, and Tidal connection state",
        ],
        RouteCapability::Transform => &["base patterns", "the complete cyclic pattern complement"],
        RouteCapability::Tuning => &[
            "exact visited source carriers and Scala interval tokens",
            "base key and reference frequency",
        ],
        RouteCapability::Harmony => &[
            "exact visited source carriers",
            "Neume statement skeleton and chord-list binding identity",
            "MusicXML divisions, voices, harmony entity and voice identities, and onset slots",
        ],
        RouteCapability::Routing => &[
            "exact visited source carriers",
            "native bus declarations or Tidal connection carriers",
            "stable voice attachment identities",
        ],
        RouteCapability::Automation => &[
            "exact visited source carriers",
            "native Neume program or Tidal connection carriers",
            "stable native automation addresses",
        ],
    };
    fields.iter().map(|field| (*field).to_owned()).collect()
}

fn structural_optic_for(language: Language) -> OpticBinding {
    let (view, complement) = match language {
        Language::MusicXml => (
            "ImportedScore plus StructuralMusicXmlProjection",
            "source bytes and StructuralMusicXmlComplement",
        ),
        Language::Smf => ("ImportedScore", "source bytes"),
        Language::Scl => ("ScalaScaleView", "canonical comment and layout policy"),
        _ => {
            return OpticBinding::Unavailable {
                reason: "language has no dedicated structural codec".to_owned(),
            };
        }
    };
    OpticBinding::StructuralLens {
        name: format!(
            "neume.{}.structural.parse_emit.v1",
            language.protocol_name()
        ),
        view: view.to_owned(),
        complement: complement.to_owned(),
    }
}

fn structural_losses_for(language: Language) -> Option<StructuralLossEvidence> {
    let losses = match language {
        Language::MusicXml => StructuralLossEvidence {
            notation_limits: vec![
                "MusicXML does not encode Neume context, realization policy, or derivation without the lens complement"
                    .to_owned(),
                "external MusicXML may omit stable Neume voice and harmony identities".to_owned(),
            ],
            implementation_losses: Vec::new(),
        },
        Language::Smf => StructuralLossEvidence {
            notation_limits: vec![
                "SMF does not encode pitch spelling, notated harmony, or score engraving"
                    .to_owned(),
            ],
            implementation_losses: vec![
                "the typed view currently omits controller, program-change, tempo, marker, and lyric events; exact source bytes remain in the codec complement"
                    .to_owned(),
            ],
        },
        Language::Scl => StructuralLossEvidence {
            notation_limits: vec![
                "SCL does not encode keyboard mapping, reference key, or reference frequency"
                    .to_owned(),
            ],
            implementation_losses: vec![
                "comments and layout are canonicalized rather than retained in the typed scale view"
                    .to_owned(),
            ],
        },
        _ => return None,
    };
    Some(losses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_protocol_names_are_canonical() {
        assert_eq!(Language::Neume.protocol_name(), "neume");
        assert_eq!(Language::Lilypond.protocol_name(), "lilypond");
        assert_eq!(Language::Abc.protocol_name(), "abc");
        assert_eq!(Language::SuperCollider.protocol_name(), "supercollider");
        assert_eq!(Language::Csound.protocol_name(), "csound");
        assert_eq!(Language::TidalMini.protocol_name(), "tidal_mini");
        assert_eq!(Language::Tidal.protocol_name(), "haskell");
        assert_eq!(Language::MusicXml.protocol_name(), "musicxml");
        assert_eq!(Language::Smf.protocol_name(), "smf");
        assert_eq!(Language::Scl.protocol_name(), "scl");
    }

    #[test]
    fn registry_constructs() {
        let _reg = Registry::global();
    }

    #[test]
    fn neume_grammar_is_registered() {
        let reg = Registry::global();
        assert!(reg.has(Language::Neume));
    }

    #[test]
    fn parse_trivial_neume_returns_a_schema_tagged_with_neume_protocol() {
        let reg = Registry::global();
        let schema = reg
            .parse(Language::Neume, b"@bpm 120\n", "trivial.neu")
            .expect("trivial .neu source parses");
        assert_eq!(schema.protocol, "neume");
    }

    #[test]
    fn every_language_has_a_watchdog_grammar() {
        // The watchdog side table must cover every `Language`, or that
        // language's parse would fall through to the unbounded registry
        // path. Each entry must also be installable in a parser.
        let reg = Registry::global();
        for lang in Language::all() {
            if lang.uses_dedicated_parser() {
                assert!(reg.has(lang));
                continue;
            }
            let ts_language = reg
                .grammars
                .get(lang.protocol_name())
                .unwrap_or_else(|| panic!("no watchdog grammar for {lang:?}"));
            let mut parser = tree_sitter::Parser::new();
            parser
                .set_language(ts_language)
                .unwrap_or_else(|_| panic!("watchdog grammar for {lang:?} does not install"));
        }
    }

    #[test]
    fn parse_bounds_adversarial_input() {
        // A stray neume token drives tree-sitter error recovery into a
        // fan-out that does not complete within 30s on the unbounded
        // path; the watchdog must cancel it and return `Err` well
        // inside a fixed budget.
        let reg = Registry::global();
        let start = std::time::Instant::now();
        let result = reg.parse(Language::Neume, b")", "adversarial.neu");
        let elapsed = start.elapsed();
        assert!(
            matches!(result, Err(LanguageError::Parse(_))),
            "adversarial input must return LanguageError::Parse, got {result:?}",
        );
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "bounded parse took {elapsed:?}; the watchdog did not fire",
        );
    }

    #[test]
    fn parse_voice_declaration_yields_non_empty_schema() {
        let reg = Registry::global();
        let src = b"voice kick on drums = \"bd ~ bd ~\"\n";
        let schema = reg
            .parse(Language::Neume, src, "kick.neu")
            .expect("voice declaration parses");
        assert!(
            !schema.vertices.is_empty(),
            "voice declaration must yield at least one schema vertex"
        );
    }
}
