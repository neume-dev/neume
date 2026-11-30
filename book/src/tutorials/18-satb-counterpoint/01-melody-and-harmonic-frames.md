# Write two harmonic frames

Start with a soprano that moves from C5 to D5. I want to hear C major
under the first note and G7 under the second. We can list the pitch
classes of those chords now and decide which voice sings which class
later. In the package, a *harmonic frame* gives us the pitch classes
available at one position.

```neume
use org.neume.traditions.counterpoint exposing [frame]

frames = [frame([0, 4, 7]), frame([2, 5, 7, 11])]
voice soprano on lead = "72 74"
```

At the first position, `0`, `4`, and `7` stand for C, E, and G. Read
the second frame the same way and you get D, F, G, and B, the classes
we want for G7. Note that the soprano starts on `72` and the frame
lists `0`. We need the octave to sing the line, but C belongs to the
frame in any octave.

```sh
neume play examples/book/satb-counterpoint/01-two-harmonic-frames.neu \
  --output canticle-soprano.wav --seconds 4
```

You'll hear the soprano rise by a whole step, with no voices under it
yet. On the next page we'll write a bass that moves the other way.
[Next, add a bass and anchor both lines](02-anchors-and-rules.md)
