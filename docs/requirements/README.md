# Requirements

> Status: **Approved** (owner, 2026-12-09)

The requirement files in this folder are the source of truth for the
product's behaviour: where a requirement and any other document disagree, the
requirement wins. Each file belongs to one area. Requirements are numbered
`REQ-<AREA>-NNN` and their acceptance criteria `AC-<AREA>-NNN.N`,
so that plans, tests and pull requests can cite them; a test that proves a
criterion starts its name with the criterion's ID (`ac_mon_002_1_...`). Points
that the [MVP](../product/mvp.md) marks _(My call.)_ keep that mark here: they
were not confirmed separately and can be revisited cheaply.

Each file is written as the first task of its area's step in the MVP's
[order of work](../product/mvp.md#order-of-work), from the points the MVP
lists for that area. Until then, the MVP is the source of truth for the
area.

| File                         | Area                                | IDs       | Status          |
| ---------------------------- | ----------------------------------- | --------- | --------------- |
| [monitors.md](monitors.md)   | Screens, DDC/CI and difference mode | `REQ-MON` | Draft           |
| [popup.md](popup.md)         | Popup                               | `REQ-POP` | Not written yet |
| [input.md](input.md)         | Keys and scrolling                  | `REQ-IN`  | Not written yet |
| [settings.md](settings.md)   | Settings                            | `REQ-SET` | Not written yet |
| [packages.md](packages.md)   | Packages                            | `REQ-PKG` | Not written yet |
| [releases.md](releases.md)   | CI and releases                     | `REQ-REL` | Draft           |
