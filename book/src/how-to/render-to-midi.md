# Render a JSON pattern to MIDI

`neume export` reads a JSON-shaped `Pattern` and writes a Standard MIDI File, LilyPond, MusicXML 4.0, or Reaper project.

## 1. Pattern JSON

A pattern is a list of events plus a name. Each event: absolute-tick `(start_tick, duration_ticks, pitch, velocity, channel)`. Save as `groove.json`:

```json
{
  "events": [
    {"start_tick": 0,    "duration_ticks": 240, "pitch": 36, "velocity": 100, "channel": 0},
    {"start_tick": 240,  "duration_ticks": 120, "pitch": 42, "velocity":  60, "channel": 0},
    {"start_tick": 480,  "duration_ticks": 240, "pitch": 38, "velocity": 110, "channel": 0},
    {"start_tick": 720,  "duration_ticks": 120, "pitch": 42, "velocity":  60, "channel": 0},
    {"start_tick": 960,  "duration_ticks": 240, "pitch": 36, "velocity": 100, "channel": 0},
    {"start_tick": 1200, "duration_ticks": 120, "pitch": 42, "velocity":  60, "channel": 0},
    {"start_tick": 1440, "duration_ticks": 240, "pitch": 38, "velocity": 110, "channel": 0},
    {"start_tick": 1680, "duration_ticks": 120, "pitch": 42, "velocity":  60, "channel": 0}
  ],
  "name": "boom_clap"
}
```

At 480 PPQ: 240 = eighth, 480 = quarter, 1920 = one 4/4 bar.

## 2. Export

```bash
neume export -i groove.json -o groove.mid       -f midi      --bpm 120 --ppq 480
neume export -i groove.json -o groove.ly        -f lilypond
neume export -i groove.json -o groove.musicxml  -f musicxml
neume export -i groove.json -o groove.rpp       -f rpp       --bpm 120
```

`--bpm` and `--ppq` apply to `midi` and `rpp`; ignored elsewhere. `--track-name` overrides `pattern.name`.

## 3. Verify

```bash
xxd groove.mid | head -1   # expect "4d 54 68 64" (MThd)
lilypond groove.ly         # produces groove.pdf
```

MusicXML opens in MuseScore / Dorico / Sibelius / Finale. RPP opens in Reaper.

## Control-change tracks

CC events aren't surfaced in the JSON format. From Rust:

```rust
use neume_core::{Event, Pattern};
use neume_output::{ControlEvent, ControlPattern, write_midi};

let pat = Pattern::from_events(/* ... */, "lead");
let cc  = ControlPattern::new("mod-wheel", vec![
    ControlEvent { start_tick: 0,    cc_number: 1, value: 0,   channel: 0 },
    ControlEvent { start_tick: 1920, cc_number: 1, value: 127, channel: 0 },
]);
write_midi(&pat, "lead.mid", 120.0, 480, "lead", &[cc])?;
```

CCs go into the same SMF track as the notes. Order at simultaneous ticks: note-off, then CC, then note-on.

## See also

- [First piece](../tutorials/01-first-piece.md)
- [Time chapter](../explanation/semantics/09-time.md)
