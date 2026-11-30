# 1. Route the kick

We'll eventually have three kinds of drum events. I want the kick
on a different synth from the hats and snare, and I want to be able
to hear what that change does without editing any timings. We can
do this with a *bus*, a named route to a particular destination.

## Establish the pulse

Let's use the kit from [the first track](../02-first-track.md) as a
point of comparison. Set the tempo to 122 BPM and save the following
as `microhouse.neu`. `bd*4` divides the bar into four attacks, so we'll
have a kick on every beat.

```neume
@bpm 122

percussion drums = kit :default
let kick_bar = "bd*4"
voice kick on drums = kick_bar |> repeat(4)
```

```console
neume play microhouse.neu --output kit-kick.wav --seconds 8
```

## Give the kick its own destination

Replace the kit declaration and the kick voice with these two lines.
Keep `kick_bar` where it is (between the bus and the voice).

```neume
bus kick_bus @ ch=11 : synth 'kick909_bus'
voice kick on kick_bus = kick_bar |> repeat(4)
```

The first line gives the route a channel and a synth preset. I've
picked channel 11 for the kick. The second line sends it the same
`kick_bar` we used above.

```console
neume play microhouse.neu --output bus-kick.wav --seconds 8
```

You should be able to count the same beats over both files. Now
listen to how long the low part of the sound lasts after each hit.
Any difference here comes from what receives the events. We'll put
the kit back in the next section and send it the hats.

[Kick checkpoint on GitHub](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/microhouse-01-kick.neu) ·
[Next, delay the offbeat hats](02-drums.md) ·
[Bus targets](../../reference/bus-targets.md)
