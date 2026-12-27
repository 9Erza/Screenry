// SPDX-License-Identifier: GPL-3.0-only
//! The file windows of Windows, to import and export a profile.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;
use std::path::PathBuf;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OPENFILENAMEW,
};
use windows::core::{PCWSTR, PWSTR};

use super::wide;

/// Longer paths are refused by the window itself.
const MAX: usize = 4096;

/// "Open" (`save` false) or "Save as". `kinds` are the entries of the file type
/// list, all of them files ending in `.extension`; `name` is the suggested file
/// name. Returns the file and the chosen kind, or `None` when the user
/// cancelled.
pub fn choose(
    owner: HWND,
    save: bool,
    kinds: &[&str],
    extension: &str,
    name: &str,
) -> Option<(PathBuf, usize)> {
    // "label\0pattern\0...\0\0"
    let mut filter: Vec<u16> = Vec::new();
    for kind in kinds {
        filter.extend(wide(kind));
        filter.extend(wide(&format!("*.{extension}")));
    }
    filter.push(0);
    let extension = wide(extension);
    let mut file = wide(name);
    file.resize(MAX, 0);
    let mut options = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: MAX as u32,
        lpstrDefExt: PCWSTR(extension.as_ptr()),
        Flags: OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        ..Default::default()
    };
    // SAFETY: the structure has its size set; `filter`, `extension` and
    // `file` outlive the call, and `nMaxFile` is the length of `file`.
    let chosen = unsafe {
        if save {
            options.Flags |= OFN_OVERWRITEPROMPT;
            GetSaveFileNameW(&mut options)
        } else {
            options.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut options)
        }
    };
    if !chosen.as_bool() {
        return None;
    }
    let length = file.iter().position(|&c| c == 0)?;
    let path = OsString::from_wide(&file[..length]);
    Some((path.into(), options.nFilterIndex.saturating_sub(1) as usize))
}
