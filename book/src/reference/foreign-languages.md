# Foreign-language bridges

Six foreign DSLs are bridged: Lilypond, ABC notation, SuperCollider, Csound,
Tidal Cycles (full Haskell-host form), and TidalMini (mini-notation only).
Each grammar runtime is bound to an exact Panproto optic descriptor, while its
grammar-law, source-syntax, and semantic-view evidence is reported
independently. Every grammar passes its named corpus. ABC and full Tidal use
schema-driven canonical repairs for beam boundaries and Haskell applications.
TidalMini uses a typed state complement for metadata and additional voices.
Three dedicated file codecs expose typed structural lenses outside the grammar
runtime: MusicXML and SMF select an `ImportedScore`, while Scala selects a
`ScalaScaleView`. Their evidence names both the selected view and the retained
complement.
The implementations live in
[`crates/neume-foreign/src/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign).

The bridges respect three hard invariants (R1, R2, R3) stated in the source's module documentation at [`crates/neume-foreign/src/views/mod.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/mod.rs):

1. **Never pattern-match on foreign source text.** Foreign source is parsed through `Registry::parse` into a `panproto_schema::Schema`; classification, navigation, and extraction all walk that schema.
2. **Build semantic foreign source through schemas.** Foreign view emission
   builds a `SchemaBuilder` and runs it through `pretty_with_protocol`.
   Canonical grammar adapters may repair a known emitter defect only from
   schema structure, then must reparse and pass exact kind and edge multiset
   checks.
3. **Treat `literal-value` construction as encoding.** Helpers that build a
   literal-value string, such as Haskell quoting `"foo"`, encode into the
   schema rather than parse foreign source.

These rules constrain every translation implementation. Separately, the
evidence registry reports the exact corpus, equivalence, and positive or
negative result for each capability; it does not infer a blanket lossless
claim from these engineering rules.

## Surface

The TUI exposes language-view switching via Alt-Shift-V (or Ctrl-Shift-L on Kitty-protocol terminals). See [Tutorial: switching language views](../tutorials/04-language-views.md).

Programmatically, each view module exposes:

```rust,ignore
pub fn parse(src: &str) -> Result<ProgramView, LanguageError>;
pub fn emit(pv: &ProgramView) -> Result<String, LanguageError>;
```

Where `ProgramView` is the canonical hub form:

```rust,ignore
pub struct ProgramView {
    pub bpm: Option<u32>,
    pub voices: Vec<VoiceView>,
    pub complement: Vec<String>,
}
```

Translation between two languages is `parse_view(from_lang, src) -> emit_view(to_lang, pv)`. The `complement` field carries lines the destination language cannot represent, preserved verbatim across switches.

## Per-language summary

### Lilypond

Module: [`lilypond_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/lilypond_view.rs).

Renders each voice as a `\new Voice = "name__bus" { music }` block. The music tokens are real Lilypond pitch + duration tokens transcribed from neume mini-notation. The bus is encoded into the voice label with the `__` separator and split out on parse.

Lossless on:
- Per-voice pitch + duration (note + rest tokens)
- Articulations (staccato, tenuto, accent)
- Voice name + bus

Lossy / complement:
- Transform chains on a voice ride through as a `\neumeExpression "<body>"` sentinel inside the music block.
- The `@bpm` directive emits as `\tempo 4 = N`.

### ABC notation

Module: [`abc_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/abc_view.rs).

ABC has no native concept of buses or modulation, so the bus assignment is carried as an `% bus="..."` comment line and the transform chain rides as an `% pattern="..."` complement marker. The note-emission shape is the ABC `K:`-header + per-voice body convention.

Lossless on pitched material, lossy on neume-specific structure (carried through complement).

### SuperCollider

Module: [`supercollider_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/supercollider_view.rs).

Renders each voice as a `Pdef(\name, Pbind(\bus, \..., \dur, ..., \midinote, Pseq([..., \rest, ...], inf)))`. The Tempo clock is set from `@bpm`. The `Pbind` `\bus` arg holds the bus name as a Symbol; the SuperCollider runtime would ignore the `\bus` key, but the reverse lens reads it back.

Lossless on pitched material and rhythmic structure. Transform chains ride through as SuperCollider comments.

### Csound

Module: [`csound_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/csound_view.rs).

Renders each voice as a Csound instrument + score block. The instrument is a basic oscillator; the score block lists per-event hit times. Pitches translate to oscillator frequencies via the `mtof` MIDI-to-frequency converter. Bus assignment is a comment line.

### Tidal Cycles

Module: [`tidal_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/tidal_view.rs), backed by [`bridges/tidal_full.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/bridges/tidal_full.rs).

The bridge with the closest semantic match to neume. Each voice becomes a `p "name" $ s "MINI"  # bus "BUS"` (or `n "MINI"` for pitched material) statement in the Haskell host language. The `#`-chained control merges carry per-voice metadata; the `p` user-name binding holds the voice name; the `bus "..."` control merge carries the bus assignment.

Lossless on:
- Per-voice mini-notation patterns
- Bus assignments (via the `bus` control)
- BPM (via `setcps`)
- Pattern transformations (`fast`, `slow`, `rev`, `every`, `jux`, `ply`, ...) that have direct neume-pattern-transform equivalents.

The full Tidal control vocabulary lives in [`bridges/tidal_controls.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/bridges/tidal_controls.rs).

### Tidal mini-notation (`TidalMini`)

Module: [`tidal_mini_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/tidal_mini_view.rs).

Bare mini-notation shows one voice and has no comment carrier. The stateful
`TidalMiniProjection` pairs that source with a typed complement containing bpm,
the visible voice's name and bus, additional voices, exact package declarations,
and every other program-level complement entry. Its `put` operation uses the
checked `RecipeBridge` state lens, so edits to the visible pattern preserve the
complement and satisfy GetPut, PutGet, and PutPut on the captured finite domain.

Standalone emission is intentionally stricter. It succeeds for the default
anonymous drums voice with no external state. Otherwise it returns an explicit
`UnencodableComplement` warning error listing the state that bare TidalMini
cannot carry. Use `tidal_mini_view::project` for a lossless stateful view.

## Dedicated structural file lenses

`Registry::structural_bridge` exposes the MusicXML, SMF, and Scala codecs as
typed parse and emit lenses. `check_source` parses a document, selects the
typed view, emits it, reparses the result, and verifies exact equality at the
selected view. MusicXML and SMF retain the original bytes as a complement.
Scala emits a canonical scale document and checks the ordered interval view.

| Format | Typed view | Notation limits | Current implementation losses |
| --- | --- | --- | --- |
| MusicXML | `ImportedScore` plus the richer structural projection | Neume context, realization policy, and derivation need a complement | None in the registered typed view corpus |
| SMF | `ImportedScore` | Pitch spelling, notated harmony, and engraving are absent from MIDI | Controllers, program changes, tempo events, markers, and lyrics are not yet selected into the typed view |
| Scala SCL | `ScalaScaleView` | Keyboard maps and reference pitch data are outside SCL | Comments and source layout are canonicalized |

This distinction matters. A notation limit cannot be fixed by a better parser.
An implementation loss is an explicit engineering backlog item. Exact retained
source bytes also do not imply that the selected semantic view covers every
event in the file.

## Round-trip discipline

For every pair `(A, B)` of lossless languages, `parse_A(emit_A(parse_B(emit_B(pv)))) ≡ pv` modulo the complement. The view-laws test set at [`crates/neume-foreign/src/views/laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/laws.rs) runs every pair as a proptest fixture.

Cross-language editing (edit in foreign view, switch back to native) works because the foreign view re-parses your edit through the foreign grammar into a foreign AST; the inverse lens then projects the AST back into the neume schema; that schema is the canonical store.

## Incremental editor state

The TUI retains an `IncrementalForeignDocument` while a grammar-backed foreign
view is active. Each keystroke updates the existing tree-sitter tree with an
`InputEdit` and reparses against that tree. When an edit remains inside one
event token and the grammar topology stays stable, Neume adjusts only that
voice and event projection, shifts later byte ranges, and reuses every
unaffected schema-derived span. Structural edits use the existing complete
schema walkers.

This is an editor optimization, not a new semantic equivalence. Explicit
compilation and view translation still parse through `Registry`, and the
registered optic evidence retains exactly the same corpus and law scope.
Deterministic reuse counters are available through `IncrementalEditStats`.
The ignored benchmark can be run explicitly:

```sh
cargo test -p neume-foreign \
  --test incremental_foreign_benchmark -- --ignored --nocapture
```

## Playback highlighting in foreign views

When playback is active and the displayed view is non-native, the TUI's playback-highlight overlay paints the foreign tokens that correspond to each firing event. Each foreign view provides a `voice_spans` and `voice_event_spans` extractor (per-view byte-range computations) and the overlay reads them from [`crates/neume-foreign/src/views/voice_spans.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/voice_spans.rs).

This is the "strudel-style" per-token highlight described in @roos2023strudel, reproduced in the TUI source pane for every language view.

## See also

- [Tutorial: switching language views](../tutorials/04-language-views.md)
- [Explanation: foreign bridges as lenses](../explanation/foreign-bridges.md)
- [Explanation: playback highlighting](../explanation/playback-highlighting.md)
- Implementation: [`crates/neume-foreign/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign).
