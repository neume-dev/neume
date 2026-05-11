# Built-in synth

The `neume-synth` crate provides `DefaultSynth`, the polyphonic
multi-timbral instrument the live runtime hands to the audio
thread. Source: `crates/neume-synth/src/`.

## Capacities

| Constant | Value | Defined in |
|---|---|---|
| `VOICE_COUNT` | `24` (tonal voices) | `synth.rs` |
| `DRUM_VOICE_COUNT` | `12` (drum voices) | `synth.rs` |
| `EVENT_QUEUE_LEN` | `256` (frame-offset event ring) | `synth.rs` |
| `DRUM_CHANNEL` | `9` (MIDI channel 10, 0-indexed) | `synth.rs` |

Every voice, drum voice, FX state, and scratch buffer is allocated
in `DefaultSynth::new`. `render_block` performs no heap allocation.

## API

```rust
let mut synth = DefaultSynth::new(48_000.0);
synth.set_program(0, "epiano");           // channel 0 (= MIDI ch 1) -> e-piano patch
synth.set_program(2, "bass");

// Queue events with sub-block frame offsets:
synth.note_on(0, 60, 100, 32);            // ch, key, velocity, frame_offset
synth.note_off(0, 60, 128);
synth.cc(0, 7, 96, 0);                    // CC7 volume
synth.cc(0, 10, 80, 0);                   // CC10 pan
synth.pitch_bend(0, 4_096, 0);            // ±8192; default range ±2 semitones
synth.all_notes_off();

// Render an audio block:
let mut buf = vec![0.0_f32; 2 * 256];     // 256 frames, interleaved stereo
synth.render_block(&mut buf, 256);

// Telemetry:
synth.voice_count();                      // active (tonal + drum)
synth.peak_left();
synth.peak_right();
```

The control thread should call `set_program` from outside the
audio callback. `note_on` / `note_off` / `cc` / `pitch_bend` are
designed to be called from the audio thread itself (no allocation,
fixed-size pending-event ring). The bounded ring drops the oldest
event when full.

## Voice architecture

`crates/neume-synth/src/voice.rs`. One voice contains:

- 2 main oscillators (`Oscillator::tick(freq, Waveform)`),
- 1 sub oscillator (one octave below the note pitch),
- 1 noise generator (xorshift32),
- amp ADSR + filter ADSR (`Adsr`, analog-style one-pole),
- TPT-SVF (`Svf`, Andrew Simper / Cytomic),
- LFO (`Lfo`),
- portamento glide (per-voice exponential),
- equal-power pan.

`Voice::process_block` writes `frames` interleaved stereo samples
into `out`, mix-adding into the caller's accumulator. The voice
becomes idle when its amp envelope decays below `1e-4`.

## Waveforms

`crates/neume-synth/src/osc.rs`:

| `Waveform` | Notes |
|---|---|
| `Sine` | Pure sine, no anti-aliasing needed. |
| `Saw` | PolyBLEP (Välimäki / Huovilainen 2007). |
| `Square` | PolyBLEP, 50% duty. |
| `Triangle` | Naive (anti-aliasing is unnecessary for typical synth uses). |
| `Noise` | xorshift32. |

## Envelopes

`crates/neume-synth/src/env.rs`. `AdsrParams` is `{attack, decay,
sustain, release}` in seconds (`sustain` is a unit-interval level).
Each stage uses a one-pole filter with coefficient
`1 - exp(-5 / (seconds * sample_rate))` so the stage reaches ~99%
of its target in the configured time.

## Filter

`crates/neume-synth/src/filter.rs`. TPT-SVF returning low-pass,
band-pass, or high-pass tap per call. `set(cutoff_hz, resonance)`
recomputes the coefficients; `resonance` is the unit interval, with
`1.0` near self-oscillation.

## Patches

`crates/neume-synth/src/patch.rs` defines `Patch`, the flat
parameter struct cached per voice on note-on. `presets.rs` resolves
preset names:

| Name | Character |
|---|---|
| `default` / `synth` | Neutral subtractive, two detuned saws + sub sine. |
| `piano` | Triangle + sine layered, octave doubling, fast decay. |
| `epiano` / `e_piano` / `rhodes` | FM tine model (sine + triangle layered). |
| `organ` | Additive 4-partial (no envelope decay). |
| `strings` | Two saws detuned 11 cents, slow attack, low chorusy LFO. |
| `brass` | Two saws + sub square, filter swell on attack. |
| `pad` | Supersaw spread 15 cents, very slow attack and release. |
| `lead` | Saw + square detuned, portamento, mono-ish. |
| `bass` | Saw + sub sine, fast filter envelope. |
| `pluck` | Triangle pair, octave doubling, short decay. |
| `bell` | High-octave sine pair, long decay, FM-style modulation. |
| `choir` | Two saws + triangle sub, band-pass filter, slow release. |

Unknown names fall back to `default`. The full list is `presets::names()`.

## Drum kit

`crates/neume-synth/src/drums.rs`. MIDI channel 10 routes every
note to a `DrumVoice` configured by `DrumKind`. The GM percussion
map (`gm_map`):

| MIDI note(s) | Drum |
|---|---|
| 35, 36 | Kick |
| 38, 40 | Snare |
| 39 | Clap |
| 41, 43 | Tom (low) |
| 45, 47 | Tom (mid) |
| 48, 50 | Tom (high) |
| 42, 44 | Closed hi-hat |
| 46 | Open hi-hat |
| 49, 57 | Crash |
| 51, 59 | Ride |
| 56 | Cowbell |
| anything else (incl. 37 side-stick) | Perc |

Each drum is synthesised at note-on from a sine body + filtered
noise + optional FM partial; no samples are loaded.

## FX bus

`render_block`:

1. Sort the pending event ring by `frame_offset` (insertion sort,
   bounded N).
2. Apply events to channel state and voice allocator.
3. For each active tonal voice: render into the per-block scratch,
   mix-add into `out`, scale by `reverb_send` and mix-add into the
   reverb send bus.
4. For each active drum voice: same, using the channel-10 mixer
   slots.
5. Run the global reverb (`neume_dsp::Reverb`) over the send bus
   and mix back into `out`.
6. Pass `out` through the master limiter (`neume_dsp::Limiter`).
7. Record peak meters.

Reverb parameters at construction (`synth.rs`):

```text
predelay_ms 12
size        0.65
decay_s     1.8
damping     0.45
width       1.0
mix         1.0     (the synth controls the dry/wet itself via send level)
```

Limiter parameters:

```text
ceiling_db    -1.0
release_ms    80
lookahead_ms  2
```

## Per-channel state

`ChannelState` per MIDI channel:

| Field | Receives | Reset on |
|---|---|---|
| `preset` | `set_program` | `set_program` |
| `volume` | CC7 | `set_program` (to `0.8`) |
| `pan` | CC10 | `set_program` (to patch default) |
| `mod_wheel` | CC1 | `set_program` |
| `pitch_bend_semi` | `pitch_bend` (±2 semitones) | `set_program` |
| `sustain` | CC64 | `set_program` |
| `reverb_send` | CC91 | `set_program` (to patch default) |
| `held_notes` | (currently unused) | |

## Voice stealing

`pick_voice` returns: first idle voice, else oldest released
voice, else oldest held voice. `pick_drum_voice` returns: first
idle drum voice, else oldest active drum voice. Both are O(n) in
the voice count and run inside `apply_event` on the audio thread.
