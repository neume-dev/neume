//! Witness that the public `schedule`, `denote`, `Bridge::from_transform`,
//! and `interpret_kernel` entry points produce identical results to
//! driving their corresponding DSL handlers explicitly through
//! `neume_effect::run`.
//!
//! The four public entry points are now thin Term/Handler-pipeline
//! shims: each constructs a single-effect Term and drives it through
//! a one-off DSL handler. The tests below build the same Term + run()
//! by hand, dispatch through a chain of the DSL handlers, and compare
//! the result against the canonical public-API call.

use neume_dsl::{
    bridge::Bridge,
    denote::denote,
    handlers::{DslBridgeDirectHandler, DslKernelDirectHandler, DslSchedHandler, DslSchemaHandler},
    kernel::interpret_kernel,
    schedule::schedule,
    walk::parse,
};
use neume_effect::{Effect, EffectFamily, Term, run};
use panproto_gat::ModelValue;

const SIMPLE_NEU: &str = "@bpm 120\n@ppq 480\nvoice kick on drums = \"60 62 64\"\n";

#[test]
fn schedule_via_handler_matches_public_api() {
    let prog = parse(SIMPLE_NEU).expect("parse");
    let canonical = schedule(&prog).expect("canonical schedule");

    let mut handler = DslSchedHandler::new(&prog);
    let term: Term<()> = Term::perform(
        Effect::new(EffectFamily::Sched, "schedule_program", ModelValue::Null),
        |_| (),
    );
    run(term, &mut handler).expect("handler run");
    let via_handler = handler
        .last_schedule
        .take()
        .expect("handler produced schedule");

    // `Schedule` derives `PartialEq`; full structural equality holds
    // between the canonical and handler-driven results.
    assert_eq!(canonical, via_handler);
}

#[test]
fn denote_via_handler_matches_public_api() {
    let prog = parse(SIMPLE_NEU).expect("parse");
    let canonical = denote(&prog).expect("canonical denote");

    let mut handler = DslSchemaHandler::new(&prog);
    let term: Term<()> = Term::perform(
        Effect::new(EffectFamily::Schema, "denote_program", ModelValue::Null),
        |_| (),
    );
    run(term, &mut handler).expect("handler run");
    let via_handler = handler.last_schema.take().expect("handler produced schema");

    // Schema equality on protocol name + sorted vertex ids.
    assert_eq!(canonical.protocol, via_handler.protocol);
    let mut canonical_vertices: Vec<&str> = canonical
        .vertices
        .keys()
        .map(panproto_gat::Name::as_str)
        .collect();
    let mut handler_vertices: Vec<&str> = via_handler
        .vertices
        .keys()
        .map(panproto_gat::Name::as_str)
        .collect();
    canonical_vertices.sort_unstable();
    handler_vertices.sort_unstable();
    assert_eq!(canonical_vertices, handler_vertices);
}

const TRANSFORM_NEU: &str = "transform raga_to_western : raga -> diatonic where\n    ra1 ↦ c\n    ra2 ↦ d\n    complement gamaka\n";

#[test]
fn bridge_from_transform_via_handler_matches_public_api() {
    let prog = parse(TRANSFORM_NEU).expect("parse transform");
    let transform_stmt = prog
        .statements
        .iter()
        .find(|s| matches!(s, neume_dsl::Stmt::TransformDecl { .. }))
        .expect("transform decl present")
        .clone();

    let canonical = Bridge::from_transform(&transform_stmt).expect("canonical from_transform");

    let mut handler = DslBridgeDirectHandler::new(transform_stmt);
    let term: Term<()> = Term::perform(
        Effect::new(EffectFamily::Bridge, "compile_stmt", ModelValue::Null),
        |_| (),
    );
    run(term, &mut handler).expect("handler run");
    let via_handler = handler.last_bridge.take().expect("handler produced bridge");

    assert_eq!(canonical.name, via_handler.name);
    assert_eq!(
        canonical.src_schema.protocol,
        via_handler.src_schema.protocol
    );
    assert_eq!(
        canonical.src_schema.vertices.len(),
        via_handler.src_schema.vertices.len()
    );
    assert_eq!(
        canonical.tgt_schema.vertices.len(),
        via_handler.tgt_schema.vertices.len()
    );
}

const KERNEL_NEU: &str = "improv kernel walk on kick seed 7 where\n    state phase = 0\n    handler\n        tick() -> step\n";

#[test]
fn interpret_kernel_via_handler_matches_public_api() {
    let prog = parse(KERNEL_NEU).expect("parse kernel");
    let (kind, state, handler_clauses) = prog
        .statements
        .iter()
        .find_map(|s| match s {
            neume_dsl::Stmt::ImprovDecl {
                kind,
                state,
                handler,
                ..
            } => Some((kind.clone(), state.clone(), handler.clone())),
            _ => None,
        })
        .expect("kernel decl present");

    let canonical = interpret_kernel(&kind, &state, &handler_clauses).expect("canonical");

    let mut h = DslKernelDirectHandler::new(kind.clone(), state.clone(), handler_clauses.clone());
    let term: Term<()> = Term::perform(
        Effect::new(EffectFamily::Kernel, "interpret_direct", ModelValue::Null),
        |_| (),
    );
    run(term, &mut h).expect("handler run");
    let via_handler = h.last_state.take().expect("handler produced state");

    // Same state-variable names, same values.
    let canon_keys: Vec<&String> = canonical.keys().collect();
    let handler_keys: Vec<&String> = via_handler.keys().collect();
    assert_eq!(canon_keys, handler_keys);
    for k in canonical.keys() {
        assert_eq!(canonical.get(k), via_handler.get(k));
    }
}
