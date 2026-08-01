//! Bidirectional language-view bridges.
//!
//! Each language ([`Language`]) is registered with
//! [`panproto_parse::ParserRegistry`] (foreign grammars via the
//! `group-music` feature; native neume via
//! [`crate::registry::Registry::new`]). Every view's parse goes
//! through that grammar's real tree-sitter parser into a
//! [`panproto_schema::Schema`]; every view's emit goes through the
//! corresponding `emit_with_protocol` / `pretty_with_protocol` path.
//!
//! Semantic translation lives in [`crate::routes`]. The modules here contain
//! grammar-specific score helpers, Tidal structural emission, and editor span
//! projections. No common program carrier or translation dispatch lives here.
//!
//! # Hard invariants for every view module in this directory
//!
//! These rules are inviolable. Any PR that adds code to a `*_view`
//! module under this `views/` tree, or to any `bridges/` module
//! consumed by these views, must satisfy them. Breaking them is a
//! correctness regression, not a style nit: the workspace's
//! cross-language fidelity on the declared executable subset relies
//! on this discipline.
//!
//! 1. **Never pattern-match on foreign source text.** No
//!    `s.starts_with("setcps")`, no `s.contains("\\new")`, no
//!    `s.strip_prefix("p ")`, no regex against `.hs`/`.ly`/`.scd`/
//!    `.csd` bytes. Foreign source is parsed through
//!    [`crate::Registry::parse`] into a
//!    [`panproto_schema::Schema`]; classification, navigation, and
//!    extraction all walk that schema.
//!
//! 2. **Never assemble foreign source by string concatenation.** No
//!    `format!("\\new Voice = \"{name}\" {{ ... }}")`, no
//!    `out.push_str("setcps (")`. Foreign emission builds a
//!    [`panproto_schema::SchemaBuilder`] and runs it through
//!    [`panproto_parse::ParserRegistry::pretty_with_protocol`].
//!    The grammar's pretty driver is the *only* component
//!    permitted to produce foreign-language byte output.
//!
//! 3. **The single allowed exception is encoding into
//!    `literal-value` constraints.** The schema's
//!    `SchemaBuilder::constraint(.., "literal-value", &str)` API
//!    takes a `String`; building that string (e.g. Haskell-quoting
//!    `"foo"` from `foo`) is encoding into the schema, not parsing
//!    a foreign source. Keep such helpers small, named
//!    descriptively, and contained to a single function per
//!    use-case.
//!
//! The `notes/playback-highlight-plan.md` file's architecture
//! section restates these as the R2/R3 invariants the workspace
//! has been pursuing since the language-view layer landed.

mod foreign_common;
mod native_pattern;

pub mod abc_view;
pub mod csound_view;
pub mod lilypond_view;
pub mod supercollider_view;
pub mod tidal_view;
pub mod voice_spans;
