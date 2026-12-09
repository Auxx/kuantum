# Requirements: Packages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 30 of [the MVP index](2026-12-09-00-mvp-roadmap.md): write
`docs/requirements/packages.md` for MVP area 5.

**Architecture:** Docs only, in the shape plan 04 set. The minimum Plasma
version is decided here: the Plasma in the oldest Fedora release Copr
builds for at the time, checked against the protocol versions and QML
modules plans 10, 18 and 24 use.

**Tech Stack:** Markdown.

**Spec:** `docs/product/mvp.md` "In scope" § 5, exit criteria 1 and 4;
D-1.2, D-2.5, D-4.1; NF-5.1; `docs/prototype/technical-checks.md` § 3 (tray
default).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- The shape of `docs/requirements/releases.md` (plan 04).
- Every MVP point of area 5 lands in exactly one requirement.
- Installed paths, fixed here: `/usr/bin/kuantum`;
  `/usr/share/dbus-1/services/org.hexmode.Kuantum.service`;
  `/usr/share/plasma/plasmoids/org.hexmode.kuantum/`;
  `/usr/share/applications/org.hexmode.Kuantum.desktop`;
  `/usr/share/metainfo/org.hexmode.Kuantum.metainfo.xml`;
  `/usr/share/icons/hicolor/scalable/apps/org.hexmode.Kuantum.svg`;
  licence and README under `/usr/share/licenses/kuantum/` and
  `/usr/share/doc/kuantum/`.

## Review Focus

- **The uninstall step** for the brightness keys → REQ-PKG-005 criterion.
- **Upgrading while running** → the old service keeps running until the
  next login; the popup's mismatch message (REQ-POP-007.2) covers an
  interface change; a criterion says the package doesn't kill it.
- **Missing udev rule** on a system without `ddcutil` → the package
  requires what provides it.
- **The widget not shown in the tray by default** → the README step, per
  report § 3.
- **aarch64 builds** → the package has no x86-only parts; a criterion.

---

### Task 1: The requirement file

**Files:**

- Create: `docs/requirements/packages.md`
- Modify: `docs/requirements/README.md`, `docs/product/glossary.md`,
  `docs/product/mvp.md`, `docs/architecture/non-functional.md` (NF-5.1 gets
  the number)

**Interfaces:**

- Produces the IDs below; plans 31, 33 and 35 cite them.

| ID          | Title                    | Criteria the code plans cite                                                                                       |
| ----------- | ------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| REQ-PKG-001 | The Copr package         | .1 one RPM `kuantum` per tag for every supported Fedora, x86_64 and aarch64; .2 the installed paths above          |
| REQ-PKG-002 | Dependencies             | .1 libddcutil; .2 the udev rule's package; .3 Plasma ≥ the minimum and the QML modules used; .4 nothing bundled    |
| REQ-PKG-003 | Starting                 | .1 D-Bus activation; .2 shown in the tray by default, or the README step; .3 the hidden `.desktop` with `X-KDE-Wayland-Interfaces`; .4 an upgrade doesn't stop a running service |
| REQ-PKG-004 | Sources                  | .1 the source tarball has the Rust dependencies vendored; .2 the RPM builds without network                        |
| REQ-PKG-005 | README                   | .1 the list of sections in MVP § 5, including the uninstall step                                                    |

- [ ] **Step 1: Write `docs/requirements/packages.md`**, with the minimum
      Plasma version and how it was found.
- [ ] **Step 2: Glossary**: **Copr package** cites REQ-PKG; add **source
      tarball**.
- [ ] **Step 3: Self-check** as plan 04 step 3.
- [ ] **Step 4: Update the status**: README row "Draft"; MVP "5. Packages"
      row **In progress**, note "Requirements written".
- [ ] **Step 5: Commit** — `docs: requirements for packages`; set this
      plan's row to **Done**. The owner reviews before plan 31 starts.
