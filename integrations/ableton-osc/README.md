# Ableton Live transport and OSC

Use `neume-transport.maxpat` with `crates/neume-live/examples/ableton_osc_edge.rs`.
The patch forwards Live's `Song.is_playing` to Neume's `/transport/play` and
`/transport/stop` triggers. The example limits its owner-projected namespace
to those two actions and binds to `127.0.0.1:9002`. See the [book walkthrough][book]
for installation, clip inspection, and the version matrix.

The patch is authored in this repository under its [MIT license][license].
Its objects are documented in the official [Live Object Model][lom] and the
[Max 8 UDP reference][udp]. The clip inspector sends `getinfo` to the selected
clip and prints the response in the Max Console.

Run the hardware-independent checks from the checkout.

```console
python3 -m unittest discover -s scripts/tests -p 'test_ableton_osc_reference.py'
cargo test --locked -p neume-live --example ableton_osc_edge
```

To accept a real deployment, record the installed Live and Max versions and
test arming, play, stop, disarming, and clip inspection in a disposable Set.
Use a MIDI Notes clip and a Step Sequencer clip when the latter is available.
The [Extensions audit][sdk] covers Set writes with the separate SDK.

[book]: ../../book/src/how-to/control-neume-from-ableton-live.md
[license]: ../../LICENSE
[lom]: https://docs.cycling74.com/apiref/lom/
[udp]: https://docs.cycling74.com/legacy/max8/refpages/udpsend
[sdk]: ../ableton-extensions/README.md
