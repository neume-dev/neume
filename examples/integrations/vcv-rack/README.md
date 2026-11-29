# Play Neume roles in VCV Rack

The stock patch sends each selected role to its own Rack row. In *Cycle
Flower*, for instance, the first and second rows sound the two complementary
roles. The third and fourth rows sound the cycle gong and midpoint marker.
Let's start with the MIDI file route. The native module below uses the same
owner-derived prepared fixtures as the other integrations.

## Open the stock patches

Export MIDI from the original scores.

```sh
neume export -i examples/book/cyclic-interlocking/cycle-flower.neu \
  -o /tmp/cycle-flower.mid -f midi
neume export -i examples/book/hindustani/04-yaman-in-teental.neu \
  -o /tmp/yaman-in-teental.mid -f midi
```

Create or choose a virtual MIDI port called **Neume Rack**. On macOS, for
instance, you can add an IAC bus in Audio MIDI Setup. Open
[Cycle Flower](cycle-flower.vcv) or [Yaman in Teental](yaman-in-teental.vcv)
in Rack Free 2.6.6. Select that input port on every MIDI-CV module and choose
your local device in Rack's Audio module. Send the MIDI file to that port
from a sequencer. The file player owns tempo and transport.

| Score | MIDI channels, counted from 1 |
| --- | --- |
| Cycle Flower | `polos` 1, `sangsih` 3, cycle gong 5, midpoint 6 |
| Yaman in Teental | `gat` 1, `tonal_center` 3, `theka` 10 |

The exported Yaman file uses channel 1 for both tonal tracks. In your file
player, set the `tonal_center` track to send on channel 3. Rack reads note
velocity as mixer CV and uses note gates to open each voice's VCA. Pitch bend
is disabled in both patches. Use this route when you want the fixed 12-EDO
performance. Yaman's original tuning and named synth automation stay with
the source and shared manifest. [Rack Core](https://vcvrack.com/manual/Core)

## Build Score CV

Use CMake 3.22 or newer and the matching Rack 2.6.6 SDK. Build the optional
module with the Neume static library. These commands use the checked macOS
arm64 toolchain. [Rack SDK archive](https://vcvrack.com/downloads/)

```sh
cargo build --locked -p neume-sdk
cmake -S examples/integrations/vcv-rack -B /tmp/neume-rack-build \
  -DCMAKE_BUILD_TYPE=Release \
  -DNEUME_RACK_SDK=/path/to/Rack-SDK \
  -DNEUME_SDK_LIBRARY="$PWD/target/debug/libneume_sdk.a"
cmake --build /tmp/neume-rack-build --config Release
ctest --test-dir /tmp/neume-rack-build -C Release --output-on-failure
```

Copy the whole build output's `Neume` plugin directory to Rack's
architecture-specific plugins directory. Add **Score CV** to a patch, and
right-click the panel to choose the score. Run Rack at 44.1 or 48 kHz.
Connect **Pitch**, **Gate** and **Velocity** to polyphonic consumers. Each
channel carries one role. The two-second preview starts when Rack adopts the
new selection. Send a positive edge to **Reset** to start it again. Rack is
the sample clock. A patch cable adds one sample of delay.

Pitch is `(MIDI key - 60) / 12` V. Gate is 0 or 10 V and velocity is scaled
from 0 to 10 V. Each role carries its latest held note. The preview releases
all gates at the end. For Yaman the CV voice order is `gat`, `theka`,
`tonal_center`. This fixed-pitch profile has its own tuning-loss record in
the shared fixture. The selected preview identity is saved with the patch.
[Shared preview fixtures](../shared/README.md)

## Reproduce the checks

The CTest probe checked pitch, gates, event order, end-of-preview releases
and reset across both scores and rates. We also loaded both stock patches
and the compiled module through Rack Free 2.6.6's macOS arm64 engine using
[host_probe.cpp](host_probe.cpp). That probe injects MIDI through Rack's
driver interface and checks the actual module voltages. It covers native
CV onset and patch state at both rates. On macOS arm64 you can compile it
against the pinned SDK and link the matching host library.

```sh
rack_sdk=/path/to/Rack-SDK
rack_resources='/path/to/VCV Rack 2 Free.app/Contents/Resources'
rack_probe_dir=$(mktemp -d)
mkdir -p "$rack_probe_dir/user/plugins-mac-arm64"
cp -R /tmp/neume-rack-build/Neume "$rack_probe_dir/user/plugins-mac-arm64/"
c++ -std=c++17 -I "$rack_sdk/include" -I "$rack_sdk/dep/include" \
  examples/integrations/vcv-rack/host_probe.cpp "$rack_resources/libRack.dylib" \
  -o "$rack_probe_dir/rack-probe"
DYLD_LIBRARY_PATH="$rack_resources" "$rack_probe_dir/rack-probe" \
  "$rack_resources" "$rack_probe_dir/user" "$PWD/examples/integrations/vcv-rack"
```

Audio driver acceptance, physical CV calibration and virtual-port jitter
need their own measurements with the chosen hardware and host. Review the
Rack SDK and plugin licensing terms before distributing a binary package.
[Rack plugin licensing](https://vcvrack.com/manual/PluginLicensing)
