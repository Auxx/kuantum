# Pairing and Identify Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 28 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the user
corrects a wrong pairing with **Connected through**, and sees which monitor
is which with **Identify**.

**Architecture:** Service: `SetPairing` writes a user choice into the
pairing memory and re-runs pairing (plan 14), swapping when the chosen
display was another screen's; `Identify` runs a short timed sequence in the
engine through the screen's main slider path. Widget: a `ComboBox` and a
button per screen on the Monitors page.

**Tech Stack:** Rust (tokio timers), QML.

**Spec:** REQ-SET-004, REQ-SET-005; REQ-MON-003 (.1, .8).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- `SetPairing(s output, s display)`: `display` is a display ID from the
  document (`i2c-8`), `""` for **None (software brightness)**, or `"auto"`
  to forget the user's choice. Choosing a display that another screen holds
  gives that screen this screen's old display (or none), as a user choice
  too. Refusals: unknown output, unknown display, a laptop panel ("<output>
  is a laptop panel").
- `Identify(s output)`: the main slider target goes to the range's minimum,
  maximum, minimum, maximum, 500 ms apart, then back to the level from
  before; any level change for that screen during the 2 s is remembered and
  applied at the end instead _(plan's call)_. A second `Identify` for the
  same screen while one runs is ignored.
- The combo's entries: every usable display in the document as its label,
  then **None (software brightness)**; a laptop panel shows **Backlight**
  as text, no combo.

## Review Focus

- **The owner's wrong-guess case**: swapping `DP-2`/`DP-3` → both saved as
  user choices, survive a restart → test `ac_set_004_3_swap` and manual
  step.
- **Choosing None** then **auto** → back to the rules → test
  `auto_forgets_user_choice`.
- **Identify on a software screen** dims the picture the same way → test
  `ac_set_005_2_identify_software`.
- **Identify during a drag** → the drag's last level applies after → test
  `identify_then_latest_level`.
- **Pairing changed while a worker is busy** → the old worker keeps its
  display, no write goes to the wrong screen → the engine looks up the bus
  per write; test `writes_follow_new_pairing`.

---

### Task 1: Service requests

**Files:**

- Modify: `src/engine/mod.rs`, `src/engine/run.rs`, `src/dbus.rs`

**Interfaces:**

- Produces: `EngineHandle::{set_pairing(&self, output: &str, display: &str),
  identify(&self, output: &str)} -> Result<(), EngineError>`;
  `EngineError::{NoDisplay(String), Panel(String)}`; D-Bus `SetPairing(ss)`,
  `Identify(s)`.

- [ ] **Step 1: Write the failing tests** (fakes; `tokio::time::pause` for
      Identify): `ac_set_004_2_choose_display`; `ac_set_004_2_choose_none`
      (→ `software`); `ac_set_004_3_swap`; `ac_set_004_5_choice_survives_restart`
      (restart the engine on the same config dir);
      `auto_forgets_user_choice`; `ac_set_004_4_panel_refused`;
      `writes_follow_new_pairing`; `ac_set_005_1_identify_sequence` (range
      10–80 → writes 10, 80, 10, 80, then the earlier value);
      `ac_set_005_2_identify_software`; `identify_then_latest_level`;
      `identify_twice_ignored`.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: pairing choice and Identify`

---

### Task 2: On the Monitors page

**Files:**

- Modify: `widget/contents/ui/ConfigMonitors.qml`, `docs/product/mvp.md`

- [ ] **Step 1: Add** the **Connected through** combo and **Identify**
      button per Global Constraints and REQ-SET-004/005's texts.
- [ ] **Step 2: Lint.**
- [ ] **Step 3: Check (manual)**: Identify on `DP-2` → the left monitor
      blinks (if it's the right one, the guess was right); swap the two
      through the combo → Identify blinks the other; restart the service
      (`pkill kuantum`) → still swapped; set back to "auto" for the owner's
      real setup; choose None → the row's tag is **Software**.
- [ ] **Step 4: Check and commit** — as in the index's "Verifying"; MVP
      note adds "pairing and Identify"; set this plan's row to **Done**;
      commit `feat: Connected through and Identify`.
