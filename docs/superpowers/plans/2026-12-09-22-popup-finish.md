# Popup Finish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 22 of [the MVP index](2026-12-09-00-mvp-roadmap.md): the tray
icon's tooltip, a fresh DDC/CI read each time the popup opens, and the
owner's check of the popup in daily use.

**Architecture:** `main.qml` sets `toolTipMainText` and `toolTipSubText`
from the state; on `expanded` becoming true it calls `Refresh` (NF-1.1: the
popup shows what it has at once; the read updates it). No service change.

**Tech Stack:** QML.

**Spec:** REQ-POP-006, REQ-POP-005 (.2); REQ-MON-006 (.3); NF-1.1.

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- Tooltip: main text **Kuantum**; sub text one line per screen
  `<name>: <level>` (`—` for an unknown level), in document order; when the
  popup shows a message instead (status not `ready`, or **No screens
  found**), that message's first line; while connecting, the title only
  (AC-POP-006.2). `Refresh` on open is AC-POP-005.7.
- `Refresh` is called at most once per opening.

## Review Focus

- **Brightness changed with the monitor's own buttons** → visible after
  reopening the popup → manual step.
- **Opening the popup while detecting** → `Refresh` is harmless (the engine
  ignores it for detecting screens) → manual step.
- **The tooltip with the service down** → the status message, not stale
  levels.

---

### Task 1: Tooltip, refresh and the owner's check

**Files:**

- Modify: `widget/contents/ui/main.qml`, `docs/product/mvp.md`

- [ ] **Step 1: Implement** the tooltip and the refresh on open.
- [ ] **Step 2: Lint.**
- [ ] **Step 3: Check (manual)**: hover → **Kuantum**, "Left: 30"-style
      lines (names are defaults until plan 27); change brightness with a
      monitor's buttons, reopen → the new level shows within a second;
      `pkill kuantum` → tooltip shows the status, then recovers.
- [ ] **Step 4: Owner checkpoint (manual, owner)**: a day of use with the
      development install, HDR on and off: simple and Advanced mode,
      expanded view, recovery after monitor power cycles. Problems go into
      a short list in the pull request; blocking ones are fixed here,
      others become plan rows in the index.
- [ ] **Step 5: Check and commit** — as in the index's "Verifying"; MVP
      "2. Popup" row **Done** (after the owner's check), note "Owner
      checked"; set this plan's row to **Done**; commit `feat: tooltip and
      refresh on open`.
