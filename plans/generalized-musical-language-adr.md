# ADR: One typed language for generalized musical structure

Status: accepted for ARC-002.
Date: 2026-07-25.
Scope: target `.neu` language architecture.
Normative terminology:
[`generalized-musical-glossary.md`](./generalized-musical-glossary.md).

This decision supersedes the target-surface decisions in the earlier
repository-local design note `notes/neume-homogenization-rfc.md` where they
conflict with this document. The semantic requirements in
[`generalized-musical-architecture.md`](./generalized-musical-architecture.md)
remain authoritative. Syntax sketches in that plan are illustrative; this ADR
owns the target language direction.

Neume is prerelease. This ADR defines a clean replacement, not a migration or
compatibility layer.

## Decision

Neume will be one statically typed, expression-oriented language with:

- a small, fixed grammar for modules, types, value definitions, effects, and
  generic expression forms;
- ordinary first-class values for musical theories, models, contexts,
  structures, analyses, transforms, realization requests, patterns, routing
  graphs, sections, and complete compositions;
- qualified packages that provide domain vocabulary, notation parsers,
  constraints, realizers, diagnostics, and defaults;
- a typed core expression IR with no variants named after particular musical
  traditions or theories;
- a Panproto structural representation as the canonical semantic transport
  between elaboration, checking, realization, views, and history;
- explicit effects for actions that mutate a live session or interact with
  external systems;
- a final materialization boundary that produces bounded schedules and typed
  runtime commands before anything reaches the audio callback.

The language keeps the homogenization RFC's central insight—musical nouns are
values, not top-level grammar productions—but rejects a literal Haskell clone.
Neume will use familiar call syntax with positional and named arguments:

```neume
voice_lead(changes, voicing = jazz.drop2, range = C3..C6)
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
   voices, sections, lenses, solvers, walks, scenes, sends, cues, hooks, and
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
remain unambiguous. Package versions are resolved by the project manifest and
lock data, not embedded ad hoc in every source file. Expansion prints the
resolved package identity and version.

Inline `module ... end`, current `import 'path'`, implicit source-order
imports, and Panproto project namespacing as a substitute for lexical imports
are deleted. Panproto carries resolved module identity after elaboration; it
does not decide which identifiers a source token denotes.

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
arguments. It does not mean “apply a pattern lens” universally. Type checking
may resolve it to a pure transform, lawful optic, realization, analysis, or
another declared callable operation.

`>>` and `||` are similarly capability-checked. They are not hard-coded to
`Pattern<MidiEvent>` and are not overloaded by string-name dispatch in the
scheduler.

### Type system

The target is Hindley–Milner-style inference extended with:

- nominal algebraic data types;
- parameterized types;
- row-typed records;
- qualified package types;
- capability classes;
- an effect row on function/computation types.

Representative types are:

```text
Pattern<Note>
Structure<jazz.Tonal>
Analysis<set_theory.PrimeForm>
Transform<A, B>
Relation<A, B>
Optimizer<A, B, Cost>
RealizationRequest<A, Target>
A -> B
A ->{Random, Solver} B
Computation<{Transport}, Unit>
```

Type signatures are optional for private score definitions and required for
package exports and public reusable libraries. The compiler infers a principal
type where the supported fragment permits one. It never infers a musical
theory merely from a bus name, MIDI channel, synth preset, or chord-shaped
string.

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
melody = notes("^1 ~ [^2 ^3] ^5")
changes = jazz.chords("Dm7 | G7alt | Cmaj9")
rhythm = maqsum.strokes("D T - T D - T -")
```

The call grammar is generic. The selected provider owns the foreign parser,
subspans, formatter, diagnostics, and structural result type. Its elaborated
value contains addressable children; the original string is not retained as
the sole meaning. Constructors provide an equivalent notation-free path:

```neume
tonic = jazz.chord(
  root = C,
  quality = jazz.major,
  extensions = [jazz.seventh, jazz.ninth]
)
```

Visible multi-line patterns remain ergonomic through ordinary string and list
arguments:

```neume
melody = notes([
  "^1 ~ [^2 ^3] ^5",
  "^4 ^3 [^2 ^3] ^1"
])
```

There is no universal chord token in the host lexer and no tradition-specific
block keyword. A package can add notation without changing `grammar.js`.

## First-class musical data

The following are values, not declarations:

- `MusicalTheory` and `TheoryModel`;
- `MusicalContext`;
- `MusicalDiagram` and theory-indexed structures;
- `MusicalRegion`;
- analyses with status and provenance;
- typed transformations, relations, constraints, and policies;
- realization requests, results, correspondences, and derivations;
- patterns, tracks, routing graphs, scenes, cues, and sections;
- complete compositions and live-session descriptions.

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
concert_context =
  context(
    tempo = 84 bpm,
    meter = 4/4,
    tuning = yaman.sruti_model,
    model = yaman.model,
    seed = 47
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
TUI, or a host embeds that value and chooses the action. There is no implicit
top-level execution. Hooks, cues, input routes, scene changes, device control,
file access, and plugin mutation become handler or command values rather than
bespoke top-level statements.

Parameter automation is pure time-indexed data attached to a track or routing
graph. A live knob change is a command. This distinction makes offline
rendering deterministic while retaining interactive control.

The existing free-monad/effect-handler machinery should be generalized and
wired beneath this surface. Pure transformations must not be routed through an
effect handler merely because effect infrastructure exists.

## Structural and chord ergonomics

The host language has no universal `Chord`, chord-symbol token, `HarmonyBody`,
or `chord` lens. Chordal harmony is one package.

A tonal program can remain concise:

```neume
use tradition.jazz_piano as jazz

changes =
  jazz.progression(
    jazz.chords("Dm7 | G7alt | Cmaj9"),
    spans = [2 bars, 2 bars, 4 bars]
  )

keys =
  changes
  |> jazz.voice_lead(
       voicing = jazz.drop2,
       range = C3..C6,
       common_tones = jazz.hold,
       top_line = jazz.prefer_stepwise
     )
  |> realize(
       target = keyboard(voices = 4),
       policy = jazz.balanced_motion
     )
```

`jazz.chords` returns a structured value with root spelling, members,
extensions, alterations, omissions, bass, source subspans, and package
identity. `voice_lead` returns a typed realization request or optimizer term;
it does not quantize an unrelated MIDI line. Global optimization preserves
voice correspondence and returns a derivation explaining the selected path.

The same expression machinery supports non-chordal domains.

Serial:

```neume
use theory.twelve_tone as serial

row =
  serial.series([0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10])
  |> serial.invert(around = 5)
  |> serial.retrograde()
```

Non-12-TET and spectral:

```neume
use theory.spectral as spectral

sonority =
  spectral.partials(fundamental = 110 hz, indices = [1, 2, 3, 5, 7, 11])

realized =
  sonority
  |> realize(
       target = mpe(strings = 6, bend_range = 48 semitones),
       policy = spectral.minimize_error(max = 7 cents)
     )
```

Directional modal:

```neume
use tradition.hindustani.yaman as yaman

opening =
  yaman.sayr([
    yaman.establish(yaman.Sa),
    yaman.approach(yaman.Ga, through = [yaman.Re]),
    yaman.dwell(yaman.Ga),
    yaman.open_upper_region(through = [yaman.MaSharp, yaman.Ni]),
    yaman.return_via([yaman.Pa, yaman.Ga, yaman.Re, yaman.Sa])
  ])

melody =
  opening
  |> realize(
       target = electronic_lead(range = yaman.Madhya),
       policy = yaman.pedagogical_phrase
     )
```

The package documentation must state that this bounded sayr vocabulary is a
pedagogical computational model, not an encoding of a complete raga practice.

Cyclic/interlocking:

```neume
use tradition.balinese.kotekan as kotekan

figure = notes("60 62 64 65 67 65 64 62")

parts =
  kotekan.partition(
    figure,
    scheme = kotekan.polos_sangsih,
    cycle = kotekan.gong_cycle(8)
  )
  |> realize(
       target = electronic_pair(),
       constraints = [kotekan.complementary_onsets]
     )
```

These examples expand into the same theory/context/diagram/transform/
realization core. No package name is matched by the scheduler.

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
7. Denote typed values into the Panproto program graph with stable identities,
   source links, package versions, and provenance.
8. Check registered theories and structural constraints off the audio thread.
9. Analyze/transform/realize abstract material and produce a derivation.
10. Materialize realized diagrams into ordinary finite patterns, routing, and
    session data.
11. Compile effectful handlers to typed runtime commands.
12. Pass only bounded schedules, automation blocks, identity tags, and command
    messages to the real-time engine.

There is one lowering path. Formatting works from CST/source AST; semantic
tools work from typed core/Panproto values. The compiler never unparses an
old AST merely to reparse it into the new one.

### Typed core

The core expression IR contains variables, literals, lambdas, applications,
lets, constructors, records, matches, generic composition primitives, and
explicit effect operations. Musical values enter as fully qualified primitive
constants or structural references with declared types.

Current complex syntax such as solves, PLR walks, stochastic choices,
automation, arcs, roles, and long-form lenses lowers to ordinary registered
constructors and distinct typed transform terms. It is not preserved as a
closed Rust `Expr` variant.

`neume expand` prints this typed core in a stable readable form, including:

- fully qualified package, theory, model, and operation identities;
- inferred types, contexts, capabilities, and effect classes;
- notation expansion into structural children;
- primitive transform composition;
- constraints, cost policy, seed paths, and defaults with provenance;
- realization boundaries and source-to-core identity links.

Expansion stops before candidate enumeration and event materialization unless
an explicit verbose realization mode is requested. This keeps expansion
stable and useful without hiding the abstract object behind thousands of
events.

## Panproto-backed semantic transport

“Transport” has two meanings in this workspace and they remain separate.

### Semantic transport

The canonical post-elaboration artifact is a versioned Panproto program graph,
not the current Serde-tagged `Program`/`Stmt`/`Expr` union and not opaque
unparsed source constraints.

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

Native parse/format uses the CST and a source-to-semantic lens. Alternate
language and notation views operate through structural lenses. Unsupported
information travels in a complement; a lossy view cannot silently overwrite
canonical structure.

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
  `section`, `loop`, `lens`, `solver`, `constraint`, `mod`, `send`, `fx`,
  `group`, `scene`, `device`, `surface`, `mapping`, `cue`, `hook`, `album`,
  `input`, `route`, and clock declaration productions;
- `InstrumentDecl`, `InlineVoiceDecl`, `RoleVoicesDecl`, and
  `desugar_program`; their recent ergonomic forms do not become permanent
  parallel AST variants;
- musical `Expr` variants for solve chains, GIS/PLR walks, arcs, automation,
  cycles, stochastic operations, branching, and similar closed forms once
  their typed constructors exist;
- short and long `LensDecl` syntax where it conflates patterns, structural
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
| Panproto everywhere versus real-time safety | Panproto is canonical off-thread semantic transport; the audio callback receives bounded materialized data. |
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
