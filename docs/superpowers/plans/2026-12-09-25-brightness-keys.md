# Brightness Keys Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 25 of [the MVP index](2026-12-09-00-mvp-roadmap.md): Kuantum
owns the brightness keys while **Brightness keys control Kuantum** is on,
and gives Plasma back its own keys when it's turned off.

**Architecture:** `src/keys/` has a pure planner and a wiring part.
`keys::plan_take` / `keys::plan_give_back` turn the current shortcut state
into a list of `ShortcutCall`s and the new saved keys; they're the logic
under test. `keys::kglobalaccel` implements `GlobalShortcuts` over
`org.kde.kglobalaccel` (the calls report § 3 recorded) and listens for
`globalShortcutPressed` on Kuantum's component, turning presses into
`EngineHandle::step`. A fake implements `GlobalShortcuts` for tests.

**Tech Stack:** Rust, zbus proxies.

**Spec:** REQ-IN-001, REQ-IN-002; D-3.3; `docs/prototype/technical-checks.md`
§ 3; settings `own_keys`, `saved_plasma_keys` (plan 09).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Kuantum's component: `org.hexmode.Kuantum`, friendly name `Kuantum`.
  Actions (unique id → friendly name, keys when taken, step):
  `increase-brightness` → "Increase Screen Brightness", `Monitor Brightness
  Up`, +5; `decrease-brightness` → "Decrease Screen Brightness", `Monitor
  Brightness Down`, −5; `increase-brightness-small` → "Increase Screen
  Brightness by 1%", `Shift+Monitor Brightness Up`, +1;
  `decrease-brightness-small` → "Decrease Screen Brightness by 1%",
  `Shift+Monitor Brightness Down`, −1. Key codes as report § 3 recorded
  (`16777394`, `16777395`, Shift adds `0x02000000`).
- Calls as report § 3 recorded: `doRegister`, then `setShortcutKeys` with
  flags 2 then 4 for Kuantum's actions; `setForeignShortcutKeys` for
  Plasma's. KGlobalAccel stores a key another action holds but keeps
  sending it to the first holder, so the side giving keys up is always
  cleared first: Plasma's before Kuantum's are set, Kuantum's before
  Plasma's are restored.
- Plasma's actions (component `org_kde_powerdevil`): `Increase Screen
  Brightness`, `Decrease Screen Brightness`, `Increase Screen Brightness
  Small`, `Decrease Screen Brightness Small`.
- **First start** means `config.toml` didn't exist when the engine started
  (checked before `settings::load`, which then writes it).
- **Take** (switch turned on, or first start): save
  Plasma's four actions' current keys in `saved_plasma_keys` (unless
  already saved), clear them, register Kuantum's actions and give them the
  keys above. **Give back** (switch turned off): set Plasma's actions to the
  saved keys (Plasma's defaults if none saved), clear Kuantum's keys,
  forget the saved keys. Settings are saved after each.
- At a later start with the switch on: register Kuantum's actions without
  changing any keys (REQ-IN-002.4, .5).
- D-Bus `SetOwnKeys(b)`: take or give back, store `own_keys`; the document's
  `ownKeys` follows. Calling it with the current value does nothing.

## Review Focus

- **Customised Plasma keys** (e.g. `Meta+F5`) are what comes back → test
  `ac_in_002_2_customised_keys_restored`.
- **Taking twice** doesn't overwrite the saved keys with empty ones → test
  `take_twice_keeps_saved`.
- **KGlobalAccel not reachable** → the switch's call fails with a readable
  error, nothing saved → test `kglobalaccel_down_changes_nothing`.
- **A press while a screen is detecting** → the others move (plan 24) →
  covered there.
- **Keys left dead** → Task 2's manual steps end with the keys back in
  Plasma's hands, and `kglobalshortcutsrc` backed up first.

---

### Task 1: The planner

**Files:**

- Create: `src/keys/mod.rs`, `src/keys/fake.rs`
- Modify: `src/lib.rs`

**Interfaces:**

- Produces:

```rust
pub struct ActionId { pub component: String, pub action: String }
pub enum ShortcutCall { Register(ActionId, String /* friendly */), SetKeys(ActionId, Vec<i32>), SetForeignKeys(ActionId, Vec<i32>) }
pub trait GlobalShortcuts: Send + Sync + 'static {
    fn keys(&self, id: &ActionId) -> Result<Vec<i32>, String>;
    fn apply(&self, calls: &[ShortcutCall]) -> Result<(), String>;
}
pub fn keys::plan_take(current_plasma: &BTreeMap<String, Vec<i32>>, saved: Option<&BTreeMap<String, Vec<i32>>>)
    -> (Vec<ShortcutCall>, BTreeMap<String, Vec<i32>> /* new saved */);
pub fn keys::plan_give_back(saved: Option<&BTreeMap<String, Vec<i32>>>) -> Vec<ShortcutCall>;
pub fn keys::plan_register() -> Vec<ShortcutCall>; // later starts
pub fn keys::step_for(action: &str) -> Option<i32>;
```

- [ ] **Step 1: Write the failing tests**: `ac_in_002_1_take_moves_keys`
      (Plasma's defaults → calls clear the four Plasma actions and set
      Kuantum's four; saved = the defaults);
      `take_twice_keeps_saved`; `ac_in_002_2_give_back_restores_saved`;
      `ac_in_002_2_customised_keys_restored` (`Meta+F5` saved → given back);
      `give_back_without_saved_uses_defaults`;
      `ac_in_002_4_later_start_only_registers` (no `SetKeys`);
      `ac_in_001_1_steps` (`step_for` → 5, −5, 1, −1; unknown → `None`).
- [ ] **Step 2: Run them and see them fail** — `cargo test keys`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit** — `feat: plan for taking the brightness keys`

---

### Task 2: KGlobalAccel and the switch

**Files:**

- Create: `src/keys/kglobalaccel.rs`
- Modify: `src/engine/mod.rs`, `src/engine/run.rs`, `src/dbus.rs`,
  `src/main.rs`, `README.md`, `docs/product/mvp.md`

**Interfaces:**

- Produces: `keys::kglobalaccel::KGlobalAccel::new(conn: zbus::Connection)
  -> KGlobalAccel` implementing `GlobalShortcuts`;
  `keys::kglobalaccel::listen(conn, engine: EngineHandle)` (a task);
  `EngineHandle::set_own_keys(&self, on: bool) -> Result<(), EngineError>`
  (`EngineError::Shortcuts(String)`); `engine::start` takes `Arc<dyn
  GlobalShortcuts>` as a new last parameter (after plan 24's indicator); D-Bus `SetOwnKeys(b)`.

- [ ] **Step 1: Write the failing tests** (engine with `FakeShortcuts`):
      `ac_in_002_3_first_start_takes` (no config file → take, `ownKeys`
      true, saved keys stored); `ac_in_002_4_later_start_registers_only`;
      `set_own_keys_off_gives_back`; `set_own_keys_same_value_noop`;
      `kglobalaccel_down_changes_nothing`.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement**, with `listen` calling `step(step_for(action))`.
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Check (manual)**, after backing up
      `~/.config/kglobalshortcutsrc`: remove `~/.config/kuantum/config.toml`,
      `scripts/dev-install.sh` → brightness keys move both monitors with the
      indicator, Shift for 1; System Settings → Shortcuts shows Kuantum's
      four actions with the keys and Plasma's without; `busctl … SetOwnKeys
      b false` → keys work through Plasma again; `true` → Kuantum again;
      end with `false`, then `true` as the owner prefers.
- [ ] **Step 6: README**: "Brightness keys": Kuantum takes them at first
      start, how to give them back (KDE Integration, plan 29), and to turn
      it off before uninstalling.
- [ ] **Step 7: Check and commit** — as in the index's "Verifying"; MVP
      "3. Keys and scrolling" row **Done**; set this plan's row to **Done**;
      commit `feat: brightness keys`.
