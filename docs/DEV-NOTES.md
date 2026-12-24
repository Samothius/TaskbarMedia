# Taskbar Media — development notes

Engineering notes, measurements, version history and Win32 pitfall log moved out of the README.
For the project overview see [../README.md](../README.md).

An EarTrumpet-style audio mixer + media controls that live **on** the Windows taskbar, docked
immediately left of the system tray icons.

**v3 is a native Rust/Win32 rewrite.** One 0.84 MB exe that idles at **~2.5 MB RAM** (Task Manager
"Memory") and **0 % CPU** instead of a 110 MB WPF/.NET process. The old WPF/WinForms version is
kept in `csharp/` (source at the repo root, binaries in `csharp/`).

**v3.7 (current)** — new app icon (gradient play badge from `assets/app-icon.svg`, tray icon now
taken from the exe's own icon resource), music-app priority (a playing Spotify & co. stays on the
pill while a video plays — right-click → *Prefer music apps*), pill stays visible while the Windows
Start menu is open, and near-instant return after alt-tabbing out of a fullscreen game (90 ms
visibility tick instead of the 700 ms docking tick). Details under *What's new in v3.7*.
**v3.6** — redesigned visualizers: 9 bands in a cyan→pink gradient, anti-aliased SDF
rendering with vertical gradients and glow, sub-pixel heights, LED-segment style replacing the old
blobby Dots, filled glow Wave. Details under *What's new in v3.6*.
**v3.5** — the pill no longer jumps to the second monitor: taskbar-missing states hold
instead of falling back to another monitor's taskbar, host monitor remembered by device name, drag
dead zone + re-dock only on the other taskbar strip. Details under *What's new in v3.5*.
**v3.4** — high-DPI support (PerMonitorV2), scale re-detected on drag.
**v3.3** — wheel-over-volume shortcut, centred panel, centred divider, 4 switchable
visualizer styles, embedded PerMonitor-V2 manifest, license notices.
**v3.2** — mixer panel, 3-band EQ, fixed-width pill, Inter font, original icon set, context-menu
z-order fix.

```
[🎨 ▁▄▇▅█▃▂  Lamb of God — The Killing Floor  ⏮ ▶ ⏭ │ 🔊] ^ …  TUR
                                                          └─ 8 px left of the tray
```

## What's new in v3.7

- **New logo** (`assets/app-icon.svg` → `app.ico`, sizes 16/20/24/32/40/48/64/128/256): dark
  squircle with a top sheen and a rounded play triangle in the pill's own cyan → azure → violet
  gradient, soft glow underneath, 2 px dark edge so it still reads on a light taskbar. Rendered by
  Inkscape, packed by `assets/build_app_icon.py` (stdlib only). The tray icon is no longer drawn by
  hand: `make_tray_icon()` pulls the exe's embedded icon with `ExtractIconExW` (the shell small
  icon = exact tray size at the current DPI), keeping the old drawn badge as a fallback.
- **Music apps win while they are playing.** `media.rs` used to follow only
  `GetCurrentSession()`. Now it walks `GetSessions()`: when *Prefer music apps* is on (default) a
  **playing** session whose app id contains a music-app token (`MusicApps` in settings; defaults:
  spotify, applemusic, zunemusic/itunes, musicbee, foobar2000, aimp, winamp, deezer, tidal, qobuz,
  amazonmusic, youtubemusic/ytmusic, soundcloud, plexamp) is selected instead of the system's
  current (video) session. Ties: the current session if it is music itself, otherwise the first
  playing music session. With no music playing, behaviour is unchanged. The chosen session is also
  what the transport buttons and the wheel-volume control drive. Right-click → *Prefer music apps*
  toggles it; persisted as `PreferMusicApps`.
- **Pill stays visible while the Start menu is open.** Windows 10 hosts Start inside the primary
  taskbar window and, while it is open, **drops `Shell_TrayWnd` from `EnumWindows`** even though the
  bar is still visible at the same rect with its tray. `taskbars()` now supplements the enumeration
  with `FindWindowW("Shell_TrayWnd")` when no primary bar came back, so `pick_bar` no longer sees
  "no taskbar" and hides the pill. (Measured with the pill visible: Start open → visible, closed →
  still docked at 2032,1044–2199,1076.)
- **Alt-tab out of a game in ~60 ms, not ~700 ms.** The fullscreen/visibility check only ran on the
  700 ms docking timer. Timer 3 (90 ms, previously unused) now runs `tick_fast()`: re-check
  `fullscreen_active`, on change sync visibility, and while hidden without a fullscreen app in the
  way re-run `sync_visibility` until the bar is back. Measured with a synthetic topmost fullscreen
  window: hidden 78 ms after it covers the monitor, visible 59 ms after it shrinks again. Idle CPU
  still reads 0.00 % over 6 s, memory unchanged.
- **Second monitor fallback + tray-only mode.** While a fullscreen app fills the pill's monitor,
  `active_bar()` returns `alt_bar()`: the taskbar on another monitor (the one not covered by the
  fullscreen window, found via `covered_monitor()`), so the pill stays reachable on the second
  screen. With no second monitor `alt_bar()` is `None`, the pill hides, and the tray icon is the
  way in: left click = volume mixer flyout, right click = context menu (previously both opened
  the menu). The mixer anchors under the **cursor** (`pick_bar(Some(cursor))`, centre = cursor.x)
  so a click on the main monitor's tray icon opens the panel on that monitor, not on whichever
  monitor the pill happens to be docked to. **The anchor is frozen at open time**
  (`flyout_anchor`, set in `show_flyout`): re-reading `cursor_pos()` in `redraw_mixer` made the
  panel chase the mouse on every hover/poll redraw ("it follows my cursor until I click").
  The user's chosen
  monitor setting is never overwritten by the fallback. All `pick_bar(None)` docking lookups were
  switched to `active_bar()`.
- **The pill cannot sit on the taskbar while Start is open — the taskbar leaves our z-band.**
  `TBM_DIAG` trace: with Start open over a fullscreen game, `fullscreen_active` was false and the
  pill was shown (`ownVis=true`) yet `WindowFromPoint` at its centre returned
  `Shell_TrayWnd:explorer`. `SetWindowPos(HWND_TOP/HWND_TOPMOST)` succeeded (no error, pill still
  `WS_EX_TOPMOST`) and still lost: from Windows 8 on, the taskbar/Start menu live in the shell
  z-order band `ZBID_IMMERSIVE_MOGO`, above the whole desktop band (normal + topmost). Only
  explorer (or a DLL injected into it / UIAccess) can set that band — no Store app can.
  **Tried and rejected (user, 24 Dec): riding above the bar looks wrong.** A `lifted` state put
  the pill just above the bar; the user disliked it and asked for the pill to stay behind the
  bar. Final behaviour: `zorder_guard` ignores `Shell_TrayWnd` as the covering window, so the pill
  stays docked behind the taskbar on its own monitor while Start is open (`lifted` state removed).
- **Pressing Win over a fullscreen game still hid the pill.** The Start-menu fix above covered
  the "no taskbar" half, but the fullscreen rule has a second half: the taskbar-buried probe
  (`WindowFromPoint` on the bar) still saw the *game* at the taskbar points while Start was in the
  foreground, so `fullscreen_active` stayed true and the pill never came back. Foreground during
  Start/Search is `Windows.UI.Core.CoreWindow` owned by `SearchApp` / `StartMenuExperienceHost`
  (not explorer's pid), rect only 48,400–832,1040 on a 2560 px screen. Rule: when the foreground
  window belongs to shell UI the user summoned (Start, Search, ShellExperienceHost, sihost,
  TextInputHost …), `fullscreen_active` returns false immediately — the fullscreen rule stands
  down and the pill docks on the taskbar; it hides again ~90 ms after Start closes and the game
  regains focus (“shell_ui_foreground” in `win.rs`).
- **Mixer panel quality: 3x supersample + box-downsample.** The panel was drawn at 1x logical
  pixels (the pill monitor is 100 % DPI), so GDI grayscale-AA text at 9–12 px, 1 px separators,
  4 px slider tracks and 13–16 px pixel icons looked stair-stepped. `redraw_mixer` now renders at
  `scale * 3` (so `Canvas::new`, text masks in `text_mask` and icons all scale automatically),
  restores the real scale, then `Canvas::downsample(3)` box-averages premultiplied pixels back to
  physical size. Costs nothing at runtime: the mixer re-renders only on state change (signature
  cache), and the 3x canvas is ~1 MB.
- **Mixer opacity (background only), slider in the panel.** `MixerOpacity` setting (percent,
  default 100, range 40..100) is edited by a "Panel opacity" row at the bottom of the mixer
  (`Hit::OpacityTrack`, drag or wheel ±5 %, `OP_MIN = 0.40`). The context-menu cycling row was
  dropped (menu indices are back to Start with Windows 5 / Reset 7 / Hide 8 / Exit 10).
  Only the two panel background fills get `Col::argb(a, …)`; text, sliders, hover highlights
  and icons stay opaque, so the panel lets the desktop show through without becoming hard to
  read. The slider fraction maps 40 %→0 and 100 %→1, so the thumb sits left of centre at 60 %.
- **Mixer wheel volume.** While the mixer is open the low-level mouse hook routes wheel notches
  over the panel to `on_flyout_wheel`: master row → master volume, app row → that app's volume
  (2 % per notch, unmutes on raise), elsewhere → app-list scroll (unchanged). Doing it in the
  hook means it works even with "scroll inactive windows" off, since the flyout is NOACTIVATE.
- **Cursor lag while the mixer is open = rendering on the UI thread.** `WH_MOUSE_LL` callbacks are
  delivered to the thread that installed the hook, so a slow repaint in our wndproc stalls *system*
  mouse input and the cursor freezes/lags. A full 3x-supersampled mixer render was ~77 ms, and it
  ran on every hover change and every drag mousemove. Rules that fixed it (hover 77 → 14 ms, drags
  paced at 30 ms):
  - `Canvas::fill_round_rect` uses analytic per-row spans + hoisted float `over` terms for the
    interior (4x4 supersample only in corners): 32 → 11 ms for a whole-panel fill at 3x. Integer
    math made it *slower* (no auto-vectorisation) — measure, don't assume.
  - Cache the two full-panel background fills as a supersample-downsampled canvas
    (`ui_mixer::panel_bg`, keyed by size/scale/ss), render the content on its own transparent
    layer, and composite at 1x (`composite`): background cost drops out of every frame.
  - `render::text_mask` caches GDI masks (text, font, quarter-px size, weight, scale): ~0.3 ms
    per string × ~25 strings per panel.
  - Drags set `mix_dirty` and repaint at most every 30 ms via `drain_mix()` in the 30 fps tick;
    `settings.save()` moved to `finish_mixer_drag` (was one file write per mousemove).
  - `src/bin/bench.rs` measures a panel render (`cold`, `warm(opacity change)`, `warm(same)`) —
    run it after touching any drawing code.
- **Downsample exactly once.** `render_mixer` supersamples + downsamples internally (`SS`), so
  `redraw_mixer` only sets `set_scale(real * SS)`. Leaving the old `c.downsample(SS)` in place
  after the refactor rendered the whole flyout at 1/3 size (117x157) — caught only by printing the
  flyout window rect. `bench` now asserts the expected output width and the `mix redraw` diag line
  logs `WxH`; check the rect after any refactor of the render path.
- **Opacity must not be applied by two stacked alpha fills.** The outer border + inner fill both
  drawn with `Col::argb(opacity*255, …)` composite to `1-(1-o)²` (40 % → 64 %), which made the
  slider feel dead. Draw the panel opaque, then scale bg alpha once (the content layer stays
  opaque on top). With true alpha the floor is **65 %** (`OP_MIN` / `OP_MIN_PCT`): below that the
  muted labels (section headers, dB values) wash out over bright wallpapers.
- Dev bins: `bench` (mixer render timings), `smtcprobe` (dumps every SMTC session and what the pill would pick;
  `smtcprobe --check` validates the music-app matcher) and `smtcfake` (publishes a fake SMTC
  session via `ISystemMediaTransportControlsInterop` — copy the exe to `Spotify.exe` to act as a
  music app). Verified end-to-end: video session current + `Spotify.exe` playing → pill picks
  `Spotify.exe` ("Test Song"); `--no-prefer` picks the video.

## What's new in v3.6

- **Visualizers rebuilt — smoother, in colour, and actually anti-aliased.** The old 7 flat cyan
  bars (3 px wide, integer heights, two-colour cyan→white blend) were the thing that looked
  pixelated:
  - **9 bands** in a **43 × 20 px** slot (was 7 bands / 33 × 18 → the pill is 379 px wide instead of
    369). Every shape is rasterised straight from a **signed distance field in physical pixels**:
    a 1-px analytic AA band, a vertical gradient (dim base → bright, white-lifted tip) and a tight
    soft glow (σ ≈ 1 px, strength 0.26). Heights are **floats**, so a bar rises and falls
    continuously instead of stepping one pixel row at a time. Same drawing model at 125 / 150 / 200 %
    DPI because the SDF is evaluated in physical pixels.
  - **Palette** (`RAMP` in `ui_pill.rs`): cyan `#22DEFF` → azure `#4896FF` → indigo `#7E6EFF` →
    violet `#C660F8` → pink `#FF6CBE`. An amber treble end was tried and dropped — it clashed
    with the pill's cyan accent; the cool range reads as one design instead of RGB rainbow.
  - **Styles** (click the visualizer to cycle, saved as `VizStyle`):
    - `Spectrum` — gradient bars from the baseline.
    - `Segments` — LED level meter: 6 rounded 3 × 2 px segments per band; the topmost segment fades
      with the sub-segment part of the level. **Replaced the old `Dots`** (three 3.4 px circles per
      band) after review: at 3 px a circle is a blob, so dots read as cheap and smeared.
    - `Mirror` — bars growing from the centre line, dim centre → bright tips.
    - `Wave` — a Catmull-Rom curve through the band levels: translucent gradient fill under it, a
      bright AA stroke with glow on top (was a dotted polyline).
  - **Audio smoothing** (`viz.rs`): attack 0.62 → 0.52, release 0.26 → 0.20, redraw threshold
    0.004 → 0.0025 so the quiet upper bands visibly move too. A peak-hold cap was prototyped and
    removed — at this size the gap under the cap read as a stray pixel.
  - Measured: **0.56 % of one core** while playing at 30 fps (aim was ≤ 1 %), 0.00 % idle,
    2.81 MB WS-private, exe 863 KB (+9 KB).
  - `render.rs` gained `Canvas::put` (physical-pixel coverage blend) and a public `round_rect_sdf`.

## What's new in v3.5

- **The pill stays on the monitor you put it on.** Two ways it used to end up on the second
  monitor are gone:
  - The taskbar on the pill's monitor can vanish for a moment (exclusive-fullscreen games hide
    it, Explorer restarts, a display wakes up). `pick_bar` then found no matching bar and fell
    back to `bars[0]` — whichever taskbar `EnumWindows` happened to return first, which could be
    the secondary monitor's — so the pill teleported to the other taskbar. Now it only ever falls
    back to the **primary** taskbar (and only when its monitor is really gone), and while the
    target monitor's taskbar is merely *missing* the pill stays hidden and waits for it instead
    of appearing somewhere else.
  - The host monitor is stored by **device name** (`\\.\DISPLAY1`, saved as `TargetMonitorDevice`)
    instead of only by its X coordinate (`TargetMonitorLeft`), so rearranging or changing the
    resolution of the displays no longer re-targets the pill to the wrong monitor. Old settings
    files keep working (left-edge match is still honoured).
- **Dragging is deliberate now.** A press on the artwork/title area used to start a drag
  immediately, so a click with a couple of pixels of hand jitter rewrote `OffsetPx` (the stray
  `OffsetPx: -1` every user ended up with) and any slip across monitors re-docked the pill. A
  drag now starts only after the pointer travels ≥ 6 px, and re-docking to another monitor
  additionally requires the pointer to be **on that monitor's taskbar strip** (taskbar rect +
  48 px) — crossing the other display on the way leaves the pill where it is.
- Context menu **Reset position** also clears `TargetMonitorDevice`.

## What's new in v3.4

- High-DPI support: layout stays in logical pixels, every canvas renders at the taskbar monitor's DPI
  scale (`render::scale()` / `Canvas.s`), so the pill, mixer, menu, icons and text are pixel-sharp at
  125% / 150% / 200%. Icons are rasterised at physical resolution, album art is resampled bilinearly.
- The pill re-detects the scale whenever it is dragged to another monitor and re-renders.
- Tray icon and preview sheets use unscaled canvases (`Canvas::new_raw`).

## What's new in v3.3

- **Mouse wheel over the volume button** changes the volume of the media app (the Core Audio
  session of whatever owns the playing media session, master endpoint as fallback) by 5 % per
  notch and shows a temporary `Spotify — Volume 80%` readout in the pill for ~1.3 s. Implemented
  with the low-level mouse hook, installed only while the cursor is over that button, so the
  wheel is swallowed (windows behind never scroll) and no focus is taken.
- **Mixer panel is centred over the pill** (was right-aligned to the pill edge).
- **Divider between transport and volume is centred on the visible ink.** The icon boxes are
  padded unevenly (a 14 px next glyph has 6 px padding, the 15 px volume glyph 5 px, and the
  artwork itself has transparent margins inside the 24-unit grid), so spacing the boxes evenly
  put the line ~2 px closer to the speaker. It is now placed from measured ink edges, with a
  7 px gutter → equal 11 px ink gaps; the stray right padding (7 px after the volume button)
  was removed too, so the pill is 369 px and balanced 8 px / 9 px at its ends.
- **Four visualizer styles — click the visualizer on the pill to cycle** (saved as `VizStyle`):
  `Bars` (classic spectrum), `Dots` (three stacked LEDs per band), `Mirror` (bars growing from the
  centre line), `Wave` (smoothed curve through the band levels with a dot per band). *(v3.6
  replaced these — see What's new in v3.6.)* The
  visualizer slot highlights on hover; clicking it no longer starts a pill drag. Bar decay no
  longer leaves ghosts: the cached base canvas is now stored *before* the bars are drawn.
- **Manifest embedded** (`app.manifest`, PerMonitorV2 DPI awareness + Win10/11 supportedOS) via
  `winres`. Without it the exe was DPI-virtualised and would misplace itself on a 125 %/150 %
  display.
- **`THIRD-PARTY-NOTICES.md`** (crate license table, generated from `cargo metadata`) and
  `rust/assets/fonts/OFL.txt` (SIL OFL 1.1 for the bundled Inter subset).

## What's new in v3.2

- **Mixer panel replaces the 52 px volume flyout.** Clicking the speaker button opens a 352 px
  panel (same dark/cyan look as the pill) with:
  - **Output device switcher** — `‹ ›` cycles active render endpoints (`IMMDeviceEnumerator`),
    the name shows the friendly name (parenthetical driver suffix dropped when space is tight),
    a cyan dot + "Default" marks the current system default, **Set default** switches it through
    the undocumented `IPolicyConfig::SetDefaultEndpoint` (console + multimedia + communications
    roles). Selected device is remembered (`MixerDevice`).
  - **Master row** — mute button, slider, percent (the endpoint's `IAudioEndpointVolume`).
  - **Applications** — every live `IAudioSessionManager2` session of the selected device, grouped
    by executable: 16 px app icon extracted from the exe (`ExtractIconExW` → 32bpp `GetDIBits`),
    display name (small known-app map, else capitalised exe name), slider, percent, mute button.
    Sessions sort alphabetically with *System Sounds* last; up to 9 rows are shown, the rest
    scroll with the mouse wheel. Our own WASAPI loopback session is filtered out. Mute dims the
    row (muted slider thumb, "Mute" text, red icon). All changes go straight to Core Audio.
  - **Equalizer** — Bass / Mid / Treble, −12…+12 dB in 0.5 dB steps (see below).
- **Tiny equalizer through EqualizerAPO** (installed here, 1.4.2): the panel writes
  `config\TaskbarMedia-EQ.txt` (`Preamp: -max` + `LS 110 Hz`, `PK 1 kHz`, `HS 9 kHz`) and makes sure
  `config.txt` starts with `Include: TaskbarMedia-EQ.txt` (original backed up once as
  `config.txt.tbm-backup`). EqualizerAPO hot-reloads the file, so changes are audible immediately;
  verified with a loopback sine sweep probe (`eqprobe`). Values persist as `EqBass/EqMid/EqTreble`.
  If EqualizerAPO is missing the section says so and is inert. Note: the include sits before the
  first `Device:` line, so it applies to every output that has the EqualizerAPO APO installed
  (on this PC: the Truthear Gate and Snopy endpoints — the LG ULTRAWIDE monitor has no APO).
- **Pill width never changes between tracks:** the title occupies a fixed 172 px slot and the
  text is capped at 27 characters before pixel fitting. Widths: 372 px with art+visualizer+title,
  160 px without title (bars take its place).
- **Typography:** embedded, Latin-subset Inter — Medium 500 for UI text, SemiBold 600 for
  headings — registered process-private with `AddFontMemResourceEx` (52 KB × 2).
- **Original icon set** (transport, volume, mute, check, mixer, sliders/EQ, chevrons, note,
  speaker) drawn as 24-unit SVGs in `assets/icons/*.svg`, exported by Inkscape CLI at 48 px to
  `rust/assets/icons/*.png`, embedded as coverage masks and box-filtered down to 12–16 px.
- **Context menu actually shows now:** a hidden topmost layered window loses its topmost z-order
  and reappears *under* normal windows after `ShowWindow(SW_SHOWNOACTIVATE)` — the menu now
  re-asserts `HWND_TOPMOST` after showing (and the flyout does the same). Clicking outside, Esc,
  the tray icon, or the volume button all toggle it; a click on the pill itself no longer gets
  swallowed by the outside-click hook.

## Memory / CPU: why it dropped

| | C# WPF v2 | Rust v3 |
| --- | --- | --- |
| Task Manager "Memory" (WS private) | **110 MB** | **2.4 MB** (2.9 MB with the mixer panel open) |
| Private bytes | 153 MB | 3.3 MB |
| Working set (incl. shared DLLs) | 217 MB | 18 MB |
| Idle CPU | ~0.1 % | 0.00 % (0.00 s / 15 s) |
| Threads / handles | 17 / ~2600 | 12 / ~280 |
| exe | 25 MB (needs .NET 8) / 72 MB portable | 0.64 MB, self-contained (static CRT) |

Visualizer cost (measured on v3.1): exe 638 KB → 660 KB (**+22 KB**, no new crates), memory
unchanged (2.6 MB WS-private while hidden, ~3 MB visible), **~52 µs per frame** for WASAPI
pull + FFT + smoothing = **~0.16 % of one core at 30 fps** while audio plays, 0 % when the pill
is hidden or silent (loopback packets stop when nothing renders and the bars decay to zero, so
no redraws happen). The per-frame layered-window present costs the remainder (~0.3–1 % while
music plays and the pill is visible).

The C# number was not the managed heap: WPF pulled `PresentationFramework` (15 MB) +
`PresentationCore` (8 MB) + `System.Private.Xml` (8 MB) + D3D compiler/driver pages
(`AMDXN64.DLL` 39 MB!) + WinForms + GDI+, and the .NET runtime itself. A Win32 app that draws its
own pixels simply never loads any of that. Nothing else was needed to fix it.

## Features (v3)

- **Audio visualizer** next to the album art: 9 gradient bars (43×20 px slot) reacting to what
  is actually heard — WASAPI **loopback** capture of the playback mix → 1024-point radix-2 FFT →
  9 log-spaced bands (45 Hz – 12 kHz), per-band auto-gain (fast attack / slow release) so
  quiet and loud tracks both fill, noise gate so silence sits at short dim stubs. 30 fps timer,
  custom blit of only the bar area (base pill canvas is cached and memcpy'd, no GDI text per
  frame). Turn it off with right-click → *Show visualizer*; with *Show track title* off the
  bars take the name's place.
- **⏮ ▶/⏸ ⏭** drive the active Windows media session (SMTC: Spotify, Edge/Chrome, VLC, …); falls
  back to media keys when no session exists. Album art + `Artist — Title`, truncated at 180 px.
- **🔊 volume button** opens the **mixer panel** above the pill (devices, master, per-app
  sessions, EQ — see *What's new in v3.2*). It closes on outside click, Esc, or the button itself.
  Mouse wheel over this button while it is hovered changes the media app's volume (v3.3).
- **Visualizer** — click it to cycle the style (Spectrum · Segments · Mirror · Wave).
- **Drag** the pill horizontally to move it; drag it onto the **other monitor's taskbar** to
  re-dock there (`Shell_SecondaryTrayWnd` + `ClockButton`). *Reset position* re-docks to the
  primary tray. Offset and host monitor are saved.
- **Never paints over fullscreen apps / games:** hides when a fullscreen window covers its
  monitor or the taskbar is buried under a foreign fullscreen window; returns when it ends.
- **Tray icon** — the exe's own icon (`app.ico`: dark squircle, cyan→violet play badge) via
  `ExtractIconExW`, so it matches the app logo and the monitor DPI; left/right click opens the menu;
  Windows 10 keeps new icons in the overflow panel by default (drag it out if you want it
  visible).
- **Context menu** (right-click on the pill or on the tray icon): Show track title · Show volume
  button · Show visualizer · Hide when nothing is playing · Prefer music apps · Start with Windows ·
  Reset position · Hide for now · Exit. Fully custom-drawn (dark, cyan check marks) by the same
  software rasterizer as the pill.
- Never takes focus (`WS_EX_NOACTIVATE`, `WM_MOUSEACTIVATE → MA_NOACTIVATE`), topmost above the
  taskbar, per-pixel hit testing (rounded corners click through).
- Re-docks every 700 ms; follows tray changes, DPI/monitor changes, auto-hide taskbars; a separate
  90 ms tick re-checks fullscreen/visibility (so leaving a game or closing Start is near-instant);
  media poll 1 s (all on the same UI thread, no worker threads).

## Files

```
TaskbarMedia/
├─ dist/TaskbarMedia.exe     ← THE app (Rust, 0.87 MB, double-click, no install)
├─ rust/                     ← v3 Rust source (Cargo.toml, build.rs, src/, assets/)
├─ assets/icons/*.svg        ← original icon set (24-unit grid, edit in Inkscape)
├─ assets/app-icon.svg       ← app logo source → app.ico via assets/build_app_icon.py
├─ csharp/                   ← v2 WPF binaries kept for reference (25 MB / 72 MB)
├─ *.cs / *.xaml / *.csproj  ← v2 C# source (WPF + WinForms, kept as fallback)
└─ README.md
```

Rust modules: `main.rs` entry/statics · `viz.rs` WASAPI loopback capture + FFT + per-band AGC ·
`state.rs` App struct, docking geometry, monitor pick · `tick.rs` timers (geometry/fullscreen,
media, mixer, tray) + menu actions · `input.rs` pill mouse/drag · `popup.rs` mixer panel & menu
windows (show/hide/drag/hit-test) · `render.rs` software rasterizer + GDI text masks + embedded
font registration · `icons.rs` embedded PNG icon masks + downsampler · `ui_pill.rs` /
`ui_popup.rs` / `ui_mixer.rs` layout & drawing · `mixer.rs` Core Audio devices, sessions, app
icons, `IPolicyConfig` default switch · `audio.rs` pill mute state for the playing app ·
`eq.rs` EqualizerAPO include writer · `media.rs` SMTC · `win.rs` Win32 FFI · `wnd.rs` wndprocs
+ hooks · `config.rs` settings + autostart.

Dev binaries (`src/bin/`): `preview` renders pill/menu/panel offscreen to a PNG with fake data
(`cargo run --release --bin preview -- out.png`), `audioprobe` dumps every device/session and can
`set-default` / `set-app` / `mute-app` for verification, `eqprobe` prints raw loopback band
amplitudes (used to prove EqualizerAPO really applies the EQ), `smtcprobe` dumps every SMTC
session plus what the pill would select (`--check` validates the music-app matcher, `--no-prefer`
disables the priority), `smtcfake <title> <artist> <secs> [paused]` publishes a fake SMTC session
with no audio (copy the exe to `Spotify.exe` to act as a music app).

## Build

```bash
cd rust
cargo build --release                        # → target/release/TaskbarMedia.exe (needs VS Build Tools + Windows SDK rc.exe)
./target/release/preview.exe out.png         # offscreen render of pill / menu / mixer panel
```

Icons: edit the SVG in `assets/icons/`, then export 48 px PNGs into `rust/assets/icons/`:
`inkscape assets/icons/play.svg --export-type=png --export-width=48 --export-height=48 --export-background-opacity=0 --export-filename=rust/assets/icons/play.png`.
App icon: edit `assets/app-icon.svg`, then `python3 assets/build_app_icon.py` (Inkscape → 9 PNG
sizes → `app.ico`; stdlib only, rebuild the exe afterwards — `build.rs` embeds it and
`make_tray_icon()` loads it from the exe's own resources).
Fonts: Inter variable TTF subset with fontTools to Latin + Turkish (U+0020–017F, dashes, quotes,
ellipsis) at `wght=500/600, opsz=14`, families renamed to `Inter TBM Medium` / `Inter TBM Semi`.

`.cargo/config.toml` sets `+crt-static` (no VC runtime DLL needed) and `build.rs` (winres)
embeds `../app.ico` + version info. Settings: `%APPDATA%\TaskbarMedia\settings.json` (`ShowTitle`, `ShowVolume`, `ShowViz`,
`HideWhenIdle`, `GapFromTray`, `OffsetPx`, `TargetMonitorLeft`, `TargetMonitorDevice`, `MixerDevice`, `EqBass`,
`EqMid`, `EqTreble`, `VizStyle`, `PreferMusicApps`, `MusicApps`).
Autostart: `HKCU\…\Run\TaskbarMedia`.

## Microsoft Store package (MSIX)

`store/` holds everything for the Store submission: `AppxManifest.xml` (`runFullTrust` desktop app,
`windows.startupTask` extension, `Windows.Desktop` min 10.0.17763 / tested 26100), `build-msix.ps1`
(stage + `makeappx pack` + optional dev signing), `Assets/` (tiles/logos/splash regenerated from
`assets/app-icon.svg` by `store/build-tiles.ps1`: #15171A tiles with a soft radial halo behind the
icon and the Inter SemiBold wordmark, plated + unplated `targetsize-N` icon sets),
`Screenshots/` (3 × 1920×1080), `STORE-LISTING.md`, `PRIVACY.md` and a step-by-step `README.md`.

```powershell
cd store
.\build-msix.ps1 -IdentityName "<Partner Center identity name>" -Publisher "<Partner Center publisher CN=...>"
```

- In a package the app detects `GetCurrentPackageFullName` and switches "Start with Windows" from
  `HKCU\...\Run` to `Windows.ApplicationModel.StartupTask` (TaskId `TaskbarMediaStartup`, state under
  `HKCU\...\AppModel\SystemAppData\<family name>\TaskbarMediaStartup`).
- Verified packaged behaviour locally without admin via
  `Add-AppxPackage -Register store\stage\AppxManifest.xml` (developer mode): pill docks, settings
  save, visualizer click persists, Start with Windows toggles `State` 2 ↔ 0. A signed MSIX needs the
  dev cert trusted in `Cert:\LocalMachine\Root`, i.e. an elevated shell.
- Store re-signs the uploaded MSIX; submit the unsigned `out\TaskbarMedia_<ver>_x64.msix`.

## Win32 / Rust pitfalls that cost hours

- **While the Windows 10 Start menu is open, `EnumWindows` hides the primary taskbar.**
  `Shell_TrayWnd` still exists — same hwnd, same class, visible, same rect, tray child intact —
  but explorer drops it from top-level enumeration, so a taskbar scan returns only the secondary
  bars. The pill read that as "my bar is gone" (`pick_bar → None`) and hid the whole time Start was
  open. Fix: `taskbars()` supplements the enumeration with `FindWindowW("Shell_TrayWnd")` whenever
  no primary came back (and `make_bar` still checks visibility + rect, so a genuinely hidden bar
  stays hidden). `FindWindowW` finds it in that state even though `EnumWindows` does not.
- **A 700 ms timer is too slow for "make the pill appear".** The fullscreen check lived only in
  `tick_geometry`, so alt-tabbing out of an exclusive-fullscreen game left the pill missing for up
  to 700 ms (plus the taskbar's own restore). Keep docking at 700 ms, but give fullscreen /
  visibility its own 90 ms tick (`tick_fast`) and re-run `sync_visibility` while hidden and no
  fullscreen app is in the way. Measured: 59 ms from "game window shrinks" to pill visible.
- **A hidden topmost layered window can reappear *below* normal windows.** `ShowWindow(hwnd,
  SW_SHOWNOACTIVATE)` after a `SW_HIDE` does not re-insert the window at the top of the topmost
  band: the menu showed up under the browser window ("nothing happens on right click"). Fix:
  call `SetWindowPos(hwnd, HWND_TOPMOST, 0,0,0,0, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE)` *after*
  every `ShowWindow` of a popup; verify with a z-order walk (`GetTopWindow` + `GetWindow(GW_HWNDNEXT)`)
  instead of `IsWindowVisible`.
- **Our own WASAPI loopback client is an audio session.** It showed up in the mixer as
  "Taskbar Media"; filter sessions by `GetProcessId() == std::process::id()`.
- **Default output device switch** needs the undocumented `IPolicyConfig` (CLSID
  `870af99c-171d-4f9e-af0d-e63df40c2bc9`, IID `f8679f50-850a-41cf-9c72-430f290290c8`);
  `SetDefaultEndpoint` is vtable slot 13 (after IUnknown's 3 + 10 methods) and must be called for
  roles 0/1/2 (console, multimedia, communications). Wrap the pointer in `IUnknown` for
  `Clone`/`Drop` refcounting instead of raw `Release`; a hand-rolled `Interface` impl only needs
  `type Vtable = Opaque; const IID` and `CoCreateInstance::<_, T>` works.
- **Device friendly name:** `IMMDevice::OpenPropertyStore(STGM_READ)` →
  `GetValue(&PKEY_Device_FriendlyName)` (features `Win32_UI_Shell_PropertiesSystem` +
  `Win32_Devices_FunctionDiscovery`), then `PropVariantToStringAlloc` + `CoTaskMemFree` +
  `PropVariantClear`. Session grouping key is the exe path; app icons: `ExtractIconExW` (returns
  `u32::MAX` on error) → `GetIconInfo` → `GetDIBits` 32bpp; fall back to an alpha=255 pass when
  every alpha byte is 0 (old 16-colour icons).
- **Embedded GDI fonts:** `AddFontMemResourceEx` registers the subset process-wide; give each
  weight its own family name ("Inter TBM Medium"/"Inter TBM Semi") instead of relying on GDI to
  pick a weight from one family. Keep `AddFontMemResourceEx` before the first `CreateFontIndirectW`.
- **EqualizerAPO:** commands before the first `Device:` line apply to all devices, so prepend
  `Include: TaskbarMedia-EQ.txt` to `config.txt` (back it up once). EAPO 1.4 hot-reloads a
  changed include within ~2 s. A low shelf's "Gain" is the shelf gain (its value at Fc is half);
  an auto `Preamp: -max(positive gain)` prevents clipping and will lower the overall level — that
  is expected. Folder `C:\Program Files\EqualizerAPO\config` is writable by Users; the app itself
  never needs elevation.

- **`WM_MOUSELEAVE` is not in `Win32::UI::WindowsAndMessaging`** (it lives in `UI::Controls`).
  Used bare in a `match msg` it is parsed as a **catch-all binding**, silently swallowing every
  message after it — no clicks, no timers. Define `const WM_MOUSELEAVE: u32 = 0x2A3;`.
- **GDI text masks are the cheap way to get anti-aliased text for `UpdateLayeredWindow`:**
  DrawTextW white-on-black into a 32bpp top-down DIB → red channel = coverage → alpha-blend.
  When trimming, copy rows into a new buffer with the new stride; slicing a row-major buffer
  gives diagonal garbage.
- **Premultiplied alpha matters:** the DIB pixel must be `A<<24|R<<16|G<<8|B` with RGB already
  multiplied by A. Initially wrote RGB only → `UpdateLayeredWindow` showed a cyan-looking pill.
  Keep the color constructor in the order you actually write calls in (here ARGB).
- **Layered window hit-testing:** `DefWindowProcW` did not return `HTCLIENT` for our opaque
  pixels; handle `WM_NCHITTEST` yourself and return `HTCLIENT` where the canvas alpha > 0 and
  `HTTRANSPARENT` elsewhere.
- **`IAsyncOperation::get()` (SMTC) deadlocks on an STA thread:** `CoInitializeEx` with
  `COINIT_APARTMENTTHREADED` + blocking wait = hang in `App::new`. Use `COINIT_MULTITHREADED`.
- **Windows 0.61 moved async types** out of `windows::Foundation` to `windows_future`; no import
  needed to call `.get()` on the returned `IAsyncOperation`.
- `IMMDevice` has no `AudioEndpointVolume()` — use `device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)`;
  `IAudioEndpointVolume` lives in `Win32::Media::Audio::Endpoints` (feature `Win32_Media_Audio_Endpoints`).
  `AudioSessionControl::GetProcessID()` → `GetProcessId`, `SetMute`/`SetMasterVolume` take
  `*const GUID` (pass `std::ptr::null()`), `GetMute` returns `BOOL`.
- **Low-level keyboard hook lParam is a `KBDLLHOOKSTRUCT*`**, not a WM_KEYDOWN lParam — read
  `vkCode` from it (first attempt never matched `VK_ESCAPE`).
- **The tray click's mouse-up lands on the menu you just opened under the cursor** (it hit
  "Exit" and quit the app). Require a `WM_LBUTTONDOWN` inside the menu before acting on its
  `WM_LBUTTONUP` (`menu_down` flag).
- System tray callbacks arrive on the pill hwnd (`uCallbackMessage`), mouse button in
  `LOWORD(lParam)`; new icons land in the overflow panel — find them by scanning for the cyan
  play triangle rather than assuming a grid cell (the grid re-flows as icons come and go).
- **Timer-driven `SetWindowPos(HWND_TOPMOST)`** only when `GetAncestor(WindowFromPoint(center))`
  is not our window; doing it every tick re-composites the layered window and burns CPU.
  Raising once is enough (the taskbar raises itself when clicked).
- **Visualizer wiring:** `PillLayout`/`render_pill` both walk the same x cursor — adding the
  visualizer slot to the layout but not to `render_pill`'s cursor drew the title on top of the
  bars (caught by rendering the pill offscreen to PNG: a scratch bin with
  `#[path = "../render.rs"] mod render;` etc. using the existing `image` crate, which is the way
  to verify visuals while the user is in a fullscreen game — never steal their foreground).
- **Loopback capture is quiet:** WASAPI loopback of the default render device gives far lower
  amplitude than the source (measured ×0.2 for a full-scale tone here), and per-app/mix volumes
  vary. Do not calibrate absolute dB — use per-band auto-gain with a noise gate (GATE ~0.0025,
  band must also be ≥2 % of the loudest band) so hiss is never amplified into bars. Loopback
  delivers no packets while nothing renders (`GetNextPacketSize()==0`), which is the natural
  "silence" signal; drain packets without decoding while hidden so no stale burst appears.
- **Radix-2 FFT in 40 lines, no crate:** 1024-point f32, Hann window, amplitude of a sine =
  `4*mag/N`; band mapping `f0 = F_LO * (F_HI/F_LO)^(i/BARS)`, take max bin in each band.
  Precompute nothing — 52 µs/frame at 30 fps is fine.
- `cargo build` leaves the exe locked while running; kill with
  `powershell -NoProfile -c "Stop-Process -Name TaskbarMedia -Force"` before rebuilding.

## C# (v2) notes

WPF/WinForms version: same feature set, `dotnet build`/`dotnet publish` from the repo root
(`TaskbarMedia.csproj`), needs .NET 8 Desktop Runtime for `dist` (or use the portable build).
Its pitfalls are documented in the older sections of this file's history and in
`references/win32-shell-geometry.md` of the `windows-taskbar-widgets` skill.
