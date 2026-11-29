# Listen to a Neume preview in JUCE

The reference processor plays a prepared Neume schedule in the stereo buffers
the host gives it. Choose *Cycle Flower* to hear the role events of the pointed
cycle. Choose *Yaman in Teental* to hear its `sruti_22` tuning and the synth
automation published with the fixture. JUCE embeds the selected packet and
track files so you can reopen a saved fixture by identity.
[Shared preview fixtures](../shared/README.md)

## Build and run

Use CMake 3.22 or newer and JUCE 9.0.6 at commit
`654bdbc7a9db0dae90849b44abe91f339e9f0768`. Set the paths for your local JUCE
checkout and the Neume SDK archive. On Windows, pass the path to
`neume_sdk.lib`. [JUCE 9.0.6](https://github.com/juce-framework/JUCE/releases/tag/9.0.6)

```sh
cargo build --locked -p neume-sdk
cmake -S examples/integrations/juce -B /tmp/neume-juce-build \
  -DCMAKE_BUILD_TYPE=Release \
  -DNEUME_JUCE=/path/to/JUCE \
  -DNEUME_SDK_LIBRARY="$PWD/target/debug/libneume_sdk.a"
cmake --build /tmp/neume-juce-build --config Release
ctest --test-dir /tmp/neume-juce-build -C Release --output-on-failure
```

Find the **Neume Preview** standalone app and VST3 bundle in the build's
`NeumePreview_artefacts` directory. Run at 44.1 or 48 kHz. In the processor
window, click a score to start it from frame zero. The two-second preview
advances with host callbacks and stops at the end of its prepared window.
Versioned processor state remembers the fixture selection.

The processor takes stereo output buffers, no input bus, and blocks of up to
2,048 frames. Zero-frame blocks leave the cursor in place. Oversized blocks
produce silence and leave the next valid block at the same cursor. Preparing,
validating and discarding preview resources happens outside the callback.

## Evidence and scope

The macOS arm64 build produced both formats. The CTest probe renders each
score at 44.1 and 48 kHz with changing block sizes and compares every sample
to the direct SDK render within `1e-6`. It also checks zero-length and
oversized blocks, the saved fixture round trip, and the presence of Yaman's
tuned automation events. Neume's VST3 host found and instantiated the
processor under class `ABCDEF01-9182-FAEB-4E65-756D4E765072` and rendered
96,000 stereo frames at 48 kHz through the VST3 bundle.

The editor selects two bundled, prepared scores. Source edits, DAW transport
synchronization, generic MIDI input and output, and host parameter automation
are outside this processor profile. Live save/reopen and bounce, other host
and OS rows, and publication packaging are separate acceptance work. Review the
JUCE AGPLv3 or commercial license and bundled SDK terms before distributing a
combined binary. [JUCE license](https://github.com/juce-framework/JUCE/blob/9.0.6/LICENSE.md)
