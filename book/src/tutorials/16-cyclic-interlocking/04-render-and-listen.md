# Hear the larger cycle

Take the four pulses we used and divide each into four 120-tick phases.
We can now give the players sixteen possible attacks over the same bar.
I'll keep two groups, now eight phases apiece. The longer example also
lets us hear the density changes a few times, using three cycles at
half density, six at full density, and then three at half density again.

```sh
neume play examples/book/cyclic-interlocking/cycle-flower.neu \
  --output cycle-flower.wav --seconds 30
```

At 96 BPM the bar takes 2.5 seconds. Jump to 7.5 seconds in and see
if you can follow the gong as the full-density pattern comes in. Now
listen to the previous bar. Is the beginning of the cycle easier to
find there? You could add a second marker at the midpoint and compare
the two versions.

## Hear the paired audio target

The Rust example gives each interlocking part two synth voices with
slightly different tuning. If you've heard two sustained notes that
are close in frequency, you may recognize the change in amplitude
called *beating*. The Smithsonian essay describes beating in an
instrument ensemble. [Smithsonian essay](https://asia.si.edu/research/essays/baumbusch/)

```sh
cargo test -p neume-book-tests --test cyclic_interlocking_tutorial \
  write_cyclic_interlocking_study_artifacts -- --ignored --nocapture
```

Open `target/book/bronze-flower.wav` and stay with the gong through
one full-density cycle. You can hear a slower core part and the paired
voices in this render. To check where the interlocking assignments
came from, inspect the Neume version as you did for the four pulses.

[Complete Neume source](https://github.com/neume-lang/neume/blob/main/examples/book/cyclic-interlocking/cycle-flower.neu) ·
[Rust renderer](https://github.com/neume-lang/neume/blob/main/crates/neume-book-tests/tests/cyclic_interlocking_tutorial.rs)
