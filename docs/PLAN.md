# Screenry – design and plan

Contributor document, English only. Binding safety rules: [SECURITY.md](../SECURITY.md).
Statements marked **(verify)** are assumptions that need a test on real hardware or a check in the documentation.

## 1. Goal

Save the current monitor layout as a named profile and switch between profiles safely, from the tray or with a
shortcut. Small, native, offline. Windows 11 first; macOS and Linux after 1.0.

Added by the owner on 2026-12-27: a small window that arranges the screens by dragging and sets resolution and refresh
rate, and "turn off all monitors" (display sleep, never a layout change).

Not in 1.0: HDR, brightness, audio, input switching, DPI scaling, window positions,
an own scheduler, plug-ins, a system service.

## 2. Resource budget (targets until measured)

| What | Target | How |
| --- | --- | --- |
| Memory in the tray, window closed | ≤ 15 MB private working set | after 10 minutes idle |
| Memory with the window open | ≤ 60 MB | profile list with 10 profiles |
| CPU in the background | < 0.1 % on average | 10 minutes without events |
| Executable size | ≤ 10 MB | release build |
| Window from the tray | ≤ 300 ms | click to first picture |
| Own overhead of a switch | ≤ 100 ms | without driver and monitor time |
| Network connections | 0 | whole session |

## 3. Technology

- **Rust**, stable, one crate, one executable. MSVC toolchain on Windows.
- **Windows API** through the `windows` crate, called directly.
- **UI: plain Win32**, with patterns and code from Affix: tray, menu, small windows, settings, theme, scaling, log.
  Slint with the software renderer was measured in stage 2 (8.7 MB for a trial window alone) and not taken: owner's
  decision. The core never depends on the UI library.
- **Files:** TOML for settings, locales and profiles. One file per profile, with a format version.

Approved dependencies, each added only when first needed: `windows`, `serde`, `toml`, `embed-resource` (build).
Anything else needs the owner's approval.

## 4. Architecture

| Module | Responsibility | System code |
| --- | --- | --- |
| `core::display` | Connected monitors and their modes, from raw system data | no |
| `core::profile` | Profile model, save, load; import and export (stage 2) | no |
| `core::matching` | Which connected monitor is which in the profile | no |
| `core::switch` | The six steps of a safe switch, as a state machine | no |
| `core::rules` | Rules and conflicts (stage 4) | no |
| `platform` | List displays, read, validate and apply a layout, report changes and capabilities | yes |
| `app` | Tray, shortcuts, window, command line, i18n | yes |

- `platform` is one small trait with a Windows implementation and a fake one for tests. macOS and Linux
  implementations are added when they are written, not as empty stubs.
- `core` builds and passes its tests on Windows, macOS and Linux. CI proves only that, never that monitors work.
- Events instead of polling: display change, device change, resume from sleep, shortcuts.
- The window exists only while it is open.

## 5. Display layout on Windows

- Read: `QueryDisplayConfig`, names and connection data: `DisplayConfigGetDeviceInfo`. Serial number: the raw EDID,
  read through SetupAPI with the monitor device path.
- Validate and apply: `SetDisplayConfig` with `SDC_VALIDATE`, then `SDC_APPLY`, both with
  `SDC_USE_SUPPLIED_DISPLAY_CONFIG`. `SDC_SAVE_TO_DATABASE` is used only after confirmation.
- Turn on all screens: `SDC_TOPOLOGY_EXTEND`, the extended desktop that Windows itself knows.
- Reading back: size, position, rotation and refresh rate have to match. The scaling is kept in the profile and sent, but
  not compared: the system may report another value when the picture needs no scaling.
- Duplicated screens (one source, several monitors) stand at the same position. This version refuses to save such a
  layout and says why, but it can return to one.
- A restart before confirmation should bring back the previous layout **(verify)**.
- The call is refused in a remote session, so it cannot be tested over RDP.
- Adapter LUIDs and source or target ids are never stored in a profile as an identity.

### Matching monitors

| Situation | Confidence | Behaviour |
| --- | --- | --- |
| Same EDID model and serial number | certain | switch, also after a port change |
| Same model, only one such monitor in the profile and connected | high | switch |
| Two identical monitors without serials, same ports as saved | high | tell them apart by port |
| Two identical monitors without serials, other ports | low | show numbers on the screens and ask |
| A monitor from the profile is missing | none | do not switch |

Some monitors report an empty, zero or shared serial number. Such a value never counts as a serial number.

A port is the connector type with the number the system gives it. A profile lists every monitor that was connected, also
the ones turned off. When something else is connected as well, or a monitor of the same model has another serial number,
the switch has to be confirmed even if the profile was confirmed before.

### Files

- `%APPDATA%\Screenry\profiles\*.toml`: one profile per file. The main monitor is the one at position 0, 0, as in Windows.
- `%APPDATA%\Screenry\pending.toml`: the layout from before a switch, in the profile format. It exists only from the
  change until the confirmation or the return. Found at a start, it is restored first.
- `%APPDATA%\Screenry\switch.lock`: locked during a switch, so that two copies of Screenry never switch at once.
- `%LOCALAPPDATA%\Screenry\screenry.log`: errors and switches, never a serial number.

## 6. Stages

One stage = one session = one test on the owner's PC. A stage starts only when the exit condition of the previous one is met.

| Stage | Content | Exit condition |
| --- | --- | --- |
| 0 | Repository, build, CI, read-only `screenry --displays` | The list matches Windows settings, also with one monitor turned off |
| 1 | A usable program: profiles, matching, safe switch, emergency restore, fake monitors; tray, shortcuts, countdown | Every forced failure ends in the previous layout; 10 switches in a row on the owner's PC end in the identical layout; a switch interrupted by killing the program is undone at the next start |
| 2 | Autostart, import and export, settings window, Slint measurement | Daily use without the command line; UI decision made |
| 3 | Release 0.1: docs, installer and portable .exe (Inno Setup 6 builds the installer), diagnostic report | 50 switches in a row without an error; works for at least 5 testers with other hardware |
| 4 | Release 1.0: rules, command line, "run with profile", Microsoft Store, winget | No open bug that leaves a user without a picture |
| Later | HDR and brightness, experimental audio, macOS, Linux (KDE Plasma first) | |

## 7. Manual tests (real monitors, never over RDP)

1. `--displays` with all monitors on, then with one turned off in Windows settings.
2. Move a monitor to another port and back.
3. Turn a monitor off with its button during a switch.
4. Sleep and resume; restart during the countdown.
5. Kill Screenry during the countdown.
6. A fullscreen game started after a switch.
7. Two identical monitors, and a dock (testers).

## 8. Origin of the code

Screenry is written from scratch from public system documentation. Do not open, copy or adapt the source code,
interface or graphics of other monitor switching programs, such as MonitorSwitcher, Monitor Profile Switcher or
DisplayMagician. Code from the owner's own Affix may be reused.

## Later (owner, 2026-12-27), not scheduled
Sound devices per profile: an optional playback and recording device switched with a profile, and profiles that change
only sound and leave the monitors alone. Needs a design first (no public Windows API sets the default device).
