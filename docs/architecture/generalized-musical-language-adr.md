# ADR: One typed language for generalized musical structure

Status: accepted and normative for DSL-001; supersedes ARC-002's provisional
language decision.
Date: 2026-07-25.
Scope: target `.neu` language architecture.
Normative terminology:
[`generalized-musical-glossary.md`](./generalized-musical-glossary.md).

This is the accepted language design record for DSL-001. It supersedes the
illustrative language sketches in
[`generalized-musical-architecture.md`](./generalized-musical-architecture.md)
as a specification of the target language. The
semantic requirements in
[`generalized-musical-architecture.md`](./generalized-musical-architecture.md)
and the terminology in ARC-005 remain authoritative. This ADR alone owns the
target language grammar and elaboration contract.

Neume is prerelease. This ADR defines a clean replacement, not a migration or
compatibility layer.

> **Implementation status.** The typed structural carrier and package
> boundary are implemented. The legacy harmony declaration and dedicated PLR
> expression were removed. The broader grammar replacement below describes
> the target language. Dedicated productions, including directives and buses,
> remain part of the released surface. The [grammar reference](../../book/src/reference/grammar.md)
> and executable book examples define the currently supported syntax.

## Decision

Neume will be one statically typed, expression-oriented language with:

- a small, fixed grammar for modules, types, value definitions, effects, and
  generic expression forms;
- ordinary first-class values for theories, models, packages, contexts,
  diagrams, regions, analyses, transforms, constraints, policies, realization
  requests and results, patterns, routing graphs, sections, and complete
  compositions;
- qualified packages that provide domain vocabulary, notation parsers,
  constraints, realizers, diagnostics, and defaults;
- a typed core expression IR with no variants named after particular musical
  traditions or theories;
- ordinary Rust semantic carriers as the compiler's in-process values, with a
  Panproto structural representation as the canonical interchange for views,
  persistence, and history;
- explicit effects for actions that mutate a live session or interact with
  external systems;
- a final materialization boundary that produces bounded schedules and typed
  runtime commands before anything reaches the audio callback.

The language keeps the homogenization RFC's central insight that musical nouns
are values, not top-level grammar productions, but rejects a literal Haskell clone.
Neume will use familiar call syntax with positional and named arguments:

```neume
use tradition.jazz_piano as jazz

voiced =
  jazz.voice_lead(changes, voicing = jazz.drop2, range = range(C3, C6))
```

Functions remain first class, lambdas remain available, and `|>` remains
threading sugar. Whitespace application, `$`, implicit layout insertion, and
mandatory currying are not part of the target. Partial application is written
as a lambda or returned explicitly by a package function.

This choice keeps policies discoverable, makes diagnostics name the failed
argument, and matches the way musical realizers actually accept many optional
constraints.

## Why the current alternatives cannot coexist

The homogenization RFC and current implementation embody three different
languages:

1. The RFC proposes Haskell-like declarations, ambient mini-notation typing,
   user ADTs, type classes, curried whitespace application, and no source-level
   package/module imports.
2. The current grammar has dozens of top-level declaration productions and
   many musical expression variants: directives, harmony strings, instruments,
   voices, sections, transforms, solvers, walks, scenes, sends, cues, hooks, and
   more.
3. The generalized architecture requires theory-indexed structure,
   semantically distinct transformations, package-provided notation and
   diagnostics, explicit realization, provenance, and several non-chordal
   domains.

Retaining all three would require parallel ASTs, two module systems, two
application syntaxes, and repeated scheduler dispatch. The target therefore
takes one principle from the RFC, wires reusable current abstractions below
it, and deletes both proposed and implemented contradictions.

## Fixed source grammar

### Compilation-unit forms

A source file is a module. The only compilation-unit forms are:

```text
use PACKAGE_PATH [as ALIAS] [exposing [NAME, ...]]
export [NAME, ...]

name : Type
name = expression
name(parameters) = expression

data Type parameters = Constructor ... | Constructor ...
class Class parameters where { signatures }
instance Class types where { definitions }
```

`use` and `export` are fixed language forms because they change lexical scope;
pretending they are runtime functions would make name resolution order
dependent. `data`, `class`, and `instance` extend the type environment, not
the musical statement vocabulary. There is still exactly one value-definition
form.

A `use` without `exposing` imports only the alias:

```neume
use tradition.jazz_piano as jazz
use theory.twelve_tone as serial
```

Unqualified imports must list names explicitly. Wildcard opens are rejected.
Two packages may both export `invert`; `jazz.invert` and `serial.invert`
remain unambiguous. Package versions are resolved by the project specification
and project lock, not embedded ad hoc in every source file. A component
manifest is a separate artifact that declares one component's exports; it is
not the project-level dependency document. Expansion prints the resolved
package identity and version.

Inline `module ... end`, current `import 'path'`, implicit source-order
imports, and Panproto project namespacing as a substitute for lexical imports
are deleted. Panproto carries resolved module identity after elaboration; it
does not decide which identifiers a source token denotes.

### Qualified identity

Source aliases are local spellings, never semantic identity. Resolution turns
every imported reference into a stable qualified identity:

```text
package-key@package-version::export-name
theory-key@theory-revision
model-key@model-revision
source-module@revision::definition-name
```

The exact serialized encoding is owned by the package and semantic-schema
layers, but it must contain the same stable components carried by
`PackageRef`, `TheoryRef`, and `ModelRef`. Renaming `jazz` to `jp` changes no
semantic identity. Two versions of the same package are distinct identities,
as are two revisions of the same theory or model.

Every generated definition, diagram entity, transform term, realization
request, result, correspondence, and derivation also receives or retains its
stable identity. Array position, source byte offset, display label, and
unqualified identifier are not identity.

Qualification is resolved before type inference. For example:

```neume
use tradition.jazz_piano as jazz
use theory.twelve_tone as serial

voice_inversion = jazz.invert
row_inversion = serial.invert
```

The two values may have unrelated types and meanings despite sharing an export
name. `invert` without qualification is an error unless it was explicitly
listed in exactly one `exposing` clause. Expansion always prints the stable
qualified identities, never merely the aliases.

### Expressions

The generic expression grammar contains:

- literals with source-preserved units;
- identifiers and qualified identifiers;
- lists, tuples, records, and constructor application;
- ordinary calls with positional and named arguments;
- lambdas, `let ... in`, `where { ... }`, pattern matching, and conditionals;
- field/index access;
- `|>` threading;
- `>>` temporal succession and `||` independent parallel composition where
  the inferred type supplies those capabilities;
- `do { ... }` and `perform(...)` for effectful computation.

Braces and separators are explicit in nested blocks. Top-level definitions are
newline-separated. Layout-sensitive brace insertion is not planned for the
first implementation.

`|>` is syntactic sugar:

```text
x |> f(a = b)
```

elaborates to the package-declared application of `f` to `x` and its named
arguments. It does not mean “apply a pattern transform” universally. Type checking
may resolve it to a pure transform, lawful optic, realization, analysis, or
another declared callable operation.

`>>` and `||` are similarly capability-checked. They are not hard-coded to
`Pattern<MidiEvent>` and are not overloaded by string-name dispatch in the
scheduler.

### Type system

The target is Hindley-Milner-style inference extended with:

- nominal algebraic data types;
- parameterized types;
- row-typed records;
- qualified package types;
- capability classes;
- an effect row on function/computation types.

Representative types are:

```text
Pattern<Note>
Diagram<jazz.HarmonicStructure>
Analysis<set_theory.PrimeForm>
Transform<A, B>
Relation<A, B>
Constraint<A>
Policy<Candidate, Cost>
Optimizer<A, B, Cost>
Action<G, X>
Lens<S, V>
RealizationRequest<A, Target>
A -> B
A ->{Random, Solver} B
Computation<{Transport}, Unit>
```

### Inference and annotations

Type signatures are optional for non-recursive private definitions when the
compiler can infer one unambiguous principal type. Signatures are required for:

- every exported definition;
- recursive definitions;
- package registrations and notation-provider entry points;
- empty collections or other expressions whose carrier cannot be determined;
- effectful public functions; and
- any definition for which package defaults leave more than one valid theory,
  model, context, transform class, or realization target.

An annotation constrains and checks inference; it is never a cast, a package
selection, or a request to guess missing semantics. Inference may propagate a
theory, model, and context already carried by an input diagram through a
well-typed transformation. It must not invent those values from:

- a bus, track, preset, instrument, MIDI channel, or output device;
- a package import alone;
- an identifier spelling such as `chord`, `row`, `raga`, or `cycle`;
- a string's contents; or
- whichever model or context was most recently used.

Package defaults may fill declared named arguments only after a package,
theory, model, and context are unambiguous. Expansion records every such
default and its provenance. When two packages or models would type-check, the
source must qualify the operation or annotate the intended type.

Inference checks transform source and target sorts, theory/model/context
requirements, constraint subject types, policy objective types, target
capabilities, and effect rows together. It does not erase those distinctions
to `ModelValue`, `String`, or an untyped callback.

Distinct semantic operations have distinct nominal types. Invertible actions,
ordinary transforms, partial transforms, relations, optimizers, stochastic
kernels, continuous controls, and lenses are not all called `Lens`.
Capabilities may make generic functions polymorphic without erasing those
distinctions.

Linear audio-resource typing is deferred. Routing graphs receive structural
linearity and cycle checks before runtime; the target type grammar leaves room
for affine capabilities later without making them a prerequisite for the
generalized architecture.

## Literal and notation policy

Strings are always `String`. A double-quoted value does not acquire
`Pattern<Note>`, `Pattern<Drum>`, or a chord type from ambient context.
Ambient `FromMiniNotation` dispatch is rejected because small type changes can
silently reinterpret the same text.

Notation is selected by an ordinary, qualified constructor registered as a
compile-time notation provider:

```neume
use notation.degree as degree
use tradition.jazz_piano as jazz
use tradition.arabic_maqsum as maqsum

melody = degree.notes("^1 ~ [^2 ^3] ^5")
changes = jazz.chords("Dm7 | G7alt | Cmaj9")
rhythm = maqsum.strokes("D T - T D - T -")
```

The call grammar is generic. The selected provider owns the foreign parser,
subspans, formatter, diagnostics, and structural result type. Its elaborated
value contains addressable children; the original string is not retained as
the sole meaning. Constructors provide an equivalent notation-free path:

```neume
use tradition.jazz_piano as jazz

tonic = jazz.chord(
  root = C,
  quality = jazz.major,
  extensions = [jazz.seventh, jazz.ninth]
)
```

Visible multi-line patterns remain ergonomic through ordinary string and list
arguments:

```neume
use notation.degree as degree

melody = degree.notes([
  "^1 ~ [^2 ^3] ^5",
  "^4 ^3 [^2 ^3] ^1"
])
```

There is no universal chord token in the host lexer and no tradition-specific
block keyword. A package can add notation without changing `grammar.js`.

## First-class musical data

The language has no declaration class for a musical domain concept. The
following are expressions that produce ordinary typed values:

- `Theory` and `Model`;
- `Package`;
- `Context<T, M>`;
- `Diagram<A>` and `Region<A>`, whose checked values retain theory, model, and
  context scope;
- analyses with status and provenance;
- `Transform<A, B>` and distinct `PartialTransform<A, B>`,
  `Relation<A, B>`, `StochasticTransform<A, B>`, `Optimizer<A, B, Cost>`,
  lawful `Action<G, X>`, and lawful `Lens<S, V>` types;
- `Constraint<A>` and `Policy<Candidate, Cost>`;
- `RealizationRequest<A, Target>`, `RealizationResult<Target>`,
  correspondences, and derivations;
- patterns, tracks, routing graphs, scenes, cues, and sections;
- complete compositions and live-session descriptions.

The source names are intentionally close to the implemented carrier direction:
`TheoryRef`, `ModelRef`, and `PackageRef` have stable qualified identity;
`MusicalContext` validates a theory/model/context selection;
`MusicalDiagram` is a finite identity-bearing typed hypergraph;
`TransformTerm` retains a typed transform expression and semantic profile; and
`RealizationRequest`, `RealizationPolicy`, and `RealizationResult` keep
constraints, selection, explanation, and materialization separate. The target
language does not expose Rust constructors verbatim, but elaboration must
produce those meanings rather than another closed musical AST.

`use` binds a lexical package namespace. A selected package is still an
ordinary value exported by that namespace:

```neume
use tradition.jazz_piano as jazz

selected : Package
selected = jazz.package

tonal_theory : Theory
tonal_theory = jazz.theory
```

The alias `jazz` is not itself a runtime value and cannot be passed as an
argument. `jazz.package`, `jazz.theory`, `jazz.model`, and the package's other
exports can.

A composition is assembled by constructors:

```neume
piece =
  composition(
    context = concert_context,
    tracks = [
      track(name = "lead", material = lead, target = synth(:soft_lead)),
      track(name = "drums", material = drums, target = kit(:default))
    ],
    form = [
      section("opening", bars(0, 8), voices = all),
      section("answer", bars(8, 16), voices = ["lead", "drums"])
    ],
    routing = routing([
      send("lead", room, amount = -12 dB)
    ])
  )
```

`composition`, `track`, `section`, `synth`, `kit`, `routing`, and `send` are
standard-library constructors. None requires a top-level AST case. Package
constructors may return the same types with more domain-specific defaults.

Global musical settings are an explicit `MusicalContext`, not `@` directives:

```neume
use tradition.jazz_piano as jazz

concert_context : Context<jazz.Theory, jazz.Model>
concert_context =
  context(
    theory = jazz.theory,
    model = jazz.twelve_tet_model,
    tuning = jazz.concert_a(440 hz),
    temporal = meter(4, 4, tempo = 84 bpm),
    package = jazz.package,
    seed = seed(47)
  )
```

Local overrides create a new context value or focus a transformation on a
region. Context inheritance is ordinary immutable data flow and appears in
expansion.

## Commands and effects

Constructing data never starts playback, changes a device, writes a file,
mutates a plugin, sends MIDI/OSC, advances a live solver, or commits an
improvisational branch.

Those actions are typed commands. Constructing a command is pure; executing it
requires `perform` in an effectful computation:

```neume
launch_chorus =
  handler(\event ->
    do {
      perform(transport.launch(scene = chorus));
      perform(transport.set_intensity(0.82))
    }
  )
```

`transport.launch(...)` is a `Command<Unit>`. It has no effect if merely bound
to a name. The type of `launch_chorus` exposes its `Transport` effect.

Score files normally export a pure `Composition`; `neume play`, `export`, the
TUI, or a host embeds that value and chooses the operation. There is no implicit
top-level execution. Hooks, cues, input routes, scene changes, device control,
file access, and plugin mutation become handler or command values rather than
bespoke top-level statements.

Parameter automation is pure time-indexed data attached to a track or routing
graph. A live knob change is a command. This distinction makes offline
rendering deterministic while retaining interactive control.

The existing free-monad/effect-handler machinery should be generalized and
wired beneath this surface. Pure transformations must not be routed through an
effect handler merely because effect infrastructure exists.

## Contrasting target-language examples

All five examples below are illustrative target syntax. They deliberately use
the same host forms:

- `context(...)` constructs a context value;
- a qualified package function constructs a diagram;
- `apply(transform, diagram)` applies a typed transformation;
- `realization(...)` constructs a pure realization-request value; and
- `realize(request)` performs bounded off-thread realization and returns a
  result value with a correspondence and derivation.

Those names are ordinary functions, not parser productions. A package may
export a concise wrapper, but it must elaborate to the same carriers and may
not introduce a tradition keyword.

### Tonal material

The host language has no universal `Chord`, chord-symbol token, `HarmonyBody`,
or `chord` transform. Chordal harmony is one package:

```neume
use tradition.jazz_piano as jazz
use target.keyboard as keys

tonal_context : Context<jazz.Theory, jazz.Model>
tonal_context =
  context(
    theory = jazz.theory,
    model = jazz.twelve_tet_model,
    tuning = jazz.concert_a(440 hz),
    temporal = meter(4, 4, tempo = 84 bpm),
    package = jazz.package,
    seed = seed(47)
  )

changes : Diagram<jazz.HarmonicStructure>
changes =
  jazz.progression(
    context = tonal_context,
    content = jazz.chords("Dm7 | G7alt | Cmaj9"),
    spans = [bars(2), bars(2), bars(4)]
  )

leading : Transform<
  Diagram<jazz.HarmonicStructure>,
  Diagram<jazz.KeyboardVoicing>
>
leading =
  jazz.voice_leading(
    voicing = jazz.drop2,
    range = range(C3, C6),
    common_tones = jazz.hold,
    top_line = jazz.prefer_stepwise
  )

voiced = apply(leading, changes)

tonal_request : RealizationRequest<
  Diagram<jazz.KeyboardVoicing>,
  keys.Keyboard
>
tonal_request =
  realization(
    input = voiced,
    target = keys.keyboard(voices = 4),
    constraints = [
      jazz.within_range(range(C3, C6)),
      jazz.no_voice_crossing
    ],
    policy = jazz.balanced_motion
  )

tonal_result = realize(tonal_request)
```

`jazz.chords` is a selected notation provider. It returns structured entities
with root spelling, members, extensions, alterations, omissions, bass, source
subspans, and package identity. The global voice-leading operation preserves
voice correspondence; realization explains the chosen path in its derivation.

### Serial material

Serial operations are typed transformations over a row diagram, not special
expression variants:

```neume
use theory.twelve_tone as serial
use target.keyboard as keys

serial_context : Context<serial.Theory, serial.Model>
serial_context =
  context(
    theory = serial.theory,
    model = serial.pitch_class_model,
    temporal = pulse(unit = 1/8),
    package = serial.package,
    seed = seed(12)
  )

prime : Diagram<serial.Row>
prime =
  serial.row(
    context = serial_context,
    values = [0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10]
  )

row_operation : Transform<Diagram<serial.Row>, Diagram<serial.Row>>
row_operation =
  compose([
    serial.invert(axis = 5),
    serial.retrograde
  ])

derived = apply(row_operation, prime)

serial_request =
  realization(
    input = derived,
    target = keys.keyboard(voices = 1),
    constraints = [serial.preserve_order],
    policy = serial.nearest_register(center = C4)
  )

serial_result = realize(serial_request)
```

The qualified `serial.invert` is unrelated to a tonal package's identically
spelled export. Its source and target types make accidental interchange a
compile error.

### Non-12-TET material

The equal-division theory and a nineteen-division model are separate values;
the compiler does not encode twelve pitch classes in `Diagram`:

```neume
use theory.equal_division as edo
use target.mpe as mpe

edo19 = edo.model(divisions = 19, period = ratio(2, 1))

edo_context : Context<edo.Theory, edo.Model>
edo_context =
  context(
    theory = edo.theory,
    model = edo19,
    tuning = reference_pitch(A4, 440 hz),
    temporal = pulse(unit = 1/8),
    package = edo.package,
    seed = seed(19)
  )

line19 : Diagram<edo.StepPitch>
line19 =
  edo.sequence(
    context = edo_context,
    steps = [0, 3, 6, 8, 11, 14, 17, 19]
  )

edo_request =
  realization(
    input = line19,
    target = mpe.channel_zone(channels = 8, bend_range = 2 semitones),
    constraints = [mpe.within_bend_range],
    policy = edo.minimize_tuning_error(maximum = 2 cents)
  )

edo_result = realize(edo_request)
```

Nineteen divisions is carried by `edo19` and the context identity, not by a
hard-coded `PitchClass` enum or a MIDI channel.

### Directional modal material

Directional melodic behavior is structural data, not a host `raga` or `scale`
declaration:

```neume
use tradition.hindustani.yaman as yaman
use target.monophonic as mono

yaman_context : Context<yaman.Theory, yaman.Model>
yaman_context =
  context(
    theory = yaman.melodic_theory,
    model = yaman.pedagogical_model,
    tuning = yaman.sruti_reference(Sa = 220 hz),
    temporal = yaman.unmetered,
    package = yaman.package,
    seed = seed(47)
  )

opening : Diagram<yaman.MelodicRoute>
opening =
  yaman.route(
    context = yaman_context,
    movements = [
      yaman.establish(yaman.Sa),
      yaman.approach(yaman.Ga, through = [yaman.Re]),
      yaman.dwell(yaman.Ga),
      yaman.ascend_through([yaman.MaTivra, yaman.Pa, yaman.Ni]),
      yaman.return_through([yaman.Pa, yaman.Ga, yaman.Re, yaman.Sa])
    ]
  )

modal_request =
  realization(
    input = opening,
    target = mono.instrument(range = yaman.madhya_register),
    constraints = [
      yaman.respect_directional_movements,
      yaman.end_on(yaman.Sa)
    ],
    policy = yaman.pedagogical_phrase
  )

modal_result = realize(modal_request)
```

This package vocabulary is explicitly a bounded pedagogical computational
model. Neither the package nor this example claims to encode a complete raga
practice, performance lineage, or cultural authority.

### Cyclic and interlocking material

Cyclic support and inter-part complementarity are typed relations and
constraints, not a `gamelan` block or scheduler callback:

```neume
use tradition.balinese.kotekan as kotekan
use target.paired_metallophone as pair

kotekan_context : Context<kotekan.Theory, kotekan.Model>
kotekan_context =
  context(
    theory = kotekan.interlocking_theory,
    model = kotekan.pelog_model,
    tuning = kotekan.ensemble_tuning("example-pair"),
    temporal = kotekan.gongan(beats = 8),
    package = kotekan.package,
    seed = seed(8)
  )

contour : Diagram<kotekan.CyclicFigure>
contour =
  kotekan.figure(
    context = kotekan_context,
    degrees = [1, 2, 3, 5, 3, 2, 1, 5]
  )

partition : Transform<
  Diagram<kotekan.CyclicFigure>,
  Diagram<kotekan.InterlockingPair>
>
partition =
  kotekan.partition(
    roles = [kotekan.polos, kotekan.sangsih],
    phase = kotekan.eighth_note_interlock
  )

parts = apply(partition, contour)

kotekan_request =
  realization(
    input = parts,
    target = pair.instrument(pairing = kotekan.example_pair),
    constraints = [
      kotekan.complementary_onsets,
      kotekan.preserve_cycle_boundary
    ],
    policy = kotekan.balanced_register
  )

kotekan_result = realize(kotekan_request)
```

The package must document the scope and provenance of its model and avoid
presenting one ensemble's tuning or interlocking practice as universal.

All five examples elaborate through the same
theory/package/context/diagram/transform/constraint/policy/realization core.
No package name is matched by the scheduler, and none of the domain nouns
above adds a host-language grammar production.

## Tradition and theory packages

A package is a resolved compile-time value environment plus structural
metadata. It provides:

- qualified types, constructors, operations, and notation providers;
- theory/model registrations and capability evidence;
- defaults with citations and versioned provenance;
- analyses, constraints, cost policies, and realizers;
- instrument capability profiles;
- formatter and expansion metadata;
- diagnostic vocabulary and remediation;
- executable examples and scope documentation.

Package imports do not mutate global compiler state in source order.
Resolution constructs an immutable environment before elaborating
definitions. Package composition checks duplicate identifiers, conflicting
defaults, incompatible model requirements, and law/capability evidence.

Package conveniences must elaborate to registered core operations. They may
not install scheduler callbacks keyed by package name, infer semantics from
routing labels, or emit captured MIDI as their semantic result.

External packages use the same registration protocol as built-ins. Proving
extensibility requires a package with a new object sort, notation provider,
transform, realizer, and diagnostic to compile without adding an AST or
scheduler match arm.

## AST and lowering architecture

### Surface representation

Tree-sitter continues to produce a concrete syntax tree for editing,
formatting, comments, and error recovery. A compact source AST contains only:

- `Use`, `Export`, `TypeSignature`, `Definition`, `Data`, `Class`, and
  `Instance`;
- generic expression, pattern, and type nodes;
- a generic notation-provider call retaining the raw literal and subspan map;
- source identity and spans.

It has no `HarmonyDecl`, `VoiceDecl`, `SectionDecl`, `Solve`, `PlrWalk`, or
tradition-specific node.

### Elaboration phases

Compilation is an explicit pipeline:

1. Parse source to CST and compact source AST.
2. Resolve module and package environments.
3. Invoke registered notation providers and retain their subspan maps.
4. Desugar only generic syntax (`|>`, `where`, operator sections, named
   arguments) into core application.
5. Infer and check types, capabilities, effect rows, theory/model indices, and
   context requirements.
6. Elaborate package constructors to fully qualified primitive terms.
7. Construct validated ordinary theory/package/context/diagram/transform/
   realization carrier values with stable identities and source provenance.
8. Check registered theories and structural constraints off the audio thread.
9. Analyze, transform, and realize abstract material and produce a derivation.
10. Materialize realized diagrams into ordinary finite patterns, routing, and
    session data.
11. Project checked semantic values to Panproto when persistence, views, or
    history require canonical interchange.
12. Compile effectful handlers to typed runtime commands and pass only bounded
    schedules, automation blocks, identity tags, and command messages to the
    real-time engine.

There is one lowering path. Formatting works from CST/source AST; semantic
tools work from typed core and ordinary semantic carriers. Panproto consumers
work from the structural projection rather than causing semantic crates to
adopt a bridge value as their carrier. The compiler never unparses an old AST
merely to reparse it into the new one.

### Typed core

The core expression IR contains variables, literals, lambdas, applications,
lets, constructors, records, matches, generic composition primitives, and
explicit effect operations. Musical values enter as fully qualified primitive
constants or structural references with declared types.

Current complex syntax such as solves, PLR walks, stochastic choices,
automation, arcs, roles, and long-form transforms lowers to ordinary registered
constructors and distinct typed transform terms. It is not preserved as a
closed Rust `Expr` variant.

### Normative expansion boundary

`neume expand` runs parsing, package/module resolution, notation-provider
parsing, generic desugaring, type/capability/effect checking, and package
constructor elaboration. It then prints the typed core in a stable readable
form, including:

- fully qualified package, theory, model, and operation identities;
- inferred types and every explicit or propagated context requirement;
- capabilities and effect rows;
- notation expansion into structural children;
- primitive transform composition and semantic classes;
- hard constraints separately from cost/selection policy;
- seed paths and package defaults with provenance;
- realization-request boundaries; and
- source-to-core identity links and package/schema revisions.

Ordinary expansion stops after a checked `RealizationRequest` has been
constructed. It must not:

- execute effectful commands;
- enumerate or rank realization candidates;
- invoke a solver or choose a realization result;
- materialize diagrams into patterns, schedules, MIDI, notation, or audio;
- contact devices, plugins, files, or live transport; or
- rewrite the source into deleted legacy syntax.

`neume realize --explain` is a separate explicit operation. It may run bounded
candidate generation and solving, then print the selected
`RealizationResult`, alternatives, correspondence, and derivation. Event
materialization remains a later `compile`, `play`, `render`, or `export`
boundary. This separation keeps ordinary expansion deterministic and
structural without hiding an abstract object behind thousands of events.

Expansion is not macro text substitution and is not a source-modernization
tool. It reports the meaning of accepted target syntax; it never accepts an
obsolete construct merely to show its replacement.

## Panproto-backed semantic transport

“Transport” has two meanings in this workspace and they remain separate.

### Semantic transport

The compiler's in-process semantic values are the ordinary typed carriers
owned by `neume-structure`, `neume-transform`, `neume-realize`, and the package
contract. Their canonical persisted/interchange projection is a versioned
Panproto program graph, not the current Serde-tagged `Program`/`Stmt`/`Expr`
union and not opaque unparsed source constraints. Semantic crates do not
expose Panproto `ModelValue` as their public carrier; `neume-panproto` owns the
structural projection.

Schemas structurally represent:

- modules and resolved packages;
- definitions and typed core terms;
- theories, models, contexts, diagrams, regions, and analyses;
- transform terms and their semantic class;
- constraints, policies, realization requests/results, correspondences, and
  derivations;
- compositions, tracks, form, routing, automation, and handlers;
- source spans, stable identities, and provenance.

The Panproto components have distinct responsibilities:

- `panproto-schema`: structural protocols and instances;
- `panproto-gat`: theory/model declarations and scoped law checks;
- `panproto-lens`: editable native and foreign representations with explicit
  complements;
- `panproto-mig`: one-time repository rewrite while the unreleased schema is
  replaced;
- `panproto-vcs`: structural history, diff, merge, and olog queries.

Native parse/format uses the CST and an explicitly law-tested
source-to-semantic lens. Alternate language and notation documents operate
through capability-indexed partial lenses with declared laws and domains.
Unsupported information travels in a typed route complement; a lossy route
cannot silently overwrite canonical structure.

`ModelValue` is a bridge representation, not an excuse to erase every domain
value into a string. The current `to_panproto` fallback that unparses solves,
walks, or other unsupported expressions into opaque text must be deleted.
Every supported semantic value receives a structural schema or compilation
error.

### Playback transport

Playback transport is the live engine's play/stop/seek/launch command system.
It consumes compiled `Command` values and materialized session state; it does
not evaluate arbitrary Panproto graphs on the audio callback. Panproto may
store command definitions, handlers, histories, and stable identities off
thread. Runtime queues carry bounded typed enums and payloads.

This boundary preserves structural history and provenance without turning the
audio engine into a schema interpreter.

## Diagnostics

Diagnostics are produced at the earliest responsible layer and retain a chain
to expanded core details.

1. **Parse diagnostics** identify malformed generic syntax.
2. **Resolution diagnostics** identify missing packages, versions, exports,
   aliases, notation providers, or ambiguous exposed names.
3. **Notation diagnostics** use package vocabulary and point to subspans inside
   notation strings.
4. **Type diagnostics** show inferred source/target sorts, context
   requirements, capabilities, and effect rows.
5. **Applicability diagnostics** explain why a transform is undefined for the
   selected carrier.
6. **Structural diagnostics** report violated theory or package invariants.
7. **Realization diagnostics** distinguish impossible hard constraints from
   policy costs and show rejected candidates or unavailable instrument
   capabilities.
8. **Runtime diagnostics** concern devices, plugins, transport state, and
   materialized commands only.

The primary message uses the selected package vocabulary:

```text
drop-2 needs at least four realized voices; this request provides three
```

An expanded note identifies the core operation and evidence:

```text
jazz_piano@1::drop2 requires CardinalityAtLeast<4>
inferred target: KeyboardVoicing<3>
```

Every diagnostic carries source span, definition identity, package/version,
theory/model, and where applicable derivation identity. Defaults are never
silent: expansion records them, and diagnostics name the package and source
that supplied them.

Unknown buses, presets, package terms, transforms, or notation tokens are hard
errors. The compiler does not fall back to a generic synth, default chord,
default theory, or stringly scheduler call.

## Reuse versus deletion

The clean break should preserve working abstractions while deleting their
closed syntax shells.

### Wire forward

- modal frames, tuning recipes, cycles, punctuation, role schemes, and
  tradition registries become package values;
- pattern sequential/parallel algebra remains the final materialized layer;
- law-checked group, groupoid, operad, signal, and lens implementations remain
  registered primitives where their semantics fit;
- constraint engines, anytime search, deterministic seed paths, and objective
  machinery become realization services;
- the free-monad handlers remain the implementation base for genuinely
  effectful operations;
- built-in synth, bus, send, session, and automation types remain runtime
  targets of composition values;
- Tree-sitter remains the editing parser;
- Panproto theory, schema, lens, migration, VCS, and olog integrations are
  extended rather than bypassed.

### Delete in the language replacement

The following are not compatibility surfaces:

- all `@` directives and directive-specific AST variants;
- `HarmonyDecl`, `HarmonyBody`, the universal `chord_symbol` lexer, chord
  string storage, and scheduler chord-name dispatch;
- top-level `theory`, `bus`, `instrument`, `percussion`, `voice`, role-voice,
  `section`, `loop`, `transform`, `solver`, `constraint`, `mod`, `send`, `fx`,
  `group`, `scene`, `device`, `surface`, `mapping`, `cue`, `hook`, `album`,
  `input`, `route`, and clock declaration productions;
- `InstrumentDecl`, `InlineVoiceDecl`, `RoleVoicesDecl`, and
  `desugar_program`; their recent ergonomic forms do not become permanent
  parallel AST variants;
- musical `Expr` variants for solve chains, GIS/PLR walks, arcs, automation,
  cycles, stochastic operations, branching, and similar closed forms once
  their typed constructors exist;
- short and long `TransformDecl` syntax where it conflates patterns, structural
  optics, migrations, and ordinary transforms;
- inline module declarations and the current import/export AST;
- string-keyed central scheduler dispatch for package operations;
- opaque source-string constraints in Panproto schemas;
- `to_panproto` stringification fallbacks;
- current Serde-tagged AST as a persisted semantic interchange format;
- compatibility parsers, aliases, legacy formatter branches, feature gates,
  and source-modernization commands.

Repository examples, fixtures, snapshots, documentation, and tests move in the
same replacement. Obsolete syntax receives negative parser tests. Historical
design notes may remain only when clearly marked superseded.

The current `neume fmt`, `expand`, and `lint` commands survive as concepts but
are reimplemented over the new source AST and semantic graph. `expand` never
emits a deleted syntax.

The replacement parser must reject, rather than desugar or warn about,
representative legacy forms such as:

```text
@bpm 128
theory pitch : 12-TET
harmony 'changes' = Cmaj7 Am7 Dm7 G7
bus drums @ ch=10 : device 'Elektron/Digitakt'
voice lead on synth = "c4 e4 g4"
section 'chorus' bars 8..16
solve { slots 8 of '?d'; where [all_different] }
walk changes over :plr from 'C' step { P:1, L:2, R:2 }
transform brighten = ...
```

They are not an old dialect and receive no compatibility parser, feature
flag, deprecation period, alias, or source-modernization command. Repository
fixtures are rewritten once and the old AST branches are deleted. A Panproto
migration may help rewrite internal persisted test data during that change,
but it does not make obsolete source valid input.

## Conflicts resolved

| Conflict | Decision |
| --- | --- |
| One declaration versus packages/imports | One value-definition form; fixed `use`/`export` forms exist because lexical scope is compile-time, not a value. |
| Haskell application versus current calls | Keep `f(args, named=value)` and `|>`; reject whitespace application and `$`. |
| Mandatory currying | Functions are first class; partial application uses lambdas or explicit package APIs. |
| Ambient mini-notation type classes | Strings remain strings; qualified notation providers parse structurally at compile time. |
| No module syntax because Panproto has projects | Source files are modules and use explicit qualified imports; Panproto transports resolved identities afterward. |
| Current ergonomic musical declarations | Useful semantics survive as constructors; the dedicated statement variants and desugar pass are deleted. |
| One universal lens | Preserve distinct transforms, actions, relations, optimizers, stochastic kernels, and true lenses. |
| Current chord strings versus generalized structure | Chords move entirely into typed tonal packages; the host lexer and universal AST know nothing about them. |
| Direct scheduling of high-level forms | Analysis, transformation, and realization complete before scheduling; the scheduler sees realized diagrams/patterns only. |
| Panproto everywhere versus real-time safety | Ordinary typed carriers are the in-process semantics; Panproto is their canonical off-thread interchange projection, and the audio callback receives bounded materialized data. |
| Compatibility migration | `panproto-mig` may rewrite repository data once; old source/schema readers are then deleted. |

## Consequences

### Positive

- A new tradition or theory can add vocabulary and notation without a grammar,
  AST, or scheduler edit.
- Chord construction becomes more powerful while ceasing to define the
  universal model.
- Structural history, alternate views, diagnostics, and realization share one
  semantic identity graph.
- Pure composition remains deterministic and testable; live mutation is
  explicit.
- Existing mathematical and musical abstractions are wired through a coherent
  typed boundary rather than replaced by surface copies.

### Cost

- The parser, AST, elaborator, formatter, denotation, scheduler boundary, and
  every repository source must change together.
- Package notation providers need robust subspan-aware parsers.
- Type inference must account for theory/model indices, capabilities, and
  effects.
- Panproto schemas must become structural enough to replace current opaque
  fallbacks.
- The clean break invalidates all current `.neu` files and stored prerelease
  semantic artifacts.

These costs are accepted. Maintaining the current language alongside the
target would be more expensive and would prevent the generalized architecture
from becoming the single semantic path.

## Implementation gate

Implementation may proceed only through one vertical slice:

1. define the compact source AST and typed core;
2. define package resolution and structural Panproto schemas;
3. implement one tonal and one non-chordal package;
4. elaborate both through the same core;
5. realize both through the generic boundary;
6. rewrite all repository sources;
7. delete the old grammar, AST variants, desugaring, dispatch, and persisted
   semantic format.

Landing a second permanent syntax path, retaining old/new AST variants, or
adding another musical top-level keyword violates this ADR.
