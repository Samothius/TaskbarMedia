# Screenshot sources (v2, real captures — 24 Dec 2026)

The three listing screenshots are real captures of the running app, composited onto
dark slides. No drawn mockups.

## Layout
- `slides/slide1.html` → `../01-mixer.png`   (volume mixer panel, 3.7.1: opacity row)
- `slides/slide2.html` → `../02-menu.png`    (right-click menu + pill)
- `slides/slide3.html` → `../03-visualizers.png` (4 pills, one per viz style)
- `slides/slide4.html` → `../04-tiny.png`    (footprint stats: ~3 MB RAM, 0 % CPU, < 1 MB app)

`q-mixer.png` (3.7.1+) is not a screen grab: it is rendered offscreen by the dev binary
`rust/src/bin/preview.exe` with the app's own renderer (3x supersample → 2x output), which
also lets the panel show representative volumes and the new "Panel opacity" row. App icons are
extracted from the installed apps (SHGetImageFactory, 64 px) into a temp dir and passed via
`TBM_ICON_DIR`; values are sample data. `q-pill.png`, `q-menu.png` and `q-viz-*.png` are still
real screen captures from the 3.7.0 run (pill/menu/visualizer rendering did not change).

Regenerate the mixer cut-out:
```bash
cd rust
TBM_ICON_DIR=<dir with spotify.png discord.png edge.png steam.png vlc.png> \
TBM_OP=0.86 TBM_SS=2 TBM_DOWN=2 TBM_PARTS=<out dir> ./target/release/preview.exe
cp <out dir>/panel_full.png ../store/Screenshots/source/q-mixer.png   # 704x878
```
Then re-render slide1/slide4 with the Chrome command below.
- `q-*.png` — RGBA cut-outs (flyout, menu, pills) extracted from screen captures,
  used by the HTML slides. `-v1.png` files next to these are the old drawn set.

## Re-render after editing a slide
```bash
CH="/c/Program Files/Google/Chrome/Application/chrome.exe"
"$CH" --headless=new --disable-gpu --user-data-dir="$TMPDIR/hprof" \
  --window-size=1920,1080 --force-device-scale-factor=1 \
  --screenshot="<this dir>/../01-mixer.png" "file:///$(cygpath -m "$PWD")/slides/slide1.html"
```
(run from this directory; slide2/3 and 02/03 analogously)

## Re-capture from the live app
`capture4.py` drives the real app via Win32 (FindWindow "TaskbarMediaPill" /
"TaskbarMediaFlyout" / "TaskbarMediaMenu", SendInput clicks), grabs screen regions
with PIL, and saves `d-*.png` next to this folder's parent scratch copy.
`process2.py` then cuts the flyout/menu/pill out as rounded RGBA patches
(`q-*.png`) — the wallpaper behind them is dropped, which is why the slides
stay clean.

Gotchas learned the hard way:
- The pill's 1-2 px outer border picks up a warm tint from the taskbar acrylic;
  `process2.py` output was additionally de-warmed (ring pass, R-B > 6 → blend to B).
- Move the cursor off the pill before capturing, or the pill shows the
  volume HUD ("spotify — Volume 15%") instead of the track title.
- The viz slot cycles styles on click; verify which style each captured frame
  actually shows before labelling (the cycle start is not stable across runs).
- ImageGrab bbox coordinates are absolute screen coords; crops on the returned
  image must be rebased to the bbox origin or you measure garbage.
