# 1. Hear cycle, grouping, and phrase

Time budget: about twenty minutes.

Before reading the notes, clap the following organization:

```text
ONE two | ONE two | ONE two | ONE two three
```

That is a 2+2+2+3 partition of nine eighth-note units. It describes duration
and grouping, but not the full darb sequence or the behavior of a melody.

## Play the first composition

```neume
{{#include ../../../../examples/book/ottoman-aksak/01-aksak-punctuation.neu}}
```

```text
cargo run --release -p neume-cli -- play examples/book/ottoman-aksak/01-aksak-punctuation.neu --audio-profile /path/to/studio.toml
```

Listen in three passes:

1. Follow the low/high kit contrast in `aksak_scaffold`.
2. Follow the plucked phrase through four cycles. Notice its rests, interior
   peak, answer, and return rather than counting a scale.
3. Hear the quiet sustained tonic field under both.

The melody sometimes crosses a group boundary instead of accenting every one.
Usul supplies a hierarchical frame; it need not force every melodic onset to
duplicate the drum.

## Three representations, three questions

### Written duration

The active cycle occupies nine eighth-note units. This is the same duration a
plain `@meter 9/8` would provide.

### Additive organization

The rhythm recipe selected by:

```text
@cycle :aksak_9_8
```

adds the registered 2+2+2+3 grouping. It answers where structural units begin
inside the nine.

### Named punctuation

The line:

```text
punctuation(:usul_aksak_9_8, strength=0.72)
```

realizes Neume's existing teaching scaffold through the punctuation registry.
That entry alternates project `dum` and `tek` bindings at five phases. It is
useful but intentionally less detailed than the six-darb classroom spelling
used in chapter 2.

The TDV description of usul makes clear why these layers cannot collapse into
one another: darb names carry hand, strength, and stroke information beyond
meter
([TDV](https://islamansiklopedisi.org.tr/usul--musiki)).

## Hear the Rast-labelled contour

The main voice uses modal degrees under a registered frame:

```text
@scale :rast
@tuning :maqam_24edo
```

Its four cycles do more than ascend and descend:

- cycle 1 introduces a compact motive and falls back;
- cycle 2 begins with space and reaches the frame's fifth degree;
- cycle 3 compresses the motive;
- cycle 4 answers downward and settles.

`phrase_arch` applies a four-cycle velocity breath. The pitch content remains
visible in the pattern while dynamics remain an explicit reusable transform.

The example makes only a bounded claim: it schedules degrees from Neume's Rast
frame against Aksak. It does not claim a complete historical seyir or a named
compositional form.

## Hear the playback parameters

`ambient_drone` is attenuated heavily and filtered to keep it behind the main
line. `micro_pluck` is louder, slightly right, and receives a small built-in
reverb send. The percussion guide sits between them.

These settings matter because an unbalanced default synth can make every event
equally foregrounded, disguising hierarchy. They are electronic orchestration,
not instrument emulation.

## A diagnostic experiment

In a scratch copy, replace:

```text
@cycle :aksak_9_8
```

with:

```text
@meter 9/8
```

The bar duration remains nine eighths, but the active cycle loses its named
2+2+2+3 grouping. Restore `@cycle` before continuing. The experiment shows why
the richer abstraction is worth preserving.

The Ministry of Culture overview calls 2+2+2+3 the organization properly named
Aksak in this specific context
([Turkish Ministry of Culture](https://www.ktb.gov.tr/EN-120261/ottoman-music.html)).
It should not be generalized to every nine-unit regional rhythm.

Next, [articulate six darb starts](./02-use-the-punctuation.md).
