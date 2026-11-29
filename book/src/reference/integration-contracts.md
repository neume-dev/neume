# Connect a host or device

Suppose you bring Cycle Flower into a patch and hear its two interlocking
parts. The patch can use the schedule to produce the notes. To find the role
that produced a note, follow the realization evidence in the same fixture.
Yaman in Teental adds another check. You can compare the original tuning
with the signed pitch error from a target that plays twelve-tone notes.

| What you want to do | Interface | Owner |
| --- | --- | --- |
| Inspect a role or edit a sounding score | Revision-pinned query or checked edit | [Application port](application-control.md) |
| Play a prepared preview in an audio callback | Validated NEUB packets, buffers, and sample frames | [Prepared render batches](../explanation/scheduling-and-rt-safety.md#browser-render-batches) and the C SDK |
| Use a controller or an external instrument | Port and parameter mappings | [Device profiles](device-profiles.md), [MIDI input](../how-to/route-midi-in.md), and [MIDI output](../how-to/route-midi-out.md) |
| Open a score in another DAW | MIDI for notes, WAV for rendered sound, an interchange receipt for the boundaries | [File formats](file-formats.md) and [stem rendering](offline-stems.md) |

## Shared prepared previews

The fixture manifest identifies the authored score, package registry, and
render profile by digest. It includes the ordered frames at 44.1 and 48 kHz,
a map from dense handles to score voices, and the owner evidence for those
voices. The *prepared preview* chooses a window of the schedule and admits
only its bounded event projection. The score has more information than any
one member of that projection. For instance, the fixed-pitch Yaman preview
carries cents errors and names the control signals left in the manifest.
An SDK host that selects the named tuning before rendering can play the tuned
Yaman preview at its owner frequencies. It carries that tuning through
generation changes and resets.

Run the C ABI and packet decoder conformance from the repository root.

```sh
examples/integrations/shared/check.sh
```

The shared README documents which side owns setup, admission, reset,
silence, and buffers. [Shared SDK and fixtures](https://github.com/neume-dev/neume/tree/main/examples/integrations/shared)

## Standalone Max

Open the stock Max patch and start its Neume companion. Use the patch to
discover the current score namespace and send typed controls over loopback.
The companion also offers the JSON-RPC application port over an inherited
process pipe. That gives a script an application revision to use when it
opens, edits, plays, or stops either fixture. The optional MSP external
renders the same prepared preview through a fixed planar buffer boundary.
[Max patch, companion, and external](https://github.com/neume-dev/neume/tree/main/examples/integrations/max)

## VCV Rack

You can open a stock patch and route the supplied score's MIDI to Rack.
The patch groups the documented MIDI channels and uses the receiving
module's pitch projection. The opt-in Rack module reads the shared schedule
for pitch, gate, and velocity CV. Keep the MIDI patch and the module's timing
evidence with the exact Rack build you use. [VCV Rack patches and module](https://github.com/neume-dev/neume/tree/main/examples/integrations/vcv-rack)

## JUCE

The reference processor links the same native SDK through a C++ wrapper.
It prepares its preview before processing audio and gives the SDK
caller-owned stereo sample buffers. Build and test the processor offline
before loading the Standalone or VST3 artifact in a host.
[JUCE processor and build instructions](https://github.com/neume-dev/neume/tree/main/examples/integrations/juce)

## Daisy Seed

Build the USB MIDI instrument to play notes and a brightness control.
For standalone playback, generate a firmware header from a checked NEUB
preview at 48 kHz. The firmware validates the stream before its callback
starts. The selected excerpt plays once after reset. Its board voices
use a fixed twelve-tone projection with the declared tuning disposition.
[Daisy firmware and physical acceptance](https://github.com/neume-dev/neume/issues/35)

## Arduino

The Leonardo controller sends two CCs and a debounced note button over USB
MIDI. Assign them to controls in the Neume route and inspect the input with
the MIDI monitor. The UNO R4 Minima example accepts a small acknowledged
serial session and drives its onboard LED under a renewable lease.
[Arduino firmware and physical acceptance](https://github.com/neume-dev/neume/issues/36)

## DAW handoffs

Generate a handoff directory from either shared score. It includes the
unchanged source, MIDI and MPE files, a REAPER project, and aligned audio
contributions with a three-second master. You can open the notes for
editing and place the rendered audio at the same origin. The contribution
archive also has a DAWproject 1.0 timeline with the initial tempo and meter.
Check the receipt for the source digest and the fields each carrier can keep.
[DAW handoff generator](https://github.com/neume-dev/neume/tree/main/examples/integrations/daw)
