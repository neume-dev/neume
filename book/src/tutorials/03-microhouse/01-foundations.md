# 1. Foundations

Time budget: about twenty minutes.

You will write the file's first 84 lines: four header directives, two theory declarations, seven bus declarations, and four send declarations. At the end of the chapter the parser will accept the file and the runtime will hold seven empty buses and four FX returns, ready for the voices that follow.

## Open a working file

Pick a workspace directory. Create `examples/work/microhouse.neu` (the `examples/work/` directory is gitignored, so feel free to use it as your scratch space). Open it. Throughout the tutorial you will run

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

after every change to confirm the file still parses. The CLI prints a one-screen summary of declarations and theory annotations; you will read that summary as your first feedback channel.

## Header directives

Microhouse runs at 118 to 126 BPM. The bundled piece chooses 122 BPM, which puts a sixteenth note at $\frac{60{,}000}{122 \cdot 4} \approx 122.95\,\mathrm{ms}$, the high-end of the rominimal pocket. Open the file and write:

```neume
@bpm 122
@meter 4/4
@key 'D dorian'
@title 'Microhouse, D Dorian'
```

These four lines match [`microhouse_d_dorian.neu:1-4`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L1-L4) exactly. `@bpm`, `@meter`, `@key`, `@title` are *directives*: composition-level metadata attached to the program rather than to any particular voice. The grammar's `directive_name` rule (see [`grammar.js`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar/grammar.js) under the directives section) is a closed list; every name you write here must be one of them. `@meter` accepts a fraction expression (`4/4`, `6/8`); `@key` and `@title` accept any string.

`D dorian` is the mode you get from C major beginning on D. The Dorian fingerprint, immortalised by John Coltrane's *Impressions* and Miles Davis's *So What*, is the major sixth scale degree against an otherwise minor frame: in D Dorian, the B natural. The chord layer in chapter 4 will lean on this exact note (a B inside the Cmaj9 voicing, a B inside the Gmaj voicing).

Parse the file:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

The CLI should report `parsed N byte(s); 4 statement(s)` with `directives 4` in the declarations table.

## Theory declarations

After the directives, declare the modal pitch theory and the rhythmic theory the piece uses:

```neume
theory pitch  : dorian
theory rhythm : four_on_floor
```

These come from [`microhouse_d_dorian.neu:43-44`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L43-L44). A `theory` declaration registers a per-axis choice that downstream lenses, recipe lookups, and the `panproto-gat` model check can read. `dorian` and `four_on_floor` are recipe names; the recipe registry tables live in `crates/neume-genres/src/pitch_recipes.rs` and `crates/neume-genres/src/rhythm_recipes.rs`. The reference page on [theory declarations](../../reference/declarations.md#theory-declarations) lists every axis. You do not need to use the choices today; they document the piece's intent for the registry and for future analysis tooling.

## The seven buses

The piece routes audio through seven buses. The bundled file's choice of presets is the most opinionated bit of the foundations: each bus is matched to a specific synth voice tuned for a specific microhouse role.

| Bus | MIDI channel | Preset | Role |
| --- | --- | --- | --- |
| `drums` | 10 | `default` | GM-style drums via the engine's drum path (channel 10 routes to [`crates/neume-synth/src/drums.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-synth/src/drums.rs)) |
| `kick_bus` | 11 | `kick909_bus` | Kick909 on its own tonal channel so it can be sidechain-targeted and routed dry |
| `sub` | (default) | `deep_bass` | Sine + sine ladder bass at 320 Hz cutoff, 0.18 pre-drive |
| `pad` | (default) | `warm_pad` | 5-voice unison saw stack, 6 ct detune, slow LFO on the cutoff |
| `stab` | (default) | `fm_epiano` | True 6-operator DX7 Algorithm 5 E.PIANO 1 with 14:1 bell-tine modulator |
| `air` | (default) | `ambient_drone` | 7-voice supersaw drone, 14 ct unison, pink noise |

Write the seven `bus` declarations:

```neume
bus drums @ ch=10 : synth 'default'
bus kick_bus @ ch=11 : synth 'kick909_bus'
bus sub           : synth 'deep_bass'
bus pad           : synth 'warm_pad'
bus stab          : synth 'fm_epiano'
bus air           : synth 'ambient_drone'
```

These match [`microhouse_d_dorian.neu:63-72`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L63-L72). The `@ ch=N` attribute block fixes a bus to a specific MIDI channel; without it the runtime allocates the next free channel. The two attributes that matter here are channel 10 (the engine routes channel 10 to its drum path regardless of preset) and channel 11 (where the kick patch lives on its own so a sidechain detector can listen to it without picking up the rest of the kit).

The presets resolve in [`crates/neume-synth/src/presets.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-synth/src/presets.rs) via `lookup(name) -> Option<Patch>`. `deep_bass` (line 1150) is a sine-oscillator ladder bass with cutoff 320 Hz and `drive_pre = 0.18`. `warm_pad` (line 1204) is a 5-voice unison saw stack with `voice_drift = 0.45` and `lfo_freq_hz = 0.22` modulating cutoff at depth 0.45. `ambient_drone` (line 1639) is a 7-voice supersaw atmosphere. `fm_epiano` (line 1717) is a 6-operator FM patch with the canonical DX7 algorithm-5 E.PIANO 1 voicing. `kick909_bus` (line 2403) wraps the engine's Kick909 drum patch as a tonal-channel preset so any note number on the bus triggers the kick.

### Why a separate kick bus

The kick on its own bus is the cardinal microhouse mix decision. Three things follow from it. First, the kick can be sent dry (no reverb, no delay) while the rest of the kit goes wet, because the kick's transient is the timing reference for everything else and any reverb tail muddies the sub fundamental. Second, the bus compressor (chapter 6) can sidechain-duck the sub, pad, and stab against the kick without polluting the detector with hat or clap energy. Third, the kick's own peak / RMS targets (-8 dBFS peak, near -29 LUFS in the master) can be managed in isolation; the rest of the drum group rides at a different reference level.

Parse again. The summary should now report seven buses.

## The four FX sends

Four shared returns: a plate reverb, a slap delay, a ping-pong delay, and a bus compressor. Each is declared once and then routed into from individual voices in chapter 6.

```neume
send room     : reverb decay=2.2 damping=0.50 width=0.95 predelay_ms=30 mix=1.0
send slap     : delay  time=0.369 feedback=0.40 cross_feed=0.30 lp_hz=5000 hp_hz=200 mix=1.0
send pp       : delay  time=0.492 feedback=0.22 cross_feed=0.85 lp_hz=4500 hp_hz=250 mix=1.0
send bus_comp : compressor threshold=-14 ratio=2.0 knee=10 attack=20 release=100
```

These match [`microhouse_d_dorian.neu:81-84`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L81-L84). The `send NAME : EFFECT kwargs` form declares a named return; the keyword arguments map directly onto the `Params` struct of each effect in [`crates/neume-dsp/`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp). `reverb decay=2.2 damping=0.50` is longer and slightly brighter than the typical microhouse 1.5-second tail, sized for the stab to ring into the next bar; `slap` is a 369 ms delay (just under a dotted-8th at 122 BPM, which is the canonical dub-throw timing); `pp` is a 492 ms ping-pong with 85 percent cross-feed (the wide stereo bounce); `bus_comp` is a glue compressor at -14 dB threshold, 2:1 ratio, the standard mix-bus setting that microhouse engineering has imported wholesale from house and techno.

### The dotted-8th

At 122 BPM one quarter note is $\frac{60}{122} \approx 0.4918\,\mathrm{s}$. A dotted-8th is $\tfrac{3}{4}$ of a quarter, which lands at 0.3689 s. The `slap` send's `time=0.369` is the dotted-8th rounded to milliseconds. Every stab hit you write in chapter 4 will throw into this delay; the dotted-8th places the echo on the and-of-three, which is the rhythmic ground tone of dub.

Parse the file. The summary now reports four sends in addition to the seven buses. The runtime can hold a session built from this file even though no voice is declared yet; the bus list shows seven entries, the FX rack four.

## What you have so far

A 12-line shell:

```neume
@bpm 122
@meter 4/4
@key 'D dorian'
@title 'Microhouse, D Dorian'

theory pitch  : dorian
theory rhythm : four_on_floor

bus drums @ ch=10 : synth 'default'
bus kick_bus @ ch=11 : synth 'kick909_bus'
bus sub           : synth 'deep_bass'
bus pad           : synth 'warm_pad'
bus stab          : synth 'fm_epiano'
bus air           : synth 'ambient_drone'

send room     : reverb decay=2.2 damping=0.50 width=0.95 predelay_ms=30 mix=1.0
send slap     : delay  time=0.369 feedback=0.40 cross_feed=0.30 lp_hz=5000 hp_hz=200 mix=1.0
send pp       : delay  time=0.492 feedback=0.22 cross_feed=0.85 lp_hz=4500 hp_hz=250 mix=1.0
send bus_comp : compressor threshold=-14 ratio=2.0 knee=10 attack=20 release=100
```

A topology, no music yet. Next chapter you fill the drum bus with the four-on-the-floor floor.

## See also

- [Reference: directives](../../reference/directives.md)
- [Reference: bus targets](../../reference/bus-targets.md)
- [Reference: DSP effects](../../reference/dsp-effects.md)
- [Reference: built-in synth presets](../../reference/synth-presets.md)
- [Next: drums](./02-drums.md)
