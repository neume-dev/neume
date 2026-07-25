# 2. Use the named punctuation

Time budget: about twelve minutes.

Neume already has a named punctuation seam for Aksak. Use it before inventing
a private event list, then inspect what it actually contains.

## Run the scaffold

```neume
{{#include ../../../../examples/book/ottoman-aksak/01-aksak-punctuation.neu}}
```

Parse and play:

```text
cargo run -p neume-cli -- parse examples/book/ottoman-aksak/01-aksak-punctuation.neu
cargo run -p neume-cli -- play examples/book/ottoman-aksak/01-aksak-punctuation.neu
```

Three lines carry the rhythmic structure:

- `@meter 9/8` gives the bar nine eighth-note units.
- `@bars 1` gives the lens exactly one cycle-sized span.
- `punctuate(:usul_aksak_9_8)` selects the existing named registry entry.

The empty input is deliberate. Like the son-clave tutorial, this uses
`punctuate` as a pattern-generating lens.

## Inspect instead of guessing

```text
cargo run -p neume-cli -- genres punctuations show usul_aksak_9_8
```

The current entry is a pedagogical punctuation over a
`CycleForm` grouped 2+2+2+3. It alternates the repository's `dum` and `tek`
bindings at selected phases. That is useful for hearing the group scaffold and
for exercising the generic punctuation pipeline.

It is not a full transcription of the six-stroke Aksak usul described by the
TDV encyclopedia. In particular, the project entry marks five phases, while
the classroom darb sequence used in the next chapter has starts on six of the
nine units.

This limitation is a reason to wire the abstraction honestly, not a reason to
delete it. The named entry still supplies:

- A stable public name.
- A pointed 2+2+2+3 cycle.
- Tradition-facing `dum` and `tek` stroke labels before MIDI binding.
- A common route through the generic `Punctuate` lens.
- Registry inspection for CLI and other consumers.

## Follow the abstraction

The execution path is:

1. `neume-genres` resolves `usul_aksak_9_8`.
2. The scheduler converts named strokes to typed lens arguments.
3. `neume-lens` realizes the punctuation against the active 9/8 span.
4. The channel-10 bus routes the resulting notes to generic percussion
   pitches.

No Ottoman-specific branch is needed inside the generic lens. This dependency
direction lets a source-backed registry refinement improve every consumer
together. The MIDI binding is an audible software guide, not a claim that the
default synthesizer reproduces the named hand strokes.

## Do not export the name beyond its scope

The repository also has rhythm features whose notes mention Balkan additive
shapes. Shared arithmetic does not erase distinct traditions. Do not use
`usul_aksak_9_8` as a drop-in name for a Bulgarian daichovo, and do not call
every 9/8 Balkan dance an Ottoman usul. The academic literature itself warns
that the word *aksak* can mean a specific Turkish usul or a wider asymmetric
category
([Karaosmanoğlu et al.](https://doi.org/10.1080/09298215.2014.924535)).

Next, [Rebuild the darb starts](./03-rebuild-the-darb-starts.md) uses explicit
Boolean masks for the six-stroke classroom model.
