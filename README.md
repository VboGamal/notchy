<div align="center">

<img src="build/icon.png" width="96" alt="">

# Notchy

A notch for the top of your Windows screen, in liquid glass.<br>
Closed, it is a small black notch with the time. Rest the mouse on it and it opens.

<a href="https://github.com/VboGamal/notchy/releases/latest/download/Notchy.exe"><img src="docs/download.svg" width="300" alt="Download Notchy.exe"></a>

One file, no installer · Windows 10 and 11 (64-bit) · free and open source

<img src="docs/open.png" width="860" alt="The open notch in three pieces: the time with the next prayer and a live match, a song, and the tools">

</div>

Notchy is written in Rust and draws itself. There is no browser running behind the notch, so it stays
small: about 30 MB of memory and close to no processor time while it is closed.

## What it does

| | |
|---|---|
| <img src="docs/matches.png" alt="A live match"><br>**Live matches.** The score, the minute and an alert at every goal. Follow several teams and the leagues you like, and turn the bell on or off for each match: before it starts, at a goal, and when the line-ups are out. New in 2.5.1. | <img src="docs/table.png" alt="The standings of a league"><br>**Standings.** The whole table of each league you follow, 13 to choose from and the Egyptian one among them, with your team marked. |
| <img src="docs/events.png" alt="The goals, cards and changes of a match"><br>**What happened.** Open a match for its goals, cards and changes by the minute. | <img src="docs/lineups.png" alt="The two elevens"><br>**Line-ups.** Who plays, their numbers and the formation, on a pitch. |
| <img src="docs/clipboard.png" alt="The Clipboard tab"><br>**Clipboard.** The last things you copied, one click from being copied again. | <img src="docs/prayer.png" alt="The day's prayer times"><br>**Prayer times.** The day's times, an alert before and at the adhan, and dhikr, du'a and Qur'an verses. |
| <img src="docs/timer.png" alt="A focus session"><br>**Timer.** Timers, focus sessions and countdowns to your own days. | <img src="docs/sound.png" alt="The volume of each app"><br>**Sound.** The volume of every app, the speaker and the microphone in use, and a mute key. |
| <img src="docs/system.png" alt="The computer's numbers"><br>**System.** Internet speed, battery, processor, graphics card, memory and brightness. | <img src="docs/notes.png" alt="Quick notes"><br>**Notes.** A quick note from anywhere with Ctrl + Alt + N. |
| <img src="docs/alerts.png" alt="The notifications that came"><br>**Alerts.** The notifications that came, in one tab, and a green dot on the closed notch until you have seen them, for five minutes at most. | |

The pin beside the gear keeps the notch open until you press it again. The bell beside the pin keeps other apps'
notifications off the notch until you press it again.

### Where you want it, and as big as you want

<img src="docs/side.png" width="860" alt="The tall panel on the side of the screen, with a song, the matches, the system and the timer">

New in 2.5.0:

- **Three pieces** when it opens at the top: the time, the next prayer and the match, then the tab you chose, then all the tools with
  the brightness and the volume. The one-card look of before is still in Settings: **Open notch**, **Old look**.
- **A tall panel** when it stands on the side of the screen.
- **Out of the way of your browser**: there it waits at the bottom, on the side, or as a thin line over the tabs, as
  you choose. Rest on it for a second or click it, and it opens.
- **Drag it anywhere** and it snaps to the nearest edge and stays there. The desktop and the browser each keep their own place.
- **Four sizes**, from 70% to 130%: closed and open, on the desktop and over a browser.
- **Its colour** is yours to choose.

### Themes that move with the song

<img src="docs/themes.png" alt="Six themes: Electric, Liquid chrome, Black hole, Neon city, Flares and Melting balls">

Six themes that move with what you play, beside the clear glass and the quiet ones. New in 2.3.0. They use a little
more of the processor while the notch is open.

### Between your phone and your PC

<img src="docs/phone.png" width="560" alt="A code for the phone's camera">

Press **Send and receive** in the Clipboard tab and point your phone's camera at the code. A page opens in the
phone's own browser, with nothing to install, and works both ways over your Wi-Fi: it sends photos, videos, files
and text to your PC, and saves on the phone what your PC sends. What comes to the PC lands in `Downloads\Notchy`.

To send from the PC, press **Choose files** beside the code, or drop files on the notch at any time.

<img src="docs/to-phone.png" width="560" alt="A code that brings the PC's files to the phone">

<img src="docs/came.png" width="560" alt="A photo that came from the phone">

### Record the screen

<img src="docs/recording.png" width="560" alt="The closed notch while it records">

Ctrl + Alt + R, choose a part of the screen or all of it, with or without the sound and the microphone. The
notch shows the time and a stop button, and is not in the video itself.

### And on the closed notch

<img src="docs/song.png" width="560" alt="The closed notch while a song plays, with the dot of a new notification">

**The closed notch has looks** to choose from in Settings, beside the classic one: eyes that look toward your mouse and
sleep when you are away, plain black, a ring for the battery, the next prayer or the timer, a cat, a line that moves
with the song, your team's match of the day, smoked glass, and the song's colour. Whichever you choose, a song and new
notifications still show on it.

<img src="docs/looks.png" width="560" alt="The looks of the closed notch">

**A goal** sends the club's colours across the notch, then the new score.

<img src="docs/goal-band.png" width="560" alt="A band in the club's colours at a goal">

**A notification** comes on a card of clear glass. Rest the mouse on it to read a long message whole. New in 2.4.0.

<img src="docs/notification.png" width="560" alt="A message on a glass card">

**Claude Code**: whether it is working, waiting for you, or done.

<img src="docs/claude.png" width="560" alt="The closed notch while Claude Code works">

**Over a full-screen game**: frames a second and the temperatures, with nothing behind them.

<img src="docs/game.png" width="560" alt="Small figures at the top of the screen">

- What [Claude Code](https://claude.com/claude-code) is doing on this PC: working, waiting for you, or done.
- Turn the wheel on it for the volume, drag it sideways for the next or the last song.
- Other apps' notifications show on it, sized to the message.
- Over a browser it moves out of the way, and over a full-screen game or film it hides.
- Over a full-screen game it leaves only small figures: frames a second and the temperatures of the graphics card
  and the processor (this one is approximate). Nothing is put into the game. New in 2.1.0; it can be turned off in
  Settings.
- **Boost**, in the System tab: the programs behind give their memory back to Windows (none is closed, and the
  one in front is left alone), and files older than a day leave your temp folder. No administrator rights.

| Keys | |
|---|---|
| Ctrl + Alt + I | open it and keep it open, or close it |
| Ctrl + Alt + N | write a note |
| Ctrl + Alt + K | mute the microphone |
| Ctrl + Alt + R | record the screen |

### Settings

Nine tabs along the top. The last, **Support**, is new in 2.5.1: ways to support Notchy if you like (it stays free), and a
place to write about a problem or an idea.

<img src="docs/settings.png" alt="The closed looks and the themes in Settings">

## Install

Download [`Notchy.exe`](https://github.com/VboGamal/notchy/releases/latest/download/Notchy.exe) and run it. It is
a single file with no installer (every version is in the [releases](https://github.com/VboGamal/notchy/releases)). The file is not signed, so Windows may ask before it runs it the
first time: **More info**, then **Run anyway**. To start it with Windows, turn that on in its Settings.

The first time you press **Send and receive**, Windows Firewall asks whether Notchy may receive on your network.
Allow it for the kind of network you are on (Windows calls most home Wi-Fi public).

Settings are kept in `%APPDATA%\notchy-native`.

From 2.0.1 on, Notchy tells you on the notch when a new version is out. It is downloaded and installed only
when you press **Update**; **Later** asks again the next day. The version before stays beside it as `.old`.
To stop being asked, turn off **Tell me about new versions** in Settings.

## Privacy

Notchy has no account, no server of its own, and sends nothing about you unless you write to us (the last line below). It reaches only what its
features need:

- the weather and your rough place when none is saved: open-meteo.com, geojs.io, ipapi.co, ipwho.is
- matches, standings and crests: ESPN's public feed, and 365Scores' for the Egyptian league and its clubs
- lyrics: lrclib.net, with the song's title and artist
- the mini player: YouTube, when you open it
- whether the internet works: Microsoft's own check
- whether there is a newer version, once a day: this repository's releases on GitHub
- what you write in Settings, **Support**, only when you press **Send**: a Google Form. With it go your contact, if you
  type one, and the version, the Windows build and the last error, unless you turn that off

What Claude Code is doing is read from the small state file it keeps on your PC: its state and the time, nothing of
your conversations. Nothing of it is sent or saved, and it can be turned off in Settings.

The page for your phone exists only while you use it, at a new random address each time, and answers the first
phone that opens it and no other. It is plain http inside your own network, so use it on a Wi-Fi you trust.

## Build

[Rust](https://rustup.rs) with the MSVC toolchain, on Windows:

```powershell
cd nova-next
cargo build --release -p notchy-native    # target\release\notchy-native.exe
cargo test --release -p notchy-native
```

`nova-next\release.ps1` makes the exe of a release, without the paths of the computer it was made on, and
signs it for the updates. The signing key isn't in the repository: in a fork, put your own public key and
address in `crates/notchy-native/src/update.rs`. The
Settings window and the mini player use WebView2, which is part of Windows 11.

## Licence

Notchy is a modified version of [Nova Island](https://github.com/nova-tech-kit/nova-island),
Copyright © 2026 AmerTech. The changes, from December 2026 on, are Copyright © 2026 Ahmad Gamal Eldin
([VboGamal](https://github.com/VboGamal)): a new look and name, a new notch written without a browser, and the
features above. Notchy is not made or endorsed by AmerTech.

You may copy and change Notchy under its licence. Whoever passes it on has to keep these names and the licence, say
what they changed, and give the source.

Like the original it is free software under the [GNU General Public License v3.0](LICENSE), and comes with no
warranty.

The Qur'an font in `fonts/` (KFGQPC HAFS Uthmanic Script by the King Fahd Glorious Quran Printing Complex) is
included unmodified under its own licence, see [fonts/KFGQPC-LICENSE.txt](fonts/KFGQPC-LICENSE.txt). The Aref
Ruqaa font in `nova-next/assets/fonts/` is under the SIL Open Font License, see
[OFL.txt](nova-next/assets/fonts/OFL.txt).

The names and crests of clubs and leagues belong to their owners. Notchy is not connected to them, to ESPN or to 365Scores.
Everything in the pictures above is made up.
