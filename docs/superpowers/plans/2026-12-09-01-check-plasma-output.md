# Check: Plasma's Output Protocol Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 01 of [the MVP index](2026-12-09-00-mvp-roadmap.md): prove
that a Rust program can read and change every per-screen value Kuantum needs
through Plasma's output protocols, and record exactly how (D-3.1).

**Architecture:** A throwaway spike, `spikes/plasma-output`, its own Cargo
project outside the `kuantum` crate. It binds `kde_output_device_v2` and
`kde_output_management_v2` with `wayland-client` and `wayland-scanner`, from
the XML of `plasma-wayland-protocols` copied into the spike. The deliverable
is the report section, not the code: plan 10 writes the real client.

**Tech Stack:** Rust, `wayland-client` 0.31, `wayland-scanner` 0.31,
`plasma-wayland-protocols` XML (the version matching Plasma 6.8.4).

**Spec:** `docs/architecture/decisions.md` D-3.1, D-3.5;
`docs/product/mvp.md` order of work step 0.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply,
  except the crate rules: a spike has no tests and is not linted.
- The spike lives in `spikes/plasma-output/` and is **not** a member of a
  workspace (`[workspace]` empty table in its `Cargo.toml` so cargo doesn't
  attach it to the root crate).
- The report is `docs/prototype/technical-checks.md`, section
  "1. Plasma's output protocol". Plans 02 and 03 add sections 2 and 3.
- Every value the spike changes is restored to what it was before the spike
  ran, by the spike itself, before it exits.

## Review Focus

- **Units**: the brightness the protocol carries may be 0–10000, not 0–100,
  and nits may be integers or fixed-point → the report states each unit.
- **Persistence**: Plasma saves output configuration; a change might outlive
  the session → the report says whether each change is saved.
- **HDR off**: setting SDR brightness or peak with HDR off may fail or be
  stored for later → Task 2 tries both with HDR on and off.
- **Two identical monitors**: the screens must be told apart by something
  other than EDID → the report lists every identifier the protocol gives
  (name, UUID, serial).
- **A refused configuration** (`failed` event) → Task 2 provokes one (HDR on
  a screen that can't) or records that it couldn't.

---

### Task 1: Read everything

**Files:**

- Create: `spikes/plasma-output/Cargo.toml`, `spikes/plasma-output/build.rs`
  (only if the scanner needs it), `spikes/plasma-output/src/main.rs`,
  `spikes/plasma-output/protocols/kde-output-device-v2.xml`,
  `spikes/plasma-output/protocols/kde-output-management-v2.xml`,
  `docs/prototype/technical-checks.md`

- [ ] **Step 1: Copy the two protocol files** from the
      `plasma-wayland-protocols` release matching Plasma 6.8.4 (from
      invent.kde.org or Fedora's `plasma-wayland-protocols-devel`); note the
      release and source in the report.
- [ ] **Step 2: Write `spike list`**: bind both globals at the highest
      version offered, and for each `kde_output_device_v2` print every event
      it sends, by name and value, until `done`. Print the version bound.
- [ ] **Step 3: Run it (manual)** — expected: both `DP-2` and `DP-3`, with
      brightness, SDR brightness, peak and override, HDR state, the DDC/CI
      allowed flag and the capability flags.
- [ ] **Step 4: Write the report's first half**: protocol versions; for each
      value Kuantum needs (output name, make, model, EDID, serial, UUID,
      laptop panel or not, HDR supported, HDR on, software brightness, SDR
      brightness, peak and its override, min/max average overrides, DDC/CI
      allowed, brightness capability) the event that carries it and its unit
      and range as observed.
- [ ] **Step 5: Commit** — `chore: spike reading Plasma's output devices`

---

### Task 2: Change everything, then restore

**Files:**

- Modify: `spikes/plasma-output/src/main.rs`,
  `docs/prototype/technical-checks.md`, `docs/product/mvp.md`

- [ ] **Step 1: Write `spike set <output> <what> <value>`** for `brightness`,
      `sdr-brightness`, `peak` (set and clear the override), `hdr`
      (on/off), `ddc-ci` (on/off): create a configuration, call the one
      request, `apply`, wait for `applied` or `failed`, print which, then
      restore the old value the same way.
- [ ] **Step 2: Run each (manual)**, with HDR on and with HDR off, and
      watch the monitor — record for each: the request name and version it
      needs, whether it applied, what visibly happened, how long `applied`
      took, and whether KWin saved it (look in KWin's output configuration,
      `~/.config/kwinoutputconfig.json`, before and after; never restart
      KWin, which ends the session).
- [ ] **Step 3: SDR plus DDC/CI**: with HDR off and DDC/CI allowed, set
      `brightness` — record whether KWin sends DDC/CI (the monitor's own
      brightness changes, `ddcutil -b 8 getvcp 10` before and after).
- [ ] **Step 4: Write the report's second half** with a table: request,
      unit, applied (HDR on / off), saved, visible effect, time. End the
      section with "Consequences": any decision in `decisions.md` or point
      in `mvp.md` that doesn't hold, and what to change.
- [ ] **Step 5: Update the status**: MVP "0. Technical checks" row
      **In progress**, note "Plasma output checked". Set this plan's row to
      **Done**; commit `docs: Plasma output protocol check`.
