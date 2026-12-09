I want to create a "tray icon" application for KDE (is it called Plasmoid?) to
control monitor brightness using Rust language.

The built-in brightness control tray icon is very limited and also does not
support DDC/CI for HDR monitors.

I want you to populate project documentation during branstorming in a similar
way to my Kinoteka project. Its documentation can be found in
`../kinoteka/docs`, use it as an example. I already updated `CLAUDE.md` to the
same
format.

The application should be called `Kuantum` and this is my rough idea:

- Kuantum starts automatically on user login and its icon appears in KDE tray.
  What is correct terminology here? I'm using MS Windows terminology so far.
- When the user clicks on the tray icon an overlay should appear which should
  contain:
    - A small toolbar on top with "Advanced" mode toggle set to `false` by
      default and a button to open Kuantum settings.
    - One brightness slider which controls all monitors at once through DDC/CI
      when "Advanced" mode is disabled.
    - A list of brightness sliders, one per monitor, when "Advanced" mode is
      enabled. There should also be an "Expand" button next to each slider,
      which turns a single slider into "Expanded mode".
- If a user clicks on "Expand" button, then the brightness slider next to the
  button should be replaced by:
    - DDC/CI brightness slider.
    - Software brightness slider as is done in KDE right now.
    - Peak HDR brightness slider if HDR is enabled for that monitor (that should
      change peak brightness as is done in HDR Calibration tool).
    - Normal HDR brightness slider if HDR is enabled for that monitor (that
      should change normal brightness as is done in HDR Calibration tool).
    - HDR check box which toggles HDR/SDR if a monitor supports HDR.
- If a user clicks on "Settings" button then the dialog should open. It should
  have two sections for now:
    - Monitors - shows a list of monitors and two inputs for each monitor:
      minimum and maximum DDC/CI brightness levels. DDC/CI sliders in the
      overlay should go from 0 to 100 and recalculate brightness send to
      monitors based on minimum and maximum values. Minimum input should be less
      than maximum and not less than zero. Maximum should not be more than 100.
    - About - shows about the app screen.