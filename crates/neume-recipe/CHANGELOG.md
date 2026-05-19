# Changelog

## Unreleased — Phase 4 slice 6

### Added

- `AxisBridge` enum: `Identity { axis }` | `Bridge { axis, src_recipe, dst_recipe, bridge }` | `Missing { axis, src_recipe, dst_recipe }`. Surfaces the per-axis translation a cross-recipe pushout requires.
- `NeumeAxisBridges { pitch, rhythm, space }` aggregate carrying one `AxisBridge` per wired axis, with `is_identity()`, `is_exact()`, `total_complement()`. `total_complement()` returns `usize::MAX` when any axis is `Missing` — a sentinel forcing the caller to either install a bridge or accept the gap explicitly.
- `NeumeGenreFibration::axis_bridges(src, dst, &registry) -> NeumeAxisBridges` computing the per-axis bridges needed to translate `src`'s content into the lex-max winner's recipe.
- 5 integration tests covering the 5 categorical cases: identity (recipes agree), exact bridge (12→24 doubling), lossy bridge (19→12 rounding), missing bridge (19↔24 unregistered), and `None`-as-identity (unconstrained axes).

### Mathematical notes

- The fibration pushout chooses a winner (lex-max) without invoking any bridge — that selection is a *categorical* operation on Genre. The bridge is the *content translation* needed to migrate the loser's data into the winner's recipe; `axis_bridges` surfaces exactly that translation. This separation matches the standard fibration-with-cleavage construction: lift is the categorical lift; the bridges are the cartesian-lift witnesses for the morphisms the pushout introduces.
- The `Missing` variant is mathematically meaningful: it documents that the fibration is *not connected* between two specific recipes. Without `Missing`, a consumer could silently apply a degenerate identity bridge and lose information without diagnostics. The `usize::MAX` sentinel forces explicit handling.

### Test totals after slice 6

- 37 unit tests + 5 integration tests = **42 total** in `neume-recipe`, all passing.
- Workspace total: **1,828 tests passing, 0 failed.**

### Pending in subsequent slices

- Wire `panproto_lens::Lens` adapter: wrap a `RecipeBridge` as a true `panproto-lens` lens with a panproto Schema for source/target so the GetPut/PutGet checker (`crates/neume-dsl/src/lens_laws.rs:36`) can certify it directly.
- Remaining 6 axes wired into `NeumeBundle` (form, motif, interaction, timbre, control, groove) and their per-axis bridge registries.
- Deletion of `crates/neume-features/src/core.rs` passive enums and replacement of `PitchFeatures`/`RhythmFeatures`/etc. with `AxisFeatures<dyn DynTrait>`.

## Phase 4 slice 5

### Added

- `bridge::RecipeBridge` — a typed cross-recipe translation pair `(forward, backward)` between two `Arc<dyn DynGis>` domains, with an explicit *complement* (source elements on which the round-trip is not faithful, in the Foster-Pierce lens sense).
- `bridge::check_round_trip` (forward → backward = id off-complement) and `bridge::check_dual_round_trip` (backward → forward = id on the forward-image).
- Four bundled bridges:
  - `twelve_to_twenty_four_edo`: **exact** (empty complement) via `x ↦ 2x mod 24`. Both round-trip laws hold universally on the 12-element source carrier.
  - `twenty_four_edo_to_twelve_tet`: **lossy** with empirically-computed complement of exactly the **12 odd 24-EDO classes** (i.e. the quarter-tones not present in 12-TET).
  - `twelve_to_nineteen_edo` + `nineteen_edo_to_twelve_tet`: **lossy** in both directions via nearest-degree rounding; complements are non-empty and empirically computed.
- `bridge::BridgeRegistry` keyed by `(src_recipe, tgt_recipe)` name pair; `default_registry()` returns the four bundled bridges.
- Composition test: `12tet → 24edo → 12tet` round-trips faithfully on every 12-TET source (the forward image lies in the even sublattice of 24-EDO where the lossy halving inverse is exact).

### Test totals after slice 5

- 32 unit tests + 5 integration tests = **37 total** in `neume-recipe`, all passing.
- Workspace total: **1,823 tests passing, 0 failed.**

### Mathematical notes

- The complement on a lossy bridge is *computed* by enumeration, not asserted: for each source element we check whether `backward(forward(x)) = x` and add `x` to the complement only when it fails. This is the categorical definition of complement and produces a falsifiable invariant rather than a developer's guess. The `24edo → 12tet` complement having exactly 12 elements (the odd classes) is the natural consequence of halving — and the test pins this exact size as a mathematical invariant.
- The composition test exploits that exact and lossy bridges *compose*: an exact embedding followed by its lossy inverse is the identity on the embedding's image. This is the put-then-get law in the Foster-Pierce calculus.

### Pending in subsequent slices

- Wire the bridge registry into `NeumeGenreFibration::pushout_bundle` so cross-recipe Genre compositions explicitly invoke the registered bridge with its complement, surfacing approximation losses to the caller.
- `panproto_lens::Lens` adapter: wrap a `RecipeBridge` as a true `panproto-lens` lens with a panproto Schema for source/target so the lens-law checker (`crates/neume-dsl/src/lens_laws.rs:36`) can certify it directly.
- Remaining 6 axes wired into `NeumeBundle` (form, motif, interaction, timbre, control, groove) and their per-axis bridge registries.
- Deletion of `crates/neume-features/src/core.rs` passive enums.

## Phase 4 slice 4

### Added

- `instances::neume_genre_fibration::NeumeGenreFibration` — the *multi-axis* concrete neume fibration. `Genre = NeumeGenre { pitch: Option<String>, rhythm: Option<String>, space: Option<String> }`; `Bundle = NeumeBundle { genre, pitch: Option<Arc<dyn DynGis>>, rhythm: Option<Arc<dyn DynCyclicTower>>, space: Option<Arc<dyn DynAbelianGroup>> }`.
- Per-axis recipe registries:
  - **pitch** (4): `twelve_tet`, `nineteen_edo`, `twenty_two_edo`, `twenty_four_edo` → `PitchClassN<N>`/`Zn<N>` instances.
  - **rhythm** (4): `teental` (Z16→Z4), `jhaptaal` (Z10→Z5), `gamelan_kenong` (Z32→Z8), `common_4_4` (Z48→Z4) → `CyclicTower2<M,N>` instances.
  - **space** (2): `ji_3_limit` (rank-2 free abelian), `ji_5_limit` (rank-3 free abelian) → `FreeAbelian<RANK>` instances.
- Componentwise `Option`-pushout (`None` is the two-sided identity) and componentwise lift; each axis is independently a fibration in the `StringModulusFibration` style. The product fibration `colimit_preservation` holds because the per-axis lifts are independent.
- Certification: `check_fibration_model` on the full 75-Genre carrier (5 × 5 × 3 = 75 Genres ⇒ **5,625 colimit_preservation triples + 75 round_trip assignments**, all zero violations).
- Per-axis behavioural tests confirming each resolved `Arc<dyn DynTrait>` is mathematically functional (not just a named placeholder): pitch GIS round-trip per recipe, rhythm tower period/depth checks per recipe, space free-abelian generator round-trip per recipe.

### Test totals after slice 4

- 25 unit tests + 5 integration tests = **30 total** in `neume-recipe`, all passing.
- Workspace still builds clean.

### Pending in subsequent slices

- Remaining 6 axes wired into `NeumeBundle`: form, motif, interaction, timbre, control, groove. Each needs at least 2 distinct neume-cat instances to make its per-axis pushout non-trivial.
- Adapters for the remaining higher-kinded neume-cat traits (`DynFunctor`, `DynMonad`, `DynComonad`, `DynApplicative`, `DynCoalgebra`) once they appear as bundle fields.
- Deletion of `crates/neume-features/src/core.rs` passive enums and replacement of `PitchFeatures`/`RhythmFeatures`/etc. with `AxisFeatures<dyn DynTrait>`.
- Cross-recipe bridge synthesis via `Bridge::from_lens` registered in the panproto-vcs lens registry.

## Phase 4 slice 3

### Added

- `dyn_traits::DynCyclicTower` + `CyclicTowerAdapter` — object-safe adapter over `neume-cat::CyclicTower`. Pass-through `depth`/`period`/`project`; certified on `CyclicTower2<24, 8>`.
- `dyn_traits::DynAbelianGroup` + `AbelianGroupAdapter` — object-safe adapter over `neume-cat::AbelianGroup`, erasing the group carrier to `ModelValue` via `Group::to_value`/`from_value`. Exposes `identity`, `op`, `inverse`, `generators`. Certified on `FreeAbelian<3>`.
- `dyn_traits::DynOperad` + `OperadAdapter` — object-safe adapter over `neume-cat::Operad`, erasing `Op` to `ModelValue` via `ValueRoundTrip`. Certified on `TemporalMedia`: `compose(Seq(Hole, Hole), [LeafA, LeafB]) = Seq(LeafA, LeafB)` (normalised) with arity 0.
- `dyn_traits::DynGroupoid` + `GroupoidAdapter` — object-safe adapter over `neume-cat::Groupoid`, erasing both `Obj` and `Mor` via `GroupoidValueRoundTrip`. Certified on `IndiscreteGroupoid<4>`: source/target round-trip, inverse swaps endpoints, `compose(f, inverse(f)) = id(src(f))`.
- `instances::pitch_axis_fibration::PitchAxisFibration` — the first *concrete neume* fibration. Genre = recipe name; Bundle = `PitchAxisBundle { name, pitch: Arc<dyn DynGis> }`. 4 registered recipes (`twelve_tet`, `nineteen_edo`, `twenty_two_edo`, `twenty_four_edo`) each resolving to a real `PitchClassN<N>` / `Zn<N>` instance via `GisAdapter`. Pushout = lex-max on names; bundle pushout = `lift ∘ pushout_genre`. Certified via `check_fibration_model` on the full 4 × 4 grid (16 colimit_preservation triples + 4 round_trip assignments + 4 DynGis round-trips on the resolved instances).

### Test totals after slice 3

- 18 unit tests + 4 integration tests = 22 total in `neume-recipe`, all passing.
- Workspace still builds clean.

### Pending in subsequent slices

- Adapters for the remaining neume-cat traits (`DynFunctor`, `DynMonad`, `DynComonad`, `DynApplicative`, `DynCoalgebra`, `DynLattice` — though `DynAbelianGroup` already covers the lattice case) wherever they appear as bundle fields.
- Multi-axis `NeumeGenreBundle` carrying `Arc<dyn DynTrait>` for every neume axis (pitch + rhythm + form + motif + interaction + timbre + space + control + groove) and the corresponding `NeumeGenreFibration` instance.
- Deletion of `crates/neume-features/src/core.rs` passive enums and replacement of `PitchFeatures`/`RhythmFeatures`/etc. with `AxisFeatures<dyn DynTrait>`.
- Cross-recipe bridge synthesis via `Bridge::from_lens` registered in the panproto-vcs lens registry.

## Phase 4 slice 2

### Added

- `dyn_traits::DynGis` object-safe adapter trait over `neume-cat::Gis`. Methods: `name`, `interval(&ModelValue, &ModelValue)`, `translate(&ModelValue, &ModelValue)`, `carrier()`, `group_carrier()`. All associated types erased to `panproto_gat::ModelValue`; the trait is `dyn`-compatible so bundle fields can hold `Arc<dyn DynGis>`.
- `dyn_traits::GisAdapter<X, G>` wrapper struct bridging a generic `Gis<G=G>` impl into `DynGis` via `ValueRoundTrip` conversion at the boundary.
- 3 unit tests certifying the adapter on 12-TET (144 round-trips in each direction) and 22-shruti (spot-check), confirming `translate(a, interval(a, b)) = b` and `interval(a, translate(a, g)) = g` survive the `ModelValue` erasure.

### Test totals after slice 2

- 13 tests in `neume-recipe`: 10 unit (3 in dyn_traits, 4 in instances, 1 each in theories/fibration + identity_fibration shape + string_modulus extras), 3 integration (3 `check_fibration_model` certifications).
- Workspace still builds clean.

### Pending in subsequent slices

- `DynOperad`, `DynCyclicTower`, `DynLattice`, `DynGroupoid` adapters following the same pattern as `DynGis` (one per neume-cat behavioural trait that appears in bundle fields).
- Concrete neume-Genre `Bundle` carrying `Arc<dyn DynTrait>` per axis, plus the `NeumeGenreFibration` impl wiring lift/project/pushout against the existing `neume_genres::Genre` and the bundled neume-cat instances.
- Deletion of `crates/neume-features/src/core.rs` passive enums and replacement of `PitchFeatures` etc. with `AxisFeatures<dyn DynTrait>`.
- Cross-recipe bridge synthesis via `Bridge::from_lens` registered in the panproto-vcs lens registry.

## Phase 4 slice 1

### Added

- New crate `neume-recipe`.
- `theories::fibration::theory()` returning the canonical Grothendieck-fibration `panproto_gat::Theory` with two sorts (`Genre`, `Bundle`), four operations (`lift`, `project`, `pushout`, `pushout_bundle`), and two axioms (`round_trip`, `colimit_preservation`).
- `laws::FibrationValueRoundTrip` trait + `check_fibration_model` bridge invoking `panproto_gat::check_model_with_options` with unbounded enumeration.
- `instances::identity_fibration::IdentityFibration` — `Genre = Bundle = i64`, `lift = project = id`, both pushouts `max`. Smallest mathematically-correct fibration witness.
- `instances::string_modulus::StringModulusFibration` — `Genre = RecipeName`, `Bundle = (RecipeName, Modulus)` with `pushout_bundle = lift ∘ pushout_genre` (forced by `colimit_preservation`).
- 7 unit tests + 3 integration tests; all pass with zero violations on full carriers (`IdentityFibration` over `[-5..=5]`: 121 round_trip + 1331 colimit_preservation assignments; `StringModulusFibration` over 4 registered recipes: 16 round_trip + 64 colimit_preservation).

### Pending in subsequent Phase 4 slices

- `DynGis`, `DynOperad`, `DynCyclicTower`, ... object-safe adapter traits over `neume-cat` traits so the bundle's `Arc<dyn ...>` fields are well-defined.
- Concrete neume-Genre fibration: `Genre = neume_genres::Genre`, `Bundle = ResolvedAxisBundle` with one `Arc<dyn DynTrait>` per axis.
- Deletion of `crates/neume-features/src/core.rs` passive enums (Cardinality, Algebra, Action, Metric, Order) and replacement of `PitchFeatures` etc. with `AxisFeatures<dyn DynTrait>`.
- Wiring of existing `pitch_recipes`/`rhythm_recipes`/... entries to `neume-cat::instances` (e.g. `sruti_22 ↦ NShruti<22>`, `twelve_tet ↦ TwelveTet`, ...).
- Cross-recipe bridge registration via `Bridge::from_lens` into a panproto-vcs lens registry.
