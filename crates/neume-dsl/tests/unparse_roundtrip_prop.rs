//! Property test for the unparse / parse round trip.
//!
//! The canonical unparser aims to be a right inverse of the parser up
//! to `parse`: for any source `s`, `parse(unparse(parse(s)))` must equal
//! `parse(s)`. Running the second `parse` on both sides absorbs any
//! whitespace and formatting normalisation the unparser performs, so the
//! law compares typed [`neume_dsl::Program`] values rather than strings.
//!
//! The generator draws programs from statement forms whose parse round
//! trip is pinned by the unit suite in `src/unparse.rs`
//! (`@midi-clock`, `@count-in`, `input` / `route`, `group`, `send`
//! return routes), plus `let` declarations whose value is a randomly
//! nested expression built from the `Pipe` / `Compose` / `Stack`
//! pattern-composition operators and arithmetic `BinOp` / `Unary`. The
//! unparser assigns each of these a precedence level matching
//! grammar.js and parenthesises accordingly, so the round-trip law
//! holds across arbitrary mixed-precedence nestings.

use proptest::prelude::*;

use neume_dsl::{parse, unparse};

/// A lowercase identifier accepted in name position.
fn ident() -> impl Strategy<Value = String> {
    "[a-z][a-z0-9]{0,4}"
}

/// An identifier that can never collide with a reserved keyword. The
/// leading `v` guarantees the token is a plain identifier, so it is
/// safe to drop into expression-leaf and `let`-name positions.
fn safe_ident() -> impl Strategy<Value = String> {
    ident().prop_map(|s| format!("v{s}"))
}

/// A randomly nested expression source built from composition and
/// arithmetic operators over identifier leaves. Every compound form is
/// fully parenthesised so the generated source parses unambiguously
/// into a known tree shape; the round-trip then checks that the
/// unparser re-parenthesises enough to recover that shape.
fn expr() -> impl Strategy<Value = String> {
    let leaf = safe_ident();
    leaf.prop_recursive(4, 24, 2, |inner| {
        let binop = prop_oneof![
            Just("|>"),
            Just(">>"),
            Just("||"),
            Just("+"),
            Just("-"),
            Just("*"),
            Just("/"),
        ];
        let unop = prop_oneof![Just("-"), Just("!")];
        prop_oneof![
            (inner.clone(), binop, inner.clone()).prop_map(|(a, op, b)| format!("({a} {op} {b})")),
            (unop, inner).prop_map(|(op, a)| format!("({op}({a}))")),
        ]
    })
}

/// An alphanumeric token used inside single-quoted string literals
/// (port names, clock ports). No quotes or newlines, so it cannot
/// escape the literal.
fn quoted() -> impl Strategy<Value = String> {
    "[A-Za-z][A-Za-z0-9]{0,6}"
}

/// One statement line drawn from the parse-round-trip-proven forms.
fn statement() -> impl Strategy<Value = String> {
    prop_oneof![
        (1_i32..=16).prop_map(|n| format!("@count-in {n} bars")),
        quoted().prop_map(|p| format!("@midi-clock master on '{p}'")),
        quoted().prop_map(|p| format!("@midi-clock slave on '{p}'")),
        // `input` with and without an explicit channel.
        (ident(), quoted()).prop_map(|(name, port)| format!("input {name} : midi '{port}'")),
        (ident(), quoted(), 1_i32..=16)
            .prop_map(|(name, port, ch)| format!("input {name} : midi '{port}' channel {ch}")),
        (ident(), ident()).prop_map(|(src, dst)| format!("route {src} -> {dst}")),
        (ident(), ident(), ident()).prop_map(|(name, a, b)| format!("group {name} {{ {a} {b} }}")),
        (ident(), ident(), ident())
            .prop_map(|(name, a, b)| format!("group {name} submix {{ {a} {b} }}")),
        (ident(), ident(), 1_i32..=48)
            .prop_map(|(src, ret, amt)| format!("send {src} -> {ret} amount=-{amt} mode=pre")),
        (safe_ident(), expr()).prop_map(|(name, body)| format!("let {name} = {body}")),
    ]
}

proptest! {
    /// `parse(unparse(parse(s))) == parse(s)` over generated programs.
    #[test]
    fn unparse_parse_round_trips(lines in prop::collection::vec(statement(), 1..6)) {
        let mut source = lines.join("\n");
        source.push('\n');

        let prog = parse(&source).expect("generated source parses");
        let rendered = unparse(&prog);
        let reparsed = parse(&rendered).expect("unparsed source re-parses");
        prop_assert_eq!(&prog, &reparsed, "round-trip mismatch\nsource:\n{}\nrendered:\n{}", source, rendered);
    }
}
