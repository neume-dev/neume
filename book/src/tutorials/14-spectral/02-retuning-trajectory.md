# Shape a process as an exact trajectory

Time budget: about twenty minutes.

Spectral thinking becomes composition when a sound model changes through time.
Grisey's
[“Did You Say Spectral?”](https://doi.org/10.1080/07494460000640311)
emphasizes transition and dilated time. IRCAM's analysis of *Prologue*
describes a large-scale motion from harmonic material toward inharmonicity and
noise, then a calmer return.

Our study uses a related but much smaller arc:

```text
inharmonic source -> compressed opening -> brightened field -> exact return
```

It does not copy the pitches, form, or orchestration of *Prologue*.

## Author exact control points

```neume
{{#include ../../../../examples/book/spectral/inharmonic-breath.neu:spectral_trajectory}}
```

At 480 PPQ and 60 BPM, each 1,920-tick region lasts four seconds:

| Tick | Time | Exact region |
|---:|---:|---|
| 0 | 0 s | inharmonic source field |
| 1,920 | 4 s | compressed seven-limit field |
| 3,840 | 8 s | brightened inharmonic field |
| 5,760 | 12 s | exact return |

The six array positions are six persistent entities. `RetuningTrajectory`
requires:

- at least one point;
- strictly increasing ticks;
- the same cardinality at every point;
- an opening point identical to the plan's source sonority.

Those conditions make correspondence explicit. They do not prescribe how a
target interpolates between points.

## Read the perturbations as process, not bad tuning

The first transformed field moves exact source ratios to nearby rational
values:

```text
9/8  -> 8/7
5/4  -> 6/5
11/8 -> 4/3
```

Calling those pitches “out of tune” would assume the harmonic spectrum remains
the standard throughout the passage. Here the deviation is the authored
material. The return at 12 seconds gives the opening spectrum a formal role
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
