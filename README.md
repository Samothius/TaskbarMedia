# Taskbar Media

Media controls and a full audio mixer that live **on** the Windows taskbar, docked right next to the
system tray. One small native exe — no installer, no .NET, no background service.

![Mixer panel](store/Screenshots/01-mixer.png)

## What it does

- **Now playing** — album art, `Artist — Title`, and **⏮ ▶/⏸ ⏭** for whatever is playing (Spotify,
  browsers, VLC …) via the Windows media session.
- **Music first** — when a music app (Spotify, Apple Music, …) is playing it stays on the pill even
  while a video plays in the foreground; right-click → *Prefer music apps* to turn it off.
- **Visualizer** — 9-band spectrum driven by the actual output (WASAPI loopback): anti-aliased
  gradient bars with a soft glow. Click it to cycle four styles — Spectrum · Segments · Mirror ·
  Wave. Right-click to turn it off.
- **Mixer panel** — click the speaker button: switch output device and set it as default, master
  volume, and per-app volume/mute for every app that is playing. **Mouse wheel over any slider**
  nudges it, and a **panel opacity** slider (65–100 %) lets the desktop show through the background.
- **Equalizer** — Bass / Mid / Treble in the same panel, applied system-wide through
  [EqualizerAPO](https://sourceforge.net/projects/equalizerapo/) if it is installed.
- **Mouse wheel** over the volume button changes the volume of the playing app.
- **Multi-monitor** — drag the pill to another monitor's taskbar; it re-docks there. It never
  hops monitors on its own (games, alt-tab, hidden taskbars).
- **Fullscreen games** — the pill hides behind the taskbar on its own monitor (or moves to your
  second monitor's taskbar if you have one), so it never covers the game and never steals focus.
  It comes back the moment you alt-tab out, and stays visible while the Start menu is open.
- **Tray icon** — left-click opens the mixer, right-click the options: show title / volume button /
  visualizer, hide when idle, prefer music apps, start with Windows, reset position, exit.

## Install

Grab `TaskbarMedia.exe` from [Releases](../../releases) (or build it, below) and double-click it.
Settings are stored in `%APPDATA%\TaskbarMedia\settings.json`.

Windows 10 1809+ / Windows 11, 64-bit. The exe is ~0.9 MB and idles at ~2–3 MB RAM, 0 % CPU.

## Build

```bash
cd rust
cargo build --release      # → target/release/TaskbarMedia.exe
```

Requires the Rust toolchain, Visual Studio Build Tools and the Windows SDK (`rc.exe`). The old
WPF/.NET version lives at the repo root and in `csharp/` for reference — it is not needed to run
v3.

## Store package

`store/` contains the MSIX manifest, build script, listing text, privacy policy and screenshots used
for the Microsoft Store submission. See `store/README.md`.

## License

MIT — see [LICENSE](LICENSE). Bundled Inter font is SIL OFL 1.1 (`rust/assets/fonts/OFL.txt`), crate
licenses are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Notes for developers

Design details, measurements, Win32 pitfalls and the full version history are in
[docs/DEV-NOTES.md](docs/DEV-NOTES.md).
