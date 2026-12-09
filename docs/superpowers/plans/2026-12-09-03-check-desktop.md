# Check: Plasma's Desktop Services Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 03 of [the MVP index](2026-12-09-00-mvp-roadmap.md): check
every Plasma service the design leans on besides the output protocol: moving
the brightness keys (D-3.3), the brightness indicator (D-3.4), a third-party
tray widget shown by default, the widget's D-Bus access from QML (D-1.4),
the Configure window (MVP area 4), the laptop backlight path (D-3.5), the
HDR Calibration tool's ranges (MVP area 1) and where an activated service's
stderr goes (NF-2.1).

**Architecture:** A throwaway spike: a tiny test plasmoid in
`spikes/desktop/plasmoid/` and shell commands (`gdbus`, `busctl`). Source
facts come from Plasma 6.8.4's source (KWin, plasma-workspace, kscreen,
powerdevil), cited by file and line in the report.

**Tech Stack:** QML, `gdbus`, `busctl`, `kpackagetool6`, git.

**Spec:** `docs/architecture/decisions.md` D-1.2, D-1.4, D-3.3–D-3.5;
`docs/product/mvp.md` areas 1, 4, 5 and step 0;
`docs/architecture/non-functional.md` NF-2.1.

## Global Constraints

- As plan 01: throwaway, no tests. The report is
  `docs/prototype/technical-checks.md`, section "3. Plasma's desktop
  services".
- Every change to the owner's desktop (shortcuts, installed test widget,
  tray settings) is undone by the end of the task that made it, and the
  report says how it was undone.
- Before touching shortcuts, back up `~/.config/kglobalshortcutsrc` to the
  scratch folder; restore it if anything goes wrong.

## Review Focus

- **Brightness keys left dead** if the move half-fails → Task 1 step 1
  backs up, step 4 checks the keys work again through Plasma.
- **Third-party widgets not shown in the tray by default** → Task 2 records
  what happens on a fresh `knownItems` entry, which decides a README step.
- **Big JSON strings through the QML D-Bus module** (a 2 KB state) → Task 2
  passes one.
- **Plasma's Configure window Apply button** for pages that save through
  D-Bus rather than `cfg_` properties → Task 2 records whether Apply stays
  disabled and whether closing the window asks to save.
- **Laptop panels** can't be tried here → Task 3 reads it from source.

---

### Task 1: Keys and the indicator

**Files:**

- Create: `docs/prototype/technical-checks.md` section 3 (if plan 01 or 02
  hasn't created the file, create it with their empty headings)

- [ ] **Step 1: Back up** `~/.config/kglobalshortcutsrc` (manual).
- [ ] **Step 2: Move the keys** with `gdbus call` on
      `org.kde.kglobalaccel /kglobalaccel`: register a test component
      `org.hexmode.KuantumSpike` with the four actions (`doRegister`), give
      them `Monitor Brightness Up/Down` and `Shift+` variants
      (`setShortcutKeys`, the key codes Qt uses), and clear the same keys from
      `org_kde_powerdevil`'s four actions (`setForeignShortcutKeys`).
      Record the exact calls, action ID arrays and key codes.
- [ ] **Step 3: Check (manual)**: pressing the key emits
      `globalShortcutPressed` for the test component
      (`dbus-monitor "interface='org.kde.kglobalaccel.Component'"`) and
      Plasma's brightness no longer changes.
- [ ] **Step 4: Give them back** the same way, unregister the test
      component, and check the keys change brightness through Plasma
      again (manual). Record what `kglobalshortcutsrc` holds before and after.
- [ ] **Step 5: The indicator**: introspect `org.kde.plasmashell
      /org/kde/osdService` and record `screenBrightnessChanged`'s full
      signature; call it for `DP-2` at 30 and `DP-3` at 60 and record what
      shows and on which screen.
- [ ] **Step 6: Commit** — `docs: check of keys and the brightness indicator`

---

### Task 2: The test widget

**Files:**

- Create: `spikes/desktop/plasmoid/metadata.json`,
  `spikes/desktop/plasmoid/contents/ui/main.qml`,
  `spikes/desktop/plasmoid/contents/config/config.qml`,
  `spikes/desktop/plasmoid/contents/ui/ConfigTest.qml`,
  `spikes/desktop/service.py` (a 30-line session D-Bus service with
  `GetState() → s`, `StateChanged(s)` and a `Version` property)
- Modify: `docs/prototype/technical-checks.md`

- [ ] **Step 1: Write the widget**: metadata with `X-Plasma-NotificationArea`
      `true`, `X-Plasma-NotificationAreaCategory` `Hardware`, `KPlugin`
      `EnabledByDefault` `true`; a popup that calls `GetState`, reads
      `Version`, shows the JSON's length, and updates on `StateChanged`
      (`org.kde.plasma.workspace.dbus` `SessionBus.asyncCall`, `Properties`,
      `SignalWatcher`, `DBusServiceWatcher`); one config page with a
      `Switch` that calls the service instead of using a `cfg_` property.
- [ ] **Step 2: Install it** with `kpackagetool6 -t Plasma/Applet -i` and
      restart plasmashell (`systemctl --user restart plasma-plasmashell`)
      (manual) — record whether the icon appears in the tray by itself, or
      only after enabling it in System Tray settings.
- [ ] **Step 3: Exercise it (manual)** with `service.py` running: a 2 KB
      state arrives, `StateChanged` updates it, the service watcher sees the
      service stop and start; the Configure window shows the test page and
      an About page, and whether Apply/OK enable after using the switch.
- [ ] **Step 4: D-Bus activation and stderr**: install a
      `~/.local/share/dbus-1/services/org.hexmode.KuantumSpike.service`
      that starts `service.py`; with it stopped, the widget's call starts it.
      Record where its stderr lands (`journalctl --user -t …` or the unit
      name) (manual).
- [ ] **Step 5: Undo**: remove the widget (`kpackagetool6 -r`), the
      service file, any tray entries added; record it.
- [ ] **Step 6: Commit** — `chore: spike test widget and D-Bus activation`

---

### Task 3: From Plasma's source

**Files:**

- Modify: `docs/prototype/technical-checks.md`, `docs/product/mvp.md`

- [ ] **Step 1: Clone at `v6.8.4`** (scratch folder): `kwin`,
      `plasma-workspace`, `powerdevil`, `kscreen`.
- [ ] **Step 2: Laptop backlight**: find how KWin applies an output's
      brightness on an internal panel (backlight device or not), the lowest
      value it allows, and what PowerDevil's own widget allows as minimum.
      Record files and lines.
- [ ] **Step 3: HDR Calibration ranges**: find the tool's peak and SDR
      ("normal") brightness slider ranges and steps, and any rule between
      them (normal ≤ peak). Record files and lines.
- [ ] **Step 4: Tray default**: in `plasma-workspace/applets/systemtray`,
      find how `EnabledByDefault` and `knownItems` decide whether a new
      widget is shown; confirm Task 2's observation.
- [ ] **Step 5: Write "Consequences"** for the whole of section 3: each
      decision or MVP point that changes, with the new text proposed.
- [ ] **Step 6: Update the status**: MVP "0. Technical checks" row **Done**
      when plans 01 and 02 are too. Set this plan's row to **Done**; commit
      `docs: check of Plasma's desktop services`. The owner reads the three
      reports before plan 04 starts.
