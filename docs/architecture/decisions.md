# Architecture decisions

> Status: **Approved** (owner, 2026-12-09)

This document records product and technical decisions that shape the
architecture but are not yet written up as requirements. Each decision will
later move into a requirement (or into the architecture itself); until then,
this document is the source of truth for it.

Decisions are numbered **D-x.y** so that requirements and the architecture can
cite them. Decisions marked _(My call.)_ were proposed during discussion and not
explicitly confirmed; they can be revisited cheaply.

## D-1: Shape of the product

- **D-1.1** Kuantum is two programs: a **widget** (a Plasma plasmoid in pure
  QML, no compiled plugin) in the system tray, and a **service** in Rust that
  does all the work and serves the widget over the session D-Bus as
  `org.hexmode.Kuantum`. (Owner decision, 2026-12-09.) Reasons:
  - a plasmoid's popup opens, is placed and looks exactly like Plasma's own;
    a standalone tray app can't place its window next to the tray on
    Wayland;
  - Plasma loads plasmoids into its own process: Rust code there could
    crash the panel, and a compiled QML plugin has to be built against the
    exact Qt that Plasma uses, which ties it to one distribution's packages;
  - a pure-QML widget can later be installed from an AppImage into the
    user's home folder, or listed on the KDE Store (D-4.2).
- **D-1.2** The service is started by **D-Bus activation**: the first call
  from the widget starts it, and the widget loads with the panel at login,
  so Kuantum runs from login with no autostart entry. The widget watches
  the service's name (`DBusServiceWatcher` from
  `org.kde.plasma.workspace.dbus`) and, when it disappears, calls it again
  to restart it, then shows "isn't running" only if that fails. _(My call.)_
- **D-1.3** The widget and the service each know Kuantum's version. The
  service reports its version and an interface version; the widget shows a
  mismatch message instead of the sliders when the interface versions
  differ. _(My call.)_
- **D-1.4** The widget calls the service with `org.kde.plasma.workspace.dbus`
  (method calls, properties, `SignalWatcher`), which Plasma ships. The
  service sends the whole state as one JSON document (a method to fetch it
  and a signal when it changes), so the QML side stays simple; requests are
  plain method calls with basic types. _(My call.)_

## D-2: DDC/CI

- **D-2.1** DDC/CI goes through **libddcutil** (`libddcutil.so.5`, ddcutil
  2.x/3.x) loaded in the service's process, not the `ddcutil` command. Each
  command run searches for monitors again (about 0.5 s on the owner's
  machine for two reads), which is why the owner found it slow. (Owner
  decision, 2026-12-09.)
- **D-2.2** The service talks to libddcutil through a small hand-written FFI
  layer covering only the calls it needs (initialise, list and redetect
  displays, open and close, read and write a non-table VCP value, version).
  It links against the library at build time, with `libddcutil-devel` as a
  build dependency. _(My call.)_
- **D-2.3** One worker thread per DDC/CI display, which keeps the display
  open. Each worker has a one-slot mailbox: a new value replaces one not yet
  sent. ddcutil's own write verification is turned off. _(My call.)_
- **D-2.4** Pairing displays with screens follows the rules in the MVP (area
  1): remembered pairings first (the user's choice over an automatic one),
  then reported connector (only when libddcutil found it by I²C bus, not by
  EDID; `docs/prototype/technical-checks.md` § 2) counted over every
  display found, then unique
  EDID, then order. Order and a way to correct it with Identify were
  the owner's decision (2026-12-09); the rest is my call.
- **D-2.5** Access to `/dev/i2c-*` comes from ddcutil's udev rule
  (`60-ddcutil-i2c.rules`, `TAG+="uaccess"`), which Fedora installs with
  `ddcutil`, a dependency of Plasma's power management. Kuantum needs no
  root, setuid or polkit. (Checked on the owner's machine, 2026-12-09.)

## D-3: Plasma integration

- **D-3.1** Screens, software brightness, HDR on/off, HDR normal brightness
  ("SDR brightness"), HDR peak brightness (the brightness overrides) and
  Plasma's DDC/CI switch are read through **`kde_output_device_v2`** and
  changed through **`kde_output_management_v2`**, KDE's Wayland protocols
  (the ones `kscreen-doctor` and the HDR Calibration tool use), from the
  service with the `wayland-client` crate and the protocol files from
  `plasma-wayland-protocols`. Not `kscreen-doctor` (a process per change, and
  no peak brightness) and not libkscreen (C++). _(My call.)_ Plasma 6.8's
  KWin offers `set_brightness`, `set_sdr_brightness`,
  `set_brightness_overrides` and `set_ddc_ci_allowed`. (Checked 2026-12-09;
  tried on the owner's machine in `docs/prototype/technical-checks.md` § 1.)
- **D-3.2** By default Kuantum leaves Plasma's DDC/CI switch alone. Plasma
  doesn't use DDC/CI in HDR whatever the switch says, and users in SDR can
  turn it off from KDE Integration. (Owner decision, 2026-12-09.)
- **D-3.3** The brightness keys are taken through **KGlobalAccel**
  (`org.kde.kglobalaccel` on D-Bus): Kuantum registers its own four actions
  under the App ID, and moves the keys from Plasma's power management
  actions (`org_kde_powerdevil`: Increase/Decrease Screen Brightness and
  their "Small" variants) to them, saving Plasma's keys to give them back.
  (Owner decision to take the keys, 2026-12-09; the mechanism is my call.)
- **D-3.4** The brightness indicator is Plasma's (`org.kde.plasmashell`,
  `/org/kde/osdService`, `screenBrightnessChanged`, which takes a level per
  display). _(My call.)_
- **D-3.5** A laptop panel's backlight is driven through Plasma's brightness
  for that screen (D-3.1), the same request as software brightness: in
  Plasma 6.8 KWin owns screen brightness and drives the backlight itself.
  _(My call; to be confirmed from Plasma's source in step 0, and untested on
  hardware, owner decision 2026-12-09.)_

## D-4: Packaging

- **D-4.1** The MVP ships as a Copr RPM for Fedora. The AppImage and the AUR
  package come right after. (Owner decision, 2026-12-09.)
- **D-4.2** The AppImage (after the MVP) carries the service, libddcutil and
  the widget. At first run it installs the widget into
  `~/.local/share/plasma/plasmoids/`, writes a D-Bus activation file into
  `~/.local/share/dbus-1/services/` pointing at the AppImage, and adds an
  autostart entry for the brightness keys. If the widget is already
  installed system-wide by a package, it installs nothing and says so.
  _(My call.)_
- **D-4.3** No Flatpak: Flatpak can't install a Plasma widget.
- **D-4.4** The AUR package (after the MVP) builds from the release's source
  tarball; a `-bin` package may follow. _(My call.)_

## D-5: Identity

- **D-5.1** App ID `org.hexmode.Kuantum` (D-Bus name, `.desktop` and D-Bus
  service files, KGlobalAccel component); widget ID `org.hexmode.kuantum`;
  binary `kuantum`. _(My call, following Kinoteka.)_
- **D-5.2** MIT licence, as Kinoteka. _(My call.)_
- **D-5.3** English UI. The widget's strings go through `i18n()` with the
  widget's translation domain; the service has almost no user-facing text.
  _(My call.)_
