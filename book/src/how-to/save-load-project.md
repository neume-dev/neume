# Save and load a runtime project

Suppose you've moved a fader and found a plugin setting you want to
use tomorrow. Save a *performance snapshot* from the running session.
The snapshot names the source and any recorded WAV takes, so keep
those files with it. If you're choosing a sound card for a locked
project, use the specification and lock for that part of the setup.
[Project specification](../reference/project-specification.md)

## Save the current state

In the TUI, enter `:save-project state.json` after you make the
changes you want. To see what was saved, open the file and find your
bus under `tracks`. A native plugin state capture can interrupt
audio briefly.

To get a baseline you can compare with that snapshot, save directly
from the same score at the command line.

```console
neume project save FILE.neu --output baseline.json
```

This creates a fresh session without opening an audio stream. Thus
its plugin and mixer settings come from the score and their defaults.
When a plugin supports native state capture, the snapshot includes
that payload as well as parameter values. Check the diagnostic if
capture failed or the plugin lacks that interface.

## Load a project

```console
neume project load state.json --audio-profile studio.toml
```

The CLI finds the score referenced by the snapshot, then restores plugin
state for matching plugins and applies the captured settings. Check the
source digest diagnostic if you've edited the score since making the
snapshot. Neume reports a mismatch and continues.

To restore settings in an open TUI session, enter `:load-project state.json`.
Watch the fader you changed. It should return to the saved level. The
position of the playhead belongs to the running session, so it stays
where it was.

## Diff two snapshots

```console
neume project diff baseline.json state.json
```

If all you moved was one fader, look for a change in that track's level.
Plugin parameter differences and send levels appear here too.

## Schema

A snapshot records the source path and digest, transport settings
such as tempo and launch quantization, track and group settings, and
captured plugin and synth state. Sends and saved takes belong to
individual tracks. For field names, size limits, and native plugin
fingerprints, see the [project file schema](../reference/project-format.md).

Use the same Neume version to save and load the snapshot. If the
prerelease format changes, recreate the snapshot with the new version.
If a replacement plugin has a different native ID or fingerprint,
check the diagnostic and restore compatible parameter values separately.
[Upgrade a prerelease installation](upgrade-prerelease.md) ·
[Project commands](../reference/cli.md)
