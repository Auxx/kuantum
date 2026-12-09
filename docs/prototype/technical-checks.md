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
