# DDC/CI Displays Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 12 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the
service finds DDC/CI displays through libddcutil in its own process, opens
them, and reads and writes brightness; tests use a fake.

**Architecture:** `src/ddc/ffi.rs` declares the libddcutil calls report § 2
lists, and nothing else. `src/ddc/mod.rs` defines `DdcDisplay`, the
`DdcBackend` and `DdcHandle` traits, `DdcError`, and pure helpers.
`src/ddc/libddcutil.rs` implements the traits over the FFI.
`src/ddc/fake.rs` is `FakeDdc`, whose displays have settable delays and
failures, for plan 13's and later tests.

**Tech Stack:** libddcutil 3.0.x via hand-written FFI (D-2.2), linked with
`pkg-config` in `build.rs`.

**Spec:** REQ-MON-002 (.1, .3, .5); D-2.1, D-2.2, D-2.5; NF-2.2 (library
version), NF-2.3 (displays found); `docs/prototype/technical-checks.md` § 2.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- `ddca_init2("--enable-dynamic-sleep --syslog NEVER", DDCA_SYSLOG_NEVER,
  DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE, …)`, as report § 2 found: quiet,
  independent of the user's `ddcutilrc`, and as fast as the default
  (without `--enable-dynamic-sleep`, disabling the config file makes every
  call 2.5× slower). _(Plan's call, confirmed by the report.)_
- `ddca_init2` detects displays (485 ms, up to 1.1 s), so it runs inside the
  first `detect`, never at startup (NF-1.4).
- Verification is off (D-2.3). It is a per-thread setting in libddcutil, so
  `write_brightness` calls `ddca_enable_verify(false)` in the thread that
  writes, not once at init.
- `ddca_redetect_displays` closes every open handle and frees every display
  ref: callers close their handles before `detect` (plan 16 stops the
  workers first).
- Only VCP feature `0x10` is read or written.
- `connector`: libddcutil's DRM connector name with the `cardN-` prefix
  removed (`card1-DP-2` → `DP-2`), only when
  `drm_card_connector_found_by` is 1 (found by bus number); `None` when it
  gives none or found it by EDID. On NVIDIA it guesses by EDID and names
  `DP-2` for both identical monitors (report § 2) _(plan's call, for the
  owner's review)_.
- `usable`: the display is valid and a read of `0x10` succeeded at
  detection; otherwise `error` holds the reason (libddcutil's status name
  and message).
- A permission failure opening `/dev/i2c-N` is `DdcError::Permission`,
  logged with "see README, Monitor permissions".
- Every unsafe block has a `// SAFETY:` comment.

## Review Focus

- **A display listed as invalid** (DDC/CI off in the monitor's menu) stays in
  the list with `usable: false` and its connector → test
  `invalid_display_is_listed` (fake) and Task 2 manual step.
- **Freeing libddcutil's lists and handles** exactly once → `Drop` impls;
  Task 2 manual run under `valgrind --leak-check=summary` for `--displays`.
- **libddcutil not initialised twice** (redetect calls) → `LibDdcutil` is a
  once-only value; test `init_once` is not possible without hardware, so
  the type makes a second init impossible (`get` returns the one instance
  from a `OnceLock`).
- **Blocking calls** never run on the async runtime → the traits are
  synchronous and documented "call from a worker or `spawn_blocking`".
- **A monitor reporting max 0** → `max_value` 0 is passed through;
  `levels` handles it (plan 08).

---

### Task 1: Types, traits and the fake

**Files:**

- Create: `src/ddc/mod.rs`, `src/ddc/fake.rs`
- Modify: `src/lib.rs`

**Interfaces:**

- Consumes: `edid::hash` (plan 10).
- Produces:

```rust
pub struct DdcDisplay {
    pub bus: u32, pub model: String, pub serial: String,
    pub edid_hash: String, pub connector: Option<String>,
    pub usable: bool, pub error: Option<String>,
    pub brightness: u16, pub max_brightness: u16, // valid when usable
}
pub enum DdcError { Permission(String), NoReply(String), Other(String) } // Display + Error
pub trait DdcBackend: Send + Sync + 'static {
    fn detect(&self) -> Vec<DdcDisplay>;                      // blocking; also redetects
    fn open(&self, bus: u32) -> Result<Box<dyn DdcHandle>, DdcError>;
}
pub trait DdcHandle: Send + 'static {
    fn read_brightness(&mut self) -> Result<(u16, u16), DdcError>; // (current, max)
    fn write_brightness(&mut self, value: u16) -> Result<(), DdcError>;
}
pub fn ddc::connector_from_drm(name: &str) -> Option<String>;
pub mod fake {
    pub struct FakeDdc; // Clone, shares state
    pub struct FakeDisplay { pub bus: u32, pub edid_hash: String, pub connector: Option<String>,
        pub usable: bool, pub brightness: u16, pub max_brightness: u16,
        pub write_delay: Duration, pub fail_writes: u32 /* next N writes fail */ }
    impl FakeDdc { pub fn new(displays: Vec<FakeDisplay>) -> Self;
        pub fn set_displays(&self, displays: Vec<FakeDisplay>);
        pub fn writes(&self, bus: u32) -> Vec<u16>;           // every write that reached the display
        pub fn brightness(&self, bus: u32) -> u16;
        pub fn set_brightness(&self, bus: u32, value: u16);   // as if the monitor's buttons
        pub fn fail_next_writes(&self, bus: u32, n: u32); }
}
```

- [ ] **Step 1: Write the failing tests**: `connector_from_drm_cases`
      (`card1-DP-2` → `DP-2`; `card0-HDMI-A-1` → `HDMI-A-1`; `""` → `None`;
      `DP-3` → `DP-3`); `fake_detect_lists_all` ; `invalid_display_is_listed`;
      `fake_write_then_read`; `fake_write_delay_is_applied` (a 50 ms delay
      makes `write_brightness` take ≥ 50 ms); `fake_failures_then_success`
      (`fail_next_writes(8, 1)` → first write `NoReply`, second ok);
      `fake_open_unusable_fails`.
- [ ] **Step 2: Run them and see them fail** — `cargo test ddc`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: DDC/CI types and fake backend`

---

### Task 2: libddcutil

**Files:**

- Create: `src/ddc/ffi.rs`, `src/ddc/libddcutil.rs`, `build.rs`
- Modify: `Cargo.toml`, `src/main.rs`, `README.md`, `docs/product/mvp.md`

**Interfaces:**

- Produces: `ddc::libddcutil::LibDdcutil::get() -> Result<Arc<LibDdcutil>,
  DdcError>` (the one instance, kept in a `OnceLock`) implementing
  `DdcBackend`;
  `LibDdcutil::version(&self) -> String`. Binary flag `kuantum --displays`:
  detect, print the list as JSON, exit.

- [ ] **Step 1: Write `build.rs`** linking `ddcutil` through `pkg-config`
      (`pkg-config` crate as a build-dependency).
- [ ] **Step 2: Write `ffi.rs`** from report § 2's call list and structs.
- [ ] **Step 3: Implement `LibDdcutil`**: init once; `detect` =
      `ddca_redetect_displays` (after the first call) + info list → for each
      display read `0x10` through a short-lived open to fill `usable`,
      `brightness`, `max_brightness`; `open` returns a handle owning
      `DDCA_Display_Handle`, closed on `Drop`.
- [ ] **Step 4: Log** at startup `libddcutil <version>` (NF-2.2) from `main`.
- [ ] **Step 5: Check (manual)**: `cargo run -- --displays` → two displays,
      buses 8 and 9, `usable: true`, brightness as `ddcutil getvcp 10`
      shows, connector `null` for both (found by EDID, report § 2); time
      it (`time`) — about 0.5 s, init included. Switching DDC/CI off in a
      monitor's menu isn't possible on the owner's monitors (report § 2):
      `FakeDdc` covers that case. Run once under `valgrind --leak-check=summary` → no
      "definitely lost" from Kuantum's frames.
- [ ] **Step 6: README** "Monitor permissions": the udev rule from
      `ddcutil`, how to check access (`ls -l /dev/i2c-*`, `getfacl`), and
      `sudo dnf install ddcutil` if the rule is missing.
- [ ] **Step 7: Check and commit** — as in the index's "Verifying"; MVP
      note adds "DDC/CI displays"; set this plan's row to **Done**; commit
      `feat: DDC/CI through libddcutil`.
