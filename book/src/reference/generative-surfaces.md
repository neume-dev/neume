# Generative music surfaces

This page lists the executable DSL surfaces used by the tradition tutorials.
It is reference material: signatures, defaults, registry boundaries, and
output behavior.

## Cycle and onset generation

| Surface | Signature | Registry or carrier | Result |
| --- | --- | --- | --- |
| punctuation | `punctuate(:name, strength?)` | `PUNCTUATIONS` | stroke-labelled `Pattern<MidiEvent>` |
| Euclidean rhythm | `euclid(k, n, rot?, note?, vel?)` | `OnsetSet<n>` realization | maximally even cyclic onset pattern |
| onset mask | `onsets(mask, note?, vel?)` | bit mask with `N <= 64` | cyclic onset pattern |

`strength` defaults to `1.0`. Euclidean `rot` defaults to `0`. Optional note
and velocity values use the registered lens defaults when omitted.

Punctuation names used by the tutorials include:

| Name | Intended model |
| --- | --- |
| `theka_teental` | sixteen-matra teental stroke cycle with khali substitution |
| `colotomy_gendhing` | multi-level colotomic cycle |
| `son_clave_3_2` | 3-2 son-clave timeline |
| `son_clave_2_3` | 2-3 son-clave timeline |
| `usul_aksak_9_8` | named nine-eighth punctuation |

## Complementary roles

```text
role(:scheme, :role)
```

The scheduler resolves `scheme` in the role-scheme registry and compiles the
selected role into the existing interlock lens. Schemes used by the book:

| Scheme | Roles |
| --- | --- |
| `kotekan_polos_sangsih` | `polos`, `sangsih` |

Each output is a projection of the same input pattern. Combining all roles
reconstructs the scheme's occupied phase set when the scheme is complete.

## Density and irama

| Surface | Signature | Behavior |
| --- | --- | --- |
| laya | `laya(numerator, denominator)` | exact rational density action |
| irama | `irama(level)` | registry-backed density level |

Both operate through the existing timing and pattern-lens machinery. The
cycle anchor remains fixed while event density changes.

## Modal frames

| Surface | Signature | Behavior |
| --- | --- | --- |
| quantization | `quantize(:frame)` | maps pitches to the nearest directed frame degree |
| directed walk | `mode_walk(:frame, step?, seed?)` | seeded traversal of ascent/descent carriers |

`step` defaults to `1`. A missing explicit seed is derived from the
composition seed path.

Frame names used by the book:

| Frame | Tuning key | Structural vocabulary represented |
| --- | --- | --- |
| `rast` | `maqam_24edo` | tonic, shahed, ghammaz, named ajnas |
| `yaman` | `sruti_22` | ascent, descent, vadi, samvadi, characteristic motion |

The tuning key is a realization strategy, not a statement that performance
practice uses an equal division.

## Ornament realization

```text
ornament(:family, [tuning?], positional..., keyword...)
```

Built-in families:

| Family | Main parameters | Output |
| --- | --- | --- |
| `kampita` | `depth`, `rate`, `bend_range` | host note plus sampled pitch-bend curve |
| `jaru` | `depth`, `steps`, `bend_range` | directed glide into host |
| `meend` | `depth`, `steps`, `bend_range` | directed glide away from host |
| `murki` | `depth` | fast three-note cluster |
| `kan` | `depth`, `fraction` | grace touch into host |
| `trill` | `depth`, `repeats` | host and upper-neighbor alternation |
| `turn` | `depth` | upper, host, lower, host |
| `mordent` | `depth` | host, lower, host |
| `sigimsae` | family-specific bend parameters | vibration and release slide |
| `ma` | duration parameters | shortened host and timed silence |

The scheduler stores generated pitch bends separately from notes and
interleaves both streams at launch and output boundaries.

## Stochastic carrier walks

```text
walk name over :recipe
    from start
    step { value:weight, ... }
    [bounds lower..upper reflect|clamp]
    every numerator/denominator
```

The walk resolves a typed GIS or groupoid recipe, builds an exact finite
`Mass`, and produces a reproducible trajectory from the composition seed
path.

Supported tutorial-facing carrier shapes:

- scalar EDO pitch recipes;
- coordinate lists for free-abelian just-intonation recipes;
- PLR triads through the PLR groupoid.

Coordinate-valued free-abelian walks do not accept scalar bounds.

## Constraint search and refinement

| Surface | Purpose |
| --- | --- |
| `solve ...` | materialize a finite-domain score CSP |
| `minimize ... using ...` | select an objective optimizer |
| `solve_chain(...)` | refine a skeleton through registered hierarchical stages |
| `solve live horizon ...` | register an anytime stream for live scheduling |

Search-plan names resolve through the genre plan registry. The runtime keeps
the frozen prefix immutable while background workers improve the future
horizon.

## Inspection

Use the CLI registry surfaces:

```text
neume recipes --axis modal-frames list
neume recipes --axis groove list
neume genres punctuations list
neume genres role-schemes list
```

Use `neume inspect FILE.neu` to see the scheduled result of a complete
program.

## Implementation boundaries

| Layer | Primary modules |
| --- | --- |
| algebra and laws | `neume-cat::instances`, `neume-cat::theories` |
| tradition data | `neume-genres` |
| generic transformations | `neume-lens` |
| recipe bridges | `neume-recipe` |
| syntax and scheduling | `neume-dsl` |
| streaming and live control | `neume-rt`, `neume-live`, `neume-tui` |
| search | `neume-solve` |

See [Representing musical traditions](../explanation/representing-traditions.md)
for the rationale behind these boundaries.
