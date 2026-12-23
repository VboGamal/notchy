# Notchy

A notch for the top of your Windows screen, in liquid glass. Closed, it is a small black notch with the
time; rest the mouse on it or click it and it opens.

Version **1.1.1**. Open, it is 500 x 260 on every tab, the tabs shown as icons (the open one with its name).

## What it does

- **Media:** the song playing, its controls, and its lyrics line by line (from LRCLIB). While a song
  plays, the notch shows its cover and a moving wave.
- **Prayer:** the day's prayer times, an alert 10 minutes before and at the adhan, dhikr, du'a and
  Qur'an verses.
- **Timer:** timers, focus sessions and countdowns (Ramadan by itself, any other day you add). During a
  focus session other apps' notifications wait, and the Clipboard tab shows what you missed.
- **Sound:** the volume, choosing the speaker and the mic, each app's own volume, the mic muted or on.
- **System:** internet speed and ping, battery, CPU, the graphics card's load and temperature, memory,
  brightness, and which app is using the camera or the mic.
- **Notes:** a quick note from anywhere (Ctrl + Alt + N).
- **Clipboard:** the last things you copied, and the notifications that came while you focused.
- **Notifications:** other apps' notifications show on the notch instead of Windows' pop-ups, sized to
  the message, the whole of it when the mouse rests on it, and a click opens the app.
- **Mic mute:** Ctrl + Alt + K, with a red crossed mic on the notch while it's muted.
- **Over a browser** the notch becomes a thin line that opens after 2 seconds.

## Build

Windows 10 or 11 (64-bit) and [Rust](https://rustup.rs) with the MSVC toolchain:

```bash
cd nova-next
cargo build --release -p nova-app     # target/release/notchy.exe
```

Settings are kept in `%APPDATA%\notchy`.

## Privacy

Notchy sends nothing about you anywhere. It reaches only the services its features need: the weather
(open-meteo.com), your rough location when none is saved (geojs.io, ipapi.co, ipwho.is), Microsoft's
internet check, lyrics (lrclib.net), and, when you use them, Quran Radio and YouTube. Start it with
the environment variable `NOTCHY_NET_LOG=1` to log every address it contacts.

## Licence

Notchy is based on [Nova Island](https://github.com/nova-tech-kit/nova-island) by AmerTech and is free
software under the [GNU General Public License v3.0](LICENSE), like the original.

The Qur'an font in `fonts/` (KFGQPC HAFS Uthmanic Script by the King Fahd Glorious Quran Printing
Complex) is included unmodified under its own licence, see
[fonts/KFGQPC-LICENSE.txt](fonts/KFGQPC-LICENSE.txt). The Aref Ruqaa font in `nova-next/assets/fonts/`
is under the SIL Open Font License, see [OFL.txt](nova-next/assets/fonts/OFL.txt).
