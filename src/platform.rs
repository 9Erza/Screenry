// SPDX-License-Identifier: GPL-3.0-only
//! Windows: reads and changes the displays through the documented API
//! (docs/PLAN.md, section 5). When to change them is up to `core::switch`.

use std::os::windows::ffi::OsStrExt as _;
use std::time::Duration;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DICS_FLAG_GLOBAL, DIREG_DEV, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVINFO_DATA,
    SetupDiCreateDeviceInfoList, SetupDiDestroyDeviceInfoList, SetupDiGetDeviceInterfaceDetailW,
    SetupDiOpenDevRegKey, SetupDiOpenDeviceInterfaceW,
};
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE, DISPLAYCONFIG_DEVICE_INFO_HEADER,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_PIXELFORMAT_32BPP, DISPLAYCONFIG_RATIONAL, DISPLAYCONFIG_ROTATION,
    DISPLAYCONFIG_SCALING, DISPLAYCONFIG_SCANLINE_ORDERING_PROGRESSIVE,
    DISPLAYCONFIG_SCANLINE_ORDERING_UNSPECIFIED, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DISPLAYCONFIG_SOURCE_MODE, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DISPLAYCONFIG_TARGET_PREFERRED_MODE, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
    QDC_ALL_PATHS, QueryDisplayConfig, SDC_ALLOW_CHANGES, SDC_APPLY, SDC_SAVE_TO_DATABASE,
    SDC_TOPOLOGY_EXTEND, SDC_USE_DATABASE_CURRENT, SDC_USE_SUPPLIED_DISPLAY_CONFIG, SDC_VALIDATE,
    SET_DISPLAY_CONFIG_FLAGS, SetDisplayConfig,
};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_DATA, ERROR_SUCCESS, LUID,
    POINTL, WIN32_ERROR,
};
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::Win32::Graphics::Gdi::{
    DEVMODEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW, DISPLAYCONFIG_PATH_ACTIVE,
    DISPLAYCONFIG_PATH_MODE_IDX_INVALID, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplayDevicesW,
    EnumDisplaySettingsExW,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, RRF_RT_REG_BINARY,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
use windows::core::{PCWSTR, PWSTR, w};

use crate::core::display::{
    self, Layout, Mode, Monitor, OutputId, RawMode, RawMonitor, RawPath, Scaling,
};
use crate::core::switch::{Action, Platform, PlatformError, Request};

pub struct Windows;

impl Platform for Windows {
    /// Every connected monitor, also the ones turned off in Windows.
    fn monitors(&mut self) -> Result<Vec<Monitor>, PlatformError> {
        if is_remote_session() {
            return Err(PlatformError::Remote);
        }
        let (paths, modes) = query().map_err(code)?;
        let paths = paths
            .iter()
            .map(|path| raw_path(path, &modes))
            .collect::<Result<Vec<_>, _>>()
            .map_err(code)?;
        Ok(display::monitors(&paths, describe))
    }

    fn set(&mut self, request: Request, action: Action) -> Result<(), PlatformError> {
        if is_remote_session() {
            return Err(PlatformError::Remote);
        }
        let how = match action {
            Action::Validate => SDC_VALIDATE,
            Action::Apply => SDC_APPLY,
            Action::Save => SDC_APPLY | SDC_SAVE_TO_DATABASE,
        };
        match request {
            Request::Layout(layout) => set_supplied(layout, false, how),
            Request::Saved => set_kept(how | SDC_USE_DATABASE_CURRENT),
            // Windows takes the last extended desktop it has saved. That one
            // may have a monitor turned off, so the rest is added here.
            Request::All => match set_kept(how | SDC_TOPOLOGY_EXTEND) {
                Ok(()) if action == Action::Validate => Ok(()),
                kept => {
                    let monitors = self.monitors()?;
                    match monitors.iter().all(|m| m.mode.is_some()) {
                        true => kept.map_err(code)?,
                        false => {
                            set_supplied(&display::layout(&monitors), true, how).map_err(code)?
                        }
                    }
                    return Ok(());
                }
            },
        }
        .map_err(code)
    }

    fn modes(&mut self, output: OutputId) -> Vec<(u32, u32, u32)> {
        modes_of(output).unwrap_or_default()
    }

    fn pause(&mut self) {
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// What Windows offers for the screen the monitor shows now. A monitor that is
/// off has only the mode it prefers.
fn modes_of(output: OutputId) -> Option<Vec<(u32, u32, u32)>> {
    let (paths, _) = query().ok()?;
    let ours = |p: &&DISPLAYCONFIG_PATH_INFO| output_of(p) == output;
    let Some(path) = paths.iter().filter(ours).find(|p| is_active(p)) else {
        let path = paths.iter().find(ours)?;
        return preferred_mode(path).map(|m| vec![m]);
    };
    let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
        },
        ..Default::default()
    };
    // SAFETY: the header gives the type and size of the structure around it.
    if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 {
        return None;
    }
    let device = PCWSTR(source.viewGdiDeviceName.as_ptr());
    let mut modes = Vec::new();
    for index in 0.. {
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let number = ENUM_DISPLAY_SETTINGS_MODE(index);
        // SAFETY: `device` is NUL-terminated, `mode` is writable, its size set.
        if !unsafe { EnumDisplaySettingsExW(device, number, &mut mode, Default::default()) }
            .as_bool()
        {
            break;
        }
        let found = (mode.dmPelsWidth, mode.dmPelsHeight, mode.dmDisplayFrequency);
        if mode.dmBitsPerPel == 32 && !modes.contains(&found) {
            modes.push(found);
        }
    }
    Some(modes)
}

fn preferred_mode(path: &DISPLAYCONFIG_PATH_INFO) -> Option<(u32, u32, u32)> {
    let mut preferred = DISPLAYCONFIG_TARGET_PREFERRED_MODE {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE,
            size: size_of::<DISPLAYCONFIG_TARGET_PREFERRED_MODE>() as u32,
            adapterId: path.targetInfo.adapterId,
            id: path.targetInfo.id,
        },
        ..Default::default()
    };
    // SAFETY: as above.
    if unsafe { DisplayConfigGetDeviceInfo(&mut preferred.header) } != 0 {
        return None;
    }
    let rate = preferred.targetMode.targetVideoSignalInfo.vSyncFreq;
    let hz = (f64::from(rate.Numerator) / f64::from(rate.Denominator.max(1))).round();
    Some((preferred.width, preferred.height, hz as u32))
}

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_NAME: PCWSTR = w!("Screenry");

/// The value Windows runs at sign-in: this `.exe`, quoted.
fn run_value() -> std::io::Result<Vec<u16>> {
    let exe = std::env::current_exe()?;
    let quote = u16::from(b'"');
    Ok([quote]
        .into_iter()
        .chain(exe.as_os_str().encode_wide())
        .chain([quote, 0])
        .collect())
}

/// "Start with Windows" is on for this `.exe`.
// shortcut: switching it off in Task Manager is not seen here (that list has no
// documented API); add it if a user is confused by it.
pub fn autostart() -> bool {
    let Ok(wanted) = run_value() else {
        return false;
    };
    let mut buffer = [0u16; 1024];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: `bytes` is the size of `buffer`; only a string is accepted.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_NAME,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    let lower = |text: &[u16]| until_nul(text).to_lowercase();
    read == ERROR_SUCCESS && lower(&buffer) == lower(&wanted)
}

/// Writes or removes the value for the current user. Err: the Windows code.
pub fn set_autostart(on: bool) -> Result<(), u32> {
    let done = if on {
        let value = run_value().map_err(|e| e.raw_os_error().unwrap_or(0) as u32)?;
        // SAFETY: the size is that of the NUL-terminated value.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                RUN_NAME,
                REG_SZ.0,
                Some(value.as_ptr().cast()),
                (value.len() * 2) as u32,
            )
        }
    } else {
        // SAFETY: constant strings.
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_NAME) } {
            ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
            other => other,
        }
    };
    match done {
        ERROR_SUCCESS => Ok(()),
        error => Err(error.0),
    }
}

/// Release builds have no console of their own: borrow the caller's, unless
/// the output is already redirected to a file or a pipe.
pub fn attach_parent_console() {
    use windows::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
    };

    // SAFETY: GetStdHandle takes no pointers.
    let redirected = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }.is_ok_and(|h| !h.is_invalid());
    if !redirected {
        // SAFETY: AttachConsole takes no pointers. Failure (no parent console)
        // only means there is nowhere to print.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

/// The build number, e.g. "26100"; empty when it cannot be read.
pub fn windows_build() -> String {
    let mut buffer = [0u16; 32];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: `bytes` is the size of `buffer`; only a string is accepted.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    match read {
        ERROR_SUCCESS => until_nul(&buffer),
        _ => String::new(),
    }
}

/// The names of the graphics adapters that drive a screen.
pub fn graphics_adapters() -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for index in 0.. {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: `device` is writable and its size is set.
        if !unsafe { EnumDisplayDevicesW(None, index, &mut device, 0) }.as_bool() {
            break;
        }
        let name = until_nul(&device.DeviceString);
        let attached = device.StateFlags.0 & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP.0 != 0;
        if attached && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn until_nul(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// For the log.
pub fn local_time() -> String {
    // SAFETY: no pointers from the caller.
    let t = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

fn code(e: WIN32_ERROR) -> PlatformError {
    PlatformError::Code(e.0)
}

/// One of the layouts Windows keeps itself.
fn set_kept(flags: SET_DISPLAY_CONFIG_FLAGS) -> Result<(), WIN32_ERROR> {
    // SAFETY: no pointers are passed.
    let result = unsafe { SetDisplayConfig(None, None, flags) };
    WIN32_ERROR(result as u32).ok_code()
}

/// Exactly `layout`; with `rest` also every other connected monitor, in a mode
/// and at a place Windows chooses.
fn set_supplied(
    layout: &Layout,
    rest: bool,
    how: SET_DISPLAY_CONFIG_FLAGS,
) -> Result<(), WIN32_ERROR> {
    let (paths, modes) = supplied(layout, rest)?;
    let mut flags = how | SDC_USE_SUPPLIED_DISPLAY_CONFIG;
    if rest {
        flags |= SDC_ALLOW_CHANGES;
    }
    // SAFETY: both slices live for the whole call, and every mode index in
    // `paths` points into `modes` or says that there is none.
    let result = unsafe { SetDisplayConfig(Some(&paths), Some(&modes), flags) };
    WIN32_ERROR(result as u32).ok_code()
}

/// A picture that goes to one or, when duplicated, to several monitors.
struct Source {
    adapter: (i32, u32),
    id: u32,
    /// `None`: Windows chooses it.
    place: Option<(i32, i32)>,
    mode_index: u32,
}

/// One active path per output, each with a source of its own; outputs at the
/// same place share it.
fn supplied(layout: &Layout, rest: bool) -> Result<Config, WIN32_ERROR> {
    let (all, now) = query()?;
    let mut wanted: Vec<(OutputId, Option<Mode>)> =
        layout.iter().map(|(o, m)| (*o, Some(*m))).collect();
    if rest {
        for path in all
            .iter()
            .filter(|p| p.targetInfo.targetAvailable.as_bool())
        {
            let output = output_of(path);
            if !wanted.iter().any(|(o, _)| *o == output) {
                wanted.push((output, None));
            }
        }
    }
    // Outputs that are on already keep their source: they choose first.
    wanted.sort_by_key(|(output, mode)| {
        let on = all.iter().any(|p| is_active(p) && output_of(p) == *output);
        (!on, !mode.is_some_and(|m| m.is_main()))
    });

    let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
    let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = Vec::new();
    let mut sources: Vec<Source> = Vec::new();
    for (output, mode) in wanted {
        let place = mode.map(|m| (m.x, m.y));
        let mut routes = all.iter().filter(|p| output_of(p) == output);
        let shared = sources
            .iter()
            .find(|s| place.is_some() && (s.adapter, s.place) == (output.adapter, place));
        let (route, mode_index) = match shared {
            Some(source) => {
                let route = routes.find(|p| p.sourceInfo.id == source.id);
                (route, source.mode_index)
            }
            None => {
                let free = |p: &&DISPLAYCONFIG_PATH_INFO| {
                    let used = |s: &Source| (s.adapter, s.id) == (output.adapter, p.sourceInfo.id);
                    !sources.iter().any(used)
                };
                let route = routes
                    .filter(free)
                    .min_by_key(|p| (!is_active(p), p.sourceInfo.id));
                let index = match (route, &mode) {
                    (Some(route), Some(mode)) => {
                        modes.push(source_mode(route, mode));
                        modes.len() as u32 - 1
                    }
                    _ => DISPLAYCONFIG_PATH_MODE_IDX_INVALID,
                };
                (route, index)
            }
        };
        let mut path = *route.ok_or(ERROR_INVALID_DATA)?;
        if shared.is_none() {
            sources.push(Source {
                adapter: output.adapter,
                id: path.sourceInfo.id,
                place,
                mode_index,
            });
        }
        let was = raw_path(&path, &now)?.mode;
        path.flags = DISPLAYCONFIG_PATH_ACTIVE;
        path.sourceInfo.Anonymous.modeInfoIdx = mode_index;
        let target = &mut path.targetInfo;
        // SAFETY: without QDC_VIRTUAL_MODE_AWARE the union holds one plain index.
        let signal = now.get(unsafe { target.Anonymous.modeInfoIdx } as usize);
        target.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
        let raw = mode.as_ref().map(raw_mode);
        if let Some(signal) = signal.filter(|_| was.is_some() && was == raw) {
            // The exact signal the monitor gets now. Otherwise Windows finds
            // one for this resolution and refresh rate.
            target.Anonymous.modeInfoIdx = modes.len() as u32;
            modes.push(*signal);
        }
        let refresh = raw.map_or((0, 0), |m| m.refresh);
        target.refreshRate = DISPLAYCONFIG_RATIONAL {
            Numerator: refresh.0,
            Denominator: refresh.1,
        };
        // Windows refuses a refresh rate without an ordering (error 87).
        // shortcut: progressive only; store the ordering if somebody needs an
        // interlaced mode.
        target.scanLineOrdering = match refresh {
            (0, _) => DISPLAYCONFIG_SCANLINE_ORDERING_UNSPECIFIED,
            _ => DISPLAYCONFIG_SCANLINE_ORDERING_PROGRESSIVE,
        };
        target.rotation = DISPLAYCONFIG_ROTATION(raw.map_or(1, |m| m.rotation));
        target.scaling = DISPLAYCONFIG_SCALING(raw.map_or(128, |m| m.scaling));
        paths.push(path);
    }
    Ok((paths, modes))
}

fn is_active(path: &DISPLAYCONFIG_PATH_INFO) -> bool {
    path.flags & DISPLAYCONFIG_PATH_ACTIVE != 0
}

fn output_of(path: &DISPLAYCONFIG_PATH_INFO) -> OutputId {
    let target = &path.targetInfo;
    OutputId {
        adapter: (target.adapterId.HighPart, target.adapterId.LowPart),
        target: target.id,
    }
}

fn source_mode(path: &DISPLAYCONFIG_PATH_INFO, mode: &Mode) -> DISPLAYCONFIG_MODE_INFO {
    let mut info = DISPLAYCONFIG_MODE_INFO {
        infoType: DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
        id: path.sourceInfo.id,
        adapterId: path.sourceInfo.adapterId,
        ..Default::default()
    };
    info.Anonymous.sourceMode = DISPLAYCONFIG_SOURCE_MODE {
        width: mode.width,
        height: mode.height,
        pixelFormat: DISPLAYCONFIG_PIXELFORMAT_32BPP,
        position: POINTL {
            x: mode.x,
            y: mode.y,
        },
    };
    info
}

/// The opposite of what `core::display` does with these numbers.
fn raw_mode(mode: &Mode) -> RawMode {
    RawMode {
        width: mode.width,
        height: mode.height,
        x: mode.x,
        y: mode.y,
        refresh: mode.refresh,
        rotation: match mode.rotation {
            90 => 2,
            180 => 3,
            270 => 4,
            _ => 1,
        },
        scaling: match mode.scaling {
            Scaling::Identity => 1,
            Scaling::Centered => 2,
            Scaling::Stretched => 3,
            Scaling::AspectRatio => 4,
            Scaling::Custom => 5,
            Scaling::Preferred => 128,
        },
    }
}

type Config = (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>);

fn query() -> Result<Config, WIN32_ERROR> {
    // The active paths alone would hide a monitor that is turned off.
    let flags = QDC_ALL_PATHS;
    loop {
        let (mut path_count, mut mode_count) = (0u32, 0u32);
        // SAFETY: both pointers are valid for the whole call.
        unsafe { GetDisplayConfigBufferSizes(flags, &mut path_count, &mut mode_count) }
            .ok_code()?;
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        // SAFETY: the counts are the lengths of the two arrays, which outlive the call.
        let result = unsafe {
            QueryDisplayConfig(
                flags,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };
        if result == ERROR_INSUFFICIENT_BUFFER {
            continue; // The displays changed between the two calls.
        }
        result.ok_code()?;
        paths.truncate(path_count as usize);
        modes.truncate(mode_count as usize);
        return Ok((paths, modes));
    }
}

trait OkCode {
    fn ok_code(self) -> Result<(), WIN32_ERROR>;
}

impl OkCode for WIN32_ERROR {
    fn ok_code(self) -> Result<(), WIN32_ERROR> {
        if self == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(self)
        }
    }
}

fn raw_path(
    path: &DISPLAYCONFIG_PATH_INFO,
    modes: &[DISPLAYCONFIG_MODE_INFO],
) -> Result<RawPath, WIN32_ERROR> {
    let target = &path.targetInfo;
    let mode = if path.flags & DISPLAYCONFIG_PATH_ACTIVE == 0 {
        None
    } else {
        // SAFETY: without QDC_VIRTUAL_MODE_AWARE the union holds one plain index.
        let index = unsafe { path.sourceInfo.Anonymous.modeInfoIdx };
        let info = modes
            .get(index as usize)
            .filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE)
            .ok_or(ERROR_INVALID_DATA)?;
        // SAFETY: infoType says that the union holds a source mode.
        let source = unsafe { info.Anonymous.sourceMode };
        Some(RawMode {
            width: source.width,
            height: source.height,
            x: source.position.x,
            y: source.position.y,
            refresh: (target.refreshRate.Numerator, target.refreshRate.Denominator),
            rotation: target.rotation.0,
            scaling: target.scaling.0,
        })
    };
    Ok(RawPath {
        output: output_of(path),
        available: target.targetAvailable.as_bool(),
        technology: target.outputTechnology.0,
        mode,
    })
}

/// Name, EDID and connector number of the monitor on one output. A failure
/// only means less detail: the monitor itself stays on the list.
fn describe(path: &RawPath) -> RawMonitor {
    let mut name = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
            adapterId: LUID {
                HighPart: path.output.adapter.0,
                LowPart: path.output.adapter.1,
            },
            id: path.output.target,
        },
        ..Default::default()
    };
    // SAFETY: the pointer covers the whole structure, as `size` says, and the
    // header is its first field.
    let result = unsafe { DisplayConfigGetDeviceInfo((&raw mut name).cast()) };
    if result != 0 {
        return RawMonitor::default();
    }
    // SAFETY: both variants of the union are the same 32 bits.
    let flags = unsafe { name.flags.Anonymous.value };
    let text = &name.monitorFriendlyDeviceName;
    let length = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    RawMonitor {
        name: String::from_utf16_lossy(&text[..length]),
        forced: flags & 0b010 != 0, // friendlyNameForced
        // edidIdsValid
        edid_ids: (flags & 0b100 != 0).then_some((name.edidManufactureId, name.edidProductCodeId)),
        connector_instance: name.connectorInstance,
        edid: edid(&name.monitorDevicePath),
    }
}

/// The raw EDID that Windows keeps for the monitor.
fn edid(device_path: &[u16; 128]) -> Option<Vec<u8>> {
    if !device_path.contains(&0) {
        return None;
    }
    // SAFETY: no pointers are passed.
    let devices = unsafe { SetupDiCreateDeviceInfoList(None, None) }.ok()?;
    let edid = edid_in(devices, PCWSTR(device_path.as_ptr()));
    // SAFETY: the list was created above and is not used again.
    let _ = unsafe { SetupDiDestroyDeviceInfoList(devices) };
    edid
}

fn edid_in(devices: HDEVINFO, device_path: PCWSTR) -> Option<Vec<u8>> {
    let mut interface = SP_DEVICE_INTERFACE_DATA {
        cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
        ..Default::default()
    };
    // SAFETY: `device_path` ends with a NUL (checked by the caller) and
    // `interface` has its size set.
    unsafe { SetupDiOpenDeviceInterfaceW(devices, device_path, 0, Some(&mut interface)) }.ok()?;

    let mut device = SP_DEVINFO_DATA {
        cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    };
    let mut size = 0u32;
    // Without a buffer the call reports ERROR_INSUFFICIENT_BUFFER, but still
    // fills in the device, which is all that is needed here.
    // SAFETY: every pointer is valid for the call and the sizes are set.
    let result = unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            devices,
            &interface,
            None,
            0,
            Some(&mut size),
            Some(&mut device),
        )
    };
    if let Err(e) = result
        && e.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
    {
        return None;
    }

    // SAFETY: `device` was filled in by the call above and belongs to `devices`.
    let key = unsafe {
        SetupDiOpenDevRegKey(
            devices,
            &device,
            DICS_FLAG_GLOBAL.0,
            0,
            DIREG_DEV,
            KEY_READ.0,
        )
    }
    .ok()?;
    let edid = read_edid(key);
    // SAFETY: the key was opened above and is not used again.
    let _ = unsafe { RegCloseKey(key) };
    edid
}

fn read_edid(key: HKEY) -> Option<Vec<u8>> {
    // The largest possible EDID: 256 blocks of 128 bytes.
    let mut data = vec![0u8; 256 * 128];
    let mut size = data.len() as u32;
    // SAFETY: `size` is the length of `data` in bytes; both outlive the call.
    let result = unsafe {
        RegGetValueW(
            key,
            None,
            w!("EDID"),
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.ok_code().ok()?;
    data.truncate(size as usize);
    Some(data)
}

/// Remote sessions, as in "Detecting the Remote Desktop Services environment"
/// in the Microsoft documentation: the metric alone misses some of them.
pub fn is_remote_session() -> bool {
    // SAFETY: no pointers.
    if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 {
        return true;
    }
    let (mut local, mut size) = (0u32, size_of::<u32>() as u32);
    // SAFETY: `size` is the size of `local` in bytes; both outlive the call.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SYSTEM\CurrentControlSet\Control\Terminal Server"),
            w!("GlassSessionId"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut local).cast()),
            Some(&mut size),
        )
    };
    let mut own = 0u32;
    // SAFETY: the pointer is valid for the whole call.
    let found = unsafe { ProcessIdToSessionId(std::process::id(), &mut own) };
    read == ERROR_SUCCESS && found.is_ok() && own != local
}

/// First Windows display language, e.g. "pl-PL"; empty when unknown.
pub fn ui_language() -> String {
    let mut buffer = [0u16; 512];
    let mut count = 0u32;
    let mut len = buffer.len() as u32;
    // SAFETY: `len` is the capacity of `buffer` in UTF-16 units and every
    // pointer stays valid for the whole call.
    let result = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut len,
        )
    };
    if result.is_err() {
        return String::new();
    }
    // A list of NUL-terminated names; the first one is the preferred language.
    let first = buffer.split(|&c| c == 0).next().unwrap_or(&[]);
    String::from_utf16_lossy(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes to the registry of the current user and removes it again.
    #[test]
    #[ignore = "changes the registry: run it by hand"]
    fn autostart_goes_on_and_off() {
        let before = autostart();
        set_autostart(true).unwrap();
        assert!(autostart());
        set_autostart(false).unwrap();
        set_autostart(false).unwrap();
        assert!(!autostart());
        set_autostart(before).unwrap();
    }

    /// Asks Windows about layouts for the monitors of this computer. Changes
    /// nothing: `SDC_VALIDATE` only. Run it by hand: CI has no real monitors.
    #[test]
    #[ignore = "needs real monitors, all of them on"]
    fn windows_accepts_our_layouts() {
        let monitors = Windows.monitors().unwrap();
        let layout = display::layout(&monitors);
        let check = |layout: &Layout| Windows.set(Request::Layout(layout), Action::Validate);
        assert_eq!(check(&layout), Ok(()), "the current one");
        for (off, _) in layout.iter().filter(|(_, m)| !m.is_main()) {
            let rest = layout.iter().filter(|(o, _)| o != off).copied().collect();
            assert_eq!(check(&rest), Ok(()), "without {off:?}");
            let all = set_supplied(&rest, true, SDC_VALIDATE);
            assert_eq!(all, Ok(()), "{off:?} where Windows wants it");
        }
        let turned = layout.iter().map(|(o, m)| {
            let refresh = (60, 1);
            (*o, Mode { refresh, ..*m })
        });
        assert_eq!(check(&turned.collect()), Ok(()), "new signals for all");
        assert_eq!(Windows.set(Request::All, Action::Validate), Ok(()));
        assert_eq!(Windows.set(Request::Saved, Action::Validate), Ok(()));
    }
}
