# Build one continuous glide and realize it three ways

This tutorial follows one complete pitch gesture from musical intent to the
built-in synth, ordinary MIDI, and MPE. You will keep the curve independent of
all three targets, then make each target decision explicit.

The listening example is deliberately generic. It is not presented as an
example of a particular genre, instrument, or tradition.

## Play the source program

Start with the complete two-bar glide:

```neume
{{#include ../../../../examples/book/pitch-gesture/continuous-glide.neu}}
```

Play it through the built-in synth:

```sh
cargo run --release -p neume-cli -- play \
  examples/book/pitch-gesture/continuous-glide.neu \
  --audio-profile /path/to/studio.toml
```

The source says that the host note receives a `meend` curve with a depth of
one tuning degree. It does not contain a 14-bit MIDI bend value or an MPE
member channel. Scheduling preserves that intent and records the built-in
synth realization evidence beside the emitted bend events.

## Construct the same intent in Rust

The underlying carrier uses normalized time and semitone displacement:

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/pitch_gesture_tutorial.rs:pitch_gesture_carrier}}
```

`PitchGestureCurve::smooth(0.0, 1.0)` starts at the host pitch, rises by one
semitone, and has zero slope at both endpoints. The gesture also records its
host onset, duration, source channel, and source pitch. Those host fields let
an MPE allocator find the note that should receive independent expression.

The approximation is separate. Here it samples the continuous curve 32 times
and rejects any target whose declared range is too narrow. Nothing clips
silently.

## Realize the three targets

The executable book test realizes the same value for all three targets:

```rust
{{#include ../../../../crates/neume-book-tests/tests/pitch_gesture_tutorial.rs:pitch_gesture_targets}}
```

Notice the target-specific decisions:

1. The built-in synth declares a two-semitone range and configures the same
   range on its channel.
2. Ordinary MIDI declares `IsolatedChannel`. Choosing `ChannelWide` would also
   be valid, but it would explicitly accept bending every sounding note on
   that channel. The writer emits Pitch Bend Sensitivity RPN messages before
   the gesture.
3. MPE declares consecutive lower-zone member channels. Allocation moves the
   host note and its gesture to one free member channel.

Every realization returns `PitchGestureEvidence`. Its stable identifiers link
the emitted bend stream to the source gesture and the target decision. It also
records the target kind, assigned channel, bend range, approximation, peak
request, clipping status, maximum observed error, and event count.

## Verify the complete path

Run the focused executable documentation:

```sh
cargo test -p neume-book-tests --test pitch_gesture_tutorial
```

This is a focused carrier-and-target contract rather than a new bundled
structural-package row. It verifies the public DSL gesture surface and the
three output adapters without relabeling target choice as a musical theory.

The tests also reject zero or oversized bend ranges, a nonconsecutive MPE
zone, and a three-semitone request sent to a two-semitone target under
`PitchRangeOverflow::Reject`.

You now have one continuous musical intention that remains inspectable before
realization and honest about every target-specific compromise afterward.
