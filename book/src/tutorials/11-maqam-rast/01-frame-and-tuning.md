# 1. Compose inside the lower jins

Begin with a four-bar phrase that establishes a local region, approaches the
fifth-degree ghammaz, and returns. The program is already music rather than a
scale diagnostic.

## Play the phrase

```text
cargo run -p neume-cli -- play examples/book/maqam-rast/01-frame.neu --audio-profile /path/to/studio.toml
```

Listen for three relationships:

- `^1` is repeated, sustained, and supported, so it acts as more than the
  first entry in a list;
- `^5` arrives after a pause and becomes a temporary question;
- the last bar circles through `^3` and `^2` before resolving to `^1`.

```neume
{{#include ../../../../examples/book/maqam-rast/01-frame.neu}}
```

## Work locally

MaqamWorld defines a
[jins](https://www.maqamworld.com/en/jins.php) as a three-, four-, or
five-note melodic unit, not an arbitrary octave-scale fragment. Jins Rast is
the lower unit of Maqam Rast, and the fifth degree functions as its ghammaz.
The first two bars therefore dwell in the lower area before making `^5`
audible. The last two bars reduce the ambitus and cadence.

`@scale :rast` connects those degree atoms to Neume's registered frame.
`@tuning :maqam_24edo` realizes the carrier on a 24-step equal grid. This
separation is useful for testing and editing, but do not confuse it with
performed intonation. Fretless instruments and voices adjust continuously,
and pitch practice varies by context and performer.

## Hear the software roles

The `micro_pluck` foreground gives every subdivision a clear attack while a
short release lets connected groups overlap slightly. A small portamento
softens boundaries without claiming to implement an idiomatic slide. The
very quiet, low-passed `ambient_drone` marks tonic and fifth. Both enter a
dark room send, with less return on the support.

Mute `tonic_field` and replay. Restore it and mute `lower_jins_phrase`.
Finally restore both. This three-pass comparison reveals why timbre and gain
are arrangement responsibilities distinct from modal structure.

## Change the ghammaz arrival

In a scratch copy, replace the end of bar two, `^5/2`, with `^4/2`. Replay.
The phrase remains inside Rast, but the secondary pole no longer opens as
clearly. Restore `^5/2`, then remove the preceding rest. The arrival becomes
less articulated even though its pitch is unchanged.

Next, [put a generator in a subordinate role](02-phrases-and-poles.md).
