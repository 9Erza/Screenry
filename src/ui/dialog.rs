// SPDX-License-Identifier: GPL-3.0-only
//! The windows: a question, a name to type, "About", the countdown on every
//! screen, and the settings with their list. The controls are real ones, so keyboard and screen readers
//! work. Each call runs its own message loop until there is an answer; the
//! tray keeps working meanwhile.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, EnumDisplayMonitors,
    GetMonitorInfoW, HDC, HMONITOR, InvalidateRect, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromPoint, SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    CDDS_PREPAINT, CDIS_DISABLED, CDIS_FOCUS, CDIS_HOT, CDIS_SELECTED, CDRF_DODEFAULT,
    CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, EM_SETLIMITTEXT, NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR,
    ODS_SELECTED,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, SetFocus, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, CreateWindowExW,
    DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL, GWL_EXSTYLE, GWL_STYLE, GetClientRect,
    GetCursorPos, GetDlgCtrlID, GetDlgItem, GetMessageW, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextW, HICON, HMENU, IDC_ARROW, IMAGE_ICON, IsChild, IsDialogMessageW, KillTimer,
    LB_ADDSTRING, LB_GETCURSEL, LB_GETTEXT, LB_RESETCONTENT, LB_SETCURSEL, LB_SETITEMHEIGHT,
    LBN_DBLCLK, LBS_HASSTRINGS, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LBS_OWNERDRAWFIXED,
    LR_DEFAULTSIZE, LR_SHARED, LoadCursorW, LoadImageW, MSG, PostMessageW, PostQuitMessage,
    RegisterClassW, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow,
    SetTimer, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE,
    WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DPICHANGED,
    WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN, WM_NOTIFY, WM_NULL, WM_SETFONT, WM_SETTINGCHANGE,
    WM_TIMER, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_CONTROLPARENT,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{BOOL, PCWSTR, w};

use super::draw::{Area, Canvas, Icon};
use super::look::{Look, buffered, pixel, text};
use super::{ICON_RESOURCE, theme, wide};

const CLASS: PCWSTR = w!("9Erza.Screenry.Dialog");

// Logical pixels.
const WIDTH: i32 = 440;
const MARGIN: i32 = 24;
const FIELD: i32 = 36;
const LINK: i32 = 28;
const BUTTON: i32 = 36;
const BUTTON_MIN: i32 = 104;

// Control IDs.
const YES: i32 = 1;
const NO: i32 = 2;
const EDIT: i32 = 50;
const ERROR: i32 = 51;
const LINES: i32 = 100;
const LINKS: i32 = 200;
/// Above `LINKS`: Enter presses the button with the focus.
const ACTIONS: i32 = 300;
const CHECK: i32 = 60;
const LIST: i32 = 61;
/// Not a control: the window became the active one again.
const RELOAD: i32 = -1;

const ROW: i32 = 32;
const ROWS: i32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Heading,
    Text,
    Quiet,
}

#[derive(Clone, Default)]
pub struct Spec {
    /// The caption; also what screen readers say.
    pub title: String,
    pub lines: Vec<(Tone, String)>,
    /// The most characters the user can type; `None` = no field.
    pub field: Option<usize>,
    pub links: Vec<(String, &'static str)>,
    /// Enter.
    pub yes: String,
    /// Esc; empty = no button.
    pub no: String,
    /// "Yes" destroys something.
    pub danger: bool,
    /// A list with buttons of its own; only for `panel`.
    pub list: Option<List>,
}

/// The labels around the list of a `panel`. What is in it comes from `panel`.
#[derive(Clone, Default)]
pub struct List {
    /// For the chosen row. The first one is also a double click and Enter.
    pub for_row: Vec<String>,
    pub other: Vec<String>,
    pub check: String,
}

/// What the user did in a `panel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// Which of `for_row`, and on which row.
    Row(usize, usize),
    Other(usize),
    /// The box was clicked.
    Check,
}

type Answer = Rc<Cell<Option<bool>>>;

struct Window {
    handle: HWND,
    spec: Spec,
    look: RefCell<Rc<Look>>,
    error: RefCell<String>,
    /// Where the edit box is framed, in physical pixels.
    frame: Cell<RECT>,
    answer: Answer,
    /// The control of a `panel` that waits to be handled.
    pressed: Cell<Option<i32>>,
}

/// A window on the screen; dropping it closes the window.
struct Shown(Rc<Window>);

impl std::ops::Deref for Shown {
    type Target = Window;

    fn deref(&self) -> &Window {
        &self.0
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        WINDOWS.with(|w| w.borrow_mut().retain(|w| w.handle != self.0.handle));
    }
}

thread_local! {
    static WINDOWS: RefCell<Vec<Rc<Window>>> = const { RefCell::new(Vec::new()) };
}

fn find(handle: HWND) -> Option<Rc<Window>> {
    WINDOWS.with(|w| {
        let windows = w.try_borrow().ok()?;
        windows.iter().find(|w| w.handle == handle).cloned()
    })
}

/// Shows `spec` until the user answers. True: "yes", and `accept` agreed with
/// the typed text; what it refuses with is shown and the window stays.
pub fn show(spec: Spec, mut accept: impl FnMut(&str) -> Result<(), String>) -> bool {
    let answer = Answer::default();
    let mut at = POINT::default();
    // SAFETY: `at` is writable.
    let _ = unsafe { GetCursorPos(&mut at) };
    // SAFETY: no pointers.
    let monitor = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY) };
    let Ok(window) = Window::open(spec, monitor, true, &answer) else {
        return false;
    };
    window.to_front();
    loop {
        if !pump() {
            answer.set(Some(false));
        }
        match answer.get() {
            Some(true) if window.spec.field.is_some() => match accept(&window.typed()) {
                Ok(()) => return true,
                Err(problem) => {
                    answer.set(None);
                    window.refuse(problem);
                }
            },
            Some(answer) => return answer,
            None => {}
        }
    }
}

/// Shows a window with a list until it is closed. `content` gives the rows and
/// the state of the box, again after every `act`.
pub fn panel(
    spec: Spec,
    mut content: impl FnMut() -> (Vec<String>, bool),
    mut act: impl FnMut(Press),
) {
    let answer = Answer::default();
    let mut at = POINT::default();
    // SAFETY: `at` is writable.
    let _ = unsafe { GetCursorPos(&mut at) };
    // SAFETY: no pointers.
    let monitor = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY) };
    let Ok(window) = Window::open(spec, monitor, true, &answer) else {
        return;
    };
    window.fill(content());
    window.to_front();
    while answer.get().is_none() && pump() {
        let Some(id) = window.pressed.take() else {
            continue;
        };
        if let Some(press) = window.meaning(id) {
            // One thing at a time: nothing here while `act` asks something.
            window.enable(false);
            act(press);
            window.enable(true);
            window.to_front();
        }
        window.fill(content());
    }
}

/// Brings an open `panel` in front.
pub fn raise_panel() {
    let windows = WINDOWS.with(|w| w.borrow().clone());
    if let Some(window) = windows.iter().find(|w| w.spec.list.is_some()) {
        window.to_front();
    }
}

/// Shows `spec(seconds left)` on every active screen. False when nobody
/// answered in time. Ends early when `open` says there is nothing to ask any
/// more.
pub fn countdown(seconds: u64, spec: impl Fn(u64) -> Spec, open: impl Fn() -> bool) -> bool {
    let answer = Answer::default();
    let deadline = Instant::now() + Duration::from_secs(seconds);
    // SAFETY: no window and no callback: WM_TIMER arrives in our loop.
    let timer = unsafe { SetTimer(None, 0, 200, None) };
    let mut places = Vec::new();
    let mut windows: Vec<Shown> = Vec::new();
    let mut shown = 0;
    let result = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || !open() {
            break false;
        }
        if let Some(answer) = answer.get() {
            break answer;
        }
        let seconds = left.as_millis().div_ceil(1000) as u64;
        let now = screens();
        if now != places {
            // The first call, or the screens have changed meanwhile.
            windows.clear();
            for &(monitor, _) in &now {
                windows.extend(Window::open(spec(seconds), monitor, false, &answer));
            }
            if let Some(first) = windows.first() {
                first.to_front();
            }
            places = now;
        } else if seconds != shown {
            let text = spec(seconds);
            for window in &windows {
                window.update(&text);
            }
        }
        shown = seconds;
        // Without the timer (it cannot be missed for long) nothing would end
        // the wait, so then the answer is "no" at once.
        if timer == 0 || !pump() {
            break false;
        }
    };
    // SAFETY: our own timer.
    let _ = unsafe { KillTimer(None, timer) };
    result
}

/// One message; false when the program should end.
fn pump() -> bool {
    let mut message = MSG::default();
    // SAFETY: `message` is writable.
    match unsafe { GetMessageW(&mut message, None, 0, 0) }.0 {
        0 => {
            // For the outer loop too.
            // SAFETY: no pointers.
            unsafe { PostQuitMessage(message.wParam.0 as i32) };
            false
        }
        -1 => false,
        _ => {
            super::dispatch(&message);
            true
        }
    }
}

/// The active screens and their places, the main one first.
fn screens() -> Vec<(HMONITOR, RECT)> {
    unsafe extern "system" fn add(
        monitor: HMONITOR,
        _: HDC,
        place: *mut RECT,
        list: LPARAM,
    ) -> BOOL {
        // SAFETY: `list` is the vector passed below, borrowed by nobody else
        // during the call; `place` is a rectangle from Windows.
        unsafe { (*(list.0 as *mut Vec<(HMONITOR, RECT)>)).push((monitor, *place)) };
        true.into()
    }
    let mut list: Vec<(HMONITOR, RECT)> = Vec::new();
    // SAFETY: the callback runs only during this call, while `list` lives.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut list as isize)) };
    list.sort_by_key(|(_, r)| ((r.left, r.top) != (0, 0), r.left, r.top));
    list
}

fn work_area(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is writable and its size is set.
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    info.rcWork
}

/// The class with the program icon. Fails when it exists, which is fine.
fn register(instance: HINSTANCE) -> windows::core::Result<()> {
    // SAFETY: an integer resource ID passed as a pointer, as Windows expects;
    // a shared icon is never destroyed by us.
    let icon = unsafe {
        LoadImageW(
            Some(instance),
            PCWSTR(ICON_RESOURCE as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        )
    };
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hIcon: icon.map_or_else(|_| HICON::default(), |i| HICON(i.0)),
        // SAFETY: a stock cursor.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }?,
        lpszClassName: CLASS,
        ..Default::default()
    };
    // SAFETY: a complete structure with constant strings.
    unsafe { RegisterClassW(&class) };
    Ok(())
}

impl Window {
    /// In the middle of `monitor`. Without a caption it stays above other
    /// windows and cannot be moved.
    fn open(
        spec: Spec,
        monitor: HMONITOR,
        caption: bool,
        answer: &Answer,
    ) -> windows::core::Result<Shown> {
        // SAFETY: the handle of the running program.
        let instance: HINSTANCE = unsafe { GetModuleHandleW(None) }?.into();
        register(instance)?;
        let work = work_area(monitor);
        let (style, ex_style) = match caption {
            true => (WS_CAPTION | WS_SYSMENU, WS_EX_CONTROLPARENT),
            false => (
                WINDOW_STYLE(0),
                WS_EX_CONTROLPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            ),
        };
        let title = wide(&spec.title);
        // On its monitor from the start: the DPI there sizes everything.
        // SAFETY: a registered class; `title` lives during the call.
        let handle = unsafe {
            CreateWindowExW(
                ex_style,
                CLASS,
                PCWSTR(title.as_ptr()),
                WS_POPUP | WS_CLIPCHILDREN | style,
                (work.left + work.right) / 2,
                (work.top + work.bottom) / 2,
                1,
                1,
                None,
                None,
                Some(instance),
                None,
            )
        }?;
        let corners = DWMWCP_ROUND;
        // SAFETY: the attribute is this type, of the given size. Windows 10
        // refuses it and keeps square corners.
        let _ = unsafe {
            DwmSetWindowAttribute(
                handle,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const corners).cast(),
                size_of_val(&corners) as u32,
            )
        };
        let window = Rc::new(Self {
            handle,
            spec,
            look: RefCell::new(Look::new(theme::palette(), dpi(handle))),
            error: RefCell::default(),
            frame: Cell::default(),
            answer: Rc::clone(answer),
            pressed: Cell::default(),
        });
        window.create_controls(instance)?;
        WINDOWS.with(|w| w.borrow_mut().push(Rc::clone(&window)));
        let window = Shown(window);
        let (width, height) = window.arrange();
        // SAFETY: our own window.
        unsafe {
            SetWindowPos(
                handle,
                None,
                (work.left + work.right - width) / 2,
                (work.top + work.bottom - height) / 2,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
            let _ = ShowWindow(handle, SW_SHOWNORMAL);
        }
        Ok(window)
    }

    fn create_controls(&self, instance: HINSTANCE) -> windows::core::Result<()> {
        let spec = &self.spec;
        let mut controls: Vec<(PCWSTR, i32, &str, WINDOW_STYLE)> = Vec::new();
        let (text, tab) = (WINDOW_STYLE(0x80), WS_TABSTOP); // SS_NOPREFIX
        for (id, (_, line)) in (LINES..).zip(&spec.lines) {
            controls.push((w!("STATIC"), id, line, text));
        }
        if spec.field.is_some() {
            let style = tab | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
            controls.push((w!("EDIT"), EDIT, "", style));
            controls.push((w!("STATIC"), ERROR, "", text));
        }
        for (id, (label, _)) in (LINKS..).zip(&spec.links) {
            controls.push((w!("BUTTON"), id, label, tab));
        }
        if let Some(list) = &spec.list {
            let style = LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT;
            let style = tab | WS_VSCROLL | WINDOW_STYLE(style as u32);
            controls.push((w!("LISTBOX"), LIST, "", style));
            let labels = list.for_row.iter().chain(&list.other);
            for (id, label) in (ACTIONS..).zip(labels) {
                controls.push((w!("BUTTON"), id, label, tab));
            }
            let style = tab | WINDOW_STYLE(BS_AUTOCHECKBOX as u32);
            controls.push((w!("BUTTON"), CHECK, &list.check, style));
        }
        controls.push((w!("BUTTON"), YES, &spec.yes, tab));
        if !spec.no.is_empty() {
            controls.push((w!("BUTTON"), NO, &spec.no, tab));
        }
        for (class, id, label, style) in controls {
            let label = wide(label);
            // SAFETY: a standard control inside our window; the ID travels as
            // the menu handle, as Windows expects for child windows.
            let control = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    class,
                    PCWSTR(label.as_ptr()),
                    WS_CHILD | WS_VISIBLE | style,
                    0,
                    0,
                    0,
                    0,
                    Some(self.handle),
                    Some(HMENU(id as usize as *mut _)),
                    Some(instance),
                    None,
                )
            }?;
            if id == EDIT {
                let limit = WPARAM(spec.field.unwrap_or(0));
                // SAFETY: no pointers.
                unsafe { SendMessageW(control, EM_SETLIMITTEXT, Some(limit), None) };
            }
        }
        Ok(())
    }

    fn control(&self, id: i32) -> Option<HWND> {
        // SAFETY: our own window.
        unsafe { GetDlgItem(Some(self.handle), id) }.ok()
    }

    /// Places every control for the current scaling. Returns the size of the
    /// whole window in physical pixels.
    fn arrange(&self) -> (i32, i32) {
        let look = Rc::clone(&self.look.borrow());
        theme::title_bar(self.handle, &look.palette);
        let inner = WIDTH - 2 * MARGIN;
        let place = |id: i32, font, (x, y, w, h): (i32, i32, i32, i32)| {
            let Some(control) = self.control(id) else {
                return;
            };
            // SAFETY: our own control; the font lives as long as `look`, which
            // is replaced only after this function has set the new fonts.
            unsafe {
                SendMessageW(
                    control,
                    WM_SETFONT,
                    Some(WPARAM(font_value(font))),
                    Some(LPARAM(1)),
                );
                let _ = SetWindowPos(
                    control,
                    None,
                    look.px(x),
                    look.px(y),
                    look.px(w),
                    look.px(h),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        };
        let mut y = MARGIN;
        for (id, (tone, line)) in (LINES..).zip(&self.spec.lines) {
            let (font, gap) = match tone {
                Tone::Heading => (look.fonts.title, 10),
                Tone::Text => (look.fonts.normal, 8),
                Tone::Quiet => (look.fonts.small, 8),
            };
            let height = look.wrapped_height(self.handle, line, inner, font);
            place(id, font, (MARGIN, y, inner, height));
            y += height + gap;
        }
        if self.spec.field.is_some() {
            y += 4;
            self.frame.set(RECT {
                left: look.px(MARGIN),
                top: look.px(y),
                right: look.px(WIDTH - MARGIN),
                bottom: look.px(y + FIELD),
            });
            let edit = (MARGIN + 10, y + 9, inner - 20, FIELD - 18);
            place(EDIT, look.fonts.normal, edit);
            y += FIELD + 6;
            let error = self.error.borrow();
            let height = match error.is_empty() {
                true => 0,
                false => look.wrapped_height(self.handle, &error, inner, look.fonts.small),
            };
            place(ERROR, look.fonts.small, (MARGIN, y, inner, height));
            y += height + 2;
        }
        for (id, (label, _)) in (LINKS..).zip(&self.spec.links) {
            let width = look.measure(self.handle, label, look.fonts.normal) + 16;
            place(id, look.fonts.normal, (MARGIN - 8, y, width, LINK));
            y += LINK;
        }
        if let Some(list) = &self.spec.list {
            self.frame.set(RECT {
                left: look.px(MARGIN),
                top: look.px(y),
                right: look.px(WIDTH - MARGIN),
                bottom: look.px(y + ROWS * ROW + 8),
            });
            let area = (MARGIN + 4, y + 4, inner - 8, ROWS * ROW);
            place(LIST, look.fonts.normal, area);
            if let Some(control) = self.control(LIST) {
                let height = LPARAM(look.px(ROW) as isize);
                // SAFETY: no pointers.
                unsafe { SendMessageW(control, LB_SETITEMHEIGHT, None, Some(height)) };
            }
            y += ROWS * ROW + 8 + 8;
            // Buttons from left to right, in as many lines as they need.
            let mut id = ACTIONS;
            for group in [&list.for_row, &list.other] {
                let mut x = MARGIN - 3;
                for label in group {
                    let width = look.measure(self.handle, label, look.fonts.bold) + 32;
                    let width = width.max(80);
                    if x > MARGIN && x + width > WIDTH - MARGIN {
                        x = MARGIN - 3;
                        y += BUTTON;
                    }
                    place(id, look.fonts.normal, (x, y, width, BUTTON));
                    x += width + 2;
                    id += 1;
                }
                y += BUTTON + 8;
            }
            place(CHECK, look.fonts.normal, (MARGIN - 3, y, inner + 6, BUTTON));
            y += BUTTON;
        }
        y += 12;
        let mut right = WIDTH - MARGIN;
        for (id, label) in [(NO, &self.spec.no), (YES, &self.spec.yes)] {
            if !label.is_empty() {
                let width = look.measure(self.handle, label, look.fonts.bold) + 32;
                let width = width.max(BUTTON_MIN);
                place(id, look.fonts.normal, (right - width, y, width, BUTTON));
                right -= width + 8;
            }
        }
        let mut whole = RECT {
            left: 0,
            top: 0,
            right: look.px(WIDTH),
            bottom: look.px(y + BUTTON + MARGIN),
        };
        // SAFETY: `whole` is writable; the styles are read from our window.
        unsafe {
            let style = WINDOW_STYLE(GetWindowLongPtrW(self.handle, GWL_STYLE) as u32);
            let ex_style = WINDOW_EX_STYLE(GetWindowLongPtrW(self.handle, GWL_EXSTYLE) as u32);
            let _ = AdjustWindowRectExForDpi(&mut whole, style, false, ex_style, look.dpi);
        }
        (whole.right - whole.left, whole.bottom - whole.top)
    }

    /// After a change of scaling, theme or content, at the same corner.
    fn refresh(&self, corner: Option<(i32, i32)>) {
        // The old fonts stay alive until the controls have the new ones.
        let old = self
            .look
            .replace(Look::new(theme::palette(), dpi(self.handle)));
        let (width, height) = self.arrange();
        drop(old);
        let mut now = RECT::default();
        // SAFETY: our own window; `now` is writable.
        unsafe {
            let _ = GetWindowRect(self.handle, &mut now);
            let (x, y) = corner.unwrap_or((now.left, now.top));
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(self.handle, None, x, y, width, height, flags);
            let _ = InvalidateRect(Some(self.handle), None, true);
        }
    }

    /// New words in the same lines.
    fn update(&self, spec: &Spec) {
        for (id, ((_, old), (_, new))) in (LINES..).zip(self.spec.lines.iter().zip(&spec.lines)) {
            if old != new {
                self.write(id, new);
            }
        }
    }

    fn write(&self, id: i32, value: &str) {
        if let Some(control) = self.control(id) {
            let value = wide(value);
            // SAFETY: our own control; `value` lives during the call.
            let _ = unsafe { SetWindowTextW(control, PCWSTR(value.as_ptr())) };
        }
    }

    fn typed(&self) -> String {
        let mut buffer = [0u16; 256];
        let Some(edit) = self.control(EDIT) else {
            return String::new();
        };
        // SAFETY: our own control; the slice carries its length.
        let len = unsafe { GetWindowTextW(edit, &mut buffer) }.max(0) as usize;
        String::from_utf16_lossy(&buffer[..len])
    }

    fn refuse(&self, problem: String) {
        self.write(ERROR, &problem);
        *self.error.borrow_mut() = problem;
        self.refresh(None);
        self.focus(EDIT);
    }

    /// The rows and the box of a `panel`, keeping the chosen row.
    fn fill(&self, (rows, checked): (Vec<String>, bool)) {
        let (Some(list), Some(check)) = (self.control(LIST), self.control(CHECK)) else {
            return;
        };
        let chosen = self.row().unwrap_or(0);
        // SAFETY: our own controls; each string lives during its call.
        unsafe {
            SendMessageW(list, LB_RESETCONTENT, None, None);
            for row in &rows {
                let row = wide(row);
                let text = LPARAM(row.as_ptr() as isize);
                SendMessageW(list, LB_ADDSTRING, None, Some(text));
            }
            if !rows.is_empty() {
                let chosen = WPARAM(chosen.min(rows.len() - 1));
                SendMessageW(list, LB_SETCURSEL, Some(chosen), None);
            }
            let state = WPARAM(usize::from(checked));
            SendMessageW(check, BM_SETCHECK, Some(state), None);
            let _ = InvalidateRect(Some(check), None, true);
        }
        let for_row = self.spec.list.as_ref().map_or(0, |l| l.for_row.len());
        for id in (ACTIONS..).take(for_row) {
            if let Some(button) = self.control(id) {
                // SAFETY: our own control.
                let _ = unsafe { EnableWindow(button, !rows.is_empty()) };
            }
        }
    }

    /// The chosen row of the list.
    fn row(&self) -> Option<usize> {
        // SAFETY: our own control, no pointers.
        let row = unsafe { SendMessageW(self.control(LIST)?, LB_GETCURSEL, None, None) };
        usize::try_from(row.0).ok()
    }

    fn meaning(&self, id: i32) -> Option<Press> {
        if id == CHECK {
            return Some(Press::Check);
        }
        let list = self.spec.list.as_ref()?;
        let n = usize::try_from(id - ACTIONS).ok()?;
        match n.checked_sub(list.for_row.len()) {
            Some(other) => Some(Press::Other(other)),
            None => self.row().map(|row| Press::Row(n, row)),
        }
    }

    fn enable(&self, on: bool) {
        // SAFETY: our own window.
        let _ = unsafe { EnableWindow(self.handle, on) };
    }

    /// Wakes the loop that waits for this window.
    fn signal(&self, id: i32) {
        self.pressed.set(Some(id));
        // SAFETY: no pointers.
        let _ = unsafe { PostMessageW(Some(self.handle), WM_NULL, WPARAM(0), LPARAM(0)) };
    }

    fn focus(&self, id: i32) {
        // SAFETY: our own control.
        let _ = unsafe { SetFocus(self.control(id)) };
    }

    fn to_front(&self) {
        // SAFETY: our own window.
        let _ = unsafe { SetForegroundWindow(self.handle) };
        self.focus(if self.spec.field.is_some() {
            EDIT
        } else if self.spec.list.is_some() {
            LIST
        } else {
            YES
        });
    }

    fn press(&self, id: i32) {
        match id {
            YES | NO => {
                self.answer.set(Some(id == YES));
                // A screen reader presses buttons without a message in our
                // queue: this one wakes the loop up.
                // SAFETY: no pointers.
                let _ = unsafe { PostMessageW(Some(self.handle), WM_NULL, WPARAM(0), LPARAM(0)) };
            }
            CHECK | ACTIONS.. => self.signal(id),
            _ => {
                let link = usize::try_from(id - LINKS);
                if let Some((_, url)) = link.ok().and_then(|n| self.spec.links.get(n)) {
                    let url = wide(url);
                    // SAFETY: constant strings; `url` is one of ours and lives
                    // during the call.
                    unsafe {
                        ShellExecuteW(
                            Some(self.handle),
                            w!("open"),
                            PCWSTR(url.as_ptr()),
                            None,
                            None,
                            SW_SHOWNORMAL,
                        )
                    };
                }
            }
        }
    }

    fn background(&self, dc: HDC) {
        let look = Rc::clone(&self.look.borrow());
        let mut all = RECT::default();
        // SAFETY: `all` is writable.
        let _ = unsafe { GetClientRect(self.handle, &mut all) };
        let c = &look.palette;
        let shapes = |canvas: &mut Canvas, whole: Area| {
            canvas.clear(pixel(c.bg));
            let line = look.px(1).max(1) as f32;
            if self.spec.field.is_some() || self.spec.list.is_some() {
                let f = self.frame.get();
                let [l, t, r, b] = [f.left, f.top, f.right, f.bottom].map(|v| v as f32);
                let (box_, radius) = (Area::new(l, t, r, b), look.px(6) as f32);
                canvas.fill(box_, radius, pixel(c.surface));
                canvas.outline(box_, radius, line, pixel(c.strong));
            }
            if c.contrast {
                canvas.outline(whole, 0.0, line, pixel(c.strong));
            }
        };
        buffered(dc, &all, shapes, |_, _| {});
    }

    /// Colours of the texts and the field; Windows draws them.
    fn colors(&self, dc: HDC, control: HWND) -> LRESULT {
        let look = self.look.borrow();
        let c = &look.palette;
        // SAFETY: only reads the ID.
        let id = unsafe { GetDlgCtrlID(control) };
        let line = usize::try_from(id - LINES).ok();
        let tone = line.and_then(|n| self.spec.lines.get(n)).map(|l| l.0);
        let (color, behind, brush) = match (id, tone) {
            (EDIT | LIST, _) => (c.text, c.surface, look.surface_brush),
            (ERROR, _) => (c.danger, c.bg, look.bg_brush),
            (_, Some(Tone::Quiet)) => (c.dim, c.bg, look.bg_brush),
            _ => (c.text, c.bg, look.bg_brush),
        };
        // SAFETY: the DC Windows passed for this message.
        unsafe {
            SetTextColor(dc, color);
            SetBkColor(dc, behind);
        }
        LRESULT(brush.0 as isize)
    }

    fn draw_button(&self, draw: &NMCUSTOMDRAW) {
        let look = Rc::clone(&self.look.borrow());
        let c = &look.palette;
        let has = |flag: u32| draw.uItemState.0 & flag != 0;
        let hot = has(CDIS_HOT.0) || has(CDIS_SELECTED.0);
        let focus = has(CDIS_FOCUS.0);
        let id = draw.hdr.idFrom as i32;
        if id == CHECK {
            return self.draw_check(draw, &look, focus);
        }
        let action = usize::try_from(id - ACTIONS).ok().and_then(|n| {
            let list = self.spec.list.as_ref()?;
            list.for_row.iter().chain(&list.other).nth(n)
        });
        let disabled = has(CDIS_DISABLED.0);
        let link = usize::try_from(id - LINKS)
            .ok()
            .and_then(|n| self.spec.links.get(n));
        let danger = self.spec.danger && !c.contrast;
        let (label, fill, border, fore) = match (id, link) {
            (_, Some((label, _))) => {
                let fore = if c.contrast { c.text } else { c.accent };
                (label, if hot { c.raised } else { c.bg }, None, fore)
            }
            (YES, _) if danger => (&self.spec.yes, c.danger, None, c.bg),
            (YES, _) => {
                let fill = if hot { c.accent_hover } else { c.accent };
                (&self.spec.yes, fill, None, c.on_accent)
            }
            _ => {
                let fill = if hot { c.raised } else { c.surface };
                let fore = if disabled { c.dim } else { c.text };
                (action.unwrap_or(&self.spec.no), fill, Some(c.strong), fore)
            }
        };
        let px = |v: i32| look.px(v) as f32;
        let shapes = |canvas: &mut Canvas, all: Area| {
            canvas.clear(pixel(c.bg));
            // The ring of the keyboard focus goes around the button.
            let body = all.inset(px(3));
            canvas.fill(body, px(6), pixel(fill));
            if let Some(border) = border {
                canvas.outline(body, px(6), px(1).max(1.0), pixel(border));
            }
            if focus {
                canvas.outline(all, px(9), px(2).max(1.0), pixel(c.text));
            }
        };
        let words = |dc: HDC, all: RECT| {
            let (font, align) = match link {
                Some(_) => (look.fonts.normal, DT_LEFT),
                None => (look.fonts.bold, DT_CENTER),
            };
            let left = if link.is_some() { look.px(8) } else { 0 };
            let rect = RECT { left, ..all };
            text(
                dc,
                label,
                rect,
                font,
                fore,
                align | DT_VCENTER | DT_SINGLELINE,
            );
        };
        buffered(draw.hdc, &draw.rc, shapes, words);
    }

    fn draw_check(&self, draw: &NMCUSTOMDRAW, look: &Look, focus: bool) {
        let Some(list) = &self.spec.list else { return };
        let c = &look.palette;
        // SAFETY: the control that sent this message, no pointers.
        let state = unsafe { SendMessageW(draw.hdr.hwndFrom, BM_GETCHECK, None, None) };
        let px = |v: i32| look.px(v) as f32;
        let shapes = |canvas: &mut Canvas, all: Area| {
            canvas.clear(pixel(c.bg));
            let top = (all.top + all.bottom - px(18)) / 2.0;
            let square = Area::new(all.left + px(3), top, all.left + px(21), top + px(18));
            if state.0 != 0 {
                canvas.fill(square, px(4), pixel(c.accent));
                canvas.icon(Icon::Check, square.inset(px(2)), pixel(c.on_accent));
            } else {
                canvas.fill(square, px(4), pixel(c.surface));
                canvas.outline(square, px(4), px(1).max(1.0), pixel(c.strong));
            }
            if focus {
                canvas.outline(all, px(9), px(2).max(1.0), pixel(c.text));
            }
        };
        let words = |dc: HDC, all: RECT| {
            let rect = RECT {
                left: look.px(30),
                ..all
            };
            let how = DT_LEFT | DT_VCENTER | DT_SINGLELINE;
            text(dc, &list.check, rect, look.fonts.normal, c.text, how);
        };
        buffered(draw.hdc, &draw.rc, shapes, words);
    }

    /// One line of the list.
    fn draw_row(&self, draw: &DRAWITEMSTRUCT) {
        let look = Rc::clone(&self.look.borrow());
        let c = &look.palette;
        let chosen = draw.itemState.0 & ODS_SELECTED.0 != 0;
        let mut name = [0u16; 256];
        // An empty list has no item, only the focus.
        let length = match i32::try_from(draw.itemID) {
            // SAFETY: our own list; a row is a profile name of at most 40
            // characters and a word, so it fits.
            Ok(_) => unsafe {
                SendMessageW(
                    draw.hwndItem,
                    LB_GETTEXT,
                    Some(WPARAM(draw.itemID as usize)),
                    Some(LPARAM(name.as_mut_ptr() as isize)),
                )
                .0
            },
            Err(_) => 0,
        };
        let name = String::from_utf16_lossy(&name[..length.clamp(0, 255) as usize]);
        let (fill, fore) = match chosen {
            true => (c.accent, c.on_accent),
            false => (c.surface, c.text),
        };
        let shapes = |canvas: &mut Canvas, all: Area| {
            canvas.clear(pixel(c.surface));
            canvas.fill(all, look.px(4) as f32, pixel(fill));
        };
        let words = |dc: HDC, all: RECT| {
            let rect = RECT {
                left: look.px(8),
                ..all
            };
            let how = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
            text(dc, &name, rect, look.fonts.normal, fore, how);
        };
        buffered(draw.hDC, &draw.rcItem, shapes, words);
    }

    fn handle(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            WM_COMMAND if (w.0 >> 16) as u32 == BN_CLICKED && l.0 != 0 => {
                self.press((w.0 & 0xFFFF) as i32);
            }
            WM_COMMAND if (w.0 >> 16) as u32 == LBN_DBLCLK && (w.0 & 0xFFFF) as i32 == LIST => {
                self.signal(ACTIONS);
            }
            WM_DRAWITEM if w.0 as i32 == LIST => {
                // SAFETY: this message carries a pointer to this structure.
                self.draw_row(unsafe { &*(l.0 as *const DRAWITEMSTRUCT) });
                return Some(LRESULT(1));
            }
            // Something may have changed while another window was in front.
            WM_ACTIVATE if w.0 & 0xFFFF != 0 && self.spec.list.is_some() => {
                if self.pressed.get().is_none() {
                    self.signal(RELOAD);
                }
                return None;
            }
            WM_NOTIFY => {
                // SAFETY: WM_NOTIFY carries a pointer to at least an NMHDR.
                let header = unsafe { &*(l.0 as *const NMHDR) };
                if header.code != NM_CUSTOMDRAW {
                    return None;
                }
                // SAFETY: only our buttons send custom draw, with this
                // structure.
                let draw = unsafe { &*(l.0 as *const NMCUSTOMDRAW) };
                if draw.dwDrawStage != CDDS_PREPAINT {
                    return Some(LRESULT(CDRF_DODEFAULT as isize));
                }
                self.draw_button(draw);
                return Some(LRESULT(CDRF_SKIPDEFAULT as isize));
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                return Some(self.colors(HDC(w.0 as *mut _), HWND(l.0 as *mut _)));
            }
            WM_ERASEBKGND => {
                self.background(HDC(w.0 as *mut _));
                return Some(LRESULT(1));
            }
            WM_DPICHANGED => {
                // SAFETY: this message carries the suggested rectangle.
                let place = unsafe { *(l.0 as *const RECT) };
                self.refresh(Some((place.left, place.top)));
            }
            // Light or dark, or high contrast.
            WM_SETTINGCHANGE => {
                self.refresh(None);
                return None;
            }
            WM_CLOSE => self.press(NO),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    /// Enter and Esc. A key still held down from before never answers.
    fn key(&self, message: &MSG) -> bool {
        let repeated = message.lParam.0 & (1 << 30) != 0;
        match message.wParam.0 as u16 {
            k if k == VK_ESCAPE.0 => self.press(NO),
            k if k == VK_RETURN.0 && !repeated => {
                // SAFETY: no pointers.
                let id = unsafe { GetDlgCtrlID(GetFocus()) };
                match id {
                    LIST => self.signal(ACTIONS),
                    // SAFETY: our own control, no pointers.
                    CHECK => unsafe {
                        SendMessageW(GetFocus(), BM_CLICK, None, None);
                    },
                    _ => self.press(if id == NO || id >= LINKS { id } else { YES }),
                }
            }
            k => return k == VK_RETURN.0,
        }
        true
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: our own window. The fonts live until its controls are gone.
        let _ = unsafe { DestroyWindow(self.handle) };
    }
}

fn font_value(font: windows::Win32::Graphics::Gdi::HFONT) -> usize {
    font.0 as usize
}

fn dpi(window: HWND) -> u32 {
    // SAFETY: our own window.
    unsafe { GetDpiForWindow(window) }.max(96)
}

/// Keyboard of the windows, from a message loop. True when the message needs
/// nothing more.
pub fn handle_message(message: &MSG) -> bool {
    if message.message == WM_TIMER {
        return false;
    }
    let windows = WINDOWS.with(|w| w.borrow().clone());
    windows.iter().any(|window| {
        let ours = message.hwnd == window.handle
            // SAFETY: no pointers.
            || unsafe { IsChild(window.handle, message.hwnd) }
                .as_bool();
        if ours && message.message == WM_KEYDOWN && window.key(message) {
            return true;
        }
        // SAFETY: a message just received, for our own window: Tab and arrows.
        ours && unsafe { IsDialogMessageW(window.handle, message) }.as_bool()
    })
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match find(window).and_then(|found| found.handle(message, w, l)) {
        Some(result) => result,
        // SAFETY: the arguments are passed on unchanged.
        None => unsafe { DefWindowProcW(window, message, w, l) },
    }
}
