# Requirements: Settings Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 26 of [the MVP index](2026-12-09-00-mvp-roadmap.md): write
`docs/requirements/settings.md` for MVP area 4.

**Architecture:** Docs only, in the shape plan 04 set. The Monitors page
sketch moves from the MVP into the file with every label, and report § 3's
finding about Plasma's Configure window (Apply button, About page) decides
the wording of REQ-SET-001.

**Tech Stack:** Markdown.

**Spec:** `docs/product/mvp.md` "In scope" § 4; REQ-MON-003, REQ-MON-004,
REQ-MON-005, REQ-IN-002; D-3.2; `docs/prototype/technical-checks.md` § 3.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- The shape of `docs/requirements/releases.md` (plan 04).
- Every MVP point of area 4 lands in exactly one requirement; every UI text
  written once, in bold.

## Review Focus

- **Typing "8" then "0" into Maximum** passes through 8 (below a minimum of
  10) → the field validates on commit (Enter or focus loss), not per key.
- **Renaming to whitespace** → treated as empty → default name.
- **Choosing a display already used by another screen** → swap, stated as a
  criterion with the owner's two monitors.
- **Identify while a drag or key press is running** → Identify wins for its
  2 s, then the latest level is restored _(plan's call)_.
- **Plasma's DDC/CI switch changed in System Settings** while the page is
  open → the page follows.

---

### Task 1: The requirement file

**Files:**

- Create: `docs/requirements/settings.md`
- Modify: `docs/requirements/README.md`, `docs/product/glossary.md`,
  `docs/product/mvp.md`

**Interfaces:**

- Produces the IDs below; plans 27–29 cite them.

| ID          | Title                      | Criteria the code plans cite                                                                                                    |
| ----------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| REQ-SET-001 | Configure Kuantum window   | .1 pages **Monitors**, **KDE Integration**, **About**; .2 changes apply at once; .3 invalid input rejected, field back to last valid on commit |
| REQ-SET-002 | Screens and Rename         | .1 one entry per connected screen, output order; .2 **Rename** in place, used everywhere; .3 empty or blank → default name     |
| REQ-SET-003 | Range                      | .1 **Minimum**/**Maximum** whole numbers, 0 ≤ min < max ≤ 100; .2 applied at once; .3 kept by output name                     |
| REQ-SET-004 | Connected through          | .1 shows the display; .2 another display or **None (software brightness)**; .3 a taken display swaps; .4 laptop shows **Backlight**; .5 kept |
| REQ-SET-005 | Identify                   | .1 blinks between minimum and maximum twice over about 2 s, then back; .2 also on screens without DDC/CI                       |
| REQ-SET-006 | Difference mode            | .1 **Keep the gap** (default) / **Match the dimmest**                                                                           |
| REQ-SET-007 | Plasma's DDC/CI switch     | .1 on by default, Plasma left alone; .2 off/on sets Plasma's switch on every screen that has it; .3 shows Plasma's state, follows it, on if any; .4 never changed by Kuantum itself; .5 the HDR note |
| REQ-SET-008 | Brightness keys switch     | .1 **Brightness keys control Kuantum**, on by default; .2 REQ-IN-002 on change                                                  |
| REQ-SET-009 | About                      | .1 Plasma's About page from the metadata: name, version, description, licence, author, website                                 |

- [ ] **Step 1: Write `docs/requirements/settings.md`.**
- [ ] **Step 2: Glossary**: terms cite REQ-SET where they now can
      (**Configure Kuantum window**, **Pairing**, **Identify**, **Range**).
- [ ] **Step 3: Self-check** as plan 04 step 3.
- [ ] **Step 4: Update the status**: README row "Draft"; MVP "4. Settings"
      row **In progress**, note "Requirements written".
- [ ] **Step 5: Commit** — `docs: requirements for settings`; set this
      plan's row to **Done**. The owner reviews before plan 27 starts.
