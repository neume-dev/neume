# Neume Security Policy

Neume is fully prerelease and no public version has been released. This policy
defines a private reporting path and response targets. It does not claim that
an unreleased development snapshot is a supported release.

## Supported versions

| Version or branch | Security status |
| --- | --- |
| Published releases | None exist |
| `main` and development branches | Development snapshots, not supported releases |
| Local forks and modified builds | Not supported by the Neume project |

Before the first public release, fixes will normally be made on the active
development branch. There is no promise of compatibility, backporting, patch
release availability, or a stable deployment window. This table must be
updated when the first release is published.

## Report a vulnerability privately

Use a private
[GitHub Security Advisory](https://github.com/aaronstevenwhite/neume/security/advisories/new)
for suspected vulnerabilities. Include:

- affected commit, component, feature, and platform;
- a concise impact statement and realistic threat model;
- minimal reproduction steps or a private proof of concept;
- relevant logs with credentials and personal data removed;
- known prerequisites, mitigations, or evidence of exploitation; and
- a safe way to coordinate follow-up.

If the private advisory route is unavailable, email
[aaronstevenwhite@gmail.com](mailto:aaronstevenwhite@gmail.com) with
`[NEUME SECURITY]` in the subject. Do not include an active exploit, secret, or
sensitive user data in a public issue. Ordinary bugs without a confidentiality
or integrity impact should follow [SUPPORT.md](SUPPORT.md).

The project does not claim that either private route is continuously monitored
or that the process has completed an exercise. The response targets are:

| Stage | Target |
| --- | --- |
| Receipt acknowledgement | Three calendar days |
| Initial severity and scope assessment | Seven calendar days |
| Status update while unresolved | Every fourteen calendar days |
| Coordinated disclosure decision | After impact and mitigation are understood |

These are targets, not service-level guarantees. A report affecting actively
exposed credentials, release signing, package publication, or known
exploitation should be marked `URGENT` in the private title. Revoke or rotate
credentials through the affected provider immediately when authorized to do
so. Do not wait for a repository response before taking action needed to
protect a system you control.

## What the project treats as security-sensitive

Examples include:

- arbitrary code execution through source, project, extension, plugin, archive,
  or imported-file handling;
- path traversal, unsafe extraction, or unintended file access;
- memory unsafety or undefined behavior at audio, FFI, plugin, or parser
  boundaries;
- bypass of extension capabilities, fuel limits, plugin isolation, or trust
  decisions;
- malicious dependency, release, checksum, or publication behavior;
- disclosure of secrets or private project data;
- denial of service from untrusted input that crosses an intended resource
  bound; and
- misleading security or provenance evidence that could cause unsafe trust.

A crash in an unrestricted local development build is not automatically a
vulnerability. The report should explain which trust boundary or protected
resource is crossed.

## Handling process

The assigned maintainer should:

1. preserve the original report and restrict access;
2. identify a non-conflicted owner for triage and communication;
3. reproduce safely using the minimum necessary data;
4. assess affected commits, artifacts, credentials, and downstream users;
5. choose containment, remediation, tests, and disclosure timing;
6. request a review of the fix without exposing exploit details unnecessarily;
7. publish an advisory when disclosure is appropriate; and
8. record lessons and process corrections without retaining unnecessary
   sensitive data.

Neume has no bug bounty program and cannot promise payment, credit, or a
particular disclosure date. Credit will be discussed with the reporter and
will not be published without consent.

## Coordinated disclosure

The project asks reporters to keep exploit details private while a confirmed
issue is being assessed and corrected. In return, maintainers should provide
useful status updates, avoid unnecessary delay, and explain any requested
embargo. A disclosure should state affected revisions, impact, prerequisites,
mitigation, fixed revisions, and verification evidence.

If maintainers and a reporter cannot agree on timing, each side should state
its safety concerns clearly. This policy does not prohibit a reporter from
following applicable law or a recognized coordinated-disclosure process.

## Security report tabletop checklist

**Status: pending maintainer execution.** This checklist is documentation only.
It must not be marked complete until maintainers perform a dated exercise and
retain a non-sensitive record of the result.

Use synthetic details only. Do not put a real exploit, credential, private
report, or personal information into an exercise record. The maintainer should
retain the detailed record in an access-controlled location and may publish a
short repository note containing only the date, participants who consent to be
named, outcome, and non-sensitive follow-up work.

- [ ] Create a test private advisory without real vulnerability details.
- [ ] Confirm who can receive, acknowledge, and assign the report.
- [ ] Record the test acknowledgement time against the three-day target.
- [ ] Assign a simulated severity, affected surface, and conflict check.
- [ ] Exercise an urgent credential or release-integrity escalation.
- [ ] Draft a containment plan, regression test, and disclosure decision.
- [ ] Confirm confidential evidence is absent from public logs and issues.
- [ ] Close the test advisory or clearly label it as an exercise.
- [ ] Record the date, participants, gaps, owners, and correction deadlines.
- [ ] Update this policy if the reporting path or response targets proved
  inaccurate.

### Dated exercise record template

Copy this template into the exercise record. Replace every placeholder and
leave a field marked `not applicable` when it does not apply. A blank template
is not evidence that the exercise occurred.

```text
Exercise date (YYYY-MM-DD):
Start and end time (UTC):
Coordinator:
Participants and response roles:
Synthetic scenario identifier:
Private route exercised:
Route recipient verified by:
Report sent time (UTC):
Acknowledgement time (UTC):
Three-day acknowledgement target met (yes/no):
Initial assessment time (UTC):
Seven-day assessment target met or simulated (yes/no):
Severity and affected surface:
Conflict check and assigned owner:
Containment and credential action rehearsed:
Regression evidence proposed:
Disclosure decision and rationale:
Sensitive-data handling check:
Observed gaps:
Follow-up owner and deadline for each gap:
Policy or tooling changes required:
Detailed record location and access boundary:
Repository note or decision link:
Final status (pass/fail/follow-up required):
```
