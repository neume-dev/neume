# 2. Articulate six darb starts

Time budget: about twenty minutes.

Neume's named punctuation is the stable entry point, but the current registry
entry is a five-onset grouping scaffold. This chapter keeps that abstraction
and adds a more detailed, source-backed analytical realization with `hits`.

## Inspect the named scaffold first

```text
cargo run -p neume-cli -- genres punctuations show usul_aksak_9_8
```

The entry provides:

- a public name;
- a pointed 2+2+2+3 `CycleForm`;
- source-facing `dum` and `tek` labels;
- a route through the generic `Punctuate` transform;
- CLI inspection shared by every consumer.

Those are reasons to improve around the abstraction rather than replacing it
with a private MIDI string.

## The six-start teaching sequence

The Turkish Ministry of Education material spells one Aksak teaching pattern
with six starts:

| Darb | Duration in eighth units | One-based start |
| --- | ---: | ---: |
| DÜÜM | 2 | 1 |
| TE | 1 | 3 |
| KE | 1 | 4 |
| DÜÜM | 2 | 5 |
| TEEK | 2 | 7 |
| TEK | 1 | 9 |

The durations sum to nine. See the source page in
[*THM Teori ve Uygulaması*, p. 85](https://ogmmateryal.eba.gov.tr/kitap/guzel-sanatlar-lisesi/muzik/12/thm-teori-tsm/files/basic-html/page85.html).
The CompMusic Ottoman-Turkish makam dataset also lists Aksak strokes on beats
1, 3, 4, 5, 7, and 9
([CompMusic](https://compmusic.upf.edu/node/345)).

## Play the detailed composition

```neume
{{#include ../../../../examples/book/ottoman-aksak/02-six-darb-onsets.neu}}
```

```text
cargo run --release -p neume-cli -- play examples/book/ottoman-aksak/02-six-darb-onsets.neu --audio-profile /path/to/studio.toml
```

The three percussion buses preserve functional contrast:

```text
hits([1, 5], ...)
hits([3, 7], ...)
hits([4, 9], ...)
```

Together they realize all six starts. Voice names retain the DÜÜM pair,
TE/TEEK pair, and KE/TEK pair even though the generic kit cannot render the
actual hand strokes.

## Listen for hierarchy and response

First follow only the low events at positions 1 and 5. Then add the medium
starts at 3 and 7, then the lighter starts at 4 and 9. The cycle should sound
like differentiated weight and duration, not six identical clicks.

Next follow the upper line:

- cycle 1 asks an ascending question with spaces;
- cycle 2 answers downward;
- cycle 3 reaches higher and remains open;
- cycle 4 resolves toward the tonic.

The sustained `soft_lead` field changes from tonic to the frame's fifth degree
and back, creating longer harmonic breath beneath the nine-unit articulation.

## Why the event durations are still a reduction

`hits` gives every generated MIDI event one grid-step duration. It preserves
start phase, not the long spoken duration of DÜÜM or TEEK. The kit pitches also
do not encode right/left-hand action, timbral production, or stress.

The TDV article explicitly treats usul as embodied hand practice with
differentiated syllables
([TDV, “Usul”](https://islamansiklopedisi.org.tr/usul--musiki)). Therefore the
program is an onset-and-weight reduction suitable for testing software. It is
not a percussion lesson.

## Executable timbral shaping

The low bus has greater gain and a slightly shorter drum decay; medium and
light buses are quieter and placed modestly to opposite sides. The melodic
guide uses `micro_pluck`; the sustained field uses `soft_lead`.

These `param` mappings run in built-in playback. They help distinguish layers
that would otherwise collide on the General MIDI kit. They are not assertions
about the placement or sound of an Ottoman ensemble.

## Compare with the registry

Play chapter 1 again, then chapter 2:

```text
cargo run --release -p neume-cli -- play examples/book/ottoman-aksak/01-aksak-punctuation.neu --audio-profile /path/to/studio.toml
cargo run --release -p neume-cli -- play examples/book/ottoman-aksak/02-six-darb-onsets.neu --audio-profile /path/to/studio.toml
```

The first demonstrates the named punctuation seam. The second exposes six
source-backed starts. A future registry refinement could carry richer stroke
data to every consumer, but the explicit study remains valuable because its
positions are visible and auditable.

Next, [counterweight the long group](./03-rebuild-the-darb-starts.md).
