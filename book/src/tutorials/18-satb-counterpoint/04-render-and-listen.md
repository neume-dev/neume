# Shape the longer study for listening

In *Evening Canticle* there are sixteen harmonic positions over
eight bars. Here I've fixed the tenor and most of the alto as well
as the outer voices. That leaves four places in the alto where the
package has to find a note it can lead into and out of. You can find
those places in the source by looking for the missing alto anchors.

```sh
neume play examples/book/satb-counterpoint/evening-canticle.neu \
  --output evening-canticle-plain.wav --seconds 31
```

At 72 BPM, the first four-bar phrase ends about 13 seconds in. Can
you follow the descending soprano and hear where the bass goes at
the same time? In the second phrase, listen for the high A before
the soprano comes back to C.

The Rust example uses the same selected pitches and makes a few
performance choices. It gives the first cadence some space by
shortening its notes, lets the last chord ring, and puts the four
voices at different levels and stereo positions.

```sh
cargo test -p neume-book-tests --test satb_counterpoint_tutorial \
  write_satb_counterpoint_artifacts -- --ignored --nocapture
```

Open `target/book/evening-canticle.wav` and compare the first cadence
with the one you just heard. If you'd like to hear the alto by
itself, import `target/book/evening-canticle.mid` and solo its
channel in your DAW. Then put the other voices back and see if you
can still follow the same line.

[Complete Neume source](https://github.com/neume-lang/neume/blob/main/examples/book/satb-counterpoint/evening-canticle.neu) ·
[Rust renderer](https://github.com/neume-lang/neume/blob/main/crates/neume-book-tests/tests/satb_counterpoint_tutorial.rs)
