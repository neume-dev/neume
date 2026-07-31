# Open the phrase

You will now stretch the motif into a six-bar, tabla-free opening. Neume still
uses a finite grid, so call this an *alap-like listening scaffold*, not a
simulation of alap.

## Play the opening

```text
cargo run -p neume-cli -- play examples/book/hindustani/02-alap-space.neu --audio-profile /path/to/studio.toml
```

Listen for the long arc: approach Ga from below, dwell around Ga and tivra Ma,
touch the upper Ni, then contract through Pa-Ma-Ga toward Sa. Notice that the
rests are not evenly placed. They separate thoughts rather than marking a
drum pattern.

```neume
{{#include ../../../../examples/book/hindustani/02-alap-space.neu}}
```

## Distinguish space from meterlessness

[*The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf)
describes alap as a non-metrical introduction without rhythmic accompaniment,
while the [UCI outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf)
distinguishes unbound from measured organization. A real performer shapes
breath, resonance, intonation, and internal rhythm continuously. This program
cannot suspend its scheduler grid. It approximates only a few audible
conditions: no tabla, low density, unequal phrase lengths, and gradual
register expansion.

The nested `[a b]` groups make brief connections inside a larger slot. The
`/2` notes linger. Rests before and after important tones prevent the line
from sounding like eight equally important scale steps.

## Shape the electronic voice

The melody uses `soft_lead` with a slow attack, longer release, and modest
portamento. A low-rate LFO moves its filter cutoff by only a few hundred
hertz, adding internal motion without changing the authored pitch contour.
The support remains quieter and darker. Reverb decay grows from the first
chapter because sparse notes can tolerate a longer tail.

These settings are practical electronic orchestration:

| Role | Audible job | Built-in choice |
| --- | --- | --- |
| opening line | connected but articulate foreground | `soft_lead`, slight portamento |
| tonal field | stable low-energy reference | filtered `ambient_drone` |
| shared space | join phrases without erasing attacks | dark chamber send |

None names an acoustic instrument.

## Make a phrase breathe differently

Copy the file and remove the first rest of bar four. Replay and compare the
arrival on upper Ni. Then restore the rest and shorten the final bar by
replacing its middle connection with silence. The frame and tuning do not
change, but the sense of anticipation and release does.

For a performance reference, Darbar describes Rahul Sharma's
[opening alap and transition to jor](https://player.darbar.org/full-concerts/videos/dch305-df2009-rahul-sharma-director-s-cut)
as rhythmless before pulse becomes perceptible. Listen for the difference
between internal rhythmic life and a repeating tala. Do not copy the
performance into equal scheduler slots; use it to hear what the software
model omits.

Next, [hear teental as a relationship](03-teental-theka.md).
