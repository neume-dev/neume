# Feature availability

Start here when a workflow depends on an audio device, a second application,
or a network service. Match the requirements to the setup you intend to use.
The feature map points to the syntax, settings, and commands for each topic.
[Feature map](feature-map.md)

## Installed and external capabilities

The CLI, TUI, Python package, and VS Code extension each have a distribution
target and version. Live audio and MIDI use the devices selected in your
profile. A CLAP or VST3 workflow also needs the actual plugin installed on
the host. To try a score before configuring devices, render it to WAV.
[Release artifacts](release-artifacts.md) ·
[Audio profiles](audio-profiles.md) ·
[Plugin hosting](../how-to/host-plugins.md) ·
[Your first sound](../tutorials/01-first-sound.md)

The Max for Live example sends Live transport state to Neume over OSC.
The optional Link provider supports a separate tempo and phase workflow
and can share audio with a compatible peer. Editing a Live Set through an
Ableton Extension requires a supported Extension build. Use the transport
guide to choose the interface for your version of Live.
[Live transport](../how-to/control-neume-from-ableton-live.md) ·
[Ableton Link](../how-to/sync-ableton-link.md)

The Pure Data vanilla example takes control messages and returns status.
SuperCollider can render an exported score or receive a live schedule
through a running SuperCollider session. Each guide gives the version,
setup, and observable result for its workflow.
[Pure Data](../how-to/use-pure-data.md) ·
[SuperCollider](../how-to/use-supercollider.md)

## Host, device, and sharing examples

Use the same two scores to compare Max, VCV Rack, JUCE, and DAW
interchange. The prepared preview includes a map between the events in
the host and the roles in the score. When a tool uses a fixed-pitch
projection, you can inspect its tuning error in the fixture.
[Host and device integrations](integration-contracts.md)

You can preview and verify a score revision offline, then exercise
publication and import on a disposable AT Protocol server. Service
adapters prepare cards, recordings, and listen records. Sending those
records to a live service needs a publishing account and the appropriate
authorization for that action. [Score sharing](score-sharing.md)

Controller workflows use MIDI or a device profile. The Daisy and
Arduino examples are source builds under hardware evaluation.
[MIDI input](../how-to/route-midi-in.md) ·
[Device profiles](device-profiles.md) ·
[Daisy Seed](https://github.com/neume-lang/neume/issues/35) ·
[Arduino](https://github.com/neume-lang/neume/issues/36)

For a browser host, the available components are the WebAssembly runtime,
an AudioWorklet example, and a project storage fixture.
[Browser runtime](browser-runtime.md)

## Performance and release verification

Installed-artifact checks run the same CLI, TUI, Python, and editor
builds that the release distributes. Live-stage tests exercise a
different path. They run for eight hours on real audio and MIDI
hardware with external peers. If you're evaluating a live setup, check
its audio profile, the behavior when a device disconnects, and how you
can stop playback or read critical status.
[Stage test guide](https://github.com/neume-lang/neume/tree/main/ops/stage-soak) ·
[Audio recovery](audio-profiles.md#recovery-after-a-stream-fault) ·
[Accessibility](accessibility.md) ·
[Release procedure](https://github.com/neume-lang/neume/blob/main/RELEASING.md)
