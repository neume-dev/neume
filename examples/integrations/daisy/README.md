# Daisy Seed audio

You can build a USB MIDI instrument or put a prepared Neume excerpt directly
on a Daisy Seed. Both modes use eight triangle-based voices over a 48 kHz,
64-frame stereo callback. They use twelve-tone equal temperament and a
board-side waveform. Each mode has been cross-compiled. Measure playback and
USB recovery on a physical board before using either mode on stage.

## Build for the Seed

Provide a `libDaisy` checkout at v9.0.0
(`08087203debc646d3710ec8caa35bac6cf20ab5e`) with its submodules and the
Arm GNU 14.2.Rel1 bare-metal toolchain on `PATH`.

```sh
make -C "$LIBDAISY_DIR" CPP_STANDARD=-std=gnu++17
build_dir=$(mktemp -d)
make -C examples/integrations/daisy LIBDAISY_DIR="$LIBDAISY_DIR" BUILD_DIR="$build_dir/midi"
```

The linker's resident flash report for the MIDI instrument was 85,268 bytes.
Keep the generated ELF, linker map and source hashes together when you record a
bench result. See the [libDaisy guide](https://daisy.audio/tutorials/_a1_Getting-Started/)
for the board setup and DFU procedure and the [pinned SDK release](https://github.com/daisyaudio/libDaisy/releases/tag/v9.0.0)
for its source and notices.

## Play the USB MIDI instrument

After flashing the MIDI build, find the board by its MIDI output port on your
computer. Play a MIDI file from the [DAW handoff](../daw/README.md) into that
port. CC 74 changes the waveform brightness. The voice bank accepts Note On,
Note Off, and the two channel panic commands. MIDI channel parity sets the
stereo emphasis. A receive-queue overflow silences all eight voices, and
a note releases after ten seconds if its release message never arrives.
Use the MIDI version of Yaman only after selecting the fixed-pitch projection.

## Put a score on the board

The shared fixture includes a 48 kHz NEUB stream and the digest of that
stream. The script checks the digest and generates a local header. The board
decodes the packets and checks coverage, CRC, sequence, and capacity before
starting its callback.

```sh
python3 examples/integrations/daisy/embed_score.py \
  examples/integrations/shared/fixtures/cycle-flower.json \
  "$build_dir/prepared_score_data.h"
make -C examples/integrations/daisy MODE=score \
  LIBDAISY_DIR="$LIBDAISY_DIR" SCORE_INCLUDE="$build_dir" BUILD_DIR="$build_dir/score"
```

For `yaman-in-teental.json`, pass `--approve-fixed-pitch` to accept the
signed tuning error in the shared manifest. The board plays the two-second
preview once on reset and then silences. The same manifest points from note
events back to their Neume owners. See the [shared fixtures](../shared/README.md)
for the source, projection profile, and frame rule.
