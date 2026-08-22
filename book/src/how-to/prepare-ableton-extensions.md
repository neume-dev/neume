# Prepare the Ableton Extensions audit

Neume does not yet claim an Ableton Extensions SDK integration. The first
step is a restricted capability and licensing audit against an exact
compatible beta, not implementation based on inferred endpoint names.

Ableton's [public Extensions page](https://ableton.github.io/extensions-sdk/)
currently states that the SDK works only with the Live 12.4.5 public beta.
The repository's recorded SDK toolchain baseline requires the Suite edition
and Node 24.16.0 or later.

## Obtain the prerequisites

Join Ableton's beta program, install the latest compatible Suite beta, and
download the matching SDK and documentation through the authorized channel.
Keep the SDK outside the Neume repository. Do not put its contents in shell
logs, public issues, CI artifacts, or source control.

## Run the content-blind preflight

From the repository root, run:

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

Only then may a maintainer check in a reviewed public matrix and choose the
handoff used by the thin Extension. MIDI export, Max for Live, Link, and Link
Audio are distinct capabilities and cannot substitute for SDK round-trip
evidence.

## Verify the preflight itself

```console
python3 -m unittest discover -s scripts/tests \
  -p 'test_ableton_extensions_preflight.py' -v
```

These tests use temporary fake bundles and SDK directories. They never need
the restricted SDK.
