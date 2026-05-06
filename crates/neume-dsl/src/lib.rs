//! neume DSL: abstract syntax, tree-sitter walker, and unparser.
//!
//! This crate is the compile-time face of the language: take a `.neu`
//! source string, parse it via `neume_grammar::LANGUAGE`, walk the
//! resulting tree-sitter tree into a typed [`ast::Program`], and
//! optionally unparse a program back to canonical source.
//!
//! The AST tracks `python/neume/notation/dsl_ast.py` exactly. Every
//! recursive form lives in the [`ast::Expr`] or [`ast::Stmt`] enum,
//! tagged through serde's `#[serde(tag = ...)]` so JSON round-trips
//! match the legacy didactic `TaggedUnion` representation.

#![doc(html_root_url = "https://docs.rs/neume-dsl/0.0.0")]

pub mod ast;
pub mod mini;
pub mod unparse;
pub mod walk;

pub use crate::ast::{
    AttrEntry, AttrValue, BarRange, BindingModifier, BusTarget, BusTargetKind, DoStmt, EffectChain,
    EventKind, Expr, KwArg, MacroBody, MacroControl, MacroParam, MacroRange, MappingRule,
    MatchCase, MatchPattern, ModSource, Program, SceneAction, SensorIndex, SensorPat, Stmt,
    SurfaceClause, ZoomSelector,
};
pub use crate::mini::{
    MiniError, MiniNode, MiniOptions, drum_pitch, parse_mini, parse_mini_ast, resolve_token,
};
pub use crate::unparse::unparse;
pub use crate::walk::{WalkError, errors, parse, walk};
