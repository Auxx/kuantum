# Non-functional requirements

> Status: **Approved** (owner, 2026-12-09)

This document records the non-functional requirements (NFRs) and architecture
drivers of the product: scale, performance, storage, backup, upgrades, secrets,
resilience, observability, security, browser support, accessibility and
localisation. Together with [decisions.md](decisions.md), it is the input for
the architecture.

Rules are numbered **NF-x.y** so that requirements and the architecture can cite
them. Rules marked _(My call.)_ were decided during writing and not explicitly
confirmed; they can be revisited cheaply.

## NF-1: Responsiveness

The owner's reason for libddcutil over the `ddcutil` command is speed
(vision goal 4). The figures below assume a monitor that answers DDC/CI
normally; DDC/CI itself needs pauses of tens of milliseconds per message.
_(My call for every figure.)_

- **NF-1.1** Opening the popup shows the values the service already has
  within one frame; nothing in the open path waits for DDC/CI.
- **NF-1.2** A value for an idle DDC/CI display starts going out within
  50 ms of the request. While a slider is dragged, each display has at most
  one write in flight and the latest value wins (D-2.3).
- **NF-1.3** All screens are written in parallel: a key press reaches two
  monitors in about the time it takes to reach one.
- **NF-1.4** The service answers D-Bus within 500 ms of being started;
  DDC/CI detection runs after that, in the background.
- **NF-1.5** The service uses no CPU while nothing changes: no polling of
  monitors. It reads DDC/CI only at detection and when the popup opens.

## NF-2: Diagnostics

The service has no window. When a monitor doesn't respond or a pairing is
wrong, its log is where the reason shows.

- **NF-2.1** The service logs to stderr, which the session's D-Bus
  activation sends to the user's systemd journal. The README says how to
  read it (`journalctl --user`, filtered on `kuantum`). _(My call.)_
- **NF-2.2** At startup the log records Kuantum's version, libddcutil's
  version, the Plasma output protocol versions bound, and the settings file
  path.
- **NF-2.3** Each detection logs the screens Plasma reports, the DDC/CI
  displays found (bus, EDID model, reported connector, brightness maximum),
  any display that failed and why, and each pairing with the rule that
  made it.
- **NF-2.4** Each failed DDC/CI read or write, and each refused Plasma
  request, is logged with the screen and the error.
- **NF-2.5** Each line has a level; debug lines are written only when
  `KUANTUM_DEBUG` is set. _(My call.)_

## NF-3: Resilience

- **NF-3.1** A crash of the service never affects Plasma; the widget shows
  that the service isn't running and recovers when it is back (D-1.2).
- **NF-3.2** A monitor that stops answering delays only its own worker;
  other screens and the popup keep working.
- **NF-3.3** A settings file that can't be read is renamed to
  `config.toml.broken`, logged, and replaced with defaults; the service
  still starts.
- **NF-3.4** Settings are written atomically (write a temporary file, then
  rename), so a crash never leaves half a file.

## NF-4: Security and permissions

- **NF-4.1** Kuantum runs as the logged-in user with no root, setuid helper
  or polkit action (D-2.5).
- **NF-4.2** The service is on the session bus only, so only the user's own
  programs can call it.
- **NF-4.3** If the monitors' I²C devices can't be opened, the service says
  so in the log and points to the README; it never asks for elevated
  rights.

## NF-5: Compatibility

- **NF-5.1** KDE Plasma 6 on Wayland. The minimum Plasma version is the one
  in the oldest Fedora release the MVP is built for; the builder records it
  in REQ-PKG.
- **NF-5.2** The service binds each Plasma protocol at the highest version it
  knows and the compositor offers, and hides any control the compositor
  doesn't offer, instead of failing.
- **NF-5.3** Any number of screens; no limit is designed in. _(My call.)_

## NF-6: Accessibility and localisation

- **NF-6.1** Everything in the popup and the Configure Kuantum window is
  reachable with the keyboard, and every slider has an accessible name
  ("Left, DDC/CI brightness"). _(My call.)_
- **NF-6.2** English only (D-5.3).

## Consequences for the architecture

- The service is event-driven: Wayland events, D-Bus calls and worker
  results, with no timers except Identify's blink and the retry.
- DDC/CI work happens only on the per-display workers, never on the thread
  that serves D-Bus or Wayland.
- The widget holds no state of its own beyond the Advanced switch and the
  expanded screens; everything else is the service's state, pushed as one
  document.

## Open questions

None at the moment.
