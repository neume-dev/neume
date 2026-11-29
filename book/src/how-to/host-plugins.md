# Host CLAP and VST3 plugins

Give a voice its own bus when you want a CLAP or VST3 instrument to
receive its notes. I'll call the bus `prophet` so we can refer to the
same instrument when we edit parameters and open its window.

```neume
bus prophet : vst3 '/Library/Audio/Plug-Ins/VST3/Prophet 5 V.vst3' plugin 'Prophet5' preset 'Lead 1'
voice lead on prophet = "c4 e4 g4 c5"
```

`vst3 'PATH'` loads the plugin bundle. Optional `plugin 'CLASS_ID'` selects a specific plugin class inside the bundle (a VST3 bundle can host multiple plugins). Optional `preset 'NAME'` loads a named preset on instantiation.

The same shape works for CLAP:

```neume
bus dr : clap '/Library/Audio/Plug-Ins/CLAP/DrumMachine.clap' plugin 'com.foo.DrumMachine'
```

Neume uses the first compatible CLAP note input and follows its advertised
CLAP or MIDI 1 dialect. Audio port 0 carries the track's stereo signal. Neume
sends silence to auxiliary inputs and supplies writable buffers for auxiliary
outputs. Only audio port 0 feeds the track mix.

## Preserve the plugin's current native state

Use a `.neume-project` snapshot when you need the exact current plugin state,
not merely its authored preset name:

```text
cargo run --release -p neume-cli -- project save piece.neu --output piece.neume-project
cargo run --release -p neume-cli -- project load piece.neume-project --audio-profile studio.toml
```

Neume saves CLAP state only when the plugin advertises `clap.state`. For VST3
it saves component state and separate controller state, then restores them in
the order required by VST3. Each payload is bounded, hashed, and tied to the
exact authored plugin fingerprint and native plugin ID. Neume never decodes
native content.

Named presets and native state have different jobs. A source-level
`preset 'NAME'` selects an initialization preset through the format-specific
preset discovery path. A project snapshot records the state after that preset
and any later editing. The project does not turn opaque bytes back into a
preset name, copy commercial plugin binaries, or make a preset portable to a
different plugin version or identity. If native state is unavailable or
incompatible, Neume reports it and still restores parameter overrides where
their identities can be resolved safely.

## List installed plugins

```text
cargo run --release -p neume-cli -- plugin list /Library/Audio/Plug-Ins/VST3/Prophet5.vst3
cargo run --release -p neume-cli -- plugin list /Library/Audio/Plug-Ins/CLAP/DrumMachine.clap
```

Prints the plugin classes inside each bundle.

## List a plugin's parameters

```text
cargo run --release -p neume-cli -- plugin params /path/to/Plugin.vst3 'PluginClassId'
```

Prints every parameter the plugin exposes, with index, name, default value, and value range.

## Map parameters in the source

Use the `param BUS.'PARAM_NAME' = VALUE_OR_MOD` form:

```neume
param prophet.'Cutoff'    = lfo(rate=0.5, depth=0.2, center=0.5)
param prophet.'Resonance' = 0.6
param prophet.'Filter Env' = 0.4
```

The quoted parameter name uses the plugin's reported name (run `plugin params`
to see them). The right-hand side is either a constant or a modulator (`lfo`,
`env`, `cc`, `automate`, ...).

## Open the plugin's native GUI

```text
cargo run --release -p neume-cli -- gui FILE.neu prophet --audio-profile studio.toml
```

The command starts the live runtime and opens the named plugin's editor on
macOS. For a CLAP editor that supports embedded Cocoa, Neume creates it hidden,
reads its preferred size, and sizes the parent before showing it. The window
close button releases the editor. Press Ctrl-C in the terminal to exit the
command. Linux and Windows builds report that native editor windows are
unavailable.

In the TUI: with focus on the track in the plugin pane (F9), `:gui prophet open` and `:gui prophet close` toggle the window.

## See also

- [Reference: bus targets (`vst3`, `clap`)](../reference/bus-targets.md)
- [Reference: declarations (`param`)](../reference/declarations.md)
- Implementation: [`crates/neume-rt/src/clap_host.rs`](https://github.com/neume-dev/neume/blob/main/crates/neume-rt/src/clap_host.rs), [`crates/neume-rt/src/vst3_host.rs`](https://github.com/neume-dev/neume/blob/main/crates/neume-rt/src/vst3_host.rs).
