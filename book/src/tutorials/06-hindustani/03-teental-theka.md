# Hear teental as a relationship

This chapter introduces measured organization through a recurring melodic
cycle and the registered teental theka.

## Count, then play

Teental has sixteen matras grouped 4 + 4 + 4 + 4. Clap on matras 1, 5, and
13; wave on 9. Matra 1 is sam, the joint arrival and renewal of the cycle.
The [UCI outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf)
gives this grouping and the common bol sequence; Bakan's
[Hindustani music chapter](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-world-music-traditions-transformations-Hindustani.pdf)
distinguishes tala from the theka that articulates it.

Now play:

```text
cargo run -p neume-cli -- play examples/book/hindustani/03-teental-theka.neu --audio-profile /path/to/studio.toml
```

Speak the sixteen counts while listening. Follow the drum voice on the first
cycle, the `cycle_melody` on the second, and their shared return on the third.

```neume
{{#include ../../../../examples/book/hindustani/03-teental-theka.neu}}
```

## Keep cycle, realization, and melody separate

`@cycle :hindustani_teental` selects the pointed cycle form.
`punctuation(:theka_teental)` constructs its registered named strokes.
`cycle_melody` is a separate Yaman-framed line. This wiring matters:

- changing the melody does not redefine teental;
- changing stroke strength does not change sam or khali;
- the melody and drum realization can meet at sam without becoming one data
  structure.

Khali is not silence. The standard path continues sounding bols in the third
vibhag even though the timekeeping hand waves.

## Hear orchestration rather than emulation

The short `micro_pluck` envelope makes the cyclical melodic landmarks easy to
locate. Its gain is kept below the drum voice, and a short dark room gives
only a little tail. `kit :default` maps the punctuation's named strokes into
the built-in percussion engine. It is useful for structural listening but is
not tabla synthesis. The root `@seed` lets both `humanize` transforms add subtle,
repeatable onset and velocity variation.

Mute `theka` and replay. You can still hear a four-bar phrase, but you lose the
explicit tala guide. Restore it, mute `cycle_melody`, and clap the vibhags.
Finally restore both and listen only for the return to sam. The goal is not
to memorize a drum loop; it is to hear coordination.

Next, [compose a gat sketch](04-yaman-in-teental.md).
