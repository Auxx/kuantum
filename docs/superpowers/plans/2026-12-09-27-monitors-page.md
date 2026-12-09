# Monitors Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 27 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the
Configure Kuantum window with its Monitors page: Rename, Minimum/Maximum
and the difference mode.

**Architecture:** Service: `SetName`, `SetRange`, `SetDifferenceMode` in the
engine, each saving settings. Widget: `contents/config/config.qml` lists the
pages; `ConfigMonitors.qml` and a placeholder `ConfigKdeIntegration.qml`
live in `contents/ui/`, each with its own `ServiceClient` (config pages run
outside the popup). Plasma's About page comes from the metadata
(REQ-SET-009, plan 29 completes the metadata).

**Tech Stack:** Rust, QML (`org.kde.kcmutils` `SimpleKCM` / Kirigami
`FormLayout`, as Plasma's own config pages).

**Spec:** REQ-SET-001, REQ-SET-002, REQ-SET-003, REQ-SET-006; REQ-MON-008
(.4, .5); `docs/prototype/technical-checks.md` § 3 (Apply button).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- `SetName(s output, s name)`: trimmed; empty → no custom name. Works for
  any output name, connected or not _(plan's call: harmless, and keeps the
  page simple)_.
- `SetRange(s output, i min, i max)`: `Range::new`, refused with its
  `RangeError` text; values outside 0–255 refused "Out of range".
- `SetDifferenceMode(s)`: `keep-gap` / `match-dimmest`, else refused
  "Unknown difference mode".
- Each change: settings saved, document republished, and for `SetRange` the
  screen's current level re-sent through the new range _(plan's call: the
  slider keeps its position, the brightness moves to match)_.
- Page fields commit on Enter or focus loss; a refused value puts the field
  back to the document's value and shows the refusal text under it.
- The Configure window's Apply button stays disabled (nothing uses `cfg_`
  for these settings), as report § 3 found it behaves.

## Review Focus

- **Minimum ≥ maximum** typed → refused, field restored → manual step +
  engine test.
- **Range change while a key press is in flight** → the next write uses the
  new range → covered by re-sending after the change.
- **Long names** (40 characters) → elide in the popup rows, full in the
  tooltip → manual step.
- **Two Configure windows** (opened twice) → both follow the document →
  manual step.
- **Settings file not writable** → the request fails with the I/O error
  text, the change isn't kept in memory either → test
  `save_failure_refuses`.

---

### Task 1: Service requests

**Files:**

- Modify: `src/engine/mod.rs`, `src/engine/run.rs`, `src/dbus.rs`

**Interfaces:**

- Produces: `EngineHandle::{set_name(&self, output: &str, name: &str),
  set_range(&self, output: &str, min: i32, max: i32),
  set_difference_mode(&self, mode: &str)} -> Result<(), EngineError>`;
  `EngineError::{Range(RangeError), OutOfRange, UnknownMode, Save(String)}`;
  D-Bus `SetName(ss)`, `SetRange(sii)`, `SetDifferenceMode(s)`.

- [ ] **Step 1: Write the failing tests**: `ac_set_002_2_rename` (→
      document `name` "Left", `config.toml` has it);
      `ac_set_002_3_blank_name_is_default`; `ac_set_003_1_range_set`
      (10–80 → saved, level re-sent: level 50 → write 45);
      `ac_set_003_1_range_refused` (80–10 → "Minimum must be less than
      maximum", nothing changed); `ac_set_006_1_mode_set`;
      `unknown_mode_refused`; `save_failure_refuses` (config dir made
      read-only).
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: name, range and difference mode requests`

---

### Task 2: The window and the page

**Files:**

- Create: `widget/contents/config/config.qml`,
  `widget/contents/ui/ConfigMonitors.qml`,
  `widget/contents/ui/ConfigKdeIntegration.qml` (a placeholder label;
  plan 29 fills it)
- Modify: `docs/product/mvp.md`

- [ ] **Step 1: Write `config.qml`** with the pages **Monitors** (icon
      `video-display`) and **KDE Integration** (icon `plasma`), in that order.
- [ ] **Step 2: Write `ConfigMonitors`** per REQ-SET's texts: per screen
      the name with **Rename** (an inline `TextField` on click), the output
      and model line, **Minimum** and **Maximum** `SpinBox`es (0–100,
      committing on Enter or focus loss); then the difference mode radio
      buttons. The **Connected through** row and **Identify** come in plan
      28.
- [ ] **Step 3: Lint.**
- [ ] **Step 4: Check (manual)** after `scripts/dev-install.sh`: Settings
      opens the window with Monitors, KDE Integration and About; rename
      `DP-2` to "Left" → popup rows and tooltip show it; clear it → default
      name; set 10–80 → the slider keeps its place and the monitor moves;
      type 90 into Minimum → refused text, field back; switch to Match the
      dimmest → scrolling matches the dimmest; a 40-character name elides in
      the popup.
- [ ] **Step 5: Check and commit** — as in the index's "Verifying"; MVP
      "4. Settings" note "Monitors page"; set this plan's row to **Done**;
      commit `feat: Monitors settings page`.
