# Changelog

[**English**](CHANGELOG.md) · [Polski](CHANGELOG.pl.md)

All notable changes to Screenry are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-27

### Added

- Monitor profiles: save the current layout (screens on or off, resolution, refresh rate, rotation, position, main
  screen) under a name, then switch, rename, update and delete it.
- Safe switching: Windows checks a layout first, the result is read back, and a new or changed profile needs a
  confirmation within 15 seconds. A switch interrupted by a crash is undone at the next start.
- A small window (left click on the tray icon): arrange screens by dragging, with a magnet on Shift; turn screens on or
  off, choose the main one, set resolution and refresh rate. Screens turned off are shown crossed out.
- Your own shortcuts for every profile and for turning all screens on, never two the same. "Turn off all monitors"
  has its own shortcut, inactive until you switch it on.
- Tray menu with profiles, "Undo last switch", "Turn on all screens" and "Start with Windows".
- Export and import of profiles; exports leave monitor serial numbers out unless you choose to keep them.
- Commands: `--save`, `--profiles`, `--apply`, `--restore-all`, `--displays`, `--report`.
- Diagnostic report for bug reports, without monitor serial numbers.
- English and Polish. No account, no telemetry, no network.
- Two downloads: an installer (current user, no administrator rights) and a portable single `.exe`.
