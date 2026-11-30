# 5. Take the drums out

We've arrived at the point where we can play the groove for four
bars. I'd like to hear it twice with four bars in between where
only the bass and pad are playing. This means the kick voice needs
to specify an interval of silence. It determines where the next
kick phrase starts.

## Put four bars of silence in the kick voice

Add a binding for the existing kick phrase. Then replace the kick voice.

```neume
let kick_phrase = kick_bar |> repeat(4)
voice kick on kick_bus = kick_phrase >> rest(4) >> kick_phrase
```

Our kick phrase already takes up four bars. Add `rest(4)` and the
sum is eight, so the second kick phrase starts at bar 8 (we count
from 0). A `~` would give one slot inside a quoted bar. Here we need
silence measured in bars so we can put it between two phrases.

Apply the same changes to the hats and snare.

```neume
let hats_phrase = hats_bar |> late_hats |> repeat(4)
let snare_phrase = snare_bar |> repeat(4)
voice hats on drums = hats_phrase >> rest(4) >> hats_phrase
voice snare on drums = snare_phrase >> rest(4) >> snare_phrase
```

In the middle four bars there will now be room to hear the chords
and bass. They still need events there, so play each of those
four-bar patterns three times.

```neume
voice sub on sub = (sub_a >> sub_a >> sub_a >> sub_b) |> repeat(3)
voice pad on keys = pad_plan |> repeat(3)
```

## Name the three parts

Add one `section` per four-bar span. We'll use these labels to find the
break when we play the arrangement in the TUI.

```neume
section 'groove' bars 0..4 voices all
section 'break' bars 4..8 voices all
section 'return' bars 8..12 voices all
```

A *section* gives us a name for a range of bars and the voices we
want to consider there. `4..8` gives us bars 4, 5, 6, and 7, and
`voices all` includes the bass and pad along with the three drum
voices. Thus we can select the break as a section and still trace
what we hear back to the individual voice expressions.

```console
neume play microhouse.neu --output arrangement.wav --seconds 25
```

Here's a way to check what the section labels do. Add a bar of
silence to the kick alone. The hats and snare return at bar 8, which
is still the beginning of `return`. The kick comes back a bar
later. Restore `rest(4)` to make the three voices enter together.

[Arrangement checkpoint on GitHub](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/microhouse-05-arrangement.neu) ·
[Next, mix the kit and add an echo](06-mixing.md) ·
[Arrangement and session playback](../../explanation/arrangement-vs-session.md)
