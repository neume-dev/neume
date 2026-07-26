# Turn harmony into bass, comping, melody, and groove

Time budget: about thirty minutes.

The harmonic and keyboard plans do not prescribe a rhythm section. This
chapter adds a walking line through the tonal package boundary, then combines
it with a comping cell, an original melody, and a deliberately bounded swing
target.

## Ask the tonal package for a walking plan

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/tonal_jazz_tutorial.rs:walking_figuration}}
```

The request crosses the theory-neutral package registry as `PackageValue`.
The tonal package owns the interpretation:

- the input list must decode as individual `TonalChord` values;
- the bass range is MIDI 36-57;
- the named registry cell is `walking_4`;
- velocity tiers become concrete values;
- the returned `TonalFigurationPlan` retains its underlying harmony plan.

The cell contains root, third, fifth, and a chromatic lower approach to the
next root. `realize_cell` chooses register-continuous concrete pitches inside
each bar. Because the last selector queries the *next* harmonic position, the
line joins the progression rather than restarting four unrelated notes on
every bar.

This is still a severe model limit. A bassist shapes lines through chord
quality, voice leading, repetition, register, articulation, interaction,
melodic development, and the moment's ensemble feel. One four-step schema
cannot stand in for that musicianship.

## Reuse the existing comping cell

The genre registry already contains `charleston_comp`. Its abstract positions
are 0, 6, and 12 on a sixteen-division bar, with third, fifth, and seventh
selectors. The tutorial reuses its three unique attack positions while
applying them to the globally selected four-note voicing.

At 108 BPM the target maps the offbeat attack at grid position 6 to the final
third of beat two. This is an exact 2:1 long-short subdivision. It is useful
for an audible tutorial, but it is not “the” swing ratio.

Friberg and Sundström's primary study,
[“Swing Ratios and Ensemble Timing in Jazz Performance”](https://doi.org/10.1525/mp.2002.19.3.333),
found substantial tempo-dependent variation in drummers' ratios. Later
research likewise treats performer and ensemble timing as more complex than a
single quantization percentage. The code therefore calls this a fixed target
grid, never an authentic swing model.

## Assemble a complete texture

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/tonal_jazz_tutorial.rs:afterglow_ensemble}}
```

The four layers now have different responsibilities:

| Layer | Structural source | Target behavior |
|---|---|---|
| Comping | global keyboard path | three short, lightly rolled attacks per bar |
| Bass | package `TonalFigurationPlan` | four chord-relative quarter-note steps |
| Melody | original authored head | triplet-grid phrases and register arc |
| Drums | original target arrangement | ride pattern, hi-hat on two/four, feathered kick, sparse side-stick |

The melody is through-composed across A1, A2, and B. It develops one
descending response, rises during the varied A section, reaches its highest
register over the bridge, and closes on C. This is why the artifact should
sound like a short composition rather than scales laid over a loop.

The Smithsonian's
[“What is Jazz?”](https://americanhistory.si.edu/explore/projects/smithsonian-jazz/education/what-is-jazz)
foregrounds improvisation, swing, rhythmic momentum, and call-and-response.
This artifact writes every event in advance and cannot react. Its phrase
responses and rhythm-section roles are compositional references, not evidence
of live jazz interaction.

## Try an extension without collapsing layers

- Change chord spelling or one progression edge, then rerun global voicing.
- Request `Shell` or `Spread` texture and compare selected paths.
- Add a position-specific top-line policy for a solo-piano arrangement.
- Author another `FigurationCell`; do not hard-code its bass notes in
  `TonalChord`.
- Replace fixed swing with a measured, provenance-bearing timing model.
- Add a materializer for sustain-pedal or per-note articulation.

Each change belongs to a different abstraction. Keep those boundaries visible.

[Previous: select a global keyboard path](./02-global-voicing.md) ·
[Next: render and listen](./04-render-and-listen.md)

