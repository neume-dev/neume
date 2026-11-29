# Play and inspect a Neume score in Max

Open *Cycle Flower* in `neume.maxpat` and use **inspect** to see which
realization produced the parts you hear. I'll use a local companion for
inspection. It uses the same application port that owns the sounding revision.
Max's stock `udpsend` object sends play, stop and tempo changes over OSC.

## Use the stock patch

Build the companion from the workspace root.

```sh
cargo build --locked -p neume-control --example max_loopback
```

Open [neume.maxpat](neume.maxpat) in standalone Max 9. Choose the
`target/debug/examples/max_loopback` executable and a strict Neume audio
profile for your machine, then click **connect**. The Max Console shows the
negotiated application protocol. [Audio profiles](../../../book/src/reference/audio-profiles.md)

1. Click **open cycle**. Use **inspect** to read the selected realization and
   its output provenance. Look for `polos`, `sangsih`, `cycle-gong` and
   `midpoint-marker`.
2. Click **play** and move the tempo control. Use **status** to read the
   callback's transport state. **Stop** sends a zero-argument OSC trigger.
3. Click **edit** to extend the sounding draft to 24 bars with
   `repeat(2)`. The companion applies both changes against the observed source
   revision, rereads the sounding text, and then submits the original edit
   again. You should see `stale_document_revision`. The score on disk stays
   as authored.
4. Click **open yaman**, then **discover**. OSCQuery identifies the OSC port and
   the accepted type and range for tempo. Use **disconnect** to end the
   companion's private application connection.

OSC uses IPv4 loopback UDP port 9012. OSCQuery uses IPv4 loopback HTTP port 5680.
A UDP send tells you the packet was dispatched. The status query observes
whether the Neume runtime applied it. Application requests travel on the
companion's inherited authenticated pipe.

Run the same probe without starting Max.

```sh
node examples/integrations/max/neume-max.js --probe \
  "$PWD/target/debug/examples/max_loopback" /path/to/audio-profile.toml
```

The probe passed on macOS arm64 with a BlackHole stereo callback. It checked
both original score digests, the four Cycle Flower roles, discovery, typed
tempo, play and stop, and the accepted edit and rejected replay.

## Build the MSP external

The `neume.preview~` external plays the prepared two-second reference excerpts
under Max's vector clock. Use Max SDK Base `v1.0.0` at commit
`9d7efd34efe3ee2afbe59a141e3d5fb4ac3734c7`. Put the SDK outside the workspace.
[Max SDK Base](https://github.com/Cycling74/max-sdk-base/tree/v1.0.0)

```sh
cargo build --locked -p neume-sdk
cmake -S examples/integrations/max -B /tmp/neume-max-build \
  -DNEUME_MAX_SDK=/path/to/max-sdk-base \
  -DNEUME_SDK_LIBRARY="$PWD/target/debug/libneume_sdk.a"
cmake --build /tmp/neume-max-build --config Release
```

Use the matching architecture for the SDK archive and Max. On Windows, pass
the path to `neume_sdk.lib`. Put the built external in a local Max search
folder, then open [the editable help patch](neume.preview~.maxhelp). Set the
fixture directory to this checkout's `examples/integrations/shared/fixtures`
and choose a `read` message for the active sample rate. The external admits
all packets off the audio callback. A successful read starts the prepared
excerpt at the next vector boundary. Read it again to replay.

Yaman uses the owner's `sruti_22` tuning and prepared synth parameter values,
including `gat.cutoff`. The fixture manifest describes automation cadence,
preview scope and mix omissions. Max's MSP callback writes stereo output in
64-bit vectors from the SDK's bounded planar float buffers. Use 44.1 or
48 kHz and vectors of at most 2,048 frames. After a sample-rate change, load
the rate's fixture again. [Shared preview fixtures](../shared/README.md)

The arm64 external built with the pinned SDK. Loading and measuring it inside
Max remain host checks, including Windows x64 and the callback budget and
restart checks. Max for Live and RNBO have separate runtime and licensing
conditions. The repository supplies Neume's source and patches for the
optional local build. [Cycling ’74 SDK downloads](https://cycling74.com/downloads/sdk)
