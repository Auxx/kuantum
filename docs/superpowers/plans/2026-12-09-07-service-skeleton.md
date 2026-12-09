# Service Skeleton Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 07 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the
`kuantum` binary owns `org.hexmode.Kuantum` on the session bus, logs as
NF-2 asks, and answers `Version`, `InterfaceVersion` and `GetState` (with no
screens yet).

**Architecture:** `src/main.rs` starts a tokio runtime, initialises logging
(`log::init`), and serves `dbus::KuantumInterface` at
`/org/hexmode/Kuantum`. The interface holds a `tokio::sync::watch::Receiver
<String>` with the current state document; plan 15 connects it to the
engine. This plan sends a fixed empty document.

**Tech Stack:** `zbus` 5 (tokio feature), `tokio` (rt-multi-thread, macros,
sync), `tracing`, `tracing-subscriber` (env-filter, fmt), `serde`,
`serde_json`.

**Spec:** REQ-MON-008 (.1, .2, .3); NF-2.1, NF-2.2 (version part), NF-2.5;
NF-1.4.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Names: bus `org.hexmode.Kuantum`, path `/org/hexmode/Kuantum`, interface
  `org.hexmode.Kuantum1`, `INTERFACE_VERSION = 1`, `Version` =
  `env!("CARGO_PKG_VERSION")`.
- If the bus name is already owned, the service logs an error ("Kuantum is
  already running") and exits with status 1 _(plan's call)_.
- Log format: time since start, level, message, to stderr; default level
  `info`; `debug` when `KUANTUM_DEBUG` is set to any value.

## Review Focus

- **A second instance** (D-Bus activation racing a manual start) → exits
  cleanly → Task 2 manual step.
- **No session bus** (started from a TTY) → logs the error and exits 1, no
  panic → Task 2 manual step.
- **The empty state document** must already have the final top-level
  fields, so the widget (plan 18) can be built against it → Task 1 test.

---

### Task 1: Logging and the interface

**Files:**

- Create: `src/lib.rs`, `src/log.rs`, `src/dbus.rs`, `src/state.rs`
- Modify: `Cargo.toml`, `src/main.rs`

**Interfaces:**

- Produces: `kuantum::log::init()`; constants `kuantum::dbus::{BUS_NAME,
  OBJECT_PATH, INTERFACE_VERSION}`; `kuantum::dbus::KuantumInterface::new(
  state: tokio::sync::watch::Receiver<String>) -> KuantumInterface`; D-Bus
  properties `Version` (s), `InterfaceVersion` (u); method `GetState() → s`;
  signal `StateChanged(s)` emitted by `dbus::emit_state_changes(conn:
  zbus::Connection, state: watch::Receiver<String>)` (a task that emits on
  every change). `kuantum::state::empty_state_json() -> String`.

- [ ] **Step 1: Write the failing tests** in `src/dbus.rs`, each on a
      zbus peer-to-peer connection pair (`zbus::connection::Builder::
      unix_stream` over `UnixStream::pair()`):
      `ac_mon_008_2_version_and_interface_version` (`Version` equals
      `CARGO_PKG_VERSION`, `InterfaceVersion` equals 1);
      `ac_mon_008_3_get_state_returns_current_document` (send `"{\"a\":1}"`
      on the watch → `GetState` returns it);
      `ac_mon_008_3_state_changed_signal` (a new watch value → one
      `StateChanged` with it). In `src/state.rs`:
      `empty_state_has_all_top_level_fields` (`version`, `differenceMode`
      = `"keep-gap"`, `ownKeys` = true, `plasmaDdcCi` = false,
      `allLevel` = null, `screens` = [], `displays` = []).
- [ ] **Step 2: Run them and see them fail** — `cargo test`.
- [ ] **Step 3: Implement** `log`, `state::empty_state_json`, `dbus`.
- [ ] **Step 4: Run them and see them pass** — `cargo test`.
- [ ] **Step 5: Commit** — `feat: service D-Bus interface skeleton`

---

### Task 2: The binary

**Files:**

- Modify: `src/main.rs`, `README.md`, `docs/product/mvp.md`

- [ ] **Step 1: Write `main`**: `log::init()`; log `Kuantum <version>
      starting`; connect to the session bus, serve the interface, request
      the name (`DoNotQueue`), on failure log and exit 1; spawn
      `emit_state_changes`; wait for SIGTERM/SIGINT, log `stopping`, exit 0.
- [ ] **Step 2: Check (manual)**: `cargo run` in one terminal; in another
      `busctl --user get-property org.hexmode.Kuantum /org/hexmode/Kuantum
      org.hexmode.Kuantum1 Version` → the version; `busctl --user call …
      GetState` → the empty document. A second `cargo run` → "already
      running", exit 1. `env -u DBUS_SESSION_BUS_ADDRESS cargo run` → an
      error line, exit 1.
- [ ] **Step 3: README**: "Running from source" — `cargo run`, and
      `KUANTUM_DEBUG=1` for debug lines.
- [ ] **Step 4: Check and commit** — as in the index's "Verifying"; MVP
      "1. Screens and DDC/CI" note "Service skeleton"; set this plan's row to
      **Done**; commit `feat: kuantum service binary`.
