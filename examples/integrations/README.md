# External integration examples

Examples here exercise software or hardware outside the Neume workspace.
Their source must parse without the dependency present, but playback can
require a particular plug-in, device, port, preset, or path.

Keep each integration and its captured metadata together. Portable tutorial
programs belong in `../book/`; portable finished works belong in
`../compositions/`.

## Available integrations

- `pure-data/` contains a checked bidirectional reference for Pure Data
  vanilla `0.56-5`. It composes the existing OSC event output, OSC control
  input, endpoint publication, and OSCQuery discovery.
- `vst3/prophet5-fugue/` contains a machine-specific Arturia Prophet-5 V
  routing study and its captured parameter metadata.
