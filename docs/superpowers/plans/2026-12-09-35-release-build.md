# Tag, Release and Copr Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 35 of [the MVP index](2026-12-09-00-mvp-roadmap.md): merging
a release pull request tags `vX.Y.Z`; the tag builds a GitHub release with
the source tarball and starts a Copr build for every supported Fedora.

**Architecture:** Two workflows, as Kinoteka's plans 25 and 31.
`tag-release.yml` (on push to `master`) runs `cargo xtask release-tag` and
pushes the tag when the version changed. `release.yml` (on `v*` tags and
called by `tag-release.yml`) checks the tag against `Cargo.toml`, runs
`cargo xtask dist`, builds the SRPM, creates the GitHub release with the
tarball and SRPM, and submits the SRPM to Copr with `copr-cli` and a token
in the repository's secrets _(plan's call: `copr-cli build` with the SRPM
builds exactly the tagged sources; a webhook would build from git and need
`cargo vendor` at Copr)_.

**Tech Stack:** GitHub Actions, `copr-cli`, `gh`.

**Spec:** REQ-REL-004, REQ-REL-005; REQ-PKG-001.1; exit criterion 4.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Before this plan: the owner has created the Copr project (name agreed in
  plan 31) with chroots for every supported Fedora release, x86_64 and
  aarch64, "follow Fedora branching" on, and stored the Copr API config as
  the secret `COPR_CONFIG`. If not, stop and ask.
- `cargo xtask release-tag`: prints `vX.Y.Z` when `HEAD`'s version differs
  from `HEAD^1`'s and the tag doesn't exist on `origin`; prints nothing
  otherwise; exit 1 when carriers disagree (Kinoteka's plan 31 semantics).
- `release.yml` fails, creating nothing, when the tag isn't `v` + the
  `Cargo.toml` version, or the release already exists.
- `copr-cli build <project> <srpm>` waits for the build and fails the job
  if any chroot fails.

## Review Focus

- **A tag pushed by hand** still runs `release.yml` → its own `push: tags`
  trigger.
- **The release PR merged when the tag exists** → nothing happens →
  `release-tag` prints nothing.
- **A Copr chroot failing** (aarch64) → the job fails and the GitHub
  release still exists; rerunning the job resubmits → the release step
  skips an existing release, the Copr step runs again.
- **The token leaking** into logs → only written to `~/.config/copr` from
  the secret, never echoed.
- **Copr building for an old Fedora** the package can't support → chroots
  match REQ-PKG-002's minimum.

---

### Task 1: The tag on merge

**Files:**

- Create: `xtask/src/release_tag.rs`, `.github/workflows/tag-release.yml`
- Modify: `xtask/src/main.rs`

**Interfaces:**

- Produces: `cargo xtask release-tag`; workflow `tag-release` with output
  `tag`.

- [ ] **Step 1: Write the failing tests** (fake `Git`):
      `ac_rel_004_1_tag_when_version_changed`; `no_tag_when_same_version`;
      `no_tag_when_tag_exists`; `no_tag_for_root_commit`.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement** the command and the workflow (job `tag`:
      checkout with `fetch-depth: 2`, Rust, `release-tag`, `git tag -a`,
      push, `permissions: contents: write`; job `release` calling
      `release.yml` with the tag).
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `ci: tag releases on merge`

---

### Task 2: The release build and Copr

**Files:**

- Create: `.github/workflows/release.yml`
- Modify: `README.md`, `docs/product/mvp.md`

- [ ] **Step 1: Write `release.yml`**: triggers `push: tags: ['v*']` and
      `workflow_call` with input `tag`; Fedora container with the checks'
      setup plus `rpm-build copr-cli`; steps: check the tag, `cargo xtask
      dist`, `rpmbuild -bs`, `gh release create` (skipped if it exists) with
      the tarball and SRPM, write `~/.config/copr` from `COPR_CONFIG`,
      `copr-cli build`.
- [ ] **Step 2: Try it (manual)** with a pre-release tag on a test Copr
      project (`v0.0.0-test`, then delete the tag and release): every
      chroot builds.
- [ ] **Step 3: README** "Releasing": what happens after the merge, where
      to watch the Copr build.
- [ ] **Step 4: Check and commit** — as in the index's "Verifying"; MVP
      "6. CI and releases" row **Done**; set this plan's row to **Done**;
      commit `ci: release build and Copr`.
