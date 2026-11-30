# Connect a host or device

Suppose you bring Cycle Flower into a patch and hear its two interlocking
parts. The patch uses the schedule to play the notes. To find the role that
produced a particular note, follow the realization evidence in the same
fixture. We'll use Yaman in Teental when we need to hear how the selected
target treats tuning.

| What you want to do | Interface | Owner |
| --- | --- | --- |
| Inspect a role or edit a sounding score | Revision-pinned query or checked edit | [Application port](application-control.md) |
| Play a prepared preview in an audio callback | Validated NEUB packets, caller-owned buffers, and sample frames | [Prepared render batches](../explanation/scheduling-and-rt-safety.md#browser-render-batches) and the C SDK |
| Use a controller or an external instrument | Port and parameter mappings | [Device profiles](device-profiles.md), [MIDI input](../how-to/route-midi-in.md), and [MIDI output](../how-to/route-midi-out.md) |
| Open a score in another DAW | MIDI for notes, WAV for rendered sound, an interchange receipt for the boundaries | [File formats](file-formats.md) and [stem rendering](offline-stems.md) |

## Shared prepared previews

A *prepared preview* is a bounded window of the schedule that a host can
play without compiling the score on the audio thread. The binary packets
carry sample frames, voice handles, notes, and selected parameter values.
The fixture manifest identifies the source, registry, and render profile
by digest. For a particular note, follow `owner_origins` into
`owner.materializations` to read its concrete role, abstract origins, and
derivation.

I use the 12-EDO Yaman preview when a target takes semitone keys. Its
manifest records each projected pitch's signed error in millicents. A host
that supplies the named `sruti_22` tuning to the native renderer can use
the tuned packets instead. Those also include the `gat.cutoff` values
sampled at 100 Hz. The host admits complete packets on the control side and
passes two caller-owned sample buffers to each render call.

Run the C ABI and packet decoder conformance from the repository root.

```sh
examples/integrations/shared/check.sh
```

This regenerates the fixtures, compares them with the checked-in bytes,
decodes the packets in C, and exercises the native ABI at 44.1 and 48 kHz.
The SDK guide gives the packet layout, reset, silence, and buffer rules.
[Shared SDK and fixtures](https://github.com/neume-lang/neume/tree/main/examples/integrations/shared)

## Standalone Max

Build the companion with `cargo build --locked -p neume-control --example
max_loopback`. Open `neume.maxpat` in standalone Max and select the
companion executable and an audio profile. You can open either score,
inspect its roles, discover control addresses with OSCQuery, and play or
stop it over loopback OSC.

Try the **edit** action on Cycle Flower. The companion applies checked
edits over its inherited JSON-RPC process pipe, reads the new sounding
text, then replays the old request. You should see
`stale_document_revision` on that last request. The separate
`neume.preview~` external runs the prepared frame packets in an MSP
callback.
[Max patch, companion, and external](https://github.com/neume-lang/neume/tree/main/examples/integrations/max)

## VCV Rack

With a stock patch, send the supplied MIDI through a virtual port and
select that port on the patch's MIDI-CV modules. The MIDI player supplies
transport and tempo. Use the patch's channel map to assign the voices.
The optional Score CV module instead reads a prepared schedule and emits
pitch, gate, and velocity CV. Its pitch output uses the fixed 12-EDO
projection. You can compare each gate boundary with the packet's
sample-frame timing.
[VCV Rack patches and module](https://github.com/neume-lang/neume/tree/main/examples/integrations/vcv-rack)

## JUCE

The reference processor links the native SDK through a C++ wrapper. It
prepares the selected preview before processing audio, then advances it
using the host's stereo callback buffers. Its state records which of the
two score fixtures you selected. Build the Standalone app or VST3 with
the supplied CMake project. The CTest probe compares its renders with the
direct SDK output at 44.1 and 48 kHz.
[JUCE processor and build instructions](https://github.com/neume-lang/neume/tree/main/examples/integrations/juce)

## DAW handoffs

Generate handoffs for both scores with an installed copy of the CLI.

```sh
output=$(mktemp -d)
python3 examples/integrations/daw/prepare.py --neume /path/to/neume "$output/transfer"
```

Use the MIDI or MPE files for note editing, or open the REAPER project
for one MIDI item per voice. The DAWproject 1.0 file carries the aligned
stereo contributions from the same three-second window as the master.
Read `handoff.json` for the source digest, the output layout, and the
target-specific export diagnostics.
[DAW handoff generator](https://github.com/neume-lang/neume/tree/main/examples/integrations/daw)
