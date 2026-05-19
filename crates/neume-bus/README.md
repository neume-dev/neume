# neume-bus

Wiring-diagram-typed buses replacing the historical opaque-string
`BusTargetKind` routing.

## Types

- `PortKind`: `Midi` | `Osc` | `Cv` | `Audio` | `Custom(String)`. `compatible_with` predicate enforces kind matching.
- `Port { name, kind }`: a named, typed port.
- `TypedBus`: a wiring-diagram operad value with `Hole`, `Sink`, `Series`, `Parallel` variants.
- `TypedBusOperad`: `neume_cat::traits::Operad` impl on `TypedBus`.

## Operad axioms

`TypedBusOperad` satisfies the standard operad laws (series_assoc, parallel_assoc, parallel_comm) by normalisation: `Series` chains are right-associated and `Parallel` chains are right-associated + lex-sorted. Direct-enumeration tests in `tests/operad_check.rs` certify these on a 7-element sample (343 triples per associativity axiom, 49 pairs for commutativity, all green).

The operad-unit laws (`compose(id, [x]) = x`, `compose(x, [id; arity(x)]) = x`) hold on the nose for the left case and up to normalisation for the right case.

## Type-checking

`TypedBus::type_check` is a separate validation pass above the algebra. It rejects:
- `Series` where `left.output_kind()` is not compatible with `right.input_kind()` (e.g. MIDI → Audio).
- `Parallel` where the two branches carry incompatible kinds.

The operad axioms hold *independently* of typing; type-checking is the safety layer on top.

## Adding a new port kind

Two-step process per the no-stubs constraint:

1. Add a variant to `PortKind` (or use `PortKind::Custom("your_tag")`).
2. Update `compatible_with` if your kind has non-reflexive compatibility (none of the existing kinds do).
3. Add tests covering the new kind's compatibility relations.

## Adding a new operad axiom

If a future variant breaks one of the bundled axioms (associativity, commutativity), the `tests/operad_check.rs` enumeration will catch it. Add a `_holds_on_full_*_sample` test parallel to the existing ones for any axiom you introduce.
