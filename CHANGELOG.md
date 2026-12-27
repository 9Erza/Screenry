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
