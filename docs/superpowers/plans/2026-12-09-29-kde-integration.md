# KDE Integration and About Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 29 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the KDE
Integration page with its two switches, complete About metadata, and the
owner's check of the whole MVP from a development install.

**Architecture:** Service: `SetPlasmaDdcCi(b)` sends
`OutputChange::DdcCiAllowed` to every screen whose `ddc_ci_allowed` is
known; `SetOwnKeys` exists (plan 25). Widget: `ConfigKdeIntegration.qml`;
`metadata.json` gains authors and website.

**Tech Stack:** Rust, QML, JSON.

**Spec:** REQ-SET-007, REQ-SET-008, REQ-SET-009; REQ-IN-002; D-3.2.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- `SetPlasmaDdcCi(b on)`: applied to every screen with `ddc_ci_allowed`
  `Some(_)`; all applies awaited; if any is refused, the first refusal text
  is returned (the others stay applied, and the document shows the real
  state). The document's `plasmaDdcCi` is already Plasma's live state
  (plan 15).
- KWin resets a screen's `brightness` to 3000 (30%) when its DDC/CI switch
  is turned back on while HDR is on (report § 1). `SetPlasmaDdcCi(true)`
  therefore remembers each screen's software brightness before and sends
  `Brightness` with it after the switch applied; test
  `ddc_ci_on_restores_software_brightness`.
- `DdcCiAllowed` is sent **only** from this request (REQ-SET-007.4): a grep
  for `DdcCiAllowed` in `src/` finds the enum, the Wayland mapping, the fake
  and this one call site.
- Page texts are REQ-SET-007/008's, including the note under the first
  switch.
- `metadata.json` `KPlugin.Authors`: the owner's name as in Kinoteka's
  metadata; `Website`: the GitHub repository URL the owner created (plan
  05). Ask the owner if either is unknown.

## Review Focus

- **System Settings changes Plasma's switch while the page is open** → the
  switch follows → manual step.
- **Mixed state** (one screen allowed, one not) → shown on → test
  `ac_set_007_3_mixed_is_on` (already in plan 15's doc tests; re-check
  here) and manual step via System Settings.
- **The keys switch fails** (KGlobalAccel down) → the switch goes back, the
  error text shows → can't be provoked safely on the owner's desktop; code
  review checks the switch rebinds to the document's `ownKeys`.
- **The owner's checkpoint** finds problems → listed in the pull request;
  blocking ones fixed here.

---

### Task 1: The Plasma DDC/CI request

**Files:**

- Modify: `src/engine/mod.rs`, `src/engine/run.rs`, `src/dbus.rs`

**Interfaces:**

- Produces: `EngineHandle::set_plasma_ddc_ci(&self, on: bool) -> Result<(),
  EngineError>`; D-Bus `SetPlasmaDdcCi(b)`.

- [ ] **Step 1: Write the failing tests**: `ac_set_007_2_off_sets_all`
      (both screens get `DdcCiAllowed(false)`); `ac_set_007_2_on_sets_all`;
      `ac_set_007_2_skips_screens_without_switch` (a screen with `None`);
      `ac_set_007_3_mixed_is_on`; `ac_set_007_4_nothing_else_sends_it` (start,
      levels, steps, HDR changes → `applied()` has no `DdcCiAllowed`).
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: Plasma DDC/CI switch request`

---

### Task 2: The page, About and the owner's check

**Files:**

- Modify: `widget/contents/ui/ConfigKdeIntegration.qml`,
  `widget/metadata.json`, `docs/product/mvp.md`

- [ ] **Step 1: Write the page**: the two switches bound to `plasmaDdcCi`
      and `ownKeys`, calling `SetPlasmaDdcCi` / `SetOwnKeys`, the note, and
      a refusal shown under its switch with the switch back at the
      document's value.
- [ ] **Step 2: Complete the metadata** (authors, website).
- [ ] **Step 3: Lint.**
- [ ] **Step 4: Check (manual)**: turn Plasma's switch off in Kuantum →
      System Settings → Display shows DDC/CI off for both; turn it on in
      System Settings → Kuantum's switch follows; keys switch off → Plasma
      owns the keys; on → Kuantum. About shows name, version, description,
      MIT, author, website.
- [ ] **Step 5: Owner checkpoint (manual, owner)**: the whole MVP from
      `scripts/dev-install.sh`, against the exit criteria 1–3 in
      `docs/product/mvp.md`, HDR on and off.
- [ ] **Step 6: Check and commit** — as in the index's "Verifying"; MVP
      "4. Settings" row **Done** (after the owner's check); set this plan's
      row to **Done**; commit `feat: KDE Integration page and About`.
