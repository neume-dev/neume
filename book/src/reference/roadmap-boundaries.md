# Feature availability and acceptance

Use this page when a feature depends on equipment, another application,
or an open engineering plan. The [feature map](feature-map.md) links each
concept to the behavior you can look up in the book.

## Installed and external capabilities

The native applications, Python bindings, and VS Code extension have
separate [artifact contracts](release-artifacts.md). Audio and MIDI
hardware need explicit profiles and supported devices. Plugin hosting
requires the corresponding native CLAP or VST3 bundle.
[Audio profiles](audio-profiles.md), [plugin hosting](../how-to/host-plugins.md),
and the [accessibility inventory](accessibility.md) describe the tested
interface and remaining external evidence.

[Live transport control](../how-to/control-neume-from-ableton-live.md)
uses Max for Live's observer and UDP sender. The
[Ableton Link provider](../how-to/sync-ableton-link.md) builds from a
separate GPL-licensed workspace. The [Ableton Extensions preflight](../how-to/prepare-ableton-extensions.md)
checks the setup needed for a licensed SDK audit. An accepted Extension
handoff needs that audit, an Extension artifact, and an actual Live Set
round trip. Live 13 and the licensed SDK remain open under ABL-001,
ABL-003, and ABL-004, with acceptance separate from the first native
prerelease. [Ableton interoperability milestone](https://github.com/neume-dev/neume/milestone/2) ·
[Ableton Extensions SDK acceptance](https://github.com/neume-dev/neume/blob/main/integrations/ableton-extensions/README.md)

The [Pure Data](../how-to/use-pure-data.md) and
[SuperCollider](../how-to/use-supercollider.md) guides state their
respective runtime requirements.

## Host, device, and sharing acceptance

The v0.1.0 integration work uses two unchanged scores across the prepared SDK,
desktop host examples, and the DAW handoff. Each adapter documents the
checked projection and the observations that still need the named host. AT Protocol score revisions and their composition pointer can be
rehearsed on a disposable PDS. Music-service evidence is tracked by account
and destination. [Host and device integrations](integration-contracts.md) ·
[Score sharing](score-sharing.md) ·
[Native prerelease milestone](https://github.com/neume-dev/neume/milestone/1)

The Arduino and Daisy sources have compile and host-side conformance results.
Their physical timing, USB recovery, and board acceptance are tracked
separately. [Embedded hardware milestone](https://github.com/neume-dev/neume/milestone/5) ·
[Daisy Seed](https://github.com/neume-dev/neume/issues/35) ·
[Arduino](https://github.com/neume-dev/neume/issues/36)

## Planned web application

The browser foundation includes checked capability inventories, portable
imports and scheduling, and a Chromium AudioWorklet fixture that renders
all six synth paths. A separate browser fixture exercises atomic project
revision commits using both OPFS and chunked IndexedDB storage. The CLI
and TUI remain the authoring and performance applications. The browser
workbench and its cross-browser acceptance remain open. [Browser foundation milestone](https://github.com/neume-dev/neume/milestone/3)

## First public release

The first prerelease publishes the native platform and its companion
distributions. REL-007 requires a reviewed four-host installation matrix
and known limitations tied to the exact candidate. OPS-001 requires the
supervised eight-hour stage soak, GOV-001 requires monitored contacts and
the governance and security exercises, and ACC-001 requires accessibility
reviews of the shipped surfaces. An independent maintainer approves the
exact candidate before publication. These reviews remain open.
[Native prerelease milestone](https://github.com/neume-dev/neume/milestone/1) ·
[Release readiness contract](https://github.com/neume-dev/neume/blob/main/release/readiness/README.md)
