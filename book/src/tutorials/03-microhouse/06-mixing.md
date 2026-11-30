# 6. Mix the kit and add an echo

I'm going to make two changes to the sound of the arrangement.
The first is to turn the kit down relative to the kick. Since we
put the kick on its own bus, we can do this by making a *submix*
of the two voices still on the kit. The second is to make the
pad repeat quietly behind itself.

## Turn the kit down together

Add this declaration after the voices. You can leave the sections where
they are.

```neume
group kit_mix submix { hats snare } volume -8 pan 0.0
```

I've put `hats` and `snare` in the group and set its gain to −8 dB.
`pan 0.0` puts the result in the center. Because we're changing a
shared level, the balance between the hats and snare is the same
on either side of the break.

```console
neume play microhouse.neu --output quieter-kit.wav --seconds 25
```

Compare the second beat of bar 0 in the two files. You should hear
the snare recede. The kick on the beat is a point of comparison
because it goes through the other bus.

## Give the pad an echo

A *send* lets an effect take a copy of the signal from a voice.
I'd like some of the pad to go through a delay while we continue
to hear the original. Declare the delay and give it a route from
`pad`.

```neume
send slap : delay time=0.369 feedback=0.30 mix=1.0
send pad -> slap amount=-12
```

I chose `time=0.369` to put the first echo about a dotted eighth
after the original. At 122 BPM a quarter note is 60/122 seconds.
We want three quarters of that, or about 0.369 seconds. With
`mix=1.0` the return consists of the delayed signal.

```console
neume play microhouse.neu --output mix.wav --seconds 25
```

If you have trouble picking out the echo, try `amount=-6`. This
sends more of the pad to the delay. You can return the effect to
its original level without altering where the echoes fall.

[Mix checkpoint on GitHub](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/microhouse-06-mix.neu) ·
[Next, play and export the arrangement](07-performing.md) ·
[Effect chains](../../how-to/write-effect-chain.md)
