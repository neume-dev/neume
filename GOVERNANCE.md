# Neume Governance

Neume is an unreleased project under active architectural development. This
governance model favors documented technical decisions and clean prerelease
changes. It does not create compatibility rights or promise that a proposal
will be accepted.

## Principles

Project decisions should:

- serve musicians and composers without treating one tradition as universal;
- preserve coherent abstractions and explicit dependency direction;
- prefer a clean breaking change over prerelease compatibility scaffolding;
- wire sound existing abstractions instead of discarding them for convenience;
- include tests, documentation, migration of repository-owned material, and
  deletion of superseded paths;
- separate evidence from aspiration; and
- record material reasoning where contributors can inspect it.

## Roles

### Contributor

Anyone who reports a problem, proposes a design, writes code or documentation,
reviews a change, tests an artifact, or participates constructively is a
contributor. Contributors may propose and discuss decisions. Contribution does
not by itself grant merge, moderation, security, or release authority.

### Reviewer

A reviewer is a contributor asked to assess a change in an area they
understand. Reviewers check scope, correctness, architecture, tests,
documentation, safety boundaries, and conflicts with concurrent work. A review
approval is technical evidence for a maintainer. It is not independent merge
or release authority unless the reviewer also has that role.

### Maintainer

A maintainer has repository authority to merge changes, moderate project
spaces, appoint reviewers, and make recorded project decisions. The repository
owner is the current maintainer and release authority. Additional maintainers
must be appointed through a documented governance decision that states their
scope and permissions.

Maintainers must protect confidential reports, disclose conflicts, preserve
decision records, and avoid claiming evidence that has not been produced.

An appointment, delegation, scope change, leave, or removal must have a dated
record naming the affected role, permissions, effective date, decision owner,
and any expiry or review date. Access to repository settings, publication
services, signing material, and confidential reports must match that record.
Changing a title in this document alone does not grant or revoke provider
access.

## Decision process

Routine corrections and well-scoped implementation work may be decided in a
pull request. A material decision requires a durable issue, pull request, or
repository document that records:

1. the problem and affected users;
2. constraints and relevant existing abstractions;
3. options considered, including meaningful objections;
4. dependency direction, ownership, and deletion or migration work;
5. safety, security, accessibility, and tradition-specific implications;
6. tests and acceptance evidence;
7. the decision, responsible maintainer, and date; and
8. unresolved risks and follow-up owners.

Material decisions include language semantics, public APIs, persistence,
security or conduct policy, crate ownership, release process, maintainer
appointments, and decisions that substantially constrain future architecture.

The preferred process is reasoned consensus. Consensus does not require every
participant to prefer the result. It requires that important objections are
heard and the decision record explains why the selected option best satisfies
the stated constraints. If consensus is not available, a non-conflicted
maintainer decides and records both the decision and dissent.

## Conflicts of interest

Participants must disclose a material personal, financial, employment, vendor,
or close-collaborator interest when it could affect a decision. A conflicted
maintainer may provide facts and technical analysis but should not be the sole
final decision maker. The repository owner should appoint a non-conflicted
reviewer or state publicly why independent review is not currently available.

Conduct and vulnerability reports follow their confidential policies and must
not be moved into a public governance record.

## Appeals

A contributor may appeal a material decision when there is significant new
evidence, a factual error, an undisclosed conflict, or a failure to follow this
process. The appeal should link the original record, identify the precise
problem, and propose a remedy. Repeating a preference without new evidence is
not an appeal.

A non-conflicted maintainer should decide the appeal and append the result to
the original record. When no independent maintainer exists, the repository
owner may appoint a named independent reviewer for advice, but final repository
authority remains with the owner. That limitation must be documented.

## Merge and release authority

Only a maintainer may merge to a protected project branch. Only the repository
owner or a maintainer explicitly delegated release authority may authorize and
push a release tag or approve publication credentials and environments.

A release delegation must be recorded before use. The record names the
delegate, exact authority, effective date, expiry or revocation condition, and
the maintainer who granted it. A delegation to prepare or review artifacts does
not imply authority to tag or publish them.

Release authority must verify the requirements in [RELEASING.md](RELEASING.md),
the private security status, version identity, checksums, and construction
evidence. A reviewer, automation result, or passing test does not independently
authorize publication. A failed or partially published release follows the
failure process in the release guide.

## Inactivity and succession

A maintainer who expects to be unavailable for thirty days should document a
temporary delegate and the delegate's scope when practical. A maintainer who
has not participated in project decisions for ninety days may be recorded as
inactive after a public attempt to contact them and a thirty-day response
period.

Inactive status removes no legal ownership automatically. Repository ownership,
package ownership, signing access, and publication credentials may be
transferred only by someone authorized by the relevant service. A succession
decision must name the new maintainer, permissions, credential-transfer plan,
effective date, and any unresolved access risk. Contributors must not infer
authority from silence or appoint themselves by editing this document.

If the sole maintainer is unexpectedly unavailable, contributors may continue
to prepare reviewable changes in forks but must not claim an official release
or project decision. Emergency security actions should use provider-level
credential revocation and the process in [SECURITY.md](SECURITY.md).

## Governance decision tabletop checklist

**Status: pending maintainer execution.** This checklist is documentation only.
It must not be marked complete until maintainers perform a dated exercise and
retain its decision record.

Use a synthetic proposal that is complex enough to test the process but does
not expose a confidential conduct or security matter. The public record may
name willing participants and should preserve the substantive options,
decision, dissent, appeal, and follow-up work.

- [ ] Choose a simulated material proposal with at least two credible options.
- [ ] Name the decision owner, reviewers, affected users, and repository scope.
- [ ] Record existing abstractions and dependency direction.
- [ ] Identify a simulated conflict and exercise recusal or independent review.
- [ ] Record evidence, dissent, safety implications, and unresolved risks.
- [ ] Make and date a decision with acceptance checks and follow-up owners.
- [ ] Exercise an appeal based on new evidence or a procedural defect.
- [ ] Determine whether the decision affects release authority or readiness.
- [ ] Confirm confidential conduct or security information stayed private.
- [ ] Record gaps, correction owners, and deadlines, then update this policy if
  the documented process proved inaccurate.

### Dated exercise record template

Copy this template into a durable issue, pull request, or repository document.
Replace every placeholder and mark inapplicable fields explicitly. A blank
template is not evidence that the exercise occurred.

```text
Exercise date (YYYY-MM-DD):
Start and end time (UTC):
Coordinator:
Decision owner:
Reviewers and roles:
Synthetic proposal identifier:
Affected users and repository scope:
Existing abstractions and dependency direction:
Option A, benefits, costs, and deletion work:
Option B, benefits, costs, and deletion work:
Additional options considered:
Safety, security, accessibility, and tradition implications:
Evidence and acceptance checks:
Declared conflicts:
Recusal or independent-review action:
Consensus status and material dissent:
Decision, rationale, responsible maintainer, and date:
Release-authority effect:
Simulated appeal basis:
Appeal reviewer, result, rationale, and date:
Unresolved risks:
Follow-up owner and deadline for each risk or gap:
Confidential-information check:
Policy or tooling changes required:
Durable record link:
Final status (pass/fail/follow-up required):
```
