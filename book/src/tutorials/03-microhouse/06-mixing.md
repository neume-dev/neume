# 6. Mixing

Time budget: about thirty minutes.

Microhouse is a mix-engineer's genre. The composition you have written so far is a sound source; the mix you write in this chapter is what makes it the record. The job has three pieces: per-voice drum modifiers, group fades and send routes, and parameter automation including the saw-LFO sidechain compression.

The pad insert declared in the harmony chapter is the first line of defence
against phrase-level buildup:

```neume
fx pad : compressor threshold=-16 ratio=3 knee=8 attack=80 release=500 makeup_db=0
```

It reacts to the actual summed chord energy, so it reduces the bars where the
filter, voicing, and velocity contour crest together while leaving the quiet
entrance close to its original level. The gain LFO later in this chapter has a
different job: beat-synchronous ducking.

## Per-voice drum modifiers

The drum bus and the kick bus host synthesised drum voices defined in [`crates/neume-synth/src/drums.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-synth/src/drums.rs). Each drum voice exposes a `DrumModifiers` struct: per-voice `tune` (semitone), `click` (transient layer level), `decay` (body decay scale), `drive` (saturator pre-gain), `pan`, and `bright` (high-shelf gain). The DSL reaches these via `param VOICE.FIELD = VALUE`.

Append the drum modifier block from [`microhouse_d_dorian.neu:236-257`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L236-L257):

```neume
param kick.tune       = 0
param kick.drum_drive = 1.15

param hat_closed.pan      = 0.35
param hat_closed.bright   = 1.25
param hat_closed.decay    = 0.82

param hat_open.pan        = 0.45
param hat_open.bright     = 0.95
param hat_open.decay      = 1.10

param clap.pan            = 0.0
param clap.bright         = 1.18

param shaker.pan          = -0.50
param shaker.bright       = 1.45

param cowbell.pan         = -0.30
param cowbell.tune        = -7

param perc_wood_dub.pan       = 0.55
param perc_wood_dub.tune      = -1
param perc_wood_dub.bright    = 1.30

param perc_rim.pan        = -0.65
param perc_rim.tune       = -7

param ride.pan            = 0.55
param ride.bright         = 1.12
param ride.decay          = 1.25
```

Read the pan column. Closed hat at +0.35, open hat at +0.45 (so the closed hat sits a touch left of the open). Shaker at -0.50 (deep stage-left). Cowbell at -0.30, rim at -0.65 (the percussive voices spread across the left side of the stereo field). Wood-block dub accent at +0.55 (right of centre). Ride at +0.55. The stereo image is a circle: clap dead-centre, hats slightly right, ride and wood right, shaker / rim / cowbell left.

The kick stays at pan 0 and a light `drum_drive = 1.15` to thicken the body slightly without crushing the transient. Light drive in microhouse is good; heavy drive turns the kick into a distorted thump that breaks the dry / felt aesthetic.

The `bright` modifier scales the high-shelf gain on each drum: brighter hats (1.25, 1.45), slightly mellower open hat (0.95), brighter clap (1.18), bright shaker (1.45). The brightness contrast is what makes the percussion read in a busy mix; the engine listens for differences, not absolute levels.

The two `tune` adjustments on the percussion (cowbell -7, rim -7) drop those voices a fifth (cowbell sits below clap, rim sits below cowbell). Sound design choice: bright voices want to be a little lower than they would otherwise be, because their high harmonics already give them prominence; dropping the fundamental keeps them from cluttering the mid.

Parse the file to confirm:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

## Submix groups

The six buses route into six groups, each of which has a fader (`volume`) and a pan. The grouping plan is mostly one-bus-per-group except for the drums (seven voices merging into one drums_mix) and the kick (alone on its own group so the sidechain detector can listen to it).

Append the six group declarations:

```neume
group kick_mix  submix { kick }                                                                volume -3  pan 0.0
group drums_mix submix { hat_closed hat_open clap shaker perc_wood_dub perc_rim cowbell ride } volume -17 pan 0.0
group bass      submix { sub }                                                                 volume -9  pan 0.0
group keys      submix { pad }                                                                 volume -6  pan 0.0
group chords    submix { stab }                                                                volume -48 pan 0.0
group atmos     submix { pad_air }                                                             volume 0   pan 0.0
```

The volume numbers are *attenuations to the master*, in dB. Negative means the group pulls down from source level. Here is the rationale, expressed as a workflow:

1. Render the piece with all groups at 0 dB. Measure each group's source LUFS at the master (the `neume meter --analyze` workflow does this; the bundled file's comment block at lines 265-270 reports the measurements: stab 0.25 LUFS, sub -10.15, pad_air -10.62, pad -13.24, drum bus -4.97).
2. Pick target LUFS per group in the master: -18 for drums, about -19 for the chord pad, -17 for sub (slightly above drums for body), -28 for atmosphere, -32 for stab (texture not focus), and -29 for kick.
3. Apply negative `volume` values to move each source toward its target. The pad measurement suggests roughly -5 dB; the source uses -6 dB because the stacked four-note chords mask the percussion more readily than their integrated loudness suggests. `drums_mix` uses -17 dB to leave headroom for its room send, `bass` uses -9 dB, and `chords` uses -48 dB because the hot FM stab's reverb send still hears the source-level signal and supplies the audible bloom.

The kick group lives at $-3\,\mathrm{dB}$; the kick patch's own internal level was measured at -26.48 LUFS, so the kick lands near -29 LUFS in the master. That is the floor a tuned-to-D1 sub kick should sit at; the listener feels it in the chest before they hear it.

Reference range for the whole piece: about -8 to -6 LUFS *integrated* over the master is typical for club techno and house; microhouse and rominimal sit a couple of dB quieter at the source (the genre is dynamic and rewards being mastered to -10 LUFS at the loud end, -14 LUFS for streaming masters). The mix you are building will land around -14 LUFS integrated once the bus compressor (next paragraph) ties it together, which is the target for streaming delivery.

## Send routes

Every group routes into the `bus_comp` (the mix-bus compressor declared in chapter 1) and then into the master:

```neume
send kick_mix      -> bus_comp amount=0
send drums_mix     -> bus_comp amount=0
send bass          -> bus_comp amount=0
send keys          -> bus_comp amount=0
send chords        -> bus_comp amount=0
send atmos         -> bus_comp amount=0
```

`amount=0` is unity; the compressor receives every group at its post-fader level. The compressor's threshold of $-14\,\mathrm{dB}$ and ratio 2:1 (from chapter 1) put about 2-3 dB of gain reduction on the loudest moments of `main` and almost nothing on the breakdowns, which is exactly what mix-bus glue compression is supposed to do: smooth the loud parts, leave the quiet parts alone.

Now the colour sends: reverb and the two delays. The bundled file at lines 311-333:

```neume
send drums_mix     -> room     amount=-18
send clap          -> room     amount=-12
send hat_open      -> room     amount=-15
send perc_wood_dub -> room     amount=-9
send stab          -> room     amount=-15
send keys          -> room     amount=-15
send chords        -> room     amount=-6
send atmos         -> room     amount=-12

send stab          -> slap     amount=-21
send perc_wood_dub -> slap     amount=-9
send hat_open      -> slap     amount=-18

send perc_rim      -> pp       amount=-12
send shaker        -> pp       amount=-15
```

**The kick has no room send.** This is the cardinal microhouse mix decision: reverb on a kick muddies the sub fundamental, and the dry kick is what makes the sidechain pump readable later. Every other voice gets *some* room: the drum kit at -18 dB (subliminal wash), the open hat slightly more (-15), the clap a touch more again (-12), the wood block at -9 (a bigger room for the late-entry texture). The stab gets the most room send of any single voice (-6 dB, almost unity) because the dub aesthetic puts the chord stab inside the reverb tail.

The slap delay receives the stab (-21 dB, audible but not dominant), the wood block (-9, prominent), and the open hat (-18, faint). All three are off-grid voices; the slap throw on those gives them the dub bounce. The ping-pong delay receives the rim and the shaker (the two off-axis percussion voices), giving them a stereo bounce that fills the back of the mix.

## Parameter automation

The pad, air, sub and stab buses all get parameter automation via the `param BUS.PARAM = EXPR` form. The right-hand side here is a `lfo(...)` call: a low-frequency oscillator generating a stream of parameter values over time.

### Filter sweeps

The pad and air get slow filter sweeps that breathe the cutoff up and down over many seconds:

```neume
param pad.'Cutoff'     = lfo(rate=0.061, depth=0.020, center=0.040)
param pad.'Resonance'  = 0.12
param pad.'filt_env_amount' = 0.4
param pad.'mod_to_cutoff'   = 0.0
param pad.'amp_attack' = 1.35

param air.'Cutoff'     = lfo(rate=0.031, depth=0.035, center=0.100)
param air.'Resonance'  = 0.10

param sub.'Cutoff'          = lfo(rate=0.244, depth=0.004, center=0.013)
param sub.'Resonance'       = 0.08
param sub.'filt_env_amount' = 0.9
param sub.'mod_to_cutoff'   = 0.0
```

The pad cutoff oscillates at 0.061 Hz, period $\approx 16.4\,\mathrm{s}$, so about one full cycle every eight bars. Depth 0.020 around centre 0.040: cutoff varies in normalised-filter-frequency units from 0.020 to 0.060. The depth is small (subliminal); the listener does not hear the cutoff move, they hear the pad slowly "breathe" through their headphones. `amp_attack = 1.35` is in seconds and overrides the preset's 0.80-second amplitude attack. Because each chord retriggers once per bar, the longer attack makes the four stacked notes rise into the bar rather than announcing every harmonic change at full weight. The air's cutoff sweeps at 0.031 Hz (twice as slow as the pad), with a wider swing around a higher centre, so the high atmosphere has its own breath cycle. The sub gets a fast, tiny cutoff wobble at 0.244 Hz (one cycle per second-ish) with only $\pm 0.004$ depth: imperceptible as movement, but enough to keep the analogue ladder filter from feeling absolutely static.

The FM stab does not have a subtractive filter (it is a 6-operator FM patch); the comments at lines 349-358 explain why the cutoff-style params are omitted and how the stab gets its brightness via FM velocity scaling instead.

### Sidechain ducking

The defining microhouse trick. House music gets its pump from a fast-acting compressor on the bass, sidechained to the kick: each time the kick hits, the compressor pulls the bass down a few dB and releases it back over the next beat. The result is a *whoomp-whoomp-whoomp* breathing where the bass swells back into the gap the kick punches.

The bundled file implements this with a saw LFO on each non-kick voice's gain:

```neume
param sub.gain         = lfo(rate=2.033, depth=0.120000, center=0.493333, shape=saw)
param pad.gain         = lfo(rate=2.033, depth=0.026667, center=0.120000, shape=saw)
param stab.gain        = lfo(rate=2.033, depth=0.026667, center=0.166667, shape=saw)
param air.gain         = lfo(rate=2.033, depth=0.013333, center=0.106667, shape=saw)
```

Read this carefully. The rate is 2.033 Hz, equal to $122 / 60 \approx 2.033$ Hz, so the LFO completes one cycle per beat. The shape is *saw*: a fast drop at the start of each cycle then a linear ramp back up. That gives the *fast-attack, slow-release* envelope curve sidechain compressors produce.

`center` and `depth` are normalized coordinates in the target parameter's declared range. Synth `gain` spans `0.0..1.5`, so the plain gain is

$$
g = 1.5 \left(\mathrm{center} + \mathrm{saw}(\phi)\,\mathrm{depth}\right).
$$

The four mappings therefore realize these direct ranges:

| Voice | Direct gain range | Role |
| --- | ---: | --- |
| sub | 0.56..0.92 | deepest, most audible recovery |
| pad | 0.14..0.22 | restrained bed with a slow, narrow recovery |
| stab | 0.21..0.29 | audible attack without dominating the groove |
| air | 0.14..0.18 | nearly static high atmosphere |

This conversion is not cosmetic. Writing `center=0.55, depth=0.10` on a
`0.0..1.5` gain parameter produces `0.675..0.975`, not `0.45..0.65`. More
importantly, a synth's gain value is not a loudness target: a polyphonic pad or
an FM patch can sum far above a monophonic source at the same gain. A complete
offline render found the stab peaking above 0 dBTP in isolation and all three
harmonic layers much too close to the master loudness. The values above lower
their source gains by roughly 10 dB while retaining the beat-synchronous
recovery shape. Re-run `meter --analyze` after changing voicing count, patch,
or gain range.

The kick has no gain LFO because it is the timing reference. During the two breakdowns the kick rests while the sub, pad, and air keep their saw envelopes moving. The continuous bass supplies real syncopated motion underneath that remembered quarter-note pump; the kick's return at bars 56 and 104 locks back onto a groove that never stopped.

### Reverb / delay automation

Two small touches on the FX returns:

```neume
param room.'Dry/Wet'   = lfo(rate=0.061, depth=0.08, center=0.32)
param slap.'Feedback'  = lfo(rate=0.031, depth=0.18, center=0.42)
param pp.'Feedback'    = lfo(rate=0.031, depth=0.08, center=0.22)
```

The room's wet level breathes around 0.32, the slap and ping-pong delays' feedback amounts breathe at 0.031 Hz (one cycle every 32 seconds, two whole bars per cycle). These are subliminal: the listener never thinks "the reverb just got wetter"; they think the track is alive.

Parse the file:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

And listen:

```text
cargo run -p neume-cli -- play examples/work/microhouse.neu --audio-profile /path/to/studio.toml
```

You should now hear the full mix. The sidechain pump should be obvious on the sub (heavily ducked) and audible on the pad (lightly ducked); the room reverb should bloom on the stab and clap; the slap delay should bounce stab hits onto the and-of-four; the percussion should sit in a wide stereo image; the breakdowns should feel like a removal of weight, not a change of harmony.

You can ask the meter for a level report:

```text
cargo run -p neume-cli -- meter --analyze examples/work/microhouse.neu
```

This renders the piece offline at 48 kHz and reports per-track and master LUFS along with peak / RMS / dynamic-range numbers. The output gives you the empirical knob-turn budget for the next pass: if the kick is sitting at -32 LUFS in the master but you want -29, you lift `kick_mix` by 3 dB and re-measure.

### A note for musicologists

The sidechain pump is not just a production gimmick; it is a *rhythmic layer*. The saw-LFO ducking modulates the amplitude envelope of three of the five harmonic voices, in synchrony with the kick. The resulting amplitude modulation produces sidebands at multiples of the kick rate around each voice's pitch. Those sidebands sit below most listeners' conscious threshold but contribute to the perception of *coherence* between the kick and the harmonic layer: the harmonic layer is not just "above" the kick rhythmically, it is *carrying the kick's pulse within its amplitude*. This is one of the things the saw-LFO sidechain trick does that a static mix cannot.

## What you have so far

The full microhouse track. Every voice, every drum modifier, every group, every send, every parameter automation. Next chapter: load it into the TUI, listen on a proper system, and export.

## See also

- [Reference: declarations (group, send, param)](../../reference/declarations.md)
- [Reference: DSP effects](../../reference/dsp-effects.md)
- [How-to: write an effect chain](../../how-to/write-effect-chain.md)
- [Previous: arrangement](./05-arrangement.md)
- [Next: performing](./07-performing.md)
