# Architecture overview

> Status: **Approved** (owner, 2026-12-09)

This is the entry point to the product's architecture. It builds on the
[product vision](../product/vision.md), the [requirements](../requirements/),
the [architecture decisions](decisions.md) (D-x.y) and the
[non-functional requirements](non-functional.md) (NF-x.y).

Rules are numbered **A-x.y**; each file owns one number range. Rules marked _(My
call.)_ were decided while writing and not explicitly confirmed; they can be
revisited cheaply.

## Documents

| File                       | Range | Covers                                                          |
| -------------------------- | ----- | --------------------------------------------------------------- |
| [overview.md](overview.md) | A-1   | Context, technology stack, runtime view, interfaces, repository |

## A-1: Context

```
                       ┌───────────────────── plasmashell ─────────────────────┐
  user ── click,       │  System tray                                           │
          scroll ────▶ │   └─ Kuantum widget (QML, org.hexmode.kuantum)         │
                       │        popup · Configure Kuantum window                │
                       └───────────────┬────────────────────────────────────────┘
                                       │ session D-Bus: org.hexmode.Kuantum
                                       ▼
  brightness keys ──▶ KGlobalAccel ──▶ ┌─────────────── kuantum (Rust service) ──────────────┐
                                       │ D-Bus server · state · settings (config.toml)      │
                                       │ Plasma client (Wayland) · DDC/CI workers           │
                                       └──┬──────────────┬────────────────┬─────────────────┘
                     Wayland:             │              │ libddcutil     │ D-Bus
                     kde_output_device_v2 │              │ (one worker    │ org.kde.osdService
                     kde_output_mgmt_v2   ▼              │  per display)  ▼
                                   KWin (Plasma)         ▼            Plasma's brightness
                                   software brightness,  /dev/i2c-N    indicator
                                   HDR, backlight,        monitors
                                   DDC/CI switch
```

- **A-1.1** The widget never touches a screen; every change goes through the
  service (D-1.1).
- **A-1.2** The service is the single owner of Kuantum's state: screens,
  pairings, levels, Plasma's values for each screen, settings. Everything
  else reads that state from it.

## A-1: Technology stack

| Part                     | Choice                                                            | Reason                                                             |
| ------------------------ | ----------------------------------------------------------------- | ------------------------------------------------------------------ |
| Service language         | Rust, edition 2024 (as in `Cargo.toml`)                           | Owner's choice                                                     |
| D-Bus (server and client)| `zbus`                                                            | Pure Rust, async, the common choice _(My call.)_                   |
| Async runtime            | `tokio`, with DDC/CI on plain threads                             | zbus and Wayland event handling in one loop; libddcutil blocks _(My call.)_ |
| Wayland                  | `wayland-client` + `wayland-scanner` on the `plasma-wayland-protocols` XML, vendored | Plasma's output protocols (D-3.1)          |
| DDC/CI                   | libddcutil through hand-written FFI                               | D-2.1, D-2.2                                                       |
| Settings file            | TOML with `serde`                                                 | Human-readable, Rust's usual _(My call.)_                          |
| Logging                  | `tracing` to stderr                                               | NF-2 _(My call.)_                                                  |
| Widget                   | QML: Plasma Components 3, Kirigami, `org.kde.plasma.workspace.dbus` | Looks like Plasma's own widgets; no compiled code (D-1.1, D-1.4) |
| Packaging                | RPM spec for Copr; `cargo vendor`                                 | D-4.1                                                              |
| Tooling                  | `cargo xtask` for release and version check                       | As in Kinoteka _(My call.)_                                        |

## A-1: Runtime view

**Login.** Plasma loads the widget into the system tray. The widget calls
the service; D-Bus starts `kuantum` (D-1.2). The service reads
`config.toml`, connects to Wayland and binds the output protocols, gets the
screens, claims the brightness keys if that setting is on, then starts
DDC/CI detection in the background and publishes the state with each screen
marked "detecting" (NF-1.4). Detection opens each display, starts its worker,
reads brightness, pairs displays with screens (D-2.4), and publishes the
state again.

**Dragging a slider.** The widget calls `SetLevel(screen, level)` (or the
All monitors equivalent) on each change. The service works out each
screen's target value: through the difference mode for All monitors, then
through the screen's range. It drops the value in that screen's worker
mailbox (DDC/CI) or sends a Plasma request (software brightness or
backlight), updates its state and emits the state signal. Each worker sends
the newest value it has when it is free (D-2.3).

**Brightness key.** KGlobalAccel calls the service's action. The service
applies a step of 5 (or 1) through the difference mode, as above, then
calls the brightness indicator with each screen's level (D-3.4).

**Opening the popup.** The widget shows the state it has, and calls
`Refresh()`. The service asks each worker to read brightness and publishes
any change (NF-1.1).

**Hotplug.** Plasma reports a screen added or removed. The service asks
libddcutil to redetect, stops workers for displays that are gone, starts
workers for new ones, pairs again and publishes the state.

**Shutdown.** At logout the service stops with the session. It saves
settings when they change, not at exit, so nothing is lost (NF-3.4).

## A-1: Interfaces

**D-Bus interface** `org.hexmode.Kuantum1` at `/org/hexmode/Kuantum` on
the session bus. Its names, signatures and the state document's fields are
fixed in [REQ-MON-008](../requirements/monitors.md#req-mon-008-service-interface),
which is the source of truth; this is only the outline.

- Properties: `Version` (s), `InterfaceVersion` (u).
- `GetState() → s`: the whole state as JSON. Signal `StateChanged(s)` with
  the same document whenever anything in it changes.
- Requests: the levels (`SetLevel`, `BeginAllDrag`, `SetAllLevel`, `Step`,
  `Refresh`), Plasma's per-screen controls (`SetSoftwareBrightness`,
  `SetHdrPeak`, `SetHdrNormal`, `SetHdr`), and the settings (`SetName`,
  `SetRange`, `SetPairing`, `Identify`, `SetDifferenceMode`,
  `SetPlasmaDdcCi`, `SetOwnKeys`). A request the service refuses returns a
  D-Bus error with a readable message and changes nothing.

**State document**, in outline: the version, the difference mode, the two
KDE Integration settings and the All monitors level; one entry per screen
(output name, screen name, kind, detecting, warning, level, range, paired
display, software brightness, HDR values and ranges); and the usable DDC/CI
displays.

**Settings file** `$XDG_CONFIG_HOME/kuantum/config.toml`: the difference
mode, the two KDE Integration settings, Plasma's saved brightness keys, and
one table per output name with the name, range and pairing (display I²C
bus and an EDID hash, and whether the user chose it or the rules did). _(My call.)_ The widget keeps only the Advanced
switch and the expanded screens, in its own Plasma configuration.

## A-1: Repository

_(My call.)_

```
Cargo.toml            the service (crate kuantum)
src/                  service: dbus/, plasma/ (Wayland), ddc/ (FFI, workers),
                      state/, settings/, keys/
widget/               the plasmoid: metadata.json, contents/ui/*.qml,
                      contents/config/
protocols/            vendored Plasma Wayland protocol XML
packaging/            kuantum.spec, D-Bus service file, .desktop, metainfo,
                      icons
xtask/                release tool and version check
docs/                 these documents
```

The service's logic (difference modes, ranges, pairing, state) is plain Rust
over traits for "a DDC/CI display" and "Plasma's screens", so tests use fakes
for laptops, screens without DDC/CI and failing monitors (MVP: laptops are
tested this way only).

## Consequences for the requirements

None yet.

## Open questions

None at the moment.
