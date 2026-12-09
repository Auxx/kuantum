# Requirements: CI and Releases Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 04 of [the MVP index](2026-12-09-00-mvp-roadmap.md): write
`docs/requirements/releases.md` for MVP area 6, in the shape every later
requirement file copies.

**Architecture:** Docs only. Kinoteka's `docs/requirements/releases.md`
(`../kinoteka`) is the model for shape and wording; Kuantum's differs in
one runner (a Fedora container), one package (the Copr RPM) and the checks
list.

**Tech Stack:** Markdown.

**Spec:** `docs/product/mvp.md` "In scope" § 6, exit criteria 4 and 5;
`docs/prototype/technical-checks.md` (any consequence for CI).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- IDs: requirements `REQ-REL-NNN`, criteria `AC-REL-NNN.N` (CLAUDE.md).
- Wording follows the glossary; a new term the file needs goes into the
  glossary in the same task.
- Every MVP point of area 6 lands in exactly one requirement. Nothing is added
  that the MVP doesn't say.
- The branch is `master` (the repository's only branch).

## Review Focus

- **No direct pushes to `master`**, from the tool or from CI, other than the
  tag → REQ-REL-003 and 004 say so in checkable words.
- **A tag that doesn't match `Cargo.toml`** stops the release build →
  a criterion in REQ-REL-004.
- **A release pull request merged twice, or a tag that already exists**
  creates nothing → a criterion in REQ-REL-004.
- **The version check covers every file** that carries a version, including
  ones later plans add (widget metadata, RPM spec) → REQ-REL-002 names the
  list as "every file the release tool lists".
- **Copr building an old commit** (webhook on a branch push) → REQ-REL-005
  says Copr builds only release tags.

---

### Task 1: The requirement file

**Files:**

- Create: `docs/requirements/releases.md`
- Modify: `docs/requirements/README.md`, `docs/product/glossary.md`,
  `docs/product/mvp.md`

**Interfaces:**

- Produces: the IDs below, which plans 05, 32, 33, 34 and 35 cite.

| ID          | Title               | MVP points it covers (area 6)                                                  |
| ----------- | ------------------- | ------------------------------------------------------------------------------ |
| REQ-REL-001 | PR checks           | Triggers, the Fedora container, fmt, Clippy, tests, `qmllint`, source RPM       |
| REQ-REL-002 | Version             | One version in `Cargo.toml`, the copies, the version check, reported at runtime |
| REQ-REL-003 | Preparing a release | The release tool: refusals, the bump, the release pull request                  |
| REQ-REL-004 | Tagging a release   | The tag on merge, the release build, the GitHub release with the tarball        |
| REQ-REL-005 | Copr build          | A Copr build of each tag for every supported Fedora release; exit criterion 4   |

- [ ] **Step 1: Write `docs/requirements/releases.md`** in Kinoteka's
      requirement-file shape: title, `> Status: **Draft**`, a scope paragraph
      linking MVP area 6; per requirement `## REQ-REL-NNN: <Title>`, the
      behaviour, `**Acceptance criteria**` as `- **AC-REL-NNN.N** <one
      checkable sentence>`; `## Open questions` last.
- [ ] **Step 2: Add glossary terms** under "Packages and releases": **PR
      checks**, **version check**, **release tool**, **release pull request**,
      **release build** (Kinoteka's definitions, adapted).
- [ ] **Step 3: Self-check.** Each MVP area 6 bullet maps to a criterion;
      each criterion can be checked by running something or reading a
      workflow; no criterion uses a word the glossary marks _Avoid_.
- [ ] **Step 4: Update the index and status**: `docs/requirements/README.md`
      row status "Draft"; MVP area 6 heading links the file (already does);
      the "6. CI and releases" row **In progress**, note "Requirements
      written".
- [ ] **Step 5: Commit** — `docs: requirements for CI and releases`; set
      this plan's row to **Done** in the same commit. The owner reviews the
      pull request before plan 05 starts.
