# Host CLAP and VST3 plugins

A plugin instrument receives its notes through a bus. I'll use a Prophet 5 V
for the example. First find the installed bundle and the class you want to
load. The *class ID* matters because a single bundle can contain several
plugins.

## List installed plugins

```console
neume plugin list '/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3'
neume plugin list '/Library/Audio/Plug-Ins/CLAP/DrumMachine.clap'
```

These commands print the classes in the bundle you specify. Substitute the
path on your machine. Use the class ID from the listing in the corresponding
bus. Here is the VST3 bus and a voice to play through it.

```neume
bus prophet : vst3 '/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3' plugin '41727475-4156-4953-5052-4F3550726F63'
voice lead on prophet = "c4 e4 g4 c5"
```

You can append `preset 'PATH.vstpreset'` to load a VST3 preset for that
class. For CLAP, use a `clap` bus and the ID reported in its bundle.

```neume
bus dr : clap '/Library/Audio/Plug-Ins/CLAP/DrumMachine.clap' plugin 'com.foo.DrumMachine'
```

A CLAP instrument receives notes on its first compatible note input, in the
CLAP or MIDI 1 dialect it declares. Audio port 0 supplies the track's stereo
signal. Auxiliary inputs get silence, and the auxiliary outputs have buffers
but are left out of the mix. If your plugin has a mixer, check that you've sent
its sound to that main output. [Bus targets](../reference/bus-targets.md)

## List a plugin's parameters

```console
neume plugin params '/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3' '41727475-4156-4953-5052-4F3550726F63'
```

For each exposed parameter, you'll see its index, name, default and range.
Copy the name from the output, including spaces. That name is what the score
uses to address the parameter.

## Map parameters in the source

Start by holding the resonance at a fixed value. Then give the filter
frequency a low-frequency oscillator so it varies as the notes play.

```neume
param prophet.'Filter Resonance' = 0.6
param prophet.'Filter Frequency' = lfo(rate=0.5, depth=0.2, center=0.5)
```

If you hear the four notes but the filter stays put, check the names against
`plugin params` and confirm you're editing the bus the voice plays through.
[Parameter declarations](../reference/declarations.md#param-mapping) ·
[Prophet 5 V example score](https://github.com/neume-lang/neume/blob/main/examples/integrations/vst3/prophet5-fugue/score.neu)

## Open the plugin's native GUI

On macOS, use `gui` to start Neume's live runtime and open the plugin editor.
Here `lead` is the track name. Its notes go to the `prophet` bus.

```console
neume gui piece.neu lead --audio-profile studio.toml
```

For CLAP this needs a plugin with an embedded Cocoa editor. Closing the window
releases the editor. Ctrl-C stops the command. Linux and Windows report that
native editor windows are unavailable. In the macOS TUI, use F9 to focus the
plugin pane and `:gui open lead` or `:gui close lead` to manage the window.

## Preserve the plugin's current native state

The preset in the source is what the plugin starts from. When you've changed
its controls in a running TUI session and want to reopen that sound, enter
`:save-project piece.neume-project`. Load that snapshot with the CLI or
with `:load-project piece.neume-project` in the TUI.

```console
neume project load piece.neume-project --audio-profile studio.toml
```

CLAP plugins need to expose `clap.state` for this to save their native state.
For VST3, Neume saves the component and controller state separately and
restores them in the format's required order. Keep the same plugin installed.
The snapshot holds the state bytes and checks the authored plugin identity
and native ID on load. If the state is unavailable or incompatible, Neume
reports it and restores the parameter overrides whose identities it can
resolve. [Save and load a runtime project](save-load-project.md)
