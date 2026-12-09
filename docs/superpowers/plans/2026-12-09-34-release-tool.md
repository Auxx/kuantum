# Release Tool Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 34 of [the MVP index](2026-12-09-00-mvp-roadmap.md): `cargo
xtask release <major|minor|patch>` bumps the version in every carrier and
opens the release pull request; it never pushes to `master`.

**Architecture:** As Kinoteka's plan 30 (`../kinoteka/xtask/src/release.rs`
is the model): pure `bump` and precondition checks, then git and `gh`
commands. The spec carrier's writer also adds a `%changelog` entry.

**Tech Stack:** Rust, git, `gh`.

**Spec:** REQ-REL-003.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Preconditions, in this order, each with its own message, exit 1, before
  anything changes: on `master`; clean tree (untracked files included);
  after `git fetch origin`, `HEAD` equals `origin/master`; `check-version`
  passes; no tag `vX.Y.Z` on `origin` and no branch `release/vX.Y.Z` locally
  or on `origin` for the next version; `gh auth status` succeeds (skipped
  with `--no-pr`).
- Bump: `major` → `(X+1).0.0`, `minor` → `X.(Y+1).0`, `patch` →
  `X.Y.(Z+1)`.
- Then: `git switch -c release/vX.Y.Z`; write every carrier (metainfo gets a
  new `<release version="X.Y.Z" date="YYYY-MM-DD"/>` first; the spec gets
  `%changelog` `* <Day Mon DD YYYY> <owner name> - X.Y.Z-1` / `- Release
  X.Y.Z`, using `git config user.name` and `user.email`);
  `check-version`; commit `Release vX.Y.Z`; push; `gh pr create --base
  master --title "Release vX.Y.Z"` with a body saying merging tags
  `vX.Y.Z` and builds it in Copr; print the URL; `git switch master`.
- A failure after the branch exists prints what was done and the commands
  to undo it; the tool deletes nothing.
- `--no-pr` stops after the push.

## Review Focus

- **Run on a stale or dirty `master`** → refused → tests.
- **Version 0.9.9 + minor** → 0.10.0 → test.
- **The email in `%changelog`** comes from the owner's git config, never
  hard-coded in the repository.
- **A half-done release** (push failed) → undo instructions → test on the
  message text.

---

### Task 1: Bump and preconditions

**Files:**

- Create: `xtask/src/release.rs`
- Modify: `xtask/src/main.rs`, `xtask/src/carriers.rs` (metainfo and spec
  writers gain the release entries)

**Interfaces:**

- Produces: `release::bump(v: &str, part: Part) -> Result<String, String>`;
  `release::check_preconditions(git: &dyn Git, next: &str, no_pr: bool) ->
  Result<(), String>` over a `Git` trait (`branch`, `status_porcelain`,
  `fetch`, `rev_parse`, `remote_tag_exists`, `branch_exists`,
  `gh_auth_ok`) so tests use a fake.

- [ ] **Step 1: Write the failing tests**: `ac_rel_003_1_bump_parts`
      (0.1.0 → 1.0.0 / 0.2.0 / 0.1.1; 0.9.9 minor → 0.10.0);
      `ac_rel_003_1_refuses_other_branch`; `refuses_dirty_tree`;
      `refuses_behind_origin`; `refuses_existing_tag`;
      `refuses_existing_branch`; `refuses_without_gh_unless_no_pr`;
      `metainfo_release_added_first`; `spec_changelog_entry`.
- [ ] **Step 2: Run them and see them fail** — `cargo test -p xtask`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `build: release bump and preconditions`

---

### Task 2: The release pull request

**Files:**

- Modify: `xtask/src/release.rs`, `README.md`, `docs/product/mvp.md`

- [ ] **Step 1: Implement the sequence** in Global Constraints, with the
      undo message (test `undo_message_lists_steps`).
- [ ] **Step 2: Try it (manual)** on a throwaway fork or with `--no-pr` on a
      local clone with a bare repository as `origin`: the branch, the
      commit, every carrier at the new version, `check-version` green.
- [ ] **Step 3: README** "Releasing": one command, then merge the pull
      request.
- [ ] **Step 4: Check and commit** — as in the index's "Verifying"; MVP
      note adds "release tool"; set this plan's row to **Done**; commit
      `build: release tool`.
