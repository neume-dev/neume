# Ergonomic syntax and the explicit core

## In plain terms

Neume has two audiences at once: a person composing music and the machinery
that schedules it. Those audiences need different levels of detail.

A composer wants to say:

```neume
percussion tabla = kit :default
voice theka on tabla = punctuation(:theka_teental)
```

The scheduler ultimately needs explicit routing declarations, event patterns,
and transform applications. Neume therefore keeps a small ergonomic surface and
lowers it to an explicit core. `neume expand` shows that core.

The surface is not a second language and it is not a macro bag. Each concise
form exists because it captures a recurring musical relationship that the
core already knows how to represent.

## Compression should preserve meaning

Good syntax removes incidental work:

- `percussion` removes a magic drum channel;
- an inline `with synth` target removes a name that nothing else uses;
- a `pattern` block makes existing bar boundaries visible;
- `punctuation` removes an empty placeholder from a source generator;
- named arguments remove the need to memorize numeric positions;
- `^degree` removes manual conversion between a modal frame and pitch
  coordinates;
- a role family removes repeated projections while retaining the registered
  scheme;
- root-seed inference removes duplicated seed literals while retaining
  reproducibility.

None of these replaces the underlying abstraction. In particular,
`punctuation(:theka_teental)` still resolves the registered punctuation and
`voices from ... using roles` still compiles the registered role transforms.
Shortening code by copying their current event output would be a semantic
loss, even if one render sounded identical.

## Surface-to-core relationships

The lowering can be understood as a set of structure-preserving rewrites:

| Surface | Core responsibility retained |
| --- | --- |
| `instrument x = synth :p` | named built-in synth target |
| `percussion x = kit :p` | built-in drum target and unpitched classification |
| `voice x with synth :p = e` | private target plus ordinary routed voice |
| `pattern` bar block | sequential composition of one-bar mini patterns |
| `punctuation(:p)` | registered punctuation realized over the active span |
| `hits([...])` | finite onset carrier plus realization parameters |
| `^n` | coordinate lookup in the active frame and tuning |
| `voices from e using roles :s` | one source binding plus registered role projections |
| omitted child seed | deterministic derivation from root seed and source path |

This table is conceptual rather than a promise about internal temporary
names. The observable contract is scheduled behavior and retained registry
identity.

## Why typed targets matter

The older routing-level view can represent a drum kit as “a synth bus whose
channel happens to be 10.” That is sufficient for a MIDI backend, but poor
authoring syntax. It makes a backend convention look like musical intent and
allows pitch-frame transformations to treat percussion as pitched material.

`instrument` and `percussion` move the distinction into the source language.
Lowering may still choose MIDI channels, but analysis and scheduling know the
classification before backend realization. Explicit `bus` declarations
remain necessary for external and manually configured routing; the new forms
do not pretend all destinations are built-in instruments.

## Why visible bars are semantic

A long mini string hides form because whitespace inside it only separates
tokens. A newline in ordinary source does not necessarily mean a musical bar.
The `pattern` block makes the unit explicit: every child string denotes one
bar under the active meter.

That choice improves more than appearance. Formatters can preserve bar
boundaries, diagnostics can name a failing bar, and later tooling can attach
selection or history information to a bar without reconstructing it from
token counts.

## Why degrees depend on context

`^3` is not a MIDI number and not a universal interval. It means the third
coordinate of the active modal frame, realized from the active root and
tuning. Under Rast and Yaman it can denote different intervallic and
directional material.

This context dependence is intentional. The atom states a relationship to a
declared frame. Absolute pitch atoms remain available when that relationship
would be misleading. The ergonomic surface makes the common modal case
shorter without declaring that every musical tradition is a scale.

## Determinism without seed noise

Repeated explicit seeds are visually noisy and fragile: copying
`mode_walk(..., 19)` twice can accidentally create correlated streams.
Neume instead treats `@seed` as a root. A stochastic operation derives a
child seed from that root and a stable composition path.

The benefit is local reasoning: the header establishes reproducibility, and a
call site states only its musical parameters. The trade-off is that structural
movement can change a path-derived stream. A local `seed=` remains the escape
hatch for a stream whose identity must survive such refactoring.

## Formatting, linting, and expansion have different jobs

`fmt` normalizes presentation without changing the abstraction level. It
preserves `instrument`, `pattern`, and role families.

`lint` identifies valid source whose intent can be stated more directly. Its
automatic fixes are conservative: removing a redundant default or duplicated
frame projection is different from guessing that an event list represents a
named tradition.

`expand` moves in the other direction. It exposes the core to explain or
debug lowering. Expanded output is deliberately more verbose and is not the
canonical authoring style.

Keeping these jobs separate prevents a formatter from becoming an
opinionated musical rewrite and prevents an inspection tool from defining
what humans should type.

## The governing constraint

Ergonomics is successful when less source carries at least as much musical
meaning. Whenever a shorter rewrite would erase provenance, a cycle model, a
role scheme, a modal frame, or a routing distinction, preserve the
abstraction and improve how it is wired.
