# Foreign bridges as capability-indexed partial lenses

Translation is not a relation between language names alone. It is a relation
between a source document, a target language, a musical capability, a retained
complement, and a loss policy.

This distinction matters because audio and notation languages contain
different kinds of objects. A SuperCollider `SynthDef` is a synthesis graph.
An ABC tune is a finite notation score. A Scala SCL file is a tuning. A Tidal
expression can denote a cyclic pattern, a structural transform, a routing
control, or parameter automation. No single record can represent all of those
objects without erasing their meaning.

## The route family

Let (L) be a concrete language and (c) a route capability. Neume defines a
partial projection only where the language implements that capability:

\[
\mathsf{project}_{L,c}: D_L \rightharpoonup A_c \times C_{L,c}
\]

Here:

- (D_L) is a native text or binary document;
- (A_c) is the established semantic owner for capability (c); and
- (C_{L,c}) is typed state retained outside the selected focus.

The current focus owners are not copies invented by the bridge:

| Capability | Focus owner |
|---|---|
| score | `Composition<AnnotatedMidiEvent>` |
| pattern | named `Pattern<AnnotatedMidiEvent>` values |
| transform | named `TransformTerm` values |
| tuning | `TuningTable` |
| harmony | ordered spelling-aware `TonalChord` values |
| routing | `TypedBus`, `PortKind`, and stable attachments |
| automation | `ParamAutomation` keyed by owner and parameter |

A harmony route is not a score convenience flag. The event score focus has no
enharmonic spelling authority and intentionally normalizes pitch spelling.
Harmony instead uses `neume-tonal` chords so root spelling, chord quality, and
structural modifiers remain semantic data.

A target constructor has the opposite operational direction:

\[
\mathsf{create}_{L,c}: A_c \times C_{L,c} \times P
\rightharpoonup D_L
\]

where (P) is the explicit loss policy. Translation from (L_1) to (L_2)
at capability (c) composes one successful projection with one successful
target construction. The language pair alone is insufficient.

## Partiality is semantic information

A parser can accept a source even when a route rejects it. The grammar says
which syntax trees exist. The route says whether the current tree denotes its
specific focus.

For example, full Tidal syntax can parse all of these forms:

```haskell
p "drums" $ s "bd ~ sd ~"
p "drums" $ fast 2 $ s "bd ~ sd ~"
p "drums" $ s "bd ~ sd ~" # orbit 3
p "drums" $ s "bd ~ sd ~" # gain "0.8"
```

They do not all belong to the same route. The first is a base pattern. The
second carries a structural transform. The third can carry routing when the
orbit is a constant number. The fourth can carry numeric parameter automation.
A dynamic orbit or an unsupported control expression is rejected rather than
stored as an untyped string.

## Complements preserve unselected state

A semantic focus is deliberately smaller than a native document. The
complement retains information needed to restore an unchanged source or move
through another target without claiming that the target executes that state.

Examples include:

- exact source carriers and voice metadata in `ScoreComplement`;
- tempo, cycle span, channel forms, and source functions in
  `PatternComplement`;
- base patterns inside `TransformComplement`;
- Scala tokens, base key, and reference frequency in `TuningComplement`;
- chord spelling and target-specific structural carriers in
  `HarmonyComplement`;
- target-specific bus carriers in routing state; and
- target-specific control carriers in automation state.

Complement retention and target fidelity are different statements. A field
can survive in a complement while having no native target behavior. That is
why score translation also reports each field as native, normalized, retained,
or rejected.

Language-level route support also does not guarantee pairwise construction.
Neume and Tidal each have lawful same-language routing and automation lenses,
but the raw document API cannot infer a target carrier or a lawful identity
mapping between their bus attachments or parameter addresses. It rejects those
cross-language requests until a caller supplies that correspondence.

Harmony is direction-sensitive for the same reason. MusicXML supplies voice,
entity, onset, and divisions slots, so its explicit harmony can construct a
Neume chord list while retaining those slots. A raw Neume chord list cannot
construct MusicXML because it supplies none of them. Once a MusicXML-derived
complement exists, same-arity chord edits can return to those exact slots.

## Route laws are scoped

For a registered route, the checked corpus exercises two central laws.

Unchanged put preserves the native carrier:

\[
\mathsf{put}_{L,c}(d, \mathsf{project}_{L,c}(d)) = d
\]

Constructor projection recovers the selected focus:

\[
\pi_A(\mathsf{project}_{L,c}(\mathsf{create}_{L,c}(a, k, p))) = a
\]

Some route tests exercise additional edit propagation. These results are
bounded evidence over named witnesses, not a universal proof for every grammar
input. A route is advertised only after the current document projects and the
target constructs under the current policy.

SuperCollider's transform constructor illustrates the boundary. It can accept
an identity transform as part of its finite pattern target. It rejects a
nonidentity typed transform, so discovery does not advertise SuperCollider as
a general structural transform target.

## Ambiguity is not registry priority

A Neume voice with four notes can be both a finite score and a one-cycle
pattern. If a target implements both capabilities, two valid paths exist:

```text
Neume document -> score focus -> target score
Neume document -> pattern focus -> target pattern
```

Choosing whichever codec happens to appear first would make meaning depend on
implementation order. `translate_document` therefore returns an ambiguity
error. The caller must select `score` or `pattern` explicitly. This is a user
choice about musical structure, not a parser heuristic.

## Text and binary carriers remain distinct

Most registered languages use `ScoreSource::Text`. Standard MIDI File uses
`ScoreSource::Binary`. MusicXML-to-SMF translation produces actual SMF bytes,
including the `MThd` header. It does not encode those bytes as text.

This distinction propagates to applications. The CLI reads and writes binary
SMF paths. A text-only editor pane does not advertise SMF as a selectable view.
Preserving the carrier prevents accidental UTF-8 decoding and makes target
limitations visible at the application boundary.

## Panproto contributes structure, not musical meaning

For grammar-backed languages, Panproto supplies canonical schemas, parsers,
and exact schema-level optic descriptors. This supports grammar shape checks,
incremental syntax work, and source reconstruction evidence.

Panproto does not infer that a `SynthDef` is a score or that an SCL interval is
a note event. The capability route performs that domain-specific projection
into an existing musical owner. Dedicated MusicXML, SMF, and SCL codecs retain
their structural contracts without pretending to have a Panproto grammar
optic.

## Evidence layers cannot borrow from one another

Evidence revision 8 keeps these statements independent:

```text
grammar shape
exact source bytes
route laws for one capability
retained complement and declared losses
independent downstream parse
independent downstream execution
```

A positive grammar check does not establish a route. A positive route-law
corpus does not establish that Csound, SuperCollider, Tidal, or LilyPond ran.
A downstream parse does not establish audible execution. Each downstream
result therefore names a pinned runner, version, invocation profile, artifact,
and SHA-256 digest.

The canonical registry remains `not_run` for downstream checks until a separate
reviewed policy changes it. Scheduled runners publish supplemental evidence and
cannot silently upgrade local semantic claims.

## Why this architecture generalizes

Adding a new language does not require expanding one universal union type.
Instead, the language implements only the capabilities it can represent. A new
capability uses its own established semantic owner, complement, laws, loss
profile, and evidence records.

This produces a sparse graph of honest routes. It supports rich ergonomic
translation where a shared musical structure exists and precise rejection
where it does not.

## See also

- [Translation tutorial](../tutorials/04-language-views.md)
- [Translation reference](../reference/foreign-languages.md)
- [Formal bridge semantics](./semantics/09-bridges.md)
- [Why Panproto](./why-panproto.md)
