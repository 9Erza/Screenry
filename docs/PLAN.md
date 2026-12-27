# Screenry – design and plan

Contributor document, English only. Binding safety rules: [SECURITY.md](../SECURITY.md).
Statements marked **(verify)** are assumptions that need a test on real hardware or a check in the documentation.

## 1. Goal

Save the current monitor layout as a named profile and switch between profiles safely, from the tray or with a
shortcut. Small, native, offline. Windows 11 first; macOS and Linux after 1.0.

Not in 1.0: a drag-and-drop layout editor, HDR, brightness, audio, input switching, DPI scaling, window positions,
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
- **UI: Slint with the software renderer**, subject to the measurement in stage 1. Slint is offered under
  GPL-3.0-only, among other licenses, which matches this project. If it misses the budget, compare a native Win32
  window (as in Affix) and egui, and let the owner decide. The core never depends on the UI library.
- **Files:** TOML for settings, locales and profiles. One file per profile, with a format version.

Approved dependencies, each added only in the stage that first needs it: `windows`, `serde`, `toml`,
`embed-resource` (build), `slint` (after stage 1), `tray-icon`, `global-hotkey`. Anything else needs the owner's approval.

## 4. Architecture

| Module | Responsibility | System code |
| --- | --- | --- |
| `core::profile` | Profile model, save, load, import, export | no |
| `core::matching` | Which connected monitor is which in the profile | no |
| `core::switch` | The six steps of a safe switch, as a state machine | no |
| `core::rules` | Rules and conflicts (stage 5) | no |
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

## 6. Stages

One stage = one session = one test on the owner's PC. A stage starts only when the exit condition of the previous one is met.

| Stage | Content | Exit condition |
| --- | --- | --- |
| 0 | Repository, build, CI, read-only `screenry --displays` | The list matches Windows settings, also with one monitor turned off |
| 1 | Technical trial: one monitor off and on with automatic return; Slint window and tray measurement | 50 switches in a row without an error; UI decision made |
| 2 | Core: profiles, matching, safe switch, emergency restore, fake monitors | Every forced failure ends in the previous layout |
| 3 | Tray, profile window, shortcuts, autostart, countdown | Daily use without the command line |
| 4 | Release 0.1: docs, portable file, diagnostic report | Works for at least 5 testers with other hardware |
| 5 | Release 1.0: rules, command line, "run with profile", Microsoft Store, winget | No open bug that leaves a user without a picture |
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
