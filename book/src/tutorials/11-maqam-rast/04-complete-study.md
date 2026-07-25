# 4. Finish and evaluate the study

You will now render the complete eight-bar study, inspect its technical
contract, and revise it using listening criteria.

## Open the finished program

```neume
{{#include ../../../../examples/book/maqam-rast/04-complete-study.neu}}
```

The first four bars establish the lower area, approach the ghammaz, and
return. Bars five and six spend time above. Bars seven and eight descend,
contract the ambitus, and settle.

## Prove the code path

Run the focused documentation test:

```text
cargo test -p neume-dsl --test book_examples
```

The test discovers every `.neu` file under `examples/book/`, verifies that a
tutorial includes it, parses it, schedules it, unparses it, and parses the
result again. This protects the book against grammar, registry, and scheduler
drift.

Now parse, schedule, and render:

```text
cargo run -p neume-cli -- parse \
  examples/book/maqam-rast/04-complete-study.neu
cargo run -p neume-cli -- play \
  examples/book/maqam-rast/04-complete-study.neu \
  --output /tmp/rast-study.wav
```

## Evaluate in three passes

### Pass 1: technical

Confirm that:

- the file uses `maqam_24edo`;
- the voice resolves through `quantize(:rast)`;
- the schedule spans eight bars;
- the renderer emits without a missing tuning, frame, bus, or preset.

### Pass 2: structural

Listen without editing. Mark the moments where you hear:

- the tonic established;
- the register opening;
- the upper region becoming stable;
- the final return.

If you cannot mark those events, reduce the number of distinct pitches before
adding anything.

### Pass 3: cultural and musical humility

Compare the result with at least two Rast performances from different
performers on the [Maqam Rast page](https://www.maqamworld.com/en/maqam/rast.php).
Ask what the code omits:

- performed intonation and regional inflection;
- characteristic phrase vocabulary;
- ornamentation idiomatic to an instrument and school;
- modulation choices;
- breath, pauses, and interaction;
- the long narrative arc of taqsim.

Do not label the generated study "an authentic taqsim." It is a transparent
exercise in one computational representation. The source names its limits,
and the canonical program remains small enough to inspect.

## Continue beyond the tutorial

A productive next step is not another randomizer. Transcribe a short phrase
with permission from a recording or teacher, represent its contour in a
scratch `.neu` file, and compare the scheduled pitches against the source by
ear. If Neume's frame or tuning cannot express an important distinction,
document that gap rather than forcing the music into the current registry.

You can also:

- read [Representing musical traditions](../../explanation/representing-traditions.md);
- use [How to verify book examples](../../how-to/verify-book-examples.md);
- consult the [Generative music reference](../../reference/generative-surfaces.md);
- continue with another tradition tutorial and compare which abstractions are
  shared and which must remain distinct.
