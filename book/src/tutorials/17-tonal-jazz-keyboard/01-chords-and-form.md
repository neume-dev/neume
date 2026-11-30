# Write three chord changes

Let's play D, G, and C, one to a bar. Those are the roots of the
opening three chords of *Afterglow*. I'll write down a chord symbol
for each so we can keep the same changes while we write different
parts for the cadence.

```neume
use org.neume.tonal.western exposing [chord_symbol]

changes = [chord_symbol('Dm9'), chord_symbol('G13'), chord_symbol('Cmaj9')]
```

```sh
neume play examples/book/tonal-jazz-keyboard/01-three-changes.neu \
  --output cadence-roots.wav --seconds 7
```

I wrote the bass in the file as three one-note patterns. The
`roots` binding puts them in order, with one bar for each root. The
`changes` binding gives us a progression, i.e. an ordered sequence
of chord symbols. Try imagining G before D here. The symbols would
describe the same three harmonies, but G would now
lead into D. We'll use their original order when we select notes for
the keyboard.

[Next, choose voicings across the cadence](02-global-voicing.md)
