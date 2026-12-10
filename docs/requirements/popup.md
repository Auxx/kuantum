# Popup

> Status: **Draft**

This file covers what the widget shows and sends: the popup's toolbar,
Simple mode, Advanced mode, the expanded view, how sliders follow the
service while the popup is open, the tray icon's tooltip, and what the popup
shows when it can't show sliders. It is MVP area 2,
[Popup](../product/mvp.md#2-popup-req-pop). What the service does with each
request, and every field of the state document the widget reads, are
[REQ-MON](monitors.md)'s (REQ-MON-005, REQ-MON-008); scrolling on the tray
icon is REQ-IN's; the Configure Kuantum window is REQ-SET's. Points marked
_(My call.)_ come from the MVP with that mark, or were decided while writing
this file.

The widget holds no brightness logic: it shows the state document and sends
requests (D-1.4). Every UI text is written once, here, in bold, exactly as
the widget shows it, and goes through Plasma's `i18n()`. `<name>` stands for
a screen name, `<level>` for a number. The look follows Plasma's own tray
popups: Plasma Components and Kirigami units, Breeze icons by name.

Numbers next to sliders: a level is shown as a bare number (`30`), a
percent with a percent sign (`100%`), nits with the unit (`600 nits`).
_(My call.)_

## Mockup

```
Simple mode                  Advanced mode               Left expanded
┌─────────────────────────┐  ┌─────────────────────────┐  ┌─────────────────────────┐
│ Kuantum          ⚙  📌  │  │ Kuantum          ⚙  📌  │  │ Kuantum          ⚙  📌  │  ← Plasma's tray header
├─────────────────────────┤  ├─────────────────────────┤  ├─────────────────────────┤
│ Advanced [ ○]           │  │ Advanced [● ]           │  │ Advanced [● ]           │  ← Kuantum's toolbar
│                         │  │ Left       DDC/CI    ⌄  │  │ Left       DDC/CI    ⌃  │
│ ☀ All monitors          │  │ ━━━━━○──────────── 30   │  │  DDC/CI brightness      │
│ ━━━━━━━━○────────── 45  │  │ Right      DDC/CI    ⌄  │  │  ━━━━━○─────────── 30   │
└─────────────────────────┘  │ ━━━━━━━━━━○─────── 60   │  │  Software brightness    │
                             └─────────────────────────┘  │  ━━━━━━━━━━━━━━━○ 100%  │
                                                          │  HDR peak brightness    │
                                                          │  ━━━━━━━━○──── 600 nits │
                                                          │  HDR normal brightness  │
                                                          │  ━━○────────── 203 nits │
                                                          │  [✓] HDR                │
                                                          │ Right      DDC/CI    ⌄  │
                                                          │ ━━━━━━━━━━○─────── 60   │
                                                          └─────────────────────────┘
```

Plasma draws the header (the widget's name, the Configure button and the
pin) for every tray widget; everything under it is Kuantum's.

## REQ-POP-001: Toolbar

Under the system tray's header, Kuantum's toolbar holds the Advanced switch.
(Owner decision, 2026-12-09; remembering the switch is _(My call.)_ The
Settings button was dropped by owner decision, 2026-12-10: the header's
Configure button already opens the same window.)

**Acceptance criteria**

- **AC-POP-001.1** The toolbar is one row with a switch labelled
  **Advanced** on the left. It is hidden while the popup shows a message
  about the service instead of the sliders (AC-POP-007.1, .2, .6), and
  shown otherwise, **No screens found** included.
- **AC-POP-001.2** The toolbar has no Settings button: the Configure button
  Plasma draws in the system tray's header opens the Configure Kuantum
  window (REQ-SET).
- **AC-POP-001.3** The Advanced switch is off the first time the widget is
  added. Its position is saved in the widget's configuration
  (`advanced`), so the popup opens in the same mode after closing it,
  restarting Plasma or logging in again. Switching it changes the popup at
  once.

## REQ-POP-002: Simple mode

With the Advanced switch off, the popup has one slider for every screen.
What it shows and what a drag does follow the difference mode, worked out by
the service (REQ-MON-005). (Owner decision, 2026-12-09; the drag details
are _(My call.)_)

**Acceptance criteria**

- **AC-POP-002.1** Simple mode shows the `brightness-high` icon and the label
  **All monitors** above one slider from 0 to 100 in steps of 1, with its
  level as a number at the slider's end. The slider's accessible name is
  **All monitors**.
- **AC-POP-002.2** The slider shows the state document's `allLevel`. While
  `allLevel` is `null`, the slider is disabled and shows no number.
- **AC-POP-002.3** Pressing the slider sends `BeginAllDrag`; each change of
  its level while it is held sends `SetAllLevel(level)`. A change by
  keyboard or by the mouse wheel counts as a drag too: the first such change
  after the slider gets keyboard focus, or after the pointer enters it, sends
  `BeginAllDrag` before its `SetAllLevel`. Pressing without moving changes
  no level.
- **AC-POP-002.4** After release, the slider shows the `allLevel` the service
  reports, which can differ from where it was released when screens stopped
  at 0 or 100: in Keep the gap, from Left 30 and Right 60, dragging to 100
  and releasing gives 85 and 100, and the slider shows 93.

## REQ-POP-003: Advanced mode

With the Advanced switch on, the popup has one row per screen. (Owner
decision for the rows and Expand, 2026-12-09; the tag is _(My call.)_)

**Acceptance criteria**

- **AC-POP-003.1** Advanced mode shows one row per entry of the state
  document's `screens`, in the document's order (by output name).
- **AC-POP-003.2** A row shows, on its first line, the screen name, its tag
  and an icon-only Expand button (icon `arrow-down`, tooltip **Expand**,
  accessible name **Expand `<name>`**), and under it the screen's main slider from 0 to 100 in
  steps of 1 with its level as a number. The slider shows `level`, is
  disabled with no number while `level` is `null`, sends
  `SetLevel(output, level)` on each change, and has the accessible name
  **`<name>`, brightness**.
- **AC-POP-003.3** The tag says what the main slider drives, from `kind`:
  **DDC/CI** for `ddcci`, **Backlight** for `backlight`, **Software** for
  `software`. A screen that is `detecting` has no tag, since its kind isn't
  known yet. _(My call.)_

## REQ-POP-004: Expanded view

Expand replaces a row's main slider with every control the screen has. On a
DDC/CI screen that is DDC/CI brightness and software brightness, two
different settings. On a laptop panel or another screen, the main slider
already drives the backlight or software brightness, so it is that
control's only slider. (Owner decision for the controls, 2026-12-09; units,
order and the checkbox behaviour are _(My call.)_)

**Acceptance criteria**

- **AC-POP-004.1** Expanding turns the button into Collapse (icon `arrow-up`,
  tooltip **Collapse**, accessible name **Collapse `<name>`**) and shows, in this order, each
  control the screen has, each with its label above its slider:
  - `ddcci`: **DDC/CI brightness** (the main slider), then **Software
    brightness** (`software.percent`, sent with
    `SetSoftwareBrightness`), when `software` isn't `null`;
  - `backlight`: **Backlight** (the main slider);
  - `software`: **Software brightness** (the main slider);
  - then, while `hdr.on` is true, **HDR peak brightness** (`hdr.peak`, sent
    with `SetHdrPeak`) and **HDR normal brightness** (`hdr.normal`, sent with
    `SetHdrNormal`);
  - then, when `hdr.supported` is true, the **HDR** checkbox, with the
    accessible name **`<name>`, HDR**.

  Each slider's accessible name is **`<name>`, `<label>`** ("Left, DDC/CI
  brightness").
- **AC-POP-004.2** The main slider is in levels (0–100, step 1). **Software
  brightness** on a `ddcci` screen is in percent (0–100, step 1, no range
  applied). The HDR sliders are in nits, from the document's
  `hdr.peakRange` and `hdr.normalRange`; a value off the step (Plasma's
  203) is shown as it is. A drag snaps to `hdr.step`; a wheel notch or
  arrow key moves 1 nit, so 203 can be set again (owner decision,
  2026-12-10).
- **AC-POP-004.3** The HDR sliders appear when `hdr.on` turns true and
  disappear when it turns false, whichever way HDR was switched, without
  collapsing the screen. On a screen without HDR they never appear.
- **AC-POP-004.4** The **HDR** checkbox shows `hdr.on`. Toggling it sends
  `SetHdr(output, on)` at once, with no confirmation. It shows what the
  service then reports: if Plasma refuses, it goes back.
- **AC-POP-004.5** Several screens can be expanded at once. The expanded
  screens are saved in the widget's configuration (`expanded`) by output
  name, so they stay expanded after closing the popup, switching Advanced off
  and on, renaming the screen, restarting Plasma or logging in again, and a
  screen that is unplugged and plugged back in comes back expanded.
- **AC-POP-004.6** While `software.viaDdcCi` is true, the **Software
  brightness** slider has the note **Plasma applies this over DDC/CI**
  under it; otherwise there is no note.

## REQ-POP-005: Live values

The popup follows the service while it is open, and never fights the user's
hand. _(My call.)_

**Acceptance criteria**

- **AC-POP-005.1** Each change of a slider's value sends its request at
  once, while the slider is still moving; the widget doesn't wait, throttle
  or batch (the service keeps only the latest value, AC-MON-006.2). The
  exception is **HDR peak brightness** and **HDR normal brightness**, which
  go to Plasma uncoalesced: a drag of either sends once, on release; a wheel
  notch or key press sends at once. _(My call.)_
- **AC-POP-005.2** Every `StateChanged` updates the open popup: a change
  made with the keys, scrolling on the tray icon, System Settings, the HDR
  Calibration tool or a read after `Refresh` shows without reopening the
  popup. Rows appear and disappear as screens are added and removed.
- **AC-POP-005.3** While a slider is held, it ignores what the service
  reports for it, so it doesn't jump under the pointer; on release it shows
  what the service reports again. Other sliders keep updating.
- **AC-POP-005.4** One wheel notch over a slider moves that slider by one of
  its steps (1 level, 1 percent, or 1 nit) and sends its request
  (for All monitors, as in AC-POP-002.3), and the popup doesn't scroll. Over the popup outside a slider, the wheel scrolls
  the list of screens, if it scrolls.
- **AC-POP-005.5** The popup grows with its content up to
  `Kirigami.Units.gridUnit * 24` high; beyond that the list of screens
  scrolls and the toolbar stays in place. Four collapsed screens, or two
  expanded ones, fit or scroll; none is cut off. _(My call.)_
- **AC-POP-005.6** A request the service refuses (AC-MON-008.5) is logged
  by the widget with its error message, the service's message shows under
  the control for 5 seconds, and the control shows what the document says
  again. _(My call.)_
- **AC-POP-005.7** Each time the popup opens, the widget sends `Refresh`
  once (not while a message from REQ-POP-007 shows). The popup shows the
  levels it already has at once (NF-1.1) and updates when the read finds a
  change (AC-POP-005.2).

## REQ-POP-006: Tooltip

The tray icon's tooltip says how bright each screen is without opening the
popup. _(My call.)_

**Acceptance criteria**

- **AC-POP-006.1** The tooltip's title is **Kuantum**. Under it is one line
  per screen, in the document's order: **`<name>`: `<level>`** ("Left: 30"),
  with **—** for a level that is `null`.
- **AC-POP-006.2** While the popup would show a message instead of sliders
  (REQ-POP-007), the tooltip shows that message's first line under the
  title, not levels the widget had before. Until the first answer from the
  service (AC-POP-007.6), it shows the title only.

## REQ-POP-007: Service states

When the popup can't show sliders, it says why, in place of the toolbar and
the sliders, and comes back without the user doing anything when the reason
goes away. (D-1.2, D-1.3; texts _(My call.)_)

**Acceptance criteria**

- **AC-POP-007.1** When the widget loads (with the panel, at login), it
  calls `GetState`, which D-Bus activation answers by starting the service
  (D-1.2), so the service runs before the popup is ever opened. When the
  service's bus name disappears (a crash, `pkill kuantum`), the widget calls
  `GetState` again the same way, at most 3 times a minute. Only when such a
  call fails, or the limit is reached, the popup shows **Kuantum's service
  isn't running** and, under it, **Its log may say why: `journalctl --user
  -t kuantum`**. From then on the widget calls again whenever the bus name
  appears and each time the popup opens, and shows the sliders as soon as a
  call succeeds, without the popup being reopened. While such a call is
  pending, the popup shows the busy indicator of AC-POP-007.6.
- **AC-POP-007.2** The widget expects `InterfaceVersion` 1. When the service
  reports another one, or none, the popup shows **Kuantum's widget and
  service don't match** and, under it, **Widget `<widget version>`, service
  `<service version>`. Log out and back in, or reinstall Kuantum.**, with the
  widget's version from its metadata and the service's `Version` (**unknown**
  when it reports none). The widget sends no requests in this state.
- **AC-POP-007.3** When the service reports no screens, the popup shows
  **No screens found** instead of the sliders; the toolbar stays.
- **AC-POP-007.4** While a screen is `detecting`, its row shows **Looking for
  DDC/CI…** under the name and its slider is disabled. In Simple mode, while
  any screen is detecting, the note shows under the All monitors slider,
  which still moves the screens whose level is known. An expanded screen
  that is detecting shows only the note and its disabled main slider, with
  no label and no other control, since the service refuses requests for it
  (AC-MON-008.5).
- **AC-POP-007.5** A screen whose `warning` isn't `null` shows the
  `dialog-warning` icon and the widget's own text **Not responding over
  DDC/CI** (not the service's string, which bypasses `i18n()`) on its own
  line under its name in Advanced mode, so the name isn't cut short. In Simple mode the same icon and **`<name>`: Not
  responding over DDC/CI** show under the All monitors slider, one line per
  such screen. The warning goes when the service clears it.
- **AC-POP-007.6** Until the first answer from the service arrives, the
  popup shows a busy indicator and no text.

## Open questions

None at the moment.
