# Compose a gat sketch

The complete measured example develops one recurring idea across eight bars,
or two passes through the four-bar software layout used to expose teental.
It is a compact gat-like electronic sketch, not a bandish transcription or a
model of improvisation.

## Play the composition

```text
cargo run -p neume-cli -- play examples/book/hindustani/04-yaman-in-teental.neu --audio-profile /path/to/studio.toml
```

Listen in three passes:

1. follow only the Ni-Re-Ga entrance and recognize its return;
2. follow the upper-register expansion in bars 3 and 5-7;
3. follow tabla and hear the last contraction settle as the cycle renews.

```neume
{{#include ../../../../examples/book/hindustani/04-yaman-in-teental.neu}}
```

## Trace the form

Bars 1-2 state and answer the opening idea. Bars 3-4 reach upward and return.
Bars 5-6 reopen the range with denser subdivisions. Bars 7-8 contract through
the characteristic Ga/Re region and leave space after Sa. Repetition makes
the material recognizable; altered register and density create development.

Darbar's [Yaman guide](https://darbar.org/raga/yaman/) supports the emphasis
on Ga and Ni and the curved `n R G` / `P G R` relationships. It does not
authorize this score as an idiomatic gat. A gat belongs to a learned
performance practice involving composition, improvisation, articulation,
laykari, and interaction. The tutorial contributes only a deliberately
shaped fixed melody over a tala scaffold.

## Inspect the existing abstractions

The score wires, rather than copies:

- the `yaman` modal frame through active `^degree` atoms;
- the `sruti_22` tuning recipe;
- the `hindustani_teental` cycle;
- `punctuation(:theka_teental)` for the drum realization;
- `phrase(:swell, ...)` and seeded `humanize(...)` transforms for a repeatable
  dynamic and timing profile.

The foreground `soft_lead` has slight portamento, a modest filter motion, and
a clear attack. The filtered `ambient_drone` stays behind it. Tabla receives
less room send than melody, keeping sam legible. These are mix decisions for
the built-in engine, not claims about an acoustic ensemble.

## Test the cadence

In a scratch copy, replace the final `^8/2 ~` with `^10/2 ~`. Replay and
listen through the loop boundary. The altered ending is still legal Yaman
frame material but weakens the renewal at the chosen Sa. Restore it, then
remove the rest. The second experiment shows that cadence depends on time as
well as pitch.

Render a fixed excerpt when comparing edits:

```text
cargo run -p neume-cli -- play \
  examples/book/hindustani/04-yaman-in-teental.neu \
  --output /tmp/yaman-gat-sketch.wav --seconds 24
```

Next, [place oscillation inside a phrase](05-kampita-study.md).
