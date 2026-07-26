# Select a target by capability

Time budget: about twenty minutes.

The source plan is exact, but not every output target has the same tuning
capabilities. `SpectralCandidateGenerator` produces at most two alternatives:

1. exact per-entity ratio output, with continuous controls when a trajectory is
   present;
2. fixed twelve-tone MIDI notes, chosen by the named
   `NearestTwelveEdoSemitone` criterion.

The realization engine applies instrument capabilities before selection. It
does not try exact output, fail in a backend, and silently fall back.

## Request one target explicitly

```neume
{{#include ../../../../examples/book/spectral/inharmonic-breath.neu:spectral_realization}}
```

`with_retuning` is a registered typed transform. It returns another exact
`SpectralRealizationPlan`; it does not render or quantize anything.
`midi_approximation()` is a realizer with a different role. The application
installs a six-part fixed-tuning profile, then the ordinary realization engine:

- generates both finite candidates;
- the incompatible candidate is hard-rejected;
- selects the fixed-MIDI candidate requested by this scheduling context.

Both candidates retain the same exact source ratios. The MIDI candidate adds,
for each entity:

- the resulting MIDI note;
- the criterion name;
- signed `(target - exact)` error in thousandths of a cent.

The approximation is therefore an evidenced view of the source, not a
replacement for it.

## Understand the fixed-MIDI bridge precisely

For ratio \\(r\\) above reference MIDI note \\(m\\), the bridge computes:

\\[
s = 12\log_2(r), \qquad
m' = m + \operatorname{round}(s).
\\]

The signed error is the rounded semitone position minus the exact ratio
position. A positive value means the fixed target is sharp; a negative value
means it is flat.

For the opening spectrum above MIDI note 45, `1/1` maps to 45 while the other
ratios map to 47, 49, 51, 52, and 55. Several retain nonzero signed error. The
executable book test checks both the notes and the exact rational source
records.

## Do not say “MIDI cannot do microtonality”

That claim would be false. The MIDI Association's
[MIDI Tuning specification](https://midi.org/midi-tuning-updated-specification)
defines bulk tunings, real-time single-note tuning changes, and scale/octave
tuning messages. Pitch bend, MPE, and MIDI 2.0 per-note pitch mechanisms offer
other target possibilities.

This candidate is specifically `midi_12edo_approximation`: ordinary fixed note
numbers with no tuning messages or bends. It exists for devices whose declared
profile offers only that capability. A future MIDI Tuning Standard or MPE
materializer should be a distinct candidate with its own constraints and
provenance.

## Why the exact candidate is not automatically “better”

Exact output has higher fidelity to the authored ratio model, but realization
is capability-sensitive rather than morally ranked.

- A fixed piano cannot continuously retune each sounding key.
- A synthesizer with independent frequency control can.
- An acoustic ensemble may approximate ratios using notation and performer
  technique.
- A MIDI device may support tuning messages even when another does not.

The target profile states what is feasible. A separate policy can rank several
feasible exact targets by range, timbre, cost, or performance difficulty. This
tutorial registers only one exact and one fixed target, so feasibility decides.

## Approximation does not prove perception

Cent error is a precise mathematical report. It does not predict whether the
difference is audible in context. Audibility depends on register, duration,
timbre, beating, masking, listener, and playback system.

Sethares's
[local-consonance paper](https://minds.wisconsin.edu/handle/1793/9496)
is useful precisely because it specifies a particular psychoacoustic model
relating timbre and tuning. `neume-spectral` does not implement that model and
does not infer “consonant” from small integers or small cent error.

[Previous: exact trajectory](./02-retuning-trajectory.md) ·
[Next: render and listen](./04-render-and-listen.md)
