# Glossary

> Status: **Approved** (owner, 2026-12-09)

This glossary defines the terms used in the product's documentation, code and
UI. Where a word has more than one common meaning, the glossary picks one and
lists the words to avoid.

Terms are grouped by area. Within each group they are listed in a logical order
rather than alphabetically.

## Parts of Kuantum

**Widget**
: Kuantum's Plasma widget (a plasmoid): pure QML that Plasma loads into
the system tray. It draws the tray icon, the popup and the Configure Kuantum
window, and does nothing to monitors itself; it asks the service over D-Bus
(D-1.1). Plasmoid ID `org.hexmode.kuantum`. _Avoid_ applet, plasmoid (in
prose), frontend.

**Service**
: Kuantum's background program, written in Rust (`kuantum`). It talks to
monitors over DDC/CI, to Plasma's display settings over Wayland, owns the
brightness keys and Kuantum's settings, and serves the widget over D-Bus
as `org.hexmode.Kuantum` (D-1.1). _Avoid_ daemon (in the UI), backend,
helper.

**App ID**
: `org.hexmode.Kuantum`: the D-Bus name, the name of the `.desktop` and
D-Bus service files and the global-shortcut component (D-5.1). _Avoid_
bundle ID, application identifier.

## Tray and popup

**System tray**
: The area of the Plasma panel that holds status icons and tray widgets.
_Avoid_ notification area (in prose), taskbar.

**Tray icon**
: Kuantum's icon in the system tray. Clicking it opens the popup; scrolling
on it changes brightness (REQ-IN). _Avoid_ status icon, applet icon.

**Popup**
: The panel that opens from the tray icon, with the toolbar and the
sliders. _Avoid_ overlay, flyout, dropdown, window.

**Toolbar**
: The row at the top of the popup with the Advanced switch. It sits under
the system tray's own header (title, Configure button and pin), which
Plasma draws for every tray widget. _Avoid_ header (for Kuantum's row).

**Simple mode**
: The popup with the Advanced switch off: one slider, **All monitors**, for
every screen. The default. _Avoid_ basic mode, normal mode.

**Advanced mode**
: The popup with the Advanced switch on: one main slider per screen, each
with an Expand button. _Avoid_ expert mode, per-monitor mode.

**Expanded view**
: One screen's row in Advanced mode after Expand: its main slider is
replaced by every control that screen supports (DDC/CI brightness, software
brightness or backlight, HDR peak brightness, HDR normal brightness, HDR).
_Avoid_ expanded mode, details, drawer.

**Tag**
: The small label in a screen's row in Advanced mode that says what its
main slider drives: **DDC/CI**, **Backlight** or **Software** (REQ-POP).
_Avoid_ badge, chip, pill.

## Screens and brightness

**Screen**
: One output Plasma reports as connected and enabled, with whatever is
plugged into it: an external monitor or a laptop panel. _Avoid_ display,
output (in the UI). "Monitor" is fine in UI texts aimed at desktop users
(**All monitors**, **Settings → Monitors**).

**Output name**
: Plasma's connector name for a screen (`DP-2`, `HDMI-A-1`, `eDP-1`).
Kuantum keys a screen's settings by it. _Avoid_ port, connector ID.

**Screen name**
: What Kuantum calls a screen in its UI: the name the user gave it with
Rename, otherwise the default name, the model and output name
(`HKC S2741LM (DP-2)`). _Avoid_ label, alias, nickname.

**DDC/CI screen**
: A screen that answers DDC/CI brightness requests (VCP feature `0x10`) at
detection. _Avoid_ DDC monitor, smart monitor.

**DDC/CI display**
: One display libddcutil finds, identified by its I²C bus (`/dev/i2c-8`).
It becomes useful once paired with a screen. _Avoid_ DDC device, bus (for
the display).

**Pairing**
: Which DDC/CI display belongs to which screen. Guessed by Kuantum, and
corrected by the user in Settings → Monitors when the guess is wrong
(REQ-MON). _Avoid_ mapping, association, binding.

**Identify**
: The Settings button that makes the screen's paired display blink its
brightness, so the user can see which physical monitor it is. _Avoid_
flash, locate, test.

**Main slider**
: The one slider a screen has in Advanced mode, and the part of the screen
the All monitors slider, keys and scrolling move. It drives DDC/CI
brightness on a DDC/CI screen and Plasma's brightness on any other screen
(the backlight on a laptop panel, software dimming otherwise). _Avoid_
primary slider, master slider.

**Level**
: A position from 0 to 100 on a main slider, the same for every screen
whatever its range. Keys, scrolling and both difference modes work in
levels. _Avoid_ percent (for a level), value (alone).

**Range**
: A screen's **minimum** and **maximum**, set in Settings → Monitors: level
0 sends the minimum, level 100 the maximum, and levels in between are
spread evenly. 0 ≤ minimum < maximum ≤ 100, both in percent of what the
screen accepts (REQ-MON). _Avoid_ limits, bounds, clamp.

**DDC/CI brightness**
: The monitor's own brightness (backlight), changed over DDC/CI. _Avoid_
hardware brightness (in the UI), monitor brightness.

**Software brightness**
: Plasma's brightness for a screen (`brightness` in its display
settings). In HDR, and on screens Plasma doesn't drive over DDC/CI, Plasma
applies it by dimming the picture. _Avoid_ gamma, dimming (for this
setting).

**Backlight**
: A laptop panel's brightness, changed through Plasma's brightness for the
panel. _Avoid_ panel brightness, screen brightness.

**HDR peak brightness**
: The brightest a screen is allowed to show in HDR, in nits: Plasma's peak
brightness override, as the HDR Calibration tool sets it. _Avoid_ max
brightness, maximum luminance.

**HDR normal brightness**
: How bright ordinary (SDR) content is shown in HDR, in nits: Plasma's
"SDR brightness", as the HDR Calibration tool sets it. _Avoid_ SDR
brightness (in the UI), paper white, reference white.

**Difference mode**
: The setting that decides how the All monitors slider, keys and scrolling
treat screens at different levels: **Keep the gap** (the default) or
**Match the dimmest** (REQ-MON). _Avoid_ sync mode, link mode.

## Settings and Plasma integration

**Configure Kuantum window**
: Plasma's standard configuration window for the widget, opened from the
Configure button in the system tray's header, with the pages **Monitors**, **KDE
Integration** and **About**. _Avoid_ settings dialog, preferences.

**Plasma's DDC/CI switch**
: Plasma's own per-screen setting that lets Plasma drive the screen over
DDC/CI (`ddcCiAllowed`; "Allow brightness control over DDC/CI" in System
Settings). Plasma ignores it in HDR. _Avoid_ DDC permission, KDE DDC.

**Brightness keys**
: The keyboard's Monitor Brightness Up and Down keys, with or without
Shift. By default the service owns them; KDE Integration can give them back
to Plasma (REQ-SET, REQ-IN). _Avoid_ hotkeys, media keys, Fn keys.

**Brightness indicator**
: Plasma's on-screen brightness display, which Kuantum shows on a key press
(`org.kde.osdService`). _Avoid_ OSD (in prose), popup (for this), toast.

## Packages and releases

**Copr package**
: The RPM built by Fedora's Copr service from each release tag, which
installs the widget system-wide and the service with its D-Bus activation
file (REQ-PKG). _Avoid_ Fedora package (it is not in Fedora's own
repositories), repo.

**PR checks**
: The checks GitHub Actions runs, in a Fedora container, on every pull
request and every push to `master`: formatting, Clippy, the tests,
`qmllint` on the widget, building the source RPM and the version check
(REQ-REL), after the title check on a pull request. _Avoid_ CI checks,
pipeline, build checks.

**Title check**
: The first of the PR checks on a pull request: it fails if the title is
in the _Conventional Commits_ style (AC-REL-001.5). _Avoid_ PR lint, title
lint.

**Version check**
: The release tool's command that fails when the files it lists as
carrying Kuantum's version disagree with `Cargo.toml`. _Avoid_ version
lint, version validation.

**Release tool**
: The command the owner runs to start a release (`cargo xtask release
<part>`). It bumps the version and opens the release pull request; it never
pushes to `master`. _Avoid_ release script, bump script.

**Release pull request**
: The pull request the release tool opens from the branch `release/vX.Y.Z`,
containing only the version bump. Merging it tags the release. _Avoid_ bump
PR, version PR.

**Release build**
: The GitHub Actions workflow that runs for a `v*` tag: it checks the tag
against the version, publishes the GitHub release with the source tarball
and starts the Copr build. _Avoid_ release pipeline, release job, deploy.

## Open questions

None at the moment.
