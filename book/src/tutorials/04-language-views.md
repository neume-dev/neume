# Translate one phrase to another language

Suppose you send someone a four-note phrase. Is it a score
for them to play once, or an instruction to repeat the same
four notes every cycle? Those are two ways to use the same
source. We'll ask Neume for both and see what we get back.
Save this as `motif.neu`.

```neume
@bpm 120
voice lead on synth = "c4 e4 g4 b4"
```

## Choose the boundary for the phrase

Ask for SuperCollider without specifying what the result should
represent.

```sh
neume convert --from neume --to supercollider motif.neu
```

Neume reports that more than one route applies. A *semantic
capability* names the kind of thing you want to carry over. I
want a finite sequence of onsets for the SuperCollider example,
so I'll choose the `score` capability.

```sh
neume convert --from neume --to supercollider \
  --capability score motif.neu --output motif.scd
```

For Tidal, let's give those four notes to a stream as a repeating
`pattern`. Use the same file.

```sh
neume convert --from neume --to tidal \
  --capability pattern motif.neu --output motif.hs
```

Read them side by side. The `.scd` file schedules individual
events. In the `.hs` file the notes are in a named pattern
connected to a stream. We only had to tell Neume how we intend
to use the result.

## Take one operation with you

We've used `|>` to pass a phrase to an operation. Append
`|> rev` to the voice. Now B comes first. Suppose I want the
person reading the result to be able to reverse a different
phrase using that same operation. I can choose `transform` so
they get the operation itself.

```sh
neume convert --from neume --to tidal \
  --capability transform motif.neu --output operation.hs
```

Find `rev` in `operation.hs`. If you replace the notes at its
input, it can do the same thing to those notes. Now imagine
translating the reversed phrase as a finite score. In that
case, the resulting notes and times are all the player needs.
The command was useful to us when we wrote the source, but
the player can read the notes in the order we chose.

You can also specify capabilities for a tuning table or an
authored harmony. If you want to play the result in another
application, try the host guides.
[Foreign-language routes](../reference/foreign-languages.md) ·
[Use SuperCollider](../how-to/use-supercollider.md) ·
[Connect a host or device](../reference/integration-contracts.md)

[Hear and compose around an oriented rhythmic cycle](09-son-clave/index.md).
