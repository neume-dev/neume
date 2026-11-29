# Write an effect chain

Suppose a drum track needs compression, and the drums and lead both
need a little of the same room. Put the compressor in the track's
signal path with an *insert*. Then route some of each track's signal
to a shared *return*, where one reverb mixes and processes it.

## Insert effects on a track

Each `fx` declaration appends an insert to the named track. In this
example the kick is compressed, then saturated, before its fader.

```neume
percussion drums = kit :default
voice kick on drums = "bd ~ bd ~"
voice lead with synth :pluck = "c4 e4 g4 e4"
fx kick : compressor threshold_db=-14 ratio=2 attack_ms=20 release_ms=100
fx kick : saturator drive_db=6 mix=0.7
```

Use the voice name as the track in `fx TRACK : EFFECT`. Read the
[DSP reference](../reference/dsp-effects.md) for the insert kinds
and their parameter names.

## Send-and-route pattern

Add the return and send routes to the same file.

```neume
send room : reverb decay=2.2 damping=0.50 width=0.95 predelay_ms=30 mix=1.0
send slap : delay time_l_s=0.369 time_r_s=0.46 feedback=0.40 cross_feed=0.30 lp_hz=5000 hp_hz=200 mix=1.0

send kick -> room amount=-18
send lead -> slap amount=-21
send lead -> room amount=-15

section 'A' bars 0..4 voices [kick, lead]
```

The `send NAME : EFFECT KW=V` declarations create return slots. The `send SRC -> TGT amount=DB` routes send the source bus's audio into the return at the given dB level.

Multiple voices can route into the same return; the return mixes them, processes through the effect, and feeds the master.

## Automate a parameter

```neume
param room.'Dry/Wet' = lfo(rate=0.061, depth=0.08, center=0.32)
param slap.'Feedback' = lfo(rate=0.031, depth=0.18, center=0.42)
```

The right-hand side is a modulator (`lfo`, `env`, `cc`, `automate`, `arc`). The
parameter name uses the effect's exposed name (run `plugin params` for
plugins; for built-in DSP effects, see the parameter table in
[Reference: DSP effects](../reference/dsp-effects.md)).

## Sidechain pump trick

The microhouse / house sidechain pump is a saw LFO on each non-kick voice's gain, synced to the kick rate:

```neume
param sub.gain = lfo(rate=2.033, depth=0.120000, center=0.493333, shape=saw)
param pad.gain = lfo(rate=2.033, depth=0.066667, center=0.366667, shape=saw)
```

`rate=2.033` is approximately the BPM-per-second (`122/60 ≈ 2.033`); the saw shape gives the *fast-attack, slow-release* envelope of a real sidechain compressor.
The normalized coordinates above become direct gain ranges `0.56..0.92`
for the sub and `0.45..0.65` for the pad on the built-in synth's
`0.0..1.5` gain range.

See the [microhouse mixing chapter](../tutorials/03-microhouse/06-mixing.md) for the full sidechain workflow.

## See also

- [Reference: DSP effects](../reference/dsp-effects.md)
- [Reference: bus targets](../reference/bus-targets.md)
- [Tutorial: microhouse mixing chapter](../tutorials/03-microhouse/06-mixing.md)
