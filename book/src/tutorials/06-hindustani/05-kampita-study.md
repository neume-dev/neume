# Place oscillation inside a phrase

The final chapter keeps a four-bar sentence intact while applying Neume's
registered `kampita` ornament model. The comparison matters more than the
label.

## Play and compare

```text
cargo run -p neume-cli -- play examples/book/hindustani/05-kampita-study.neu --audio-profile /path/to/studio.toml
```

Listen for the same Ni-Re-Ga entrance, upper Ni arrival, and final contraction
used earlier. Then make a scratch copy and temporarily remove:

```text
|> ornament(:kampita, depth=1, rate=4)
```

Replay. The phrase and cadence should remain recognizable; only the
pitch-bend motion changes.

```neume
{{#include ../../../../examples/book/hindustani/05-kampita-study.neu}}
```

## Understand the limited model

The ornament transform inserts oscillating pitch-bend events around host notes.
`depth=1` and `rate=4` are renderer parameters, not a transcription of a
performer's motion. The `soft_lead` preset has enough sustain for bends to be
audible, while moderate portamento connects note boundaries and the dark room
keeps the result from becoming brittle.

Do not equate this one algorithm with Hindustani gamaka. S. N. Ratanjankar's
["Gamakas in Hindusthani Music"](https://musicacademymadras.in/catalogue/files/journals/Vol.31_1960.PDF.pdf)
documents differences between broad theoretical classifications and
twentieth-century terminology. S. M. McIntosh's
[doctoral research record](https://openaccess.city.ac.uk/id/eprint/8265/)
also explains why the English category "ornamentation" is inadequate for
khayal's melodic activity. Motion can constitute the identity and connection
of tones rather than decorate already-complete notes.

## Make the model answer the phrase

Try `rate=3`, then `rate=6`, changing nothing else. Ask whether the motion
supports the long notes or merely calls attention to the synthesizer. Then
restore `rate=4` and lower the chamber send. These changes separate three
responsibilities:

- source degrees and rests determine phrase design;
- `ornament(:kampita, ...)` emits one explicit motion model;
- preset and send parameters determine how clearly that motion is heard.

The tutorial is successful when the phrase no longer sounds like a scale even
with the transform removed, and when you can explain why the transform is a transparent
software operation rather than a certificate of stylistic authenticity.

To verify all five examples:

```text
cargo test -p neume-dsl --test book_examples
```
