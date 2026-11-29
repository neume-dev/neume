# Release readiness gate

The release workflow records two facts before it publishes. The `release-candidate` job verifies how the exact installed artifacts performed and which external evidence was reviewed. The `release-readiness` job records a separate maintainer's approval of that candidate.

## Prepare the candidate

On each supported host, the rehearsal writes an unsigned report. `bind-rehearsal` binds it to the version, the complete workflow commit, and the SHA-256 digest of the candidate `SHA256SUMS`. Asset claims have to match that manifest. An unresolved blocker for a shipped surface fails the report.

Preparation requires complete reports for Linux x86-64, macOS Intel, macOS Apple silicon, and Windows x86-64. It also requires approved and byte-verified records for REL-007, OPS-001, GOV-001, and ACC-001. The job writes `release-candidate.json` with the exact report and record digests and advertises the candidate's digest in the workflow summary.

## Record the external reviews

For each item in `evidence/`, retain the actual acceptance evidence in its appropriate access boundary, then commit an approved release record and the safe evidence artifact it names. Use the candidate version, a relative artifact path, the artifact SHA-256, named reviewers, a review timestamp, and a durable decision reference. The artifact must be a regular file within this directory. The verifier rejects path escapes, symlinks, large inputs, unknown keys, placeholders, and stale evidence.

| Record | Evidence a reviewer needs |
| --- | --- |
| REL-007 | Review of the four-host installed native artifacts, their recorded checksums, and the known limitations supplied with the prerelease. |
| OPS-001 | A supervised eight-hour run with identified hardware, versions, topology, recovery and anomaly dispositions, and reviewed public-safe logs. |
| GOV-001 | Monitored contacts and dated security and governance tabletop exercises. |
| ACC-001 | Clean-host keyboard, screen reader, physical-terminal, and perception checks for the shipped interfaces. |

The records checked into this repository currently say `not_ready`. To change a record, complete its external work and obtain approval. When the evidence or candidate version changes, review it again. [Evidence schema](evidence.schema.json) · [Stage soak](../../ops/stage-soak/README.md)

The Live 13 and licensed Ableton Extensions SDK acceptance remains open in ABL-001, ABL-003, and ABL-004. It belongs to the later Ableton Extension release. [Ableton Extensions preflight](../../integrations/ableton-extensions/README.md)

## Approve the exact run

Configure the `release-acceptance` environment with designated required reviewers, self-review prevention, no administrator bypass, and deployment limited to release tags. The environment's deployment URL opens the prepared candidate artifact. A reviewer can use its digests to verify the reports and records before approving.

The gate reads the approval history for the same GitHub run. A human other than the initiator must have approved the matching environment. The gate fails for missing approvals, rejections, mismatched candidate bytes, and attempts to reuse approval on a rerun. Its result records the run number, reviewer accounts, and prepared candidate digest. Publishers consume the artifacts from that same run.

Run the contract tests locally with `python3 -m unittest discover -s release/readiness/tests -v`. Local validation can verify files and test the approval contract. In a release, GitHub supplies authenticated approval history after the protected environment clears. [Release procedure](../../RELEASING.md)
