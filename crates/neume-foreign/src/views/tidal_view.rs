//! Tidal Cycles view — fully grammar-driven emit, real Tidal parse.
//!
//! ## Emit
//!
//! `emit` builds a single [`panproto_schema::AbstractSchema`] over
//! the registered `haskell` grammar covering the entire Tidal
//! program — the `setcps (N/60/4)` tempo preamble, every
//! `p "name" $ s "..." # bus "..."` binding — and runs it through
//! [`panproto_parse::ParserRegistry::pretty_with_protocol`]. No
//! `format!`, no `push_str`. The Haskell grammar uses named-field
//! edges (`constructor`/`argument` on `apply`,
//! `left_operand`/`operator`/`right_operand` on `infix`,
//! `expression` on `parens`, etc.), so the SchemaBuilder
//! construction is heavier than for grammars with simple child_of
//! edges, but the pattern is the same: build the typed tree, hand
//! it to the grammar.
//!
//! The surface kind `apply` is grammar-alias-only: four grammar
//! rules (`_class_apply`, `_exp_apply`, `_pat_apply`, `_type_apply`)
//! collapse to it via `alias(.., "apply")`. The pretty driver builds
//! its alias map by iterating the grammar rules in lexical order (the
//! rule table is a `BTreeMap`) and keeping the first source per alias,
//! so `apply` resolves to `_class_apply`, whose head-position field is
//! named `constructor` (only `_exp_apply`/`_pat_apply` name it
//! `function`). Every one of these rules renders identically as
//! `<head> <arg>`, so the head vertex is wired under a `constructor`
//! edge to match the field the driver walks; the emitted text
//! (`p "kick"`) is the same function-application byte sequence a
//! `function`-field source would produce, and re-parses in expression
//! context to an `apply` whose head the parser reports under `function`.
//!
//! ## Parse
//!
//! `parse` delegates to the existing
//! [`crate::bridges::tidal_full::tidal_to_connections`] schema
//! walker — same grammar, same canonical Tidal idioms it has
//! always recognised (`p "name"` / `d1` channel bindings, the `s`
//! / `n` / `note` / `sound` / `neume` pattern-source functions,
//! the `$`-chained transform stack, the `#`-chained control
//! merges). Each [`TidalConnection`] becomes one [`VoiceView`].
//!
//! ## Round-trip
//!
//! For every [`ProgramView`] whose voice bodies are either
//! mini-notation literals or arbitrary expressions, `parse(emit(pv))
//! == pv` modulo whitespace. The cross-language round-trip suite in
//! `tests/e2e_translation.rs` exercises this over every lossless
//! language pair; the tests in this module pin Tidal-specific
//! assertions (`p "kick" $ s "bd ~ bd ~" # bus "drums"`-shaped
//! output, full grammar-driven re-parse).

use std::collections::BTreeMap;

use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, Schema, SchemaBuilder};

use crate::bridges::tidal_full::{ChannelKind, TidalConnection, tidal_to_connections};
use crate::registry::{Language, LanguageError, Registry};

use super::{ProgramView, VoiceView};

/// Emit a [`ProgramView`] as Tidal Cycles (Haskell-host) source via
/// one SchemaBuilder → `pretty_with_protocol` pass.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when schema construction or the
/// grammar's pretty pass fails.
pub fn emit(pv: &ProgramView) -> Result<String, LanguageError> {
    emit_inner(pv).map_err(LanguageError::Parse)
}

fn emit_inner(pv: &ProgramView) -> Result<String, String> {
    let proto = haskell_protocol();
    let mut b = SchemaBuilder::new(&proto);
    let mut counter: usize = 0;

    // Root: `haskell` -> declarations field -> a single
    // `declarations` vertex collecting every top-level binding.
    b = b
        .vertex("root", "haskell", None)
        .map_err(|e| format!("schema: {e}"))?
        .vertex("decls", "declarations", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge("root", "decls", "declarations", None)
        .map_err(|e| format!("schema: {e}"))?;

    // setcps preamble (if a tempo is set). The idiomatic Tidal
    // tempo expression is `setcps (bpm / 60 / 4)`; we use
    // `setcps $ bpm / 60 / 4` instead because `$` has lowest
    // operator precedence in Haskell and therefore associates the
    // entire right-hand-side as the apply's argument, semantically
    // equivalent to the parens form without the punctuation node
    // (the panproto-parse haskell pretty driver renders a
    // hand-built `parens` vertex as just its inner expression with
    // no enclosing punctuation; the `$`-shape sidesteps that by
    // using only infix nodes the driver already renders correctly).
    if let Some(bpm) = pv.bpm {
        let splice = next_id(&mut counter);
        b = b
            .vertex(&splice, "top_splice", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("decls", &splice, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
        let setcps_var = next_id(&mut counter);
        take_mut(&mut b, |bld| {
            bld.vertex(&setcps_var, "variable", None)
                .expect("setcps variable")
                .constraint(&setcps_var, "literal-value", "setcps")
        });
        let chain = build_infix_chain(
            &mut b,
            &mut counter,
            &[
                InfixAtom::Integer(bpm.to_string()),
                InfixAtom::Op("/"),
                InfixAtom::Integer("60".into()),
                InfixAtom::Op("/"),
                InfixAtom::Integer("4".into()),
            ],
        )?;
        let dollar = build_dollar_infix(&mut b, &mut counter, setcps_var, chain)?;
        b = b
            .edge(&splice, &dollar, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
    }

    // One top_splice per voice.
    for v in &pv.voices {
        let splice = next_id(&mut counter);
        b = b
            .vertex(&splice, "top_splice", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("decls", &splice, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
        let voice_root = build_voice_expr(&mut b, &mut counter, v)?;
        b = b
            .edge(&splice, &voice_root, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
    }

    let schema = b.build_abstract().map_err(|e| format!("schema: {e}"))?;
    let bytes = Registry::global()
        .inner()
        .pretty_with_protocol("haskell", &schema, &LayoutPolicy::default())
        .map_err(|e| format!("pretty: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("utf8: {e}"))
}

fn haskell_protocol() -> Protocol {
    Protocol {
        name: "haskell".into(),
        schema_theory: "ThHaskell".into(),
        instance_theory: "ThHaskellInstance".into(),
        ..Protocol::default()
    }
}

fn next_id(counter: &mut usize) -> String {
    let id = format!("h{counter}");
    *counter += 1;
    id
}

// ─────────────────────────────────────────────────────────────────────
//   Haskell-AST construction helpers
//
//   Each helper takes the builder by `&mut`, mutates it in place,
//   and returns the vertex id of the constructed expression so the
//   caller can wire it as a child / operand / argument.
// ─────────────────────────────────────────────────────────────────────

/// `constructor` / `argument` payload for an `apply` node.
enum AppFn<'a> {
    Variable(&'a str),
}

enum AppArg {
    /// `arg "literal-text-incl-quotes"`  — a `literal` -> `string` chain.
    StringLit(String),
}

enum InfixAtom {
    Integer(String),
    Op(&'static str),
}

struct ApplyArgs<'a> {
    function: AppFn<'a>,
    argument: AppArg,
}

fn build_apply(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    args: ApplyArgs<'_>,
) -> Result<String, String> {
    let apply_id = next_id(counter);
    take_mut(b, |bld| {
        bld.vertex(&apply_id, "apply", None).expect("apply vertex")
    });

    // function
    let fn_id = match args.function {
        AppFn::Variable(name) => {
            let id = next_id(counter);
            take_mut(b, |bld| {
                bld.vertex(&id, "variable", None)
                    .expect("variable vertex")
                    .constraint(&id, "literal-value", name)
            });
            id
        }
    };
    take_mut(b, |bld| {
        bld.edge(&apply_id, &fn_id, "constructor", None)
            .expect("constructor edge")
    });

    // argument
    let arg_id = build_app_arg(b, counter, args.argument)?;
    take_mut(b, |bld| {
        bld.edge(&apply_id, &arg_id, "argument", None)
            .expect("argument edge")
    });

    Ok(apply_id)
}

fn build_app_arg(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    arg: AppArg,
) -> Result<String, String> {
    match arg {
        AppArg::StringLit(text) => build_string_literal(b, counter, &text),
    }
}

/// Build a `literal` -> `string` chain with the quoted literal text
/// (e.g. `"\"kick\""`). The Haskell grammar's `string` vertex
/// stores the entire quoted form in `literal-value`.
fn build_string_literal(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    quoted_text: &str,
) -> Result<String, String> {
    let lit_id = next_id(counter);
    let str_id = next_id(counter);
    take_mut(b, |bld| {
        bld.vertex(&lit_id, "literal", None)
            .expect("literal vertex")
            .vertex(&str_id, "string", None)
            .expect("string vertex")
            .edge(&lit_id, &str_id, "child_of", None)
            .expect("literal -> string edge")
            .constraint(&str_id, "literal-value", quoted_text)
    });
    Ok(lit_id)
}

/// Build a left-associative infix chain like `a op b op c op d` as
/// `infix(a, op, infix(b, op, infix(c, op, d)))`.
fn build_infix_chain(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    atoms: &[InfixAtom],
) -> Result<String, String> {
    if atoms.is_empty() {
        return Err("empty infix chain".into());
    }
    if atoms.len() == 1 {
        return build_infix_atom(b, counter, &atoms[0]);
    }
    if atoms.len() < 3 || (atoms.len() % 2) != 1 {
        return Err(format!(
            "infix chain must alternate operand/op/operand; got {} atoms",
            atoms.len()
        ));
    }
    let left = build_infix_atom(b, counter, &atoms[0])?;
    let op_text = match &atoms[1] {
        InfixAtom::Op(s) => *s,
        _ => return Err("expected operator in infix chain".into()),
    };
    let right = build_infix_chain(b, counter, &atoms[2..])?;
    let infix_id = next_id(counter);
    let op_id = next_id(counter);
    take_mut(b, |bld| {
        bld.vertex(&infix_id, "infix", None)
            .expect("infix vertex")
            .vertex(&op_id, "operator", None)
            .expect("operator vertex")
            .constraint(&op_id, "literal-value", op_text)
            .edge(&infix_id, &left, "left_operand", None)
            .expect("left_operand edge")
            .edge(&infix_id, &op_id, "operator", None)
            .expect("operator edge")
            .edge(&infix_id, &right, "right_operand", None)
            .expect("right_operand edge")
    });
    Ok(infix_id)
}

fn build_infix_atom(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    atom: &InfixAtom,
) -> Result<String, String> {
    match atom {
        InfixAtom::Integer(n) => {
            let lit_id = next_id(counter);
            let int_id = next_id(counter);
            take_mut(b, |bld| {
                bld.vertex(&lit_id, "literal", None)
                    .expect("literal vertex")
                    .vertex(&int_id, "integer", None)
                    .expect("integer vertex")
                    .edge(&lit_id, &int_id, "child_of", None)
                    .expect("literal -> integer edge")
                    .constraint(&int_id, "literal-value", n)
            });
            Ok(lit_id)
        }
        InfixAtom::Op(_) => Err("operator atom at operand position".into()),
    }
}

/// Build the full `p "name" $ source-fn "body" # ctrl1 "..." # ctrl2 "..." ...`
/// expression tree for one voice. Returns the id of the outermost
/// infix node (or the apply itself, if no `#`-chained controls).
fn build_voice_expr(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    v: &VoiceView,
) -> Result<String, String> {
    let (source_fn, mini_source) = decompose_body(&v.body);

    // p "name"
    let p_apply = build_apply(
        b,
        counter,
        ApplyArgs {
            function: AppFn::Variable("p"),
            argument: AppArg::StringLit(quote(&v.name)),
        },
    )?;

    // <source_fn> "body"
    let source_apply = build_apply_owned(
        b,
        counter,
        &source_fn,
        AppArg::StringLit(quote(&mini_source)),
    )?;

    // Controls: bus carrier, then any user-controls in name-sorted order.
    let mut controls: BTreeMap<String, String> = BTreeMap::new();
    controls.insert("bus".into(), v.bus.clone());

    // Build the source `#`-chain right-to-left.
    let mut right_side = source_apply;
    for (name, mini) in &controls {
        let ctrl_apply = build_apply_owned(b, counter, name, AppArg::StringLit(quote(mini)))?;
        right_side = build_hash_infix(b, counter, right_side, ctrl_apply)?;
    }

    // p_apply $ right_side
    let outer = build_dollar_infix(b, counter, p_apply, right_side)?;
    Ok(outer)
}

fn build_apply_owned(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    fn_name: &str,
    arg: AppArg,
) -> Result<String, String> {
    let apply_id = next_id(counter);
    let fn_id = next_id(counter);
    take_mut(b, |bld| {
        bld.vertex(&apply_id, "apply", None)
            .expect("apply vertex")
            .vertex(&fn_id, "variable", None)
            .expect("variable vertex")
            .constraint(&fn_id, "literal-value", fn_name)
            .edge(&apply_id, &fn_id, "constructor", None)
            .expect("constructor edge")
    });
    let arg_id = build_app_arg(b, counter, arg)?;
    take_mut(b, |bld| {
        bld.edge(&apply_id, &arg_id, "argument", None)
            .expect("argument edge")
    });
    Ok(apply_id)
}

fn build_dollar_infix(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    left: String,
    right: String,
) -> Result<String, String> {
    build_named_infix(b, counter, left, "$", right)
}

fn build_hash_infix(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    left: String,
    right: String,
) -> Result<String, String> {
    build_named_infix(b, counter, left, "#", right)
}

fn build_named_infix(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    left: String,
    op: &str,
    right: String,
) -> Result<String, String> {
    let infix_id = next_id(counter);
    let op_id = next_id(counter);
    take_mut(b, |bld| {
        bld.vertex(&infix_id, "infix", None)
            .expect("infix vertex")
            .vertex(&op_id, "operator", None)
            .expect("operator vertex")
            .constraint(&op_id, "literal-value", op)
            .edge(&infix_id, &left, "left_operand", None)
            .expect("left_operand edge")
            .edge(&infix_id, &op_id, "operator", None)
            .expect("operator edge")
            .edge(&infix_id, &right, "right_operand", None)
            .expect("right_operand edge")
    });
    Ok(infix_id)
}

/// `SchemaBuilder`'s API is take-self-return-self; this helper lets
/// us mutate the builder through a `&mut` borrow without juggling
/// `Option<_>` placeholders at every call.
fn take_mut(b: &mut SchemaBuilder, f: impl FnOnce(SchemaBuilder) -> SchemaBuilder) {
    let placeholder = SchemaBuilder::new(&haskell_protocol());
    let owned = std::mem::replace(b, placeholder);
    *b = f(owned);
}

/// Quote `s` as a Haskell string literal: surround with `"` and
/// escape embedded `"` and `\` characters.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// Classify a neume voice body for Tidal output.
///
/// The decision is *AST-driven*: we try to parse `body` as a single
/// neume `mini_string` expression by handing it (wrapped in a
/// fresh canonical voice declaration) to the registered neume
/// grammar and walking the resulting schema for the voice's body
/// vertex kind. If that kind is `mini_string` the body is a
/// mini-notation literal and goes through `s "..."`; otherwise it's
/// an expression and rides the `neume "..."` sentinel.
///
/// No string-prefix or quote-detection heuristics on the body
/// text — the grammar tells us what shape it is.
fn decompose_body(body: &str) -> (String, String) {
    if body_is_mini_string(body) {
        // The inner content is the mini-source we want as the `s`
        // argument; the body field stores the inner literal text
        // between the surrounding quotes the neume grammar would
        // have parsed off.
        let inner = mini_string_inner(body).unwrap_or_else(|| body.to_owned());
        return ("s".into(), inner);
    }
    ("neume".into(), body.trim().to_owned())
}

/// Wrap `body` in a canonical neume voice declaration and ask the
/// neume grammar to classify the body node. Returns `true` iff the
/// body parses to a `mini_string` vertex.
fn body_is_mini_string(body: &str) -> bool {
    let probe = neume_probe(body);
    let schema = match Registry::global().parse(
        crate::registry::Language::Neume,
        probe.as_bytes(),
        "probe.neu",
    ) {
        Ok(s) => s,
        Err(_) => return false,
    };
    voice_body_kind(&schema)
        .as_deref()
        .map_or(false, |k| k == "mini_string")
}

/// Parse `body` through the neume grammar (again wrapped in a
/// canonical voice declaration) and read the byte range of its
/// body's `string_fragment` child to return the inner mini-source
/// text. Returns `None` if the body isn't a mini_string.
fn mini_string_inner(body: &str) -> Option<String> {
    let probe = neume_probe(body);
    let schema = Registry::global()
        .parse(
            crate::registry::Language::Neume,
            probe.as_bytes(),
            "probe.neu",
        )
        .ok()?;
    let voice_decl = schema.vertices.iter().find_map(|(id, v)| {
        let k: &str = v.kind.as_ref();
        if k == "voice_decl" {
            Some(id.clone())
        } else {
            None
        }
    })?;
    let body_id = schema.outgoing.get(&voice_decl)?.iter().find_map(|e| {
        let k: &str = e.kind.as_ref();
        if k == "body" {
            Some(e.tgt.clone())
        } else {
            None
        }
    })?;
    let body_kind = schema.vertices.get(&body_id).map(|v| {
        let k: &str = v.kind.as_ref();
        k.to_owned()
    })?;
    if body_kind != "mini_string" {
        return None;
    }
    // The mini_string vertex's byte range covers the quotes;
    // skip one byte on each side to get the inner text. This is
    // reading the schema's byte-offset constraints, not pattern
    // matching the text.
    let cs = schema.constraints.get(&body_id)?;
    let start = cs.iter().find_map(|c| {
        let s: &str = c.sort.as_ref();
        if s == "start-byte" {
            c.value.parse::<usize>().ok()
        } else {
            None
        }
    })?;
    let end = cs.iter().find_map(|c| {
        let s: &str = c.sort.as_ref();
        if s == "end-byte" {
            c.value.parse::<usize>().ok()
        } else {
            None
        }
    })?;
    if end < start + 2 {
        return None;
    }
    let bytes = probe.as_bytes();
    if end - 1 <= start + 1 || end - 1 > bytes.len() {
        return None;
    }
    let inner = &bytes[start + 1..end - 1];
    std::str::from_utf8(inner).ok().map(str::to_owned)
}

/// Canonical "wrap `body` in a fresh voice declaration" probe used
/// by the AST-driven body classifier. The neume-side parse only
/// inspects the body vertex, never the rest of this template.
fn neume_probe(body: &str) -> String {
    // The probe text is built by concatenation here because we are
    // synthesising *neume* source for the registered neume grammar
    // to parse — this is encoding into a grammar's input, not
    // pattern-matching a grammar's output. Compare with the
    // strictly forbidden case: scanning Tidal source for `setcps `
    // by string prefix.
    let mut s = String::with_capacity(body.len() + 40);
    s.push_str("voice _probe on _bus = ");
    s.push_str(body);
    s.push('\n');
    s
}

/// Walk a neume schema for the probe's voice_decl and return its
/// `body` field's vertex kind (`mini_string`, `paren_expr`, etc.).
fn voice_body_kind(schema: &panproto_schema::Schema) -> Option<String> {
    let voice_decl = schema.vertices.iter().find_map(|(id, v)| {
        let k: &str = v.kind.as_ref();
        if k == "voice_decl" {
            Some(id.clone())
        } else {
            None
        }
    })?;
    let body_id = schema.outgoing.get(&voice_decl)?.iter().find_map(|e| {
        let k: &str = e.kind.as_ref();
        if k == "body" {
            Some(e.tgt.clone())
        } else {
            None
        }
    })?;
    schema.vertices.get(&body_id).map(|v| {
        let k: &str = v.kind.as_ref();
        k.to_owned()
    })
}

// ─────────────────────────────────────────────────────────────────────
//   Parse
// ─────────────────────────────────────────────────────────────────────

/// Parse Tidal Cycles source through the real `lang-haskell` grammar
/// (via [`tidal_to_connections`]) and project the discovered
/// [`TidalConnection`]s into a [`ProgramView`].
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the Haskell grammar rejects
/// `src` or the Tidal connection walk fails. Empty input yields
/// `Ok(ProgramView::default())`.
pub fn parse(src: &str) -> Result<ProgramView, LanguageError> {
    let mut pv = ProgramView::default();
    if src.trim().is_empty() {
        return Ok(pv);
    }
    let bytes = src.as_bytes();
    let schema = Registry::global().parse(Language::Tidal, bytes, "view.hs")?;
    pv.bpm = extract_setcps_bpm(&schema);
    let connections =
        tidal_to_connections(bytes).map_err(|e| LanguageError::Parse(format!("{e}")))?;
    pv.voices = connections.iter().map(connection_to_voice).collect();
    // A recovered `ERROR` vertex is a real syntax error only when no
    // connection or tempo was recovered from the parse.
    let recovered_content = !pv.voices.is_empty() || pv.bpm.is_some();
    super::foreign_common::reject_error_nodes(&schema, Language::Tidal, recovered_content)?;
    Ok(pv)
}

fn connection_to_voice(c: &TidalConnection) -> VoiceView {
    // Read the channel name from the structured field, not by
    // pattern-matching the display string. `tidal_full` already
    // walked the schema for this; we use its typed output directly.
    let name = match &c.channel_kind {
        ChannelKind::PName(n) => n.clone(),
        ChannelKind::Dn(n) => n.clone(),
    };
    let bus = c
        .controls
        .get("bus")
        .cloned()
        .unwrap_or_else(|| "drums".into());
    let body = recompose_body(&c.source_fn, &c.mini_source);
    VoiceView { name, bus, body }
}

fn recompose_body(source_fn: &str, mini_source: &str) -> String {
    if source_fn == "neume" {
        return mini_source.to_owned();
    }
    format!(r#""{mini_source}""#)
}

/// Recover the bpm from a `setcps`-shaped tempo preamble by
/// walking the parsed [`Schema`].
///
/// Two equivalent shapes are recognised, both purely structural:
///
/// - `setcps (<bpm> / 60 / 4)` — idiomatic parenthesised form. In
///   the haskell AST this is `apply(function=variable("setcps"),
///   argument=parens(infix_chain))`.
/// - `setcps $ <bpm> / 60 / 4` — workspace's own emit form (see
///   `emit_inner`). In the AST: `infix(left=variable("setcps"),
///   operator="$", right=infix_chain)`.
///
/// Both unwrap to a left-folded `infix` whose leftmost leaf is the
/// integer-literal we want. We walk the schema for either shape
/// and dig left until we hit the `integer` vertex.
fn extract_setcps_bpm(schema: &Schema) -> Option<u32> {
    use panproto_gat::Name;

    /// Resolve a vertex by edge kind to a target Vertex.
    fn child(schema: &Schema, parent: &Name, edge_kind: &str) -> Option<Name> {
        schema.outgoing.get(parent)?.iter().find_map(|e| {
            let k: &str = e.kind.as_ref();
            if k == edge_kind {
                Some(e.tgt.clone())
            } else {
                None
            }
        })
    }

    fn vkind<'s>(schema: &'s Schema, vid: &Name) -> Option<&'s str> {
        schema.vertices.get(vid).map(|v| {
            let s: &str = v.kind.as_ref();
            s
        })
    }

    fn literal(schema: &Schema, vid: &Name) -> Option<String> {
        schema.constraints.get(vid)?.iter().find_map(|c| {
            let s: &str = c.sort.as_ref();
            if s == "literal-value" {
                Some(c.value.clone())
            } else {
                None
            }
        })
    }

    /// Walk an `infix`/`parens` subtree down its leftmost spine to
    /// the first `integer` literal (the dividend in
    /// `bpm / 60 / 4`).
    fn leftmost_integer(schema: &Schema, vid: &Name) -> Option<u32> {
        let kind = vkind(schema, vid)?;
        match kind {
            "integer" => literal(schema, vid).and_then(|s| s.parse::<u32>().ok()),
            "literal" => {
                let int_id = schema
                    .outgoing
                    .get(vid)?
                    .iter()
                    .find(|e| {
                        let k: &str = e.kind.as_ref();
                        k == "child_of"
                    })?
                    .tgt
                    .clone();
                leftmost_integer(schema, &int_id)
            }
            "infix" => {
                let l = child(schema, vid, "left_operand")?;
                leftmost_integer(schema, &l)
            }
            "parens" => {
                let inner = child(schema, vid, "expression")?;
                leftmost_integer(schema, &inner)
            }
            _ => None,
        }
    }

    // Walk every top-level expression (top_splice's child) and
    // match on the `setcps` shape.
    for (vid, vert) in &schema.vertices {
        let k: &str = vert.kind.as_ref();
        if k != "top_splice" {
            continue;
        }
        let Some(outer_id) = schema.outgoing.get(vid).and_then(|edges| {
            edges.iter().find_map(|e| {
                let ek: &str = e.kind.as_ref();
                if ek == "child_of" {
                    Some(e.tgt.clone())
                } else {
                    None
                }
            })
        }) else {
            continue;
        };
        let outer_kind = match vkind(schema, &outer_id) {
            Some(k) => k,
            None => continue,
        };
        match outer_kind {
            // `setcps $ <chain>` shape
            "infix" => {
                let Some(op) = child(schema, &outer_id, "operator") else {
                    continue;
                };
                if literal(schema, &op).as_deref() != Some("$") {
                    continue;
                }
                let Some(left) = child(schema, &outer_id, "left_operand") else {
                    continue;
                };
                if vkind(schema, &left) != Some("variable")
                    || literal(schema, &left).as_deref() != Some("setcps")
                {
                    continue;
                }
                let Some(right) = child(schema, &outer_id, "right_operand") else {
                    continue;
                };
                if let Some(bpm) = leftmost_integer(schema, &right) {
                    return Some(bpm);
                }
            }
            // `setcps (<chain>)` shape
            "apply" => {
                let Some(func) = child(schema, &outer_id, "function") else {
                    continue;
                };
                if vkind(schema, &func) != Some("variable")
                    || literal(schema, &func).as_deref() != Some("setcps")
                {
                    continue;
                }
                let Some(arg) = child(schema, &outer_id, "argument") else {
                    continue;
                };
                if let Some(bpm) = leftmost_integer(schema, &arg) {
                    return Some(bpm);
                }
            }
            _ => continue,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Language;

    fn pv() -> ProgramView {
        ProgramView {
            bpm: Some(122),
            voices: vec![
                VoiceView {
                    name: "kick".into(),
                    bus: "drums".into(),
                    body: r#""bd ~ bd ~""#.into(),
                },
                VoiceView {
                    name: "snare".into(),
                    bus: "drums".into(),
                    body: r#""~ sn ~ sn""#.into(),
                },
            ],
            complement: vec![],
        }
    }

    #[test]
    fn emit_uses_grammar_pretty_for_full_tidal_program() {
        let text = emit(&pv()).expect("emit tidal");
        eprintln!("EMITTED:\n{text}");
        // setcps tempo preamble.
        assert!(text.contains("setcps"), "expected setcps in:\n{text}",);
        // Real Tidal channel-binding shape.
        assert!(
            text.contains(r#"p "kick""#),
            "expected `p \"kick\"` in:\n{text}",
        );
        assert!(
            text.contains(r#"s "bd ~ bd ~""#),
            "expected `s \"bd ~ bd ~\"` (real mini-notation source) in:\n{text}",
        );
        assert!(
            text.contains(r#"# bus "drums""#),
            "expected `# bus \"drums\"` control merge in:\n{text}",
        );
        // The output re-parses through the registered grammar.
        let parsed = Registry::global()
            .parse(Language::Tidal, text.as_bytes(), "rt.hs")
            .expect("Tidal pretty output should be valid Haskell to re-parse");
        let saw_apply = parsed.vertices.values().any(|v| {
            let k: &str = v.kind.as_ref();
            k == "apply"
        });
        assert!(
            saw_apply,
            "expected `apply` vertex in re-parsed output:\n{text}"
        );
    }

    #[test]
    fn round_trip_mini_string_voices() {
        let p = pv();
        let text = emit(&p).expect("emit tidal");
        let recovered = parse(&text).expect("parse tidal");
        assert_eq!(recovered, p, "round-trip failed:\n{text}");
    }

    #[test]
    fn round_trip_expression_body_via_neume_sentinel() {
        let p = ProgramView {
            bpm: Some(120),
            voices: vec![VoiceView {
                name: "lead".into(),
                bus: "synth".into(),
                body: r#"(kick_4ofloor |> repeat(80) |> fade_in(0, 4, 0))"#.into(),
            }],
            complement: vec![],
        };
        let text = emit(&p).expect("emit tidal");
        let recovered = parse(&text).expect("parse tidal");
        assert_eq!(recovered, p, "expression-body round-trip failed:\n{text}");
    }

    #[test]
    fn empty_program_emits_only_haskell_root_and_parses_back_empty() {
        let p = ProgramView::default();
        let text = emit(&p).expect("emit tidal");
        let recovered = parse(&text).expect("parse tidal");
        assert_eq!(recovered.voices.len(), 0);
        assert_eq!(recovered.bpm, None);
    }
}
