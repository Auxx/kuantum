# Advanced Mode Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 20 of [the MVP index](2026-12-09-00-mvp-roadmap.md): with
Advanced on, one row per screen with its name, tag, Expand button and main
slider.

**Architecture:** `ScreenRow.qml` per entry of `state.screens`, in a
`Repeater` inside a `ScrollView` (REQ-POP-005.5). Expand toggles the output
name in `Plasmoid.configuration.expanded`; this plan only switches the
button's icon and keeps the main slider; plan 21 swaps in the expanded
controls.

**Tech Stack:** QML, Plasma Components 3, Kirigami.

**Spec:** REQ-POP-003, REQ-POP-004 (.5, remembering), REQ-POP-005 (.4, .5),
REQ-POP-007 (.4, .5).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Texts and tags are REQ-POP-003's. Row order is the document's.
- The main slider sends `SetLevel(output, level)` on each move.
- `detecting` → slider disabled, **Looking for DDC/CI…** under the name;
  `warning` → a `dialog-warning` icon with the warning text next to the
  name (REQ-POP-007.4, .5). In Simple mode, the same note and one warning
  line per screen (**<name>: Not responding over DDC/CI**) show under the
  All monitors slider (REQ-POP-007.4, .5). A `detecting` screen has no tag
  (AC-POP-003.3).
- An output name in `expanded` that isn't connected stays in the list (so it
  is expanded again when it comes back).
- Slider `Accessible.name`: "<screen name>, brightness" (NF-6.1).

## Review Focus

- **A screen renamed** (plan 27) updates its row without losing expansion →
  expansion is keyed by output, not name.
- **Screens appearing and disappearing** (hotplug) → rows follow without
  reopening → manual step.
- **Four screens** → the popup scrolls → manual check with a fake? Not
  possible on the owner's machine; checked by reading the `ScrollView`'s
  maximum height binding in review.
- **Scrolling the wheel over a row's slider** moves only that slider, and
  over the list (not a slider) scrolls the list → manual step.

---

### Task 1: Screen rows

**Files:**

- Create: `widget/contents/ui/ScreenRow.qml`
- Modify: `widget/contents/ui/FullRepresentation.qml`, `docs/product/mvp.md`

**Interfaces:**

- Consumes: `LevelSlider` (19), `ServiceClient` (18).
- Produces: `ScreenRow { property var screen; property bool expanded; signal
  toggleExpanded() }`; plan 21 fills the expanded part inside it.

- [ ] **Step 1: Write `ScreenRow`** and the list in `FullRepresentation`
      when `advanced` is true.
- [ ] **Step 2: Lint.**
- [ ] **Step 3: Check (manual)** after `scripts/dev-install.sh`: Advanced
      on → two rows "HKC S2741LM (DP-2)" and "… (DP-3)", tag **DDC/CI**,
      each slider moves only its monitor; Expand toggles its icon and is
      remembered after reopening; power one monitor off and on → its row
      shows **Looking for DDC/CI…** then works; wheel over a slider moves it
      by one step, elsewhere scrolls.
- [ ] **Step 4: Check and commit** — as in the index's "Verifying"; MVP
      note adds "Advanced mode"; set this plan's row to **Done**; commit
      `feat: per-screen rows in Advanced mode`.
