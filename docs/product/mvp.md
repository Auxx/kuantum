# MVP

> Status: **Approved** (owner, 2026-12-09)

This document defines the **minimum viable product (MVP)**: the smallest release
of the product that delivers the core promise of the [vision](vision.md) to one
kind of user, end to end. It decides what is built first. It does not change the
vision: everything left out here is deferred, not dropped.

The [requirements](../requirements/) stay the source of truth for behaviour.
This document lists the points each requirement file must cover; the files
themselves are written as the first task of each area's step in the
[order of work](#order-of-work).

Points marked _(My call.)_ were proposed during the MVP discussion and not
confirmed separately; they can be revisited cheaply. Points marked _(Owner
decision, date.)_ were decided by the owner.

## Purpose

The MVP is the release the owner installs from Copr on their own Fedora
desktop and uses instead of Plasma's Brightness and Color widget, every day,
with both HDR monitors. It proves that:

- DDC/CI brightness works in HDR and SDR, fast, on several monitors at once
  (vision goals 1 and 4);
- the popup, Advanced mode and the expanded view give every brightness
  control in one place (vision goal 2);
- brightness keys and scrolling on the tray icon work through Kuantum
  (vision goal 3);
- the widget-plus-service split installs as one package and starts by
  itself (vision goal 5).

## Target user

The Plasma user with HDR monitors (see the [vision](vision.md#users)): the
owner's machine is Fedora with KDE Plasma 6.8 on Wayland, an NVIDIA GPU and
two identical 4K HDR monitors (HKC S2741LM) on `DP-2` and `DP-3`, both with
HDR on.

Consequences of serving this user first:

- Linux, KDE Plasma 6 on Wayland only. X11 and other desktops are not
  supported.
- Fedora only, through Copr. The AppImage and the AUR package come right
  after the MVP. (Owner decision, 2026-12-09.)
- English UI only. Strings still go through Plasma's `i18n()`. _(My call.)_
- **Laptop panels and other screens without DDC/CI are in scope but
  untested on real hardware**: the owner has no laptop. They are covered by
  automated tests with fake screens, and the owner can check the non-DDC/CI
  path by switching DDC/CI off in a monitor's own menu. The README says that
  laptops are untested. (Owner decision, 2026-12-09.)
- Tested with an NVIDIA GPU only. AMD and Intel are expected to work through
  the same libddcutil and Plasma interfaces; untested behaviour on them does
  not block the MVP. _(My call.)_

## Goal of the MVP

> "I install Kuantum from Copr, and from then on I set my monitors'
> brightness from the tray or the brightness keys, in HDR and SDR, both at
> once or one at a time, and reach HDR peak and normal brightness without
> opening System Settings."

### Exit criteria

1. On the owner's Fedora, after `dnf copr enable` and `dnf install kuantum`
   and a new login, Kuantum's tray icon is in the system tray and every
   in-scope item below works on both monitors, with HDR on and with HDR
   off. With HDR off, the check runs with **Let Plasma control monitor
   brightness over DDC/CI** turned off, as the owner expects SDR users to
   do (D-3.2); with
   it on, Plasma and Kuantum share the hardware brightness and Kuantum only
   catches up when the popup opens, which is accepted (see Risks).
   _(My call.)_
2. The brightness keys and scrolling on the tray icon change the monitors
   through Kuantum, and Plasma no longer changes them. _(My call.)_
3. With DDC/CI switched off in one monitor's own menu, that monitor works as
   a non-DDC/CI screen (software brightness) after it is reconnected or
   Kuantum is restarted. _(My call.)_
4. Merging a release pull request produces a Copr build of that version for
   every supported Fedora release, with no other manual steps, and `dnf
   upgrade` picks it up. _(My call.)_
5. The PR checks pass on `master`.

## In scope

Each area below names its requirement file and lists the points that file
must cover. Its IDs follow the pattern REQ-<AREA>-NNN / AC-<AREA>-NNN.N. All
points listed here are in the MVP in full unless marked _limited_.

### 1. Screens and DDC/CI ([REQ-MON](../requirements/monitors.md))

**Screens.**

- The service learns the screens from Plasma (D-3.1): for each enabled
  screen, its output name, make and model, EDID, whether it is a laptop
  panel, whether it supports HDR and whether HDR is on, its software
  brightness, HDR peak and normal brightness, and the state of Plasma's
  DDC/CI switch. It follows changes Plasma reports (a screen added or
  removed, HDR switched in System Settings) as they happen.
- A laptop panel is never treated as a DDC/CI screen.

**DDC/CI detection.**

- The service uses **libddcutil** in its own process, not the `ddcutil`
  command (D-2.1). (Owner decision, 2026-12-09.)
- It finds DDC/CI displays when it starts and again whenever Plasma reports
  a screen added or removed. A display that answers a read of brightness
  (VCP feature `0x10`) is usable; one that doesn't is logged with the reason
  and ignored.
- Detection runs in the background. Until it finishes, the popup shows the
  screens with their main sliders disabled. _(My call.)_
- A display the service can't open for lack of permission is logged with a
  pointer to the README's permission section; its screen falls back to
  software brightness. _(My call.)_

**Pairing.**

- Each DDC/CI display is paired with at most one screen, using the first
  rule that settles it: _(My call for the order of rules 1 and 2.)_
  1. the DRM connector libddcutil reports for the display, when it found
     it by the display's I²C bus (not by EDID), names exactly one screen
     and no other display claims the same connector.
     Claims are counted over **every** display libddcutil finds, including
     ones that don't answer DDC/CI, so a monitor with DDC/CI switched off
     still blocks a wrong match; _(My call.)_
  2. the EDID, when it is identical on exactly one screen and one display;
  3. order: the remaining screens sorted by output name and the remaining
     displays by I²C bus number, paired one to one. (Owner decision,
     2026-12-09.)
- Every pairing is remembered, whether the rules made it or the user chose
  it in Settings → Monitors (area 4), and is reused before the rules for as
  long as both the screen (by output name) and the display (by I²C bus and
  EDID) are still found, answering DDC/CI or not. A pairing the user chose
  always wins over a remembered automatic one. So once the guess is right,
  or corrected, it stays right when a monitor stops answering or a bus
  number moves. _(My call.)_
- On the owner's machine rules 1 and 2 don't settle it (libddcutil finds
  the connector by EDID and reports `DP-2` for both displays, and the EDIDs
  are identical), so rule 3 pairs
  `DP-2` with `/dev/i2c-8` and `DP-3` with `/dev/i2c-9`.
- A screen left without a display after pairing is a non-DDC/CI screen.
- The log records each pairing and the rule that made it.

**The main slider and levels.**

- Each screen has one **main slider**, from level 0 to 100. On a DDC/CI
  screen it drives DDC/CI brightness; on a laptop panel the backlight; on any
  other screen software brightness. (Owner decision, 2026-12-09.)
- The screen's **range** (minimum and maximum, area 4) maps levels to
  values: level 0 sends the minimum, level 100 the maximum, in between
  spread evenly and rounded to the nearest value. Minimum and maximum are
  percentages of the most the screen accepts (the DDC/CI maximum the
  monitor reports for `0x10`, or Plasma's brightness scale). The default
  range is 0–100. _(My call.)_
- A value outside the range (set with the monitor's own buttons, say) is
  shown as level 0 or 100 and not changed until the user moves the slider.
  _(My call.)_
- A laptop panel's level 0 sends Plasma's brightness 0, the lowest
  Plasma's own widget allows; KWin keeps the panel lit at it (technical
  checks § 3). _(My call.)_

**Speed.** (Vision goal 4; NF-1.)

- Each DDC/CI display has its own worker that keeps the display open, so
  all displays change at the same time.
- A new value for a display replaces any value still waiting to be sent:
  while a slider is dragged, only the latest value goes out. (Owner
  request, 2026-12-09.)
- Writes are not verified by reading back. Values are read at detection and
  again, in the background, each time the popup opens; the popup shows the
  values it already has right away and updates them if the read finds a
  change. _(My call.)_
- A write that fails is retried once. If it still fails, the screen's row
  shows a warning ("Not responding over DDC/CI") until a later write
  succeeds, and the failure is logged. _(My call.)_

**Plasma's per-screen controls.**

- Software brightness, HDR peak brightness, HDR normal brightness and HDR
  on/off are read from and written to Plasma's display settings (D-3.1), and
  take effect at once, as in System Settings.
- The HDR peak and normal brightness sliders use the same ranges and steps
  as Plasma's HDR Calibration tool. The builder takes them from its source
  and writes them into REQ-MON. _(My call.)_

### 2. Popup ([REQ-POP](../requirements/popup.md))

The look follows Plasma's own tray popups (Plasma Components and Kirigami
units), as in the [mockup](#popup-mockup).

**Toolbar.**

- Under the system tray's header (which Plasma draws), Kuantum's toolbar
  has the **Advanced** switch on the left. (Owner decision, 2026-12-09.)
  The header's own Configure button opens the Configure Kuantum window
  (area 4), so the toolbar has no Settings button. (Owner decision,
  2026-12-10.)
- The Advanced switch is off by default, and the popup remembers it.
  _(My call for remembering.)_

**Simple mode.**

- One slider, **All monitors**, with a brightness icon and the level shown
  as a number. (Owner decision, 2026-12-09.)
- It follows the difference mode (area 1,
  [REQ-MON-005](../requirements/monitors.md#req-mon-005-difference-mode)):
  with **Keep the gap** it shows the average level of all screens, and
  dragging moves every screen by the distance dragged, measured from the
  levels when the drag started and clamped to 0–100 per screen, so dragging to an end and back restores the
  balance. With **Match the dimmest** it shows the lowest level, and dragging
  sets every screen to the slider's level. (Owner decision for following the
  mode, 2026-12-09; the drag details are my call.)
- After a drag ends, the slider shows the real average or lowest level,
  which can differ from where it was released when screens hit 0 or 100.
  _(My call.)_

**Advanced mode.**

- One row per screen, in output name order: the screen name, a small tag
  saying what the main slider drives (**DDC/CI**, **Backlight** or
  **Software**), an **Expand** button, and the main slider with its level.
  (Owner decision for the rows and Expand, 2026-12-09; the tag is my call.)

**Expanded view.**

- Expand replaces the row's main slider with every control the screen has,
  in this order, and turns the button into **Collapse**:
  - **DDC/CI brightness** (DDC/CI screens), in levels;
  - **Backlight** (laptop panels) or **Software brightness** (other
    screens): on those screens the main slider, in levels; on a DDC/CI
    screen, Software brightness in percent (REQ-POP-004). While HDR is
    off and Plasma's DDC/CI switch is on for that screen, Plasma applies software brightness over DDC/CI; the
    slider then shows the note "Plasma applies this over DDC/CI".
    _(My call.)_
  - **HDR peak brightness** and **HDR normal brightness**, in nits, when
    HDR is on;
  - an **HDR** checkbox, when the screen supports HDR. Toggling it switches
    HDR at once, with no confirmation.
  (Owner decision for the controls, 2026-12-09; units, order and the
  checkbox behaviour are my call.)
- Several screens can be expanded at once, and the popup remembers which.
  _(My call.)_

**Everywhere in the popup.**

- Values sent while dragging go out as the slider moves (the service keeps
  only the latest, area 1).
- Changes made elsewhere (keys, scrolling, System Settings, another popup
  read) show in an open popup.
- Scrolling over a slider moves only that slider.
- **Tooltip** of the tray icon: "Kuantum" and one line per screen with its
  name and level ("Left: 30"). _(My call.)_
- **When the service can't be reached** (not running, crashed): the popup
  shows "Kuantum's service isn't running" instead of the sliders, and comes
  back by itself when the service does. **When the widget and the service
  report different interface versions (D-1.3):** the popup shows both versions and says to
  log out and back in, or reinstall. **When there are no screens:** "No
  screens found". _(My call.)_

#### Popup mockup

```
Simple mode                  Advanced mode               Left expanded
┌─────────────────────────┐  ┌─────────────────────────┐  ┌─────────────────────────┐
│ Kuantum          ⚙  📌  │  │ Kuantum          ⚙  📌  │  │ Kuantum          ⚙  📌  │  ← Plasma's tray header
├─────────────────────────┤  ├─────────────────────────┤  ├─────────────────────────┤
│ Advanced [ ○]           │  │ Advanced [● ]           │  │ Advanced [● ]           │  ← Kuantum's toolbar
│                         │  │ Left       DDC/CI    ⌄  │  │ Left                 ⌃  │
│ ☀ All monitors          │  │ ━━━━━○──────────── 30   │  │  DDC/CI brightness      │
│ ━━━━━━━━○────────── 45  │  │ Right      DDC/CI    ⌄  │  │  ━━━━━○─────────── 30   │
└─────────────────────────┘  │ ━━━━━━━━━━○─────── 60   │  │  Software brightness    │
                             └─────────────────────────┘  │  ━━━━━━━━━━━━━━━━○ 100  │
                                                          │  HDR peak brightness    │
                                                          │  ━━━━━━━━○──── 600 nits │
                                                          │  HDR normal brightness  │
                                                          │  ━━○────────── 203 nits │
                                                          │  [✓] HDR                │
                                                          │ Right      DDC/CI    ⌄  │
                                                          │ ━━━━━━━━━━○─────── 60   │
                                                          └─────────────────────────┘
```

### 3. Keys and scrolling ([REQ-IN](../requirements/input.md))

**Difference mode.** See
[REQ-MON-005](../requirements/monitors.md#req-mon-005-difference-mode): it
moved to area 1, because the All monitors slider (area 2) needs it before
the keys exist. The keys and scrolling below go through it.

**Brightness keys.** (Owner decision, 2026-12-09.)

- While **Brightness keys control Kuantum** is on (area 4), the service
  owns **Monitor Brightness Up/Down** (5 levels) and **Shift+Monitor
  Brightness Up/Down** (1 level), the same steps Plasma uses. _(My call for
  the steps.)_
- They work with the popup closed, on every screen, through the difference
  mode.
- Turning the setting on moves these four shortcuts from Plasma's power
  management (component `org_kde_powerdevil`) to Kuantum's own component,
  saving the keys Plasma had; turning it off gives Plasma back the keys it
  had before. The user can rebind Kuantum's actions in System Settings →
  Shortcuts like any other. _(My call.)_
- The setting is on by default, so the service takes the keys the first
  time it starts. The README says so. _(My call.)_
- The keyboard backlight keys are not touched.

**Scrolling on the tray icon.** (Owner decision, 2026-12-09.)

- One wheel notch moves every screen 5 levels (1 with Shift), through the
  difference mode; touchpad scrolling adds up to the same steps. _(My call
  for the steps.)_

**Brightness indicator.**

- Each key press and scroll step shows Plasma's brightness indicator
  (`org.kde.osdService`), with each screen's level on that screen.
  _(My call.)_ If the indicator call fails, nothing is shown and the
  failure is logged once.

### 4. Settings ([REQ-SET](../requirements/settings.md))

**The Configure Kuantum window.**

- The Configure button in the system tray's header opens Plasma's standard
  configuration window for the widget, with three pages: **Monitors**, **KDE
  Integration** and **About**. (Owner decision for the pages, 2026-12-09;
  using Plasma's window is my call.)
- Changes apply as soon as they are made; there is nothing to apply or
  cancel. Invalid input is rejected in place, and the field returns to the
  last valid value when it loses focus. _(My call.)_
- The service owns these settings and stores them (A-1); the widget only
  shows and changes them over D-Bus.

**Monitors page.** (Owner decisions, 2026-12-09, unless marked.)

```
Monitors
┌────────────────────────────────────────────────────────────────────────┐
│ Left                                                          [Rename] │
│   DP-2 · HKC S2741LM                                                   │
│   Connected through [ DDC/CI on i2c-8 (HKC S2741LM) ▾ ]  [Identify]    │
│   Minimum [ 10 ]   Maximum [ 80 ]                                      │
│                                                                        │
│ Right                                                         [Rename] │
│   DP-3 · HKC S2741LM                                                   │
│   Connected through [ DDC/CI on i2c-9 (HKC S2741LM) ▾ ]  [Identify]    │
│   Minimum [  0 ]   Maximum [100 ]                                      │
│                                                                        │
│ When monitors are at different levels:                                 │
│   (•) Keep the gap   ( ) Match the dimmest                             │
└────────────────────────────────────────────────────────────────────────┘
```

- One entry per connected screen, in output name order.
- **Rename** edits the screen name in place. The name is used everywhere
  in Kuantum's UI. An empty name brings back the default, model and output
  name (`HKC S2741LM (DP-2)`). _(My call for the default.)_
- **Connected through** shows the screen's DDC/CI display and lets the user
  pick another one, or **None (software brightness)**. Picking a display
  another screen has swaps the two. Kuantum guesses this pairing (area 1);
  this is how the user corrects it. _(My call: a choice per screen does what
  the agreed Swap button does and also works for three or more monitors.)_
  A laptop panel shows "Backlight" here, with no choice.
- **Identify** makes that screen blink: its main slider's target moves
  between the range's minimum and maximum twice over about 2 seconds, then
  goes back to where it was. It works the same on screens without DDC/CI.
  _(My call.)_
- **Minimum** and **Maximum**: whole numbers, 0 ≤ minimum < maximum ≤ 100.
- **Difference mode** (area 1, REQ-MON-005): the two choices, **Keep the
  gap** by default.
- A screen's settings (name, range, chosen pairing) are kept by output
  name, so they survive restarts. A monitor moved to another port starts
  with defaults. _(My call.)_

**KDE Integration page.** (Owner decisions, 2026-12-09, unless marked.)

- **Let Plasma control monitor brightness over DDC/CI**: on by default,
  and Kuantum leaves Plasma's DDC/CI switch alone. Turning it off turns
  Plasma's DDC/CI switch off for every DDC/CI screen; turning it on turns
  them back on. The switch shows Plasma's actual state and follows changes
  made in System Settings; when screens differ, it shows on if any screen
  allows it. Kuantum never changes Plasma's switch by itself. _(My call for
  "global", following and the mixed state.)_ A note under it says that
  Plasma ignores its switch in HDR.
- **Brightness keys control Kuantum**: on by default (area 3).

**About page.**

- Plasma's own About page for the widget, from its metadata: name,
  version, description, licence (MIT), author and website. _(My call.)_

### 5. Packages ([REQ-PKG](../requirements/packages.md))

- One RPM, `kuantum`, built by Copr from each release tag for every Fedora
  release Copr currently supports, on x86_64 and aarch64. (Owner decision
  for Copr, 2026-12-09.)
- It installs:
  - the service binary (`/usr/bin/kuantum`);
  - its D-Bus activation file, so the first call from the widget starts it
    (D-1.2);
  - the widget, system-wide, under `/usr/share/plasma/plasmoids/`;
  - a hidden `.desktop` file for the App ID, the icons, the AppStream
    metainfo, the licence and the README.
- It depends on libddcutil, on the package that installs ddcutil's udev rule
  (which gives the logged-in user access to monitor I²C buses), and on the
  Plasma version and QML modules the widget uses. The builder records the
  minimum Plasma version. _(My call.)_
- The widget's metadata asks to be shown in the system tray by default,
  and Plasma shows it there at the next login with no step from the user
  (technical checks § 3).
- Rust dependencies are vendored into the source tarball, because Copr builds
  without network access.
- The **README** covers: installing from Copr; bringing the tray icon
  back if removed (System Tray settings → Entries); hiding Plasma's own
  Brightness and Color widget; that Kuantum takes the brightness keys and
  how to give them back; that laptops are untested; checking monitor
  permissions; **turning off "Brightness keys control Kuantum" before
  uninstalling** (otherwise the keys stay with a removed component, see
  Risks); where the log is (`journalctl --user -t kuantum`). _(My call.)_

### 6. CI and releases ([REQ-REL](../requirements/releases.md))

The same model as Kinoteka's. _(My call.)_

- **PR checks** on every pull request and push to `master`, on a Fedora
  runner (container): formatting, Clippy with warnings as errors, the tests,
  `qmllint` on the widget, building the source RPM, and the version check,
  after a title check that fails a pull request titled in the _Conventional
  Commits_ style.
- **Version.** One version, in `Cargo.toml`; the widget's metadata and the
  RPM spec carry copies, and the version check fails when they disagree.
  The widget and the service report it to each other (D-1.3).
- **Release tool** (`cargo xtask release <major|minor|patch>`): bumps the
  version everywhere and opens the release pull request from
  `release/vX.Y.Z`; it never pushes to `master`.
- **Merging the release pull request** tags `vX.Y.Z`. The tag starts the
  release build: a GitHub release with the source tarball (dependencies
  vendored) and a Copr build of the tag. The builder chooses between
  Copr's webhook and `copr-cli` with a token kept in GitHub's secrets.

## Out of scope (deferred)

- The AppImage (the service in the AppImage installs the widget and its
  D-Bus file into the user's home folder at first run, D-4.2) and the AUR
  package. Next after the MVP. (Owner decision, 2026-12-09.)
- A KDE Store listing for the widget.
- openSUSE and other distributions.
- Translations.
- Testing on laptops and on AMD and Intel GPUs.

## Order of work

The builder works on the owner's machine (the target user's setup above),
so step 0, the timing targets in NF-1 and every owner check run on the real
monitors. Kinoteka's repository (`../kinoteka`) is the model for the PR
checks, the release tool and the release build. The owner creates the
GitHub repository and the Copr project and adds the Copr token or webhook
when step 1 and step 6 need them. _(My call.)_

Each step after step 0 starts by writing its area's requirement file; the
owner reviews it before that area is built. _(My call.)_

0. **Technical checks** (throwaway, results in
   `docs/prototype/technical-checks.md`). From a small Rust program:
   read and write software brightness, HDR normal brightness, HDR peak
   brightness, HDR on/off and Plasma's DDC/CI switch through Plasma's output
   protocol; open both monitors through libddcutil and time parallel writes;
   move the brightness-key shortcuts between Plasma and a test component and
   back; show the brightness indicator. Also: whether Plasma shows a
   third-party tray widget by default, and, from Plasma's source, how
   Plasma 6.8 drives a laptop backlight (D-3.5). Delivers: every risky
   interface tried before the design depends on it.
1. **PR checks** (first part of area 6). Delivers: every later step is
   checked.
2. **Service core** (area 1) with its D-Bus interface and settings store.
   Delivers: screens, pairing and brightness, driven from the command line
   or `busctl`.
3. **Popup** (area 2). Delivers: the widget, installed by hand, in daily
   use.
4. **Keys and scrolling** (area 3).
5. **Settings** (area 4).
6. **Package and release** (area 5, rest of area 6). Delivers: the Copr
   package from a test tag.
7. **Exit check.** A real release with the tool, and the owner's check of
   the exit criteria on the installed package.

## Implementation status

| Area                        | Status      | Notes |
| --------------------------- | ----------- | ----- |
| 0. Technical checks         | Done        | Plasma output, libddcutil and Plasma's desktop services checked; the owner reads the three reports before step 1 |
| 1. Screens and DDC/CI       | Done        | Requirements written; service skeleton; levels; settings store; Plasma screens; Plasma requests; DDC/CI displays; DDC/CI workers; pairing; engine; detection and hotplug; software and HDR requests. Owner checked the service |
| 2. Popup                    | In progress | Requirements written; widget skeleton; simple mode; Advanced mode; expanded view; tooltip and refresh on open. Owner check pending |
| 3. Keys and scrolling       | Not started |       |
| 4. Settings                 | Not started |       |
| 5. Packages                 | Not started |       |
| 6. CI and releases          | In progress | Requirements written; PR checks built |

### Keeping it up to date

Update this section in the same change that implements any part of the MVP.

## Risks

- **Pairing on identical monitors.** The NVIDIA driver doesn't link I²C
  buses to connectors, and identical monitors share an EDID, so the guess
  can be wrong after a bus number changes. _Handling:_ the user's choice
  is kept while the bus and EDID still match; Identify makes a wrong
  pairing obvious.
- **Plasma's output protocol is KDE's own and changes between Plasma
  releases.** _Handling:_ the service binds the protocol versions it knows
  and hides controls Plasma doesn't offer (NF-5.2); step 0 tries every
  request first; Copr rebuilds for each Fedora release.
- **Plasma may later restrict the output protocol to listed programs.**
  _Handling:_ the `.desktop` file names the Wayland interfaces the service
  uses (`X-KDE-Wayland-Interfaces`), as Plasma's own restricted clients do.
- **Plasma and Kuantum both driving DDC/CI in SDR.** While Plasma's DDC/CI
  switch is on (the default) and HDR is off, Plasma changes the hardware
  brightness when its own brightness changes, which includes Kuantum's
  Software brightness slider and idle dimming, and when HDR is turned off
  (technical checks § 1). _Handling:_ the KDE Integration switch; the
  README explains when to turn it off; after turning HDR off Kuantum
  re-sends its own DDC/CI level (plan 21).
- **Brightness keys after uninstalling or when the service is down.** The
  keys stay with Kuantum's component; with the service gone they do
  nothing. _Handling:_ the README's uninstall step; D-Bus activation
  restarts a crashed service on the widget's next call, and the widget
  calls the service again when it notices it has gone (D-1.2).
- **Laptops untested.** The backlight path is checked only from Plasma's
  source (step 0) and with fake screens in tests. _Handling:_ the README
  says so; bug reports from laptop users are expected.
- **Slow or sleeping monitors.** Some monitors answer DDC/CI slowly or not
  at all in standby. _Handling:_ one worker per display, latest value wins,
  one retry, and a warning in the popup instead of a stuck UI.

## Open questions

None at the moment.
