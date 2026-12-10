# CI and releases

> Status: **Draft**

This file covers how changes are checked and how a release is cut and built:
the PR checks, the version and the version check, the release tool, the tag
on merge with the release build, and the Copr build. It is MVP area 6,
[CI and releases](../product/mvp.md#6-ci-and-releases-req-rel), which follows
Kinoteka's model _(My call.)_; the Copr package itself (what it installs and
depends on) is specified by area 5 (packages, `REQ-PKG`). Points marked
_(My call.)_ come from the MVP with that mark.

Throughout, nothing is committed or pushed to `master` directly: every change,
the version bump included, goes through a pull request. The only thing CI
writes to the repository is a release tag.

## REQ-REL-001: PR checks

GitHub Actions runs the PR checks on every pull request and on every push to
`master`, in a Fedora container, so the libraries the service builds against
are the ones Fedora ships. The checks are formatting, Clippy with warnings as
errors, the tests, `qmllint` on the widget, building the source RPM, and the
version check (REQ-REL-002). _(My call for the list.)_ Each check joins the PR
checks in the plan that first gives it something to check (`qmllint` with the
widget, the source RPM with the RPM spec, the version check with the release
tool). Before them, on a pull request, the title check fails if the title is
in the _Conventional Commits_ style, since titles become the commits on
`master` that the changelog is made from. (Owner decision, 2026-12-10.)

**Acceptance criteria**

- **AC-REL-001.1** Opening or updating a pull request, and pushing to
  `master`, each start the PR checks; pushing to any other branch does not.
- **AC-REL-001.2** The PR checks run in a Fedora container, on a Linux
  runner.
- **AC-REL-001.3** The PR checks run `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test`, `qmllint` on
  every QML file under `widget/`, a build of the source RPM from the RPM
  spec, and the version check, and fail if any one of them fails.
- **AC-REL-001.4** The PR checks pass on `master` (exit criterion 5).
- **AC-REL-001.5** On a pull request, the title check runs first; if the title
  starts with a lowercase type, an optional scope in brackets, an optional `!`
  and `: ` (such as `fix:` or `feat(ui):`), it fails and the other checks do
  not run. A push to `master` has no title check.

## REQ-REL-002: Version

Kuantum has one version, `X.Y.Z` (SemVer), kept in `Cargo.toml`. Every other
file that carries the version holds a copy: at least the widget's metadata and
the RPM spec, and every file the release tool lists as carrying the version.
The version check is a command of the release tool (suggested form:
`cargo xtask check-version`) that compares them. The service reports its
version at runtime, and the widget knows its own from its metadata, so each
can tell the other's (D-1.3; what the popup shows when they differ is
REQ-POP's).

**Acceptance criteria**

- **AC-REL-002.1** The version check succeeds when every file the release
  tool lists carries the same version as `Cargo.toml`, and fails otherwise,
  naming each file that disagrees with the version it found and the one it
  expected.
- **AC-REL-002.2** The version check fails, naming the file, when a listed
  file is missing or carries no version.
- **AC-REL-002.3** The list includes at least `Cargo.toml`, `Cargo.lock`, the
  widget's metadata and the RPM spec, and is the same list the release tool
  writes (AC-REL-003.4), so a file added to it is both bumped and checked.
- **AC-REL-002.4** The service reports the version in `Cargo.toml` over
  D-Bus, and the widget's metadata carries the same version.

## REQ-REL-003: Preparing a release

The release tool is run by the owner as `cargo xtask release <part>`, with
`<part>` one of `major`, `minor` or `patch`. It bumps the version in every
file that carries one and opens the release pull request; it never commits or
pushes to `master`.

**Acceptance criteria**

- **AC-REL-003.1** The new version is the next SemVer version of the one in
  `Cargo.toml` for the given part: `major` turns `1.4.2` into `2.0.0`,
  `minor` into `1.5.0`, `patch` into `1.4.3`. Any other argument is refused,
  changing nothing.
- **AC-REL-003.2** The tool fetches from `origin` and refuses, changing
  nothing, unless the current branch is `master`, the working tree is clean
  (no staged, unstaged or untracked changes), and local `master` is identical
  to `origin/master`.
- **AC-REL-003.3** The tool refuses, changing nothing, when the tag `vX.Y.Z`
  or the branch `release/vX.Y.Z` for the new version already exists.
- **AC-REL-003.4** The tool writes the new version to every file it lists as
  carrying one, then runs the version check, and stops without committing if
  the check fails.
- **AC-REL-003.5** The tool commits the change as "Release vX.Y.Z" on a new
  branch `release/vX.Y.Z`, pushes that branch and opens a pull request from it
  to `master`: the release pull request.
- **AC-REL-003.6** The tool pushes no commit to `master` and creates no tag.
- **AC-REL-003.7** The README describes how to cut a release with the tool.

## REQ-REL-004: Tagging a release

When a release pull request is merged, a workflow creates the release tag on
the merge commit, and the tag starts the release build. The release build
checks the tag against the version and publishes a GitHub release for the tag
with the source tarball, which includes the vendored Rust dependencies
(REQ-PKG). A `v*` tag pushed by hand also starts the release build.

**Acceptance criteria**

- **AC-REL-004.1** When a push to `master` changes the version in
  `Cargo.toml` to `X.Y.Z` and no tag `vX.Y.Z` exists, the workflow creates
  the annotated tag `vX.Y.Z` on that commit and the release build runs for
  it.
- **AC-REL-004.2** When the tag `vX.Y.Z` already exists, or the push does not
  change the version in `Cargo.toml`, the workflow creates no tag and starts
  no release build; so merging a release pull request a second time creates
  nothing.
- **AC-REL-004.3** The workflow writes nothing to the repository except the
  tag: no commit, no branch.
- **AC-REL-004.4** Pushing a `v*` tag by hand starts the release build.
- **AC-REL-004.5** If the tag is not exactly `v` followed by the version in
  `Cargo.toml`, or the version check fails, the release build stops before
  building anything and creates no release and no Copr build.
- **AC-REL-004.6** The release build creates a published (not draft) GitHub
  release named after the tag, with the source tarball attached; the tarball
  builds without network access. A release that already exists for the tag
  is not created again.

## REQ-REL-005: Copr build

The release build submits the tagged sources to Copr, which builds the
`kuantum` RPM for every Fedora release the Copr project supports. Copr builds
only release tags, never a branch push. The builder chooses between Copr's
webhook and `copr-cli` with a token kept in GitHub's secrets.

**Acceptance criteria**

- **AC-REL-005.1** For each release tag, the release build starts one Copr
  build of exactly the tagged sources, for every Fedora release and
  architecture the Copr project is set up for.
- **AC-REL-005.2** Pushes to branches, `master` included, and pull requests
  start no Copr build.
- **AC-REL-005.3** The release build fails if the Copr build fails for any
  Fedora release or architecture.
- **AC-REL-005.4** The Copr token is read from GitHub's secrets and never
  appears in the repository or in a workflow's log.
- **AC-REL-005.5** Running the release tool on an up-to-date `master` and
  merging the release pull request it opens produces a Copr build of the new
  version for every supported Fedora release, with no other manual step, and
  `dnf upgrade` on the owner's Fedora then installs it (exit criterion 4).
  _(My call.)_

## Open questions

None at the moment.
