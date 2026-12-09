# Version Check Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 32 of [the MVP index](2026-12-09-00-mvp-roadmap.md):
`cargo xtask check-version` fails when the files that carry Kuantum's
version disagree, and runs in the PR checks.

**Architecture:** An `xtask` crate in a Cargo workspace, as Kinoteka's plan
28. A `carriers` module lists each file with a reader and a writer for its
version (the writer is used by the release tool, plan 34). Kinoteka's
`xtask` (`../kinoteka/xtask/`) is the model; copy what fits.

**Tech Stack:** Rust, `regex`, `serde_json`, `toml_edit`.

**Spec:** REQ-REL-002; D-1.3.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Workspace: root `Cargo.toml` gets `[workspace] members = [".", "xtask"]`;
  `kuantum` stays the root package. `.cargo/config.toml`: `[alias] xtask =
  "run --quiet --package xtask --"`.
- Carriers, with `X.Y.Z` the version in `Cargo.toml`:
  - `Cargo.toml` `package.version` — the source of truth;
  - `Cargo.lock`, the `kuantum` package entry;
  - `widget/metadata.json` `KPlugin.Version`;
  - `packaging/org.hexmode.Kuantum.metainfo.xml`, the first `<release
    version=…>`;
  - `packaging/kuantum.spec` `Version:` (once plan 33 adds it: the list is
    the code's, so plan 33 adds one entry).
- Output on failure, one line per disagreeing carrier: `<file>: found
  <value>, expected <value>`; exit 1. On success: `version X.Y.Z: <n> files
  agree`.
- Readers and writers change only the version text, keeping every other
  byte (anchored regular expressions; `toml_edit` for `Cargo.toml`).

## Review Focus

- **A carrier missing** (file deleted) → reported as `<file>: missing`,
  exit 1 → test.
- **Writers reformatting a file** → tests compare whole files before and
  after except the version.
- **`metadata.json` with the version twice** (e.g. in a description) → the
  reader targets `KPlugin.Version` only → test.
- **Running from a subfolder** → the tool finds the workspace root from
  `CARGO_MANIFEST_DIR`.

---

### Task 1: Carriers

**Files:**

- Create: `xtask/Cargo.toml`, `xtask/src/main.rs`, `xtask/src/carriers.rs`,
  `.cargo/config.toml`
- Modify: `Cargo.toml`

**Interfaces:**

- Produces: `carriers::all(root: &Path) -> Vec<Carrier>`; `struct Carrier {
  pub path: PathBuf, read: fn(&str) -> Option<String>, write: fn(&str, &str)
  -> Option<String> }` with `Carrier::read_version(&self) ->
  Result<String, String>` and `Carrier::write_version(&self, v: &str) ->
  Result<(), String>`; `carriers::check(root: &Path) -> Result<String,
  Vec<String>>` (the success line, or the failure lines).

- [ ] **Step 1: Write the failing tests** (on copies in a temp dir):
      `ac_rel_002_1_all_agree`; `ac_rel_002_1_disagreement_reported` (`widget/metadata.json`
      at 0.0.9 → `widget/metadata.json: found 0.0.9, expected 0.1.0`);
      `missing_carrier_reported`; `writers_change_only_the_version` (each
      carrier); `metadata_reader_targets_kplugin_version`.
- [ ] **Step 2: Run them and see them fail** — `cargo test -p xtask`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `build: version carriers`

---

### Task 2: The command and the check

**Files:**

- Modify: `xtask/src/main.rs`, `.github/workflows/checks.yml`, `README.md`,
  `docs/product/mvp.md`

- [ ] **Step 1: `cargo xtask check-version`** prints `check`'s result, exit
      0 or 1.
- [ ] **Step 2: Add a `version` step** to `checks.yml`.
- [ ] **Step 3: Check (manual)**: `cargo xtask check-version` → `version
      0.1.0: 4 files agree`; edit `widget/metadata.json` → the failure line;
      revert.
- [ ] **Step 4: Check and commit** — as in the index's "Verifying"; MVP
      "6. CI and releases" note adds "version check"; set this plan's row to
      **Done**; commit `ci: version check`.
