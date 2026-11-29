# Control Neume from Ableton Live

The *Live Object Model* (LOM) describes a Live Set and its objects. We can
read the transport's `is_playing` property in Max for Live, then send a
message to Neume whenever that property changes. I'll use two actions in
this example, play and stop. You can try both from a blank Set before you
put the patch in a performance Set. [Live Object Model][lom] · [Song][song]

## Map Live transport to OSC

Start with a [working Neume audio profile][profile]. From the checkout, run
the reference host with the profile you use on this machine.

```console
cargo run --locked -p neume-live --example ableton_osc_edge -- PROFILE.toml
```

Neume loads a four-bar synth example and starts with transport stopped. It
prints `127.0.0.1:9002`, the address on which it accepts play and stop.

1. Open a blank Set in a Live installation that includes Max for Live. Add a
   Max Audio Effect to an audio track and open its editor.
2. Open `integrations/ableton-osc/neume-transport.maxpat` in Max. Copy its
   boxes and wires into the effect, alongside the existing audio connections.
   Lock the patch so you can operate its controls.
3. Turn on **Follow Live**. The patch reads the current state of Live's
   transport. Start and stop Live to hear the same actions in Neume.

Here's what the patch sends. A *trigger* is an OSC message with an address
and zero arguments. Sending a numeric `0` or `1` would give Neume a value
where it expects a trigger. [Neume's OSC control reference][osc]

| State read from Live | OSC address | Arguments |
| --- | --- | --- |
| Stopped | `/transport/stop` | None |
| Playing | `/transport/play` | None |

When the patch initializes, `live.thisdevice` resolves `live_set`. A
`live.observer` watches `is_playing`, and `udpsend` sends each mapped trigger
over loopback. Follow is off when the patch opens. Turning it off stops
forwarding, so stop Live first if you also want to stop Neume. [Max for Live
initialization][device] · [Max 8 observer][observer] · [Max 8 UDP sender][udp]

After the test, press Enter in Neume's terminal. `Transport writes admitted to
the runtime` counts the triggers the runtime accepted. A zero count points
you back to the toggle and the address in `udpsend`. The messages are
immediate UDP commands. Use [Ableton Link][link] when you need the two clocks
to agree about tempo, beats, and phase.

## Inspect a clip

Select a clip in Live and click the patch's clip-inspection button. It
resolves `live_set view detail_clip` and prints the object's `getinfo`
response to the Max Console. You can use that response to see which properties
the installed Live build exposes. The inspector reads metadata and leaves
the Set as you selected it. [Song.View][song-view] · [`live.object`][live-object]

Live 13 beta adds `midi_clip_type` in Max for Live. Suppose you select a Step
Sequencer clip. The beta release notes say that the ordinary MIDI note calls
are unavailable for that clip, so an adapter must establish that it has a
MIDI Notes clip before using those calls. If you need its notes, convert a
copy in Live and check the result. That conversion can change which events
and step-specific behavior survive. [Live 13 beta release notes][live-13-notes]

## Compatible Live versions

As of November 29, 2026, Ableton had published Live 13 beta `13.0b28` and
listed general availability for early 2027. Its beta release notes describe
changes to the Live Object Model. The patch uses the documented Max 8 and
Max 9 observer and UDP interfaces. Use it with a Live installation that
includes Max for Live. [Live 13 beta release
notes][live-13-notes] · [Ableton's release schedule][live-13] · [Which Max comes with Live][max-versions]

| Live installation or workflow | What you can use |
| --- | --- |
| Live 10 or 11 with Max for Live | The documented Max 8 interfaces for transport and clip inspection. |
| Live 12 with Max for Live | The same patch on bundled Max 9. |
| Live 13 public beta with Max for Live | The same transport interface. Use clip inspection to check the properties your beta exposes. |
| Earlier Live with Link, or an edition without Max for Live | Link for tempo and phase from Live 9.6 onwards. |
| Live 12.4 and later with Link Audio | The optional Link provider's audio path, subject to the peer acceptance described in the Link guide. |
| MIDI files from older Live or Live 13 | Import Standard MIDI Files using the timing in the file. Live 13 writes 480 ticks per quarter note where earlier Live exports used 96. |

[Link availability][link-faq] · [Link Audio availability][link-audio] · [Live 13 beta release notes][live-13-notes]

AbletonOSC is a third-party remote script for Live 11 and later. It serves
its own `/live/...` addresses. If you're using it, connect an explicit mapper
between that address space and Neume's `/transport/...` addresses. The Max
patch already performs the small mapping in the table above. [AbletonOSC][ableton-osc]

The repository tests check the patch wiring and the receiver's two writable
triggers. For each Live build you intend to use on stage, also try the steps
above on that build and confirm that you hear Neume start and stop. For
extension-level Set writes, follow the [separate Extensions SDK audit][sdk].

[lom]: https://docs.cycling74.com/apiref/lom/
[song]: https://docs.cycling74.com/apiref/lom/song/
[device]: https://docs.cycling74.com/reference/live.thisdevice/
[observer]: https://docs.cycling74.com/legacy/max8/refpages/live.observer
[udp]: https://docs.cycling74.com/legacy/max8/refpages/udpsend
[song-view]: https://docs.cycling74.com/apiref/lom/song_view/
[live-object]: https://docs.cycling74.com/reference/live.object/
[live-13-notes]: https://www.ableton.com/en/release-notes/live-13-beta/
[live-13]: https://www.ableton.com/en/shop/live-13/
[max-versions]: https://help.ableton.com/hc/en-us/articles/209772305-Recommended-Max-versions
[link-faq]: https://help.ableton.com/hc/en-us/articles/209776125-Link-features-and-functions-FAQ
[link-audio]: https://help.ableton.com/hc/en-us/articles/25425913328924-Link-Audio-FAQ
[ableton-osc]: https://github.com/ideoforms/AbletonOSC
[profile]: ../reference/audio-profiles.md
[osc]: ../reference/osc-control-input.md
[link]: sync-ableton-link.md
[sdk]: prepare-ableton-extensions.md
