//! Tidal Cycles view: fully grammar-driven emit, real Tidal parse.
//!
//! ## Emit
//!
//! `emit` builds a single [`panproto_schema::AbstractSchema`] over
//! the registered `haskell` grammar covering the entire Tidal
//! program: the `setcps (N/60/4)` tempo preamble, every human-named
//! `p "name" $ s "..."` binding, structural lens carriers, and runs it through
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
//! walker: same grammar, same canonical Tidal idioms it has
//! always recognised (`p "name"` / `d1` channel bindings, the `s`
//! / `n` / `note` / `sound` / `neume` pattern-source functions,
//! the `$`-chained transform stack, the `#`-chained control
//! merges). Each [`TidalConnection`] remains a typed pattern connection.
//!
//! ## Round-trip
//!
//! The stateless view emits executable mini-notation bodies. Structural
//! comments retain identity and complement without owning musical bodies.
//! Opaque Neume expressions return an explicit loss error. The cross-language
//! suite checks the shared executable subset and rejection outside it.

use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, Schema, SchemaBuilder};

use crate::bridges::tidal_full::{ChannelKind, PatternTransform, TidalConnection};
use crate::registry::{LanguageError, Registry};

/// Emit typed Tidal pattern connections through the Haskell Panproto pretty
/// path.
pub(crate) fn emit_connections(
    bpm: Option<f64>,
    connections: &[TidalConnection],
) -> Result<String, LanguageError> {
    emit_connections_inner(bpm, connections).map_err(LanguageError::Parse)
}

fn emit_connections_inner(
    bpm: Option<f64>,
    connections: &[TidalConnection],
) -> Result<String, String> {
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
    if let Some(bpm) = bpm {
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
                InfixAtom::Number(bpm.to_string()),
                InfixAtom::Op("/"),
                InfixAtom::Number("60".into()),
                InfixAtom::Op("/"),
                InfixAtom::Number("4".into()),
            ],
        )?;
        let dollar = build_dollar_infix(&mut b, &mut counter, &setcps_var, &chain);
        b = b
            .edge(&splice, &dollar, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
    }

    // One top_splice per voice.
    for connection in connections {
        let splice = next_id(&mut counter);
        b = b
            .vertex(&splice, "top_splice", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("decls", &splice, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
        let voice_root = build_connection_expr(&mut b, &mut counter, connection);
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
    /// `arg "literal-text-incl-quotes"`: a `literal` -> `string` chain.
    StringLit(String),
}

enum InfixAtom {
    Number(String),
    Op(&'static str),
}

struct ApplyArgs<'a> {
    function: AppFn<'a>,
    argument: AppArg,
}

fn build_apply(b: &mut SchemaBuilder, counter: &mut usize, args: ApplyArgs<'_>) -> String {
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
    let arg_id = build_app_arg(b, counter, args.argument);
    take_mut(b, |bld| {
        bld.edge(&apply_id, &arg_id, "argument", None)
            .expect("argument edge")
    });

    apply_id
}

fn build_app_arg(b: &mut SchemaBuilder, counter: &mut usize, arg: AppArg) -> String {
    match arg {
        AppArg::StringLit(text) => build_string_literal(b, counter, &text),
    }
}

/// Build a `literal` -> `string` chain with the quoted literal text
/// (e.g. `"\"kick\""`). The Haskell grammar's `string` vertex
/// stores the entire quoted form in `literal-value`.
fn build_string_literal(b: &mut SchemaBuilder, counter: &mut usize, quoted_text: &str) -> String {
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
    lit_id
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
        InfixAtom::Number(_) => return Err("expected operator in infix chain".into()),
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
        InfixAtom::Number(n) => {
            let lit_id = next_id(counter);
            let scalar_id = next_id(counter);
            let kind = if n.contains('.') { "float" } else { "integer" };
            take_mut(b, |bld| {
                bld.vertex(&lit_id, "literal", None)
                    .expect("literal vertex")
                    .vertex(&scalar_id, kind, None)
                    .expect("numeric vertex")
                    .edge(&lit_id, &scalar_id, "child_of", None)
                    .expect("literal to numeric edge")
                    .constraint(&scalar_id, "literal-value", n)
            });
            Ok(lit_id)
        }
        InfixAtom::Op(_) => Err("operator atom at operand position".into()),
    }
}

fn build_connection_expr(
    builder: &mut SchemaBuilder,
    counter: &mut usize,
    connection: &TidalConnection,
) -> String {
    let channel = match &connection.channel_kind {
        ChannelKind::Dn(name) => build_variable(builder, counter, name),
        ChannelKind::PName(name) => build_apply(
            builder,
            counter,
            ApplyArgs {
                function: AppFn::Variable("p"),
                argument: AppArg::StringLit(quote(name)),
            },
        ),
    };
    let mut body = build_apply_owned(
        builder,
        counter,
        &connection.source_fn,
        AppArg::StringLit(quote(&connection.mini_source)),
    );
    for (name, mini) in &connection.controls {
        let control = build_apply_owned(builder, counter, name, AppArg::StringLit(quote(mini)));
        body = build_named_infix(builder, counter, &body, "#", &control);
    }
    for transform in connection.transforms.iter().rev() {
        let function = build_transform_expr(builder, counter, transform);
        body = build_dollar_infix(builder, counter, &function, &body);
    }
    build_dollar_infix(builder, counter, &channel, &body)
}

fn build_transform_expr(
    builder: &mut SchemaBuilder,
    counter: &mut usize,
    transform: &PatternTransform,
) -> String {
    match transform {
        PatternTransform::Fast(value) => build_numeric_apply(builder, counter, "fast", *value),
        PatternTransform::Slow(value) => build_numeric_apply(builder, counter, "slow", *value),
        PatternTransform::Rev => build_variable(builder, counter, "rev"),
        PatternTransform::Ply(value) => {
            build_numeric_apply(builder, counter, "ply", f64::from(*value))
        }
        PatternTransform::Chop(value) => {
            build_numeric_apply(builder, counter, "chop", f64::from(*value))
        }
        PatternTransform::Striate(value) => {
            build_numeric_apply(builder, counter, "striate", f64::from(*value))
        }
        PatternTransform::Degrade => build_variable(builder, counter, "degrade"),
        PatternTransform::DegradeBy(value) => {
            build_numeric_apply(builder, counter, "degradeBy", *value)
        }
        PatternTransform::Every { period, inner } => {
            let function = build_numeric_apply(builder, counter, "every", f64::from(*period));
            let argument = build_transform_expr(builder, counter, inner);
            build_apply_ids(builder, counter, &function, &argument)
        }
        PatternTransform::Jux(inner) => build_transform_apply(builder, counter, "jux", inner),
        PatternTransform::Sometimes(inner) => {
            build_transform_apply(builder, counter, "sometimes", inner)
        }
        PatternTransform::Often(inner) => build_transform_apply(builder, counter, "often", inner),
        PatternTransform::Rarely(inner) => build_transform_apply(builder, counter, "rarely", inner),
        PatternTransform::Unknown { name, arg } => match arg {
            Some(value) => build_numeric_apply(builder, counter, name, *value),
            None => build_variable(builder, counter, name),
        },
    }
}

fn build_transform_apply(
    builder: &mut SchemaBuilder,
    counter: &mut usize,
    name: &str,
    inner: &PatternTransform,
) -> String {
    let function = build_variable(builder, counter, name);
    let argument = build_transform_expr(builder, counter, inner);
    build_apply_ids(builder, counter, &function, &argument)
}

fn build_numeric_apply(
    builder: &mut SchemaBuilder,
    counter: &mut usize,
    name: &str,
    value: f64,
) -> String {
    let function = build_variable(builder, counter, name);
    let argument = build_number_literal(builder, counter, value);
    build_apply_ids(builder, counter, &function, &argument)
}

fn build_variable(builder: &mut SchemaBuilder, counter: &mut usize, name: &str) -> String {
    let id = next_id(counter);
    take_mut(builder, |builder| {
        builder
            .vertex(&id, "variable", None)
            .expect("variable vertex")
            .constraint(&id, "literal-value", name)
    });
    id
}

fn build_number_literal(builder: &mut SchemaBuilder, counter: &mut usize, value: f64) -> String {
    let value = value.to_string();
    build_infix_atom(builder, counter, &InfixAtom::Number(value)).expect("numeric atom")
}

fn build_apply_ids(
    builder: &mut SchemaBuilder,
    counter: &mut usize,
    function: &str,
    argument: &str,
) -> String {
    let apply = next_id(counter);
    take_mut(builder, |builder| {
        builder
            .vertex(&apply, "apply", None)
            .expect("apply vertex")
            .edge(&apply, function, "constructor", None)
            .expect("apply constructor")
            .edge(&apply, argument, "argument", None)
            .expect("apply argument")
    });
    apply
}

fn build_apply_owned(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    fn_name: &str,
    arg: AppArg,
) -> String {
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
    let arg_id = build_app_arg(b, counter, arg);
    take_mut(b, |bld| {
        bld.edge(&apply_id, &arg_id, "argument", None)
            .expect("argument edge")
    });
    apply_id
}

fn build_dollar_infix(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    left: &str,
    right: &str,
) -> String {
    build_named_infix(b, counter, left, "$", right)
}

fn build_named_infix(
    b: &mut SchemaBuilder,
    counter: &mut usize,
    left: &str,
    op: &str,
    right: &str,
) -> String {
    let infix_id = next_id(counter);
    let op_id = next_id(counter);
    take_mut(b, |bld| {
        bld.vertex(&infix_id, "infix", None)
            .expect("infix vertex")
            .vertex(&op_id, "operator", None)
            .expect("operator vertex")
            .constraint(&op_id, "literal-value", op)
            .edge(&infix_id, left, "left_operand", None)
            .expect("left_operand edge")
            .edge(&infix_id, &op_id, "operator", None)
            .expect("operator edge")
            .edge(&infix_id, right, "right_operand", None)
            .expect("right_operand edge")
    });
    infix_id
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

/// Recover the bpm from a `setcps`-shaped tempo preamble by
/// walking the parsed [`Schema`].
///
/// Two equivalent shapes are recognised, both purely structural:
///
/// - `setcps (<bpm> / 60 / 4)`: idiomatic parenthesised form. In
///   the haskell AST this is `apply(function=variable("setcps"),
///   argument=parens(infix_chain))`.
/// - `setcps $ <bpm> / 60 / 4`: workspace's own emit form (see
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
        let Some(outer_kind) = vkind(schema, &outer_id) else {
            continue;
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
            _ => {}
        }
    }
    None
}

pub(crate) fn extract_bpm(source: &str) -> Option<f64> {
    let schema = Registry::global()
        .parse(crate::Language::Tidal, source.as_bytes(), "tempo-route.hs")
        .ok()?;
    extract_setcps_bpm(&schema).map(f64::from)
}
