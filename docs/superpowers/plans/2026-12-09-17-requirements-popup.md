# Requirements: Popup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 17 of [the MVP index](2026-12-09-00-mvp-roadmap.md): write
`docs/requirements/popup.md` for MVP area 2.

**Architecture:** Docs only, in the shape plan 04 set. The MVP's mockup moves
into the requirement file with the texts of every label, tooltip and
message, so plans 18–22 copy them exactly.

**Tech Stack:** Markdown.

**Spec:** `docs/product/mvp.md` "In scope" § 2 and its mockup;
REQ-MON-005, REQ-MON-008.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- The shape of `docs/requirements/releases.md` (plan 04).
- Every MVP point of area 2 lands in exactly one requirement. Every UI text
  is written once, in this file, in bold, as the widget shows it.

## Review Focus

- **The service not running** at login, or crashing later → REQ-POP-007
  criteria for both, and for recovery without reopening the popup.
- **A version mismatch** after `dnf upgrade` before re-login → its message
  text, with both versions.
- **A screen still detecting** → its slider disabled, a note shown.
- **A drag while new state arrives** → the dragged slider doesn't jump.
- **Many screens** (four) → the popup scrolls rather than growing past the
  screen _(plan's call; MVP doesn't say)_.

---

### Task 1: The requirement file

**Files:**

- Create: `docs/requirements/popup.md`
- Modify: `docs/requirements/README.md`, `docs/product/glossary.md`,
  `docs/product/mvp.md`

**Interfaces:**

- Produces the IDs below; plans 18–22 and 27 cite these criteria.

| ID          | Title          | Criteria the code plans cite                                                                                                                       |
| ----------- | -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| REQ-POP-001 | Toolbar        | .1 **Advanced** switch left, **Settings** button right; .2 Settings opens the Configure Kuantum window; .3 Advanced off by default and remembered  |
| REQ-POP-002 | Simple mode    | .1 one **All monitors** slider, icon and number; .2 shows `allLevel`; .3 a drag starts with `BeginAllDrag` and sends `SetAllLevel`; .4 after release shows the real level |
| REQ-POP-003 | Advanced mode  | .1 one row per screen in output order; .2 name, tag, **Expand**, main slider and level; .3 tag texts **DDC/CI**, **Backlight**, **Software**      |
| REQ-POP-004 | Expanded view  | .1 the controls and their order; .2 units (levels, percent, nits); .3 HDR sliders only with HDR on; .4 **HDR** checkbox only when supported, applied at once; .5 several expanded, remembered; .6 the "Plasma applies this over DDC/CI" note |
| REQ-POP-005 | Live values    | .1 values sent while dragging; .2 changes from elsewhere shown; .3 a dragged slider doesn't jump; .4 scrolling over a slider moves only it; .5 many screens scroll |
| REQ-POP-006 | Tooltip        | .1 **Kuantum** and one line per screen, `<name>: <level>`                                                                                         |
| REQ-POP-007 | Service states | .1 **Kuantum's service isn't running**, recovering by itself; .2 version mismatch message with both versions; .3 **No screens found**; .4 detecting: slider disabled, **Looking for DDC/CI…**; .5 a warning on the row |

- [ ] **Step 1: Write `docs/requirements/popup.md`** with the seven
      requirements, the mockup from the MVP, and every text.
- [ ] **Step 2: Glossary**: add any term the file needs (e.g. **tag**, if
      used as a term).
- [ ] **Step 3: Self-check** as plan 04 step 3.
- [ ] **Step 4: Update the status**: README row "Draft"; MVP "2. Popup" row
      **In progress**, note "Requirements written".
- [ ] **Step 5: Commit** — `docs: requirements for the popup`; set this
      plan's row to **Done**. The owner reviews before plan 18 starts.
