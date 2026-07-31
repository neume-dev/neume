# Play and inspect the complete fugue

The final program extends the exposition to 24 bars:

```text
cargo run --release -p neume-cli -- play \
  examples/book/fugue/04-complete-fugue.neu \
  --audio-profile /path/to/studio.toml
```

```neume
{{#include ../../../../examples/book/fugue/04-complete-fugue.neu}}
```

## Follow the form

Listen in six four-bar spans:

1. the soprano states the subject;
2. the alto gives the answer over the first countersubject;
3. the bass enters with the subject an octave lower;
4. a sequential episode releases the exposition's pressure;
5. answer and counterpoint re-establish imitation;
6. all three voices move into the cadence.

The named phrases make that plan visible in source. If you revise the subject,
its answer and low-register entry follow automatically.

## Place effects by contrapuntal risk

The complete version does not apply every effect equally:

- pitch transforms derive structurally exact entries;
- `phrase`, `accent`, and `velocity_arc` shape voice independence without
  adding notes;
- very small `push_pull` and seeded `humanize` values soften simultaneous
  attacks;
- `grace` is confined to the episode and `approach` to the soprano cadence,
  where a new note is less likely to compromise an exposed entry.

`upper_touch` and `inner_touch` are named composite transforms. Naming a chain
once makes its musical role reviewable and prevents slightly different copies
from accumulating across voices.

## Separate event and audio effects

The final `chamber` send is a built-in reverb. The signal order is:

```text
source pattern -> MIDI transforms -> built-in synth -> chamber reverb -> output
```

MIDI export stops before the synth. An audio render includes every stage:

```text
cargo run --release -p neume-cli -- play \
  examples/book/fugue/04-complete-fugue.neu \
  --output /tmp/neume-fugue.wav
```

You can also open the same executable source in the TUI:

```text
cargo run --release -p neume-tui -- examples/book/fugue/04-complete-fugue.neu \
  --audio-profile /path/to/studio.toml
```

Use the source pane to relate each entry to its named phrase and the schedule
inspector to confirm the transformed events. The file remains the canonical
version embedded in this page and exercised by the book-example test.

## Continue experimenting

Make one change at a time:

- set `humanize` timing to zero and compare the attacks;
- bypass `upper_touch` and listen for the loss of phrase direction;
- raise the grace probability, then lower it until the episode remains clear;
- move `approach` from the cadence to the subject and decide whether the new
  chromatic pickups weaken the subject's identity.

For exact signatures, continue with the
[transform catalogue](../../reference/transforms.md). For applying a transform to your own
voice, see [Apply transforms to a voice](../../how-to/apply-transforms.md).
