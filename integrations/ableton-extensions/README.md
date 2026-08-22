# Ableton Extensions audit boundary

This directory prepares ABL-001 without copying, summarizing, or guessing any
access-gated Ableton Extensions SDK material. It is not an Extension and does
not claim that Neume can edit a Live Set through the SDK yet.

Ableton's public landing page states that the Extensions SDK works only with
the Live 12.4.5 public beta. The repository's recorded SDK toolchain baseline
also requires Node 24.16.0 or later. The SDK and its documentation must be
obtained by an authorized maintainer through Ableton's beta program and kept
outside this repository until the licensing review says what may be shared.

## Run the prerequisite preflight

Pass the access-gated SDK directory by path. The probe performs `lstat` on
that directory and deliberately does not enumerate or read its contents.

```console
./scripts/ableton-extensions-preflight.py \
  --live-app "/Applications/Ableton Live 12 Suite Beta.app" \
  --sdk-path "/absolute/private/path/to/ableton-extensions-sdk" \
  --require-ready
```

You can set `ABLETON_LIVE_APP` and `ABLETON_EXTENSIONS_SDK` instead. The
command writes JSON to standard output. Use `--output PATH` to retain a new
evidence record. It refuses to overwrite an existing record.
The report contract is [`preflight.schema.json`](./preflight.schema.json).

`blocked` means at least one prerequisite is absent or incompatible.
`ready_for_restricted_audit` means only that the authorized call-level and
licensing review can begin. Every report contains `abl_001_complete: false`.
The script cannot mark the backlog item complete.

The current local record is
[`evidence/local-preflight-2026-08-22.json`](./evidence/local-preflight-2026-08-22.json).
It records Suite 12.4, Node 24.10.0, and no supplied SDK path, so the audit
remains blocked.

## Conduct the restricted audit

When all prerequisites pass, an authorized maintainer should complete
[`CAPABILITY-MATRIX.md`](./CAPABILITY-MATRIX.md) and
[`LICENSING-REVIEW.md`](./LICENSING-REVIEW.md) inside the access boundary
approved by Ableton. Do not paste endpoint names or restricted excerpts into
public issues, commits, logs, or build artifacts.

Only a reviewed distributable result may enter this repository. It must state
the exact Live build, SDK release, invocation context, verified operations,
limits, transaction and undo behavior, transport permissions, unsupported
operations, and redistribution decision. Unknown fields remain unknown. A
MIDI export or Link Audio exchange is not SDK round-trip evidence.

## Test the preflight contract

```console
python3 -m unittest discover -s scripts/tests -p 'test_ableton_extensions_preflight.py' -v
```

The tests cover numeric version comparison, missing prerequisites, the narrow
ready state, stable versus beta channels, SDK symlink rejection, the explicit
no-content-inspection field, timestamp validation, and immutable evidence
output.
