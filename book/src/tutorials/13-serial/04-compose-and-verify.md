# Realize a contrapuntal listening study

Time budget: about twenty minutes.

You now have structural material and exact relationships. The final step is a
realization, not a conversion that erases the structure.

The study uses an existing pattern-transform abstraction for MIDI realization:
`SeriesTransform`. It derives the pitch classes of a shaped source pattern,
applies the same checked categorical series action, and chooses nearby MIDI
pitches while preserving every event's onset, duration, velocity, and channel.
The `neume-serial` value remains the structural witness used to verify the
result.

## Compose the source phrase

The compiled support code creates P0 with:

- unequal onset gaps ranging from an eighth note to a full beat;
- short attacks and longer held notes;
- a velocity contour rather than one mechanical dynamic;
- registral leaps across nearly two octaves;
- a two-bar span with space at the end.

Those are authored realization decisions. They are not inferred from the row,
and the row package does not pretend that they are.

## Derive and arrange the study

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/snippets.rs:serial_listening_study}}
```

Read this function as a miniature score:

1. P0 states the shaped source phrase.
2. I3 enters 960 ticks later, an overlap of two quarter notes at 480 PPQ. It is
   placed an octave lower on MIDI channel 2.
3. M5 begins after the overlapping opening region and keeps the source
   articulation.
4. R begins later as a return on channel 2.

`transpose(-12)` changes register but not pitch class. `with_channel(1)`
separates the answer and return in the exported MIDI file. The three
assertions compare the realized event pitch classes with independently derived
`OrderedSeries` values. If the realization layer implements a different
operation or reorders events, the test fails.

This is the architecture in one small pipeline:

```text
ordered structural source
        ↓ checked series action
ordered structural form
        ↓ rhythm/register realization
MIDI event pattern
        ↓ independent pitch-class verification
Standard MIDI File
```

The pitch-class projection is intentionally one-way for verification. A MIDI
pattern contains timing and register, but projecting `% 12` cannot reconstruct
the original analytical intent, chosen row label, or partition provenance.
That information remains in the structural objects.

## Run every executable claim

Compile and run all four displayed snippets:

```text
cargo test -p neume-book-tests serial_workshop:: -- --nocapture
```

The normal test writes MIDI into a temporary directory and verifies that the
artifact exists. To keep a listening copy, run the explicitly ignored writer:

```text
cargo test -p neume-book-tests serial_workshop::write_serial_study_midi -- --ignored --nocapture
```

The command prints the absolute path and writes:

```text
target/book/serial-study.mid
```

Import that file into a DAW or a MIDI player with a pitched instrument. Assign
contrasting but related timbres to channels 1 and 2, for example, a dry piano
and a soft mallet patch, so the overlapping forms remain distinguishable.
Avoid a long release or dense reverb on the first listen; both can blur order.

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
source rhythm and velocity envelope remain in forward time because
`SeriesTransform` preserves non-pitch event fields. This deliberately creates
a hybrid: pitch order looks backward while articulation remembers the opening.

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
