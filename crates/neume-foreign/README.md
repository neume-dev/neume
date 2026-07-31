# neume-foreign

`neume-foreign` provides grammar-driven bridges and editable views between
Neume and other music languages.

> **Status:** Neume is prerelease. Bridge protocols may change without
> compatibility layers.

## Purpose

Use this crate to parse, inspect, convert, or project Lilypond, ABC,
SuperCollider, Csound, Tidal mini-notation, Tidal Cycles, MusicXML, Standard
MIDI Files, and Scala tunings through registered structural protocols.

## Highlights

- Real tree-sitter parsing through Panproto's parser registry.
- Foreign schemas, bridge evidence, and bounded round-trip corpora.
- Separate downstream parse and execution claims with pinned runner and
  artifact provenance when a real external check exists.
- Native executable output for the shared linear-pattern subset in Lilypond,
  ABC, SuperCollider, Csound, and Tidal.
- Content-free voice identity carriers and one-line program-complement
  carriers that never own musical bodies.
- Explicit `UnencodableComplement` errors when a voice body lacks native
  target behavior or a complement cannot be carried safely.
- Stateful TidalMini projection with a typed complement and explicit
  standalone-loss warnings.
- Typed structural lenses for MusicXML, SMF, and Scala, with notation limits
  reported separately from implementation losses.
- Retained tree-sitter state for foreign editor buffers, with bounded local
  span projection updates and a complete schema-walker fallback.
- Source-span extraction for live playback highlighting.

## Use

Convert at the command line:

```sh
cargo run -p neume-cli -- convert \
  --from lilypond --to abc score.ly
cargo test -p neume-foreign
```

## Boundaries

Bridges walk parsed schemas; they do not pattern-match source text. Grammar
coverage is broader than semantic translation coverage. The stateless
translator accepts the executable common subset and rejects opaque expressions,
unsafe carrier payloads, and foreign programs without a supported musical
projection. Full views may serialize unselected program state as inert
complement carriers, but only native target structures own the selected music.
Native source emission and Panproto optic evidence do not prove that an
external tool parses or executes the result. The built-in evidence currently
records those downstream checks as not run until pinned runners produce
reproducible artifacts.

## Documentation

See [Foreign-language bridges](../../book/src/reference/foreign-languages.md)
and [Foreign bridges as lenses](../../book/src/explanation/foreign-bridges.md).
