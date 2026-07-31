# 3. Hear the sides without flattening the ensemble

Time budget: about twenty minutes.

The third program keeps a full bass-and-pluck phrase, adds a reduced
bongó-like layer, and places two very quiet analytical landmarks underneath
it. The goal is to hear orientation within texture while keeping the analysis
audibly subordinate.

## Play the four-cycle phrase

```neume
{{#include ../../../../examples/book/son-clave/03-orientation-landmarks.neu}}
```

```text
cargo run --release -p neume-cli -- play examples/book/son-clave/03-orientation-landmarks.neu --audio-profile /path/to/studio.toml
```

Listen first without reading the `hits` list. Follow the bass and upper
syncopations through the return. Then focus on the two quiet low markers.

## What the landmarks mean

This line is deliberately explicit:

```text
hits([1, 9], pitch=:bd, velocity=48, steps=16)
```

`hits` uses one-based positions. Positions 1 and 9 mark the beginnings of the
two equal eight-phase sides. `repeat(4)` carries those boundaries through the
phrase.

The marker is not an idiomatic bass-drum part and does not make the arrangement
“correct.” It is the sonic equivalent of drawing a vertical line through an
analysis. Its low velocity and gain keep it behind the composition.

## Hear three different organizations at once

The example superimposes:

1. two equal analytical sides from `side_landmarks`;
2. five asymmetrically distributed registry strokes from `son_clave`;
3. eight-pulse instrumental flows in the bass, upper guide, and
   `martillo_reduction`.

The unequal clave distribution is meaningful against the equal side division.
The other parts make that relation feel like a phrase rather than a bit mask.

The `martillo_reduction` alternates generic kit sounds and introduces two small
subdivided variations. Roots of Rhythm's Smithsonian-linked materials provide
separate audio for basic bongó martillo and variations
([Roots of Rhythm](https://rootsofrhythm.net/audio-content/bongo/)), reinforcing
the important point that martillo is a performed instrumental pattern with
variation, not one MIDI alias repeated forever. The code's rim/tom sequence is
only an audible reduction.

## Why bounded variation is a transform

The `pocket` transform composes:

```text
humanize(3, 4) |> phrase(:breathe, 4, 0.10)
```

The first operation adds small deterministic timing and velocity differences;
the root seed inherited by stochastic transforms keeps tests and playback
repeatable. The second shapes a four-bar velocity arc.

Do not read `humanize` as “make this authentically human.” Poole's research
shows that performed groove involves structured interaction and musicians'
shared timing concepts, not generic random error
([Poole 2021](https://www.cambridge.org/core/journals/journal-of-the-royal-musical-association/article/abs/groove-in-cuban-son-and-salsa-performance/9DEE7591774981551731D67D3A48652A)).
The transform merely prevents the electronic guide from being perfectly flat.

## Inspect the MIDI

Export each analytical voice separately:

```text
cargo run -p neume-cli -- export -i examples/book/son-clave/03-orientation-landmarks.neu -o /tmp/son-clave.mid -f midi --track-name son_clave
cargo run -p neume-cli -- export -i examples/book/son-clave/03-orientation-landmarks.neu -o /tmp/side-landmarks.mid -f midi --track-name side_landmarks
```

In a MIDI editor:

- confirm two landmark events per sixteen-phase cycle;
- confirm five clave events per cycle;
- verify that the side boundary stays fixed across four repetitions;
- compare the event grid with the more varied upper and bongó-guide voices.

## Remove the training wheels

In a scratch copy, mute the landmarks by changing:

```text
param side_guide.gain = 0.0
```

Play again. Can you still hear the return through bass and plucked phrasing?
Then restore the landmarks, reduce `param clave.gain`, and repeat. The exercise
is successful when orientation survives without every structural layer being
loud.

The Berklee definition of montuno emphasizes syncopated ostinato and also uses
the word for a later formal section with room for instrumental improvisation or
vocal refrain
([Berklee Online](https://online.berklee.edu/takenote/cuban-music-fusion-pianists-to-put-in-heavy-rotation/)).
The final chapter uses that second meaning cautiously while retaining these
cycle relationships.

Next, [compose the canto-to-montuno miniature](./04-inspect-the-onset-cell.md).
