// SPDX-License-Identifier: GPL-3.0-only
//! Windows: reads the displays through the documented API. Changes nothing.

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DICS_FLAG_GLOBAL, DIREG_DEV, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVINFO_DATA,
    SetupDiCreateDeviceInfoList, SetupDiDestroyDeviceInfoList, SetupDiGetDeviceInterfaceDetailW,
    SetupDiOpenDevRegKey, SetupDiOpenDeviceInterfaceW,
};
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
    QDC_ALL_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{
    ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_DATA, ERROR_SUCCESS, LUID, WIN32_ERROR,
};
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::Win32::Graphics::Gdi::DISPLAYCONFIG_PATH_ACTIVE;
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RegCloseKey,
    RegGetValueW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
use windows::core::{PCWSTR, PWSTR, w};

use crate::core::display::{self, Monitor, RawMode, RawMonitor, RawPath};

/// Every connected monitor, also the ones turned off in Windows.
/// The error is a Windows error code.
pub fn monitors() -> Result<Vec<Monitor>, u32> {
    let (paths, modes) = query().map_err(|e| e.0)?;
    let paths = paths
        .iter()
        .map(|path| raw_path(path, &modes))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.0)?;
    Ok(display::monitors(&paths, describe))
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
        })
    };
    Ok(RawPath {
        adapter: (target.adapterId.HighPart, target.adapterId.LowPart),
        target: target.id,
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
                HighPart: path.adapter.0,
                LowPart: path.adapter.1,
            },
            id: path.target,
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
