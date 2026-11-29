# Installed artifact rehearsal

This directory is installed under `share/neume/rehearsal` in every native
archive. The release workflow uses these files only through the extracted
archive path. It never falls back to a source checkout.

The project specification combines existing owners without copying their
schemas. `neume-project` locks the files, `neume-rt` parses the audio profile,
and `neume-ext` activates the sandboxed component. The open-engine source is
translated by the installed CLI and executed by the separately pinned Csound
runner on Linux.

`provenance.json` is generated while the archive is assembled. It records the
repository source, installed path, MIT license, SHA-256 digest, and purpose of
every installed rehearsal asset.

`acceptance.json` defines the starting state for a native rehearsal report.
The runner emits evidence only after the native checks pass. A separate
maintainer records release approval. The licensed Ableton Extension has its
own acceptance work in [ABL-003](../../plans/open-experimental-music-platform-backlog.md#abl-003-ship-a-thin-open-source-ableton-extension).
