# Prepared schedules in an embedded host

Start with *Cycle Flower*. Its first preview has four handles for the source
channels used by the complementary parts and boundary strokes. Pick a note
in the manifest's `previews[].notes` and look up its `owner_origins`. You can
follow the plan ID and output index into `owner.materializations` to find the
concrete role, its abstract origins, and the derivation behind it. The packet
gives the renderer the timing, channel, key, and velocity it needs to play that
note. The manifest keeps the information you need to inspect it.

*Yaman in Teental* uses the same packet format for two tuning profiles. The
`-tuned` packets keep the source keys and use the score's `sruti_22` table.
The 12-EDO preview selects the nearest semitone for each pitched note. Each
projected pitch carries the source frequency in microhertz and a signed error
in millicents. Both profiles keep the tabla drum keys. The three voice
patterns and send declarations stay in the manifest. In the tuned profile,
the native renderer also applies the `gat.cutoff` LFO at the frames in the
manifest. This preview samples the authoring signal at 100 Hz and carries
each cutoff value in hertz. The preview holds the last value between samples.

## Run the checks

From the repository root, run the fixture and C checks on macOS or Linux with
the workspace Rust toolchain and a C11 compiler.

```sh
examples/integrations/shared/check.sh
```

The check regenerates the files in memory and compares their bytes to the
committed fixtures. It decodes the Rust-generated packets in portable C,
then drives the native Rust renderer through the C interface at 44.1 and
48 kHz. The smoke exercises malformed packets, repeat admission, output
bounds, a generation cut inside a block, and epoch recovery. The Rust tests
also count allocations and frees during the callback.

```sh
cargo test --locked -p neume-sdk --all-features --lib
```

To update the fixtures after changing their source or owner projections, run
this command and review the manifest and packet changes together.

```sh
cargo run --locked -p neume-sdk --features fixtures --example integration_fixtures
```

## Use a prepared preview

1. Read the companion `.tracks` file. Its first line gives the exclusive end
   frame. The following lines give each handle's zero-based MIDI channel and
   built-in preset in handle order.
2. Create a renderer at the rate in the filename. When the manifest names a
   `renderer_tuning`, pass it to `neume_renderer_create_tuned`. Its initial
   epoch and generation are both `1` and its first frame is `0`. Supply your
   maximum callback size, up to 2,048 frames.
3. Read one 48-byte packet header, then the declared number of 24-byte
   records. Admit each complete packet outside the callback. Your host
   serializes access to the renderer. The packet storage can be reused after
   admission. Each lane holds up to 256 queued events.
4. In the callback, pass the next absolute frame and two disjoint arrays of
   writable `float` samples. The host advances the clock by the number of
   frames rendered. For example, request a short last block when you reach
   the end of the preview.
5. Use a fresh epoch to seek, stop, or resume after an underrun. Prepare a
   fresh instance for a sample-rate change. Destroy the old instance on your
   control side after the last render returns.

The native ABI exposes the built-in note renderer over caller-owned stereo
buffers. The portable C decoder also validates the other NEUB record kinds,
which a hardware or host-specific adapter can interpret under its own
capabilities. The sample renderer accepts note-on, note-off, and built-in
synth parameter values within a prepared lane. The preview receipts identify
the musical fields that remain with the owner, including insert and send
effects. [Native C header](../../../crates/neume-sdk/include/neume_sdk.h) · [Portable decoder](../../../crates/neume-sdk/include/neume_render_batch.h) · [Wire format](../../../docs/architecture/browser-render-abi.md)
