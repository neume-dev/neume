# neume-ableton-set

`neume-ableton-set` defines Neume's bounded boundary value for a selected
Ableton Live Set scope and an exact optimistic patch for that value.

> **Status:** Neume is prerelease.

## Purpose

Use this crate for Live-specific schema design, distributable fixtures, patch
planning, and adapter tests. It is not a universal DAW format, a transport
protocol, an Ableton SDK wrapper, or a variant of `neume_live::Project`.

The crate does not provide actual Ableton Live access. The repository has not
verified a compatible installed Extensions SDK, its call-level surface, its
transaction behavior, or its redistribution terms.
`SdkSupportVerification::UnknownUnverified` makes that state explicit in the
current fixture. A future licensed SDK audit must establish the adapter that
constructs these values and applies their patches.

The `midi` clip variant represents ordinary MIDI Notes clips. Live 13 beta
exposes Step Sequencer clips as a separate kind and restricts the usual note
calls. If an adapter encounters one, account for it as an unsupported clip
in its scope or operation report. An empty MIDI Notes clip is a valid
distinct value. [Live 13 beta release notes](https://www.ableton.com/en/release-notes/live-13-beta/)

## Highlights

- Stable selection, track, scene, clip, note, placement, lane, device,
  parameter, tuning, and asset source identities.
- Session cells, arrangement placements, clip loops, MIDI notes, and per-note
  MPE envelopes.
- Fixed-point tempo, parameter, automation, and MPE values with exact rational
  beat positions.
- Meter, periodic tuning, full MIDI tuning tables, and explicit automation
  segment shapes.
- Device and parameter references with ranges and units, plus bounded audio
  asset locators and optional content metadata.
- Target-scoped requirements and losses that remain serializable when they
  block application.
- An exact source Set revision and a deterministic canonical scope digest.
- Strict JSON with unknown-field rejection, bounded strings, a 16 MiB preparse
  document cap, and aggregate collection limits.
- Atomic patch validation with stale revision, scope digest, capability,
  requirement, and loss checks.

Validated collections use one canonical order. Reduced rational beat values
and fixed-point integers keep canonical JSON independent of floating-point
rendering and map iteration order. `SelectedSetScope::scope_digest` hashes the
validated canonical JSON with a domain marker.

## Use

Parse untrusted selected-scope input through the bounded entry point. Round
trips preserve every supported field.

```rust
use neume_ableton_set::{SdkSupportVerification, SelectedSetScope};

let bytes = include_bytes!("tests/fixtures/selected-scope-v1.json");
let before = SelectedSetScope::from_json(bytes)?;
let encoded = before.to_json()?;
let after = SelectedSetScope::from_json(&encoded)?;

assert_eq!(before, after);
assert!(matches!(
    after.sdk_support,
    SdkSupportVerification::UnknownUnverified { .. }
));
assert_eq!(after.scope_digest()?, after.scope_digest()?);

# Ok::<(), neume_ableton_set::SchemaError>(())
```

Patches are previewable values. An unsatisfied requirement or a loss with
`LossDisposition::Reject` still serializes and round trips so a UI can explain
why the proposal is blocked. Application rejects the blocker before any
candidate state is produced.

```rust
use std::str::FromStr;
use neume_ableton_set::{
    LiveName, PatchOperation, SelectedSetScope, SetPatch, SetRevisionDigest,
    Sha256Digest,
};

let bytes = include_bytes!("tests/fixtures/selected-scope-v1.json");
let scope = SelectedSetScope::from_json(bytes)?;
let mut track = scope.tracks[0].clone();
track.name = LiveName::new("Renamed lead")?;

let result_revision = SetRevisionDigest(Sha256Digest::from_str(
    "0000000000000000000000000000000000000000000000000000000000000002",
).expect("valid fixture digest"));
let patch = SetPatch {
    schema_version: 1,
    expected_revision: scope.set_revision,
    expected_scope_digest: scope.scope_digest()?,
    result_revision,
    operations: vec![PatchOperation::PutTrack { track }],
    requirements: Vec::new(),
    losses: Vec::new(),
};

let updated = patch.apply(&scope)?;
assert_eq!(scope.tracks[0].name.as_str(), "MPE Lead");
assert_eq!(updated.tracks[0].name.as_str(), "Renamed lead");

# Ok::<(), Box<dyn std::error::Error>>(())
```

Run crate verification from the workspace root:

```text
cargo test -p neume-ableton-set
cargo clippy -p neume-ableton-set --all-targets -- -D warnings
cargo fmt --all -- --check
```

## Boundaries

The schema contains no SDK handles, UI formatting, JSON-RPC fields, socket or
file handoff assumptions, worker lifecycle, or background service state.
Source identities are opaque bounded strings rather than collection indices
or process-local object addresses. Audio locators describe referenced Set
assets and do not select a handoff transport.

Every scope contains exactly one gate for every `SetCapability` in canonical
order. `BoundaryCapabilityStatus::Represented` means the boundary can encode a
value. It does not mean an installed SDK can read or write it. SDK evidence is
tracked separately by `SdkSupportVerification`.

An unsupported boundary capability must have at least one matching
`SetRequirement` or `SetLoss`. Patch-specific accounting is separate from
scope-level accounting because one transformation can introduce constraints
that were not present in the source value.

`SetPatch` carries the exact source Set revision and selected-scope digest from
which it was prepared. `SetPatch::apply` checks both, verifies capability and
accounting preconditions, validates a complete candidate, and never mutates
the input. A future adapter may publish the returned candidate as one user
action only if the SDK audit confirms the required transaction and undo
behavior.

After that audit, an adapter should read only the user-selected supported
scope, assign stable source identities, preview every requirement and loss,
recheck the exact Set revision, and apply an accepted patch atomically. SDK
calls, licensed types, context-menu UI, transport framing, and process
coordination remain in that adapter.

## Documentation

See the [schema source](src/model.rs), [patch source](src/patch.rs), and
[complete repository fixture](tests/fixtures/selected-scope-v1.json). The
[open platform architecture](../../plans/open-experimental-music-platform-architecture.md)
defines the adapter boundary, and the
[open platform backlog](../../plans/open-experimental-music-platform-backlog.md)
records ABL-001 and ABL-002 status.

The crate tests cover complete field round trips, exact capability coverage,
canonical digests, strict unknown-field rejection, malformed values, hard
aggregate limits, unsupported accounting, stale revisions, scope digest
mismatches, blocked-patch preview, operation conflicts, and atomic candidate
validation.
