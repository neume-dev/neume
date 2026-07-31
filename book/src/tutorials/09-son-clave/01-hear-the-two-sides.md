# 1. Hear orientation inside a groove

Time budget: about twenty minutes.

A son clave cycle has a three-stroke side and a two-stroke side. The labels
3-2 and 2-3 identify which side begins the oriented phrase. They do not name
two unrelated rhythms. Berklee's PULSE lesson describes clave as a repeating
foundation for percussionists and the rest of the ensemble
([Berklee PULSE](https://pulse.berklee.edu/?id=4&lesson=14)); this chapter makes
that ensemble responsibility audible.

## Play the 3-2 miniature

The complete first program is:

```neume
{{#include ../../../../examples/book/son-clave/01-son-clave-3-2.neu}}
```

Run it:

```text
cargo run --release -p neume-cli -- play examples/book/son-clave/01-son-clave-3-2.neu --audio-profile /path/to/studio.toml
```

Listen in four passes:

1. Follow the named clave strokes through four cycles.
2. Follow the low bass. Its arrivals lean forward into the next harmonic area
   instead of merely doubling every downbeat.
3. Follow the `micro_pluck` guide. Its offbeat arpeggio-like attacks leave
   holes around the clave rather than tracing all five strokes.
4. Hear the continuous shaker layer as glue between these more articulated
   parts.

The parts do not need to strike every clave onset together. Clave regulates
their phrasing; it is not a rule that every voice must duplicate the sticks.
Mehmet Vurkaç treats direction as a temporal-harmonic relationship extending
beyond the literal timeline
([Vurkaç 2012](https://journals.library.columbia.edu/index.php/currentmusicology/article/view/5234)).

## Read the cycle and punctuation separately

Two source forms carry related but distinct responsibilities:

```text
@cycle :son_clave_3_2
voice son_clave on clave = punctuation(:son_clave_3_2) |> repeat(4)
```

The directive establishes the active sixteen-phase rhythmic recipe. Its phases
are sixteenth-note pulses, so the complete cycle occupies one 4/4 bar. The
constructor realizes the named stroke assignments through Neume's punctuation
registry and generic transform path. `repeat(4)` makes the registry cycle span the
four-bar phrase rather than sounding once and disappearing.

The maraca guide begins with eight events and uses:

```text
laya(numerator=2, denominator=1)
```

to produce two traversals at twice the event density inside the same cycle.
This demonstrates Neume's fixed-cycle density abstraction. It is not a Cuban
name for maraca technique. The `four_bar_breath` transform then gives the four-bar
layer a small velocity contour instead of a mechanical flat line.

## Hear the electronic roles

The presets were selected for separation, not acoustic imitation:

- `deep_bass` supplies a compact low register for the anticipated bass path.
- `micro_pluck` gives the syncopated upper part a short transient.
- the typed percussion targets route aliases and registered strokes through
  the kit path.

The `param` declarations are executable playback decisions. Bass cutoff and
gain keep the low voice rounded; the plucked guide is quieter, slightly left,
and receives a small built-in reverb send; maracas sit quietly to the right.
These choices make contrapuntal responsibilities easier to hear. They do not
turn a subtractive synth into an upright bass or a pluck patch into a tres.

## Compare the 2-3 phrase

Now run the companion program:

```neume
{{#include ../../../../examples/book/son-clave/02-son-clave-2-3.neu}}
```

```text
cargo run --release -p neume-cli -- play examples/book/son-clave/02-son-clave-2-3.neu --audio-profile /path/to/studio.toml
```

Do not compare only the first clave hit. The bass path, guajeo guide, and
melodic answer have also been rephrased. Listen for where the four-cycle unit
seems to depart and return.

The 2-3 file adds `soft_lead` as an electronic melodic guide. Its phrase waits,
answers, rises, and cadences rather than walking stepwise through a scale. The
lead's rightward pan answers the plucked guide on the left. Again, this is mix
clarity, not a claim about where musicians should stand or how a traditional
record should be mixed.

## Check your hearing

Alternate the files without looking at the names and ask:

- Which side begins with greater rhythmic density?
- Where does the bass imply the next arrival?
- Which upper attacks feel like preparation, and which like response?
- Does the return remain clear when the literal claves sound is quieter in
  your attention?

An isolated mask can prove a rotation. Only the surrounding phrase makes that
rotation musically directional. Díaz documents why actual repertoire and
practitioner theories resist a single simplistic alignment test
([Díaz 2024](https://doi.org/10.5406/21567417.68.2.05)).

Next, [follow the punctuation registry](./02-use-the-registry.md).
