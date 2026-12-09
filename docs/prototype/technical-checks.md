# Technical Checks

> Status: **In progress** (MVP step 0)

Throwaway checks of the interfaces Kuantum depends on, run on the owner's
machine before the design depends on them (MVP
[order of work](../product/mvp.md#order-of-work), step 0). Each section is
written by one plan: 1 by plan 01, 2 by plan 02, 3 by plan 03. The spikes
live in `spikes/` and are not part of the `kuantum` crate.

Machine: Fedora 45, KDE Plasma 6.8.4 (Wayland), NVIDIA, two HKC S2741LM HDR
monitors on `DP-2` and `DP-3`.

## 1. Plasma's output protocol

Checked 2026-12-09 with `spikes/plasma-output` (plan 01).

### Protocol files and versions

- **Source:** `kde-output-device-v2.xml` and `kde-output-management-v2.xml`
  from **plasma-wayland-protocols 1.23.0**, taken from Fedora's
  `plasma-wayland-protocols-1.23.0-1.fc45` package
  (`/usr/share/plasma-wayland-protocols/`), the release Fedora builds
  Plasma 6.8.4 against. Copied to `spikes/plasma-output/protocols/`.
- **Globals KWin offers:** `kde_output_device_registry_v2` **v26** and
  `kde_output_management_v2` **v22**, the highest versions in those files,
  so the files match the compositor exactly. Both were bound at that version.
- **No `kde_output_device_v2` global.** Since v21 the devices are not
  globals of their own: the client binds `kde_output_device_registry_v2`
  (binding it below v21 is a protocol error) and receives one `output`
  event per device, carrying a new `kde_output_device_v2` (v26 here). The
  registry also announces screens connected later, and a device sends
  `removed` (since v21) when its screen goes away: hotplug (plan 16) listens
  there, not on `wl_registry`.
- **Bindings:** `wayland-client` 0.31 with `wayland-scanner` 0.31's
  `generate_interfaces!` / `generate_client_code!` on the copied XML, in two
  modules (the management file refers to `kde_output_device_v2`, so its
  module imports the device module). The generated code needs `bitflags` 2
  as a direct dependency. `kde_output_device_v2.mode` and
  `kde_output_device_registry_v2.output` create objects, so their
  `Dispatch` impls need `event_created_child!`.

### What each device sends

After binding, each device sends its whole state in one batch, ended by
`done` (66 events per monitor here, 28 of them `mode`). After a change, the
changed events are sent again, then `done`. Both monitors, as read:

| Event                   | `DP-2`                                       | `DP-3`                                       |
| ----------------------- | -------------------------------------------- | -------------------------------------------- |
| `name`                  | `DP-2`                                       | `DP-3`                                       |
| `geometry` make, model  | `HKC OVERSEAS LIMITED`, `S2741LM`            | same                                         |
| `eisa_id`               | `HKC`                                        | same                                         |
| `serial_number`         | `0000000000001`                              | same                                         |
| `edid`                  | 256 bytes (512 chars base64)                 | **byte-identical** to `DP-2`                 |
| `uuid`                  | `4bba1192-8382-4d12-b13a-b12feeecf14c`       | `12eb714c-a698-477f-9003-3e9cbdc4b375`       |
| `enabled`               | 1                                            | 1                                            |
| `capabilities`          | Vrr, HighDynamicRange, WideColorGamut, IccProfile, Brightness, BuiltInColor, DdcCi, CustomModes, HdrIccProfile, Disable | same |
| `high_dynamic_range`    | 1                                            | 1                                            |
| `sdr_brightness`        | 203                                          | 203                                          |
| `brightness_metadata`   | peak 1405, frame average 911, min 0          | same                                         |
| `brightness_overrides`  | peak 1405, average −1, min −1                | same                                         |
| `brightness`            | 10000                                        | 10000                                        |
| `dimming`               | 10000                                        | 10000                                        |
| `ddc_ci_allowed`        | 1                                            | 1                                            |

### Each value Kuantum needs

| Value                          | Event (since)                                    | Unit and range, as observed                                                                                  |
| ------------------------------ | ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------ |
| Output name                    | `name` (v2)                                      | Connector name, `DP-2`                                                                                       |
| Make, model                    | `geometry` (v1), args `make`, `model`            | Strings; make is the EDID's long manufacturer name                                                           |
| EDID                           | `edid` (v1)                                      | Base64 string of the raw EDID                                                                                |
| Serial                         | `serial_number` (v1)                             | String from the EDID; `0000000000001` on **both** monitors                                                   |
| UUID                           | `uuid` (v1)                                      | KWin's own ID for the output configuration, stored in `kwinoutputconfig.json` with the connector name        |
| Laptop panel or not            | **none**                                         | The protocol doesn't say. Only the connector name does: `eDP-*`, `LVDS-*`, `DSI-*` are built-in panels      |
| HDR supported                  | `capabilities` (v1), flag `high_dynamic_range` 0x8 (v3) | Bit flag                                                                                              |
| HDR on                         | `high_dynamic_range` (v3)                        | 0 or 1                                                                                                       |
| Software brightness            | `brightness` (v8)                                | **0–10000** (10000 = full); not percent. KWin stores it as 0.0–1.0                                           |
| Brightness capability          | `capabilities`, flag `brightness` 0x80 (v9)      | Set on both external monitors, HDR on                                                                        |
| HDR normal brightness          | `sdr_brightness` (v3)                            | **Nits**, integer (`uint`); 203 here                                                                          |
| Peak (what the screen reports) | `brightness_metadata` (v6), `max_peak_brightness` | Nits, integer; 1405 here. Also `max_frame_average_brightness` (nits) and `min_brightness` (**0.0001 nits**) |
| Peak override                  | `brightness_overrides` (v6), `max_peak_brightness` | Nits, `int`; **−1 = no override**; 1405 here (set by the HDR Calibration tool)                            |
| Min / max average overrides    | `brightness_overrides`, `max_average_brightness`, `min_brightness` | Nits and 0.0001 nits; −1 = no override; both −1 here                                    |
| DDC/CI allowed                 | `ddc_ci_allowed` (v14)                           | 0 or 1                                                                                                       |
| DDC/CI possible                | `capabilities`, flag `ddc_ci` 0x200 (v14)        | Bit flag; set on both monitors                                                                               |
| Temporary dimming (not needed) | `dimming` (v11)                                  | 0–10000; KWin's own temporary dimming, not saved                                                             |

Notes:

- **Two identical monitors can't be told apart by EDID or serial.** Their
  EDIDs are byte-identical and both report serial `0000000000001`. What
  differs is the connector name and KWin's UUID. The UUID is KWin's: it is
  stored in `~/.config/kwinoutputconfig.json` next to `connectorName` and
  an `edidHash` (the same hash for both), so it follows KWin's own matching,
  not the monitor. Kuantum's choice to key a screen's settings by output
  name (glossary, **Output name**) holds; the UUID adds nothing for two
  identical monitors.
- **Integers everywhere.** No brightness value is a Wayland `fixed`: nits
  are whole numbers, `brightness` is 0–10000, min brightness is in
  0.0001 nits.
- The XML still says `brightness` is "only supported / meaningful while HDR
  is active"; section "Changes" below records what KWin 6.8.4 does with it
  in SDR.

### Changes

`plasma-output-spike set <output> <what> <value>` creates one
`kde_output_configuration_v2`, makes one request, calls `apply`, waits for
`applied` or `failed`, holds the change for 3 s, then puts the old value
back the same way. Each change was made on `DP-3` (and the DDC/CI switch also
on `DP-2`), once with HDR on and once with HDR off, reading the monitor's
own brightness with `ddcutil -b 9 getvcp 10` before, during and after, and
comparing `~/.config/kwinoutputconfig.json` before, 1 s after the change and
after the restore. Every run ended with the old values back; after the last
run `kwinoutputconfig.json` was identical to its copy taken before the
first, and both monitors were back in HDR.

The visible effect was not watched in this run (the spike was run by the
agent, not at the screen). The "Effect" column records what the
protocol and DDC/CI reported; the owner confirms the visible part at the
plan 01–03 review.

| Request (since)                          | Value sent                    | HDR on        | HDR off       | Saved by KWin                                             | Effect, as read back                                                                                         | `applied` after |
| ---------------------------------------- | ----------------------------- | ------------- | ------------- | --------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ | --------------- |
| `set_brightness` (v9)                    | 0–10000 (5000)                | applied       | applied       | yes, at once: `brightness` 0.0–1.0 (0.5)                  | HDR on: software dimming only, DDC/CI unchanged (40). HDR off, Plasma's DDC/CI switch on: **KWin wrote DDC/CI** (VCP 10: 100 → 50). HDR off, switch off: DDC/CI unchanged (100), so software dimming | 3–4 ms (29 ms on the first change of a run) |
| `set_sdr_brightness` (v4)                | nits (400)                    | applied       | applied       | yes: `sdrBrightness`                                      | Value reported back; DDC/CI unchanged. With HDR off it is only stored for the next time HDR is on             | 3–5 ms          |
| `set_brightness_overrides` (v7), peak    | nits (600), others kept as −1 | applied       | applied       | yes: `maxPeakBrightnessOverride`                          | Value reported back; DDC/CI unchanged; with HDR off only stored                                               | 3–5 ms          |
| `set_brightness_overrides` (v7), clear   | −1                            | applied       | applied       | yes: `maxPeakBrightnessOverride` **removed** from the file | Override −1 reported; `brightness_metadata` (1405) still sent                                                | 3–4 ms          |
| `set_high_dynamic_range` (v4)            | 0 / 1                         | off: applied  | on: applied   | yes: `highDynamicRange`                                   | Other values kept (SDR brightness, overrides, brightness). **HDR off: KWin wrote its `brightness` to the monitor over DDC/CI** (VCP 10: 40 → 100, from `brightness` 10000). HDR on: VCP 10 read 100 after 1 s and 40 after 3 s (what set it back was not found) | 6–10 ms         |
| `set_ddc_ci_allowed` (v14)               | 0 / 1                         | applied       | applied       | yes: `allowDdcCi`, and KWin flips `allowSdrSoftwareBrightness` the other way | Off: no other value reported changed, DDC/CI unchanged, in either mode. **On again with HDR on: KWin also reset `brightness` to 3000** (0.3, saved), on `DP-3` and `DP-2` alike. On again with HDR off: nothing else changed | 3–4 ms          |

Out of range and refused:

- **KWin doesn't check ranges.** `set_brightness` 20000 applied and was
  saved as `brightness: 2`; `set_sdr_brightness` 100000 applied and was
  saved. Both were put back.
- **A `failed` configuration**, provoked with a peak override of 0:
  `failure_reason` "Invalid peak brightness override requested", then
  `failed`, within 25 µs, nothing changed. HDR on a screen that can't
  wasn't tried: both monitors support HDR.
- The device sends the changed events and `done` before or with `applied`,
  so a client has the new state when `applied` arrives.

### Consequences

- **D-3.1 holds.** Every request Kuantum needs exists in KWin 6.8.4,
  applies in a few milliseconds and reports the new value back.
- **Devices come from a registry (plan 10).** Bind
  `kde_output_device_registry_v2` (v21 or higher) and take devices from its
  `output` events; a device's `removed` event means the screen is gone.
  Plan 10's constraints now say so, and that `brightness` is 0–10000.
- **KWin saves every change.** Each request is written to
  `kwinoutputconfig.json` at once and outlives the session, as if made in
  System Settings. Nothing in the MVP assumes otherwise; worth a line in
  the README (plan 31).
- **KWin doesn't validate (plan 11).** The conversion clamps `brightness`
  to 0–10000 and nits to the ranges plan 03 records; peak 0 is refused by
  KWin, the only refusal seen. Plan 11's constraints now say so.
- **Turning HDR off overwrites the monitor's DDC/CI brightness (plan 21).**
  With Plasma's DDC/CI switch on (the default), KWin writes its own
  `brightness` to the monitor when HDR goes off, replacing the level Kuantum
  set. Plan 21 now re-sends the screen's DDC/CI level after `Hdr(false)`
  on a DDC/CI screen with the switch on _(plan's call, for the owner's
  review)_. This adds a case to the MVP's risk "Plasma and Kuantum both
  driving DDC/CI in SDR", which now names it.
- **Turning Plasma's DDC/CI switch back on in HDR resets software
  brightness to 30% (plan 29).** KDE Integration's switch would dim every
  HDR screen to 0.3. Plan 29 now puts each screen's `brightness` back after
  `DdcCiAllowed(true)`.
- **Identical monitors.** Same EDID and the same serial: only the output
  name (and KWin's UUID, which follows the output name) tells them apart.
  Pairing's EDID rule (D-2.4) can't separate them, as the MVP expects; the
  order rule and Identify do.
- **Laptop panel.** The protocol doesn't say whether a screen is built in;
  plan 10 already decides it from the output name (`eDP`, `LVDS`, `DSI`).
