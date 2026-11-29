# Check the macOS MIDI handoff

Generate the shared DAW handoff, then use AudioToolbox to decode its four MIDI
files. The probe checks track and paired-note counts, the first tempo, the
beat-to-seconds conversion, pitch-bend presence, and the last note release.

Run these commands from the repository root using the Xcode command-line tools.

```sh
probe_dir=$(mktemp -d)
python3 examples/integrations/daw/prepare.py --neume neume "$probe_dir/handoff"
clang -std=c11 -Wall -Wextra -Werror -framework AudioToolbox -framework CoreFoundation \
  examples/integrations/daw/macos/decode.c -o "$probe_dir/decode"
"$probe_dir/decode" \
  "$probe_dir/handoff/cycle-flower/score.mid" \
  "$probe_dir/handoff/cycle-flower/score.mpe.mid" \
  "$probe_dir/handoff/yaman-in-teental/score.mid" \
  "$probe_dir/handoff/yaman-in-teental/score.mpe.mid"
```

On macOS 15.6.1, AudioToolbox recovered 168 notes at 96 BPM in each Cycle Flower
file. The ordinary export kept four MIDI source channels on one track. The
MPE export contained 336 pitch-bend messages. For Yaman, the Type 1 file had a
conductor track and three note tracks with 62, 16, and 16 notes. The Type 0 MPE
file combined the 94 notes on one track, with 177 pitch-bend messages. Both
decoded the first tempo within 0.001 BPM of 86.

## Capture a live clock

The clock probe opens a temporary CoreMIDI destination and starts the unedited
Cycle Flower score in Neume with a 120 BPM override. It looks for MIDI Start
followed by at least 96 clock pulses and MIDI Stop. The observed mean tempo
must be within 1 BPM of 120. The timing statistics measure the callback
arrival intervals at that destination.

Choose a working Neume audio profile for this machine. You can use a silent
loopback device if you don't want local audio output. Give the probe the path
to the profile as its third argument.

```sh
clang -std=c11 -fblocks -Wall -Wextra -Werror -framework CoreMIDI -framework CoreFoundation \
  examples/integrations/daw/macos/clock.c -o "$probe_dir/clock"
"$probe_dir/clock" neume examples/book/cyclic-interlocking/cycle-flower.neu /path/to/profile.toml
```

One Apple Silicon run with BlackHole 2ch at 48 kHz, 32-bit float, and a
256-frame block captured Start, 106 clock pulses, and Stop. The observed
mean was 120.050 BPM. The 95th-percentile arrival interval error was 4.836 ms
and the maximum was 4.905 ms relative to the ideal 20.833 ms interval.
These measurements describe the local virtual MIDI connection. Importing
the files into a DAW and measuring hardware clock or Link across independent
hosts are separate acceptance runs.
