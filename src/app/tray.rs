// SPDX-License-Identifier: GPL-3.0-only
//! Screenry without arguments: one instance per session, a tray icon with its
//! menu, and the global shortcuts. It waits for events and polls nothing.
//!
//! The window is a hidden top-level one, not a message-only one: only a
//! top-level window hears "TaskbarCreated" and changes of the displays.
//!
//! Every action may show a window with a message loop of its own, so messages
//! arrive here while an earlier one is still being handled. That is why the
//! session is borrowed only for one step at a time.

use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND,
    LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_LARGE_ICON, NIIF_USER, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETFOCUS, NIM_SETVERSION, NIN_SELECT, NOTIFY_ICON_DATA_FLAGS,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyWindow, FindWindowW, GetCursorPos, GetMessageW, GetSystemMetrics,
    GetWindowThreadProcessId, HICON, ICONINFO, IDI_APPLICATION, IMAGE_ICON, KillTimer,
    LR_DEFAULTCOLOR, LoadIconW, LoadImageW, MB_ICONERROR, MSG, MessageBoxW, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SM_CXICON, SM_CXSMICON, SetTimer,
    WINDOW_EX_STYLE, WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_HOTKEY,
    WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, w};

use super::cli::VERSION;
use super::i18n::I18n;
use super::keep_layout;
use super::session::Session;
use crate::core::profile::{Entry, MAX_NAME, file_stem};
use crate::core::switch::Step;
use crate::ui::dialog::{self, Press, Spec, Tone};
use crate::ui::draw::Icon;
use crate::ui::{ICON_RESOURCE, dispatch, files, mark, menu, theme, wide};

const MUTEX_NAME: PCWSTR = w!("Local\\9Erza.Screenry");
const CLASS_NAME: PCWSTR = w!("9Erza.Screenry.Tray");
/// A second start asks the first instance to show itself.
const SHOW: PCWSTR = w!("9Erza.Screenry.Show");
/// A command saved a profile.
const PROFILES: PCWSTR = w!("9Erza.Screenry.Profiles");

/// Callback message of the tray icon.
const WM_TRAY: u32 = WM_APP + 1;
/// A command chosen in the tray menu.
const WM_MENU: u32 = WM_APP + 2;
const ICON_ID: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
/// Several display changes in a row are handled once.
const DISPLAYS_TIMER: usize = 1;

const SAVE: u16 = 1;
const UPDATE: u16 = 2;
const DELETE: u16 = 3;
const UNDO: u16 = 4;
const ALL_ON: u16 = 5;
const ABOUT: u16 = 6;
const QUIT: u16 = 7;
/// Never enabled.
const NOTHING: u16 = 8;
const AUTOSTART: u16 = 9;
const EXPORT: u16 = 10;
const IMPORT: u16 = 11;
const SETTINGS: u16 = 12;
/// Position in `Tray::shown_list` added.
const SWITCH_TO: u16 = 1000;
const UPDATE_THIS: u16 = 2000;
const DELETE_THIS: u16 = 3000;
const EXPORT_THIS: u16 = 4000;
/// More profiles than this do not fit into the ID ranges, or on any screen.
const MOST: usize = 999;

const SOURCE_URL: &str = "https://github.com/9Erza/Screenry";
const NOTICE_URL: &str = "https://github.com/9Erza/Screenry/blob/main/NOTICE.md";
const AUTHOR_URL: &str = "https://erza.studio";
const SUPPORT_URL: &str = "https://buymeacoffee.com/9erza";

struct Tray {
    i18n: I18n,
    session: RefCell<Session>,
    window: HWND,
    icon: Cell<HICON>,
    /// The taskbar colour `icon` was drawn for; None = the program icon.
    icon_light: Cell<Option<bool>>,
    large_icon: HICON,
    tooltip: RefCell<String>,
    /// The profiles of the open menu, in its order.
    shown_list: RefCell<Vec<Entry>>,
    menu_at: Cell<POINT>,
    /// Digits of the shortcuts that work now.
    shortcuts: RefCell<Vec<u16>>,
    /// The last problem the user was told about, not to repeat it.
    told: RefCell<String>,
    /// One window with a question at a time.
    asking: Cell<bool>,
    /// The settings window is open, and these are the profiles in it.
    in_settings: Cell<bool>,
    listed: RefCell<Vec<Entry>>,
    show: u32,
    profiles: u32,
    taskbar_created: u32,
}

thread_local! {
    // Set once, and only shared borrows after that, so handling a message may
    // safely start handling another one.
    static TRAY: OnceCell<Tray> = const { OnceCell::new() };
}

/// Copies as much as fits, keeping the final NUL and whole characters.
fn fill(target: &mut [u16], text: &str) {
    let mut at = 0;
    for c in text.chars() {
        let mut units = [0u16; 2];
        let units = c.encode_utf16(&mut units);
        if at + units.len() >= target.len() {
            break;
        }
        target[at..at + units.len()].copy_from_slice(units);
        at += units.len();
    }
    target[at..].fill(0);
}

/// Owns the single-instance mutex.
struct Instance(HANDLE);

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: the handle is owned by this value and closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// None when another instance already runs in this session.
fn single_instance() -> windows::core::Result<Option<Instance>> {
    // SAFETY: the name is a constant NUL-terminated string.
    match unsafe { CreateMutexW(None, false, MUTEX_NAME) } {
        Ok(handle) => {
            // SAFETY: reads the calling thread's last error, set just above.
            let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            let instance = Instance(handle);
            Ok((!existed).then_some(instance))
        }
        // The mutex of an instance with administrator rights cannot be opened.
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => Ok(None),
        Err(e) => Err(e),
    }
}

/// Posts a registered message to the running tray program.
fn tell_running(message: PCWSTR) -> bool {
    // SAFETY: constant strings.
    let Ok(window) = (unsafe { FindWindowW(CLASS_NAME, None) }) else {
        return false;
    };
    let mut pid = 0;
    // SAFETY: `pid` is writable; the other calls carry no pointers but a
    // constant string.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        // Failure only means that its menu does not get the keyboard.
        let _ = AllowSetForegroundWindow(pid);
        let message = RegisterWindowMessageW(message);
        PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)).is_ok()
    }
}

/// For the commands: a running tray program updates its shortcuts.
pub fn profiles_changed() {
    tell_running(PROFILES);
}

/// The program icon, `size` pixels wide.
fn load_icon(instance: HINSTANCE, size: i32) -> HICON {
    // SAFETY: an integer resource ID passed as a pointer, as Windows expects.
    let own = unsafe {
        LoadImageW(
            Some(instance),
            PCWSTR(ICON_RESOURCE as *const u16),
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
    };
    match own {
        Ok(handle) => HICON(handle.0),
        // SAFETY: a stock icon.
        Err(_) => unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default(),
    }
}

/// An icon from `size` x `size` pixels of `0xAARRGGBB`, top row first.
fn icon_from(size: u32, pixels: &[u32]) -> Option<HICON> {
    let side = size as i32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: a complete header; `bits` is writable.
    let color =
        unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    if bits.is_null() || pixels.len() != (size * size) as usize {
        // SAFETY: never selected anywhere.
        let _ = unsafe { DeleteObject(color.into()) };
        return None;
    }
    // SAFETY: the new section holds exactly size x size pixels.
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u32>(), pixels.len()) };
    // The alpha channel rules; the mask stays empty. Rows are word aligned.
    let empty = vec![0u8; (size.div_ceil(16) * 2 * size) as usize];
    // SAFETY: the buffer holds a whole 1-bit bitmap of this size.
    let mask = unsafe { CreateBitmap(side, side, 1, 1, Some(empty.as_ptr().cast())) };
    let icon = ICONINFO {
        fIcon: true.into(),
        hbmMask: mask,
        hbmColor: color,
        ..Default::default()
    };
    // SAFETY: both bitmaps are valid; the icon gets copies.
    let made = unsafe { CreateIconIndirect(&icon) }.ok();
    // SAFETY: created above and never selected.
    unsafe {
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
    }
    made
}

/// What "About" says.
fn about(i18n: &I18n) -> Spec {
    let line = |tone, key: &str| (tone, i18n.t(key).to_owned());
    let link = |key: &str, url| (i18n.t(key).to_owned(), url);
    Spec {
        title: i18n.t("app.name").to_owned(),
        lines: vec![
            line(Tone::Heading, "app.name"),
            (
                Tone::Quiet,
                i18n.t_args("about.version", &[("version", VERSION)]),
            ),
            line(Tone::Text, "about.text"),
            line(Tone::Quiet, "about.license"),
            line(Tone::Quiet, "about.attribution"),
        ],
        links: vec![
            link("about.source", SOURCE_URL),
            link("about.notice", NOTICE_URL),
            link("about.author", AUTHOR_URL),
            link("about.support", SUPPORT_URL),
        ],
        yes: i18n.t("dialog.close").to_owned(),
        ..Spec::default()
    }
}

impl Tray {
    fn text(&self, key: &str) -> String {
        self.i18n.t(key).to_owned()
    }

    fn shortcut(&self, digit: u16) -> String {
        let key = digit.to_string();
        self.i18n.t_args("tray.shortcut", &[("key", &key)])
    }

    // --- the icon ---------------------------------------------------------

    fn data(&self, flags: NOTIFY_ICON_DATA_FLAGS) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: ICON_ID,
            uFlags: flags,
            ..Default::default()
        }
    }

    fn icon_data(&self) -> NOTIFYICONDATAW {
        let mut data = self.data(NIF_MESSAGE | NIF_ICON | NIF_TIP);
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = self.current_icon();
        // The tooltip would cover the open menu: none while it is open.
        if !menu::is_open() {
            data.uFlags |= NIF_SHOWTIP;
            fill(&mut data.szTip, &self.tooltip.borrow());
        }
        data
    }

    /// The mark, drawn again only when the taskbar changes its colour.
    fn current_icon(&self) -> HICON {
        let light = theme::taskbar_light();
        if self.icon_light.get() != Some(light) {
            // SAFETY: no pointers.
            let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32;
            if let Some(made) = icon_from(size, &mark::render(size, light)) {
                let old = self.icon.replace(made);
                // SAFETY: the taskbar copied it; a stock icon just stays.
                let _ = unsafe { DestroyIcon(old) };
                self.icon_light.set(Some(light));
            }
        }
        self.icon.get()
    }

    /// False while there is no taskbar.
    fn add_icon(&self) -> bool {
        let mut data = self.icon_data();
        // SAFETY: `data` is a complete structure with its size set.
        if !unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
            return false;
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: as above.
        let _ = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) };
        true
    }

    fn refresh_icon(&self) {
        // SAFETY: a complete structure with its size set.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.icon_data()) };
    }

    /// A notification next to the icon; it needs no answer.
    fn notify(&self, text: &str) {
        let mut data = self.data(NIF_INFO);
        data.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        data.hBalloonIcon = self.large_icon;
        fill(&mut data.szInfoTitle, &self.text("app.name"));
        fill(&mut data.szInfo, text);
        // SAFETY: as above.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    // --- profiles and shortcuts -------------------------------------------

    /// Reads the profiles again: tooltip, shortcuts, and a word about what is
    /// wrong with them. Returns them with the position of the active one.
    fn refresh(&self) -> (Vec<Entry>, Option<usize>) {
        let (list, active) = {
            let mut session = self.session.borrow_mut();
            let list = session.list();
            let active = session.active(&list);
            (list, active)
        };
        *self.tooltip.borrow_mut() = match active.and_then(|n| list.profiles.get(n)) {
            Some(e) => {
                let name = e.profile.name.as_str();
                self.i18n.t_args("tray.tooltip", &[("name", name)])
            }
            None => self.text("app.name"),
        };
        self.refresh_icon();

        let mut problems = Vec::new();
        if !list.broken.is_empty() {
            for broken in &list.broken {
                let line = format!("profile file {}: {}", broken.file, broken.reason);
                self.session.borrow().log(&line);
            }
            let files: Vec<&str> = list.broken.iter().map(|b| b.file.as_str()).collect();
            let args = [("files", files.join(", "))];
            let args = args.each_ref().map(|(k, v)| (*k, v.as_str()));
            problems.push(self.i18n.t_args("tray.broken_files", &args));
        }
        let taken = self.register_shortcuts(list.profiles.len());
        if !taken.is_empty() {
            let keys: Vec<String> = taken.iter().map(|&d| self.shortcut(d)).collect();
            let keys = keys.join(", ");
            problems.push(self.i18n.t_args("tray.shortcuts_taken", &[("keys", &keys)]));
        }
        let problems = problems.join(" ");
        if *self.told.borrow() != problems {
            if !problems.is_empty() {
                self.notify(&problems);
            }
            *self.told.borrow_mut() = problems;
        }
        (list.profiles, active)
    }

    /// Ctrl+Alt+0 and one digit per profile. Returns the digits another
    /// program has.
    fn register_shortcuts(&self, profiles: usize) -> Vec<u16> {
        let wanted: Vec<u16> = (0..=profiles.min(9) as u16).collect();
        let mut working = self.shortcuts.borrow_mut();
        working.retain(|digit| {
            let keep = wanted.contains(digit);
            if !keep {
                // SAFETY: our own shortcut.
                let _ = unsafe { UnregisterHotKey(Some(self.window), i32::from(*digit)) };
            }
            keep
        });
        let mut taken = Vec::new();
        for digit in wanted {
            if working.contains(&digit) {
                continue;
            }
            let key = u32::from(b'0') + u32::from(digit);
            let modifiers = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            // SAFETY: our own window, no pointers.
            match unsafe { RegisterHotKey(Some(self.window), i32::from(digit), modifiers, key) } {
                Ok(()) => working.push(digit),
                Err(_) => taken.push(digit),
            }
        }
        taken
    }

    // --- the menu ---------------------------------------------------------

    fn menu(&self, at: POINT) {
        self.menu_at.set(at);
        let (profiles, active) = self.refresh();
        let (waiting, can_undo) = {
            let session = self.session.borrow();
            (session.is_waiting(), session.can_undo())
        };
        // During a countdown only what ends it.
        let free = !waiting && !self.asking.get();
        let mut items = self.profile_items(&profiles, SWITCH_TO, active, !waiting);
        if items.is_empty() {
            items.push(self.item(NOTHING, "profile.none", None, false));
        }
        let some = free && !profiles.is_empty();
        let mut save = self.item(SAVE, "tray.save", Some(Icon::Plus), free);
        save.separated = true;
        items.push(save);
        items.push(self.item(UPDATE, "tray.update", Some(Icon::Sliders), some));
        items.push(self.item(DELETE, "tray.delete", Some(Icon::Trash), some));
        items.push(self.item(EXPORT, "tray.export", None, some));
        items.push(self.item(IMPORT, "tray.import", None, free));
        let undo = !waiting && can_undo;
        let mut undo = self.item(UNDO, "tray.undo", Some(Icon::Restore), undo);
        undo.separated = true;
        items.push(undo);
        let mut all_on = self.item(ALL_ON, "tray.all_on", Some(Icon::Monitor), true);
        if self.shortcuts.borrow().contains(&0) {
            all_on.hint = self.shortcut(0);
            all_on.spoken = format!("{} {}", all_on.text, all_on.hint);
        }
        items.push(all_on);
        let on = crate::platform::autostart();
        let tick = on.then_some(Icon::Check);
        let mut autostart = self.item(AUTOSTART, "tray.autostart", tick, true);
        autostart.separated = true;
        if on {
            let name = [("name", autostart.text.as_str())];
            autostart.spoken = self.i18n.t_args("profile.active", &name);
        }
        items.push(autostart);
        let settings = Some(Icon::Sliders);
        items.push(self.item(SETTINGS, "tray.settings", settings, !waiting));
        let about = self.item(ABOUT, "tray.about", Some(Icon::Info), free);
        items.push(about);
        items.push(self.item(QUIT, "tray.quit", Some(Icon::Power), true));
        self.open_menu(profiles, items);
    }

    /// The list for "Update", "Delete" and "Export profile".
    fn pick(&self, first: u16) {
        let (profiles, active) = self.refresh();
        let mut items = self.profile_items(&profiles, first, active, true);
        for item in &mut items {
            item.hint.clear();
        }
        self.open_menu(profiles, items);
    }

    fn open_menu(&self, profiles: Vec<Entry>, items: Vec<menu::Item>) {
        if items.is_empty() {
            return;
        }
        *self.shown_list.borrow_mut() = profiles;
        if let Err(e) = menu::open(self.window, WM_MENU, self.menu_at.get(), items) {
            let line = format!("tray menu not opened: {e}");
            self.session.borrow().log(&line);
        }
        self.refresh_icon();
    }

    fn item(&self, id: u16, key: &str, icon: Option<Icon>, enabled: bool) -> menu::Item {
        menu::Item {
            id,
            text: self.text(key),
            hint: String::new(),
            spoken: self.text(key),
            icon,
            enabled,
            separated: false,
        }
    }

    fn profile_items(
        &self,
        profiles: &[Entry],
        first: u16,
        active: Option<usize>,
        enabled: bool,
    ) -> Vec<menu::Item> {
        let shortcuts = self.shortcuts.borrow();
        let item = |(n, entry): (usize, &Entry)| {
            let name = entry.profile.name.clone();
            let digit = n as u16 + 1;
            let hint = match shortcuts.contains(&digit) {
                true => self.shortcut(digit),
                false => String::new(),
            };
            let on = active == Some(n);
            let said = match on {
                true => self.i18n.t_args("profile.active", &[("name", &name)]),
                false => name.clone(),
            };
            menu::Item {
                id: first + n as u16,
                spoken: format!("{said} {hint}"),
                text: name,
                hint,
                icon: on.then_some(Icon::Check),
                enabled,
                separated: false,
            }
        };
        profiles.iter().take(MOST).enumerate().map(item).collect()
    }

    /// What was chosen in the menu; 0 = dismissed with Esc.
    fn chosen(&self, id: u16) {
        menu::close();
        let entry = |first: u16| {
            let list = self.shown_list.borrow();
            list.get(usize::from(id - first)).cloned()
        };
        match id {
            0 => {
                // The keyboard goes back to the notification area.
                let data = self.data(NOTIFY_ICON_DATA_FLAGS(0));
                // SAFETY: a complete structure with its size set.
                let _ = unsafe { Shell_NotifyIconW(NIM_SETFOCUS, &data) };
            }
            SAVE => self.save(),
            UPDATE => self.pick(UPDATE_THIS),
            DELETE => self.pick(DELETE_THIS),
            EXPORT => self.pick(EXPORT_THIS),
            IMPORT => self.import(),
            UNDO => self.act(Session::undo),
            ALL_ON => self.all_on(),
            AUTOSTART => self.toggle_autostart(),
            SETTINGS => self.settings(),
            ABOUT => {
                self.ask(about(&self.i18n), |_| Ok(()));
            }
            QUIT => {
                // SAFETY: our own window.
                let _ = unsafe { DestroyWindow(self.window) };
            }
            EXPORT_THIS.. => self.export(entry(EXPORT_THIS)),
            DELETE_THIS.. => self.delete(entry(DELETE_THIS)),
            UPDATE_THIS.. => self.update(entry(UPDATE_THIS)),
            SWITCH_TO.. => {
                if let Some(entry) = entry(SWITCH_TO) {
                    self.act(|session| session.switch(&entry));
                }
            }
            _ => {}
        }
    }

    // --- actions ----------------------------------------------------------

    /// One switch from start to end, with the countdown when it needs one.
    fn act(&self, start: impl FnOnce(&mut Session) -> Result<Step, String>) {
        let started = start(&mut self.session.borrow_mut());
        let result = match started {
            Ok(Step::Confirm) => {
                // "Turn on all screens" ends the switch meanwhile.
                let open = || self.session.borrow().is_waiting();
                let kept = keep_layout(&self.i18n, open);
                let mut session = self.session.borrow_mut();
                match (session.is_waiting(), kept) {
                    (false, _) => Ok(()),
                    (true, true) => session.keep(),
                    (true, false) => session.go_back(),
                }
            }
            Ok(Step::Done | Step::Unchanged) => Ok(()),
            Err(problem) => Err(problem),
        };
        if let Err(problem) = result {
            self.notify(&problem);
        }
        self.refresh();
    }

    fn all_on(&self) {
        let result = self.session.borrow_mut().restore_all();
        if let Err(problem) = result {
            self.notify(&problem);
        }
        self.refresh();
    }

    /// The settings window, until it is closed. The tray keeps working.
    fn settings(&self) {
        if self.in_settings.replace(true) {
            return dialog::raise_panel();
        }
        let text = |key| self.text(key);
        let spec = Spec {
            title: text("app.name"),
            lines: vec![(Tone::Heading, text("settings.profiles"))],
            list: Some(dialog::List {
                for_row: [
                    "settings.switch",
                    "settings.rename",
                    "settings.update",
                    "settings.export",
                    "settings.delete",
                ]
                .map(text)
                .into(),
                other: ["tray.save", "tray.import"].map(text).into(),
                check: text("tray.autostart"),
            }),
            yes: text("dialog.close"),
            ..Spec::default()
        };
        let content = || {
            let (profiles, active) = self.refresh();
            let row = |(n, entry): (usize, &Entry)| {
                let name = entry.profile.name.as_str();
                match active == Some(n) {
                    true => self.i18n.t_args("profile.active", &[("name", name)]),
                    false => name.to_owned(),
                }
            };
            let rows = profiles.iter().enumerate().map(row).collect();
            *self.listed.borrow_mut() = profiles;
            (rows, crate::platform::autostart())
        };
        dialog::panel(spec, content, |press| match press {
            Press::Row(what, row) => {
                let entry = self.listed.borrow().get(row).cloned();
                match what {
                    0 => {
                        if let Some(entry) = entry {
                            self.act(|session| session.switch(&entry));
                        }
                    }
                    1 => self.rename(entry),
                    2 => self.update(entry),
                    3 => self.export(entry),
                    _ => self.delete(entry),
                }
            }
            Press::Other(0) => self.save(),
            Press::Other(_) => self.import(),
            Press::Check => self.toggle_autostart(),
        });
        self.in_settings.set(false);
    }

    fn rename(&self, entry: Option<Entry>) {
        let Some(entry) = entry else { return };
        let spec = Spec {
            field: Some(MAX_NAME),
            ..self.question("rename", &entry.profile.name)
        };
        let accept = |name: &str| self.session.borrow_mut().rename(&entry, name);
        if self.ask(spec, accept) {
            self.refresh();
        }
    }

    /// A file window, under the same rule as a question.
    fn file(&self, save: bool, kinds: &[&str], name: &str) -> Option<(PathBuf, usize)> {
        if self.asking.get() || self.session.borrow().is_waiting() {
            return None;
        }
        self.asking.set(true);
        let chosen = files::choose(self.window, save, kinds, name);
        self.asking.set(false);
        chosen
    }

    fn export(&self, entry: Option<Entry>) {
        let Some(entry) = entry else { return };
        // The serial numbers stay here unless the second kind is chosen.
        let kinds = [self.text("export.without"), self.text("export.with")];
        let kinds = kinds.each_ref().map(String::as_str);
        let name = format!("{}.toml", file_stem(&entry.profile.name));
        if let Some((file, kind)) = self.file(true, &kinds, &name) {
            let result = self.session.borrow_mut().export(&entry, &file, kind == 1);
            self.notify(&result.unwrap_or_else(|problem| problem));
        }
    }

    fn import(&self) {
        let kind = self.text("import.kind");
        if let Some((file, _)) = self.file(false, &[&kind], "") {
            let result = self.session.borrow_mut().import(&file);
            self.notify(&result.unwrap_or_else(|problem| problem));
            self.refresh();
        }
    }

    fn toggle_autostart(&self) {
        if let Err(code) = crate::platform::set_autostart(!crate::platform::autostart()) {
            let code = code.to_string();
            self.session
                .borrow()
                .log(&format!("autostart: Windows error {code}"));
            self.notify(
                &self
                    .i18n
                    .t_args("tray.autostart_failed", &[("code", &code)]),
            );
        }
    }

    /// Shows a window with a question, one at a time and never on top of a
    /// countdown, which would have to wait for it.
    fn ask(&self, spec: Spec, accept: impl FnMut(&str) -> Result<(), String>) -> bool {
        if self.asking.get() || self.session.borrow().is_waiting() {
            return false;
        }
        self.asking.set(true);
        let yes = dialog::show(spec, accept);
        self.asking.set(false);
        yes
    }

    fn question(&self, about: &str, name: &str) -> Spec {
        let key = |part: &str| format!("{about}.{part}");
        Spec {
            title: self.text("app.name"),
            lines: vec![
                (
                    Tone::Heading,
                    self.i18n.t_args(&key("heading"), &[("name", name)]),
                ),
                (Tone::Text, self.text(&key("text"))),
            ],
            yes: self.text(&key("yes")),
            no: self.text("dialog.cancel"),
            ..Spec::default()
        }
    }

    fn save(&self) {
        let possible = self.session.borrow_mut().check_layout();
        if let Err(problem) = possible {
            return self.notify(&problem);
        }
        let spec = Spec {
            field: Some(MAX_NAME),
            ..self.question("save", "")
        };
        let mut saved = String::new();
        let accept = |name: &str| {
            saved = self.session.borrow_mut().save(name)?;
            Ok(())
        };
        if self.ask(spec, accept) {
            self.notify(&saved);
            self.refresh();
        }
    }

    fn update(&self, entry: Option<Entry>) {
        let Some(entry) = entry else { return };
        let name = entry.profile.name.as_str();
        if self.ask(self.question("update", name), |_| Ok(())) {
            let result = self.session.borrow_mut().update(&entry);
            let done = || self.i18n.t_args("update.done", &[("name", name)]);
            self.notify(&result.map_or_else(|problem| problem, |()| done()));
            self.refresh();
        }
    }

    fn delete(&self, entry: Option<Entry>) {
        let Some(entry) = entry else { return };
        let spec = Spec {
            danger: true,
            ..self.question("delete", &entry.profile.name)
        };
        if self.ask(spec, |_| Ok(())) {
            let result = self.session.borrow_mut().delete(&entry);
            if let Err(problem) = result {
                self.notify(&problem);
            }
            self.refresh();
        }
    }

    // --- messages ---------------------------------------------------------

    /// Something happened to the tray icon.
    fn icon_event(&self, w: WPARAM, l: LPARAM) {
        // Version 4: the event is in LOWORD(lParam), the point in wParam.
        match (l.0 as u32) & 0xFFFF {
            WM_CONTEXTMENU | NIN_SELECT | NIN_KEYSELECT => self.menu(POINT {
                x: i32::from(w.0 as u16 as i16),
                y: i32::from((w.0 >> 16) as u16 as i16),
            }),
            _ => {}
        }
    }

    fn hotkey(&self, digit: usize) {
        menu::close();
        if digit == 0 {
            return self.all_on();
        }
        let entry = {
            let session = self.session.borrow();
            session.list().profiles.into_iter().nth(digit - 1)
        };
        if let Some(entry) = entry {
            self.act(|session| session.switch(&entry));
        }
    }

    /// Handles one message; None = not ours.
    fn handle(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            WM_TRAY => self.icon_event(w, l),
            // The tooltip comes back.
            WM_MENU if w.0 == menu::CLOSED => self.refresh_icon(),
            WM_MENU => self.chosen(w.0 as u16),
            WM_HOTKEY => self.hotkey(w.0),
            WM_DISPLAYCHANGE => {
                // SAFETY: our own window; starts again with every change.
                unsafe { SetTimer(Some(self.window), DISPLAYS_TIMER, 500, None) };
            }
            WM_TIMER if w.0 == DISPLAYS_TIMER => {
                // SAFETY: our own timer.
                let _ = unsafe { KillTimer(Some(self.window), DISPLAYS_TIMER) };
                // The menu shows the state from before.
                menu::close();
                self.refresh();
            }
            // Windows switched the colour of the taskbar.
            WM_SETTINGCHANGE => {
                self.refresh_icon();
                return None;
            }
            WM_DESTROY => {
                menu::close();
                let data = self.data(NOTIFY_ICON_DATA_FLAGS(0));
                // SAFETY: a complete structure with its size set.
                let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
                // SAFETY: no pointers.
                unsafe { PostQuitMessage(0) };
            }
            m if m == self.show => {
                let mut at = POINT::default();
                // SAFETY: `at` is writable.
                let _ = unsafe { GetCursorPos(&mut at) };
                self.menu(at);
            }
            m if m == self.profiles => {
                self.refresh();
            }
            m if m == self.taskbar_created => {
                self.add_icon();
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let handled = TRAY.with(|cell| cell.get().and_then(|tray| tray.handle(message, w, l)));
    match handled {
        Some(result) => result,
        // SAFETY: the arguments are passed on unchanged. This includes
        // WM_CLOSE, which destroys the window and so quits cleanly.
        None => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

fn create_window() -> windows::core::Result<(HWND, HINSTANCE)> {
    // SAFETY: the handle of the running program.
    let instance: HINSTANCE = unsafe { GetModuleHandleW(None) }?.into();
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    // SAFETY: the class structure is complete and its strings are constants.
    if unsafe { RegisterClassW(&class) } == 0 {
        return Err(windows::core::Error::from_thread());
    }
    // SAFETY: a registered class; the window is never shown.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS_NAME,
            None,
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }?;
    Ok((window, instance))
}

/// Asks the running instance to show itself; it may still be starting.
fn show_running() -> bool {
    (0..20).any(|n| {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(100));
        }
        tell_running(SHOW)
    })
}

/// Runs until "Quit". Returns the exit code.
pub fn run(i18n: I18n) -> u8 {
    let mut session = Session::open(i18n.clone());
    let failed = |session: &Session, what: &str, e: windows::core::Error| {
        session.log(&format!("{what}: {e}"));
        let text = wide(i18n.t("tray.not_started"));
        // SAFETY: both strings live during the call.
        unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Screenry"), MB_ICONERROR) };
        1
    };
    let _instance = match single_instance() {
        Ok(Some(instance)) => instance,
        Ok(None) => return u8::from(!show_running()),
        Err(e) => return failed(&session, "single-instance check", e),
    };
    // Before anything else: a killed Screenry may have left a layout nobody
    // confirmed (SECURITY.md, section 1).
    let recovered = session.recover();
    let (window, instance) = match create_window() {
        Ok(created) => created,
        Err(e) => return failed(&session, "window not created", e),
    };
    // SAFETY: no pointers but constant strings.
    let (small, large, show, profiles, taskbar_created) = unsafe {
        (
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CXICON),
            RegisterWindowMessageW(SHOW),
            RegisterWindowMessageW(PROFILES),
            RegisterWindowMessageW(w!("TaskbarCreated")),
        )
    };
    let tray = Tray {
        i18n: i18n.clone(),
        session: RefCell::new(session),
        window,
        icon: Cell::new(load_icon(instance, small)),
        icon_light: Cell::new(None),
        large_icon: load_icon(instance, large),
        tooltip: RefCell::default(),
        shown_list: RefCell::default(),
        menu_at: Cell::default(),
        shortcuts: RefCell::default(),
        told: RefCell::default(),
        asking: Cell::new(false),
        in_settings: Cell::new(false),
        listed: RefCell::default(),
        show,
        profiles,
        taskbar_created,
    };
    TRAY.with(|cell| {
        let tray = cell.get_or_init(|| tray);
        let added = tray.add_icon();
        let line = format!("Screenry {VERSION} started, taskbar ready: {added}");
        tray.session.borrow().log(&line);
        let (profiles, _) = tray.refresh();
        match recovered {
            Some(text) => tray.notify(&text),
            // New icons are hidden behind the arrow: say where it is.
            None if profiles.is_empty() => tray.notify(&tray.text("tray.first_start")),
            None => {}
        }
    });

    let mut message = MSG::default();
    // SAFETY: `message` is writable. 0 = WM_QUIT, -1 = error: both end the loop.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        dispatch(&message);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_truncates_whole_characters_and_terminates() {
        let mut buffer = [7u16; 4];
        fill(&mut buffer, "ab😀");
        assert_eq!(buffer, [97, 98, 0, 0]);
        fill(&mut buffer, "abcd");
        assert_eq!(buffer, [97, 98, 99, 0]);
    }

    /// The license asks for exactly this sentence (NOTICE.md, term 1).
    #[test]
    fn about_has_the_attribution_of_the_notice() {
        for language in ["en", "pl"] {
            let spec = about(&I18n::load(language));
            let notice = include_str!("../../NOTICE.md");
            let found = spec.lines.iter().any(|(_, line)| {
                line.starts_with("Based on Screenry") && notice.contains(&format!("> {line}\n"))
            });
            assert!(found, "{language}");
        }
    }
}
