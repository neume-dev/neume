# Build and realize structure with a package

Suppose you've written a chord progression and want a keyboard part
that keeps each line within an instrument's register. A *realization*
chooses concrete events from the possibilities admitted by the
progression and a policy. I'll use the tonal package because we can
change just the register and compare the two results.

## Import only the vocabulary you intend to use

Open `examples/gis_walk.neu` in the checkout. Here are the import and
two of the chord expressions from its plan.

```neume
use org.neume.tonal.western as tonal exposing [chord_symbol, plr, keyboard_voicing_plan]

first = chord_symbol('C')
second = first |> plr(generator=:parallel, spelling=:flats)
```

`chord_symbol` gives the plan a sonority. `plr` maps that sonority
to another one. The `exposing` list lets us call the operations
without `tonal` in front of them. If two packages expose the same name,
keep the qualifiers at their call sites.

## Express constraints and preferences at the plan boundary

Find `keyboard_plan` in the example. `low=48` and `high=84` bound
the register. `voices=4` asks for four notes and `texture=:drop2`
selects the candidate voicing family. Try changing `high` to `76`.
The chords you supplied are the same. What changes is the set of
permitted voicings.

## Compile before auditioning

Run these from the checkout, first on the original and then on your
edited copy.

```console
neume parse examples/gis_walk.neu
neume play examples/gis_walk.neu --output /tmp/gis-walk.wav --seconds 12
```

If the first command rejects your change, read the diagnostic for the
policy or candidate limit that excluded the requested voicing. If
both runs succeed, listen to the pad and compare its upper note. The
standard CLI supplies the bundled packages. From a Rust embedding,
register the packages before compiling the program.
[Package activation](../reference/package-activation.md)

## Inspect why the result exists

Ask which operation supplied the plan in the source.

```console
neume inspect source-provenance examples/gis_walk.neu --binding keyboard_plan
```

For an already saved realization artifact, follow an entity into the
policy and source that produced it.

```console
neume inspect provenance result.json --detail expanded
neume inspect provenance result.json --entity entity1:CONCRETE_ID
```

## Anchor before re-realizing

If a voicing sounds right in one place and you want to revise the rest,
give the next realization request a `neume_realize::RealizationAnchor`
for the entity and voice you want to keep. The solver can then choose
the other notes around it. [The realization boundary](../explanation/realization-boundary.md)

## Export concrete material

```console
neume export -i examples/gis_walk.neu -o /tmp/gis-walk.mid -f midi --track-name pads
```

Keep the source beside the MIDI. The MIDI gives you the chosen notes
and their timing. The source gives you the progression and policy
if you want to realize it again.

[Author an external musical package](author-external-package.md) ·
[Typed transform terms](../explanation/typed-transform-terms.md)
