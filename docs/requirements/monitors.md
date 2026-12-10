# Screens and DDC/CI

> Status: **Draft**

This file covers what the service knows about screens and how it changes
their brightness: the screens Plasma reports, DDC/CI detection, pairing
DDC/CI displays with screens, the main slider and its levels, the difference
mode, speed and failures, Plasma's per-screen controls, and the D-Bus
interface the widget uses. It is MVP area 1,
[Screens and DDC/CI](../product/mvp.md#1-screens-and-ddcci-req-mon), plus
two points every later area builds on: the **difference mode**, listed in
the MVP under area 3, is here because the All monitors slider (area 2) needs
it before the keys exist; and the **service interface**, sketched in the
[architecture overview](../architecture/overview.md#a-1-interfaces), is
fixed here (REQ-MON-008) so the later areas cite exact names. What the popup
shows is REQ-POP's; what the keys and scrolling send is REQ-IN's; the
settings each request changes are REQ-SET's. Points marked _(My call.)_ come
from the MVP or the architecture with that mark, or were decided while
writing this file.

Units throughout: a **level** is a whole number from 0 to 100; software
brightness is a whole percent from 0 to 100; HDR peak and normal brightness
are whole nits.

## REQ-MON-001: Screens

The service learns the screens from Plasma's output protocol (D-3.1) and
follows Plasma's changes as Plasma reports them, without polling (NF-1.5). A
screen is an output Plasma reports as enabled. Its settings are keyed by its
output name. A screen is a laptop panel when its output name starts with
`eDP`, `LVDS` or `DSI` (Plasma's protocol doesn't say; technical checks
§ 1). _(My call.)_

**Acceptance criteria**

- **AC-MON-001.1** For each enabled output Plasma reports, the service has a
  screen with its output name, make and model, EDID, whether it is a laptop
  panel, whether it supports HDR and whether HDR is on, its software
  brightness, HDR peak and normal brightness, and the state of Plasma's
  DDC/CI switch. An output Plasma reports as disabled is not a screen. Two
  screens with identical EDIDs are two screens.
- **AC-MON-001.2** When Plasma reports a screen added or removed, HDR
  switched, or any value in AC-MON-001.1 changed (in System Settings, say),
  the state document (AC-MON-008.3) shows the change within a second,
  without the widget asking. _(My call for the second.)_
- **AC-MON-001.3** A laptop panel is never a DDC/CI screen: its main slider
  drives the backlight, even when a DDC/CI display reports the panel's
  connector, and pairing leaves it out (AC-MON-003.6).

## REQ-MON-002: DDC/CI detection

The service uses **libddcutil** in its own process, not the `ddcutil`
command (D-2.1, D-2.2). Detection finds the DDC/CI displays, opens each one
and reads its brightness (VCP feature `0x10`), then pairs them with screens
(REQ-MON-003). It runs in the background, so the service answers D-Bus
before it ends (NF-1.4).

**Acceptance criteria**

- **AC-MON-002.1** The service talks DDC/CI through libddcutil loaded in its
  own process, and never runs the `ddcutil` command.
- **AC-MON-002.2** Detection runs when the service starts and again each
  time Plasma reports a screen added or removed; a change of a screen's
  values (brightness, HDR) starts no detection.
- **AC-MON-002.3** A display that answers a read of `0x10` is usable, and
  its current and maximum brightness are kept. A display that doesn't is
  logged with the reason and is not usable; it still takes part in pairing
  (AC-MON-003.1 to AC-MON-003.6, AC-MON-003.8).
- **AC-MON-002.4** Until detection ends, every screen that isn't a laptop
  panel is marked `detecting` in the state document with its level `null`,
  and a level request for it is refused ("Still looking for DDC/CI on
  <output>"), so the service never sends software brightness to a monitor
  that turns out to be DDC/CI. _(My call.)_
- **AC-MON-002.5** A display the service can't open for lack of permission,
  and every display when libddcutil can't start, is logged with a pointer
  to the README's permission section (NF-4.3); the screens concerned are
  `software` screens, and the service keeps running. _(My call.)_

## REQ-MON-003: Pairing

Pairing decides which DDC/CI display belongs to which screen. Each display
is paired with at most one screen and each screen with at most one display.
The rules run in order, each on the screens and displays the earlier rules
left. (Rules 3–5 are D-2.4's; the order of rules 1 and 2, the connector
rule's details and the memory are _(My call.)_; the order rule is an owner
decision, 2026-12-09.) A pairing is remembered as the display's I²C bus
number and a hash of its EDID, with whether the user chose it. EDIDs are
compared and remembered by their first 128 bytes (the base block), because
libddcutil gives only those while Plasma gives the whole EDID (256 bytes on
the owner's monitors, technical checks § 1 and § 2). _(My call.)_

**Acceptance criteria**

- **AC-MON-003.1** **User's choice.** A pairing the user chose in Settings →
  Monitors (REQ-SET) is used first: the screen gets the remembered display
  if a display with that I²C bus and EDID is found, and no display if the
  user chose **None (software brightness)**. It wins over any remembered
  automatic pairing for the same screen or display.
- **AC-MON-003.2** **Remembered.** Next, an automatic pairing remembered
  from an earlier detection is reused when its display (by I²C bus and
  EDID) is found.
- **AC-MON-003.3** **Connector.** Next, a display is paired with a screen
  when libddcutil found the display's connector by its I²C bus (not by
  EDID), that connector is the screen's output name, and no other display
  found (usable or not, paired or not) reports the same connector by its
  I²C bus. A connector libddcutil found by EDID is ignored. So with a
  usable display reporting `DP-2` by bus and a display that doesn't answer
  DDC/CI reporting `DP-2` by bus too, neither is paired by this rule.
- **AC-MON-003.4** **EDID.** Next, a display is paired with a screen when
  their EDIDs (non-empty, first 128 bytes) are equal and no other remaining
  screen or display has the same one.
- **AC-MON-003.5** **Order.** Last, the remaining screens sorted by output
  name are paired one to one with the remaining displays sorted by I²C bus
  number. On the owner's machine (libddcutil reports connector `DP-2`, found
  by EDID, for both `/dev/i2c-8` and `/dev/i2c-9`, and the two EDIDs are
  identical) this pairs `DP-2` with `/dev/i2c-8` and `DP-3` with
  `/dev/i2c-9`.
- **AC-MON-003.6** A laptop panel takes no part in pairing. A screen left
  without a usable display after the rules is a `software` screen. A rule
  that lands on a display that isn't usable leaves the screen `software` and
  gives that display to no other screen. _(My call.)_
- **AC-MON-003.7** Each detection logs every pairing with the rule that made
  it (`pairing DP-2 ↔ i2c-8 (order)`), and each screen left without a
  display (NF-2.3).
- **AC-MON-003.8** Every pairing, chosen or made by the rules, is remembered
  in the settings, keyed by the screen's output name, until a later pairing
  for that screen replaces it; a pairing the user chose is replaced only by
  another choice of the user's, not by the rules (owner decision,
  2026-12-09). It is used whenever both the screen and the
  display (by I²C bus and EDID) are found, whether the display answers
  DDC/CI or not; while either is missing (a monitor in standby, which
  disconnects it) it is kept but not used. So a pairing that was right, or
  that the user corrected, stays right when a monitor is turned off and on,
  stops answering, or another display's bus number moves.

## REQ-MON-004: Main slider and levels

Each screen has one main slider, from level 0 to 100. The screen's range
(REQ-SET) turns a level into what is sent. (Owner decision for what the
main slider drives, 2026-12-09; the range rules are _(My call.)_)

**Acceptance criteria**

- **AC-MON-004.1** A screen's kind is `ddcci` when it is paired with a
  usable display, `backlight` when it is a laptop panel, and `software`
  otherwise. Its main slider drives DDC/CI brightness, the backlight
  (Plasma's brightness for the panel, D-3.5) or software brightness,
  respectively.
- **AC-MON-004.2** Level 0 sends the range's minimum, level 100 its
  maximum, and level _L_ sends `minimum + L × (maximum − minimum) / 100`
  percent of what the screen accepts, rounded to the nearest whole value
  (halves away from zero). Each screen uses its own range.
- **AC-MON-004.3** A range's minimum and maximum are whole percentages of
  the most the screen accepts: the maximum the monitor reports for `0x10`
  on a `ddcci` screen, 100 percent of Plasma's brightness on the others. The
  default range is 0–100. With range 0–100 and a monitor maximum of 200,
  level 50 sends 100.
- **AC-MON-004.4** The service keeps the level it last set for each screen,
  and steps and drags start from that level. Because neighbouring levels can
  send the same brightness (range 10–80: levels 1 and 2 both send 11), it
  works a level out back from brightness only when the brightness differs
  from what it last sent: at detection, on a read after `Refresh`, or when
  Plasma reports a brightness Kuantum didn't send. That level is worked out
  through the range, rounded the same way; brightness below the range's
  minimum is level 0, above its maximum level 100, and nothing is sent to
  the screen until a request changes its level. So repeated steps of 1
  always move the level. _(My call.)_
- **AC-MON-004.5** With a range minimum of 0 (the default), a laptop
  panel's level 0 sends Plasma's brightness 0, the lowest Plasma's own
  widget allows; KWin keeps the panel lit at it
  (technical checks § 3). There is no other floor.

## REQ-MON-005: Difference mode

The difference mode decides how the All monitors slider, the brightness keys
and scrolling on the tray icon treat screens at different levels: **Keep the
gap** (the default) or **Match the dimmest**. The setting itself is
REQ-SET's; the keys and scrolling are REQ-IN's. A **step** is a change of
_n_ levels from a key press or a scroll (REQ-IN). Levels are compared, not
what is sent, so screens with different ranges match by slider position.
Screens whose level isn't known (`detecting`, or no brightness Plasma
offers) take no part; with none whose level is known, steps and the All
monitors slider change nothing. (Owner decision, 2026-12-09, unless
marked.)

**Acceptance criteria**

- **AC-MON-005.1** In Keep the gap, a step of _n_ adds _n_ to every
  screen's level: Left 30 and Right 60 become 35 and 65 with +5.
- **AC-MON-005.2** In Keep the gap, a screen that would pass 0 or 100 stops
  there while the others move the whole step (Left 98 and Right 60 become
  100 and 65 with +5), and the gap it lost is not remembered (100 and 65
  then become 95 and 60 with −5). _(My call for not remembering.)_
- **AC-MON-005.3** In Match the dimmest, a step of _n_ sets every screen to
  the lowest level among them plus _n_, from 0 to 100: Left 30 and Right 60
  become 35 and 35 with +5, and 25 and 25 with −5.
- **AC-MON-005.4** Levels are compared, not what is sent: two screens at
  level 30 with ranges 0–100 and 20–60 match, though they send 30 and 32.
  _(My call.)_
- **AC-MON-005.5** The **All monitors level** is the average of the
  screens' levels, rounded to the nearest whole level (halves away from
  zero), in Keep the gap (30 and 61 → 46), and the lowest level in Match
  the dimmest (→ 30). With no screen whose level is known it is `null`. The
  service works it out and puts it in the state document (`allLevel`), so
  the widget holds no logic.
- **AC-MON-005.6** In Keep the gap, a drag of the All monitors slider moves
  every screen by the distance from where the drag started, measured from
  the levels at its start and stopped at 0 and 100 per screen: from Left 30
  and Right 60 (All monitors 45), dragging to 55 gives 40 and 70, to 100
  gives 85 and 100, and back to 45 gives 30 and 60 again. _(My call for
  the drag details.)_
- **AC-MON-005.7** In Match the dimmest, a drag of the All monitors slider
  to level _L_ sets every screen to _L_.

## REQ-MON-006: Speed and failures

DDC/CI is slow (about 70 ms a write, 40 ms a read, technical checks § 2),
so the service never waits for one monitor before another and never sends a
value the user has already moved past (vision goal 4; NF-1).

**Acceptance criteria**

- **AC-MON-006.1** Each usable display has its own worker, which keeps the
  display open from detection until the display is gone or the next
  detection; writes to different displays run at the same time, so a change
  of two monitors takes about the time of one (NF-1.3).
- **AC-MON-006.2** A new value for a display replaces any value still
  waiting for it: while a slider is dragged, each display has at most one
  write in flight and the last value the user chose is the last one
  written. (Owner request, 2026-12-09.)
- **AC-MON-006.3** Writes are not verified by reading back (libddcutil's
  verification is off). Brightness is read at detection and again, in the
  background, on each `Refresh` request; a read that finds another value
  (set with the monitor's own buttons, say) updates the state document.
  The service doesn't read at any other time. _(My call.)_
- **AC-MON-006.4** A write that fails is retried once. If the retry fails
  too, the failure is logged with the screen and the error (NF-2.4), and
  the screen's `warning` is "Not responding over DDC/CI" until a later
  write or read of that display succeeds. _(My call.)_
- **AC-MON-006.5** A display that doesn't answer, answers slowly or is
  disconnected delays only its own worker: other screens' changes and the
  service's D-Bus answers go on as usual (NF-3.2).

## REQ-MON-007: Plasma's per-screen controls

Software brightness, HDR peak brightness, HDR normal brightness and HDR
on/off are read from and written to Plasma's display settings (D-3.1), and
take effect at once, as in System Settings. Plasma saves each change, as if
made in System Settings (technical checks § 1). KWin doesn't check the
values it gets, so the service does. The HDR ranges are the HDR Calibration
tool's (technical checks § 3). _(My call.)_

**Acceptance criteria**

- **AC-MON-007.1** The service reads software brightness (whole percent
  0–100), HDR peak brightness (Plasma's peak override, or the peak the
  screen reports when there is none), HDR normal brightness and HDR on/off
  from Plasma, and changes each through Plasma's output management; a change
  shows on the screen and in the state document once Plasma has applied it.
  Software brightness outside 0–100 is never sent.
- **AC-MON-007.2** HDR peak brightness is accepted from 100 to 2000 nits,
  and HDR normal brightness from 50 nits up to the screen's HDR peak
  brightness (never above 2000); any whole number of nits in range is
  accepted. The step of 10 nits is what a drag of the sliders snaps to; a
  wheel notch or arrow key moves 1 nit, so Plasma's own values, such as
  203, can be set again (owner decision, 2026-12-10). A value outside its range is refused without
  reaching Plasma. The state document gives both ranges and the step.
- **AC-MON-007.4** Setting HDR peak brightness below the current HDR normal
  brightness also lowers HDR normal brightness to the new peak, in the
  same change, as the HDR Calibration tool does (technical checks § 3).
  _(My call.)_
- **AC-MON-007.3** A control the bound protocol version or the screen
  doesn't offer (no brightness capability, no HDR) is shown as missing in
  the state document (`software` is `null`; `hdr.supported` is false and
  the other `hdr` fields are `null`), and a request for it is refused; a
  `software` screen without brightness has level `null` and refuses
  `SetLevel`. The service doesn't fail (NF-5.2).

## REQ-MON-008: Service interface

The service serves the widget on the session bus (D-1.1, D-1.4). The whole
state goes out as one JSON document, read with `GetState` and sent again
with `StateChanged` whenever it changes; requests are method calls with
basic types (D-1.4). This requirement fixes every name; the behaviour of a
request belongs to the requirement it cites.

**Acceptance criteria**

- **AC-MON-008.1** The service owns the bus name `org.hexmode.Kuantum` on
  the session bus and serves the interface `org.hexmode.Kuantum1` at the
  object path `/org/hexmode/Kuantum`.
- **AC-MON-008.2** The interface has the read-only properties `Version`
  (`s`, the version in `Cargo.toml`, REQ-REL-002) and `InterfaceVersion`
  (`u`, 1 for the interface below; raised when a method, signal or document
  field is removed or changes meaning).
- **AC-MON-008.3** `GetState() → s` returns the state document, and the
  signal `StateChanged(s)` carries the new document each time anything in
  it changes. The document has the fields and meanings in
  [The state document](#the-state-document) below, every field present
  even when `null`.
- **AC-MON-008.4** The interface has the requests in
  [Requests](#requests) below, with those names and D-Bus signatures, and
  each returns nothing on success.
- **AC-MON-008.5** A request the service refuses (an unknown output name or
  display, a level, range, step or nits value out of its range, an unknown
  difference mode, a control the screen doesn't have, a screen still
  detecting) returns the D-Bus error
  `org.freedesktop.DBus.Error.InvalidArgs` with a readable English message,
  and changes nothing: the state document afterwards is identical to the
  one before. A change Plasma refuses returns the same error with Plasma's
  reason. `SetName` is the one request that takes any output name,
  connected or not (REQ-SET).

### The state document

The document for the owner's two monitors, `DP-2` renamed Left with range
10–80, both in HDR, detection finished:

```json
{
  "version": "0.1.0",
  "differenceMode": "keep-gap",
  "ownKeys": true,
  "plasmaDdcCi": true,
  "allLevel": 45,
  "screens": [
    {
      "output": "DP-2",
      "name": "Left",
      "defaultName": "HKC S2741LM (DP-2)",
      "kind": "ddcci",
      "detecting": false,
      "warning": null,
      "level": 30,
      "range": [10, 80],
      "display": { "id": "i2c-8", "label": "DDC/CI on i2c-8 (HKC S2741LM)" },
      "software": { "percent": 100, "viaDdcCi": false },
      "hdr": {
        "supported": true, "on": true, "peak": 600, "normal": 203,
        "peakRange": [100, 2000], "normalRange": [50, 600], "step": 10
      }
    },
    {
      "output": "DP-3",
      "name": "HKC S2741LM (DP-3)",
      "defaultName": "HKC S2741LM (DP-3)",
      "kind": "ddcci",
      "detecting": false,
      "warning": null,
      "level": 60,
      "range": [0, 100],
      "display": { "id": "i2c-9", "label": "DDC/CI on i2c-9 (HKC S2741LM)" },
      "software": { "percent": 100, "viaDdcCi": false },
      "hdr": {
        "supported": true, "on": true, "peak": 600, "normal": 203,
        "peakRange": [100, 2000], "normalRange": [50, 600], "step": 10
      }
    }
  ],
  "displays": [
    { "id": "i2c-8", "label": "DDC/CI on i2c-8 (HKC S2741LM)" },
    { "id": "i2c-9", "label": "DDC/CI on i2c-9 (HKC S2741LM)" }
  ]
}
```

| Field                | Type                  | Meaning                                                                                                                                                                         |
| -------------------- | --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `version`            | string                | Kuantum's version, as `Version`                                                                                                                                                 |
| `differenceMode`     | string                | `keep-gap` or `match-dimmest` (REQ-MON-005)                                                                                                                                     |
| `ownKeys`            | bool                  | Whether **Brightness keys control Kuantum** is on (REQ-SET)                                                                                                                     |
| `plasmaDdcCi`        | bool                  | Plasma's DDC/CI switch as KDE Integration shows it: true when it is on for any screen that has it, false with none (REQ-SET)                                                     |
| `allLevel`           | integer or null       | The All monitors level (AC-MON-005.5)                                                                                                                                           |
| `screens`            | array                 | One entry per screen, sorted by output name                                                                                                                                     |
| `.output`            | string                | Output name                                                                                                                                                                     |
| `.name`              | string                | Screen name: the user's name, else `defaultName`                                                                                                                               |
| `.defaultName`       | string                | Model and output name, `HKC S2741LM (DP-2)`                                                                                                                                     |
| `.kind`              | string                | `ddcci`, `backlight` or `software` (AC-MON-004.1); while `detecting`, what it would be without DDC/CI                                                                           |
| `.detecting`         | bool                  | Detection hasn't finished for this screen (AC-MON-002.4)                                                                                                                        |
| `.warning`           | string or null        | "Not responding over DDC/CI" (AC-MON-006.4), else `null`                                                                                                                        |
| `.level`             | integer or null       | The main slider's level; `null` while unknown                                                                                                                                   |
| `.range`             | [integer, integer]    | The range's minimum and maximum, in percent                                                                                                                                     |
| `.display`           | object or null        | The paired DDC/CI display, `{id, label}`; `null` for `backlight` and `software`                                                                                                 |
| `.software`          | object or null        | Software brightness (the backlight on a panel), `{percent, viaDdcCi}`; `viaDdcCi` is true when HDR is off, Plasma's DDC/CI switch is on and the screen is `ddcci`. `null` when Plasma offers none (AC-MON-007.3) |
| `.hdr`               | object                | `{supported, on, peak, normal, peakRange, normalRange, step}`, nits; when `supported` is false every other field is `null` (AC-MON-007.2, AC-MON-007.3)                         |
| `displays`           | array                 | Every usable DDC/CI display, sorted by I²C bus, `{id, label}`: `id` is `i2c-N`, `label` is `DDC/CI on i2c-N (<model>)`                                                          |

### Requests

| Request                                | Does                                                                                                                                                        | Behaviour in      |
| -------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------- |
| `SetLevel(s output, i level)`          | Sets one screen's main slider to a level 0–100                                                                                                              | REQ-MON-004       |
| `BeginAllDrag()`                       | Starts a drag of the All monitors slider from the current levels. A `SetLevel`, `Step` or `Identify` request, or a screen added or removed, ends it; brightness Plasma reports or a read finds doesn't. `SetAllLevel` without a drag starts one | AC-MON-005.6, .7  |
| `SetAllLevel(i level)`                 | Moves the All monitors slider to a level 0–100, through the difference mode                                                                                 | AC-MON-005.6, .7  |
| `Step(i delta)`                        | Moves every screen by `delta` levels (−100 to 100) through the difference mode                                                                              | REQ-MON-005, REQ-IN |
| `Refresh()`                            | Reads every DDC/CI screen's brightness again, in the background; skips screens still detecting                                                             | AC-MON-006.3      |
| `SetSoftwareBrightness(s output, i percent)` | Sets software brightness (or the backlight) to a percent 0–100, with no range applied                                                                  | REQ-MON-007       |
| `SetHdrPeak(s output, i nits)`         | Sets HDR peak brightness; refused while HDR is off                                                                                                          | AC-MON-007.2, .4  |
| `SetHdrNormal(s output, i nits)`       | Sets HDR normal brightness; refused while HDR is off                                                                                                        | AC-MON-007.2      |
| `SetHdr(s output, b on)`               | Turns HDR on or off; refused on a screen without HDR                                                                                                        | REQ-MON-007       |
| `SetName(s output, s name)`            | Renames a screen; an empty name brings back the default                                                                                                     | REQ-SET           |
| `SetRange(s output, i min, i max)`     | Sets a screen's range, 0 ≤ min < max ≤ 100                                                                                                                  | REQ-SET           |
| `SetPairing(s output, s display)`      | The user's pairing: a display `id`, `""` for **None (software brightness)**, or `"auto"` to forget the user's choice                                        | AC-MON-003.1, REQ-SET |
| `Identify(s output)`                   | Makes the screen blink                                                                                                                                      | REQ-SET           |
| `SetDifferenceMode(s mode)`            | `keep-gap` or `match-dimmest`                                                                                                                               | REQ-MON-005, REQ-SET |
| `SetPlasmaDdcCi(b on)`                 | Turns Plasma's DDC/CI switch on or off for every screen that has it                                                                                        | REQ-SET           |
| `SetOwnKeys(b on)`                     | Turns **Brightness keys control Kuantum** on or off                                                                                                         | REQ-SET, REQ-IN   |

The D-Bus signatures are the argument types in order: `SetLevel` is `si`,
`SetRange` is `sii`, `BeginAllDrag` and `Refresh` take none. Requests whose
requirement file isn't written yet are added by the plans that build them,
with these names and signatures.

## Open questions

None at the moment.
