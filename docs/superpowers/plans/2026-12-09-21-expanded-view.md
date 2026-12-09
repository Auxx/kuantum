# Expanded View Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 21 of [the MVP index](2026-12-09-00-mvp-roadmap.md): an
expanded screen shows every control it has, and the service handles the
software and HDR requests.

**Architecture:** Service: four engine commands and D-Bus methods that map
to `OutputChange`s (plan 11), and one document field,
`software.viaDdcCi`. Widget: `ExpandedScreen.qml` inside `ScreenRow`,
built from `LevelSlider`s and a `CheckBox`.

**Tech Stack:** Rust (engine, zbus), QML.

**Spec:** REQ-POP-004 (all), REQ-MON-007 (.1, .2, .3), REQ-MON-008 (.4, .5).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Requests: `SetSoftwareBrightness(s output, i percent)` →
  `Brightness(percent)` (0–100, no range applied); `SetHdrPeak(s, i nits)`
  → `PeakOverride(Some(nits))`, preceded by `SdrBrightness(nits)` when
  the current HDR normal brightness is above the new peak (AC-MON-007.4);
  `SetHdrNormal(s, i nits)` →
  `SdrBrightness(nits)`; `SetHdr(s, b)` → `Hdr(b)`.
- Refusals (text exact): software on a `ddcci` screen is allowed; HDR
  requests on a screen without HDR → "<output> doesn't support HDR"; peak or
  normal while HDR is off → "HDR is off on <output>"; nits outside the
  document's `hdr.peakRange` / `hdr.normalRange` → "Out of range".
  A Plasma refusal returns its text.
- `software.viaDdcCi`: true when HDR is off, Plasma's DDC/CI switch is on and
  the screen is `ddcci`.
- After `SetHdr(s, false)` applies on a `ddcci` screen with Plasma's DDC/CI
  switch on, the engine re-sends the screen's DDC/CI value to its worker:
  KWin writes its own brightness to the monitor when HDR goes off (report
  § 1) _(plan's call, from plan 01)_; test
  `hdr_off_resends_ddc_level`.
- Controls per kind (REQ-POP-004.1): `ddcci` → **DDC/CI brightness** (the
  main slider, levels) then **Software brightness** (percent);
  `backlight` → **Backlight** (the main slider, levels); `software` →
  **Software brightness** (the main slider, levels). Then, with HDR on,
  **HDR peak brightness** and **HDR normal brightness** (nits, ranges and
  steps from the document); then **HDR** when supported.

## Review Focus

- **Toggling HDR** reshapes the expanded view (sliders appear/disappear)
  without collapsing it → manual step.
- **HDR peak below HDR normal** → `SetHdrPeak` also lowers HDR normal
  brightness to the new peak (AC-MON-007.4) → test
  `ac_mon_007_4_peak_below_normal_lowers_normal`.
- **A Plasma refusal** (e.g. HDR on a monitor that can't) → `callFailed`
  shows the text inline under the control for 5 s _(plan's call)_.
- **The Software slider on a `ddcci` screen in SDR with Plasma's DDC/CI
  on** moves the hardware → the note **Plasma applies this over DDC/CI**.
- **Dragging HDR sliders** floods Plasma → plan 11 coalesces brightness
  only; peak/normal are sent on release only _(plan's call)_.

---

### Task 1: Service requests

**Files:**

- Modify: `src/engine/mod.rs`, `src/engine/run.rs`, `src/engine/doc.rs`,
  `src/dbus.rs`

**Interfaces:**

- Produces: `EngineHandle::{set_software(&self, output: &str, percent: i32),
  set_hdr_peak(&self, output: &str, nits: i32), set_hdr_normal(&self,
  output: &str, nits: i32), set_hdr(&self, output: &str, on: bool)} ->
  Result<(), EngineError>`; `EngineError::{NoHdr(String), HdrOff(String),
  OutOfRange, Plasma(String)}`; the four D-Bus methods.

- [ ] **Step 1: Write the failing tests** (engine, fakes):
      `ac_mon_007_1_software_brightness` (→ `Brightness(70)` applied);
      `ac_mon_007_1_hdr_peak` (→ `PeakOverride(Some(600))`);
      `ac_mon_007_1_hdr_normal` (→ `SdrBrightness(250)`);
      `ac_mon_007_1_hdr_toggle`; `ac_mon_008_5_hdr_unsupported_refused`;
      `ac_mon_008_5_hdr_off_refused`; `ac_mon_007_2_out_of_range_refused`;
      `plasma_refusal_is_returned` (`refuse_next("nope")` → error "nope");
      `via_ddc_ci_flag` (HDR off + switch on + ddcci → true; HDR on → false);
      and one D-Bus test `ac_mon_008_4_set_hdr_over_dbus`.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: software and HDR requests`

---

### Task 2: The expanded controls

**Files:**

- Create: `widget/contents/ui/ExpandedScreen.qml`
- Modify: `widget/contents/ui/ScreenRow.qml`, `widget/contents/ui/LevelSlider.qml`
  (a `sendOnRelease` flag), `docs/product/mvp.md`

- [ ] **Step 1: Write `ExpandedScreen`** per Global Constraints; HDR
      sliders `sendOnRelease: true`; the note under Software brightness when
      `software.viaDdcCi`; errors from `callFailed` inline.
- [ ] **Step 2: Lint.**
- [ ] **Step 3: Check (manual)**, restoring each value after: expand Left →
      DDC/CI 0–100 changes the hardware; Software dims the picture; HDR peak
      and normal in nits change as in the HDR Calibration tool; untick HDR →
      HDR sliders go, the view stays expanded; tick it again. Both expanded
      at once, remembered after reopening.
- [ ] **Step 4: Check and commit** — as in the index's "Verifying"; MVP
      note adds "expanded view"; MVP "1. Screens and DDC/CI" row **Done**;
      set this plan's row to **Done**; commit `feat: expanded view`.
