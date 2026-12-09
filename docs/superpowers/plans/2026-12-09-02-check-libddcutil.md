# Check: libddcutil Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 02 of [the MVP index](2026-12-09-00-mvp-roadmap.md): prove
that libddcutil, called in-process from Rust, is fast enough on the owner's
two monitors (NF-1), and record the exact calls plan 12 wraps (D-2.1–D-2.3).

**Architecture:** A throwaway spike, `spikes/ddc`, with a hand-written FFI
over the few libddcutil calls, linked with `pkg-config`. The deliverable is
the report section with the call list and timings.

**Tech Stack:** Rust, libddcutil 3.0.2 (`libddcutil.so.5`,
`libddcutil-devel` for the header), `pkg-config` crate.

**Spec:** `docs/architecture/decisions.md` D-2.1, D-2.2, D-2.3;
`docs/architecture/non-functional.md` NF-1; `docs/product/mvp.md` step 0.

## Global Constraints

- As plan 01: `spikes/ddc/` is its own project, no tests, not linted.
- The report is `docs/prototype/technical-checks.md`, section
  "2. libddcutil".
- Only VCP feature `0x10` (brightness) is written. Every brightness the
  spike changes is restored before it exits.
- The baseline to beat: `ddcutil -b 8 getvcp 10; ddcutil -b 9 getvcp 10`
  took 0.5 s on 2026-12-09.

## Review Focus

- **`ddcutil` reports `DP-2` for both displays** → the report records what
  the library's display info gives as connector for each, and whether
  anything else (bus, serial) tells them apart.
- **A monitor with DDC/CI switched off in its own menu** → is it still in the
  display list (as invalid), and with which error? Pairing (D-2.4) counts
  claims over every display found.
- **libddcutil's own logging and config file** (`ddcutilrc`) → note whether
  `ddca_init2` options are needed to keep it quiet and predictable.
- **Verification after write** (on by default) → time with and without it.
- **Thread safety**: two displays written from two threads at once must not
  crash or serialise → Task 2 measures it.

---

### Task 1: Detect, open, read

**Files:**

- Create: `spikes/ddc/Cargo.toml`, `spikes/ddc/build.rs`,
  `spikes/ddc/src/main.rs`, `spikes/ddc/src/ffi.rs`
- Modify: `docs/prototype/technical-checks.md`

- [ ] **Step 1: Install the header** — `sudo dnf install libddcutil-devel`
      (manual); check `pkg-config --modversion ddcutil` prints `3.0.2`.
- [ ] **Step 2: Write the FFI** for: `ddca_init2`, `ddca_get_display_info_list2`,
      `ddca_free_display_info_list`, `ddca_open_display2`,
      `ddca_close_display`, `ddca_get_non_table_vcp_value`,
      `ddca_set_non_table_vcp_value`, `ddca_enable_verify`,
      `ddca_redetect_displays`, `ddca_rc_name`, `ddca_ddcutil_version_string`,
      with the structs they need copied from `ddcutil_types.h` /
      `ddcutil_c_api.h` of 3.0.2.
- [ ] **Step 3: Write `spike detect`**: init, list displays with each
      one's bus, model, serial, EDID first 16 bytes, connector (the DRM
      connector field), validity and error; open each valid one and read
      `0x10` (current and max). Time each phase.
- [ ] **Step 4: Run it (manual)**, then again with DDC/CI switched off in one
      monitor's own menu — record both outputs and timings.
- [ ] **Step 5: Commit** — `chore: spike libddcutil detection`

---

### Task 2: Write fast

**Files:**

- Modify: `spikes/ddc/src/main.rs`, `docs/prototype/technical-checks.md`,
  `docs/product/mvp.md`

- [ ] **Step 1: Write `spike write <value>`**: open both displays once, then
      write `0x10` to both, first one after the other, then from two threads
      at once; with verification on and off. Time each write.
- [ ] **Step 2: Write `spike drag`**: one thread per display with a one-slot
      mailbox; a producer sends 40 values over 2 s (a slider drag); each
      thread writes the newest value when free. Record how many writes went
      out, and the time from the last value to the last write.
- [ ] **Step 3: Run both (manual)** with the monitors on, and once with one
      monitor in standby — record timings, errors and how long a failing
      write takes to return.
- [ ] **Step 4: Write the report section**: library version, the call list
      with the exact signatures used (plan 12 copies them), connector and
      identifiers per display, timings (detect, open, read, write
      sequential/parallel, verify on/off, drag), standby behaviour.
      "Consequences": check NF-1.2/1.3 and D-2.3 against the numbers.
- [ ] **Step 5: Update the status**: MVP "0. Technical checks" note adds
      "libddcutil checked". Set this plan's row to **Done**; commit
      `docs: libddcutil check`.
