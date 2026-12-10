# Widget Skeleton Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 18 of [the MVP index](2026-12-09-00-mvp-roadmap.md): Kuantum's
tray icon in Plasma's system tray, with a popup that connects to the service
and shows its state messages; a one-command development install.

**Architecture:** A pure-QML plasmoid in `widget/`. `ServiceClient.qml` is
the only file that talks D-Bus (`org.kde.plasma.workspace.dbus`, D-1.4): it
calls `GetState`, watches `StateChanged`, watches the bus name, and exposes
`state` (parsed JSON), `status` and `call(method, args)`. Plan 03's test
widget showed the calls to use.

**Tech Stack:** QML, `org.kde.plasma.plasmoid`, `org.kde.plasma.components`
3, `org.kde.kirigami`, `org.kde.plasma.workspace.dbus`, `kpackagetool6`.

**Spec:** REQ-POP-007 (.1, .2, .3); D-1.2, D-1.3, D-1.4;
`docs/prototype/technical-checks.md` § 3.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- `widget/metadata.json`: `KPlugin.Id` `org.hexmode.kuantum`, `Name`
  `Kuantum`, `Description` "Monitor brightness over DDC/CI, in HDR and
  SDR", `Icon` `brightness-high`, `Version` = `Cargo.toml`'s version,
  `License` `MIT`, `EnabledByDefault` true, `X-Plasma-API-Minimum-Version`
  `6.0`, `X-Plasma-NotificationArea` `true`,
  `X-Plasma-NotificationAreaCategory` `Hardware`.
- Expected `InterfaceVersion`: `1`, a property in `ServiceClient.qml`.
- Calls through `org.kde.plasma.workspace.dbus` (report § 3): the
  callbacks get the pending reply (`reply.value`, `reply.error.name`,
  `reply.error.message`), and every call with arguments gives `signature`
  as a struct of all of them, e.g. `"(si)"` for `SetLevel(s, i)`.
- `status` values: `"connecting"`, `"ready"`, `"notRunning"`,
  `"mismatch"`. On the name disappearing, the client calls `GetState` once
  (which D-Bus activation answers by starting the service, D-1.2) and only
  shows `notRunning` if that fails.
- The client calls `GetState` when it loads, and restarts the service after
  its name disappears at most 3 times a minute (AC-POP-007.1).
- Texts are REQ-POP-007's, exactly.
- `scripts/dev-install.sh`: `cargo build`; write
  `~/.local/share/dbus-1/services/org.hexmode.Kuantum.service` with
  `Exec=<repo>/target/debug/kuantum`, then call the bus's `ReloadConfig`
  (a new services folder isn't seen without it, report § 3);
  `kpackagetool6 -t Plasma/Applet --upgrade widget` (or `--install` the
  first time); stop any running `kuantum`; `systemctl --user restart
  plasma-plasmashell`. `scripts/dev-uninstall.sh` undoes all of it and
  reloads the bus too.

## Review Focus

- **The service down at the moment the popup opens** → status message, then
  the sliders once it's back, without reopening → Task 2 manual step.
- **An older service after an upgrade** (interface 0) → the mismatch text
  with both versions → Task 2 manual step with a patched constant.
- **`StateChanged` arriving before `GetState`'s reply** → the newer one
  wins: the client keeps the latest by arrival, and `GetState` replies older
  than a signal are ignored (a counter) _(plan's call)_.
- **Invalid JSON** (a bug) → logged with `console.warn`, the previous state
  kept.
- **`qmllint` in CI** without Plasma's modules → Task 1 step 4 decides how
  the checks resolve imports.

---

### Task 1: The widget package

**Files:**

- Create: `widget/metadata.json`, `widget/contents/ui/main.qml`,
  `widget/contents/ui/ServiceClient.qml`,
  `widget/contents/ui/FullRepresentation.qml`,
  `widget/contents/ui/StatusMessage.qml`,
  `widget/contents/config/main.xml` (`advanced` Bool false, `expanded`
  StringList empty)
- Modify: `.github/workflows/checks.yml`, `README.md`

**Interfaces:**

- Produces: `ServiceClient` with `property var state`, `property string
  status`, `property string serviceVersion`, `function call(method: string,
  args: list) → void` (async, logs D-Bus errors), signal
  `callFailed(method, message)`; `FullRepresentation` shows
  `StatusMessage { text }` unless `status === "ready"`, else a
  `ColumnLayout` placeholder `content` later plans fill.
- `main.qml`: `PlasmoidItem` with `compactRepresentation` the icon
  (`brightness-high`), `fullRepresentation` `FullRepresentation`, one
  `ServiceClient` shared through a property `client`.

- [ ] **Step 1: Write the files** as above.
- [ ] **Step 2: Lint locally** — `qmllint widget/contents/ui/*.qml` —
      expected: no errors.
- [ ] **Step 3: Add a `qmllint` step** to `checks.yml` after `test`: install
      `qt6-qtdeclarative` and the Plasma QML packages Fedora has
      (`libplasma`, `kf6-kirigami`, `plasma-workspace`) in the container, run
      `qmllint` on every file under `widget/`; fail on any warning in the
      `unqualified`, `syntax` or `type` categories. If an import can't
      resolve in the container, set the `import` category to `info` and
      say so in a comment.
- [ ] **Step 4: README** "Checks" gets the `qmllint` command.
- [ ] **Step 5: Commit** — `feat: widget package and service client`

---

### Task 2: Development install and states

**Files:**

- Create: `scripts/dev-install.sh`, `scripts/dev-uninstall.sh`
- Modify: `README.md`, `docs/product/mvp.md`

- [ ] **Step 1: Write both scripts** as in Global Constraints (`set -euo
      pipefail`, paths from the script's own folder).
- [ ] **Step 2: Install (manual)**: `scripts/dev-install.sh` → the icon is in
      the tray (or enable it once in System Tray settings, as report § 3
      found); opening it shows an empty content area (status `ready`).
- [ ] **Step 3: States (manual)**: `pkill kuantum` with the popup open → the
      popup stays usable (the client restarted it) or shows **Kuantum's
      service isn't running** and recovers; remove the D-Bus service file
      and `pkill kuantum` → the message stays; reinstall → recovers. Change
      the expected interface version to 2 locally → the mismatch text with
      both versions; revert. Stop Plasma's screens is not possible; check
      **No screens found** by running the service with
      `WAYLAND_DISPLAY=nope` from a terminal instead of activation.
- [ ] **Step 4: README** "Running from source": the two scripts.
- [ ] **Step 5: Check and commit** — as in the index's "Verifying"; MVP
      "2. Popup" note "Widget skeleton"; set this plan's row to **Done**;
      commit `feat: widget development install`.
