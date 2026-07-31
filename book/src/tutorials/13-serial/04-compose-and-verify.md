# Realize a contrapuntal listening study

Time budget: about twenty minutes.

You now have structural material and exact relationships. The final step is a
realization, not a conversion that erases the structure.

The study uses the serial package's explicit realization plan. Registered
`register_path` and `event_rhythm` targets supply information that an ordered
pitch-class carrier does not contain. `realization_plan` verifies the derived
row against its authored source and named form before `ordered_midi` creates
events. The structural values remain witnesses for inspection.

## Compose the source phrase

The package-authored target data creates P0 with:

- unequal onset gaps ranging from an eighth note to a full beat;
- short attacks and longer held notes;
- a velocity contour rather than one mechanical dynamic;
- registral leaps across nearly two octaves;
- a two-bar span with space at the end.

Those are authored realization decisions. They are not inferred from the row.

```neume
{{#include ../../../../examples/book/serial/ordered-crossing-lines.neu:serial_targets}}
```

## Derive and arrange the study

```neume
{{#include ../../../../examples/book/serial/ordered-crossing-lines.neu:serial_realization}}
```

Read this function as a miniature score:

1. P0 states the shaped source phrase.
2. I3 enters 960 ticks later, an overlap of two quarter notes at 480 PPQ. It is
   placed an octave lower on MIDI channel 2.
3. M5 begins after the overlapping opening region and keeps the source
   articulation.
4. R begins later as a return on channel 2.

The answer receives a lower register path and a second synth bus. Its onset
target begins 960 ticks after P0, while M5 and R0 begin at later authored
offsets. The test compares every realized event pitch class with independently
derived ordered carriers. If realization changes an operation or reorders
positions, the test fails.

This is the architecture in one small pipeline:

```text
ordered structural source
        ↓ checked series action
ordered structural form plus partition
        ↓ explicit register path and event rhythm
retained realization result
        ↓ generic scheduling and MIDI output
Standard MIDI File
```

The pitch-class projection is intentionally one-way for verification. A MIDI
pattern contains timing and register, but projecting `% 12` cannot reconstruct
the original analytical intent, chosen row label, or partition provenance.
That information remains in the structural objects.

## Run every executable claim

Compile and run all four displayed snippets:

```text
cargo test -p neume-book-tests --test serial_dsl_tutorial -- --nocapture
```

The normal test writes MIDI into a temporary directory and verifies that the
artifact exists. To keep a listening copy, run the explicitly ignored writer:

```text
cargo test -p neume-book-tests --test serial_dsl_tutorial \
  write_serial_tutorial_midi -- --ignored --nocapture
```

The command prints the absolute path and writes:

```text
target/book/ordered-crossing-lines.mid
```

You can also play the source directly:

```text
cargo run -p neume-cli -- play examples/book/serial/ordered-crossing-lines.neu --audio-profile /path/to/studio.toml
```

The source assigns `fm_epiano` to the primary forms and `fm_marimba` to the
answering forms. Their clear attacks keep the overlap legible without turning
the piece into four isolated scale exercises. Avoid a long release or dense
reverb on the first listen because both can blur order.

## Listen in three passes

### Pass 1: phrase

Ignore row labels. Listen for the asymmetrical attack pattern and the
high-register leaps. Does the answer entering after two beats sound
intentional? If the parts mask each other, change register or timbre before
changing the structural relation.

### Pass 2: interval character

Compare P0 and M5. Element-wise multiplication by five preserves an exact
invertible relationship while redistributing ordered intervals. Listen for
changed local interval character, not for a transposed copy.

### Pass 3: return

Listen for R as a formal return. The pitch-class order reverses, but the
source rhythm and velocity envelope remain in forward time because the
explicit return target keeps the opening articulation. This deliberately
creates a hybrid: pitch order looks backward while articulation remembers the
opening.

To hear a strict event-level retrograde, you would need a different transform
that reverses onset and duration structure as well. Calling both operations
“retrograde” without naming the affected sort would be ambiguous.

## Make it your composition

Change one domain at a time and keep the verification assertions:

- **Rhythm:** alter the source onset and duration arrays. Every derived form
  inherits the new articulation.
- **Register:** change the source reference pitches or move the answering
  channel by another octave. Pitch-class assertions should still pass.
- **Form:** move the answer's 960-tick entry, or overlay a combinatorial partner
  instead of I3.
- **Transformation:** replace M5 with I7 or T9 and update the structural
  witness in the corresponding assertion.
- **Timbre:** assign new patches in the receiving player without rewriting
  structural code.

If a structural assertion fails after a rhythm-only or timbre-only change,
you have found a layer leak.

## What is verified and what is not

The tests verify:

- the source is a complete twelve-tone row;
- set and series carriers retain their distinct semantics;
- group inverse round-trip for a composite operation;
- exact Z-relation and combinatorial evidence;
- agreement between structural transforms and realized MIDI pitch classes;
- retained row-form, partition, target, position, and concrete event evidence;
- successful Standard MIDI File output.

They do not verify:

- that the study resembles one composer's style;
- that a listener hears a row, partition, or formal return;
- that channel 1 and channel 2 receive appropriate instruments;
- that the register or texture is aesthetically successful;
- that twelve-pitch-class serial organization exhausts post-tonal practice.

That boundary is not a disclaimer pasted onto a universal model. It is the
reason the workspace keeps analysis, material, realization, and output as
separate abstractions.

[Previous: partitions and relations](./03-partitions-and-relations.md) ·
[Tutorial overview](./index.md)
