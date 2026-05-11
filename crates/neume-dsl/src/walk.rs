//! Walk a tree-sitter parse tree into the neume DSL AST.

use thiserror::Error;
use tree_sitter::{Node, Parser, Tree};

use crate::ast::{
    AttrEntry, AttrValue, BarRange, BindingModifier, BusBody, BusTarget, BusTargetKind, DoStmt,
    EffectChain, EventKind, Expr, HandlerClause, ImprovState, KwArg, LensBody, LensRule, MacroBody,
    MacroControl, MacroParam, MacroRange, MappingRule, MatchCase, MatchPattern, ModSource, Program,
    ModuleParam, RecordField, SceneAction, SectionTheoryOverride, SectionUnit, SectionVoices,
    SensorIndex, SensorPat, SortExpr, Stmt, SurfaceClause, ZoomSelector,
};

/// Errors raised during the walk.
#[derive(Debug, Error)]
pub enum WalkError {
    /// The walker encountered an unknown node kind.
    #[error("unknown {position}: {kind} at byte {byte}")]
    UnknownNode {
        /// Where in the grammar the unknown node appeared.
        position: &'static str,
        /// The tree-sitter node `kind` string.
        kind: String,
        /// Source byte offset for diagnostics.
        byte: usize,
    },
    /// A required field was missing.
    #[error("{kind} missing required field `{field}`")]
    MissingField {
        /// Tree-sitter node kind.
        kind: String,
        /// Field name expected by the walker.
        field: &'static str,
    },
    /// A pitch atom didn't parse.
    #[error("invalid pitch atom `{token}`")]
    InvalidPitch {
        /// The pitch token text.
        token: String,
    },
    /// Tree-sitter language installation failed.
    #[error("could not install neume tree-sitter language")]
    LanguageInstall,
    /// Tree-sitter parse failed (returned `None`).
    #[error("tree-sitter parser returned no tree")]
    ParseFailed,
    /// Tree-sitter recovered from a syntax error but left ERROR or
    /// MISSING nodes in the tree, signalling unmatched input.
    #[error("syntax error at byte {byte}: {snippet}")]
    SyntaxError {
        /// Source byte offset of the first error node.
        byte: usize,
        /// Up-to-60-byte text snippet around the error site.
        snippet: String,
    },
}

/// UTF-8 slice of `source` covered by `node`.
fn text<'a>(node: Node<'_>, source: &'a [u8]) -> Result<&'a str, WalkError> {
    std::str::from_utf8(&source[node.start_byte()..node.end_byte()]).map_err(|_| {
        WalkError::UnknownNode {
            position: "non-utf8",
            kind: node.kind().to_owned(),
            byte: node.start_byte(),
        }
    })
}

#[allow(clippy::elidable_lifetime_names)]
fn named_children<'tree>(node: Node<'tree>) -> Vec<Node<'tree>> {
    let mut out = Vec::with_capacity(node.named_child_count());
    let mut walker = node.walk();
    for child in node.named_children(&mut walker) {
        out.push(child);
    }
    out
}

#[allow(clippy::elidable_lifetime_names)]
fn child_field<'tree>(node: Node<'tree>, field: &'static str) -> Result<Node<'tree>, WalkError> {
    node.child_by_field_name(field)
        .ok_or_else(|| WalkError::MissingField {
            kind: node.kind().to_owned(),
            field,
        })
}

#[allow(clippy::elidable_lifetime_names)]
fn child_field_optional<'tree>(node: Node<'tree>, field: &str) -> Option<Node<'tree>> {
    node.child_by_field_name(field)
}

#[allow(clippy::elidable_lifetime_names)]
fn children_field<'tree>(node: Node<'tree>, field: &str) -> Vec<Node<'tree>> {
    let mut walker = node.walk();
    node.children_by_field_name(field, &mut walker).collect()
}

const PITCH_OFFSETS: [(char, i32); 7] = [
    ('C', 0),
    ('D', 2),
    ('E', 4),
    ('F', 5),
    ('G', 7),
    ('A', 9),
    ('B', 11),
];

fn pitch_to_midi(token: &str) -> Result<i32, WalkError> {
    let mut chars = token.chars();
    let head = chars
        .next()
        .ok_or_else(|| WalkError::InvalidPitch {
            token: token.to_owned(),
        })?
        .to_ascii_uppercase();
    let pitch_class = PITCH_OFFSETS
        .iter()
        .find(|(c, _)| *c == head)
        .map(|(_, v)| *v)
        .ok_or_else(|| WalkError::InvalidPitch {
            token: token.to_owned(),
        })?;
    let mut rest = &token[head.len_utf8()..];
    let mut accidental = 0;
    if let Some(stripped) = rest.strip_prefix('#') {
        accidental = 1;
        rest = stripped;
    } else if let Some(stripped) = rest.strip_prefix('b') {
        if stripped
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || c == '-')
        {
            accidental = -1;
            rest = stripped;
        }
    }
    let octave: i32 = if rest.is_empty() {
        4
    } else {
        rest.parse().map_err(|_| WalkError::InvalidPitch {
            token: token.to_owned(),
        })?
    };
    Ok((octave + 1) * 12 + pitch_class + accidental)
}

fn walk_kwarg(node: Node<'_>, source: &[u8]) -> Result<KwArg, WalkError> {
    let key = text(child_field(node, "key")?, source)?.to_owned();
    let value = walk_expr(child_field(node, "value")?, source)?;
    Ok(KwArg { key, value })
}

#[allow(clippy::too_many_lines)]
fn walk_expr(node: Node<'_>, source: &[u8]) -> Result<Expr, WalkError> {
    let kind = node.kind();
    match kind {
        "pipe_expr" => Ok(Expr::Pipe {
            left: Box::new(walk_expr(child_field(node, "left")?, source)?),
            right: Box::new(walk_expr(child_field(node, "right")?, source)?),
        }),
        "compose_expr" => Ok(Expr::Compose {
            left: Box::new(walk_expr(child_field(node, "left")?, source)?),
            right: Box::new(walk_expr(child_field(node, "right")?, source)?),
        }),
        "stack_expr" => Ok(Expr::Stack {
            left: Box::new(walk_expr(child_field(node, "left")?, source)?),
            right: Box::new(walk_expr(child_field(node, "right")?, source)?),
        }),
        "binop_expr" => {
            let op = text(child_field(node, "op")?, source)?.to_owned();
            Ok(Expr::BinOp {
                op,
                left: Box::new(walk_expr(child_field(node, "left")?, source)?),
                right: Box::new(walk_expr(child_field(node, "right")?, source)?),
            })
        }
        "unary_expr" => {
            let op = text(child_field(node, "op")?, source)?.to_owned();
            Ok(Expr::Unary {
                op,
                operand: Box::new(walk_expr(child_field(node, "operand")?, source)?),
            })
        }
        "call_expr" => {
            let func = text(child_field(node, "func")?, source)?.to_owned();
            let mut args = Vec::new();
            let mut kwargs = Vec::new();
            for arg in children_field(node, "args") {
                if !arg.is_named() {
                    continue;
                }
                if arg.kind() == "kwarg" {
                    kwargs.push(walk_kwarg(arg, source)?);
                } else {
                    args.push(walk_expr(arg, source)?);
                }
            }
            Ok(Expr::Call { func, args, kwargs })
        }
        "field_expr" => Ok(Expr::FieldAccess {
            obj: Box::new(walk_expr(child_field(node, "object")?, source)?),
            field_name: text(child_field(node, "field")?, source)?.to_owned(),
        }),
        "index_expr" => Ok(Expr::Index {
            obj: Box::new(walk_expr(child_field(node, "object")?, source)?),
            index: Box::new(walk_expr(child_field(node, "index")?, source)?),
        }),
        "paren_expr" => {
            let inner =
                named_children(node)
                    .into_iter()
                    .next()
                    .ok_or_else(|| WalkError::MissingField {
                        kind: kind.to_owned(),
                        field: "<inner>",
                    })?;
            walk_expr(inner, source)
        }
        "list_expr" => {
            let items = named_children(node)
                .into_iter()
                .map(|c| walk_expr(c, source))
                .collect::<Result<_, _>>()?;
            Ok(Expr::ListExpr { items })
        }
        "tuple_expr" => {
            let items = named_children(node)
                .into_iter()
                .map(|c| walk_expr(c, source))
                .collect::<Result<_, _>>()?;
            Ok(Expr::TupleExpr { items })
        }
        "mini_string" => {
            let raw = text(node, source)?;
            let inner = raw
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(raw)
                .to_owned();
            Ok(Expr::MiniString { source: inner })
        }
        "string" => {
            let raw = text(node, source)?;
            let inner = raw
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .unwrap_or(raw)
                .to_owned();
            Ok(Expr::StringLit { value: inner })
        }
        "number_atom" => {
            let value_node = child_field(node, "value")?;
            let raw = text(value_node, source)?;
            let value: f64 = raw.parse().map_err(|_| WalkError::UnknownNode {
                position: "number_atom",
                kind: value_node.kind().to_owned(),
                byte: value_node.start_byte(),
            })?;
            let unit = child_field_optional(node, "unit")
                .map(|n| text(n, source).map(str::to_owned))
                .transpose()?
                .unwrap_or_default();
            Ok(Expr::Number {
                value,
                is_float: value_node.kind() == "float",
                unit,
            })
        }
        "fraction" => {
            let nums: Vec<i64> = named_children(node)
                .iter()
                .map(|c| {
                    text(*c, source).and_then(|t| {
                        t.parse().map_err(|_| WalkError::UnknownNode {
                            position: "fraction",
                            kind: c.kind().to_owned(),
                            byte: c.start_byte(),
                        })
                    })
                })
                .collect::<Result<_, _>>()?;
            if nums.len() < 2 {
                return Err(WalkError::MissingField {
                    kind: "fraction".to_owned(),
                    field: "denominator",
                });
            }
            Ok(Expr::Fraction {
                numerator: nums[0],
                denominator: nums[1],
            })
        }
        "pitch_atom" => {
            let raw = text(node, source)?.to_owned();
            let midi = pitch_to_midi(&raw)?;
            Ok(Expr::PitchAtom {
                midi,
                original: raw,
            })
        }
        "symbol" => {
            let raw = text(node, source)?;
            Ok(Expr::Symbol {
                name: raw.trim_start_matches(':').to_owned(),
            })
        }
        "identifier" => Ok(Expr::Identifier {
            name: text(node, source)?.to_owned(),
        }),
        "qualified_ident" => {
            let parts: Vec<String> = named_children(node)
                .into_iter()
                .filter(|c| c.kind() == "identifier")
                .map(|c| text(c, source).map(str::to_owned))
                .collect::<Result<_, _>>()?;
            Ok(Expr::QualifiedIdent { parts })
        }
        "if_expr" => Ok(Expr::If {
            cond: Box::new(walk_expr(child_field(node, "cond")?, source)?),
            then: Box::new(walk_expr(child_field(node, "then")?, source)?),
            otherwise: Box::new(walk_expr(child_field(node, "else")?, source)?),
        }),
        "let_expr" => Ok(Expr::Let {
            name: text(child_field(node, "name")?, source)?.to_owned(),
            value: Box::new(walk_expr(child_field(node, "value")?, source)?),
            body: Box::new(walk_expr(child_field(node, "body")?, source)?),
        }),
        "match_expr" => {
            let scrutinee = Box::new(walk_expr(child_field(node, "scrutinee")?, source)?);
            let cases = named_children(node)
                .into_iter()
                .filter(|c| c.kind() == "match_case")
                .map(|c| walk_match_case(c, source))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::Match { scrutinee, cases })
        }
        "do_expr" => {
            let body = named_children(node)
                .into_iter()
                .map(|c| walk_do_stmt(c, source))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::Do { body })
        }
        "quote_expr" => {
            let ref_node = child_field(node, "ref")?;
            let path = qualified_path(ref_node, source)?;
            Ok(Expr::Quote {
                path,
                lens: Box::new(walk_expr(child_field(node, "lens")?, source)?),
            })
        }
        "at_expr" => {
            let inner = Box::new(walk_expr(child_field(node, "expr")?, source)?);
            // The `range` field is a hidden zoom-selector; the
            // selector head + named subfields appear directly on the
            // at_expr node, so reuse walk_zoom_selector against the
            // parent.
            let range = walk_zoom_selector(node, source)?;
            Ok(Expr::At { inner, range })
        }
        "perform_expr" => {
            let op = text(child_field(node, "op")?, source)?.to_owned();
            let args = children_field(node, "args")
                .into_iter()
                .filter(Node::is_named)
                .map(|c| walk_expr(c, source))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::Perform { op, args })
        }
        "branch_expr" => {
            let tag_raw = text(child_field(node, "tag")?, source)?;
            let tag = tag_raw.trim_start_matches(':').to_owned();
            Ok(Expr::Branch {
                tag,
                body: Box::new(walk_expr(child_field(node, "body")?, source)?),
            })
        }
        "commit_expr" => {
            let tag_raw = text(child_field(node, "tag")?, source)?;
            Ok(Expr::Commit {
                tag: tag_raw.trim_start_matches(':').to_owned(),
            })
        }
        "arc_expr" => {
            let items_node = child_field(node, "items")?;
            let items = named_children(items_node)
                .into_iter()
                .map(|c| walk_expr(c, source))
                .collect::<Result<_, _>>()?;
            let curve_raw = text(child_field(node, "curve")?, source)?;
            Ok(Expr::Arc {
                items,
                curve: curve_raw.trim_start_matches(':').to_owned(),
            })
        }
        "automate_expr" => {
            let curve_raw = text(child_field(node, "curve")?, source)?;
            let from = Box::new(walk_expr(child_field(node, "from")?, source)?);
            let to = Box::new(walk_expr(child_field(node, "to")?, source)?);
            let span = Box::new(walk_expr(child_field(node, "span")?, source)?);
            let unit = text(child_field(node, "unit")?, source)?.to_owned();
            Ok(Expr::Automate {
                curve: curve_raw.trim_start_matches(':').to_owned(),
                from,
                to,
                span,
                unit,
            })
        }
        "loop_expr" => {
            let body = Box::new(walk_expr(child_field(node, "body")?, source)?);
            Ok(Expr::LoopForever { body })
        }
        "cycle_expr" => {
            let body = Box::new(walk_expr(child_field(node, "body")?, source)?);
            Ok(Expr::Cycle { body })
        }
        "weighted_choice_expr" => {
            let items_node = child_field(node, "items")?;
            let items = named_children(items_node)
                .into_iter()
                .map(|c| walk_expr(c, source))
                .collect::<Result<_, _>>()?;
            Ok(Expr::WeightedChoice { items })
        }
        "record_expr" => {
            let name_node = child_field(node, "name")?;
            let name = if name_node.kind() == "qualified_ident" {
                qualified_path(name_node, source)?
            } else {
                vec![text(name_node, source)?.to_owned()]
            };
            let fields = children_field(node, "fields")
                .into_iter()
                .filter(|c| c.kind() == "kwarg")
                .map(|c| walk_kwarg(c, source))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::RecordExpr { name, fields })
        }
        other => Err(WalkError::UnknownNode {
            position: "expression",
            kind: other.to_owned(),
            byte: node.start_byte(),
        }),
    }
}

fn qualified_path(node: Node<'_>, source: &[u8]) -> Result<Vec<String>, WalkError> {
    if node.kind() == "identifier" {
        Ok(vec![text(node, source)?.to_owned()])
    } else {
        Ok(named_children(node)
            .into_iter()
            .filter(|c| c.kind() == "identifier")
            .map(|c| text(c, source).map(str::to_owned))
            .collect::<Result<_, _>>()?)
    }
}

fn walk_match_case(node: Node<'_>, source: &[u8]) -> Result<MatchCase, WalkError> {
    let pat_node = child_field(node, "pat")?;
    let pat = walk_pattern(pat_node, source)?;
    let body = walk_expr(child_field(node, "body")?, source)?;
    Ok(MatchCase { pat, body })
}

fn walk_pattern(node: Node<'_>, source: &[u8]) -> Result<MatchPattern, WalkError> {
    match node.kind() {
        "identifier" => Ok(MatchPattern::Identifier {
            name: text(node, source)?.to_owned(),
        }),
        "symbol" => Ok(MatchPattern::Symbol {
            name: text(node, source)?.trim_start_matches(':').to_owned(),
        }),
        "integer" => Ok(MatchPattern::Integer {
            value: text(node, source)?
                .parse()
                .map_err(|_| WalkError::UnknownNode {
                    position: "match pattern",
                    kind: node.kind().to_owned(),
                    byte: node.start_byte(),
                })?,
        }),
        "string" => {
            let raw = text(node, source)?;
            Ok(MatchPattern::StringLit {
                value: raw
                    .strip_prefix('\'')
                    .and_then(|r| r.strip_suffix('\''))
                    .unwrap_or(raw)
                    .to_owned(),
            })
        }
        "_" => Ok(MatchPattern::Wildcard),
        other => Err(WalkError::UnknownNode {
            position: "match pattern",
            kind: other.to_owned(),
            byte: node.start_byte(),
        }),
    }
}

fn walk_do_stmt(node: Node<'_>, source: &[u8]) -> Result<DoStmt, WalkError> {
    // `_do_stmt` is a hidden choice; named-children on the parent
    // are the actual values. We disambiguate by looking for the
    // grammar's identifying keyword field name.
    if let Some(name_node) = node.child_by_field_name("name") {
        if let Some(value_node) = node.child_by_field_name("value") {
            // Could be either `let name = value` or `yield value`;
            // the `let` form is the only one with a name field.
            let _ = value_node;
            return Ok(DoStmt::Let {
                name: text(name_node, source)?.to_owned(),
                value: walk_expr(node.child_by_field_name("value").unwrap(), source)?,
            });
        }
    }
    if let Some(value_node) = node.child_by_field_name("value") {
        // `yield value`.
        return Ok(DoStmt::Yield {
            value: walk_expr(value_node, source)?,
        });
    }
    // Bare expression executed for its effect.
    Ok(DoStmt::Expr {
        value: walk_expr(node, source)?,
    })
}

fn walk_directive(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    Ok(Stmt::Directive {
        name: text(child_field(node, "name")?, source)?.to_owned(),
        value: walk_expr(child_field(node, "value")?, source)?,
    })
}

fn walk_theory(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    Ok(Stmt::TheoryDecl {
        axis: text(child_field(node, "axis")?, source)?.to_owned(),
        value: walk_expr(child_field(node, "value")?, source)?,
    })
}

fn walk_attr(node: Node<'_>, source: &[u8]) -> Result<AttrEntry, WalkError> {
    let key = text(child_field(node, "key")?, source)?.to_owned();
    let val_node = child_field(node, "value")?;
    let raw = text(val_node, source)?;
    let value = match val_node.kind() {
        "integer" => AttrValue::Integer(raw.parse().map_err(|_| WalkError::UnknownNode {
            position: "attr_entry",
            kind: val_node.kind().to_owned(),
            byte: val_node.start_byte(),
        })?),
        "float" => AttrValue::Float(raw.parse().map_err(|_| WalkError::UnknownNode {
            position: "attr_entry",
            kind: val_node.kind().to_owned(),
            byte: val_node.start_byte(),
        })?),
        "string" => AttrValue::String(
            raw.strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .unwrap_or(raw)
                .to_owned(),
        ),
        _ => AttrValue::Bare(raw.to_owned()),
    };
    Ok(AttrEntry { key, value })
}

fn walk_bus(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let attrs = if let Some(block) = child_field_optional(node, "attrs") {
        named_children(block)
            .into_iter()
            .filter(|c| c.kind() == "attr_entry")
            .map(|c| walk_attr(c, source))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };
    let body = if let Some(target_node) = child_field_optional(node, "target") {
        let target = match target_node.kind() {
            "device_target" => {
                let raw = text(child_field(target_node, "profile")?, source)?;
                BusTarget {
                    kind: BusTargetKind::Device,
                    value: strip_quotes(raw).to_owned(),
                }
            }
            "osc_target" => {
                let raw = text(child_field(target_node, "addr")?, source)?;
                BusTarget {
                    kind: BusTargetKind::Osc,
                    value: strip_quotes(raw).to_owned(),
                }
            }
            "cv_target" => BusTarget {
                kind: BusTargetKind::Cv,
                value: text(child_field(target_node, "pin")?, source)?.to_owned(),
            },
            "midi_target" => {
                let raw = text(child_field(target_node, "port")?, source)?;
                BusTarget {
                    kind: BusTargetKind::Midi,
                    value: strip_quotes(raw).to_owned(),
                }
            }
            "synth_target" => {
                // The grammar makes the preset string optional, so the
                // `preset` field may be absent. Empty value means "use
                // the built-in default patch".
                let value = match child_field_optional(target_node, "preset") {
                    Some(p) => strip_quotes(text(p, source)?).to_owned(),
                    None => String::new(),
                };
                BusTarget {
                    kind: BusTargetKind::Synth,
                    value,
                }
            }
            other => {
                return Err(WalkError::UnknownNode {
                    position: "bus_target",
                    kind: other.to_owned(),
                    byte: target_node.start_byte(),
                });
            }
        };
        BusBody::Target(target)
    } else {
        let proj_node = child_field(node, "projection")?;
        BusBody::Projection(walk_expr(proj_node, source)?)
    };
    Ok(Stmt::BusDecl { name, body, attrs })
}

fn walk_voice(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    Ok(Stmt::VoiceDecl {
        name: text(child_field(node, "name")?, source)?.to_owned(),
        bus: text(child_field(node, "bus")?, source)?.to_owned(),
        body: walk_expr(child_field(node, "body")?, source)?,
    })
}

fn walk_loop(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name_raw = text(child_field(node, "name")?, source)?;
    let name = strip_quotes(name_raw).to_owned();
    let voices = if child_field_optional(node, "voices_all").is_some() {
        SectionVoices::All
    } else if let Some(vn) = child_field_optional(node, "voices") {
        let names = named_children(vn)
            .into_iter()
            .filter(|c| c.kind() == "identifier")
            .map(|c| text(c, source).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?;
        SectionVoices::Named { names }
    } else {
        SectionVoices::Unspecified
    };
    Ok(Stmt::LoopDecl { name, voices })
}

fn walk_section(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let range_opt = child_field_optional(node, "range");
    let (unit, range) = if let Some(range_node) = range_opt {
        let br = BarRange {
            start: text(child_field(range_node, "start")?, source)?
                .parse()
                .map_err(|_| WalkError::UnknownNode {
                    position: "bar_range.start",
                    kind: range_node.kind().to_owned(),
                    byte: range_node.start_byte(),
                })?,
            end: text(child_field(range_node, "end")?, source)?
                .parse()
                .map_err(|_| WalkError::UnknownNode {
                    position: "bar_range.end",
                    kind: range_node.kind().to_owned(),
                    byte: range_node.start_byte(),
                })?,
        };
        let mut walker = node.walk();
        let unit_keyword = node
            .children(&mut walker)
            .find_map(|c| match c.utf8_text(source).ok() {
                Some("bars") => Some(SectionUnit::Bars),
                Some("cycles") => Some(SectionUnit::Cycles),
                Some("gongans") => Some(SectionUnit::Gongans),
                _ => None,
            })
            .ok_or_else(|| WalkError::UnknownNode {
                position: "section_decl.unit",
                kind: node.kind().to_owned(),
                byte: node.start_byte(),
            })?;
        (unit_keyword, Some(br))
    } else {
        (SectionUnit::Free, None)
    };
    let voices = if child_field_optional(node, "voices_all").is_some() {
        SectionVoices::All
    } else if let Some(vn) = child_field_optional(node, "voices") {
        let names = named_children(vn)
            .into_iter()
            .filter(|c| c.kind() == "identifier")
            .map(|c| text(c, source).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?;
        SectionVoices::Named { names }
    } else {
        SectionVoices::Unspecified
    };
    let strategy = child_field_optional(node, "strategy")
        .map(|n| text(n, source).map(str::to_owned))
        .transpose()?
        .unwrap_or_default();
    let scene = child_field_optional(node, "scene")
        .map(|n| text(n, source).map(str::to_owned))
        .transpose()?
        .unwrap_or_default();
    let intensity = child_field_optional(node, "intensity")
        .map(|n| walk_expr(n, source))
        .transpose()?;
    let theory_override = if let Some(axis_node) = child_field_optional(node, "theory_overrides") {
        let value_node = child_field(node, "theory_value")?;
        Some(SectionTheoryOverride {
            axis: text(axis_node, source)?.to_owned(),
            value: walk_expr(value_node, source)?,
        })
    } else {
        None
    };
    let name_raw = text(child_field(node, "name")?, source)?;
    let name = name_raw
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .unwrap_or(name_raw)
        .to_owned();
    Ok(Stmt::SectionDecl {
        name,
        unit,
        range,
        voices,
        strategy,
        scene,
        intensity,
        theory_override,
    })
}

fn walk_improv(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let kind = text(child_field(node, "kind")?, source)?.to_owned();
    let voices = children_field(node, "voices")
        .into_iter()
        .filter(|c| c.kind() == "identifier")
        .map(|c| text(c, source).map(str::to_owned))
        .collect::<Result<Vec<_>, _>>()?;
    let options = if let Some(on) = child_field_optional(node, "options") {
        named_children(on)
            .into_iter()
            .filter(|c| c.kind() == "kwarg")
            .map(|c| walk_kwarg(c, source))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };
    let seed = child_field_optional(node, "seed")
        .map(|n| walk_expr(n, source))
        .transpose()?;
    let state = children_field(node, "state")
        .into_iter()
        .filter(|c| c.kind() == "improv_state")
        .map(|c| walk_improv_state(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    let handler = if let Some(hn) = child_field_optional(node, "handler") {
        named_children(hn)
            .into_iter()
            .filter(|c| c.kind() == "handler_clause")
            .map(|c| walk_handler_clause(c, source))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };
    Ok(Stmt::ImprovDecl {
        kind,
        voices,
        options,
        seed,
        state,
        handler,
    })
}

fn walk_improv_state(node: Node<'_>, source: &[u8]) -> Result<ImprovState, WalkError> {
    Ok(ImprovState {
        name: text(child_field(node, "name")?, source)?.to_owned(),
        value: walk_expr(child_field(node, "value")?, source)?,
    })
}

fn walk_handler_clause(node: Node<'_>, source: &[u8]) -> Result<HandlerClause, WalkError> {
    let op = text(child_field(node, "op")?, source)?.to_owned();
    let params = children_field(node, "params")
        .into_iter()
        .filter(|c| c.kind() == "identifier")
        .map(|c| text(c, source).map(str::to_owned))
        .collect::<Result<Vec<_>, _>>()?;
    let body = walk_expr(child_field(node, "body")?, source)?;
    Ok(HandlerClause { op, params, body })
}

fn walk_lens(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let body = if let Some(body_node) = child_field_optional(node, "body") {
        LensBody::Short {
            expr: walk_expr(body_node, source)?,
        }
    } else {
        let source_name = text(child_field(node, "source")?, source)?.to_owned();
        let target_name = text(child_field(node, "target")?, source)?.to_owned();
        let rules = children_field(node, "rules")
            .into_iter()
            .filter(|c| c.kind() == "lens_rule")
            .map(|c| {
                Ok(LensRule {
                    lhs: walk_expr(child_field(c, "lhs")?, source)?,
                    rhs: walk_expr(child_field(c, "rhs")?, source)?,
                })
            })
            .collect::<Result<Vec<_>, WalkError>>()?;
        let complement = children_field(node, "complement")
            .into_iter()
            .filter(|c| c.kind() == "identifier")
            .map(|c| text(c, source).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?;
        LensBody::Long {
            source: source_name,
            target: target_name,
            rules,
            complement,
        }
    };
    Ok(Stmt::LensDecl { name, body })
}

fn walk_let(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    Ok(Stmt::LetDecl {
        name: text(child_field(node, "name")?, source)?.to_owned(),
        value: walk_expr(child_field(node, "value")?, source)?,
    })
}

fn walk_import(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let src_node = child_field(node, "source")?;
    let raw = text(src_node, source)?;
    let src_text = if src_node.kind() == "string" {
        raw.strip_prefix('\'')
            .and_then(|s| s.strip_suffix('\''))
            .unwrap_or(raw)
            .to_owned()
    } else {
        raw.to_owned()
    };
    let alias = child_field_optional(node, "alias")
        .map(|n| text(n, source).map(str::to_owned))
        .transpose()?
        .unwrap_or_default();
    Ok(Stmt::ImportDecl {
        source: src_text,
        alias,
    })
}

fn walk_export(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let names = children_field(node, "what")
        .into_iter()
        .filter(|c| c.kind() == "identifier")
        .map(|c| text(c, source).map(str::to_owned))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Stmt::ExportDecl { names })
}

/// Walk a zoom-selector. The grammar's `_zoom_selector` is hidden,
/// so its head literal (`section` / `voice` / `phrase` / `tick` /
/// `cycle`) and named fields appear directly under `parent`. We
/// scan `parent`'s children to find the head literal token, then
/// pull the matching fields.
fn walk_zoom_selector(parent: Node<'_>, source: &[u8]) -> Result<ZoomSelector, WalkError> {
    let mut head: Option<&str> = None;
    let mut walker = parent.walk();
    for child in parent.children(&mut walker) {
        match child.kind() {
            "section" | "voice" | "phrase" | "tick" | "cycle" => {
                head = Some(child.kind());
                break;
            }
            _ => {}
        }
    }
    match head {
        Some("section") => Ok(ZoomSelector::Section {
            name: strip_quotes(text(child_field(parent, "name")?, source)?).to_owned(),
        }),
        Some("voice") => {
            let name_raw = text(child_field(parent, "name")?, source)?;
            let name = strip_quotes(name_raw).to_owned();
            let inner = child_field_optional(parent, "inner")
                .map(|n| walk_zoom_selector(n, source))
                .transpose()?
                .map(Box::new);
            Ok(ZoomSelector::Voice { name, inner })
        }
        Some("phrase") => Ok(ZoomSelector::Phrase {
            name: strip_quotes(text(child_field(parent, "name")?, source)?).to_owned(),
        }),
        Some("tick") => Ok(ZoomSelector::Tick {
            range: walk_bar_range(child_field(parent, "range")?, source)?,
        }),
        Some("cycle") => Ok(ZoomSelector::Cycle {
            range: walk_bar_range(child_field(parent, "range")?, source)?,
        }),
        _ => Err(WalkError::MissingField {
            kind: parent.kind().to_owned(),
            field: "<zoom selector head>",
        }),
    }
}

fn walk_bar_range(node: Node<'_>, source: &[u8]) -> Result<BarRange, WalkError> {
    Ok(BarRange {
        start: text(child_field(node, "start")?, source)?
            .parse()
            .map_err(|_| WalkError::UnknownNode {
                position: "bar_range.start",
                kind: node.kind().to_owned(),
                byte: node.start_byte(),
            })?,
        end: text(child_field(node, "end")?, source)?
            .parse()
            .map_err(|_| WalkError::UnknownNode {
                position: "bar_range.end",
                kind: node.kind().to_owned(),
                byte: node.start_byte(),
            })?,
    })
}

fn strip_quotes(s: &str) -> &str {
    s.strip_prefix('\'')
        .and_then(|r| r.strip_suffix('\''))
        .unwrap_or(s)
}

fn walk_album(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    Ok(Stmt::AlbumDecl {
        name: text(child_field(node, "name")?, source)?.to_owned(),
        value: walk_expr(child_field(node, "value")?, source)?,
    })
}

fn walk_cue(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let raw = text(child_field(node, "name")?, source)?;
    Ok(Stmt::CueDecl {
        name: strip_quotes(raw).to_owned(),
        trigger: walk_expr(child_field(node, "trigger")?, source)?,
    })
}

fn walk_on_cue(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let raw = text(child_field(node, "name")?, source)?;
    Ok(Stmt::OnCueDecl {
        name: strip_quotes(raw).to_owned(),
        body: walk_expr(child_field(node, "body")?, source)?,
    })
}

fn walk_constraint(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let params = children_field(node, "params")
        .into_iter()
        .filter(|c| c.kind() == "identifier")
        .map(|c| text(c, source).map(str::to_owned))
        .collect::<Result<Vec<_>, _>>()?;
    let body = walk_expr(child_field(node, "body")?, source)?;
    Ok(Stmt::ConstraintDecl { name, params, body })
}

fn walk_zoom(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let selector = walk_zoom_selector(node, source)?;
    let body = children_field(node, "body")
        .into_iter()
        .map(|c| walk_stmt(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Stmt::ZoomBlock { selector, body })
}

fn walk_hook(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let event = text(child_field(node, "event")?, source)?.to_owned();
    let body = children_field(node, "body")
        .into_iter()
        .map(|c| walk_stmt(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Stmt::HookDecl { event, body })
}

fn walk_module(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let params = children_field(node, "params")
        .into_iter()
        .filter(|c| c.kind() == "module_param")
        .map(|c| walk_module_param(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    let extends = children_field(node, "extends")
        .into_iter()
        .map(|c| text(c, source).map(str::to_owned))
        .collect::<Result<Vec<_>, _>>()?;
    let exports = children_field(node, "exports")
        .into_iter()
        .filter(|c| c.kind() == "identifier")
        .map(|c| text(c, source).map(str::to_owned))
        .collect::<Result<Vec<_>, _>>()?;
    let body = children_field(node, "body")
        .into_iter()
        .map(|c| walk_stmt(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Stmt::ModuleDecl {
        name,
        params,
        extends,
        exports,
        body,
    })
}

fn walk_module_param(node: Node<'_>, source: &[u8]) -> Result<ModuleParam, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let sort = child_field_optional(node, "sort")
        .map(|n| text(n, source).map(str::to_owned))
        .transpose()?
        .unwrap_or_default();
    let default = child_field_optional(node, "default")
        .map(|n| walk_expr(n, source))
        .transpose()?;
    Ok(ModuleParam {
        name,
        sort,
        default,
    })
}

fn walk_macro(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let range = child_field_optional(node, "range")
        .map(|n| {
            let nums: Vec<f64> = named_children(n)
                .into_iter()
                .map(|c| {
                    text(c, source)?
                        .parse()
                        .map_err(|_| WalkError::UnknownNode {
                            position: "macro_range",
                            kind: c.kind().to_owned(),
                            byte: c.start_byte(),
                        })
                })
                .collect::<Result<_, _>>()?;
            if nums.len() < 2 {
                return Err(WalkError::MissingField {
                    kind: "macro_range".into(),
                    field: "<lo,hi>",
                });
            }
            Ok(MacroRange {
                lo: nums[0],
                hi: nums[1],
            })
        })
        .transpose()?;
    let params = children_field(node, "params")
        .into_iter()
        .filter(|c| c.kind() == "macro_param")
        .map(|c| walk_macro_param(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    let body = if let Some(body_node) = child_field_optional(node, "body") {
        MacroBody::Expr {
            body: walk_expr(body_node, source)?,
        }
    } else {
        let rows = children_field(node, "controls")
            .into_iter()
            .filter(|c| c.kind() == "macro_control")
            .map(|c| walk_macro_control(c, source))
            .collect::<Result<Vec<_>, _>>()?;
        MacroBody::Controls { rows }
    };
    Ok(Stmt::MacroDecl {
        name,
        range,
        params,
        body,
    })
}

fn walk_macro_param(node: Node<'_>, source: &[u8]) -> Result<MacroParam, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let sort = child_field_optional(node, "sort")
        .map(|n| text(n, source).map(str::to_owned))
        .transpose()?;
    let default = child_field_optional(node, "default")
        .map(|n| walk_expr(n, source))
        .transpose()?;
    Ok(MacroParam {
        name,
        sort,
        default,
    })
}

fn walk_macro_control(node: Node<'_>, source: &[u8]) -> Result<MacroControl, WalkError> {
    let target = qualified_path(child_field(node, "target")?, source)?;
    let range_low = walk_expr(child_field(node, "range_low")?, source)?;
    let range_high = walk_expr(child_field(node, "range_high")?, source)?;
    let unit = child_field_optional(node, "unit")
        .map(|n| text(n, source).map(str::to_owned))
        .transpose()?;
    Ok(MacroControl {
        target,
        range_low,
        range_high,
        unit,
    })
}

fn walk_mod(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let source_node = child_field(node, "source")?;
    let source_v = match source_node.kind() {
        "lfo_source" => {
            let kwargs = named_children(source_node)
                .into_iter()
                .filter(|c| c.kind() == "kwarg")
                .map(|c| walk_kwarg(c, source))
                .collect::<Result<Vec<_>, _>>()?;
            ModSource::Lfo { kwargs }
        }
        "env_source" => {
            let mut kwargs = Vec::new();
            let mut trigger: Option<Expr> = None;
            for child in named_children(source_node) {
                if child.kind() == "kwarg" {
                    kwargs.push(walk_kwarg(child, source)?);
                } else {
                    trigger = Some(walk_expr(child, source)?);
                }
            }
            ModSource::Env { kwargs, trigger }
        }
        "follow_source" => {
            let src = walk_expr(child_field(source_node, "source")?, source)?;
            let kwargs = named_children(source_node)
                .into_iter()
                .filter(|c| c.kind() == "kwarg")
                .map(|c| walk_kwarg(c, source))
                .collect::<Result<Vec<_>, _>>()?;
            ModSource::Follow {
                source: src,
                kwargs,
            }
        }
        "cc_source" => {
            let n = text(child_field(source_node, "number")?, source)?
                .parse()
                .map_err(|_| WalkError::UnknownNode {
                    position: "cc_source",
                    kind: source_node.kind().to_owned(),
                    byte: source_node.start_byte(),
                })?;
            ModSource::Cc { number: n }
        }
        _ => ModSource::Expr {
            body: walk_expr(source_node, source)?,
        },
    };
    Ok(Stmt::ModDecl {
        name,
        source: source_v,
    })
}

fn walk_send(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let kind = text(child_field(node, "kind")?, source)?.to_owned();
    let kwargs = named_children(node)
        .into_iter()
        .filter(|c| c.kind() == "kwarg")
        .map(|c| walk_kwarg(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Stmt::SendDecl {
        name,
        chain: EffectChain { kind, kwargs },
    })
}

fn walk_scene(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let raw = text(child_field(node, "name")?, source)?;
    let name = strip_quotes(raw).to_owned();
    let body = named_children(node)
        .into_iter()
        .filter(|c| matches!(c.kind(), "scene_mute" | "scene_unmute" | "scene_set"))
        .map(|c| walk_scene_action(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Stmt::SceneDecl { name, body })
}

fn walk_scene_action(node: Node<'_>, source: &[u8]) -> Result<SceneAction, WalkError> {
    match node.kind() {
        "scene_mute" => {
            let voices = ident_list_voices(child_field(node, "voices")?, source)?;
            Ok(SceneAction::Mute { voices })
        }
        "scene_unmute" => {
            let voices = match child_field_optional(node, "voices") {
                Some(n) => Some(ident_list_voices(n, source)?),
                None => None,
            };
            Ok(SceneAction::Unmute { voices })
        }
        "scene_set" => {
            let target = qualified_path(child_field(node, "target")?, source)?;
            let value = walk_expr(child_field(node, "value")?, source)?;
            Ok(SceneAction::Set { target, value })
        }
        other => Err(WalkError::UnknownNode {
            position: "scene action",
            kind: other.to_owned(),
            byte: node.start_byte(),
        }),
    }
}

fn ident_list_voices(node: Node<'_>, source: &[u8]) -> Result<Vec<String>, WalkError> {
    named_children(node)
        .into_iter()
        .filter(|c| c.kind() == "identifier")
        .map(|c| text(c, source).map(str::to_owned))
        .collect::<Result<_, _>>()
}

fn walk_device(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let profile = qualified_path(child_field(node, "profile")?, source)?;
    let attrs = named_children(node)
        .into_iter()
        .filter(|c| c.kind() == "attr_entry")
        .map(|c| walk_attr(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Stmt::DeviceDecl {
        name,
        profile,
        attrs,
    })
}

fn walk_surface(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let mut body = Vec::new();
    let total = u32::try_from(node.child_count()).unwrap_or(u32::MAX);
    for i in 0..total {
        let Some(child) = node.child(i) else { continue };
        let Some(field_name) = node.field_name_for_child(i) else {
            continue;
        };
        match field_name {
            "layout" => body.push(SurfaceClause::Layout {
                body: walk_expr(child, source)?,
            }),
            "protocol" => {
                let raw = text(child, source)?;
                body.push(SurfaceClause::ControlProtocol {
                    protocol: strip_quotes(raw).to_owned(),
                });
            }
            "caps" => body.push(SurfaceClause::Caps {
                body: walk_expr(child, source)?,
            }),
            _ => {}
        }
    }
    Ok(Stmt::SurfaceDecl { name, body })
}

fn walk_mapping(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let surface = text(child_field(node, "surface")?, source)?.to_owned();
    let kind_text = text(child_field(node, "kind")?, source)?;
    let is_bind = kind_text == ":=";
    let rules = named_children(node)
        .into_iter()
        .filter(|c| matches!(c.kind(), "binding_rule" | "event_rule"))
        .map(|c| walk_mapping_rule(c, source))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Stmt::MappingDecl {
        surface,
        is_bind,
        rules,
    })
}

fn walk_mapping_rule(node: Node<'_>, source: &[u8]) -> Result<MappingRule, WalkError> {
    match node.kind() {
        "binding_rule" => {
            let sensor = walk_sensor_pat(node, source)?;
            let target = walk_expr(child_field(node, "target")?, source)?;
            let modifiers = match child_field_optional(node, "modifiers") {
                Some(m) => named_children(m)
                    .into_iter()
                    .filter(|c| c.kind() == "binding_modifier")
                    .map(|c| walk_binding_modifier(c, source))
                    .collect::<Result<Vec<_>, _>>()?,
                None => Vec::new(),
            };
            Ok(MappingRule::Binding {
                sensor,
                target,
                modifiers,
            })
        }
        "event_rule" => {
            let event_text = text(child_field(node, "event")?, source)?;
            let event = match event_text {
                "press" => EventKind::Press,
                "release" => EventKind::Release,
                "hold" => EventKind::Hold,
                _ => {
                    return Err(WalkError::UnknownNode {
                        position: "event_rule.event",
                        kind: event_text.to_owned(),
                        byte: node.start_byte(),
                    });
                }
            };
            let sensor = walk_sensor_pat(node, source)?;
            let duration_ms = child_field_optional(node, "duration")
                .map(|n| walk_expr(n, source))
                .transpose()?;
            let action = walk_expr(child_field(node, "action")?, source)?;
            Ok(MappingRule::Event {
                event,
                sensor,
                duration_ms,
                action: Box::new(action),
            })
        }
        other => Err(WalkError::UnknownNode {
            position: "mapping rule",
            kind: other.to_owned(),
            byte: node.start_byte(),
        }),
    }
}

fn walk_sensor_pat(parent: Node<'_>, source: &[u8]) -> Result<SensorPat, WalkError> {
    let kind_node = child_field(parent, "kind")?;
    let kind = text(kind_node, source)?.to_owned();
    let index_children: Vec<Node<'_>> = children_field(parent, "index")
        .into_iter()
        .filter(Node::is_named)
        .collect();
    let index = if index_children.is_empty() {
        None
    } else {
        Some(walk_sensor_index_from_children(parent, &index_children, source)?)
    };
    Ok(SensorPat { kind, index })
}

fn walk_sensor_index_from_children(
    parent: Node<'_>,
    children: &[Node<'_>],
    source: &[u8],
) -> Result<SensorIndex, WalkError> {
    if children.len() == 1 {
        return walk_sensor_index(children[0], source);
    }
    let all_ints = children.iter().all(|c| c.kind() == "integer");
    if all_ints {
        let values: Vec<i64> = children
            .iter()
            .map(|c| {
                text(*c, source)?
                    .parse()
                    .map_err(|_| WalkError::UnknownNode {
                        position: "sensor_index integer list",
                        kind: c.kind().to_owned(),
                        byte: c.start_byte(),
                    })
            })
            .collect::<Result<_, _>>()?;
        let saw_bracket = {
            let mut walker = parent.walk();
            parent
                .children(&mut walker)
                .any(|c| c.kind() == "[")
        };
        if children.len() == 2 && !saw_bracket {
            return Ok(SensorIndex::Pair {
                row: values[0],
                col: values[1],
            });
        }
        return Ok(SensorIndex::List { values });
    }
    let all_ranges = children.iter().all(|c| c.kind() == "bar_range");
    if all_ranges && children.len() == 2 {
        let rows = walk_bar_range(children[0], source)?;
        let cols = walk_bar_range(children[1], source)?;
        return Ok(SensorIndex::RangePair { rows, cols });
    }
    Err(WalkError::UnknownNode {
        position: "sensor_index (multi)",
        kind: children[0].kind().to_owned(),
        byte: children[0].start_byte(),
    })
}

fn walk_sensor_index(node: Node<'_>, source: &[u8]) -> Result<SensorIndex, WalkError> {
    match node.kind() {
        "integer" => Ok(SensorIndex::Integer {
            value: text(node, source)?
                .parse()
                .map_err(|_| WalkError::UnknownNode {
                    position: "sensor_index integer",
                    kind: node.kind().to_owned(),
                    byte: node.start_byte(),
                })?,
        }),
        "symbol" => Ok(SensorIndex::Symbol {
            name: text(node, source)?.trim_start_matches(':').to_owned(),
        }),
        "bar_range" => Ok(SensorIndex::Range {
            range: walk_bar_range(node, source)?,
        }),
        _ => {
            let kids = named_children(node);
            if !kids.is_empty() && kids.iter().all(|c| c.kind() == "integer") {
                let values: Vec<i64> = kids
                    .iter()
                    .map(|c| {
                        text(*c, source)?
                            .parse()
                            .map_err(|_| WalkError::UnknownNode {
                                position: "sensor_index list/pair",
                                kind: c.kind().to_owned(),
                                byte: c.start_byte(),
                            })
                    })
                    .collect::<Result<_, _>>()?;
                if kids.len() == 2 {
                    return Ok(SensorIndex::Pair {
                        row: values[0],
                        col: values[1],
                    });
                }
                return Ok(SensorIndex::List { values });
            }
            if kids.len() == 2 && kids.iter().all(|c| c.kind() == "bar_range") {
                let rows = walk_bar_range(kids[0], source)?;
                let cols = walk_bar_range(kids[1], source)?;
                return Ok(SensorIndex::RangePair { rows, cols });
            }
            Err(WalkError::UnknownNode {
                position: "sensor_index",
                kind: node.kind().to_owned(),
                byte: node.start_byte(),
            })
        }
    }
}

fn walk_binding_modifier(node: Node<'_>, source: &[u8]) -> Result<BindingModifier, WalkError> {
    let key = text(child_field(node, "key")?, source)?.to_owned();
    let value = child_field_optional(node, "value")
        .map(|n| walk_expr(n, source))
        .transpose()?;
    Ok(BindingModifier { key, value })
}

fn walk_stmt(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    match node.kind() {
        "directive" => walk_directive(node, source),
        "theory_decl" => walk_theory(node, source),
        "bus_decl" => walk_bus(node, source),
        "voice_decl" => walk_voice(node, source),
        "section_decl" => walk_section(node, source),
        "loop_decl" => walk_loop(node, source),
        "improv_decl" => walk_improv(node, source),
        "lens_decl" => walk_lens(node, source),
        "let_decl" => walk_let(node, source),
        "import_decl" => walk_import(node, source),
        "export_decl" => walk_export(node, source),
        "module_decl" => walk_module(node, source),
        "cue_decl" => walk_cue(node, source),
        "on_cue_decl" => walk_on_cue(node, source),
        "constraint_decl" => walk_constraint(node, source),
        "zoom_block" => walk_zoom(node, source),
        "hook_decl" => walk_hook(node, source),
        "album_decl" => walk_album(node, source),
        "macro_decl" => walk_macro(node, source),
        "mod_decl" => walk_mod(node, source),
        "send_decl" => walk_send(node, source),
        "scene_decl" => walk_scene(node, source),
        "device_decl" => walk_device(node, source),
        "surface_decl" => walk_surface(node, source),
        "mapping_decl" => walk_mapping(node, source),
        "record_decl" => walk_record(node, source),
        other => Err(WalkError::UnknownNode {
            position: "top-level statement",
            kind: other.to_owned(),
            byte: node.start_byte(),
        }),
    }
}

fn walk_record(node: Node<'_>, source: &[u8]) -> Result<Stmt, WalkError> {
    let name = text(child_field(node, "name")?, source)?.to_owned();
    let fields = children_field(node, "fields")
        .into_iter()
        .filter(|c| c.kind() == "record_field")
        .map(|c| {
            let fname = text(child_field(c, "name")?, source)?.to_owned();
            let sort = walk_sort_expr(child_field(c, "sort")?, source)?;
            Ok(RecordField { name: fname, sort })
        })
        .collect::<Result<Vec<_>, WalkError>>()?;
    Ok(Stmt::RecordDecl { name, fields })
}

fn walk_sort_expr(node: Node<'_>, source: &[u8]) -> Result<SortExpr, WalkError> {
    match node.kind() {
        "identifier" => Ok(SortExpr::Identifier {
            name: text(node, source)?.to_owned(),
        }),
        "qualified_ident" => {
            let parts = qualified_path(node, source)?;
            Ok(SortExpr::Qualified { parts })
        }
        "sort_index" => {
            let base_node = child_field(node, "base")?;
            let base = if base_node.kind() == "qualified_ident" {
                qualified_path(base_node, source)?
            } else {
                vec![text(base_node, source)?.to_owned()]
            };
            let params = children_field(node, "params")
                .into_iter()
                .filter(Node::is_named)
                .map(|c| walk_sort_expr(c, source))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(SortExpr::Index { base, params })
        }
        other => Err(WalkError::UnknownNode {
            position: "sort_expr",
            kind: other.to_owned(),
            byte: node.start_byte(),
        }),
    }
}

/// Walk a tree-sitter `Tree` over the given UTF-8 `source` into a typed
/// [`Program`].
pub fn walk(tree: &Tree, source: &[u8]) -> Result<Program, WalkError> {
    let root = tree.root_node();
    let mut statements = Vec::with_capacity(root.named_child_count());
    for child in named_children(root) {
        statements.push(walk_stmt(child, source)?);
    }
    Ok(Program { statements })
}

/// Convenience: parse `source` with the bundled neume grammar and walk
/// the resulting tree.
///
/// Errors with [`WalkError::SyntaxError`] if tree-sitter recovered from
/// a syntax error but left an `ERROR` or `MISSING` node in the tree.
pub fn parse(source: &str) -> Result<Program, WalkError> {
    let mut parser = Parser::new();
    parser
        .set_language(&neume_grammar::LANGUAGE.into())
        .map_err(|_| WalkError::LanguageInstall)?;
    let tree = parser.parse(source, None).ok_or(WalkError::ParseFailed)?;
    if let Some(err) = first_error(tree.root_node()) {
        let start = err.start_byte();
        let end = err.end_byte().min(start + 60).min(source.len());
        let snippet = source.get(start..end).unwrap_or("").to_owned();
        return Err(WalkError::SyntaxError {
            byte: start,
            snippet,
        });
    }
    walk(&tree, source.as_bytes())
}

fn first_error(node: Node<'_>) -> Option<Node<'_>> {
    if node.is_error() || node.is_missing() || node.kind() == "ERROR" {
        return Some(node);
    }
    let mut walker = node.walk();
    for child in node.children(&mut walker) {
        if let Some(e) = first_error(child) {
            return Some(e);
        }
    }
    None
}

/// Yield every ERROR node in `tree`, in source order.
pub fn errors(tree: &Tree) -> Vec<Node<'_>> {
    fn scan<'tree>(node: Node<'tree>, out: &mut Vec<Node<'tree>>) {
        if node.is_error() || node.kind() == "ERROR" {
            out.push(node);
        }
        let mut walker = node.walk();
        for child in node.children(&mut walker) {
            scan(child, out);
        }
    }
    let mut out = Vec::new();
    scan(tree.root_node(), &mut out);
    out
}
