# Render, inspect, and listen critically

Time budget: about twenty minutes.

The final function realizes the complete ensemble once, then writes both
targets:

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/tonal_jazz_tutorial.rs:afterglow_render}}
```

## Use electronic instruments deliberately

The WAV uses Neume's built-in synthesizer:

| Channel | Role | Preset | Target parameters |
|---:|---|---|---|
| 0 | keyboard comping | `fm_epiano` | gain 0.34, pan −0.24, reverb 0.18 |
| 1 | walking bass | `bass` | gain 0.36, cutoff 720 Hz, release 0.16 s, reverb 0.05 |
| 2 | melody | `fm_epiano` | gain 0.40, pan +0.22, reverb 0.24 |
| 9 | rhythm kit | built-in GM drums | ride, pedal hi-hat, feathered kick, side-stick |

The FM electric-piano preset contains velocity-sensitive tine and body
operators. Softer comping attacks stay rounder; the melody's stronger attacks
bring out more upper partials. The filtered subtractive bass is intentionally
compact beneath the keyboard. These choices make sense for an electronic
jazz-keyboard study, but they do not simulate a specific Rhodes, bassist,
drummer, room, or recording session.

After synthesis the renderer applies one transparent peak normalization to
0.50. It does not automate section loudness or compress the harmony bus.

## Run the executable contract

```text
cargo test -p neume-book-tests --test tonal_jazz_tutorial -- --nocapture
```

The test rebuilds every structural layer, renders a temporary 48 kHz stereo
WAV, writes MIDI, and reopens the audio header. To keep the artifacts:

```text
cargo test -p neume-book-tests --test tonal_jazz_tutorial write_tonal_jazz_study_artifacts -- --ignored --nocapture
```

Play or import:

```text
target/book/afterglow.wav
target/book/afterglow.mid
```

The generated WAV is 56.33 seconds including its three-second tail. The
reference render measures about −20.3 LUFS integrated and −5.6 dBTP. Those
figures verify comfortable headroom, not musical quality.

The WAV is canonical for this tutorial. MIDI retains notes, channels, tempo,
and durations but does not package the built-in patches or their parameter
overrides. A DAW will sound different until you assign instruments and balance
the parts.

## Listen through the form

### 0:00 to 0:17.8: A1

Listen for the opening Dm9-G13-Cmaj9 motion and the A7(b9) turn back toward D
minor. The melody first rises into the upper register, then answers downward.
Comping should sit left of center and leave the melodic attacks clear.

### 0:17.8 to 0:35.6: A2

The melodic contour begins higher. In bar 12, C#dim7 should sound like a
voice-leading hinge rather than an isolated chord demonstration. Two Cmaj9
bars at the end of the section create audible space before the bridge.

### 0:35.6 to 0:53.3: B

F#hdim7-B7(b9) points through E minor before A13 continues the cycle. The
melody reaches its peak above Dm9, while G7(b9,#5) supplies the strongest
dominant color. The final two Cmaj9 bars descend and settle instead of tagging
another turnaround.

### 0:53.3 to 0:56.3: tail

No new structural events occur. Reverb and envelope release decay. The tail
belongs to the audio target, not the twenty-four-bar progression.

## Compare with recordings and people

Do not assess this study only against its own tests. Follow the Smithsonian
[Jazz Oral History Program](https://americanhistory.si.edu/explore/projects/smithsonian-jazz/collections-and-archives/smithsonian-jazz-oral-history-program)
to hear musicians describe improvisation, tone, lineage, and lived practice.
Listen to rhythm sections at several tempos. Ask a pianist and bassist where
the algorithmic voicing or line feels awkward.

Questions for the software:

- Which guide tones remain stable, and which voices jump?
- Does drop-2 remain clear in the lower half of the requested range?
- Does the bass approach every new root too predictably?
- Is the fixed 2:1 offbeat placement convincing at 108 BPM?
- Do melody, ride, and bass share identical timing when they should not?
- Which parts need rests, articulation, dynamics, or interaction?

Those observations should lead to richer policies and target models with
provenance. They should not lead to an “authentic jazz” boolean.

## Verification boundary

Tests verify typed structure, deterministic search, registry dispatch,
validated events, and valid files. They do not verify idiom, improvisational
fluency, swing feel, keyboard playability for a particular performer,
historical understanding, or cultural authority.

[Previous: turn harmony into an ensemble](./03-figuration-and-groove.md) ·
[Tutorial overview](./index.md)
