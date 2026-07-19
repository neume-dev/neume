# Your first track

Time budget: about twenty minutes.

You will build a four-voice 16-bar loop: kick, snare, closed hat, and a one-bar bass line. By the end you will have a piece that sounds like a track rather than a test tone, you will have used the three main pattern combinators (`>>` sequence, `||` stack, `|>` lens), and you will have applied your first lens.

## Start the file

Make a new file `first_track.neu`:

```neume
@bpm 124
@key 'A minor'

bus drums : synth 'default' @ ch=10
bus bass  : synth 'bass'
```

124 BPM, A minor, two buses. The `drums` bus on channel 10 routes to the engine's drum dispatch (any voice on this bus is interpreted as drum hits). The `bass` bus uses the `bass` preset (a subtractive bass patch).

Play this so you confirm it parses:

```text
cargo run --release -p neume-cli -- play first_track.neu
```

The CLI will tell you "no voices declared" and exit. Good. The bus topology alone makes no sound.

## Add the kick and the hat

Append four lines:

```neume
voice kick on drums = "bd ~ bd ~"
voice hat  on drums = "hh*8"

section 'main' bars 0..16 voices [kick, hat]
```

`"hh*8"` is the mini-notation multiplier syntax: the named hat token `hh` repeated eight times across the bar (so eighth notes). The section spans 16 bars and includes the two drum voices.

Play it:

```text
cargo run --release -p neume-cli -- play first_track.neu
```

Sixteen bars of straight four-on-the-floor with constant eighth-note hats. Press Ctrl-C to stop.

## Add a snare on 2 and 4

Add a third voice:

```neume
voice snare on drums = "~ sd ~ sd"
```

And update the section's voice list:

```neume
section 'main' bars 0..16 voices [kick, hat, snare]
```

The snare `"~ sd ~ sd"` lands on beats 2 and 4 (the second and fourth slots of a four-slot bar). Together with the kick on beats 1 and 3, this is the canonical house / techno backbeat.

Play it. Now you hear the classic kick / snare / hat pattern.

## Add a bass line

The bass adds harmonic content. Add a new voice on the `bass` bus:

```neume
voice bass on bass = "a2 ~ a2 ~ c3 ~ a2 ~ e3 ~ a2 ~ g2 ~ a2 ~"
```

A 16-slot bar (sixteenth notes). The bass plays A2 on every other slot, with occasional moves to C3 (the minor third), E3 (the fifth), and G2 (the flat seven) for variety. That is the A natural minor scale's defining notes; you can think of it as the A minor pentatonic if you want.

Update the section:

```neume
section 'main' bars 0..16 voices [kick, hat, snare, bass]
```

Play it. You should hear a four-voice loop with bass holding down a riff under the drums. The bass repeats every bar; the drums repeat every bar; the whole thing loops every bar (and the section repeats it 16 times).

## Add a lens for groove

The pattern is solid but mechanical. Add a *humanize* lens to the bass to introduce some timing wobble:

```neume
voice bass on bass = "a2 ~ a2 ~ c3 ~ a2 ~ e3 ~ a2 ~ g2 ~ a2 ~" |> humanize(8, 4)
```

The `|>` operator pipes the pattern through the lens. `humanize(8, 4)` shifts every event's onset by up to 8 ticks (about 4 milliseconds at this tempo, well below the conscious threshold) and every event's velocity by up to 4 units. The lens is deterministic when you give it a seed (`humanize(8, 4, 42)` would repeat the same wobble every play); without a seed it varies each render.

You can chain lenses with another `|>`:

```neume
voice hat on drums = "hh*8" |> humanize(4, 3) |> swing(7, 16)
```

`swing(7, 16)` is the rominimal swing trick: it shifts the odd-index events on a 16-tick grid by 7 ticks, giving you a subtle shuffle without sounding shuffled.

Play it now. The track feels alive: the bass has tiny timing variations, the hats have a faint shuffle. The mechanical grid has receded into the background.

## Listen for the difference

Render the original (no lenses) version to a WAV and the humanised version to another WAV; play them back to back. The difference is small but the second version sounds like a record and the first sounds like a sequencer. That is what lenses are for.

```text
cargo run --release -p neume-cli -- play first_track.neu --render-to /tmp/with_lenses.wav --render-seconds 32
```

## The full program

```neume
@bpm 124
@key 'A minor'

bus drums : synth 'default' @ ch=10
bus bass  : synth 'bass'

voice kick  on drums = "bd ~ bd ~"
voice snare on drums = "~ sd ~ sd"
voice hat   on drums = "hh*8" |> humanize(4, 3) |> swing(7, 16)
voice bass  on bass  = "a2 ~ a2 ~ c3 ~ a2 ~ e3 ~ a2 ~ g2 ~ a2 ~" |> humanize(8, 4)

section 'main' bars 0..16 voices [kick, snare, hat, bass]
```

Eleven lines of actual code. The piece is a complete loop. From here you can:

- Add a clap on 2 and 4 (`voice clap on drums = "~ ~ cp ~ ~ ~ cp ~"`) to layer over the snare.
- Add a second section with different voicings and an extra rest, so the loop varies.
- Add a `bus pad : synth 'warm_pad'` and a chord-stack voice (the chapter on harmony in the microhouse tutorial covers this).
- Replace the `synth 'bass'` preset with `synth 'deep_bass'` (a Moog-ladder sub bass) or `synth 'reese_bass'` (the classic detuned reese).

## What to read next

- [Tutorial: building Microhouse in D Dorian](./03-microhouse/index.md) takes this skeleton up to a full 128-bar arrangement with mix and automation.
- [Reference: lenses](../reference/lenses.md) lists every built-in lens with signatures and behaviour.
- [Reference: built-in synth presets](../reference/synth-presets.md) lists every shipped preset.
- [How-to: apply lenses](../how-to/apply-lenses.md) covers the chain syntax in more depth.

## See also

- [Reference: composition operators](../reference/composition-operators.md)
- [Reference: mini-notation](../reference/mini-notation.md)
