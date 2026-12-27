<div align="center">

# Screenry

**Monitor profiles that switch safely.**

Save how your screens are set up, then change the whole layout with one click or one shortcut.

[**English**](README.md) · [Polski](README.pl.md)

[![CI](https://github.com/9Erza/Screenry/actions/workflows/ci.yml/badge.svg)](https://github.com/9Erza/Screenry/actions/workflows/ci.yml)
![Windows](https://img.shields.io/badge/Windows-11-0078D4?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-stable-B7410E?style=flat-square)
[![License](https://img.shields.io/badge/license-GPL--3.0-2EA44F?style=flat-square)](NOTICE.md)
![Status](https://img.shields.io/badge/status-in%20development-EAB45D?style=flat-square)

[Planned features](#planned-features) · [Plan](docs/PLAN.md) · [Security](SECURITY.md) · [Support the project](https://buymeacoffee.com/9erza)

</div>

> [!NOTE]
> **Screenry is in early development.** There is nothing to download yet.

---

## What is Screenry?

One layout for work, another for games, a third for films on the TV. Windows makes you click through its settings
every time. Screenry is meant to save each layout as a named profile: which screens are on, their resolution,
refresh rate, rotation, position and which one is the main screen.

The idea is a small native program that sits in the tray, works offline and never leaves you with a black screen.

## Planned features

- **Safe switching:** a layout is tested before it is applied, a new one has to be confirmed, and without an answer
  the previous one comes back.
- **Reliable monitor matching:** profiles describe a specific monitor, not "display 2". If Screenry cannot tell two
  screens apart, it asks.
- **Tray and global shortcuts** for quick switching, plus an emergency shortcut that turns every screen on.
- **Rules:** a profile for a game, a dock or a connected monitor, and back again afterwards.
- **Command line** for Stream Deck and scripts.
- **English and Polish** from the first version.
- **Private:** no account, no telemetry, no network unless you click to check for updates.

Windows 11 comes first. macOS and Linux are planned after version 1.0, with the features those systems allow.
The design and the stages are in [docs/PLAN.md](docs/PLAN.md).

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
