# Hear four kinds of MIDI effect

Play the gallery and count five four-bar hearings:

```text
cargo run --release -p neume-cli -- play examples/book/fugue/03-midi-effects-gallery.neu --audio-profile /path/to/studio.toml
```

The first is dry. Each later hearing isolates a different family.

```neume
{{#include ../../../../examples/book/fugue/03-midi-effects-gallery.neu}}
```

## 1. Pitch and register

`transpose(7)` moves the subject to the dominant region;
`octave(-1)` then places it in a lower register. Both preserve event count,
rhythm, velocity, and pattern span. Use these when the musical identity should
remain exact under imitation.

## 2. Velocity and phrase

The third hearing chains three velocity transformations:

- `phrase(:breathe, 4, 0.16)` raises the middle of each four-bar phrase and
  relaxes its edges;
- `accent([8, -3, 2, -2], 480, 0.65)` adds a repeating four-beat velocity
  profile on a 480-tick quarter-note grid;
- `velocity_arc(0, 4, 2, 0.76)` shapes the larger four-bar rise and fall.

Order matters. Each transform receives the velocities produced by the previous
transform. Start with small strengths: a fugue needs independent lines, and an
overstated envelope can turn counterpoint into melody plus accompaniment.

## 3. Timing

`push_pull` assigns explicit tick offsets to the four quarter-note positions.
Negative is early; positive is late. `humanize(2, 2, 41)` then adds at most a
tiny onset and velocity variation with a fixed seed.

The offsets here are intentionally much smaller than a swung groove. They
loosen the keyboard-like attack without changing the meter or obscuring the
entries. A seed makes the result reproducible in the book test, MIDI export,
and audio render.

## 4. Note insertion

The final hearing changes event count:

- `grace(0.14, 2, 30, 24, :above, 43)` sometimes inserts a quieter upper
  neighbour 30 ticks before a note;
- `approach(0, 30, 56, 30, 1, -1)` inserts a lower chromatic pickup before
  eligible bar downbeats.

These are the most invasive effects in the gallery. They create new notes, so
they can introduce dissonance or collisions that pitch- and velocity-only
transforms cannot. Apply them to a selected episode or cadence and listen in
context.

## Inspect before synthesis

Export the gallery to separate the event transformation from the built-in
electric-piano timbre:

```text
cargo run -p neume-cli -- export \
  -i examples/book/fugue/03-midi-effects-gallery.neu \
  -o /tmp/neume-fugue-midi-effects.mid \
  -f midi \
  --track-name effect_gallery
```

The exported file contains the shifted onsets, changed velocities, and
inserted notes. Reverb would not appear there because reverb is an audio
effect.

Now use restrained versions of all four families in the complete piece.
