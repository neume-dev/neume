# Audio profiles

An audio profile is the strict, persistent description of the physical streams
used by live playback. `neume-rt` owns this schema and its negotiation laws.
The profile does not contain session, mixer, transport, plugin, MIDI, or device
profile state.

The schema version is currently `1`. Unknown fields, invalid identifiers,
duplicate roles, roles outside the requested channel count, and zero-valued
configuration fields are errors.

## Complete profile

```toml
{{#include ../../../examples/audio/studio.example.toml}}
```

Use `neume play --list-devices --json` or `:audio-profile list` in the TUI to
inspect backend names, persistent backend device IDs, supported directions,
sample formats, channel counts, rate ranges, and buffer ranges. A display name
is diagnostic text only. It is never accepted as persistent identity.

## Fields

| Field | Meaning |
| --- | --- |
| `schema_version` | Exact schema version. Only `1` is accepted. |
| `id` | Stable profile identity used in resolution provenance. |
| `output` | Required output stream request. |
| `input` | Optional input stream request. Omit it when capture is not part of this profile. |
| `device.backend` | CPAL backend identity. |
| `device.backend_device_id` | Backend-reported persistent identity. Enumeration-scoped identities are rejected. |
| `sample_rate_hz` | Exact requested hardware rate. |
| `buffer_frames` | Exact requested fixed callback buffer. |
| `sample_format` | `f32`, `i16`, or `u16`. |
| `channels` | Exact requested interleaved channel count. |
| `roles` | Optional zero-based semantic channel annotations. Roles are tradition neutral tokens. |
| `fallback` | Complete, field-specific policy. Nothing falls back implicitly. |

## Resolution precedence

For every endpoint field, resolution uses this precedence:

1. source intent required by the live session;
2. an explicit invocation override;
3. the selected profile value.

Source intent is a constraint, not a default. For example, the live stereo
mix requires at least two output channels. A channel fallback may select a
different supported count, but it can never select fewer channels than the
source minimum or the highest assigned role. An armed track makes input
semantically required.

The resolver is pure. It receives one enumerated device catalog and returns an
immutable open plan containing the resolved request, the negotiated endpoints,
field provenance, and every authorized fallback. Physical stream preparation
happens afterward.

## Fallback policy

| Field | Strict value | Optional fallback |
| --- | --- | --- |
| `device` | `reject` | `backend_default` |
| `sample_rate` | `reject` | `nearest_supported` |
| `buffer_size` | `reject` | `backend_default` |
| `sample_format` | `reject` | `first_supported` |
| `channels` | `reject` | `smallest_supporting_roles` |
| `input` | `reject` | `disable_input` when input is not required by source intent |

Every applied fallback is retained in `AudioNegotiationReport`. The CLI prints
each fallback at startup. The TUI shows the fallback count in its status bar
and the complete negotiated summary through `:audio-profile status`.

## Loading boundaries

Applications have two authorized loading paths:

- `--audio-profile PATH` explicitly reads and parses a profile at the
  application edge.
- `--project-specification SPEC --project-lock LOCK` asks `neume-project` to
  verify the project, selected profile path, and exact locked bytes. The
  application then passes those opaque verified bytes to `neume-rt` for
  parsing.

`neume-live` receives an `AudioProfile` value. It does not read profile files,
verify project locks, or select project content. `neume-project` verifies
opaque bytes but does not parse the audio schema.

The existing `--project PATH` option is different. It loads a
`.neume-project` performance snapshot containing live mixer and session state.
It does not select or authorize a physical audio profile.

Offline rendering does not open physical streams and requires no audio
profile. `neume play FILE --output render.wav` therefore remains independent
of the host device catalog.

## Reopening

`:audio-profile reopen` reloads and parses the selected explicit profile at the
TUI application edge, revalidates the exact saved plan against one fresh
catalog, prepares all requested streams while paused, and starts them as one
transaction. It does not renegotiate a replacement or match a display name.
A profile change or hardware drift fails before transport is stopped.

Use `:audio-profile PATH` when you intentionally want a full runtime restart
with a different profile.
