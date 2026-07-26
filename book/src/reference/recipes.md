# Recipe registries

A *recipe* is a named per-axis parameterisation. Nine axes are registered, one for each musical dimension neume factors:

| Axis | Module | What it parameterises |
| --- | --- | --- |
| `pitch` | [`pitch_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/pitch_recipes.rs) | Tuning system, mode, scale |
| `rhythm` | [`rhythm_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/rhythm_recipes.rs) | Meter, grouping discipline, accent discipline |
| `groove` | [`groove_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/groove_recipes.rs) | Swing, micro-timing, push-pull |
| `motif` | [`motif_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/motif_recipes.rs) | Transformation algebra (transposition, inversion, augmentation) |
| `form` | [`form_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/form_recipes.rs) | Long-form structure (rondo, sonata, microhouse arrangement, ...) |
| `control` | [`control_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/control_recipes.rs) | Surface mappings (controller layouts, sensor protocols) |
| `space` | [`space_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/space_recipes.rs) | Spatial encoding (stereo, ambisonic, multichannel) |
| `timbre` | [`timbre_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/timbre_recipes.rs) | Synthesis-method choice, spectral structure |
| `interaction` | [`interaction_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/interaction_recipes.rs) | Voice-leading discipline, coincidence policy |

A `theory AXIS : RECIPE_NAME` declaration binds the program to one recipe on one axis. A `genre` (a coherent multi-axis bundle of recipes) is a record over multiple axes; see [Reference: genres](./genres.md).

## Surface

```neume
theory pitch  : dorian
theory rhythm : four_on_floor
theory groove : romanian_microhouse_pocket
theory motif  : lewin_transformations
```

Recipe lookup happens at the semantic-check pass: an unknown recipe name is reported with a "available recipes on axis X: ..." diagnostic.

## CLI inspection

List every recipe registered on an axis:

```text
neume recipes pitch
neume recipes rhythm
neume recipes groove
```

Print a single recipe's parameters:

```text
neume recipes pitch dorian
neume recipes rhythm four_on_floor
```

## Recipe resolution and merge

The generic recipe registry resolves a genre key into a bundle and projects a
bundle back to its key. Its finite checker verifies
`project(lift(g)) = g` and that resolution commutes with the declared
default-mediated merge. These are section and merge-homomorphism laws, not by
themselves a Grothendieck fibration. See
[Recipe sections, projections, and realization lifts](../explanation/recipe-section-merge.md)
for the exact boundary and the stronger morphism-level abstraction in
`neume-cat`.

## Recipe sample (pitch axis)

A few of the pitch recipes shipped:

| Recipe | Tuning | Mode / scale |
| --- | --- | --- |
| `western_12tet` | 12-TET | Major (default) |
| `dorian` | 12-TET | D Dorian |
| `aeolian` | 12-TET | A natural minor |
| `phrygian` | 12-TET | E Phrygian |
| `mixolydian` | 12-TET | G Mixolydian |
| `lydian` | 12-TET | F Lydian |
| `locrian` | 12-TET | B Locrian |
| `harmonic_minor` | 12-TET | A harmonic minor |
| `melodic_minor` | 12-TET | A melodic minor |
| `pentatonic_minor` | 12-TET | A minor pentatonic |
| `pentatonic_major` | 12-TET | C major pentatonic |
| `blues_minor` | 12-TET | A minor blues |
| `sruti_22` | 22-shruti microtonal | Indian classical |
| `maqam_rast` | Arabic-maqam quartertonal | Rast |
| `bohlen_pierce` | Bohlen-Pierce (13-step) | Lambda |
| `pelog` | Gamelan pelog tuning | Pelog 5-tone |
| `slendro` | Gamelan slendro tuning | Slendro 5-tone |

The full list is in [`pitch_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/pitch_recipes.rs). The registry is keyed by name; user-defined recipes are added by `let theory_pitch_<name> = ...` in a module that exports `pitch_recipes`.

## See also

- [Reference: genres](./genres.md) for multi-axis bundles.
- [Recipe sections, projections, and realization lifts](../explanation/recipe-section-merge.md) for the checked laws and categorical migration.
- Implementation: [`crates/neume-genres/src/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-genres).
