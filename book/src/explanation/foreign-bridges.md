# Foreign bridges as partial semantic lenses

Neume translation is bidirectional where two languages share a musical
representation. It is deliberately undefined where they do not. This chapter
explains why that boundary is necessary and how Panproto fits into the design.

## Three different questions

It is easy to collapse three distinct claims into one:

1. Can Neume parse a language?
2. Can Panproto preserve or transform that language's syntax tree?
3. Can the language express the same musical object as another language?

A positive answer to the first two questions does not imply a positive answer
to the third. Neume can parse a SuperCollider `SynthDef`, but a `SynthDef` is a
synthesis graph, not a timed voice pattern. No honest conversion can turn every
such graph into ABC notes.

The registry therefore records grammar, source-syntax, and semantic-view
evidence separately.

## The shared view

The stateless translator factors supported programs through `ProgramView`:

```text
foreign source -> foreign schema -> ProgramView -> target schema -> target source
```

`ProgramView` currently selects tempo, ordered voices, bus identities, and
linear one-bar note and rest patterns. This selected view is smaller than every
full source language.

That restriction is useful. It gives every supported target enough information
to emit code that actually plays or renders:

- Lilypond receives notes and rests;
- ABC receives tunes and note tokens;
- SuperCollider receives `Pdef` and `Pbind` patterns;
- Csound receives instruments and score events;
- Tidal receives pattern connections.

Full targets also receive structural carriers for identity, routing metadata,
and unselected program complement. Those carriers are not the musical result.
Every selected note, rest, duration, pitch, and pattern connection comes from
native executable or renderable target syntax.

## Partial lenses

An ordinary asymmetric lens uses total functions:

$$
\mathsf{get}: A \to B, \qquad
\mathsf{put}: A \times B \to A.
$$

Real programming languages generally require partial versions:

$$
\mathsf{get}: A \to B + E, \qquad
\mathsf{put}: A \times B \to A + E.
$$

Here $E$ includes `UnencodableComplement`. Lens laws apply on the domain where
both operations succeed:

- GetPut: projecting and restoring a supported program changes nothing;
- PutGet: a supported native edit is visible after restoration;
- PutPut: applying two supported edits behaves like applying the second edit.

The checked domain matters. Claiming these laws for every ABC, Csound, Haskell,
Lilypond, Neume, or SuperCollider program would be false.

## What Panproto contributes

Panproto supplies the schema and optic layer around concrete syntax. Each
foreign parser produces a `panproto_schema::Schema`. Bridge code navigates
typed vertices and edges, builds a target schema with `SchemaBuilder`, and uses
`pretty_with_protocol` for emission.

This gives Neume structural edit propagation. For example, changing a Csound
score pitch from `36` to `38` changes the `number` vertex connected as the
first `pfield` of a `score_statement_instr`. The inverse bridge reads that
field as MIDI pitch and produces `d2` instead of `c2`.

Panproto cannot invent a semantic correspondence. It can faithfully expose a
`SynthDef` tree, but the Neume bridge must still say that the tree is outside
the selected `ProgramView`.

## Why marker transport was wrong

An earlier implementation put the original Neume voice body in foreign
comments or sentinel calls. That made `parse(emit(program))` appear equal even
when the foreign runtime never saw equivalent music.

For example, this is storage, not translation:

```supercollider
// @neume voice bass on synth = "c2 e2 g2 c3"
```

The comment does not schedule a note. The same problem occurs when arbitrary
Neume expressions are hidden in a Lilypond command or a made-up Tidal
function. A structural carrier may retain identity or unselected complement,
but it cannot justify a claim that its payload executes as foreign music.

The full-language views now emit every supported voice body as native music.
Their voice sentinels always contain `""`, and the inverse bridge always takes
the body from the native AST. Opaque Neume voice expressions are rejected.

## A program that translates fully

This Neume program belongs to the common subset:

```neume
@bpm 120
voice bass on synth = "c2 ~ e2 g2"
```

Its Csound projection is executable:

```csound
<CsoundSynthesizer>
<CsInstruments>
instr neume_4_bass__bus_synth
out oscili(p5, cpsmidinn(p4))
endin
</CsInstruments>
<CsScore>
t 0 120
i "neume_4_bass__bus_synth" 0 1 36 0.15748
i "neume_4_bass__bus_synth" 2 1 40 0.15748
i "neume_4_bass__bus_synth" 3 1 43 0.15748
</CsScore>
</CsoundSynthesizer>
```

The missing score event at beat 1 is the rest. Changing the first score pitch
to `38` and translating back produces:

```neume
@bpm 120
voice bass on synth = "d2 ~ e2 g2"
```

ABC and SuperCollider edit tests exercise the same property through their own
native ASTs.

## Programs that do not translate fully

### A target-specific synthesis graph

```supercollider
SynthDef(\cloud, { |out = 0|
    Out.ar(out, GrainSin.ar(2, Dust.kr(12), 0.08, LFNoise1.kr(2)))
}).add;
```

This is valid SuperCollider. It has no timed pitch pattern selected by the
current view, so translation returns `UnencodableComplement`.

### A Csound orchestra without a compatible score

```csound
<CsoundSynthesizer>
<CsInstruments>
instr 1
a1 rand 0.2
out a1
endin
</CsInstruments>
</CsoundSynthesizer>
```

The orchestra describes noise synthesis. There are no supported `i` events
whose first p-field is a MIDI pitch. Neume does not fabricate notes from it.

### An opaque Neume expression

```neume
voice bass on synth = (bass_line |> repeat(32) |> fade_in(0, 4, 0))
```

The current hub does not contain a typed representation of this expression.
Foreign emitters reject it instead of embedding its text in inert syntax.

### General Tidal code

```haskell
d1 $ every 3 (jux rev) $ fast 2 $ s "[bd sn]*2"
```

The Tidal parser recognizes more structure than the linear common subset can
currently preserve. Parsing support is therefore broader than pairwise
translation support.

## Two complement forms

The full views serialize `ProgramView.complement` inside grammar-parsed target
carriers. Each entry must fit on one source line. The inverse bridge restores
it unchanged, but the target runtime does not execute it. A translation with a
nonempty complement therefore provides native equivalence for the selected
musical view and retention for the unselected source state. It does not claim
whole-program behavioral equivalence.

The TidalMini projection uses a different form. Its visible mini-notation text
cannot contain tempo, voice identity, extra voices, or declarations. The
stateful projection stores those fields in a typed complement outside the
source while the user edits one visible pattern.

That stateful lens does not imply that copied bare mini-notation contains the
whole composition. Standalone TidalMini emission rejects any state it would
discard.

The same distinction guides future richer views. A target-specific editor can
retain unselected source state in a typed external complement. A self-contained
full view can serialize inert complement state while still requiring native
target behavior for every selected musical body. It must report any body or
carrier state that it cannot represent safely.

## Why the subset should grow through types

The next increments should add typed common structures, not more text carriers.
Examples include:

- durations independent of a uniform grid;
- chords and simultaneous events;
- nested and polymetric patterns;
- target-neutral automation and effects;
- typed pattern transformations;
- synthesis graphs where a genuine cross-language algebra exists.

Each addition expands `ProgramView` or replaces it with a more general semantic
object. The foreign bridges then map native AST nodes into that object. This is
how Panproto's categorical structure and Neume's musical abstractions reinforce
each other.

## Implementation invariants

The bridge layer follows three rules:

1. Parse foreign text through its registered grammar.
2. Navigate and classify parsed source through schema vertices and edges.
3. Build target syntax through `SchemaBuilder` and the registered pretty path.

Literal construction is encoding into a schema, not source parsing. Known
formatter repairs must be driven by schema structure and reparsed.

## Evidence and tests

The executable pairwise corpus lives in
[`e2e_translation.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/tests/e2e_translation.rs).
It checks every full-language pair on linear mini-notation, native output
shapes, native pitch edits, content-free identity carriers, program-complement
retention, multiline-carrier rejection, and explicit rejection of opaque voice
expressions.

Dedicated MusicXML, SMF, and Scala codecs expose separate typed structural
lenses. Their evidence names the selected view and retained complement rather
than borrowing the `ProgramView` claim.

## See also

- [Reference: foreign-language translation](../reference/foreign-languages.md)
- [Tutorial: switching language views](../tutorials/04-language-views.md)
- [Semantics: cross-language bridges](./semantics/09-bridges.md)
