# Plasma Screens Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 10 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the
service knows Plasma's screens and their values, and follows changes, through
`kde_output_device_v2`.

**Architecture:** `src/plasma/` has three parts. `mod.rs`: the `PlasmaScreen`
type, the `Plasma` trait the engine uses, and pure conversion from collected
device events to `PlasmaScreen`. `wayland.rs`: a thread with its own Wayland
connection and event queue that collects each device's events until `done`
and publishes the list on a `tokio::sync::watch` channel. `fake.rs`:
`FakePlasma` for tests. Plan 11 adds the requests. `src/edid.rs` gives a
stable EDID hash that pairing (plan 14) compares across Plasma and
libddcutil.

**Tech Stack:** `wayland-client` 0.31, `wayland-scanner` 0.31, the protocol
XML from plan 01 copied to `protocols/`, `tokio` watch.

**Spec:** REQ-MON-001 (.1, .2, .3), REQ-MON-007 (.3); D-3.1; NF-2.2
(protocol versions), NF-5.2; `docs/prototype/technical-checks.md` § 1 (units).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Bind each global at `min(offered, highest the vendored XML knows)`; log
  the versions bound.
- Devices are not globals: bind `kde_output_device_registry_v2` (v21 or
  higher; lower is a protocol error) and take each `kde_output_device_v2`
  from its `output` event, which also announces screens connected later. A
  device's `removed` event drops it (report § 1).
- Only enabled outputs are screens. Screens are sorted by output name.
- `brightness_percent`: Plasma's brightness converted to whole percent as
  report § 1 records: the protocol unit is 0–10000, so `round(v / 100)`.
  `None` when the output has no brightness capability.
- `edid::hash(edid: &[u8]) -> String`: 64-bit FNV-1a of the first 128
  bytes (the base block; all of them if fewer) as 16 lowercase hex digits;
  an empty EDID hashes to `""`. libddcutil gives only the base block while
  Plasma gives the whole EDID, so pairing compares base blocks
  (REQ-MON-003); test `edid_hash_uses_base_block` (a 256-byte EDID hashes
  like its first 128 bytes).
- A screen is a laptop panel when its output name starts with `eDP`, `LVDS`
  or `DSI`, or the protocol marks it internal (report § 1) _(plan's call)_.

## Review Focus

- **A compositor without the protocol** (another desktop, a nested session)
  → the service logs an error and keeps running with no screens → Task 2
  manual check.
- **A field the bound version doesn't send** (older Plasma) → stays `None`,
  and the control is absent (REQ-MON-007.3) → test
  `ac_mon_007_3_missing_fields_are_none`.
- **A screen disabled in System Settings** disappears from the list → test
  `disabled_output_is_not_a_screen`.
- **Two identical monitors** get distinct entries keyed by output name →
  test `identical_edids_are_two_screens`.
- **A burst of events without `done`** is not published half-way → Task 2
  publishes only on `done`.

---

### Task 1: Types and conversion

**Files:**

- Create: `src/plasma/mod.rs`, `src/plasma/fake.rs`, `src/edid.rs`
- Modify: `src/lib.rs`

**Interfaces:**

- Produces:

```rust
pub struct PlasmaScreen {
    pub output: String, pub uuid: String,
    pub make: String, pub model: String, pub serial: String,
    pub edid_hash: String,
    pub is_panel: bool,
    pub brightness_percent: Option<u8>,
    pub hdr_supported: bool, pub hdr_on: bool,
    pub sdr_brightness_nits: Option<u32>,
    pub peak_nits: Option<u32>, pub peak_override_nits: Option<u32>,
    pub ddc_ci_allowed: Option<bool>,
}
pub struct DeviceEvents { /* every field the protocol sends, as received */ }
pub fn screen_from_events(ev: &DeviceEvents) -> Option<PlasmaScreen>; // None if disabled
pub trait Plasma: Send + Sync + 'static {
    fn screens(&self) -> tokio::sync::watch::Receiver<Vec<PlasmaScreen>>;
}
pub mod fake { pub struct FakePlasma; impl FakePlasma {
    pub fn new(screens: Vec<PlasmaScreen>) -> Self;
    pub fn set_screens(&self, screens: Vec<PlasmaScreen>);
} }
pub fn edid::hash(edid: &[u8]) -> String;
```

  Plus `PlasmaScreen::test(output: &str) -> PlasmaScreen` (a DDC-capable
  external HDR screen with plausible values) for other modules' tests.

- [ ] **Step 1: Write the failing tests**: `ac_mon_001_1_all_values_mapped`
      (a full `DeviceEvents` for `DP-2` → every field); `brightness_unit`
      (the protocol's maximum → 100, half → 50);
      `ac_mon_007_3_missing_fields_are_none`; `disabled_output_is_not_a_screen`;
      `ac_mon_001_3_edp_is_panel` (`eDP-1` → `is_panel`);
      `identical_edids_are_two_screens`; `edid_hash_is_stable` (a fixed
      128-byte EDID → a fixed string, recorded in the test);
      `fake_publishes_changes` (`set_screens` → the receiver sees it).
- [ ] **Step 2: Run them and see them fail** — `cargo test plasma edid`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: Plasma screen types`

---

### Task 2: The Wayland client

**Files:**

- Create: `src/plasma/wayland.rs`, `protocols/kde-output-device-v2.xml`,
  `protocols/kde-output-management-v2.xml`, `protocols/README.md` (source
  release and date)
- Modify: `Cargo.toml`, `src/main.rs`, `docs/product/mvp.md`

**Interfaces:**

- Produces: `plasma::wayland::WaylandPlasma::connect() ->
  Result<WaylandPlasma, PlasmaError>` implementing `Plasma`; `pub enum
  PlasmaError { NoCompositor(String), ProtocolMissing(&'static str),
  Refused(String), Gone }` with readable `Display`. Binary flag `kuantum
  --screens`: connect, wait for the first list, print it as JSON, exit.

- [ ] **Step 1: Generate the bindings** with `wayland-scanner` macros from
      `protocols/`, as plan 01's spike did.
- [ ] **Step 2: Implement `WaylandPlasma`**: a named thread
      `plasma-wayland`; per device a `DeviceEvents` filled from events, and
      on `done` the whole list rebuilt with `screen_from_events`, sorted,
      sent on the watch. Outputs added or removed update the list.
- [ ] **Step 3: Wire `main`**: connect at startup (failure → log error,
      continue with no screens); `--screens` as above.
- [ ] **Step 4: Check (manual)**: `cargo run -- --screens` → `DP-2` and
      `DP-3` with the values `kscreen-doctor -o` shows. Toggle HDR in System
      Settings while `cargo run` runs with `KUANTUM_DEBUG=1` → a debug line
      with the new list. `WAYLAND_DISPLAY=nope cargo run -- --screens` →
      the `NoCompositor` error.
- [ ] **Step 5: Check and commit** — as in the index's "Verifying"; MVP
      note adds "Plasma screens"; set this plan's row to **Done**; commit
      `feat: read Plasma's screens`.
