# Arduino controllers

The Leonardo sketch turns two potentiometers and a button into USB MIDI
controls. The UNO R4 Minima sketch offers a separate serial connection for its
onboard LED. The firmware sources compile with Arduino CLI 1.6.0. Both boards
still need a physical acceptance run.

## Build the sketches

From the repository root, pass a scratch directory to the build script.

```sh
build_dir=$(mktemp -d)
examples/integrations/arduino/build.sh "$build_dir"
```

The script installs Arduino AVR 1.8.7, Renesas UNO 1.6.0, and MIDIUSB 1.0.5
into that directory, then compiles both sketches and leaves their linker maps.
On an Apple Silicon build host, the Leonardo used 5,984 bytes of flash and 466
bytes of static SRAM. The Minima used 40,148 bytes of flash and 4,016 bytes of
static SRAM. These are compiler reports. Use a flashed board to measure stack
headroom and timing.

## Map the Leonardo

With the board unplugged, connect the potentiometer ends to 5 V and ground on
the Leonardo. Connect their wipers to A0 and A1. Connect the normally open
button between D2 and ground. The sketch enables the D2 pull-up.

The wipers send channel 1 CC 74 and 71. The button sends note 60 with a 20 ms
debounce, and release sends note-off. Channel 1 CC 80 drives the onboard
status LED for up to 250 ms after the last update. All Sound Off and All Notes
Off clear that LED. Check the port name with `neume midi list-inputs` and
adjust the source if your OS reports a different name.

```sh
neume play examples/integrations/arduino/controller.neu --audio-profile PROFILE.toml
```

For Yaman in Teental, leave the score unchanged and open the new input with
`--midi-in 'board=Leonardo@1'`. Use `--midi-route "board cc 74 -> gat.'Cutoff'"`
to target the melody's cutoff. The board sends a 7-bit control value. The
sounding track and its tuning still live in Neume. Use the TUI MIDI monitor
to record the raw message alongside the selected mapping.

## Check the Minima serial connection

Use Arduino CLI to identify the exact board and serial port before you upload
the Minima sketch. After uploading, install pySerial in the environment you use
for the probe and pass the same port explicitly.

```sh
python3 examples/integrations/arduino/minima_probe.py PORT
```

The host opens one session, arms the board, lights the onboard LED, sends ten
heartbeats, and stops. A decoded packet is 17 bytes, including CRC-16. COBS
adds one code byte and a zero delimiter. The board expects a new sequence
for each operation and acknowledges repetitions of the most recent operation
without renewing the lease. An expired lease or a disconnect clears the LED
and requires a fresh session and arm. This sketch exposes only the onboard LED.

Run the host wire test with a C++14 compiler:

```sh
c++ -std=c++14 -Wall -Wextra -Werror \
  examples/integrations/arduino/tests/controller_wire.cpp -o /tmp/neume-controller-test
/tmp/neume-controller-test
```

Keep vendor tools and firmware binaries local. The source references the
separately distributed [Arduino AVR core](https://github.com/arduino/ArduinoCore-avr/tree/1.8.7),
[Renesas UNO core](https://github.com/arduino/ArduinoCore-renesas/tree/1.6.0),
and [MIDIUSB](https://github.com/arduino-libraries/MIDIUSB/tree/1.0.5).
Record the board revision, compiled artifact digest, actual port, measured
debounce and end-to-end latency when you run the physical test.
