# Ableton Live transport and OSC

Pressing Play in a Live Set can start a Neume score. In this example,
`neume-transport.maxpat` watches `Song.is_playing` and sends the corresponding
`/transport/play` or `/transport/stop` trigger. The Neume example listens on
`127.0.0.1:9002`. Follow the book to install the patch and try it in a blank
Set. [Book walkthrough][book] · [Neume host example][example]

You can also select a clip and ask the patch to print the object's `getinfo`
response in the Max Console. Compare a MIDI Notes clip with a Step Sequencer
clip if your installed Live build offers both. The patch's objects are
covered by the [Live Object Model][lom] and [Max 8 UDP reference][udp].
[MIT license][license]

The checkout tests check the patch wiring and the two receiver addresses.
For a stage setup, record the Live and Max versions and exercise arming,
play, stop, disarming, and inspection in a disposable Set.

```console
python3 -m unittest discover -s scripts/tests -p 'test_ableton_osc_reference.py'
cargo test --locked -p neume-live --example ableton_osc_edge
```

To edit a Set through the SDK, check the prerequisites separately.
[Ableton Extensions preflight][sdk]

[book]: ../../book/src/how-to/control-neume-from-ableton-live.md
[example]: ../../crates/neume-live/examples/ableton_osc_edge.rs
[license]: ../../LICENSE
[lom]: https://docs.cycling74.com/apiref/lom/
[udp]: https://docs.cycling74.com/legacy/max8/refpages/udpsend
[sdk]: ../ableton-extensions/README.md
