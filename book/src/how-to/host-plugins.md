# Host CLAP and VST3 plugins

To play a voice through a CLAP or VST3 plugin instead of the built-in synth, declare a bus with the plugin target:

```neume
bus prophet : vst3 '/Library/Audio/Plug-Ins/VST3/Prophet 5 V.vst3' plugin 'Prophet5' preset 'Lead 1'
voice lead on prophet = "c4 e4 g4 c5"
```

`vst3 'PATH'` loads the plugin bundle. Optional `plugin 'CLASS_ID'` selects a specific plugin class inside the bundle (a VST3 bundle can host multiple plugins). Optional `preset 'NAME'` loads a named preset on instantiation.

The same shape works for CLAP:

```neume
bus dr : clap '/Library/Audio/Plug-Ins/CLAP/DrumMachine.clap' plugin 'com.foo.DrumMachine'
```

## List installed plugins

```text
cargo run --release -p neume-cli -- plugin-list /Library/Audio/Plug-Ins/VST3/Prophet5.vst3
cargo run --release -p neume-cli -- plugin-list /Library/Audio/Plug-Ins/CLAP/DrumMachine.clap
```

Prints the plugin classes inside each bundle.

## List a plugin's parameters

```text
cargo run --release -p neume-cli -- plugin-params /path/to/Plugin.vst3 --plugin 'PluginClassId'
```

Prints every parameter the plugin exposes, with index, name, default value, and value range.

## Map parameters in the source

Use the `param BUS.'PARAM_NAME' = VALUE_OR_MOD` form:

```neume
param prophet.'Cutoff'    = lfo(rate=0.5, depth=0.2, center=0.5)
param prophet.'Resonance' = 0.6
param prophet.'Filter Env' = 0.4
```

The quoted parameter name uses the plugin's reported name (run `plugin-params` to see them). The right-hand side is either a constant or a modulator (`lfo`, `env`, `cc`, `automate`, ...).

## Open the plugin's native GUI

```text
cargo run --release -p neume-cli -- gui FILE.neu --track prophet
```

Boots the live runtime against the file, opens the named plugin's native GUI as a window managed by the engine. macOS uses NSWindow + NSView via the workspace's `objc2` bindings. Press the window's close button or send Ctrl-C to exit.

In the TUI: with focus on the track in the plugin pane (F9), `:gui prophet open` and `:gui prophet close` toggle the window.

## See also

- [Reference: bus targets (`vst3`, `clap`)](../reference/bus-targets.md)
- [Reference: declarations (`param`)](../reference/declarations.md)
- Implementation: [`crates/neume-rt/src/clap_host.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/clap_host.rs), [`crates/neume-rt/src/vst3_host.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/vst3_host.rs).
