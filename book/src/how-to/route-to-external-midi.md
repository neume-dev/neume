# Route events to external MIDI

You have a hardware synth, or a DAW listening on a virtual MIDI
port, and you want neume to drive it.

## 1. Confirm the port exists

```bash
cargo run -p neume-cli --release -- play --list-devices
```

The output lists cpal audio devices, not MIDI. For MIDI port
discovery, the simplest way is to grep your DAW's MIDI input list,
or query midir directly through the API:

```rust
let ports: Vec<String> = neume_rt::list_output_ports();
println!("{:?}", ports);
```

## 2. macOS: enable IAC

For host-only routing (no hardware), Apple's built-in IAC driver
acts as a virtual MIDI cable:

1. Open **Audio MIDI Setup** (`/Applications/Utilities/`).
2. Window > **Show MIDI Studio**.
3. Double-click the **IAC Driver** icon.
4. Check **Device is online**.
5. Confirm at least one **Bus** is listed (default is `Bus 1`).

Now midir will report a port named `IAC Driver Bus 1` (or similar).

## 3. Linux: ALSA virtual ports

A virtual MIDI port survives until you kill the process owning it.
The cleanest way:

```bash
sudo modprobe snd-virmidi snd_virmidi_midi_devices=1
aconnect -l   # confirm new client appears
```

`midir` discovers ALSA ports automatically. Alternatively use
`a2jmidid -e` to bridge ALSA / JACK ports.

## 4. Declare the bus

In your `.neu`:

```text
bus drums : midi 'IAC'

voice kick  on drums = "bd ~ bd ~"
voice snare on drums = "~ sd ~ sd"
voice hat   on drums = "hh*8"

section 'A' bars 0..16 voices all
```

`midi 'IAC'` is a substring match against port names
(case-insensitive). `'IAC'` matches both `IAC Driver Bus 1` and
`IAC Driver Bus 2`. Use a more specific substring (`'Bus 1'`,
`'USB MIDI'`) to select.

The bus name `drums` triggers the drum channel heuristic, so events
are tagged for MIDI channel 10. Receiving synths should be in GM
drum mode on that channel (or remap as needed).

To override the channel:

```text
bus piano @ ch=3 : midi 'IAC'   # MIDI channel 3
```

## 5. Play

```bash
cargo run -p neume-cli --release -- play file.neu
```

Status output:

```text
neume play: external MIDI ports: IAC Driver Bus 1
```

If `external MIDI ports: (none)` appears and your file declared
a `midi:` bus, the substring did not match any open port. The
runtime prints `no MIDI port matched ["IAC"]; routing midi:
destinations to the built-in synth` to stderr and falls back to
the synth. Confirm port visibility with the `midir` query above.

## 6. Add ports without changing the file

```bash
cargo run -p neume-cli --release -- play file.neu --midi 'IAC' --midi 'USB Synth'
```

`--midi` is repeatable. It augments the auto-derived port list
from `midi:*` bus declarations.

## 7. Mixed routing

You can route different voices to different destinations in the
same file:

```text
bus kit   : midi 'IAC'           # external drum machine
bus pad   : synth 'pad'          # built-in synth
bus lead  : midi 'USB Synth'     # different external synth

voice kick on kit   = "bd ~ bd ~"
voice wash on pad   = "60 ~ ~ ~"
voice riff on lead  = "60 63 67 70"

section 'A' bars 0..16 voices all
```

The runtime opens both MIDI ports if their substrings match
something. Voices routed to `synth:*` go to the built-in synth.
Failures on one port do not affect the other.
