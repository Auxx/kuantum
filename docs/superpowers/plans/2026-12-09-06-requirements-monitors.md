# Requirements: Screens and DDC/CI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plan 06 of [the MVP index](2026-12-09-00-mvp-roadmap.md): write
`docs/requirements/monitors.md` for MVP area 1, plus the difference mode and
the service's D-Bus interface, which every later area builds on.

**Architecture:** Docs only, in the shape plan 04 set. Two moves _(plan's
call)_: the **difference mode** moves from area 3 to this file
(REQ-MON-005), because the All monitors slider (area 2) needs it before keys
exist (area 3); and the **service interface** sketched in
`docs/architecture/overview.md` becomes REQ-MON-008, so plans 15 on cite
fixed names. The MVP and overview are updated to point here.

**Tech Stack:** Markdown.

**Spec:** `docs/product/mvp.md` "In scope" § 1 and § 3 "Difference mode";
`docs/architecture/overview.md` "Interfaces"; D-2.x, D-3.1, D-3.5;
`docs/prototype/technical-checks.md` (units, ranges, connector facts).

## Global Constraints

- The shared constraints of [the index](2026-12-09-00-mvp-roadmap.md) apply.
- The shape of `docs/requirements/releases.md` (plan 04).
- Every MVP point of area 1 and of area 3's "Difference mode" lands in
  exactly one requirement. The HDR peak and normal ranges come from report
  section 3 (plan 03), written as numbers.
- Units in the interface: levels and software brightness 0–100 integers;
  HDR peak and normal in whole nits.

## Review Focus

- **The owner's two identical monitors** → REQ-MON-003 has a criterion
  with their exact case (connector `DP-2` reported twice, equal EDIDs →
  order pairs `DP-2`↔bus 8, `DP-3`↔bus 9).
- **One monitor with DDC/CI off** → a criterion that its still-found
  display blocks a connector match.
- **A laptop backlight at level 0** → a criterion that it sends Plasma's
  brightness 0, which KWin keeps lit (report section 3: no floor).
- **Keep the gap at the ends** → criteria for clamping and for a drag
  returning to its start.
- **A refused request** (bad range, unknown screen) → REQ-MON-008 criterion
  that it returns a D-Bus error and changes nothing.

---

### Task 1: The requirement file

**Files:**

- Create: `docs/requirements/monitors.md`
- Modify: `docs/requirements/README.md`, `docs/product/glossary.md`,
  `docs/product/mvp.md`, `docs/architecture/overview.md`

**Interfaces:**

- Produces the IDs below. Code plans cite these criteria by number; keep the
  numbering, or update the plans that cite a changed one in this pull
  request.

| ID          | Title                        | Criteria the code plans cite                                                                                                                                             |
| ----------- | ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| REQ-MON-001 | Screens                      | .1 every enabled screen with its values; .2 changes followed; .3 a laptop panel is never DDC/CI                                                                          |
| REQ-MON-002 | DDC/CI detection             | .1 libddcutil in-process; .2 at start and on screen added/removed; .3 usable = answers `0x10`; .4 in the background, screens "detecting"; .5 no permission → software, logged |
| REQ-MON-003 | Pairing                      | .1 user choice first; .2 remembered automatic next; .3 connector, claims over all displays found; .4 unique EDID; .5 order; .6 leftover screen is software; .7 logged with rule; .8 memory kept while bus and EDID found |
| REQ-MON-004 | Main slider and levels       | .1 kind: `ddcci`, `backlight`, `software`; .2 level 0 → minimum, 100 → maximum, even, rounded; .3 percent of the screen's maximum, default 0–100; .4 out-of-range shown as 0/100; .5 backlight level 0 → brightness 0 |
| REQ-MON-005 | Difference mode              | .1 Keep the gap step; .2 clamped, gap not remembered; .3 Match the dimmest step; .4 levels compared; .5 All monitors shows average / lowest; .6 Keep-the-gap drag from start levels; .7 Match drag sets all |
| REQ-MON-006 | Speed and failures           | .1 a worker per display, kept open; .2 latest value wins; .3 no verify, read at detection and refresh; .4 one retry, then a warning until a write succeeds; .5 one display never blocks another |
| REQ-MON-007 | Plasma's per-screen controls | .1 software, HDR peak, HDR normal, HDR on/off read and written through Plasma; .2 the HDR ranges; .3 a control Plasma doesn't offer is absent; .4 peak below normal lowers normal |
| REQ-MON-008 | Service interface            | .1 bus name, path, interface; .2 `Version`, `InterfaceVersion`; .3 `GetState`, `StateChanged`, the document's fields; .4 the requests; .5 a refused request is an error and changes nothing |

- [ ] **Step 1: Write `docs/requirements/monitors.md`** with the eight
      requirements. REQ-MON-008 lists every request with its D-Bus
      signature, including those later plans implement: `SetLevel(s output,
      i level)`, `BeginAllDrag()`, `SetAllLevel(i level)`, `Refresh()`,
      `SetSoftwareBrightness(s, i)`, `SetHdrPeak(s, i)`, `SetHdrNormal(s, i)`,
      `SetHdr(s, b)`, `Step(i delta)`, `SetName(s, s)`, `SetRange(s, i, i)`,
      `SetPairing(s output, s display)` (`""` = none, `"auto"` = forget the
      user's choice), `Identify(s)`, `SetDifferenceMode(s)` (`keep-gap` /
      `match-dimmest`), `SetPlasmaDdcCi(b)`, `SetOwnKeys(b)`; and the state
      document's fields (overview's outline, made exact, plus `allLevel`: the
      All monitors level REQ-MON-005.5 defines, computed by the service so
      the widget holds no logic).
- [ ] **Step 2: Move the difference mode**: MVP § 3 keeps keys and
      scrolling and says "Difference mode: see REQ-MON-005"; the glossary's
      **Difference mode** cites REQ-MON.
- [ ] **Step 3: Point the overview** "Interfaces" section at REQ-MON-008
      as the source of truth, keeping only the outline.
- [ ] **Step 4: Self-check** as plan 04 step 3.
- [ ] **Step 5: Update the status**: README row "Draft"; MVP "1. Screens
      and DDC/CI" row **In progress**, note "Requirements written".
- [ ] **Step 6: Commit** — `docs: requirements for screens and DDC/CI`; set
      this plan's row to **Done**. The owner reviews before plans 07 and 08
      start.
