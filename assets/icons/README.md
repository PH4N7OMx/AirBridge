# AirBridge icon

The editable source is the Tide Opal frame in `AirBridge.figcraft`.
Export the full transparent frame at 1024 × 1024 as `AirBridge.png` for the
receiver window. Export the same frame at 16, 20, 24, 32, 40, 48, 64, 128 and
256 px and package those PNGs into `AirBridge.ico` for the Windows executable
and tray icon.

For `AirBridge-landing.png`, temporarily set the Porcelain layer radius to
zero and export the frame at 256 × 256. Restore the 230.4 px radius before
saving the design. The landing screen draws the rounded corners and shadow.
Rebuild with `source/build.ps1` to embed all three assets.

The artwork uses no Apple logo or SF Symbols. The app's GPL-3.0-or-later license applies
to this project asset. Geist font licensing is separate in `../fonts/`.
