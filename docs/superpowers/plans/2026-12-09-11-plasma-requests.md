# Plasma Requests Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 11 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the
service can change a screen's software brightness, HDR normal and peak
brightness, HDR on/off and Plasma's DDC/CI switch.

**Architecture:** `Plasma::apply` sends an `OutputChange` to the Wayland
thread over a channel and returns a `oneshot` receiver resolved by the
configuration's `applied` or `failed` event. The thread builds one
`kde_output_configuration_v2` per change, with the request report § 1
names, and applies it. Changes for the same output are applied one at a
time in order. `FakePlasma` records changes and applies them to its screens.

**Tech Stack:** as plan 10, `tokio::sync::{mpsc, oneshot}`.

**Spec:** REQ-MON-007 (.1); D-3.1, D-3.2; NF-2.4;
`docs/prototype/technical-checks.md` § 1.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Units at this interface: `Brightness(percent 0–100)`,
  `SdrBrightness(nits)`, `PeakOverride(Option<nits>)` (`None` clears it),
  `Hdr(bool)`, `DdcCiAllowed(bool)`. Conversion to the protocol's unit is
  the inverse of plan 10's.
- KWin doesn't check ranges and saves whatever it gets (report § 1):
  brightness is clamped to 0–100 before conversion, and nits outside the
  ranges report § 3 records resolve to `Refused` without touching Wayland:
  peak 100–2000, normal 50 up to the screen's peak (its override, else the
  peak it reports, never above 2000).
- A change for an output that doesn't exist resolves to
  `PlasmaError::Refused("no screen <name>")` without touching Wayland.
- A `failed` configuration resolves to `Refused` with Plasma's reason if it
  gives one, and is logged (NF-2.4).
- While a brightness change for an output is waiting behind another, a newer
  brightness change for the same output replaces it (as the DDC/CI
  workers do, REQ-MON-006.2) _(plan's call)_.

## Review Focus

- **Dragging the Software slider** floods the compositor → coalescing →
  test `newer_brightness_replaces_waiting`.
- **The compositor goes away** (KWin restart) → pending receivers resolve
  to `Gone`, not hang → Task 2 implements, manual check skipped (it ends
  the session); code review checks it.
- **HDR peak with HDR off** → behaves as report § 1 recorded; the engine
  only offers it with HDR on (plan 21).
- **Plasma's DDC/CI switch** must not be changed by anything but the KDE
  Integration setting → only `DdcCiAllowed` changes it; grep check in
  plan 29.

---

### Task 1: The request types and the fake

**Files:**

- Modify: `src/plasma/mod.rs`, `src/plasma/fake.rs`

**Interfaces:**

- Produces: `pub enum OutputChange { Brightness(u8), SdrBrightness(u32),
  PeakOverride(Option<u32>), Hdr(bool), DdcCiAllowed(bool) }`; on `Plasma`:
  `fn apply(&self, output: &str, change: OutputChange) ->
  tokio::sync::oneshot::Receiver<Result<(), PlasmaError>>`;
  `FakePlasma::applied(&self) -> Vec<(String, OutputChange)>` and
  `FakePlasma::refuse_next(&self, reason: &str)`.

- [ ] **Step 1: Write the failing tests** (fake):
      `fake_apply_updates_screen` (Brightness(40) on `DP-2` → its
      `brightness_percent` is 40 and the watch publishes it);
      `fake_unknown_output_refused`; `fake_refuse_next`.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: Plasma output change requests`

---

### Task 2: Applying through Wayland

**Files:**

- Create: `src/plasma/queue.rs`
- Modify: `src/plasma/mod.rs`, `src/plasma/wayland.rs`, `src/main.rs`,
  `docs/product/mvp.md`

**Interfaces:**

- Produces: `plasma::queue::Queue` (pure: per-output FIFO with the
  brightness-replaces rule; `push(output, change)`, `pop(output) ->
  Option<OutputChange>`) used by the Wayland thread; binary flag `kuantum
  --apply <output> <brightness|sdr|peak|hdr|ddc-ci> <value>` (peak value
  `none` clears) that applies one change, prints the result, exits.

- [ ] **Step 1: Write the failing tests** for `Queue`:
      `newer_brightness_replaces_waiting`; `other_changes_keep_order`
      (`Hdr(true)`, `SdrBrightness(250)` stay in order); `outputs_are_independent`.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement** `Queue` and the thread side: one configuration
      per change, `applied`/`failed` resolve the oneshot, compositor gone →
      all `Gone`.
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Check (manual)**, restoring each value after:
      `cargo run -- --apply DP-2 sdr 250` (HDR on) → SDR content brighter;
      `--apply DP-2 peak 600`, then `none`; `--apply DP-2 hdr false`, then
      `true`; `--apply DP-2 brightness 50` (HDR on) → picture dimmer;
      `--apply HDMI-9 hdr true` → "no screen HDMI-9".
- [ ] **Step 6: Check and commit** — as in the index's "Verifying"; MVP
      note adds "Plasma requests"; set this plan's row to **Done**; commit
      `feat: change Plasma's per-screen values`.
