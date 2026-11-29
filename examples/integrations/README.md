# External integration examples

Examples here exercise software or hardware outside the Neume workspace.
Their source must parse without the dependency present, but playback can
require a particular plug-in, device, port, preset, or path.

Keep each integration and the metadata it needs together. Portable tutorial
programs belong in `../book/`. Portable finished works belong in `../compositions/`.

## Available integrations

- `pure-data/` contains a checked bidirectional reference for Pure Data
  vanilla `0.56-5`. It composes the existing OSC event output, OSC control
  input, endpoint publication, and OSCQuery discovery.
- `vst3/prophet5-fugue/` routes a fugue through three Arturia Prophet-5 V
  instances. Set the VST3 bundle paths for your installation and use
  `neume plugin params` to inspect the installed class.
