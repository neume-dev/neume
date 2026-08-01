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

Ableton Extension acceptance is not represented by these fixtures. It remains
blocked by ABL-003 and is recorded as blocked in `acceptance.json` and every
rehearsal report.
