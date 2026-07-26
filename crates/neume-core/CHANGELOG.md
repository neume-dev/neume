# Changelog

## Unreleased — Phase 2

### Added

- `Event` trait (`crates/neume-core/src/event.rs`): the abstract algebraic spine for any musical event. Requires `start_tick`, `duration_ticks`, `shift`, and `event_sort_name` for panproto-schema interop.
- `MidiEvent` struct: the canonical MIDI realisation of `Event`, retaining the previously-monomorphic fields (pitch/velocity/channel) and validated `new` constructor.

### Changed

- `Pattern`, `Voice`, `Section`, `Composition`, `Album` are now generic over `E: Event`. The downstream MIDI specialisation is `Pattern<MidiEvent>` etc.; there is no `pub type Pattern = Pattern<MidiEvent>` alias (per the no-shims workspace rule).
- MIDI-specific operations (`transpose`, `with_channel`, `events_in`) moved to inherent methods on `Pattern<MidiEvent>`; generic timing operations (`shift`, `merge`, `strip`, `filter`, `map`, `repeat`) live on `Pattern<E>` for any event type.
- `events_in` (the loop-unroll variant) requires MIDI fields and is therefore on the `Pattern<MidiEvent>` specialisation; future per-event-type loop helpers would live on their own specialisations.
- `serde(bound)` attributes added to every generic struct's derive so derived `Serialize`/`Deserialize` use the `Event` trait's serde requirements rather than synthesising bounds.

### Removed

- The monomorphic `Event` struct — now superseded by the `MidiEvent` struct + `Event` trait.

### Downstream lockstep updates (no shims, per R4)

- `neume-pattern-transform` (12 files): every transform function signature updated to `&Pattern<MidiEvent>` / `Pattern<MidiEvent>`.
- `neume-output` (5 files): MIDI/Lilypond/MusicXML/RPP writers updated.
- `neume-rt` (2 files): scheduler and engine updated.
- `neume-live` (5 files): clip/launcher/session/runtime/track updated.
- `neume-dsl` (2 files): mini-notation parser and schedule materialiser updated.
- `neume-genres`, `neume-cli`, `neume-tui`: call-sites updated.
- Integration tests (`crates/neume-pattern-transform/tests/chained.rs`, `crates/neume-live/tests/cross_feature.rs`, `crates/neume-output/tests/golden.rs`) and examples (`crates/neume-output/examples/gen_goldens.rs`) updated.
- `quick_xml::events::Event as XmlEvent` import in `musicxml.rs` preserved (collateral perl-substitution damage repaired).

### Test totals after Phase 2

- 1800 tests passing across the workspace, 0 failures, 12 ignored.
- Phase 1 certifications (panproto-gat `check_model` on all 13 categorical theories) unaffected by Phase 2.
- `Pattern<MidiEvent>` continues to satisfy every prior behavioural test (transpose clamping, merge ordering, shift translation, repeat offsetting, half-open windowing, loop unrolling, density).

### Pending

- `PerformancePlan` Schema + panproto-mig migration from symbolic Pattern to compact realtime form (the realtime-boundary half of Phase 2, deferred to a follow-up slice once an additional non-MidiEvent instance, e.g. `SvaraEvent`, justifies the abstraction).
- ~~Parallel panproto Schema declarations for Pattern/Voice/Section/Composition/Album under `crates/neume-core/schemas/` (per F1, declared by hand because panproto-schema 0.47.3 has no codegen). Will be added in a follow-up slice and exercised by panproto-vcs in Phase 7f.~~ **Shipped**: `src/schema.rs` carries every type's Schema factory plus `neume_core_protocol()`, exposed at the crate root. Covers `midi_event`, `pitch_bend_event`, `annotated_midi_event`, `pattern`, `voice`, `section`, `composition`, `album`, `timeline_meter`, `event_decoration`, `dynamic_timeline`, `sample_bank_ref`, `section_metadata`, `time_pattern`.
- ~~panproto-vcs operational integration~~ **Shipped**: `tests/vcs_registry.rs` exercises every neume-core Schema through `panproto_vcs::Repository` (FsStore-backed, tempdir lifecycle). Six integration tests cover init, add+commit+log, linear-chain parents, fresh-repo absent-HEAD semantics, persistence round-trip via `Repository::open`, and "alternative arrangements as branches": divergent commits on `main` and `arrangement-b` over a shared baseline, followed by a conflict-free three-way Schema merge producing a two-parent merge commit. `panproto-vcs` and `tempfile` added as dev-dependencies.
- Docs (book chapter under `book/core-types/`) — deferred to a follow-up slice with the schema declarations.
