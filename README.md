# Kuantum

Kuantum replaces KDE Plasma's brightness widget with one that changes the
real (hardware) brightness of external monitors over DDC/CI, in HDR and SDR,
controls all monitors together or one at a time, and puts the HDR peak and
normal brightness one click away. It is a system-tray widget for Plasma 6
(Wayland) and a small background service written in Rust.

## Building

On Fedora:

```sh
sudo dnf install gcc git pkgconf-pkg-config libddcutil-devel wayland-devel
cargo build
```

Rust comes from [rustup](https://rustup.rs); the version is pinned in
`rust-toolchain.toml`. Run `rustup toolchain install` once in the
repository to install it.

## Running from source

```sh
cargo run
```

The service takes the name `org.hexmode.Kuantum` on the session bus and
logs to stderr. Set `KUANTUM_DEBUG=1` to add debug lines:

```sh
KUANTUM_DEBUG=1 cargo run
```

When the session's D-Bus starts the service, its log goes to the user's
journal:

```sh
journalctl --user -t kuantum
```

Only one copy runs at a time: a second one logs "Kuantum is already
running" and exits.

To try the widget, install it and the service from the checkout for your
user:

```sh
scripts/dev-install.sh
```

It builds the service, lets the session's D-Bus start it from
`target/debug/kuantum` (a service file in `~/.local/share/dbus-1/services`),
installs the widget with `kpackagetool6` and restarts Plasma's shell. Kuantum's
tray icon then shows in the system tray; if it doesn't, enable **Kuantum** in
the System Tray settings once. Run the script again after each change: it
stops the running service so the next call starts the new build.

`scripts/dev-uninstall.sh` removes the widget and the service file and
restarts Plasma's shell.

## Monitor permissions

The service talks to monitors over DDC/CI through `/dev/i2c-*`, so the
user needs read and write access to those devices. The `ddcutil` package
ships a udev rule that grants it to the user logged in at the screen
(`/usr/lib/udev/rules.d/60-ddcutil-i2c.rules`). If it is missing:

```sh
sudo dnf install ddcutil
```

then log out and back in (or reboot). To check access:

```sh
ls -l /dev/i2c-*      # a "+" after the permissions means an ACL is set
getfacl /dev/i2c-8    # should list "user:<you>:rw-"
```

The service logs "see README, Monitor permissions" when it can't open a
display for lack of permission; those screens fall back to software
brightness. To see what the service finds, run:

```sh
cargo run -- --displays
```

## Troubleshooting

The service looks for DDC/CI monitors when it starts and again each time a
screen is connected or disconnected (a DisplayPort monitor in standby
counts as disconnected). Until it is done, the popup shows those screens as
still being detected. Each search writes these lines to the log (see
[Running from source](#running-from-source)):

```text
INFO screens: DP-2, DP-3
INFO display i2c-8: HKC S2741LM, no connector, usable, brightness 40/100
INFO display i2c-9: HKC S2741LM, no connector, usable, brightness 40/100
INFO pairing DP-2 ↔ i2c-8 (order)
INFO pairing DP-3 ↔ i2c-9 (order)
```

- `screens:` lists the screens Plasma reports.
- `display i2c-N:` is one DDC/CI display: its model, the screen it is
  connected to when the driver says so, and its brightness. A display that
  doesn't answer is `unusable`, with the reason; with a reason that ends in
  "see README, Monitor permissions", see [Monitor
  permissions](#monitor-permissions).
- `pairing` says which display drives which screen, and the rule that
  decided it: `user-choice`, `remembered`, `connector`, `edid` or `order`.
  `pairing eDP-1: panel` is a laptop panel; `pairing DP-3: unpaired` is a
  screen without a display, and `pairing DP-3 ↔ i2c-9 (order, unusable:
  software brightness)` a screen whose display doesn't answer: both get
  software brightness.

**A wrong pairing** looks like this: moving one screen's slider changes
the other monitor. It happens with identical monitors whose driver doesn't
say which connector each display is on (NVIDIA does not): the service then
pairs them by order, `DP-2` with the lowest bus number. Settings →
Monitors, still to come, will let you choose the right display for each
screen and keep your choice.

## Checks

The PR checks run these on every pull request and every push to `master`.
Run them before pushing:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
scripts/qmllint.sh
```

`scripts/qmllint.sh` lints every QML file of the widget with `qmllint`
(`sudo dnf install qt6-qtdeclarative-devel jq`).
