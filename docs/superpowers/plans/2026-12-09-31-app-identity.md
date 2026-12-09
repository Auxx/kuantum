# App Identity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 31 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the files
that give Kuantum its identity on the system (D-Bus service file, hidden
`.desktop`, AppStream metainfo, icon) and the README the package ships.

**Architecture:** Files under `packaging/`, each checked by a validator in
the PR checks. `scripts/dev-install.sh` installs the same D-Bus service file
template, so the development install matches the package.

**Tech Stack:** `desktop-file-validate`, `appstreamcli validate`, SVG.

**Spec:** REQ-PKG-003 (.1, .3), REQ-PKG-005; D-5.1; MVP § 5 "README".

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- `packaging/org.hexmode.Kuantum.service.in`: `[D-BUS Service]`,
  `Name=org.hexmode.Kuantum`, `Exec=@BINDIR@/kuantum`. The RPM substitutes
  `/usr/bin`; `dev-install.sh` the repository's `target/debug`.
- `packaging/org.hexmode.Kuantum.desktop`: `Type=Application`,
  `Name=Kuantum`, `Exec=kuantum`, `NoDisplay=true`,
  `Icon=org.hexmode.Kuantum`, `X-KDE-Wayland-Interfaces=` the interfaces
  the service binds (`kde_output_device_v2,kde_output_management_v2`).
- `packaging/org.hexmode.Kuantum.metainfo.xml`: component type `addon`
  extending `org.kde.plasmashell` _(plan's call: AppStream's type for a
  Plasma widget)_, summary as the widget's description, MIT, one
  `<release>` for the current version.
- Icon: `packaging/org.hexmode.Kuantum.svg`, a simple sun-and-screen mark,
  monochrome-friendly; the tray keeps `brightness-high` from the icon theme.
- README sections, in order: what Kuantum is; Install (Copr); First start
  (bringing the tray icon back if removed, hiding Plasma's Brightness and
  Color widget,
  the brightness keys); Laptops (untested); Monitor permissions (plan 12);
  Troubleshooting and the log (plan 16); Uninstall (switch the keys off
  first); Building from source; Checks.

## Review Focus

- **The `.desktop` file shows in the launcher** → `NoDisplay=true`, checked
  in the KDE menu by hand.
- **Validators missing in the container** → the checks install
  `desktop-file-utils` and `appstream`.
- **The dev service file pointing at a stale path** after moving the repo
  → `dev-install.sh` rewrites it every run.
- **README instructions that don't work** → Task 2 step 3 follows them on
  the owner's machine where possible (all but the Copr install, which plan
  36 checks).

---

### Task 1: The identity files

**Files:**

- Create: `packaging/org.hexmode.Kuantum.service.in`,
  `packaging/org.hexmode.Kuantum.desktop`,
  `packaging/org.hexmode.Kuantum.metainfo.xml`,
  `packaging/org.hexmode.Kuantum.svg`
- Modify: `scripts/dev-install.sh`, `.github/workflows/checks.yml`

- [ ] **Step 1: Write the four files** per Global Constraints.
- [ ] **Step 2: Validate locally** — `desktop-file-validate
      packaging/org.hexmode.Kuantum.desktop` and `appstreamcli validate
      --no-net packaging/org.hexmode.Kuantum.metainfo.xml` — expected: no
      errors.
- [ ] **Step 3: Add both** as a `validate` step in `checks.yml`.
- [ ] **Step 4: `dev-install.sh`** generates the service file from the
      template.
- [ ] **Step 5: Commit** — `build: Kuantum's identity files`

---

### Task 2: The README

**Files:**

- Modify: `README.md`, `docs/product/mvp.md`

- [ ] **Step 1: Write the sections** in Global Constraints, folding in what
      earlier plans added. The Copr commands use the project name the owner
      created (ask if unknown).
- [ ] **Step 2: Check (manual)**: follow First start, Monitor permissions,
      Troubleshooting and Uninstall on the development install; fix what
      doesn't match.
- [ ] **Step 3: Check and commit** — as in the index's "Verifying"; MVP
      "5. Packages" note "Identity files and README"; set this plan's row to
      **Done**; commit `docs: README for users`.
