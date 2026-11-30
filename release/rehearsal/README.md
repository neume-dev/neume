# Installed artifact rehearsal

After extracting a native archive, use its `share/neume/rehearsal` directory
to check the installed programs. The fixtures exercise what the release can
read from its own archive on a clean host.

Start with the project specification. The rehearsal uses `neume-project`
to lock it, `neume-rt` to parse the selected audio profile, and `neume-ext`
to activate the sandboxed component. On Linux, it also translates the
open-engine source with the installed CLI and executes it with the pinned
Csound runner. [Project specification](project.neume-spec.toml) ·
[Open-engine score](open-engine.neu)

Check `provenance.json` inside the archive if you need the original location
or digest for a fixture. Archive assembly writes its source path, installed
path, MIT license, SHA-256, and purpose. `acceptance.json` supplies the
starting state for the rehearsal report. A complete report can then be
reviewed as part of a separate release approval.
[Acceptance fixture](acceptance.json) ·
[Release procedure](https://github.com/neume-lang/neume/blob/main/RELEASING.md)
