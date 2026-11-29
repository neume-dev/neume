# Build and realize structure with a package

Use this guide when the material you mean is more specific than a list of
notes: a sonority, phrase route, ordered series, ratio lattice, cycle, or
ensemble role scheme. The package supplies that vocabulary; the language and
scheduler remain theory-neutral.

## Import only the vocabulary you intend to use

Start with the score below. I've given the tonal package the qualifier
`tonal`. The `exposing` clause lets us write `chord_symbol`, `plr`, and
`keyboard_voicing_plan` without repeating the qualifier.

```neume
{{#include ../../../examples/gis_walk.neu}}
```

This complete score is an executable workspace example. In its package-aware
portion:

- `chord_symbol` constructs typed tonal sonorities from lead-sheet notation;
- `plr` is a typed transform, so each `|>` checks its source and target sort;
- `keyboard_voicing_plan` combines the progression with a realization policy;
- `voice pads ... = keyboard_plan` refers to realized material instead of
  spelling four MIDI notes for every chord.

Keep the qualifier when two selected packages export the same local name.
Neume reports an exposed-name collision instead of choosing one package by
load order.

## Express constraints and preferences at the plan boundary

Pass hard limits and soft preferences to the package constructor. In the
example, `low` and `high` bound the instrument register, `voices` fixes the
cardinality, `texture` selects drop-2 candidates, `doubling` selects a tonal
doubling policy, and `maximum_candidates` bounds search.

These fields are not cosmetic playback settings. They become structural
policy and provenance in the realization result. Change them at the plan
binding rather than editing emitted notes. Package-specific reference pages
should say which fields are hard constraints, which are ranked preferences,
and which model assumptions they carry.

## Compile before auditioning

From the workspace root, validate the exact package selection, typed
transforms, realization, and ordinary schedule:

```bash
cargo run -p neume-cli -- parse examples/gis_walk.neu
```

Then render a bounded audition through the built-in synth:

```bash
cargo run -p neume-cli -- play examples/gis_walk.neu \
  --output /tmp/gis-walk.wav --seconds 12
```

The CLI is an application composition root: it installs bundled packages,
freezes the registry, runs structural realization, and only then calls the
generic event scheduler. A library embedding must assemble the same boundary
explicitly; `neume-dsl` does not silently install a musical tradition.

## Inspect why the result exists

Use source-level compilation for authoring errors. For a persisted realization
artifact, use the structural inspectors:

```bash
cargo run -p neume-cli -- inspect provenance result.json \
  --detail expanded
```

To answer one concrete question, supply the stable concrete entity:

```bash
cargo run -p neume-cli -- inspect provenance result.json \
  --entity 'entity1:CONCRETE_ID'
```

The expanded view follows the concrete entity through correspondence,
transform trace, selected policy, package version, and abstract source. Do not
infer this explanation from coincident pitch or timing.

## Anchor before re-realizing

Manual intervention belongs in the next realization request as a stable
entity/voice anchor. Keep the abstract structure and selected concrete result;
add the anchor to the affected region; then re-run realization for the
unfrozen material. Avoid replacing the plan with a copied MIDI stack: that
discards the relationship the optimizer must preserve.

The Rust carrier is `neume_realize::RealizationAnchor`. Composer-facing
audition and pinning controls are documented separately because they operate
on ranked candidates rather than source notation.

## Export concrete material

Once realization succeeds, export the concrete schedule like any other score:

```bash
cargo run -p neume-cli -- export \
  -i examples/gis_walk.neu \
  -o /tmp/gis-walk.mid \
  -f midi \
  --track-name pads
```

MIDI is a concrete output and cannot preserve the complete abstract package
model. Keep the `.neu` source and realization/provenance artifact as the
editable record.

## Related pages

- [Author an external musical package](./author-external-package.md)
- [Typed transform terms](../explanation/typed-transform-terms.md)
- [Realization: feasibility, preference, and materialization](../explanation/realization-boundary.md)
- [CLI reference](../reference/cli.md)
