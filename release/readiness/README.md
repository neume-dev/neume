# Release readiness gate

This directory is the fail-closed evidence boundary between release artifact
construction and publication. Pull requests and branch-based manual runs may
build and rehearse artifacts. A tag cannot publish any artifact until one
`release-readiness` job accepts all clean-host and external evidence.

The checked records under `evidence/` intentionally say `not_ready`. They are
honest state, not examples of acceptance. With those records, a tag workflow
must fail at the readiness job and every publication job must remain blocked.

## Candidate identity

The workflow binds every clean-host report to three exact values:

1. the normalized release version produced by the release identity job;
2. the complete 40-digit workflow commit; and
3. the SHA-256 digest of the exact candidate `SHA256SUMS` file.

Readiness records bind the release version and hash their reviewed evidence.
They do not claim to contain their own Git commit hash, which would be an
impossible self-reference. The validate job checks out `GITHUB_SHA` and
uploads the exact records once. The gate consumes only that same-run artifact,
then records each record's SHA-256 under the workflow commit and checksum
manifest in its accepted `release-readiness-result` artifact. Changing the
commit, checksum manifest, report, evidence file, or record after review
invalidates the gate.

## Clean-host reports

Each clean-host job runs the installed rehearsal, then uses
`scripts/verify-release-readiness.py bind-rehearsal` to wrap the report with
the candidate identity. Binding does not upgrade or reinterpret the result.
The current rehearsal reports retain `release_signoff: false` and therefore
remain useful construction evidence but cannot pass the tag gate.

Publication requires exactly these four targets:

- `x86_64-unknown-linux-gnu`
- `x86_64-apple-darwin`
- `aarch64-apple-darwin`
- `x86_64-pc-windows-msvc`

Every source report must have `status: accepted`, `release_signoff: true`, no
blockers, the exact version and target, and artifact digests found in the
candidate checksum manifest.

## External evidence records

The gate requires exactly one version 1 record for each of `REL-007`,
`OPS-001`, `GOV-001`, and `ACC-001`. An accepted record must contain:

- `status: accepted`;
- the exact candidate version;
- a relative path and SHA-256 digest for a reviewed evidence artifact;
- `review.status: approved`;
- one or more named reviewers;
- an RFC 3339 review timestamp; and
- a durable decision reference.

The evidence artifact must be a regular non-symlink file within
`release/readiness/`, no larger than 4 MiB. Records and bound reports are
limited to 1 MiB and reject duplicate or unknown JSON keys. Absolute paths,
parent traversal, malformed checksums, unknown targets, unknown evidence
items, missing files, repeated reports, placeholder text, and any non-ready
state fail closed.

Do not edit a record to `accepted` merely to unblock automation. First perform
the external acceptance, retain the detailed evidence in its appropriate
access boundary, add a safe reviewed evidence artifact here, compute its
digest, and commit the reviewed record before creating the release tag. A
candidate version or record change requires a new review.

## Local verification

Run the adversarial contract suite:

```console
python3 -m unittest discover -s release/readiness/tests -v
```

The current checked records must also fail an otherwise valid readiness run.
That failure is part of the contract.
