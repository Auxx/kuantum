# Settings Store Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 09 of [the MVP index](2026-12-09-00-mvp-roadmap.md): read and
write `config.toml`: per-screen names, ranges and pairing memory, the
difference mode and the two KDE Integration settings.

**Architecture:** A module, `settings`, with plain data types and a
load/save pair over a folder path. No caching, no watching: the engine
(plan 15) holds the loaded `Settings` and calls `save` after each change.

**Tech Stack:** `serde`, `toml` 0.8, `tempfile` (dev).

**Spec:** `docs/architecture/overview.md` "Settings file"; NF-3.3, NF-3.4;
REQ-MON-003 (.8, memory), REQ-MON-004 (.3, default range).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Folder: `KUANTUM_CONFIG_DIR` if set, else `$XDG_CONFIG_HOME/kuantum`, else
  `$HOME/.config/kuantum`. File: `config.toml`.
- Defaults: `difference_mode = "keep-gap"`, `own_keys = true`, no saved
  Plasma keys, no screens.
- A missing file is the defaults, silently. A file that can't be read or
  parsed is renamed to `config.toml.broken` (replacing an older one), a
  warning is logged, and the defaults are used.
- A screen entry whose range is invalid keeps its name and pairing and gets
  the default range, with a warning.
  `Range`'s own `Deserialize` refuses an invalid range (plan 08), which
  would fail the whole file: read a screen's range as plain `min`/`max`
  numbers and pass them to `Range::new`, so only that screen falls back.
- Saving writes `config.toml.tmp` in the same folder, then renames it over
  `config.toml`; the folder is created if missing.

## Review Focus

- **A hand-edited file with a typo** → `config.toml.broken`, defaults, the
  service still starts → test `ac_nf_3_3_broken_file_is_set_aside`.
- **Screen names with quotes, dots or non-ASCII** (`"Left \"main\""`,
  `Левый`) → round-trip test `odd_names_round_trip`.
- **Output names as TOML keys** (`DP-2`, `HDMI-A-1`) → round-trip test.
- **Unknown keys from a newer version** are ignored, not fatal → test
  `unknown_keys_ignored`.
- **Saving into a missing folder** → created → test
  `save_creates_folder`.

---

### Task 1: Types and round trip

**Files:**

- Create: `src/settings.rs`
- Modify: `Cargo.toml`, `src/lib.rs`

**Interfaces:**

- Consumes: `levels::{Range, DifferenceMode}` (plan 08).
- Produces:

```rust
pub struct Settings {
    pub difference_mode: DifferenceMode,
    pub own_keys: bool,
    pub saved_plasma_keys: Option<BTreeMap<String, Vec<i32>>>, // action id → Qt key codes (plan 25)
    pub screens: BTreeMap<String, ScreenSettings>,             // by output name
}
pub struct ScreenSettings {
    pub name: Option<String>,
    pub range: Range,
    pub pairing: Option<PairingMemory>,
}
pub enum PairingMemory {
    Display { bus: u32, edid_hash: String, by_user: bool },
    NoDisplay, // the user chose "None (software brightness)"
}
```

  All `Clone, Debug, PartialEq, Default` where it makes sense, serde with
  `kebab-case` field names; `PairingMemory` tagged `kind = "display" |
  "none"`.

- [ ] **Step 1: Write the failing tests**: `defaults_are_as_specified`;
      `full_settings_round_trip` (two screens `DP-2` "Left" 10–80 with
      `Display { bus: 8, edid_hash: "abc", by_user: true }`, `DP-3` with
      `NoDisplay`; Match the dimmest; own_keys false; saved keys for two
      actions → to TOML string → back → equal); `odd_names_round_trip`;
      `unknown_keys_ignored`.
- [ ] **Step 2: Run them and see them fail** — `cargo test settings`.
- [ ] **Step 3: Implement** the types and `Settings::to_toml(&self) ->
      String`, `Settings::from_toml(text: &str) -> Result<(Settings,
      Vec<String>), toml::de::Error>` (the `Vec` holds warnings, e.g. an
      invalid range for `DP-2`).
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: settings types`

---

### Task 2: Load and save

**Files:**

- Modify: `src/settings.rs`, `docs/product/mvp.md`

**Interfaces:**

- Produces: `settings::config_dir() -> PathBuf`; `settings::load(dir: &Path)
  -> Settings` (logs warnings itself); `settings::save(dir: &Path, settings:
  &Settings) -> std::io::Result<()>`.

- [ ] **Step 1: Write the failing tests** (each in a `tempfile::TempDir`):
      `missing_file_is_defaults`; `ac_nf_3_3_broken_file_is_set_aside` (file
      `difference_mode = [` → defaults, `config.toml.broken` holds the old
      text, `config.toml` gone); `invalid_range_falls_back` (`min = 80, max =
      10` → default range, name kept); `ac_nf_3_4_save_then_load`;
      `save_creates_folder`; `save_leaves_no_tmp_file`;
      `config_dir_honours_env` (with `KUANTUM_CONFIG_DIR` set; run the env
      tests serially with a mutex, since env is process-wide).
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Check and commit** — as in the index's "Verifying"; MVP
      note adds "settings store"; set this plan's row to **Done**; commit
      `feat: settings file`.
