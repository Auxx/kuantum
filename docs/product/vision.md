# Product vision

> Status: **Approved** (owner, 2026-12-09)

This document describes the product's purpose, its users, its goals and its
long-term direction. Requirements, the MVP and the architecture build on it.

## Problem

People who run KDE Plasma with external monitors, and HDR monitors in
particular, want to set brightness the way they set volume: from the system
tray, quickly, per monitor or all at once. Plasma's built-in **Brightness and
Color** widget falls short:

| Situation                       | What Plasma does today                                                                   | What is missing                                                             |
| ------------------------------- | ---------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| External monitor, HDR on        | Dims in software only; DDC/CI is not used in HDR mode, whatever its DDC/CI switch says  | Real (hardware) brightness of the monitor                                   |
| Several monitors                | One slider per monitor, no way to move them together while keeping their balance        | One control for all monitors, with a choice of how differences are treated |
| HDR peak and normal brightness  | Only in System Settings and the HDR Calibration tool                                     | Quick access next to the brightness slider                                  |
| Two identical monitors          | Both carry the same model name                                                           | Telling them apart and naming them                                          |
| DDC/CI range                    | Full 0–100 of the monitor's own scale                                                    | A per-monitor minimum and maximum, so 0 and 100 mean something useful      |

Running the `ddcutil` command for each change is slow: each run looks for the
monitors again before it does anything.

**Kuantum replaces Plasma's brightness widget with one that uses DDC/CI in HDR
and SDR, controls all monitors together or one at a time, and puts the HDR
brightness controls one click away.**

## Users

### The Plasma user with HDR monitors

- **Role:** someone who works and watches on a desktop PC running KDE Plasma
  (Wayland) with one or more external monitors, some or all of them HDR.
- **Technical level:** installs software from a Copr repository, an AUR
  package or an AppImage; doesn't want to write udev rules or run
  `ddcutil` by hand.
- **Primary use:** turns brightness down in the evening and up in the
  morning with the brightness keys or one slider; now and then adjusts one
  monitor, or the HDR peak and normal brightness, without opening System
  Settings.
- **What disappoints them today:** in HDR mode the brightness slider only
  dims the picture in software, so blacks get grey and the backlight stays
  at full power; changing hardware brightness means the monitor's own
  buttons.

### The laptop user

- Uses Kuantum's brightness keys and tray icon for the laptop panel (its
  backlight) and any external monitors. Kuantum takes over the brightness
  keys, so it has to handle the laptop panel as well as Plasma does.

### What this means for the design

- A system-tray widget whose popup looks and opens like Plasma's own.
- Simple by default: one slider for everything. Per-monitor and HDR controls
  are one switch away, not in the way.
- Kuantum talks to monitors over DDC/CI in-process, keeps them open and
  drives them in parallel, so sliders and keys feel immediate.
- It replaces Plasma's brightness control fully: keys, scrolling on the tray
  icon, laptop backlights and monitors without DDC/CI.
- Installing it is one package; no manual setup of permissions.

## Goals

### 1. Hardware brightness in HDR and SDR

Every external monitor that supports DDC/CI gets its brightness changed over
DDC/CI, whether HDR is on or off.

### 2. All monitors together, or one at a time

One slider controls every screen by default; Advanced mode shows one slider
per screen and, per screen, the full set of brightness controls (DDC/CI,
software, HDR peak, HDR normal, HDR on/off).

### 3. A full replacement for Plasma's brightness widget

Brightness keys, scrolling on the tray icon, laptop backlights and monitors
without DDC/CI all work through Kuantum.

### 4. Fast

Dragging a slider or pressing a key changes the monitors without a
noticeable delay, and all monitors change at the same time.

### 5. Easy to install

One package per distribution (Copr for Fedora, AUR for Arch) or one AppImage,
with no manual setup.

## Non-goals

- **Dimming when idle.** That stays Plasma's.
- **Colour temperature and Night Light.**
- **Brightness presets and schedules.**
- **DDC/CI controls other than brightness** (contrast, input switching,
  volume).
- **Desktops other than KDE Plasma, and X11 sessions.**

### Not now, maybe later

- The AppImage and the AUR package (right after the MVP).
- A KDE Store listing for the widget.
- Other distributions' repositories (openSUSE through Copr, Debian, Ubuntu).
- Translations.

## Open questions

None at the moment.
