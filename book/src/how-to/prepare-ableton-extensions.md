# Prepare the Ableton Extensions audit

The *Extensions SDK* is Ableton's interface for tools that read or edit a
Live Set. To establish which edits Neume can support, we need to review
the capabilities and license terms for one exact SDK release and Live build.

Ableton lists Live 12.4.5 public beta and subsequent beta releases. The
repository's recorded toolchain baseline calls for the Suite edition and
Node 24.16.0 or later. [Ableton Extensions SDK][extensions]

## Obtain the prerequisites

Join Ableton's beta program, install a compatible Suite beta, and download
the SDK and documentation for that build through the authorized channel.
Keep the SDK outside the Neume repository. Do not put its contents in shell
logs, public issues, CI artifacts, or source control.

## Run the content-blind preflight

From the repository root, run the probe with the path to your Live app and
the SDK directory. To review a Live 13 beta, substitute its app path.

```console
./scripts/ableton-extensions-preflight.py \
  --live-app "/Applications/Ableton Live 12 Suite Beta.app" \
  --sdk-path "/absolute/private/path/to/ableton-extensions-sdk" \
  --require-ready
```

The probe reads the public macOS application bundle metadata and runs
`node --version`. For the SDK path, it only checks the directory entry. It
does not list or read any SDK file. A symlink is rejected so the retained
evidence names the direct access boundary.

Set `ABLETON_LIVE_APP` and `ABLETON_EXTENSIONS_SDK` to avoid repeating paths.
Use `--output new-record.json` to retain a report. Existing evidence is never
overwritten.

On Windows, supply the four values from the installed build using
`--live-version`, `--live-build`, `--live-edition`, and
`--live-channel public_beta`, along with `--sdk-path`.

## Interpret the result

The JSON result has one of two statuses:

- `blocked` identifies each missing or incompatible prerequisite;
- `ready_for_restricted_audit` permits the authorized audit to begin.

Neither status completes ABL-001. Every report fixes
`abl_001_complete` to `false` and lists the call-level matrix, licensing
review, and actual Live round trip as unfinished gates.

## Complete the authorized review

Use the capability and licensing worksheets under
`integrations/ableton-extensions` inside the approved access boundary. For
each musical area, verify invocation context, reads, writes, identity,
revision behavior, user approval, undo or transaction behavior, limits, and
errors. Record unknown or unstable behavior explicitly.

The licensing review must decide which Neume-authored source, generated types,
fixtures, compiled artifacts, API summaries, logs, and build outputs may be
distributed. Restricted source and descriptions remain private unless the
review explicitly permits them.

Use the reviewed matrix to choose the handoff used by the thin Extension.
On a Live 13 beta, check MIDI Notes clips and Step Sequencer clips separately.
The actual round trip should capture the selected scope, preview and apply
an edit, reread the affected objects, then verify undo and redo in Live.
For transport control today, use the [Max for Live example][osc].

## Verify the preflight itself

```console
python3 -m unittest discover -s scripts/tests \
  -p 'test_ableton_extensions_preflight.py' -v
```

These tests use temporary fake bundles and SDK directories. They never need
the restricted SDK.

[extensions]: https://ableton.github.io/extensions-sdk/
[osc]: control-neume-from-ableton-live.md
