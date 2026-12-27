# Changelog

[**English**](CHANGELOG.md) · [Polski](CHANGELOG.pl.md)

All notable changes to Screenry are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `screenry --displays` lists the connected monitors, also the ones turned off in Windows. It changes nothing.
- Profiles: `screenry --save <name>` keeps the current monitor layout, `--profiles` lists the profiles.
- `screenry --apply <name>` switches to a profile. A new profile has to be confirmed within 15 seconds, or the previous
  layout returns. A switch interrupted by a crash is undone at the next start.
- `screenry --restore-all` turns on every connected monitor.
- Tray program: start `screenry.exe` without arguments, save the current layout and switch between profiles from the menu.
  A new or changed profile shows a 15-second countdown on every screen.
- Shortcuts: Ctrl+Alt+1 to Ctrl+Alt+9 switch to the profiles in menu order, Ctrl+Alt+0 turns on every connected screen.
- "Undo last switch" in the menu returns to the layout from before.
- "Start with Windows" in the tray menu.
- Export and import of profiles in the settings window. Exports leave the monitor serial numbers out unless you choose
  to keep them.
- Settings window ("Settings..." in the tray menu) to switch, rename, update, export, import and delete profiles.
- Diagnostic report for bug reports ("Diagnostic report..." in the settings window, or `screenry --report`), without
  monitor serial numbers.
- A left click on the tray icon opens a small window (a right click the menu): arrange the screens by dragging, choose
  the main one, turn screens on or off, set resolution and refresh rate.
- "Turn off all monitors" (they wake with the mouse or a key) and an optional Ctrl+Alt+Shift+0 for it.
- A choice of language: that of Windows, English or Polish.
- One soft light look for the windows and the menu; in high contrast the colours of Windows.
- Portable zip with the program, the license and the documents. Nothing to install.
