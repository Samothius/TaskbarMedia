# Store listing copy

## App name / display name
Taskbar Media

## Short description (max 256 characters)
Play, pause and skip media right on the Windows taskbar, with an EarTrumpet-style mixer: per-app
volume and mute, output device switching, master volume and a tiny bass/mid/treble equalizer.

## Description
Taskbar Media puts a slim media pill on the taskbar, docked just left of the system tray. It shows
what is playing, gives you previous / play-pause / next with one click, and never steals focus from
the window you are working in.

Click the speaker button and a full audio mixer opens above it:

• Per-application volume and mute for every app that is playing audio, with the app's own icon
• Output device switcher with friendly names and a "Set default" button
• Master volume and mute for the selected device
• Bass / Mid / Treble equalizer (±12 dB) powered by EqualizerAPO if it is installed
• Mouse wheel over the speaker icon nudges the volume of the playing app

Four visualizer styles (Spectrum, Segments, Mirror, Wave) react to the actual audio mix in a
cyan-to-pink gradient — click the visualizer to cycle between them.

Why it stays out of the way:
• The pill hides automatically over fullscreen games and videos
• No window, no focus stealing, no tray clutter — just the pill and an optional tray icon
• Tiny native app: about 2.5 MB of memory and 0% CPU when idle
• No account, no telemetry, no network access

Works on Windows 10 (1809 and later) and Windows 11, on any taskbar: drag the pill along the bar or
to another monitor's taskbar and it remembers. Right-click for options such as "Hide when nothing is
playing", "Start with Windows" and "Reset position".

## Features (bullet list for the Store "Features" field)
- Media controls docked on the Windows taskbar (never steals focus)
- Per-app audio mixer with icons, volume and mute
- Output device switcher and Set default device
- Master volume with mouse wheel support on the volume icon
- 3-band equalizer via EqualizerAPO (optional)
- 4 switchable audio visualizers
- Hides over fullscreen games and videos
- Multi-monitor: drag to any taskbar, position is remembered
- Start with Windows (opt-in)
- No telemetry, no network access, ~2.5 MB memory

## What's new in this version (3.6.0)
- Redesigned visualizers: 9 bands in a cyan-to-pink gradient, anti-aliased with soft glow and
  smooth sub-pixel motion
- New LED-segment style (replaces Dots); Wave now has a glowing gradient fill
- The pill no longer jumps to another monitor's taskbar when a fullscreen game hides the taskbar
  or after alt-tab; the host monitor is remembered per display
- Dragging the pill takes a deliberate move and only re-docks on another monitor's taskbar
- High-DPI rendering (125% / 150% / 200% scaling) with PerMonitorV2 manifest
- Mouse wheel over the volume icon adjusts the playing app's volume

## Keywords (max 7)
volume mixer, taskbar, media controls, equalizer, audio, visualizer, now playing

## Category
Personalization  (alternative: Utilities & tools)

## Additional system requirements
- Windows 10 version 1809 (build 17763) or later, Windows 11 any version
- x64
- EqualizerAPO installed for the equalizer section (the rest works without it)

## Age rating questionnaire
Answer "No" to every content question (no violence, no sexual content, no gambling, no online
interaction, no user-generated content, no location sharing). Expected rating: IARC 3+ / Everyone.

## Privacy
No personal information is collected, transmitted or sold. No network connections are made.
Settings are stored locally in %APPDATA%\TaskbarMedia\settings.json. See PRIVACY.md.

## Support contact
samoth.infernus@hotmail.com
