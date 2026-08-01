# Audio profiles

An audio profile is the strict, persistent description of the physical streams
used by live playback. `neume-rt` owns this schema and its negotiation laws.
The profile does not contain session, mixer, transport, plugin, MIDI, or device
profile state.

The schema version is currently `2`. Unknown fields, invalid identifiers,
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
| `schema_version` | Exact schema version. Only `2` is accepted. |
| `id` | Stable profile identity used in resolution provenance. |
| `output` | Required output stream request. |
| `input` | Optional input stream request. Omit it when capture is not part of this profile. |
| `device.backend` | CPAL backend identity. |
| `device.backend_device_id` | Backend-reported persistent identity. Enumeration-scoped identities are rejected. |
| `sample_rate_hz` | Exact requested hardware rate. |
| `buffer_frames` | Exact requested fixed callback buffer. |
| `sample_format` | `f32`, `i16`, or `u16`. |
| `channels` | Exact requested interleaved channel count. |
| `roles` | Optional zero-based physical channel roles. Roles are tradition neutral tokens. |
| `roles.binding.bus` | Optional stable typed audio bus binding. Output accepts `track/NAME`, `group/NAME`, `send/NAME`, and `master`. Input accepts `input/NAME`. |
| `roles.binding.bus_channel` | `mono`, `left`, or `right`. |
| `roles.binding.polarity` | `normal` or `inverted`. The default is `normal`. |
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

## Explicit physical channel maps

A role without a `binding` is an annotation. When every role in one stream is
unbound, output keeps the established default behavior: a stereo device
receives stereo, a mono device receives an equal-gain left/right fold-down,
and devices with more than two channels receive stereo on channels zero and
one with every later channel silent.

The presence of any binding activates an explicit map for that direction.
Only bound physical channels receive samples. Unbound and undeclared physical
channels are silent. This makes an unused stage output safe even when its
buffer contains data left by a driver or a prior callback.

Bindings are checked as typed `PortKind::Audio` sinks through the same
`TypedBus` algebra used by source routing. The live resolver then joins the
stable sink name to its existing owner:

| Binding | Existing owner and signal |
| --- | --- |
| `track/NAME` | Named MIDI or audio track after its fader and pan. |
| `group/NAME` | Named submix group after its group fader and pan. VCA groups have no audio buffer and are rejected. |
| `send/NAME` | Named send return after its effects, fader, and pan. |
| `master` | Final limited master, including the click when enabled. |
| `input/NAME` | Named physical input bus available to an `AudioCaptureRoute`. |

Each bus has exactly one of two valid layouts:

- one `mono` binding, which receives an equal-gain fold-down for output and
  produces one logical channel for input;
- one `left` and one `right` binding, which preserve stereo order even when
  the physical channel numbers appear in the opposite order.

Mixing mono and stereo coordinates, omitting one side, repeating one side, or
binding the same physical channel twice is an error before transport starts.
Polarity is applied at the physical boundary after the bus channel is chosen.
It therefore describes cabling or transducer polarity, not musical phase
processing inside a track.

For input, the profile owns physical roles and the session owns their musical
destination. An `AudioCaptureRoute` relates the name after `input/` to a named
audio track. The resolver produces one canonical logical block ordered by bus
name and then left/right side. It can also derive the minimal mono or stereo
map for one armed track, so the existing loop recorder does not capture
unrelated inputs.

The complete virtual eight-input/eight-output fixture exercises tracks,
groups, sends, master, named input buses, reversed physical stereo order,
polarity inversion, and an unmapped silent output:

```toml
{{#include ../../../examples/audio/virtual-8x8.example.toml}}
```

Repeated `--audio-role` and `--audio-input-role` invocation overrides replace
the complete role list with unbound annotations. This intentionally disables
the persisted explicit map for that direction. Put a stage channel map in the
profile when it must be reopened exactly.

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
