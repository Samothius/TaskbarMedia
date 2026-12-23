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
playing", "Prefer music apps", "Start with Windows" and "Reset position".

Listening to music while a video plays? If a music app (Spotify, Apple Music and others) is
playing, the pill keeps showing that music — title, artwork and controls — even when a video is
playing in the foreground, so your play/pause button stays on the song.

## Features (bullet list for the Store "Features" field)
- Media controls docked on the Windows taskbar (never steals focus)
- Music apps stay on the pill while a video plays (Spotify, Apple Music and others)
- Per-app audio mixer with icons, volume and mute
- Output device switcher and Set default device
- Master volume with mouse wheel support on the volume icon
- 3-band equalizer via EqualizerAPO (optional)
- 4 switchable audio visualizers
- Hides over fullscreen games and videos
- Multi-monitor: drag to any taskbar, position is remembered
- Start with Windows (opt-in)
- No telemetry, no network access, ~2.5 MB memory

## What's new in this version (3.7.0)
- New app icon: dark squircle with a soft top sheen and a cyan → azure → violet play badge; the tray
  and taskbar icons now come from the app's own icon resource
- Music apps stay on the pill: a playing Spotify / Apple Music / … wins over a video playing in the
  background (right-click → "Prefer music apps" turns it off)
- The pill stays visible while the Start menu is open (Windows 10 drops the primary taskbar from
  window enumeration during Start)
- The pill returns about 60 ms after alt-tabbing out of a fullscreen game (was up to 0.7 s)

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
