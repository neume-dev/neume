# Write idiomatic `.neu` source

Use this guide while authoring or refactoring a composition. It shows the
canonical forms for avoiding repetitive routing, hard-to-count multi-bar
strings, duplicated stochastic seeds, and explicit transform plumbing.

These are the intended source forms. For the meaning of each form, use
[Reference: declarations](../reference/declarations.md) and
[Reference: expressions](../reference/expressions.md). For the design behind
the surface, read
[Ergonomic syntax and explicit core](../explanation/ergonomic-surface.md).

## Inspect before changing

Run the linter without mutation:

```text
neume lint piece.neu
```

Review every diagnostic. The linter can identify mechanically redundant
forms, but it cannot decide whether a literal event list should have been a
named punctuation or whether four independently authored voices are really
one complementary role family.

When the composition uses a registry-backed abstraction, preserve it.
Concise source should shorten the wiring, not replace `punctuation`,
`mode_walk`, or a role scheme with expanded notes.

## Choose typed built-in targets

For a pitched built-in target:

```neume
instrument pad = synth :warm_pad
```

For an unpitched target:

```neume
percussion drums = kit :default
```

Keep an explicit `bus` for external MIDI, OSC, audio, devices, plugins,
manual channel attributes, and projection buses. Do not rewrite this:

```neume
bus hardware : midi 'IAC Driver Bus 1'
```

If exactly one voice needs a built-in target and nothing routes or maps
parameters to it, inline it:

```neume
voice guide with synth :pluck = "c4 e4 g4 c5"
```

## Make bars visible

Turn one multi-bar literal into a `pattern` block with one mini string per
bar:

```neume
voice phrase on lead = pattern [
  "c4 d4 e4 g4"
  "g4 f4 d4 c4"
]
```

Do not split a single bar merely to wrap a long line. A `pattern` block gives
each string bar semantics; it is not general string continuation.

## Name musical generators directly

Replace an empty source piped into a pattern-generating transform:

```neume
voice clave on drums = punctuation(:son_clave_3_2)
```

For a hand-authored phase set, prefer one-based positions over a Boolean
string:

```neume
voice guide on drums =
  hits([1, 5, 9, 13], pitch=:bd, velocity=88, steps=16)
```

Keep a Boolean `onsets` mask when the mask itself is imported data or the
object of an algorithm. The ergonomic form should reveal intent, not erase
the data representation you are studying.

## Use named arguments

Name numeric arguments whose positions are easy to confuse:

```neume
let dense = source |> laya(numerator=3, denominator=2)
voice pulse on drums =
  punctuation(:usul_aksak_9_8, strength=0.74)
```

Short, conventional transformations such as `swing(7, 16)` may remain
positional. The formatter does not rename arguments that have no stable
semantic name.

## Use the active frame

When a phrase is intentionally frame-relative, declare the frame and write
degrees:

```neume
@root 'C'
@scale :rast
@tuning :maqam_24edo

voice answer with synth :pluck = "^1 ^2 ^3 ^4 ^5 ^4 ^3 ^1"
```

Keep scientific pitches or numeric MIDI values when absolute pitch is the
point. Do not mechanically turn every number into a degree.

If a pitched voice already uses the active frame, remove a trailing
`quantize` that merely repeats the same frame choice. Retain explicit
quantization when converting absolute or foreign material at a deliberate
boundary.

## Consolidate complementary roles

Replace repeated role pipelines over one source:

```neume
voices from figure using roles :kotekan_polos_sangsih
  role :polos as polos_part on polos
  role :sangsih as sangsih_part on sangsih
```

This keeps the registered scheme visible and evaluates `figure` once. Do not
use the family form for voices that only happen to sound together; they must
be projections of one registered role scheme.

## Centralize reproducibility

Set one root seed:

```neume
@seed 19

voice walk on oud = mode_walk(:rast, steps=16, step=1)
```

Child operations derive stable streams from the root and their composition
paths. Keep a local `seed=` only when the independent stream is intentional.
Moving a stochastic expression can change its path-derived stream; pin it
locally when refactoring must preserve that exact sequence.

## Preview automatic fixes

Print safe rewrites without touching the file:

```text
neume lint --fix piece.neu
```

If the result is correct, apply it:

```text
neume lint --fix --write piece.neu
neume fmt --write piece.neu
```

Then validate both the surface program and its lowering:

```text
neume parse piece.neu
neume expand piece.neu
```

`expand` should contain ordinary buses, voices, and role transforms corresponding
to the concise source. It is a diagnostic view; do not copy the expansion
back over the authored file.

## Verify behavior

Run the same export or render you use for the composition and compare:

```text
neume export -i piece.neu -o /tmp/piece.mid -f midi
```

Check event count, duration, target assignment, tuning, and deterministic
output. For culturally named material, also confirm that registry names and
role names survived the rewrite. A smaller file is only an improvement if it
preserves the musical relationships the original expressed.
