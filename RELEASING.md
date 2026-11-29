# Releasing Neume

A native prerelease candidate is one Git commit, one version, and one `SHA256SUMS` over the artifacts built from that commit. The release workflow rehearses those artifacts on clean hosts. An independent maintainer reviews that candidate before any publisher can run. The browser app and licensed Ableton Extension each have their own development and acceptance work.

Use the [release artifact reference](book/src/reference/release-artifacts.md) for the distribution and platform matrix. Neume's prerelease compatibility policy applies to the language, APIs, schemas, project files, and editor protocol. [Governance](GOVERNANCE.md) names the release authority. [Security](SECURITY.md), [Support](SUPPORT.md), and the [Code of Conduct](CODE_OF_CONDUCT.md) define the reporting and escalation routes.

## Configure the repository

Protect `main` with the regular CI gate. Restrict release tag creation and the four publisher environments to authorized maintainers and release tags. Configure the approval environment before the first tag.

| Environment | What to configure |
| --- | --- |
| `release-acceptance` | Require designated human reviewers, enable **Prevent self-review**, and disable administrator bypass. Allow only release tags. The approval job also checks GitHub's recorded reviewer and rejects missing reviews and reviews from the run initiator. Confirm the repository's plan and visibility support required reviewers before tagging. |
| `pypi` | Register the repository, workflow file `release.yml`, and environment as the PyPI Trusted Publisher. |
| `crates-io` | Follow the [crates.io playbook](docs/maintainers/crates-io.md). The ordinary publisher uses OIDC. Initial crate creation uses a separate protected bootstrap setting and temporary token. |
| `vscode-marketplace` | Provision `VSCE_PAT` in this environment for the configured publisher. |
| `github-pages` | Set the Pages source to GitHub Actions. |

The GitHub Release job receives `contents: write` after the same review gate. Tag provenance and access to the workflow are governed by the repository's tag ruleset and maintainer policy. See [GitHub's environment setup instructions](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments) for plan and repository visibility constraints.

## Prepare the initial public history

The first release starts with one root commit built from the reviewed release
tree. Keep the preparation history in a private Git bundle. Build the root
from the committed tree so ignored local plans and untracked files stay local.

```sh
reviewed=$(git rev-parse main)
tree=$(git rev-parse "${reviewed}^{tree}")
candidate=$(git commit-tree "$tree" -m 'chore(release): cut Neume v0.1.0')
test "$(git rev-parse "${candidate}^{tree}")" = "$tree"
test "$(git rev-list --count "$candidate")" -eq 1
git ls-tree -r --name-only "$candidate"
```

Review the complete candidate file list and the remote's other branches and
tags before replacing `main`. Keep the repository private during this
transition. GitHub can still retain old commit views and references outside
branch history. Review the affected pull requests, forks, and cached views
before changing visibility. [GitHub history cleanup](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/removing-sensitive-data-from-a-repository)

Rehearse the final root on a temporary candidate branch via
`workflow_dispatch`. The branch run builds and exercises the candidate
without publishing. Record the root's SHA and keep using that commit. The
initial root and the preparation tip share a tree hash and have distinct
commit hashes. Use an explicit lease against the reviewed remote tip when
replacing `main` so a concurrent push stops the operation.

## Rehearse the candidate

Version the workspace, Python package, and editor extension together. Tag names use `vMAJOR.MINOR.PATCH` and have to match all three version sources. Check the proposed notes and crate archives locally.

The first release has [reviewed notes](release/notes/v0.1.0.md) in its
tree. The generator uses those exact bytes for the candidate. Later versions
can add their own notes or let the generator summarize commit subjects
since the previous tag.

```console
./scripts/verify-public-packages.sh
./scripts/generate-release-notes.sh 0.1.0 /tmp/neume-release-notes.md HEAD
```

Run the repository checks in [CONTRIBUTING.md](CONTRIBUTING.md). Add `release-candidate` to the candidate PR or dispatch the release workflow on the candidate branch. Each runs the full Linux, macOS, and Windows checks and builds the release artifacts. Version tags run the same checks and build. The installed-artifact rehearsal starts after both pass.

Inspect the notes and artifact manifest. The candidate includes four native archives and four inspected, target-specific VSIX files, three Python wheel distributions, five foundational `.crate` archives, and a documentation archive. Linux wheels and source-built native archives have distinct platform contracts. The installation book gives the exact targets. [Release artifacts](book/src/reference/release-artifacts.md)

On each of the four targets, the rehearsal installs a downloaded archive into a temporary prefix. It probes the CLI, TUI, wheel, and VSIX, renders a first example, resolves a locked audio profile, and activates a Wasm component. The Linux runner also rebuilds a downstream project using the downloaded crates, opens the assembled book and Python API pages, and executes a score in the pinned Csound package. Each observation records the checked asset hashes.

## Review evidence and approve publication

1. Record release authority, the proposed commit and version, delegated permissions, disclosed conflicts, and how each unresolved private security report was handled. Keep confidential details in the security reporting channel.
2. Complete and review the four [readiness records](release/readiness/README.md) for the intended version. REL-007 records the native clean-host matrix and known limitations. OPS-001 includes a supervised eight-hour run. GOV-001 and ACC-001 cover the maintainer exercises and human accessibility checks for the shipped interfaces.
3. Have the authorized release operator create and push an annotated tag pointing to the reviewed release commit.

   ```console
   git tag -a v0.1.0 -m 'Neume v0.1.0'
   git push origin v0.1.0
   ```

4. Open the tag run. The `release-candidate` job validates all four reports and the reviewed records from the tag. Its `release-candidate.json` records the version, commit, checksum manifest digest, report hashes, and external evidence hashes.
5. Have an independent reviewer open the `release-acceptance` environment's candidate artifact. Compare its digest with the preparation job summary, inspect the evidence and release limitations, and approve or reject that deployment. The final gate checks GitHub's approval history for that run and binds the approval to the prepared candidate hash. Treat reruns as new candidates and use a fresh workflow run with a fresh approval.

At present, the four tracked external records say `not_ready`. The construction jobs can run, but preparation fails before it asks for approval. All publishers wait for a successful `release-readiness` job.

## Verify each distribution

GitHub Releases hosts the CLI and TUI archives. PyPI hosts the Python package, the Marketplace hosts the VSIX files, crates.io hosts the foundational Rust packages, and GitHub Pages serves the book and Python API. These jobs can publish concurrently after approval. The crates.io publisher processes dependencies in order and checks the public index digest for each uploaded archive. [Crates.io playbook](docs/maintainers/crates-io.md)

Check the resulting channels against the candidate. Start `neume --version` and `neume-tui --version` on each supported host. Import `neume` from the installed wheel. Open a `.neu` file with each target-specific VSIX and check its language-server version. Open the book and Python API from the published site. Verify the downloadable assets against `SHA256SUMS`.

## Handle a failed release

Keep the candidate, logs, approval result, and registry receipts. Establish which channels accepted which exact asset digests. An existing tag and the assets attached to it are immutable. If publication was partial, publish the correction under a new version after a fresh rehearsal and approval. For crate visibility delays and exact-byte retry behavior inside the same publication job, follow the [crates.io playbook](docs/maintainers/crates-io.md).
