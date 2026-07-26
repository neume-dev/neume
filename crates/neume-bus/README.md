# neume-bus

Wiring-diagram-typed buses replacing the historical opaque-string
`BusTargetKind` routing.

## Types

- `PortKind`: `Midi` | `Osc` | `Cv` | `Audio` | `Custom(String)`. `compatible_with` predicate enforces kind matching.
- `Port { name, kind }`: a named, typed port.
- `TypedBus`: a wiring-diagram operation with `Hole`, `Sink`, `Series`, `Parallel` variants.
- `TypedBusOperad`: `neume_cat::ColoredOperad` implementation on `TypedBus`.

## Colored-operad boundary

The colors are `PortKind` values. A bus profile is the ordered list of its
hole kinds together with its terminal output kind. Composition substitutes
one inner bus per hole and is defined exactly when each inner output kind
equals the corresponding hole kind. Every port kind has its own identity
hole; there is no privileged MIDI identity.

`tests/operad_check.rs` runs the shared exhaustive colored-operad checker over
the declared bounded MIDI/audio color and operation slices. It checks profile
closure, per-color identity profiles, both identity laws, the exact partial
composition domain, profile preservation, and heterogeneous substitution
associativity.

## Normalization algebra

Separately, `Series` chains normalize to right-associated form and `Parallel`
chains normalize to right-associated, lexically sorted form. Direct
enumeration covers 343 triples for each associativity claim and 49 pairs for
parallel commutativity. These are useful wiring-tree equations, but they are
not the operad axioms.

## Type-checking

`TypedBus::type_check` is a separate validation pass above the algebra. It rejects:
- `Series` where `left.output_kind()` is not compatible with `right.input_kind()` (e.g. MIDI → Audio).
- `Parallel` where the two branches carry incompatible kinds.

Operadic profile checking governs substitution at open holes. `type_check`
governs internal junctions in the resulting tree; both boundaries are
explicit.

## Adding a new port kind

Two-step process per the no-stubs constraint:

1. Add a variant to `PortKind` (or use `PortKind::Custom("your_tag")`).
2. Update `compatible_with` if your kind has non-reflexive compatibility (none of the existing kinds do).
3. Add tests covering the new kind's compatibility relations.

## Adding a new normalization equation

If a future variant changes normalization, add a `_holds_on_full_*_sample`
test parallel to the existing equations. Extend the bounded colored-operad
carrier whenever a new operation or color shape affects substitution.
