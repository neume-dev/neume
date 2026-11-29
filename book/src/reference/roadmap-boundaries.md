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
prerelease. [Ableton integration backlog](https://github.com/neume-dev/neume/blob/main/plans/open-experimental-music-platform-backlog.md#ableton-live-integration)

The [Pure Data](../how-to/use-pure-data.md) and
[SuperCollider](../how-to/use-supercollider.md) guides state their
respective runtime requirements.

## Planned web application

The browser application is an implementation plan. Planned work includes
editing, performance, audio worklets, durable browser storage, a native
companion, accessibility, and parity tests against the existing
interfaces. The current authoring and performance applications are the
[CLI](cli.md) and [TUI](tui.md).
[Web application backlog](https://github.com/neume-dev/neume/blob/main/plans/neume-web-application-backlog.md)

## Pending language execution

The parser retains lifecycle hook bodies for structural inspection and
round trips. Application lifecycle events currently leave those bodies
unevaluated. Computed bus projections likewise retain their expression
in the program, while routing inherits the first resolved source bus.
Use `fx`, sends, and groups when you need a working signal chain.
[Lifecycle hooks](directives.md#lifecycle-hooks) · [Projection form](bus-targets.md#projection-form)

## First public release

The first prerelease publishes the native platform and its companion
distributions. REL-007 requires a reviewed four-host installation matrix
and known limitations tied to the exact candidate. OPS-001 requires the
supervised eight-hour stage soak, GOV-001 requires monitored contacts and
the governance and security exercises, and ACC-001 requires accessibility
reviews of the shipped surfaces. An independent maintainer approves the
exact candidate before publication. These reviews remain open.
[Release readiness contract](https://github.com/neume-dev/neume/blob/main/release/readiness/README.md)
