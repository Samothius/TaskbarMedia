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
• Mouse wheel over the speaker icon nudges the volume of the playing app, and over any slider in
  the mixer it nudges that volume
• Panel opacity slider (65–100 %) — tone down the mixer background, text stays sharp

Four visualizer styles (Spectrum, Segments, Mirror, Wave) react to the actual audio mix in a
cyan-to-pink gradient — click the visualizer to cycle between them.

Why it stays out of the way:
• Over a fullscreen game the pill tucks behind the taskbar — or moves to your second monitor's
  taskbar if you have one — and comes back the moment you alt-tab out
• Left-click the tray icon for the mixer, right-click for options
• No window, no focus stealing — just the pill and a tray icon
• Tiny native app: about 3 MB of memory, 0% CPU when idle, under 1 MB download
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
- Master volume with mouse wheel support on the volume icon and on every mixer slider
- Panel opacity slider for the mixer
- 3-band equalizer via EqualizerAPO (optional)
- 4 switchable audio visualizers
- Fullscreen-aware: hides behind the taskbar, or follows to your second monitor's taskbar
- Tray icon: left click opens the mixer, right click opens options
- Multi-monitor: drag to any taskbar, position is remembered
- Start with Windows (opt-in)
- No telemetry, no network access, ~3 MB memory

## What's new in this version (3.7.2)
- Mixer gets a **Panel opacity** slider (65–100 %): fade the panel background so the desktop shows
  through, while text and controls stay fully opaque
- **Mouse wheel on the mixer**: scroll over the master row or any app row to nudge that volume by
  2 % per notch; over the opacity row it changes opacity
- **Crisper mixer**: text, sliders, separators and icons are now rendered supersampled and
  downsampled, so they are smooth instead of stair-stepped
- **Smooth cursor**: the mixer no longer stalls the mouse while it repaints — panel frames are
  cached and paced (a hover or slider drag now costs ~6x less than the first 3.7.1 build)
- **Fullscreen games, handled better**: press the Windows key over a game and the pill is there; if
  you have a second monitor the pill moves to that taskbar's monitor instead of hiding; the tray
  icon now opens the mixer with a left click and the options menu with a right click
- The pill no longer rides on top of the taskbar — it stays docked behind it while a game runs
- The mixer stays where you clicked the tray icon (it used to follow the cursor)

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
