# Shape a process as an exact trajectory

Time budget: about twenty minutes.

Spectral thinking becomes composition when a sound model changes through time.
Grisey's
[“Did You Say Spectral?”](https://doi.org/10.1080/07494460000640311)
emphasizes transition and dilated time. IRCAM's analysis of *Prologue*
describes a large-scale motion from harmonic material toward inharmonicity and
noise, then a calmer return.

Our original study uses a related but much smaller arc:

```text
harmonic → perturbed/inharmonic → compressed lattice
         → stretched field → harmonic return
```

It does not copy the pitches, form, or orchestration of *Prologue*.

## Author exact control points

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/spectral_tutorial.rs:spectral_trajectory}}
```

At 480 PPQ and 60 BPM, each 3,840-tick region lasts eight seconds:

| Tick | Time | Exact region |
|---:|---:|---|
| 0 | 0 s | harmonic `1, 2, 3, 5, 7, 9` |
| 3,840 | 8 s | rational perturbations around the harmonic values |
| 7,680 | 16 s | compressed seven-limit lattice |
| 11,520 | 24 s | stretched quarter-offset field |
| 15,360 | 32 s | harmonic return |

The six array positions are six persistent entities. `RetuningTrajectory`
requires:

- at least one point;
- strictly increasing ticks;
- the same cardinality at every point;
- an opening point identical to the plan's source sonority.

Those conditions make correspondence explicit. They do not prescribe how a
target interpolates between points.

## Read the perturbations as process, not bad tuning

The first transformed field moves exact harmonic ratios to nearby rational
values:

```text
2/1  → 63/32
3/1  → 23/8
5/1  → 79/16
7/1  → 113/16
9/1  → 145/16
```

Calling those pitches “out of tune” would assume the harmonic spectrum remains
the standard throughout the passage. Here the deviation is the authored
material. The return at 32 seconds gives the opening spectrum a formal role
without declaring it universally preferable.

## Keep interpolation target-specific

The exact trajectory stores endpoints as reduced integer ratios. The tutorial's
offline audio target interpolates logarithmically:

\\[
r(t)=r_0\left(\frac{r_1}{r_0}\right)^t,\quad 0\le t\le1.
\\]

That makes equal progress correspond to equal cents, so glissandi sound
uniform in pitch space. Another target could use linear-hertz motion, stepped
retuning, performer-controlled curves, or no continuous retuning at all.

Neume therefore does not bake one interpolation into `RetuningTrajectory`.
The target must state the policy.

## Why cardinality stability is strict here

Spectral processes can absolutely split, merge, add, or remove components. This
particular trajectory is the cardinality-stable carrier. If a later study
fades a seventh partial into existence, use an explicit correspondence and
cardinality event instead of inserting a ratio into the middle of this array.

This prevents a subtle bug: if entity 3 disappears, should entity 4 inherit its
control signal, or should every later signal shift left? Stable cardinality
means the question never arises inside this carrier.

## Shape before rendering

The code still contains no sample rate, oscillator phase, pan, reverb, or MIDI
note. It contains only:

- exact source frequency and amplitude relationships;
- exact endpoint ratios;
- control-point ticks;
- a reference MIDI note used only if the fixed-MIDI candidate is selected.

That separation lets the next chapter ask whether an instrument can actually
realize the authored process.

[Previous: spectrum and lattice](./01-spectrum-and-lattice.md) ·
[Next: select a target](./03-target-realization.md)
