# Technical Checks

> Status: **Done** (MVP step 0); the owner reads the three reports before
> plan 04 starts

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

## 2. libddcutil

Checked 2026-12-09 with `spikes/ddc` (plan 02), HDR on for both monitors,
Plasma's DDC/CI switch on. The spike was run by the agent; the owner switched
a monitor to standby and back for the standby runs.

### Library and options

- **Version:** libddcutil **3.0.2** (`libddcutil.so.5.6.2`,
  `ddca_ddcutil_version_string()` → `3.0.2`), headers from
  `libddcutil-devel-3.0.2-1.fc45`; `pkg-config --modversion ddcutil` →
  `3.0.2`, `--libs` → `-lddcutil`. No `ddcutilrc` on the machine.
- **Linking:** `build.rs` with the `pkg-config` crate
  (`Config::new().atleast_version("3.0").probe("ddcutil")`) is enough; no
  other flags.
- **Write verification** is **on** by default
  (`ddca_is_verify_enabled()` → `true`), and the setting is **per thread**:
  each worker thread calls `ddca_enable_verify(false)` itself.
- **Turning off the config file turns off dynamic sleep.** With
  `DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE` every call was about 2.5× slower
  (init 1095 ms instead of 485, read 145 ms instead of 43) even though no
  config file exists: dynamic sleep, on by default, is only switched on
  while the config file is processed. Passing `--enable-dynamic-sleep` in
  `libopts` brings the speed back. Dynamic sleep learns each bus's timing
  and stores it in `~/.cache/ddcutil/dsa` (shared with the `ddcutil`
  command).
- **libddcutil logs to the system journal** by default (14–30 lines per
  run, under the program's name). The `syslog_level` argument
  `DDCA_SYSLOG_NEVER` alone doesn't stop it; `--syslog NEVER` in `libopts`
  does, except for 3 lines the library writes before it reads its options
  ("Starting libddcutil…", "Starting…", "Library initialization
  complete."). Nothing is written to stdout or stderr.
- **Options for the service:**
  `ddca_init2("--enable-dynamic-sleep --syslog NEVER", DDCA_SYSLOG_NEVER,
  DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE, &msgs)`: quiet, the same whatever a
  user puts in `ddcutilrc`, and as fast as the default. `msgs` returns two
  lines ("Options passed from client: …", "Applying combined libddcutil
  options: …"), a `NULL`-terminated array the caller frees (`free` on each
  string, then on the array).

### Calls

Signatures as the spike declares them (`spikes/ddc/src/ffi.rs`), from
`ddcutil_c_api.h` and `ddcutil_types.h` of 3.0.2. Plan 12 copies them.

```rust
pub type DDCA_Status = c_int;               // 0 = DDCRC_OK, negative = error
pub type DDCA_Display_Ref = *mut c_void;
pub type DDCA_Display_Handle = *mut c_void;
pub type DDCA_Syslog_Level = c_int;          // DDCA_SYSLOG_NEVER = 0
pub type DDCA_Init_Options = c_int;          // DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE = 1

#[repr(C)] pub struct DDCA_IO_Path { pub io_mode: c_int /* 0 = I2C */, pub path: c_int /* union: i2c_busno */ }
#[repr(C)] pub struct DDCA_MCCS_Version_Spec { pub major: u8, pub minor: u8 }
#[repr(C)] pub struct DDCA_Display_Info {
    pub marker: [c_char; 4],                 // "DDIN"
    pub dispno: c_int,                       // -1 for a display without DDC/CI
    pub path: DDCA_IO_Path,
    pub usb_bus: c_int, pub usb_device: c_int,
    pub mfg_id: [c_char; 4], pub model_name: [c_char; 14], pub sn: [c_char; 14],
    pub product_code: u16,
    pub edid_bytes: [u8; 128],
    pub vcp_version: DDCA_MCCS_Version_Spec,
    pub dref: DDCA_Display_Ref,
}
#[repr(C)] pub struct DDCA_Display_Info2 {   // DDCA_Display_Info's fields, then:
    /* ...same fields as DDCA_Display_Info... */
    pub drm_card_connector: [c_char; 32],    // "card1-DP-2"
    pub drm_card_connector_found_by: c_int,  // 0 not found, 1 by bus number, 2 by EDID
    pub drm_connector_id: i16,               // -1 if undefined
    pub unused: [*mut c_void; 8],
}
#[repr(C)] pub struct DDCA_Display_Info_List { pub ct: c_int, pub info: [DDCA_Display_Info; 0] }
#[repr(C)] pub struct DDCA_Non_Table_Vcp_Value { pub mh: u8, pub ml: u8, pub sh: u8, pub sl: u8 }
// max = mh << 8 | ml, current = sh << 8 | sl

#[link(name = "ddcutil")]
unsafe extern "C" {
    pub fn ddca_ddcutil_version_string() -> *const c_char;
    pub fn ddca_init2(libopts: *const c_char, syslog_level: DDCA_Syslog_Level,
                      opts: DDCA_Init_Options, infomsg_loc: *mut *mut *mut c_char) -> DDCA_Status;
    pub fn ddca_rc_name(status_code: DDCA_Status) -> *const c_char;   // "DDCRC_DISCONNECTED"
    pub fn ddca_rc_desc(status_code: DDCA_Status) -> *const c_char;
    pub fn ddca_enable_verify(onoff: bool) -> bool;                    // per thread
    pub fn ddca_is_verify_enabled() -> bool;
    pub fn ddca_get_display_info_list2(include_invalid_displays: bool,
                                       dlist_loc: *mut *mut DDCA_Display_Info_List) -> DDCA_Status;
    pub fn ddca_free_display_info_list(dlist: *mut DDCA_Display_Info_List);
    pub fn ddca_get_display_info2(dref: DDCA_Display_Ref,
                                  dinfo_loc: *mut *mut DDCA_Display_Info2) -> DDCA_Status;
    pub fn ddca_free_display_info2(info_rec: *mut DDCA_Display_Info2);
    pub fn ddca_validate_display_ref(dref: DDCA_Display_Ref, require_not_asleep: bool) -> DDCA_Status;
    pub fn ddca_redetect_displays() -> DDCA_Status;
    pub fn ddca_open_display2(dref: DDCA_Display_Ref, wait: bool,
                              dh_loc: *mut DDCA_Display_Handle) -> DDCA_Status;
    pub fn ddca_close_display(dh: DDCA_Display_Handle) -> DDCA_Status;
    pub fn ddca_get_non_table_vcp_value(dh: DDCA_Display_Handle, feature_code: u8,
                                        valrec: *mut DDCA_Non_Table_Vcp_Value) -> DDCA_Status;
    pub fn ddca_set_non_table_vcp_value(dh: DDCA_Display_Handle, feature_code: u8,
                                        hi_byte: u8, lo_byte: u8) -> DDCA_Status;
}
```

Beyond the plan's list, the spike needed `ddca_get_display_info2` /
`ddca_free_display_info2` (the DRM connector is only in
`DDCA_Display_Info2`) and used `ddca_validate_display_ref` and
`ddca_rc_desc`. The info list gives a `dref` per display; the list and each
`DDCA_Display_Info2` are freed with their own free calls.

### Displays found

| Field                          | `/dev/i2c-8`                    | `/dev/i2c-9`                    |
| ------------------------------ | ------------------------------- | ------------------------------- |
| `dispno`                       | 1                               | 2                               |
| mfg, model, serial             | `HKC`, `S2741LM`, `0000000000001` | same                          |
| product code, MCCS             | `0x2741`, 2.1                   | same                            |
| EDID (first 128 bytes)         | `00ffffffffffff0021634127…`     | **byte-identical**              |
| `drm_card_connector`           | `card1-DP-2`                    | **`card1-DP-2`**                |
| `drm_card_connector_found_by`  | 2 (by EDID)                     | 2 (by EDID)                     |
| `drm_connector_id`             | 1230 (`DP-2`)                   | 1230 (`DP-2`)                   |
| `ddca_validate_display_ref`    | `DDCRC_OK`                      | `DDCRC_OK`                      |
| brightness (`0x10`) current/max | 100 / 100                      | 40 / 100                        |
| Screen it belongs to           | `DP-2`                          | **`DP-3`**                      |

- **The connector is a guess by EDID, and wrong for `/dev/i2c-9`.** The
  NVIDIA driver doesn't link its I²C buses to DRM connectors in sysfs (no
  `ddc` link under `/sys/class/drm/card1-DP-*`), so libddcutil falls back
  to matching EDIDs, finds `DP-2` first for both, and says so in
  `drm_card_connector_found_by` (2). Nothing in libddcutil tells the two
  displays apart except the bus number.
- **Which bus is which screen**, from the standby runs below: with the
  `DP-3` monitor in standby, `/dev/i2c-9` disappears. Plan 01's check also
  changed `DP-3` and saw the change on `/dev/i2c-9`. So `/dev/i2c-8` is
  `DP-2` and `/dev/i2c-9` is `DP-3`, what the MVP's order rule gives.
- **A monitor with DDC/CI switched off in its menu** couldn't be tried:
  these monitors have no setting to turn DDC/CI off (owner, 2026-12-09).
  From the header, such a display stays in the list from
  `ddca_get_display_info_list2(true, …)` with `dispno` −1. Not checked.

### Timings

Means of three runs or more; the spread was under 1 ms unless noted.

| Phase                                         | Time               | Notes |
| --------------------------------------------- | ------------------ | ----- |
| `ddca_init2` (detects displays)               | **485 ms**         | 1095 ms on the first run after a monitor came back from standby (dynamic sleep re-learning); 340 ms with one monitor |
| `ddca_get_display_info_list2`                 | < 0.1 ms           | Detection is already done by init |
| `ddca_open_display2` / `ddca_close_display`   | < 0.1 ms           | |
| Read `0x10`                                   | **43 ms**          | 145 ms without dynamic sleep |
| `ddca_redetect_displays`                      | **440 ms**         | 1180 ms right after a monitor came back |
| Write `0x10`, verify on                       | **115 ms**         | Write, then a read |
| Write `0x10`, verify off                      | **71 ms**          | |
| 8 writes (4 per display), sequential, verify on | 919 ms           | |
| 8 writes, parallel (a thread per display), verify on | 566 ms      | 115–180 ms each; the threads slow each other a little |
| 8 writes, sequential, verify off              | 572 ms             | |
| 8 writes, parallel, verify off                | **307 ms**         | 71 ms each, the same as alone; first write 93 ms |
| A handle opened in one thread, written from another | 71 ms (verify off) | Works; no error |

For comparison, the plan's baseline `ddcutil -b 8 getvcp 10; ddcutil -b 9
getvcp 10` took 0.5 s. In process, the first start costs about the same
(init 485 ms detects the displays, as each `ddcutil` command does), but
after that a read is 43 ms and a write 71 ms, with no detection.

**Drag** (`spike drag 40 80`: a producer sends 40 values over 2 s, one
value every 50 ms; one thread per display with a one-slot mailbox writes
the newest value when free):

| Verify | Writes sent (per display) | Write time avg / max | Last write done after the last value |
| ------ | ------------------------- | -------------------- | ------------------------------------ |
| on     | 15 / 15                   | 144 / 180 ms         | 198–220 ms                           |
| off    | 29 / 28                   | 72 / 92 ms           | 82–132 ms                            |

No errors in any run. Both displays ended on the drag's last value (80)
before they were restored.

### Standby

With the monitors on these DisplayPort connectors, standby (power button)
is a **disconnect**: `/sys/class/drm/card1-DP-3/status` is `disconnected`,
and Plasma lists only `DP-2` (`kscreen-doctor -o`).

- **Detection with `DP-3` in standby:** one display listed
  (`/dev/i2c-8`), no invalid entry for the other; init 340 ms, redetect
  303 ms.
- **A handle kept open while its monitor goes to standby** (`spike soak 60`
  writes the current brightness to both displays every 0.5 s, verify off):
  - writes to `/dev/i2c-9` returned **`DDCRC_DISCONNECTED` after 306–342 ms**
    each, for as long as the monitor was off (30 writes over about 26 s);
  - writes to `/dev/i2c-8` were unaffected (71–86 ms, no errors);
  - when the monitor came back, the **same handle worked again** at once
    (first write 128 ms, then 122 ms); no reopen or redetect was needed.
    The slower writes (122 ms instead of 71) lasted until the process
    ended; the next run was back to 71 ms.
  - After the monitor came back, `ddca_redetect_displays` took 1180 ms and
    the next run's init 1091 ms; the run after that was back to 488 ms.
- Nothing crashed or hung, and no call took longer than 342 ms.

### Consequences

- **D-2.1 holds.** In process, a write takes 71 ms and a read 43 ms with no
  detection, against 0.5 s for two `ddcutil` commands.
- **D-2.2 holds,** with the call list above: four more calls than the
  plan named (`ddca_get_display_info2`, `ddca_free_display_info2`,
  `ddca_validate_display_ref`, and `ddca_rc_desc` for log messages).
  Plan 12's FFI is this list.
- **D-2.3 holds.** Two displays written from two threads at once don't
  crash or serialise: two monitors take the time of one (NF-1.3). Verify
  off makes a write 71 ms instead of 115, and doubles the writes during a
  drag; it is per thread, so each worker turns it off for itself. A handle
  can be used from a thread other than the one that opened it.
- **NF-1.2 holds.** An idle display's write starts at once and is done in
  71 ms; during a drag the last value is on the monitor 82–132 ms after the
  user's last move.
- **NF-1.4 needs init off the startup path.** `ddca_init2` itself detects
  displays (485 ms, up to 1.1 s after a monitor change), so it runs in the
  background detection job after the D-Bus name is taken, not in `main`.
  Plan 16's detection job already runs in the background; plan 12 now says
  init runs from the first `detect`, not before.
- **Init options (plan 12):**
  `ddca_init2("--enable-dynamic-sleep --syslog NEVER", DDCA_SYSLOG_NEVER,
  DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE, …)`. Without
  `--enable-dynamic-sleep`, disabling the config file makes every call
  2.5× slower. Plan 12's constraint now gives these options.
- **The reported connector can't be trusted when found by EDID (pairing,
  D-2.4).** libddcutil reports `DP-2` for both displays, by EDID; the
  MVP's connector rule already fails to settle it here (two claims). But
  with one of two identical monitors off, or with an identical monitor
  that doesn't answer DDC/CI and isn't found at all, the one remaining
  display would claim `DP-2` alone and rule 1 would pair it wrongly. Only a
  connector found **by bus number** (`drm_card_connector_found_by` = 1) is
  evidence; one found by EDID repeats what rule 2 checks. Plan 12 now sets
  `connector` only when found by bus number _(plan's call, for the owner's
  review)_, and the MVP's rule 1 says so.
- **Redetect invalidates every handle (plans 13, 16).** By the header,
  `ddca_redetect_displays` closes all open displays and frees every display
  ref. Workers must stop and close their handles before a redetect, and
  open new ones from the new list after it. Plan 16 now says so.
- **A monitor in standby is a removed screen (plan 16).** On this hardware,
  standby disconnects the monitor: Plasma removes the screen and
  libddcutil drops the display, so hotplug handles it, not a
  "software while off" fallback. A write that races the disconnect returns
  `DDCRC_DISCONNECTED` in about 0.3 s; a worker logs it and drops the value
  (the redetect that follows the screen's removal stops the worker anyway).
  Plan 16's review focus now says so.
- **DDC/CI switched off in a monitor's menu** couldn't be tried on these
  monitors. Plan 12's manual step for it is skipped on the owner's machine;
  `FakeDdc` covers the case in tests.
- **Both programs on one bus.** With Plasma's DDC/CI switch on, KWin also
  writes DDC/CI (section 1). libddcutil locks a bus across processes
  (`DDCRC_FLOCKED` exists for it), but `kwin_wayland` doesn't link
  libddcutil (`ldd`; PowerDevil does), so KWin's writes and Kuantum's aren't
  serialised. Nothing went wrong in these runs; the MVP's
  risk "Plasma and Kuantum both driving DDC/CI in SDR" covers it.

## 3. Plasma's desktop services

Checked 2026-12-09 with `gdbus` and `spikes/desktop` (plan 03), HDR on for
both monitors. Source references are to Plasma 6.8.4's tags.

### Brightness keys

`kglobalshortcutsrc` was backed up first. Every call goes to
`org.kde.kglobalaccel /kglobalaccel`, interface `org.kde.KGlobalAccel`. An
action ID is `as` `[component, action, component friendly name, action
friendly name]`; keys are `a(ai)`, one `(ai)` of four Qt key codes per
sequence (unused slots 0).

| Key                          | Qt key code              | `org_kde_powerdevil` action          |
| ---------------------------- | ------------------------ | ------------------------------------ |
| Monitor Brightness Up        | `16777394` (`0x010000b2`) | `Increase Screen Brightness`         |
| Monitor Brightness Down      | `16777395` (`0x010000b3`) | `Decrease Screen Brightness`         |
| Shift+Monitor Brightness Up  | `50331826` (`0x030000b2`) | `Increase Screen Brightness Small`   |
| Shift+Monitor Brightness Down | `50331827` (`0x030000b3`) | `Decrease Screen Brightness Small`   |

Shift is `0x02000000` added to the key code.

**Taking the keys**, in this order (Plasma's are cleared first; see
"Conflicts" below for why):

```sh
K='gdbus call --session -d org.kde.kglobalaccel -o /kglobalaccel -m org.kde.KGlobalAccel'
# 1. clear each of Plasma's four actions
$K.setForeignShortcutKeys "['org_kde_powerdevil','Increase Screen Brightness','','']" '@a(ai) []'
# 2. for each of our four actions
id="['org.hexmode.KuantumSpike','brightness-up','Kuantum Spike','brightness-up']"
$K.doRegister "$id"
$K.setShortcutKeys "$id" '[([16777394,0,0,0],)]' 2   # SetPresetShortcut: the default
$K.setShortcutKeys "$id" '[([16777394,0,0,0],)]' 4   # NoAutoloading: the active key
```

Each `setShortcutKeys` returned the key it was given. The file's
default field stayed `none` after the flag-2 call, so only the flag-4
call visibly matters. `kglobalshortcutsrc` then held

```ini
[org.hexmode.KuantumSpike]
_k_friendly_name=Kuantum Spike
brightness-down=Monitor Brightness Down,none,brightness-down
...
[org_kde_powerdevil]
Decrease Screen Brightness=none,Monitor Brightness Down,Decrease Screen Brightness
...
```

(active key, default key, friendly name): Plasma's actions keep their keys
as defaults, only the active key is `none`. What System Settings' Shortcuts
page does with "Defaults" while Kuantum holds the keys wasn't tried.

**Conflicts.** Tried afterwards: with Plasma still holding Monitor
Brightness Up, `doRegister` and `setShortcutKeys` (flags 2, then 4) for a
spike action returned the key, `shortcutKeys` for the spike action listed
it and `kglobalshortcutsrc` stored it, yet `actionList` for the key still
named Plasma's `Increase Screen Brightness`. KGlobalAccel doesn't refuse a
key that another action holds: it records the key for both and keeps
sending it to the action that had it first. A wrong order therefore fails
silently, with the keys still with Plasma. The spike action was
unregistered and the file was identical to the backup again.

**Pressing the keys (manual):** each of the four keys emitted
`globalShortcutPressed` and `globalShortcutReleased` (`s component, s
action, x timestamp`, timestamp 0) on `/component/org_hexmode_KuantumSpike`,
interface `org.kde.kglobalaccel.Component`, and Plasma's brightness didn't
change (both screens stayed at 10000, no indicator). No process had called
`doRegister` for the component in that session: KGlobalAccel emits the
signal for a registered component whether or not its owner is running, so
a stopped service silently swallows the keys.

**Giving them back:**

```sh
$K.unregister org.hexmode.KuantumSpike brightness-up      # → true, per action
$K.setForeignShortcutKeys "['org_kde_powerdevil','Increase Screen Brightness','','']" '[([16777394,0,0,0],)]'
```

Afterwards `kglobalshortcutsrc` was byte-identical to the backup (the
component's group removed, Plasma's keys back), `allComponents` no longer
listed the component, and the keys changed brightness through Plasma with
its indicator again (manual).

### Brightness indicator

`org.kde.plasmashell /org/kde/osdService`, interface `org.kde.osdService`:

```
screenBrightnessChanged(in i percent, in s displayId, in s displayLabel,
                        in i priority, in (iiii) screenRect)
brightnessChanged(in i percent)        # the old single-screen form
```

`screenRect` is `x, y, width, height` in the layout's logical coordinates
(`kscreen-doctor -o`'s geometry). Called for `DP-2` at 30
(`(2575,0,2560,1440)`, label `HKC S2741LM (DP-2)`) and then `DP-3` at 60
(`(0,0,2575,1449)`), both with priority 0, 0.3 s apart (manual): **one**
indicator appeared, on the screen with the mouse, with two rows, each with
its label and value. Calls for different `displayId`s add rows to the same
indicator rather than replacing it.

### The test widget

`spikes/desktop/plasmoid` (ID `org.hexmode.kuantumspike`) with
`spikes/desktop/service.py`, a session D-Bus service
`org.hexmode.KuantumSpike` at `/org/hexmode/KuantumSpike` with
`GetState() → s` (a 2162-character JSON), `SetFlag(b)`, a
`StateChanged(s)` signal every 5 s and on `SetFlag`, and a `Version`
property. `kglobalshortcutsrc` and `plasma-org.kde.plasma.desktop-appletsrc`
were backed up first.

**Shown in the tray by default.** Installed with `kpackagetool6 -t
Plasma/Applet -i` and `systemctl --user restart plasma-plasmashell`, the
icon appeared in the system tray itself, not under the overflow arrow,
with no change in System Tray settings (manual). Plasma appended
`org.hexmode.kuantumspike` to the tray's `knownItems` and `extraItems` and
created an applet for it. The metadata that does it: `KPlugin`
`EnabledByDefault` `true`, `X-Plasma-NotificationArea` `"true"`,
`X-Plasma-NotificationAreaCategory` `"Hardware"`.

**The QML D-Bus module** (`org.kde.plasma.workspace.dbus`, all from QML,
manual):

- `SessionBus.asyncCall({service, path, iface, member, arguments,
  signature}, resolve, reject)`: both callbacks get the
  `DBusPendingReply`, not the value; the result is `reply.value`, the
  error `reply.error.name` and `reply.error.message`.
  `GetState` brought the 2162 characters whole, in 123 ms from the click
  (the service already running).
- **`signature` is the whole argument list, as a struct**: `SetFlag(true)`
  needs `"signature": "(b)"`. With `"b"` the module encodes the argument
  *list* as one bool and sends no arguments at all; the service then fails
  with `TypeError: SetFlag() missing 1 required positional argument`
  (`components/dbus/dbusencoder.cpp`, `encode`;
  `dbuspendingreply.cpp:73-78`). An empty `signature` makes the module
  introspect the service first and take the signature from there
  (`dbuspendingreply.cpp:27-36`), one more round trip per call.
- `SignalWatcher` (with `service`, `path`, `iface`) calls a function
  named `dbus` + the signal's name on itself: `function
  dbusStateChanged(json)` received every `StateChanged`, 2162 characters
  each time (`dbussignalwatcher.cpp:170`).
- `Properties` (with `service`, `path`, `iface`) reads the interface's
  properties into `properties.<Name>`: `properties.Version` was
  `0.0.1-spike`.
- `DBusServiceWatcher` with `watchedService`: `registered` went `false`
  when the service was killed and `true` when it started again, and
  `StateChanged` updates resumed by themselves.

**The Configure window** (right-click → Configure, manual) listed the
pages **Test** (the widget's own, from `contents/config/config.qml`),
**Keyboard Shortcuts** and **About**; Plasma adds the last two to every
widget. Whether a widget can hide Keyboard Shortcuts wasn't checked. The test page's `Switch`
calls `SetFlag` directly and has no `cfg_` property: **OK** is always
enabled, **Apply** stays disabled whatever the switch does, and closing or
cancelling the window doesn't ask to save. So a page that saves through
D-Bus at once works with the standard window: nothing is lost, and the
buttons don't pretend there's something to apply. Reopening the window
reloads the page's QML, so a page's changes don't need a plasmashell
restart; `main.qml`'s do.

**D-Bus activation and stderr.** With the service stopped and
`~/.local/share/dbus-1/services/org.hexmode.KuantumSpike.service`

```ini
[D-BUS Service]
Name=org.hexmode.KuantumSpike
Exec=/usr/bin/python3 /home/aux/dev/kuantum/spikes/desktop/service.py
```

installed, the widget's `GetState` started the service and got its answer
(manual). The bus is `dbus-broker` 37; it started the service as the
transient systemd user unit `dbus-:1.2-org.hexmode.KuantumSpike@0.service`
(in `app.slice`), whose stderr is the journal: `journalctl --user -u
'dbus-:1.2-org.hexmode.KuantumSpike@0.service'` shows it, tagged with the
executable's name (`python3[193382]: spike service started`), so
`journalctl --user -t kuantum` will find the real service's lines. The
folder `~/.local/share/dbus-1/services` didn't exist before: the bus only
saw the new file after `ReloadConfig` (`busctl --user call
org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus
ReloadConfig`), so a development install that creates the folder has to
reload the bus.

**Undone:** the activated service stopped (`systemctl --user stop` its
unit), the service file and the folders created for it removed, the bus
reloaded (no `KuantumSpike` among `busctl --user list --activatable`), the
widget removed (`kpackagetool6 -t Plasma/Applet -r
org.hexmode.kuantumspike`), and the backed-up
`plasma-org.kde.plasma.desktop-appletsrc` put back with plasmashell
stopped, which removed the applet and the tray's `knownItems` and
`extraItems` entries. Read right after `kpackagetool6 -r`, the file still
held all three ("Tray default, from the source" has what the tray does on uninstall). After
plasmashell started again the file differed from the backup only in the
order of two desktop icons in `screenMapping` and
`itemsOnDisabledScreens`, which plasmashell rewrites on start.
`kglobalshortcutsrc` is still identical to its backup.

### Indicator, from the source

`plasma-workspace/shell/osd.cpp:44-74` keeps one entry per `displayId`
(the latest call wins) until the indicator hides (`osd.cpp:344`), and:

- one entry, on the only screen, whose `displayId` is that screen's
  connector name: a progress bar with no label;
- one entry otherwise: a progress bar with `displayLabel`;
- two or more: one text indicator, a line `label: N%` per entry, sorted by
  `priority`, lowest first.

`screenRect` is stored but not used (a TODO says "show one progress OSD on
each corresponding screen"); the indicator shows where Plasma shows every
indicator, on the active screen, as seen above. PowerDevil itself
sends `displayId` = its display ID, `priority` = the display's index in
its list, and an empty rect
(`powerdevil/daemon/powerdevilscreenbrightnessagent.cpp:206-215`).

### Laptop backlight

Plasma 6.8 splits the work between KWin and PowerDevil:

- **PowerDevil hands its backlight to KWin.** PowerDevil detects the
  sysfs backlight (`BacklightDetector`) and libddcutil displays, and
  registers each with KWin through the `kde_external_brightness_v1`
  protocol, saying whether it is internal and its maximum
  (`powerdevil/daemon/controllers/screenbrightnesscontroller.cpp:36-53,
  144-147`; `externalbrightnesscontrol.cpp:37-50`). KWin assigns the
  internal device to the internal output (`kwin/src/workspace.cpp:1561-1604`).
- **KWin decides, PowerDevil writes.** A change of the output's
  `brightness` (`kde_output_configuration_v2.set_brightness`, 0–10000,
  `kwin/src/wayland/outputmanagement_v2.cpp:411-418`) reaches
  `DrmOutput::updateBrightness`, which, in SDR, sends the device a
  requested raw value (`kwin/src/backends/drm/drm_output.cpp:710-727`);
  PowerDevil writes it to sysfs
  (`externalbrightnesscontrol.cpp:63-65`). So Kuantum's request for a
  laptop panel is the same `brightness` request as software brightness,
  as D-3.5 says; only the phrase "KWin drives the backlight itself" is
  loose.
- **The lowest value.** KWin maps brightness 0 to raw backlight **1**,
  not 0, on an internal panel ("some laptop screens turn off at
  brightness 0", `kwin/src/wayland/externalbrightness_v1.cpp:60-66`), after
  adding a small offset (`(0.04 + b) − 0.04`, `drm_output.cpp:724-726`).
  PowerDevil's own floor for a raw backlight is also 1
  (`backlightbrightness.cpp:193-200`), but its user-facing display is
  KWin's output, whose minimum is **0** of 10000
  (`kwinbrightness.cpp:163-171`), and the Brightness and Color widget's
  slider starts at 0 (`powerdevil/applets/brightness/PopupDialog.qml:81`).
  Brightness 0 on a laptop panel is therefore dim but lit, and Plasma's
  own widget allows it.
- **In HDR**, KWin sets an internal panel's backlight to full and applies
  brightness in software (`drm_output.cpp:692-697`, `451-453`).
- Not tried on hardware: the owner has no laptop.

### HDR Calibration ranges

`kscreen/hdrcalibrator/Main.qml` (the HDR Calibration tool):

| Control                                | Range        | Step | Lines       |
| -------------------------------------- | ------------ | ---- | ----------- |
| Peak brightness (slider and spin box)  | 100–2000 nits | 10   | `161-185`   |
| Normal brightness (slider and spin box) | 50 nits – the peak set on the first page | 10 | `339-361` |

- The rule between them: on leaving the peak page, normal is set to
  `min(peak, normal)` (`Main.qml:190`), and normal's slider can't go past
  peak. So normal ≤ peak.
- On opening, the tool sets peak to 2000 and brightness to 100% while
  calibrating, then puts the old peak back as the starting point
  (`Main.qml:28-44`); cancelling restores both old values
  (`Main.qml:54-59`).
- KWin's own check: it refuses a peak (or maximum average) override below
  **50** nits (`outputmanagement_v2.cpp:358-375`), and takes any normal
  ("SDR") brightness without a check (`outputmanagement_v2.cpp:312-319`).
- System Settings' Display page has no peak or normal control; the tool is
  the only place Plasma sets them.

### Tray default, from the source

`plasma-workspace/applets/systemtray/plasmoidregistry.cpp`:

- At start the tray registers every installed applet whose metadata has a
  non-empty `X-Plasma-NotificationAreaCategory` (`:50-52`, `:112-116`).
  One with `EnabledByDefault` that isn't yet in `knownItems` is added to
  `knownItems` and to `extraItems` (enabled) (`:125-133`). It is then
  shown in the tray, not hidden in the overflow, unless the applet's own
  status is Passive or the user hid it
  (`systemtraymodel.cpp:73-90`). This is what the test widget showed.
- Because the entry stays in `knownItems`, a user who removes the icon
  doesn't get it back at the next login.
- The tray also listens for `kpackagetool`'s `packageInstalled`,
  `packageUpdated` and `packageUninstalled` signals (`:28-48`); on
  uninstall it removes the plugin from `knownItems`, `extraItems`,
  `shownItems` and `hiddenItems` (`systemtraysettings.cpp:99-111`). An RPM
  install sends no such signal, so a system-wide install appears after the
  next plasmashell start (the next login).

### Consequences

- **D-3.3 holds.** The keys move and come back with the calls above,
  leaving `kglobalshortcutsrc` as it was. Order matters, because a key
  set while another action holds it is stored but never used: clear
  Plasma's actions before setting Kuantum's, and on give-back clear (or
  unregister) Kuantum's before setting Plasma's. After setting, the
  service can check the result with `actionList` for each key. Plan 25's
  constraints now give the key codes, the calls and that order.
- **The keys reach a stopped service's component and are lost.** Shortcut
  signals don't start a D-Bus service. The MVP's risk "Brightness keys
  after uninstalling or when the service is down" already covers it; the
  widget restarting the service (D-1.2) is what keeps the window short.
- **D-3.4 holds, with one indicator for all screens.** Plasma shows one
  indicator with a line per screen, on the active screen, not one per
  screen. Plan 24's constraints now say: `displayId` = output name,
  `displayLabel` = screen name, `priority` = the screen's position in the
  popup's order, `screenRect` = `(0, 0, 0, 0)` (Plasma ignores it), all
  stepped screens in one burst so they share the indicator.
- **D-3.5 holds; its wording changes.** Proposed: "A laptop panel's
  backlight is driven through Plasma's brightness for that screen (D-3.1),
  the same request as software brightness: in Plasma 6.8 KWin decides the
  backlight value and PowerDevil writes it (checked from Plasma's source,
  technical checks § 3; untested on hardware, owner decision 2026-12-09)."
  Done in this pull request.
- **No backlight floor is needed (MVP area 1, plans 06 and 15).** The
  lowest value Plasma's own widget allows is brightness 0, and KWin keeps
  the panel lit at 0 (raw 1). The MVP rule now reads: "A laptop panel's
  level 0 sends Plasma's brightness 0, the lowest Plasma's own widget
  allows; KWin keeps the panel lit at it." REQ-MON-004.5 becomes that
  criterion, and plan 15 drops `BACKLIGHT_FLOOR_PERCENT`: level 0 on
  `eDP-1` → `Brightness(0)` _(plan's call, for the owner's review)_.
- **HDR ranges (plans 06, 11, 21).** HDR peak brightness 100–2000 nits,
  HDR normal brightness 50 nits up to the screen's peak, both in steps of
  10, as the HDR Calibration tool. The peak a normal value is checked
  against is the screen's peak override, or the peak it reports when there
  is none, and a screen that reports a peak above 2000 is still held to
  2000, as the tool does _(plan's call, for the owner's review)_. Plan 11
  refuses values outside these ranges and a normal above the peak; plan
  21's sliders use them.
- **D-1.2 holds,** and **NF-2.1 holds**: the activated service's stderr is
  in the user's journal, under the unit
  `dbus-:1.2-org.hexmode.Kuantum@0.service` and the identifier `kuantum`;
  the README's command is `journalctl --user -t kuantum`.
- **D-1.4 holds,** with two rules for the widget (plan 18): callbacks
  read `reply.value` and `reply.error`; every call with arguments gives
  its `signature` as a struct of all of them (`"(si)"` for `SetLevel(s,
  i)`), never empty (that costs an introspection per call). A 2 KB state
  and its signal pass whole.
- **Development install (plan 18).** If `scripts/dev-install.sh` creates
  `~/.local/share/dbus-1/services`, it then calls the bus's
  `ReloadConfig`, or activation doesn't find the file; the dev uninstall
  reloads it too. The RPM installs into `/usr/share/dbus-1/services`,
  which the bus already watches.
- **Shown in the tray by default (MVP area 5).** Plasma shows a
  third-party tray widget with `EnabledByDefault`, so the README needs no
  step to enable it, only one for bringing it back if removed (System Tray
  settings → Entries). The MVP's packaging point and README list now say
  so. The widget must not set a Passive status while it works, or it moves
  to the overflow.
- **The Configure window (MVP area 4, plan 27).** Pages that save through
  D-Bus work: Apply stays disabled, OK just closes, nothing asks to save,
  as plan 27 already assumes. Plasma adds **Keyboard Shortcuts** (the
  widget's own activation shortcut) and **About** to every widget, so the
  Configure Kuantum window shows Monitors, KDE Integration, Keyboard
  Shortcuts and About. The glossary's list of pages is Kuantum's own and
  stays.
