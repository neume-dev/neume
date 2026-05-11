## Render a JSON pattern to MIDI

`neume export` consumes a JSON-shaped `Pattern` (the same serde form `neume_core::Pattern` derives) and writes a file in your chosen format: Standard MIDI File, LilyPond, MusicXML 4.0, or Reaper project.

### 1. Author the pattern

A pattern is a list of MIDI events plus a name. Each event is an absolute-tick `(start_tick, duration_ticks, pitch, velocity, channel)` record. Save the following as `groove.json`:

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

Tick math at the default 480 PPQ: 240 ticks = one eighth-note, 480 = one quarter, 1920 = one 4/4 bar. The example above is one bar of kick-on-beats-1-and-3, snare-on-2-and-4, hat on every offbeat.

### 2. Pick a target format

```bash
neume export --input groove.json --output groove.mid --format midi --bpm 120 --ppq 480
```

Other formats:

```bash
neume export --input groove.json --output groove.ly        --format lilypond
neume export --input groove.json --output groove.musicxml  --format musicxml
neume export --input groove.json --output groove.rpp       --format rpp --bpm 120
```

`--bpm` and `--ppq` apply to MIDI and RPP (both encode tempo in their files); the other formats ignore them. `--track-name` overrides the pattern's `name` field; omit it to use the embedded name.

### 3. Verify the output

For MIDI, the file should start with the standard `MThd` chunk header:

```bash
xxd groove.mid | head -1
```

You should see `4d 54 68 64` (the ASCII bytes for `MThd`) at offset zero.

For LilyPond, the output is plain text and ready to compile:

```bash
lilypond groove.ly       # produces groove.pdf
```

For MusicXML, drop the file into MuseScore, Dorico, Sibelius, or Finale: every notation editor reads the partwise 4.0 subset the writer emits.

For RPP, double-click in Reaper. The project opens with one TRACK per voice carrying a single in-project MIDI item with the events encoded as Reaper's internal `E` lines.

### Control-change tracks

`neume export` can merge continuous-controller events into the same MIDI track as the note events. The JSON file format doesn't expose this surface today; if you need it, drive the writer from Rust:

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

CC events are sorted into the same SMF track as the notes and ordered correctly at simultaneous ticks: note-off first, then control-change, then note-on.

### Where to next

- The [first piece tutorial](../tutorials/01-first-piece.md) covers `neume parse` and `neume unparse` alongside `neume export`.
- The denotational [time chapter](../explanation/semantics/09-time.md) covers the tick-based timing model and the meter-aware helpers.
