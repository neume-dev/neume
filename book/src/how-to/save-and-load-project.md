# Save and load runtime state with `.neume-project`

A `.neu` source captures the composition. Everything you change live -
mixer faders, send levels, mute / solo / arm bits, plugin parameter
values, transport overrides - lives in a separate **project file**
with the `.neume-project` extension.

## File location

By convention the project file sits next to its source:

```
piece.neu
piece.neu.neume-project
```

The project header records `source_file` and `source_sha256` so the
loader can detect drift between the project and the `.neu` it was
saved against.

## CLI

```
# Capture the source's default state to a JSON project file.
neume save-project piece.neu --out piece.neume-project

# Apply a project's overrides through a fresh runtime (validates
# the file end-to-end).
neume load-project piece.neume-project

# Play a source with a project's overrides applied on start.
neume play piece.neu --project piece.neume-project

# Diff two project files (useful in git workflows).
neume diff-project before.neume-project after.neume-project
```

`save-project` writes the source's *default* state (no user mutations
applied); the TUI's `:save-project` writes the *live* state captured
from the audio thread.

## TUI

In composition mode:

- `:save-project` writes the current runtime state to
  `<source>.neume-project` next to the source file.
- `:save-project path/to/custom.neume-project` writes to an explicit
  path.
- `:load-project <path>` opens the source the project names (if not
  already open) and applies its overrides.

The status bar shows a `[*] project drift` badge when the live state
has changed since the last save / load. The drift check runs once per
second.

## File format

The format is documented in
[reference / `.neume-project` format](../reference/project-format.md).
It is plain JSON with sorted fields so two saves of the same state
diff cleanly under git.

## Version compatibility

The schema is versioned by the top-level `version` field. The loader:

- refuses to load a file whose `version` is newer than the running
  binary supports,
- warns and best-effort applies a file whose `version` is older
  (missing fields default to their `Default::default()` value).

SHA mismatches between the project's `source_sha256` and the loaded
source emit a warning and switch the apply path to the safe subset
(mixer state by track name, plugin-parameter overrides by parameter
name); the destructive overrides that depend on track-index or
parameter-id stability are skipped.
