# Requirements: Keys and Scrolling Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 23 of [the MVP index](2026-12-09-00-mvp-roadmap.md): write
`docs/requirements/input.md` for MVP area 3 (without the difference mode,
which plan 06 moved to REQ-MON-005).

**Architecture:** Docs only, in the shape plan 04 set. Report § 3's facts
(KGlobalAccel calls, key codes, the indicator's signature) go in as the
behaviour to keep, not as implementation.

**Tech Stack:** Markdown.

**Spec:** `docs/product/mvp.md` "In scope" § 3; D-3.3, D-3.4;
`docs/prototype/technical-checks.md` § 3.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- The shape of `docs/requirements/releases.md` (plan 04).
- Every MVP point of area 3 (except the difference mode) lands in exactly
  one requirement.

## Review Focus

- **Keys dead after uninstalling** with the switch on → REQ-IN-002 says
  what the README must say (REQ-PKG-005 repeats it).
- **The user rebound Kuantum's actions** → the service never overwrites
  them on start → a criterion.
- **Plasma's keys were customised before Kuantum took them** → giving back
  restores the customised keys, not Plasma's defaults → a criterion.
- **The service started with the switch on but Plasma still holding the
  keys** (e.g. the user restored them in System Settings) → the service
  takes them again only when the switch is turned on, not at every start
  _(plan's call)_ → a criterion.
- **Indicator unavailable** → nothing shown, logged once.

---

### Task 1: The requirement file

**Files:**

- Create: `docs/requirements/input.md`
- Modify: `docs/requirements/README.md`, `docs/product/glossary.md`,
  `docs/product/mvp.md`

**Interfaces:**

- Produces the IDs below; plans 24, 25 and 29 cite them.

| ID         | Title                        | Criteria the code plans cite                                                                                                       |
| ---------- | ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| REQ-IN-001 | Brightness keys              | .1 Up/Down 5 levels, Shift 1; .2 work with the popup closed, on every screen, through the difference mode; .3 keyboard backlight keys untouched |
| REQ-IN-002 | Taking and giving back keys  | .1 switch on → keys moved from Plasma, Plasma's saved; .2 switch off → Plasma's saved keys back, Kuantum's cleared; .3 on by default, taken at first start; .4 never taken again at a later start; .5 Kuantum's actions rebindable and not overwritten |
| REQ-IN-003 | Scrolling on the tray icon   | .1 one notch 5 levels, Shift 1; .2 touchpad deltas add up to notches; .3 through the difference mode                               |
| REQ-IN-004 | Brightness indicator         | .1 each step shows Plasma's indicator with each screen's level on that screen; .2 a failure shows nothing and is logged once     |

- [ ] **Step 1: Write `docs/requirements/input.md`.**
- [ ] **Step 2: Glossary**: **Brightness keys** and **Brightness
      indicator** cite REQ-IN.
- [ ] **Step 3: Self-check** as plan 04 step 3.
- [ ] **Step 4: Update the status**: README row "Draft"; MVP "3. Keys and
      scrolling" row **In progress**, note "Requirements written".
- [ ] **Step 5: Commit** — `docs: requirements for keys and scrolling`; set
      this plan's row to **Done**. The owner reviews before plan 24 starts.
