// SPDX-License-Identifier: GPL-3.0-only
//! The windows: a question, a name to type, "About", the countdown on every
//! screen, and the main window with its pages. The controls are real ones, so
//! keyboard and screen readers work; only the map of the screens is painted. Each call runs its own message loop until there is an answer; the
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
    GetMonitorInfoW, HDC, HFONT, HMONITOR, InvalidateRect, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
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
    EnableWindow, GetFocus, GetKeyState, IsWindowEnabled, ReleaseCapture, SetCapture, SetFocus,
    VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT, VK_SPACE,
    VK_TAB,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, CB_ADDSTRING, CB_GETCURSEL,
    CB_RESETCONTENT, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST, CBS_HASSTRINGS,
    CreateWindowExW, DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL, GWL_EXSTYLE, GWL_STYLE,
    GetClientRect, GetCursorPos, GetDlgCtrlID, GetDlgItem, GetMessageW, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextW, HICON, HMENU, IDC_ARROW, IMAGE_ICON, IsChild, IsDialogMessageW,
    KillTimer, LB_ADDSTRING, LB_GETCURSEL, LB_GETTEXT, LB_RESETCONTENT, LB_SETCURSEL,
    LB_SETITEMHEIGHT, LBN_DBLCLK, LBS_HASSTRINGS, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY,
    LBS_OWNERDRAWFIXED, LR_DEFAULTSIZE, LR_SHARED, LoadCursorW, LoadImageW, MSG, PostMessageW,
    PostQuitMessage, RegisterClassW, SW_HIDE, SW_SHOWNA, SW_SHOWNORMAL, SWP_NOACTIVATE,
    SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW,
    ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT,
    WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NOTIFY, WM_NULL, WM_SETFONT, WM_SETTINGCHANGE,
    WM_SYSKEYDOWN, WM_TIMER, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_CONTROLPARENT,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{BOOL, PCWSTR, w};

use super::draw::{Area, Canvas, Icon};
use super::look::{Look, buffered, pixel, text};
use super::{ICON_RESOURCE, theme, wide};
use crate::core::shortcut::Shortcut;

const CLASS: PCWSTR = w!("9Erza.Screenry.Dialog");

// Logical pixels.
const WIDTH: i32 = 480;
const MARGIN: i32 = 24;
const FIELD: i32 = 36;
const LINK: i32 = 44;
const CORNER_SIDE: i32 = 32;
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
const LIST: i32 = 61;
const LAST_LIST: i32 = 69;
const CORNER: i32 = 250;
/// Two controls per header, below `CARDS`.
const COLUMNS: i32 = 880;
const CARDS: i32 = 900;
const TABS: i32 = 400;
const BUTTONS: i32 = 500;
const CHECKS: i32 = 600;
const COMBOS: i32 = 700;
const LABELS: i32 = 800;
/// Not a control: the window became the active one again.
const RELOAD: i32 = -1;

const ROW: i32 = 36;
const MAP: i32 = 200;
const LABEL: i32 = 120;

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
    /// Picture, name, address; two in a row.
    pub links: Vec<(Icon, String, &'static str)>,
    /// Enter.
    pub yes: String,
    /// Esc; empty = no button.
    pub no: String,
    /// "Yes" destroys something.
    pub danger: bool,
    /// Tabs with their widgets; only for `panel`.
    pub pages: Vec<Page>,
    /// The tab a `panel` starts on.
    pub page: usize,
    /// Small picture links next to the tabs: picture, name, address.
    pub corner: Vec<(Icon, String, &'static str)>,
    /// The field takes a keyboard shortcut instead of text.
    pub capture: bool,
}

#[derive(Clone)]
pub struct Page {
    pub tab: String,
    pub widgets: Vec<Widget>,
}

/// Buttons, boxes and drop-downs are numbered through all pages, from 0.
#[derive(Clone)]
pub enum Widget {
    /// The screens as they stand, to drag around.
    Map,
    /// A drop-down with its label.
    Combo(String),
    Check(String),
    /// One line of buttons, or more when they do not fit.
    Buttons(Vec<String>),
    /// The list, so many rows high. A double click or Enter presses the first
    /// button of its page. A row "name<TAB>Ctrl+A" shows the keys on the
    /// right, one cap each.
    List(i32),
    /// The names of those two columns.
    Columns(String, String),
    Note(String),
    /// Text in a box of its own, to be noticed.
    Card(String),
}

/// One monitor on the map, in desktop pixels.
#[derive(Clone, Default, PartialEq)]
pub struct Screen {
    pub area: (i32, i32, i32, i32),
    pub label: String,
    pub chosen: bool,
    /// Turned off: drawn crossed out, next to the others.
    pub off: bool,
}

/// What a `panel` shows now.
#[derive(Default)]
pub struct State {
    /// One per list, in the order of the pages.
    pub rows: Vec<Vec<String>>,
    pub checks: Vec<bool>,
    /// The choices and the chosen one.
    pub combos: Vec<(Vec<String>, usize)>,
    /// Buttons that cannot be pressed now.
    pub disabled: Vec<usize>,
    pub screens: Vec<Screen>,
    /// Where the dragged screen would land.
    pub ghost: Option<(i32, i32, i32, i32)>,
}

/// What the user did in a `panel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// A button, and the chosen row of the list.
    Button(usize, Option<usize>),
    /// The box was clicked.
    Check(usize),
    Combo(usize, usize),
    /// A screen of the map was clicked (`by` zero), or is dragged by these
    /// desktop pixels; `magnet`: Shift is held; `done`: the button is up.
    Drag {
        screen: usize,
        by: (i32, i32),
        magnet: bool,
        done: bool,
    },
    /// The window is the active one again: something may have changed.
    Reload,
}

/// The screen, and where the mouse went down and is now.
type Drag = (usize, (i32, i32), (i32, i32));

type Answer = Rc<Cell<Option<bool>>>;

struct Window {
    handle: HWND,
    spec: Spec,
    look: RefCell<Rc<Look>>,
    error: RefCell<String>,
    /// Where the edit box is framed, in physical pixels.
    frame: Cell<RECT>,
    answer: Answer,
    /// What happened in a `panel` and waits to be handled: a control ID.
    pressed: Cell<Option<i32>>,
    dropped: Cell<Option<Press>>,
    page: Cell<usize>,
    screens: RefCell<Vec<Screen>>,
    /// The screen being dragged, where the mouse went down and is now.
    drag: Cell<Option<Drag>>,
    ghost: Cell<Option<(i32, i32, i32, i32)>>,
    cards: RefCell<Vec<RECT>>,
    /// What the controls show, to touch only what changes.
    filled: RefCell<State>,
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
            Some(true) if window.spec.field.is_some() || window.spec.capture => {
                match accept(&window.typed()) {
                    Ok(()) => return true,
                    Err(problem) => {
                        answer.set(None);
                        window.refuse(problem);
                    }
                }
            }
            Some(answer) => return answer,
            None => {}
        }
    }
}

/// Shows a window with pages until it is closed. `content` gives their state,
/// again after every `act`.
pub fn panel(spec: Spec, mut content: impl FnMut() -> State, mut act: impl FnMut(Press)) {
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
        let press = match (window.dropped.take(), window.pressed.take()) {
            (Some(press), _) => Some(press),
            (None, Some(id)) => window.meaning(id),
            (None, None) => continue,
        };
        if let Some(press) = press {
            // One thing at a time: nothing here while `act` asks something.
            // Not for the map: disabling would drop the mouse.
            let asks = matches!(press, Press::Button(..) | Press::Check(_));
            if asks {
                window.enable(false);
            }
            act(press);
            if asks {
                window.enable(true);
            }
            // Choosing on the map must not take the focus of the keyboard away.
            if matches!(press, Press::Button(..)) {
                window.to_front();
            }
        }
        window.fill(content());
    }
}

/// Ends an open `panel`, as its close button does.
pub fn close_panel() {
    let windows = WINDOWS.with(|w| w.borrow().clone());
    if let Some(window) = windows.iter().find(|w| !w.spec.pages.is_empty()) {
        window.press(NO);
    }
}

/// Brings an open `panel` in front.
pub fn raise_panel() {
    let windows = WINDOWS.with(|w| w.borrow().clone());
    if let Some(window) = windows.iter().find(|w| !w.spec.pages.is_empty()) {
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
        let start = spec.page;
        let window = Rc::new(Self {
            handle,
            spec,
            look: RefCell::new(Look::new(theme::palette(), dpi(handle))),
            error: RefCell::default(),
            frame: Cell::default(),
            answer: Rc::clone(answer),
            pressed: Cell::default(),
            dropped: Cell::default(),
            page: Cell::new(start),
            screens: RefCell::default(),
            drag: Cell::default(),
            ghost: Cell::default(),
            cards: RefCell::default(),
            filled: RefCell::default(),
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
        if spec.capture {
            controls.push((w!("STATIC"), EDIT, "", text));
            controls.push((w!("STATIC"), ERROR, "", text));
        } else if spec.field.is_some() {
            let style = tab | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
            controls.push((w!("EDIT"), EDIT, "", style));
            controls.push((w!("STATIC"), ERROR, "", text));
        }
        for (id, (_, label, _)) in (LINKS..).zip(&spec.links) {
            controls.push((w!("BUTTON"), id, label, tab));
        }
        let (mut button, mut check, mut combo) = (BUTTONS, CHECKS, COMBOS);
        let mut notes = LABELS + 50;
        let (mut lists, mut cards) = (LIST, CARDS);
        let mut columns = COLUMNS;
        for (id, (_, label, _)) in (CORNER..).zip(&spec.corner) {
            controls.push((w!("BUTTON"), id, label, tab));
        }
        for (page, content) in spec.pages.iter().enumerate() {
            controls.push((w!("BUTTON"), TABS + page as i32, &content.tab, tab));
            for widget in &content.widgets {
                match widget {
                    Widget::Map => {}
                    Widget::Combo(label) => {
                        let id = LABELS + combo - COMBOS;
                        controls.push((w!("STATIC"), id, label, text));
                        let style = CBS_DROPDOWNLIST | CBS_HASSTRINGS;
                        let style = tab | WS_VSCROLL | WINDOW_STYLE(style as u32);
                        controls.push((w!("COMBOBOX"), combo, "", style));
                        combo += 1;
                    }
                    Widget::Check(label) => {
                        let style = tab | WINDOW_STYLE(BS_AUTOCHECKBOX as u32);
                        controls.push((w!("BUTTON"), check, label, style));
                        check += 1;
                    }
                    Widget::Buttons(labels) => {
                        for label in labels {
                            controls.push((w!("BUTTON"), button, label, tab));
                            button += 1;
                        }
                    }
                    Widget::Columns(left, right) => {
                        controls.push((w!("STATIC"), columns, left, text));
                        let style = text | WINDOW_STYLE(2); // SS_RIGHT
                        controls.push((w!("STATIC"), columns + 1, right, style));
                        columns += 2;
                    }
                    Widget::List(_) => {
                        let style =
                            LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT;
                        let style = tab | WS_VSCROLL | WINDOW_STYLE(style as u32);
                        controls.push((w!("LISTBOX"), lists, "", style));
                        lists += 1;
                    }
                    Widget::Note(note) => {
                        controls.push((w!("STATIC"), notes, note, text));
                        notes += 1;
                    }
                    Widget::Card(card) => {
                        controls.push((w!("STATIC"), cards, card, text));
                        cards += 1;
                    }
                }
            }
        }
        if !spec.yes.is_empty() {
            controls.push((w!("BUTTON"), YES, &spec.yes, tab));
        }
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
        if self.spec.field.is_some() || self.spec.capture {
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
        if !self.spec.links.is_empty() {
            y += 6;
            let width = (inner + 6) / 2;
            for (n, id) in (LINKS..).take(self.spec.links.len()).enumerate() {
                let (column, row) = (n as i32 % 2, n as i32 / 2);
                let x = MARGIN - 3 + column * width;
                place(id, look.fonts.normal, (x, y + row * LINK, width, LINK));
            }
            y += (self.spec.links.len() as i32 + 1) / 2 * LINK;
        }
        if !self.spec.pages.is_empty() {
            y = self.arrange_pages(&look, y, &place);
        }
        if !self.spec.yes.is_empty() || !self.spec.no.is_empty() {
            y += 12 + BUTTON;
        }
        let top = y - BUTTON;
        let mut right = WIDTH - MARGIN;
        for (id, label) in [(NO, &self.spec.no), (YES, &self.spec.yes)] {
            if !label.is_empty() {
                let width = look.measure(self.handle, label, look.fonts.bold) + 32;
                let width = width.max(BUTTON_MIN);
                place(id, look.fonts.normal, (right - width, top, width, BUTTON));
                right -= width + 8;
            }
        }
        let mut whole = RECT {
            left: 0,
            top: 0,
            right: look.px(WIDTH),
            bottom: look.px(y + MARGIN),
        };
        // SAFETY: `whole` is writable; the styles are read from our window.
        unsafe {
            let style = WINDOW_STYLE(GetWindowLongPtrW(self.handle, GWL_STYLE) as u32);
            let ex_style = WINDOW_EX_STYLE(GetWindowLongPtrW(self.handle, GWL_EXSTYLE) as u32);
            let _ = AdjustWindowRectExForDpi(&mut whole, style, false, ex_style, look.dpi);
        }
        (whole.right - whole.left, whole.bottom - whole.top)
    }

    /// The tabs, and under them the current page. All pages get the height of
    /// the tallest one, so the window does not jump.
    fn arrange_pages(
        &self,
        look: &Look,
        mut y: i32,
        place: &impl Fn(i32, HFONT, (i32, i32, i32, i32)),
    ) -> i32 {
        let inner = WIDTH - 2 * MARGIN;
        let font = look.fonts.normal;
        let mut x = MARGIN - 3;
        for (id, page) in (TABS..).zip(&self.spec.pages) {
            let width = look.measure(self.handle, &page.tab, look.fonts.bold) + 28;
            place(id, font, (x, y, width, BUTTON));
            x += width + 2;
        }
        let mut x = WIDTH - MARGIN + 3;
        for (id, _) in (CORNER..)
            .zip(&self.spec.corner)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            x -= CORNER_SIDE;
            place(id, font, (x, y + 2, CORNER_SIDE, CORNER_SIDE));
        }
        y += BUTTON + 12;
        let (mut lists, mut cards) = (LIST, CARDS);
        let mut columns = COLUMNS;
        self.cards.borrow_mut().clear();
        let (mut button, mut check, mut combo) = (BUTTONS, CHECKS, COMBOS);
        let mut bottom = y;
        let mut notes = LABELS + 50;
        for (number, page) in self.spec.pages.iter().enumerate() {
            let shown = number == self.page.get();
            // A hidden control keeps a size of zero and is not shown.
            let put = |id: i32, font, rect| {
                if shown {
                    place(id, font, rect);
                }
                if let Some(control) = self.control(id) {
                    let how = if shown { SW_SHOWNA } else { SW_HIDE };
                    // SAFETY: our own control.
                    let _ = unsafe { ShowWindow(control, how) };
                }
            };
            let mut at = y;
            for widget in &page.widgets {
                match widget {
                    Widget::Map => {
                        if shown {
                            self.frame.set(RECT {
                                left: look.px(MARGIN),
                                top: look.px(at),
                                right: look.px(WIDTH - MARGIN),
                                bottom: look.px(at + MAP),
                            });
                        }
                        at += MAP + 10;
                    }
                    Widget::Combo(_) => {
                        put(LABELS + combo - COMBOS, font, (MARGIN, at + 5, LABEL, 22));
                        // The height is that of the open list.
                        put(combo, font, (MARGIN + LABEL, at, inner - LABEL, 260));
                        combo += 1;
                        at += 36;
                    }
                    Widget::Check(_) => {
                        put(check, font, (MARGIN - 3, at, inner + 6, BUTTON));
                        check += 1;
                        at += BUTTON;
                    }
                    Widget::Buttons(labels) => {
                        // From left to right, in as many lines as they need.
                        let mut x = MARGIN - 3;
                        for label in labels {
                            let width = look.measure(self.handle, label, look.fonts.bold) + 28;
                            let width = width.max(80);
                            if x > MARGIN && x + width > WIDTH - MARGIN + 3 {
                                x = MARGIN - 3;
                                at += BUTTON;
                            }
                            put(button, font, (x, at, width, BUTTON));
                            x += width + 2;
                            button += 1;
                        }
                        at += BUTTON + 6;
                    }
                    Widget::Columns(..) => {
                        let half = (inner - 24) / 2;
                        put(columns, look.fonts.small, (MARGIN + 12, at, half, 18));
                        let right = (MARGIN + 12 + half, at, half, 18);
                        put(columns + 1, look.fonts.small, right);
                        columns += 2;
                        at += 22;
                    }
                    Widget::List(rows) => {
                        if shown {
                            self.frame.set(RECT {
                                left: look.px(MARGIN),
                                top: look.px(at),
                                right: look.px(WIDTH - MARGIN),
                                bottom: look.px(at + rows * ROW + 8),
                            });
                        }
                        put(lists, font, (MARGIN + 4, at + 4, inner - 8, rows * ROW));
                        if let Some(control) = self.control(lists) {
                            let height = LPARAM(look.px(ROW) as isize);
                            // SAFETY: no pointers.
                            unsafe { SendMessageW(control, LB_SETITEMHEIGHT, None, Some(height)) };
                        }
                        lists += 1;
                        at += rows * ROW + 16;
                    }
                    Widget::Card(card) => {
                        let height =
                            look.wrapped_height(self.handle, card, inner - 24, look.fonts.normal);
                        put(cards, font, (MARGIN + 12, at + 10, inner - 24, height));
                        if shown {
                            self.cards.borrow_mut().push(RECT {
                                left: look.px(MARGIN),
                                top: look.px(at),
                                right: look.px(WIDTH - MARGIN),
                                bottom: look.px(at + height + 20),
                            });
                        }
                        cards += 1;
                        at += height + 28;
                    }
                    Widget::Note(note) => {
                        let height =
                            look.wrapped_height(self.handle, note, inner, look.fonts.small);
                        put(notes, look.fonts.small, (MARGIN, at, inner, height));
                        notes += 1;
                        at += height + 8;
                    }
                }
            }
            bottom = bottom.max(at);
        }
        bottom
    }

    /// The widgets of the current page.
    fn widgets(&self) -> &[Widget] {
        let page = self.spec.pages.get(self.page.get());
        page.map_or(&[], |p| &p.widgets)
    }

    /// The list of the current page.
    fn list(&self) -> Option<i32> {
        let before = self.spec.pages.iter().take(self.page.get());
        let count = before
            .flat_map(|p| &p.widgets)
            .filter(|w| matches!(w, Widget::List(_)))
            .count();
        let here = self.widgets().iter().any(|w| matches!(w, Widget::List(_)));
        here.then(|| LIST + count as i32)
    }

    /// The first button of the current page, for Enter on the list.
    fn first_button(&self) -> Option<i32> {
        let before = self.spec.pages.iter().take(self.page.get());
        let count: usize = before
            .flat_map(|p| &p.widgets)
            .map(|w| match w {
                Widget::Buttons(labels) => labels.len(),
                _ => 0,
            })
            .sum();
        let any = self
            .widgets()
            .iter()
            .any(|w| matches!(w, Widget::Buttons(_)));
        any.then(|| BUTTONS + count as i32)
    }

    /// Screen pixels per desktop pixel, and where the desktop's (0, 0) is drawn.
    fn map_scale(&self) -> Option<(f32, f32, f32)> {
        let screens = self.screens.borrow();
        let left = screens.iter().map(|s| s.area.0).min()?;
        let top = screens.iter().map(|s| s.area.1).min()?;
        let right = screens.iter().map(|s| s.area.0 + s.area.2).max()?;
        let bottom = screens.iter().map(|s| s.area.1 + s.area.3).max()?;
        let f = self.frame.get();
        let (w, h) = ((f.right - f.left) as f32, (f.bottom - f.top) as f32);
        // Room around, to drag a screen to any side.
        let scale = (w * 0.7 / (right - left) as f32).min(h * 0.7 / (bottom - top) as f32);
        let x = f.left as f32 + (w - (right + left) as f32 * scale) / 2.0;
        let y = f.top as f32 + (h - (bottom + top) as f32 * scale) / 2.0;
        Some((scale, x, y))
    }

    /// Where a rectangle of the desktop is on the map.
    fn on_map(&self, (x, y, w, h): (i32, i32, i32, i32)) -> Option<Area> {
        let (scale, left, top) = self.map_scale()?;
        let (l, t) = (left + x as f32 * scale, top + y as f32 * scale);
        Some(Area::new(l, t, l + w as f32 * scale, t + h as f32 * scale))
    }

    /// Where each screen is drawn, the dragged one under the mouse.
    fn map_areas(&self) -> Vec<Area> {
        let screens = self.screens.borrow();
        let area = |(n, s): (usize, &Screen)| {
            let mut area = self.on_map(s.area)?;
            if let Some((_, from, now)) = self.drag.get().filter(|d| d.0 == n && !s.off) {
                let (x, y) = ((now.0 - from.0) as f32, (now.1 - from.1) as f32);
                area = Area::new(area.left + x, area.top + y, area.right + x, area.bottom + y);
            }
            Some(area)
        };
        screens.iter().enumerate().filter_map(area).collect()
    }

    fn has_map(&self) -> bool {
        self.widgets().iter().any(|w| matches!(w, Widget::Map))
    }

    fn redraw(&self) {
        // SAFETY: our own window.
        let _ = unsafe { InvalidateRect(Some(self.handle), None, true) };
    }

    fn mouse(&self, message: u32, l: LPARAM) {
        let at = (
            i32::from(l.0 as u16 as i16),
            i32::from((l.0 >> 16) as u16 as i16),
        );
        match (message, self.drag.get()) {
            (WM_LBUTTONDOWN, _) if self.has_map() => {
                let (x, y) = (at.0 as f32, at.1 as f32);
                let hit = self
                    .map_areas()
                    .iter()
                    .rposition(|a| x >= a.left && x < a.right && y >= a.top && y < a.bottom);
                if let Some(n) = hit {
                    self.drag.set(Some((n, at, at)));
                    // Marked at once, before the app hears of it.
                    for (i, screen) in self.screens.borrow_mut().iter_mut().enumerate() {
                        screen.chosen = i == n;
                    }
                    self.redraw();
                    // SAFETY: our own window.
                    unsafe { SetCapture(self.handle) };
                }
            }
            (WM_MOUSEMOVE, Some((n, from, _))) => {
                self.drag.set(Some((n, from, at)));
                self.report_drag(n, from, at, false);
                self.redraw();
            }
            (WM_LBUTTONUP, Some((n, from, _))) => {
                self.drag.set(None);
                self.ghost.set(None);
                // SAFETY: no pointers.
                let _ = unsafe { ReleaseCapture() };
                self.report_drag(n, from, at, true);
                self.redraw();
            }
            _ => {}
        }
    }

    fn report_drag(&self, screen: usize, from: (i32, i32), at: (i32, i32), done: bool) {
        let Some((scale, ..)) = self.map_scale() else {
            return;
        };
        let (mut dx, mut dy) = (at.0 - from.0, at.1 - from.1);
        // A shaky click is not a move.
        if dx.abs() + dy.abs() < 4 {
            (dx, dy) = (0, 0);
        }
        let desktop = |d: i32| (d as f32 / scale) as i32;
        // SAFETY: no pointers.
        let magnet = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
        self.dropped.set(Some(Press::Drag {
            screen,
            by: (desktop(dx), desktop(dy)),
            magnet,
            done,
        }));
        self.signal(0);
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

    /// Puts the state into a `panel`, keeping the chosen rows.
    fn fill(&self, state: State) {
        let old = self.filled.take();
        let add = |control, message, row: &str| {
            let row = wide(row);
            let text = LPARAM(row.as_ptr() as isize);
            // SAFETY: our own control; the string lives during the call.
            unsafe { SendMessageW(control, message, None, Some(text)) };
        };
        for (n, (id, rows)) in (LIST..).zip(&state.rows).enumerate() {
            let Some(list) = self.control(id) else {
                continue;
            };
            if old.rows.get(n) == Some(rows) {
                continue;
            }
            let chosen = self.row_of(id).unwrap_or(0);
            // SAFETY: our own control.
            unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
            for row in rows {
                add(list, LB_ADDSTRING, row);
            }
            if !rows.is_empty() {
                let chosen = WPARAM(chosen.min(rows.len() - 1));
                // SAFETY: no pointers.
                unsafe { SendMessageW(list, LB_SETCURSEL, Some(chosen), None) };
            }
        }
        for (id, checked) in (CHECKS..).zip(&state.checks) {
            let Some(check) = self.control(id) else {
                continue;
            };
            let value = WPARAM(usize::from(*checked));
            // SAFETY: our own control. A click has flipped it already.
            unsafe { SendMessageW(check, BM_SETCHECK, Some(value), None) };
            // SAFETY: our own control.
            let _ = unsafe { InvalidateRect(Some(check), None, true) };
        }
        for (n, (id, combo_state)) in (COMBOS..).zip(&state.combos).enumerate() {
            let Some(combo) = self.control(id) else {
                continue;
            };
            if old.combos.get(n) == Some(combo_state) {
                continue;
            }
            let (choices, chosen) = combo_state;
            // SAFETY: our own control.
            unsafe { SendMessageW(combo, CB_RESETCONTENT, None, None) };
            for choice in choices {
                add(combo, CB_ADDSTRING, choice);
            }
            // SAFETY: our own control, no pointers.
            unsafe {
                SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(*chosen)), None);
                let _ = EnableWindow(combo, !choices.is_empty());
            }
        }
        for n in 0..100 {
            let Some(button) = self.control(BUTTONS + n) else {
                break;
            };
            let on = !state.disabled.contains(&(n as usize));
            // SAFETY: our own control.
            if unsafe { IsWindowEnabled(button) }.as_bool() != on {
                // SAFETY: our own control.
                let _ = unsafe { EnableWindow(button, on) };
            }
        }
        if *self.screens.borrow() != state.screens || self.ghost.get() != state.ghost {
            self.screens.borrow_mut().clone_from(&state.screens);
            self.ghost.set(state.ghost);
            self.redraw();
        }
        *self.filled.borrow_mut() = state;
    }

    /// The chosen row of the list.
    fn row(&self) -> Option<usize> {
        self.row_of(self.list()?)
    }

    fn row_of(&self, list: i32) -> Option<usize> {
        // SAFETY: our own control, no pointers.
        let row = unsafe { SendMessageW(self.control(list)?, LB_GETCURSEL, None, None) };
        usize::try_from(row.0).ok()
    }

    fn meaning(&self, id: i32) -> Option<Press> {
        let number = |base: i32| usize::try_from(id - base).ok();
        match id {
            RELOAD => Some(Press::Reload),
            CARDS.. => None,
            COMBOS..LABELS => {
                // SAFETY: our own control, no pointers.
                let chosen = unsafe { SendMessageW(self.control(id)?, CB_GETCURSEL, None, None) };
                Some(Press::Combo(
                    number(COMBOS)?,
                    usize::try_from(chosen.0).ok()?,
                ))
            }
            CHECKS.. => number(CHECKS).map(Press::Check),
            BUTTONS.. => number(BUTTONS).map(|n| Press::Button(n, self.row())),
            _ => None,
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
        self.focus(if self.spec.capture {
            YES
        } else if self.spec.field.is_some() {
            EDIT
        } else if !self.spec.pages.is_empty() {
            TABS + self.page.get() as i32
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
            TABS..BUTTONS => {
                self.page.set((id - TABS) as usize);
                self.refresh(None);
                self.redraw_controls();
            }
            BUTTONS..LABELS => self.signal(id),
            _ => {
                let at = |base| usize::try_from(id - base).ok();
                let link = at(LINKS).and_then(|n| self.spec.links.get(n)).map(|l| l.2);
                let corner = at(CORNER)
                    .and_then(|n| self.spec.corner.get(n))
                    .map(|c| c.2);
                if let Some(url) = corner.or(link) {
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

    /// The tabs show which page is on.
    fn redraw_controls(&self) {
        for id in (TABS..).take(self.spec.pages.len()) {
            if let Some(tab) = self.control(id) {
                // SAFETY: our own control.
                let _ = unsafe { InvalidateRect(Some(tab), None, true) };
            }
        }
    }

    fn background(&self, dc: HDC) {
        let look = Rc::clone(&self.look.borrow());
        let mut all = RECT::default();
        // SAFETY: `all` is writable.
        let _ = unsafe { GetClientRect(self.handle, &mut all) };
        let c = &look.palette;
        let ghost = match self.has_map() {
            true => self.ghost.get().and_then(|g| self.on_map(g)),
            false => None,
        };
        let cards = self.cards.borrow();
        let framed = self.spec.field.is_some()
            || self.spec.capture
            || self
                .widgets()
                .iter()
                .any(|w| matches!(w, Widget::List(_) | Widget::Map));
        let areas = match self.has_map() {
            true => self.map_areas(),
            false => Vec::new(),
        };
        let screens = self.screens.borrow();
        let shapes = |canvas: &mut Canvas, whole: Area| {
            canvas.clear(pixel(c.bg));
            let line = look.px(1).max(1) as f32;
            if framed {
                let f = self.frame.get();
                let [l, t, r, b] = [f.left, f.top, f.right, f.bottom].map(|v| v as f32);
                let (box_, radius) = (Area::new(l, t, r, b), look.px(6) as f32);
                canvas.fill(box_, radius, pixel(c.surface));
                canvas.outline(box_, radius, line, pixel(c.strong));
            }
            for card in cards.iter() {
                let [l, t, r, b] = [card.left, card.top, card.right, card.bottom].map(|v| v as f32);
                let (box_, radius) = (Area::new(l, t, r, b), look.px(6) as f32);
                canvas.fill(box_, radius, pixel(c.surface));
                canvas.outline(box_, radius, line * 2.0, pixel(c.accent));
            }
            for (area, screen) in areas.iter().zip(screens.iter()) {
                let (body, radius) = (area.inset(line), look.px(5) as f32);
                if screen.off {
                    let edge = if screen.chosen { c.accent } else { c.strong };
                    canvas.outline(body, radius, line * 2.0, pixel(edge));
                    let cross = body.inset(line * 6.0);
                    let ends = [(cross.left, cross.bottom), (cross.right, cross.top)];
                    canvas.line(&ends, line * 2.0, pixel(c.faint));
                } else {
                    let fill = if screen.chosen { c.accent } else { c.raised };
                    canvas.fill(body, radius, pixel(fill));
                    canvas.outline(body, radius, line, pixel(c.strong));
                }
            }
            if let Some(ghost) = ghost {
                canvas.outline(
                    ghost.inset(line),
                    look.px(5) as f32,
                    line * 2.0,
                    pixel(c.text),
                );
            }
            if c.contrast {
                canvas.outline(whole, 0.0, line, pixel(c.strong));
            }
        };
        let words = |dc: HDC, _: RECT| {
            for (area, screen) in areas.iter().zip(screens.iter()) {
                let rect = RECT {
                    left: area.left as i32,
                    top: area.top as i32,
                    right: area.right as i32,
                    bottom: area.bottom as i32,
                };
                let fore = match (screen.off, screen.chosen) {
                    (true, _) => c.faint,
                    (false, true) => c.on_accent,
                    (false, false) => c.text,
                };
                let how = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
                text(dc, &screen.label, rect, look.fonts.normal, fore, how);
            }
        };
        buffered(dc, &all, shapes, words);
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
            (EDIT | LIST..=LAST_LIST | CARDS.., _) => (c.text, c.surface, look.surface_brush),
            (ERROR, _) => (c.danger, c.bg, look.bg_brush),
            (COLUMNS..CARDS, _) => (c.dim, c.bg, look.bg_brush),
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
        let label_of = |id| {
            let mut buffer = [0u16; 128];
            let control = self.control(id);
            // SAFETY: our own control; the slice carries its length.
            let length = control.map_or(0, |c| unsafe { GetWindowTextW(c, &mut buffer) });
            String::from_utf16_lossy(&buffer[..length.max(0) as usize])
        };
        if (CHECKS..COMBOS).contains(&id) {
            return self.draw_check(draw, &look, focus, &label_of(id));
        }
        let corner = usize::try_from(id - CORNER)
            .ok()
            .and_then(|n| self.spec.corner.get(n));
        if let Some((icon, ..)) = corner {
            let px = |v: i32| look.px(v) as f32;
            let shapes = |canvas: &mut Canvas, all: Area| {
                canvas.clear(pixel(c.bg));
                let body = all.inset(px(3));
                if hot {
                    canvas.fill(body, px(6), pixel(c.raised));
                }
                canvas.icon(*icon, body.inset(px(5)), pixel(c.dim));
                if focus {
                    canvas.outline(all, px(9), px(2).max(1.0), pixel(c.text));
                }
            };
            return buffered(draw.hdc, &draw.rc, shapes, |_, _| {});
        }
        let tab = (TABS..BUTTONS).contains(&id);
        let current = tab && id - TABS == self.page.get() as i32;
        let action = (TABS..CHECKS).contains(&id).then(|| label_of(id));
        let disabled = has(CDIS_DISABLED.0);
        let link = usize::try_from(id - LINKS)
            .ok()
            .and_then(|n| self.spec.links.get(n));
        let danger = self.spec.danger && !c.contrast;
        if let Some((icon, label, _)) = link {
            return self.draw_link(draw, &look, (hot, focus), *icon, label);
        }
        let (label, fill, border, fore) = match id {
            YES if danger => (self.spec.yes.as_str(), c.danger, None, c.bg),
            YES => {
                let fill = if hot { c.accent_hover } else { c.accent };
                (self.spec.yes.as_str(), fill, None, c.on_accent)
            }
            _ if current => {
                let label = action.as_deref().unwrap_or_default();
                (label, c.raised, None, c.text)
            }
            _ if tab => {
                let fill = if hot { c.raised } else { c.bg };
                (action.as_deref().unwrap_or_default(), fill, None, c.dim)
            }
            _ => {
                let fill = if hot { c.raised } else { c.surface };
                let fore = if disabled { c.faint } else { c.text };
                let label = action.as_deref().unwrap_or(&self.spec.no);
                (label, fill, Some(c.strong), fore)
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
            let how = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
            text(dc, label, all, look.fonts.bold, fore, how);
        };
        buffered(draw.hdc, &draw.rc, shapes, words);
    }

    /// A tile with a picture and a name that opens a page.
    fn draw_link(
        &self,
        draw: &NMCUSTOMDRAW,
        look: &Look,
        (hot, focus): (bool, bool),
        icon: Icon,
        label: &str,
    ) {
        let c = &look.palette;
        let px = |v: i32| look.px(v) as f32;
        let shapes = |canvas: &mut Canvas, all: Area| {
            canvas.clear(pixel(c.bg));
            let body = all.inset(px(3));
            canvas.fill(body, px(6), pixel(if hot { c.raised } else { c.surface }));
            canvas.outline(body, px(6), px(1).max(1.0), pixel(c.strong));
            let top = (body.top + body.bottom - px(20)) / 2.0;
            let left = body.left + px(12);
            let square = Area::new(left, top, left + px(20), top + px(20));
            canvas.icon(icon, square, pixel(c.accent));
            if focus {
                canvas.outline(all, px(9), px(2).max(1.0), pixel(c.text));
            }
        };
        let words = |dc: HDC, all: RECT| {
            let rect = RECT {
                left: look.px(46),
                ..all
            };
            let how = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
            text(dc, label, rect, look.fonts.normal, c.text, how);
        };
        buffered(draw.hdc, &draw.rc, shapes, words);
    }

    fn draw_check(&self, draw: &NMCUSTOMDRAW, look: &Look, focus: bool, label: &str) {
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
            text(dc, label, rect, look.fonts.normal, c.text, how);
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
        let row = String::from_utf16_lossy(&name[..length.clamp(0, 255) as usize]);
        let (name, keys) = row.split_once('\t').unwrap_or((&row, ""));
        let (fill, fore) = match chosen {
            true => (c.accent, c.on_accent),
            false => (c.surface, c.text),
        };
        // One cap per key, from the right. Text without "+" is just a word.
        let mut caps: Vec<(&str, RECT, bool)> = Vec::new();
        let mut right = draw.rcItem.right - draw.rcItem.left - look.px(8);
        let middle = (draw.rcItem.bottom - draw.rcItem.top) / 2;
        for key in keys.rsplit('+').filter(|k| !k.is_empty()) {
            let boxed = keys.contains('+') || (key.starts_with('F') && key.len() <= 3);
            let width = look.measure(self.handle, key, look.fonts.small) + look.px(14);
            let width = width.max(look.px(24));
            let rect = RECT {
                left: right - width,
                top: middle - look.px(11),
                right,
                bottom: middle + look.px(11),
            };
            caps.push((key, rect, boxed));
            right -= width + look.px(4);
        }
        let shapes = |canvas: &mut Canvas, all: Area| {
            canvas.clear(pixel(c.surface));
            canvas.fill(all, look.px(4) as f32, pixel(fill));
            if !chosen {
                let y = all.bottom - 1.0;
                canvas.line(&[(all.left, y), (all.right, y)], 1.0, pixel(c.raised));
            }
            for (_, r, _) in caps.iter().filter(|cap| cap.2) {
                let [l, t, r, b] = [r.left, r.top, r.right, r.bottom].map(|v| v as f32);
                let cap = Area::new(all.left + l, all.top + t, all.left + r, all.top + b);
                canvas.fill(cap, look.px(4) as f32, pixel(c.bg));
                canvas.outline(
                    cap,
                    look.px(4) as f32,
                    look.px(1).max(1) as f32,
                    pixel(c.strong),
                );
            }
        };
        let words = |dc: HDC, all: RECT| {
            let rect = RECT {
                left: look.px(8),
                right,
                ..all
            };
            let how = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
            text(dc, name, rect, look.fonts.normal, fore, how);
            for (key, rect, boxed) in &caps {
                let color = if *boxed { c.text } else { fore };
                let color = if chosen || *boxed { color } else { c.dim };
                let how = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
                text(dc, key, *rect, look.fonts.small, color, how);
            }
        };
        buffered(draw.hDC, &draw.rcItem, shapes, words);
    }

    fn handle(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            WM_COMMAND if (w.0 >> 16) as u32 == BN_CLICKED && l.0 != 0 => {
                self.press((w.0 & 0xFFFF) as i32);
            }
            WM_COMMAND
                if (w.0 >> 16) as u32 == LBN_DBLCLK
                    && (LIST..=LAST_LIST).contains(&((w.0 & 0xFFFF) as i32)) =>
            {
                if let Some(button) = self.first_button() {
                    self.signal(button);
                }
            }
            WM_COMMAND
                if (w.0 >> 16) as u32 == CBN_SELCHANGE && (w.0 & 0xFFFF) as i32 >= COMBOS =>
            {
                self.signal((w.0 & 0xFFFF) as i32);
            }
            WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => self.mouse(message, l),
            WM_DRAWITEM if (LIST..=LAST_LIST).contains(&(w.0 as i32)) => {
                // SAFETY: this message carries a pointer to this structure.
                self.draw_row(unsafe { &*(l.0 as *const DRAWITEMSTRUCT) });
                return Some(LRESULT(1));
            }
            // Something may have changed while another window was in front.
            WM_ACTIVATE if w.0 & 0xFFFF != 0 && !self.spec.pages.is_empty() => {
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

    /// The keys pressed, as the text of the field. False: a key that keeps its
    /// meaning, so that the window can still be left with the keyboard.
    fn capture(&self, key: u16) -> bool {
        // SAFETY: no pointers.
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(k.0)) } < 0;
        let (ctrl, alt, shift) = (held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT));
        let win = held(VK_LWIN) || held(VK_RWIN);
        let plain = !(ctrl || alt || win);
        if plain && [VK_ESCAPE.0, VK_RETURN.0, VK_TAB.0, VK_SPACE.0].contains(&key) {
            return false;
        }
        let key = u8::try_from(key).unwrap_or(0);
        if let Some(shortcut) = Shortcut::new(ctrl, alt, shift, win, key) {
            self.write(EDIT, &shortcut.to_string());
            self.write(ERROR, "");
        }
        true
    }

    /// Enter and Esc. A key still held down from before never answers.
    fn key(&self, message: &MSG) -> bool {
        let repeated = message.lParam.0 & (1 << 30) != 0;
        if self.spec.capture && self.capture(message.wParam.0 as u16) {
            return true;
        }
        match message.wParam.0 as u16 {
            k if k == VK_ESCAPE.0 => self.press(NO),
            k if k == VK_RETURN.0 && !repeated => {
                // SAFETY: no pointers.
                let id = unsafe { GetDlgCtrlID(GetFocus()) };
                match id {
                    LIST..=LAST_LIST => {
                        if let Some(button) = self.first_button() {
                            self.signal(button);
                        }
                    }
                    // SAFETY: our own control, no pointers.
                    CHECKS..COMBOS => unsafe {
                        SendMessageW(GetFocus(), BM_CLICK, None, None);
                    },
                    COMBOS.. => {}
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
        let down = message.message == WM_KEYDOWN
            || (message.message == WM_SYSKEYDOWN && window.spec.capture);
        if ours && down && window.key(message) {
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
