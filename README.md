<div align="center">

# Screenry

**Monitor profiles that switch safely.**

Save how your screens are set up, then change the whole layout with one click or one shortcut.

[**English**](README.md) · [Polski](README.pl.md)

[![CI](https://github.com/9Erza/Screenry/actions/workflows/ci.yml/badge.svg)](https://github.com/9Erza/Screenry/actions/workflows/ci.yml)
![Windows](https://img.shields.io/badge/Windows-11-0078D4?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-stable-B7410E?style=flat-square)
[![License](https://img.shields.io/badge/license-GPL--3.0-2EA44F?style=flat-square)](NOTICE.md)
[![Release](https://img.shields.io/github/v/release/9Erza/Screenry?style=flat-square&color=EAB45D)](https://github.com/9Erza/Screenry/releases/latest)

[Website](https://erza.studio/screenry/) · [**Download**](https://github.com/9Erza/Screenry/releases/latest) · [Screenshots](#screenshots) · [How to use it](#how-to-use-it) · [Roadmap](#roadmap) · [Plan](docs/PLAN.md) · [Security](SECURITY.md) · [Support the project](https://buymeacoffee.com/9erza)

</div>

*Based on Screenry by Erza — https://github.com/9Erza/Screenry — https://erza.studio*

> [!NOTE]
> **This is the first version.** So far it has been tried on one computer with three DisplayPort monitors. If it works
> or fails on yours, please [tell us](https://github.com/9Erza/Screenry/issues).

## Screenshots

<table>
  <tr>
    <td width="33%" valign="top"><img src="docs/images/screens-en.png" alt="Arrange the screens"></td>
    <td width="33%" valign="top"><img src="docs/images/shortcuts-en.png" alt="Your shortcuts"></td>
    <td width="33%" valign="top"><img src="docs/images/profiles-en.png" alt="Profiles"></td>
  </tr>
</table>

<p align="center"><img src="docs/images/about-en.png" alt="About Screenry" width="50%"></p>

---

## What is Screenry?

One layout for work, another for games, a third for films on the TV. Windows makes you click through its settings
every time. Screenry saves each layout as a named profile: which screens are on, their resolution, refresh rate,
rotation, position and which one is the main screen.

It is a small native program that sits in the tray, works offline and is built never to leave you with a black screen.

## What works now

- **Profiles:** save the current layout under a name, switch to it, update it, delete it.
- **Safe switching:** Windows checks a layout before it is applied, and Screenry reads the result back. A new or changed
  profile shows a 15-second countdown on every screen; without an answer the previous layout returns. If Screenry is
  stopped in the middle, the next start brings the previous layout back.
- **Reliable monitor matching:** a profile describes a specific monitor, not "display 2". If Screenry cannot tell two
  screens apart, it changes nothing and says why.
- **One small window** (left click on the icon): arrange the screens by dragging, choose the main one, turn screens on
  or off, set resolution and refresh rate. Applying asks for the same 15-second confirmation.
- **Profiles in the window:** switch, rename, update, export, import and delete.
- **Turn off all monitors** to sleep them; the mouse or a key wakes them. The shortcut for it is off until you tick it
  in the "Shortcuts" tab.
- **Your own shortcuts** for profiles and for turning every screen on or off; two functions never share one.
- **Magnet:** hold `Shift` while dragging a screen to line up edges, corners and middles.
- **Start with Windows**, switched on in the settings window or the tray menu.
- **Export and import** of profiles, for a backup or another computer.
- **Tray menu and global shortcuts**, "Undo last switch" and an emergency shortcut that turns every screen on.
- **Commands** for scripts and a Stream Deck.
- **English and Polish**, one soft light theme (high contrast follows Windows).
- **Private:** no account, no telemetry, no network.

## How to use it

You need Windows 11. No administrator rights are needed. There are two files to choose from:

- `screenry-…-windows-x64-setup.exe`: the installer. It installs for your user account and adds a Start menu entry.
- `screenry-…-windows-x64-portable.exe`: the program itself, one file. Put it where it can stay and run it.

Get them from the [latest release](https://github.com/9Erza/Screenry/releases/latest); each has a SHA-256 checksum next to it. The files are not code-signed, so
Windows may show "Windows protected your PC": choose "More info", then "Run anyway".

Screenry lives next to the clock (the icon may be hidden behind the arrow). A left click opens the window, a right click
the menu. Set your screens up in the window or in Windows, choose "Save current layout..." and type a name. Repeat for
the next layout.

| Shortcut | What it does |
| --- | --- |
| `Ctrl+Alt+1` to `Ctrl+Alt+9` | switch to a profile (each new profile gets the next free one) |
| `Ctrl+Alt+0` | turn on all screens |
| `Ctrl+Alt+Shift+0` | turn off all monitors (only when made active) |
| `Enter` / `Esc` during the countdown | keep the new layout / go back |

These are the defaults. Change or remove them in the window, tab "Shortcuts".

| Command | What it does |
| --- | --- |
| `screenry --save <name>` | save the current layout as a profile |
| `screenry --profiles` | list the profiles |
| `screenry --apply <name>` | switch to a profile |
| `screenry --restore-all` | turn on every connected monitor |
| `screenry --displays` | list the connected monitors, changes nothing |
| `screenry --report` | print the diagnostic report |

Profiles are text files in `%APPDATA%\Screenry\profiles`. They contain the serial numbers of your monitors, so think
before you share them. "Export..." in the window leaves them out unless you choose the other file type. A profile imported
without them asks for confirmation at every switch, and two monitors of the same model cannot be told apart.
"Start with Windows" runs `screenry.exe` from where it is now, so put it in a permanent folder first. The log is in `%LOCALAPPDATA%\Screenry` and has no serial numbers.

## Something went wrong?

- A screen stays dark: press `Ctrl+Alt+0` to turn on every screen.
- Report the problem at <https://github.com/9Erza/Screenry/issues>. In the window, tab "Settings", choose "Diagnostic report..."
  (or run `screenry --report > report.txt`) and attach the file. It lists your Windows build, graphics card, monitors,
  profiles and the last lines of the log, and no monitor serial numbers. It does contain your profile names, so read it
  before you send it.
- Security problems: see [SECURITY.md](SECURITY.md).

To remove Screenry: an installed copy is removed in Windows, "Installed apps". For the portable file, untick "Start
with Windows", choose "Quit" and delete the file. Profiles stay in `%APPDATA%\Screenry` and the log in
`%LOCALAPPDATA%\Screenry`; delete them by hand if you do not want them.

## Build it yourself

You need [Rust](https://rustup.rs) and the C++ build tools of Visual Studio.

```powershell
git clone https://github.com/9Erza/Screenry.git
cd Screenry
cargo build --release
.\target\release\screenry.exe
```

## Known limits

- Duplicated screens (the same picture on two monitors) cannot be saved yet. Screenry says so.
- HDR, sound devices and the text size (DPI) are not part of a profile.
- Every monitor of a profile has to be connected, also the ones it turns off.
- Two monitors of the same model without serial numbers have to stay on the same ports.
- In a Remote Desktop session it changes nothing.

## Roadmap

| When | What |
| --- | --- |
| Next | Fixes from your reports; testing on more hardware |
| 1.0 | **Rules:** a profile for a game, a dock or a connected monitor, and back again afterwards; "run with profile"; Microsoft Store and winget |
| Later | **Sound per profile:** choose the speakers and microphone together with the screens, or a profile for sound alone |
| After 1.0 | **macOS**, and maybe **Linux**, with the features those systems allow |

Windows 11 comes first. The design and the stages are in [docs/PLAN.md](docs/PLAN.md). These are plans, not promises.

## Related projects

- **[Affix](https://github.com/9Erza/Affix):** feather-light CPU affinity manager for Windows.
- **[FrameHub](https://github.com/9Erza/FrameHub):** gaming and performance control with per-game profiles.

## Author & support

Made by **[Eryk / 9Erza](https://github.com/9Erza)** · **[erza.studio](https://erza.studio)**

- Source code: <https://github.com/9Erza/Screenry>
- Support development (voluntary): <https://buymeacoffee.com/9erza>

## License

Screenry is free and open source under the **[GNU GPL v3](LICENSE)** with an attribution requirement
([NOTICE.md](NOTICE.md)). In short: you may use, study, change and share it; every shared version must stay
open source under the same license, be marked as modified, and keep the credit
*"Based on Screenry by Erza — https://github.com/9Erza/Screenry — https://erza.studio"* in its About screen and README.

© 2026 Erza


