// SPDX-License-Identifier: GPL-3.0-only
//! The main window: the screens to arrange, the profiles and the settings.

use super::*;
use crate::core::arrange::settle;
use crate::core::display::{Mode, Monitor, Scaling};
use crate::core::settings::Settings;
use crate::core::shortcut::Shortcut;
use crate::ui::dialog::{Page, Screen, State, Widget};

// Buttons, boxes and drop-downs, numbered through all pages.
const APPLY: usize = 0;
const REVERT: usize = 1;
const ALL: usize = 2;
const OFF: usize = 3;
const SWITCH: usize = 4;
const RENAME: usize = 5;
const UPDATE: usize = 6;
const EXPORT: usize = 7;
const DELETE: usize = 8;
const SAVE_NEW: usize = 9;
const IMPORT: usize = 10;
const SET_KEY: usize = 11;
const CLEAR_KEY: usize = 12;
const REPORT: usize = 13;
const ABOUT_US: usize = 14;

const ON: usize = 0;
const MAIN: usize = 1;
const OFF_SHORTCUT: usize = 2;
const START: usize = 3;

const MONITOR: usize = 0;
const RESOLUTION: usize = 1;
const REFRESH: usize = 2;
const LANGUAGE: usize = 3;

const LANGUAGES: [&str; 3] = ["", "en", "pl"];
const SHORTCUTS_PAGE: usize = 2;
const SETTINGS_PAGE: usize = 3;

/// The rows of the shortcut list: these two, then the profiles.
const ROW_ALL_ON: usize = 0;
const ROW_ALL_OFF: usize = 1;

/// What the window shows: the screens as the user arranges them before
/// "Apply", and what was read at the last look. Reading takes a moment, so a
/// click on the map does not do it.
#[derive(Default)]
pub(super) struct Draft {
    monitors: Vec<Monitor>,
    chosen: usize,
    main: usize,
    changed: bool,
    /// Something may be different by now: read again.
    stale: bool,
    rows: Vec<String>,
    keys: Vec<String>,
    /// Where the dragged screen would land.
    ghost: Option<(i32, i32, i32, i32)>,
    /// Width, height and Hz of every monitor.
    modes: Vec<Vec<(u32, u32, u32)>>,
}

impl Draft {
    fn on(&self) -> usize {
        self.monitors.iter().filter(|m| m.mode.is_some()).count()
    }

    fn mode(&mut self) -> Option<&mut Mode> {
        self.monitors.get_mut(self.chosen)?.mode.as_mut()
    }

    /// Sizes of the chosen monitor, the largest first.
    fn sizes(&self) -> Vec<(u32, u32)> {
        let modes = self.modes.get(self.chosen).map_or(&[][..], Vec::as_slice);
        let mut sizes: Vec<(u32, u32)> = modes.iter().map(|m| (m.0, m.1)).collect();
        sizes.sort_unstable_by_key(|&(w, h)| std::cmp::Reverse((w * h, w)));
        sizes.dedup();
        sizes
    }

    /// Refresh rates of the chosen monitor at its size, the highest first.
    fn rates(&self) -> Vec<u32> {
        let Some(mode) = self.monitors.get(self.chosen).and_then(|m| m.mode) else {
            return Vec::new();
        };
        let modes = self.modes.get(self.chosen).map_or(&[][..], Vec::as_slice);
        let mut rates: Vec<u32> = modes
            .iter()
            .filter(|m| (m.0, m.1) == (mode.width, mode.height))
            .map(|m| m.2)
            .collect();
        rates.sort_unstable_by(|a, b| b.cmp(a));
        rates.dedup();
        rates
    }

    fn arrange(&mut self, last: Option<usize>) {
        settle(&mut self.monitors, self.main, last, false);
        self.changed = true;
    }

    /// The map has the monitors in their order. While the mouse is held only
    /// the place where the screen would land is shown.
    fn drag(&mut self, screen: usize, by: (i32, i32), magnet: bool, done: bool) {
        self.ghost = None;
        self.chosen = screen.min(self.monitors.len().saturating_sub(1));
        if by == (0, 0) || self.on() < 2 {
            return;
        }
        let mut moved = self.monitors.clone();
        let Some(mode) = moved.get_mut(screen).and_then(|m| m.mode.as_mut()) else {
            return;
        };
        (mode.x, mode.y) = (mode.x + by.0, mode.y + by.1);
        settle(&mut moved, self.main, Some(screen), magnet);
        if done {
            self.monitors = moved;
            self.changed = true;
            return;
        }
        // The places are relative to the main screen, which may be the dragged
        // one: another screen tells how far everything has shifted.
        let at = |m: &Monitor| m.mode.map_or((0, 0), |m| (m.x, m.y));
        let other = (0..moved.len()).find(|&n| n != screen && moved[n].mode.is_some());
        if let (Some(other), Some(mode)) = (other, moved[screen].mode) {
            let (was, now) = (at(&self.monitors[other]), at(&moved[other]));
            let (w, h) = (mode.width as i32, mode.height as i32);
            self.ghost = Some((mode.x + was.0 - now.0, mode.y + was.1 - now.1, w, h));
        }
    }

    /// Every monitor on the map, the ones turned off in a column to the right.
    fn screens(&self, off_word: &str) -> Vec<Screen> {
        let on = self.monitors.iter().filter_map(|m| m.mode);
        let right = on.clone().map(|m| m.x + m.width as i32).max().unwrap_or(0);
        let mut top = on.map(|m| m.y).min().unwrap_or(0);
        let screen = |(n, m): (usize, &Monitor)| {
            let number = (n + 1).to_string();
            let (area, label, off) = match m.mode {
                Some(m) => ((m.x, m.y, m.width as i32, m.height as i32), number, false),
                None => {
                    let area = (right + 400, top, 1600, 900);
                    top += 1000;
                    (area, format!("{number} · {off_word}"), true)
                }
            };
            Screen {
                area,
                label,
                chosen: n == self.chosen,
                off,
            }
        };
        self.monitors.iter().enumerate().map(screen).collect()
    }

    fn toggle(&mut self) {
        let n = self.chosen;
        let right = self
            .monitors
            .iter()
            .filter_map(|m| m.mode)
            .map(|m| m.x + m.width as i32)
            .max()
            .unwrap_or(0);
        let others = self.on();
        let Some(monitor) = self.monitors.get_mut(n) else {
            return;
        };
        if monitor.mode.is_some() {
            // The last working screen is never turned off.
            if others < 2 {
                return;
            }
            monitor.mode = None;
            if self.main == n {
                let next = self.monitors.iter().position(|m| m.mode.is_some());
                self.main = next.unwrap_or(0);
            }
        } else {
            let best = self
                .modes
                .get(n)
                .and_then(|modes| modes.iter().copied().max_by_key(|m| (m.0 * m.1, m.2)));
            let Some((width, height, hz)) = best else {
                return;
            };
            monitor.mode = Some(Mode {
                width,
                height,
                x: right,
                y: 0,
                refresh: (hz, 1),
                rotation: 0,
                scaling: Scaling::Preferred,
            });
        }
        self.arrange(None);
    }

    fn resize(&mut self, choice: usize) {
        let Some(&(width, height)) = self.sizes().get(choice) else {
            return;
        };
        let Some(mode) = self.mode() else { return };
        (mode.width, mode.height) = (width, height);
        mode.scaling = Scaling::Preferred;
        let hz = mode.refresh_hz().map_or(0, |hz| hz.round() as u32);
        // The same rate if this size has it, otherwise its highest.
        let rates = self.rates();
        let rate = rates.iter().find(|&&r| r == hz).or(rates.first()).copied();
        if let (Some(rate), Some(mode)) = (rate, self.mode()) {
            mode.refresh = (rate, 1);
        }
        self.arrange(None);
    }

    fn set_rate(&mut self, choice: usize) {
        if let Some(&rate) = self.rates().get(choice)
            && let Some(mode) = self.mode()
        {
            mode.refresh = (rate, 1);
            self.changed = true;
        }
    }
}

impl Tray {
    /// The window, until it is closed. The tray keeps working.
    pub(super) fn window(&self) {
        if self.in_settings.replace(true) {
            return dialog::raise_panel();
        }
        *self.draft.borrow_mut() = Draft {
            stale: true,
            ..Draft::default()
        };
        let mut page = 0;
        loop {
            self.reopen.set(None);
            dialog::panel(
                self.window_spec(page),
                || self.window_state(),
                |press| self.window_press(press),
            );
            // Another language: the same window with other words.
            match self.reopen.get() {
                Some(again) => page = again,
                None => break,
            }
        }
        self.in_settings.set(false);
    }

    fn window_spec(&self, page: usize) -> Spec {
        let text = |key: &str| self.text(key);
        let buttons = |keys: &[&str]| Widget::Buttons(keys.iter().map(|k| text(k)).collect());
        let combo = |key| Widget::Combo(text(key));
        let check = |key| Widget::Check(text(key));
        let corner = vec![
            (Icon::Github, text("window.github"), GITHUB_URL),
            (Icon::Globe, text("about.author"), AUTHOR_URL),
            (Icon::Coffee, text("about.support"), SUPPORT_URL),
        ];
        let tab = |key, widgets| Page {
            tab: text(key),
            widgets,
        };
        Spec {
            title: text("app.name"),
            page,
            corner,
            pages: vec![
                tab(
                    "window.screens",
                    vec![
                        Widget::Map,
                        Widget::Note(text("window.magnet")),
                        combo("window.monitor"),
                        check("window.on"),
                        check("window.main"),
                        combo("window.resolution"),
                        combo("window.refresh"),
                        buttons(&["window.apply", "window.revert"]),
                        Widget::Note(text("window.hint")),
                        buttons(&["tray.all_on", "tray.sleep"]),
                        Widget::Card(self.wake_note()),
                    ],
                ),
                tab(
                    "window.profiles",
                    vec![
                        Widget::List(7),
                        buttons(&[
                            "settings.switch",
                            "settings.rename",
                            "settings.update",
                            "settings.export",
                            "settings.delete",
                        ]),
                        buttons(&["tray.save", "tray.import"]),
                    ],
                ),
                tab(
                    "window.shortcuts",
                    vec![
                        Widget::Columns(text("window.function"), text("window.shortcut")),
                        Widget::List(9),
                        buttons(&["window.set_key", "window.clear_key"]),
                        check("window.sleep_shortcut"),
                        Widget::Note(text("window.shortcuts_note")),
                    ],
                ),
                tab(
                    "window.settings",
                    vec![
                        combo("window.language"),
                        check("tray.autostart"),
                        buttons(&["settings.report", "tray.about"]),
                    ],
                ),
            ],
            ..Spec::default()
        }
    }

    /// How to get the monitors back; it has to be read before they go off.
    fn wake_note(&self) -> String {
        let settings = self.session.borrow().settings();
        let off = match (settings.sleep_shortcut, settings.all_off()) {
            (true, key) if !key.is_empty() => self.i18n.t_args("window.off_key", &[("key", key)]),
            _ => self.text("window.off_key_none"),
        };
        let mut lines = vec![self.text("window.sleep_note")];
        let on = settings.all_on();
        if !on.is_empty() {
            lines.push(self.i18n.t_args("window.wake_key", &[("key", on)]));
        }
        lines.push(off);
        lines.join("\n")
    }

    /// Profiles, monitors and shortcuts, as they are now.
    fn read_again(&self) {
        let (profiles, active) = self.refresh();
        let row = |(n, entry): (usize, &Entry)| {
            let name = entry.profile.name.as_str();
            match active == Some(n) {
                true => self.i18n.t_args("profile.active", &[("name", name)]),
                false => name.to_owned(),
            }
        };
        let rows = profiles.iter().enumerate().map(row).collect();

        let settings = self.session.borrow().settings();
        let line = |name: &str, key: &str| {
            let key = match key {
                "" => self.i18n.t("window.no_key"),
                key => key,
            };
            format!("{name}\t{key}")
        };
        let off_name = self.i18n.t("tray.sleep");
        let off_name = match settings.sleep_shortcut {
            true => off_name.to_owned(),
            false => self
                .i18n
                .t_args("window.key_inactive", &[("line", off_name)]),
        };
        let off = line(&off_name, settings.all_off());
        let mut keys = vec![line(self.i18n.t("tray.all_on"), settings.all_on()), off];
        keys.extend(profiles.iter().map(|entry| {
            let shortcut = entry.profile.shortcut.as_deref().unwrap_or("");
            line(&entry.profile.name, shortcut)
        }));
        *self.listed.borrow_mut() = profiles;

        let monitors = self.session.borrow_mut().monitors().unwrap_or_default();
        let mut draft = self.draft.borrow_mut();
        (draft.rows, draft.keys, draft.stale) = (rows, keys, false);
        if draft.changed {
            return;
        }
        // Asking Windows for all modes is slow: only when something differs.
        if draft.monitors != monitors {
            draft.modes = monitors
                .iter()
                .map(|m| self.session.borrow_mut().modes(m.output))
                .collect();
        }
        let main = monitors
            .iter()
            .position(|m| m.mode.is_some_and(|m| m.is_main()));
        draft.main = main.unwrap_or(0);
        draft.chosen = draft.chosen.min(monitors.len().saturating_sub(1));
        draft.monitors = monitors;
    }

    fn window_state(&self) -> State {
        if self.draft.borrow().stale {
            self.read_again();
        }
        let draft = self.draft.borrow();

        let name = |n: usize, m: &Monitor| {
            let name = m.name.as_deref();
            let name = name.unwrap_or(self.i18n.t("displays.unnamed"));
            format!("{} · {name}", n + 1)
        };
        let monitors = draft.monitors.iter().enumerate().map(|(n, m)| {
            let name = name(n, m);
            match m.mode {
                Some(_) => name,
                None => self.i18n.t_args("window.off", &[("name", &name)]),
            }
        });
        let mode = draft.monitors.get(draft.chosen).and_then(|m| m.mode);
        let (sizes, rates) = (draft.sizes(), draft.rates());
        let size = mode.and_then(|m| sizes.iter().position(|&s| s == (m.width, m.height)));
        let hz = mode.and_then(|m| m.refresh_hz()).unwrap_or(0.0);
        let rate = (0..rates.len())
            .min_by(|&a, &b| {
                let off = |n: usize| (f64::from(rates[n]) - hz).abs();
                off(a).total_cmp(&off(b))
            })
            .unwrap_or(0);
        let shown = |on: bool, list: Vec<String>| if on { list } else { Vec::new() };
        let sizes = sizes.iter().map(|(w, h)| format!("{w} × {h}")).collect();
        let rates = rates
            .iter()
            .map(|hz| self.i18n.t_args("window.hz", &[("hz", &hz.to_string())]))
            .collect();

        let settings = self.session.borrow().settings();
        let language = LANGUAGES.iter().position(|l| *l == settings.language);
        let languages =
            ["window.language_auto", "language.en", "language.pl"].map(|key| self.text(key));

        let mut disabled = Vec::new();
        if !draft.changed {
            disabled.extend([APPLY, REVERT]);
        }
        if draft.rows.is_empty() {
            disabled.extend([SWITCH, RENAME, UPDATE, EXPORT, DELETE]);
        }
        State {
            rows: vec![draft.rows.clone(), draft.keys.clone()],
            checks: vec![
                mode.is_some(),
                draft.chosen == draft.main && mode.is_some(),
                settings.sleep_shortcut,
                crate::platform::autostart(),
            ],
            combos: vec![
                (monitors.collect(), draft.chosen),
                (shown(mode.is_some(), sizes), size.unwrap_or(0)),
                (shown(mode.is_some(), rates), rate),
                (languages.into(), language.unwrap_or(0)),
            ],
            disabled,
            screens: draft.screens(self.i18n.t("window.off_short")),
            ghost: draft.ghost,
        }
    }

    fn window_press(&self, press: Press) {
        match press {
            Press::Drag {
                screen,
                by,
                magnet,
                done,
            } => self.draft.borrow_mut().drag(screen, by, magnet, done),
            Press::Combo(MONITOR, n) => self.draft.borrow_mut().chosen = n,
            Press::Combo(RESOLUTION, n) => self.draft.borrow_mut().resize(n),
            Press::Combo(REFRESH, n) => self.draft.borrow_mut().set_rate(n),
            Press::Combo(LANGUAGE, n) => {
                let language = LANGUAGES.get(n).copied().unwrap_or("");
                self.change(|s| s.language = language.to_owned());
                I18n::choose(language);
                self.reopen_on(SETTINGS_PAGE);
            }
            Press::Check(ON) => self.draft.borrow_mut().toggle(),
            Press::Check(MAIN) => {
                let mut draft = self.draft.borrow_mut();
                let chosen = draft.chosen;
                if draft.mode().is_some() && draft.main != chosen {
                    draft.main = chosen;
                    draft.arrange(None);
                }
            }
            Press::Check(START) => self.toggle_autostart(),
            Press::Check(OFF_SHORTCUT) => {
                self.change(|s| s.sleep_shortcut = !s.sleep_shortcut);
                // The card under the screens says which keys work: build anew.
                self.refresh();
                self.reopen_on(SHORTCUTS_PAGE);
            }
            Press::Combo(..) | Press::Check(_) => {}
            Press::Button(button, row) => {
                self.window_button(button, row);
                self.draft.borrow_mut().stale = true;
            }
            Press::Reload => self.draft.borrow_mut().stale = true,
        }
    }

    fn reopen_on(&self, page: usize) {
        self.reopen.set(Some(page));
        dialog::close_panel();
    }

    fn window_button(&self, button: usize, row: Option<usize>) {
        let entry = row.and_then(|row| self.listed.borrow().get(row).cloned());
        match button {
            APPLY => {
                let monitors = self.draft.borrow().monitors.clone();
                self.act(|session| session.try_layout(&monitors));
                self.draft.borrow_mut().changed = false;
            }
            REVERT => self.draft.borrow_mut().changed = false,
            ALL => {
                self.draft.borrow_mut().changed = false;
                self.all_on();
            }
            OFF => self.sleep(),
            SWITCH => {
                if let Some(entry) = entry {
                    self.draft.borrow_mut().changed = false;
                    self.act(|session| session.switch(&entry));
                }
            }
            RENAME => self.rename(entry),
            UPDATE => self.update(entry),
            EXPORT => self.export(entry),
            DELETE => self.delete(entry),
            SAVE_NEW => self.save(),
            IMPORT => self.import(),
            SET_KEY => {
                if let Some(row) = row {
                    self.set_key(row);
                }
            }
            CLEAR_KEY => {
                if let Some(row) = row {
                    self.store_key(row, "");
                    self.reopen_on(SHORTCUTS_PAGE);
                }
            }
            REPORT => self.report(),
            ABOUT_US => {
                self.ask(about(&self.i18n), |_| Ok(()));
            }
            _ => {}
        }
    }

    /// The name of the function in a row of the shortcut list.
    fn function(&self, row: usize) -> Option<String> {
        match row {
            ROW_ALL_ON => Some(self.text("tray.all_on")),
            ROW_ALL_OFF => Some(self.text("tray.sleep")),
            _ => {
                let listed = self.listed.borrow();
                listed.get(row - 2).map(|e| e.profile.name.clone())
            }
        }
    }

    /// Which other function has this shortcut.
    fn taken_by(&self, shortcut: Shortcut, row: usize) -> Option<String> {
        let settings = self.session.borrow().settings();
        let taken = {
            let profiles = self.listed.borrow();
            let own = profiles
                .iter()
                .map(|e| e.profile.shortcut.as_deref().unwrap_or(""));
            [settings.all_on(), settings.all_off()]
                .into_iter()
                .chain(own)
                .enumerate()
                .find(|&(n, text)| n != row && Shortcut::parse(text) == Some(shortcut))
                .map(|(n, _)| n)
        };
        taken.and_then(|n| self.function(n))
    }

    /// Asks for the keys; two functions never get the same ones.
    fn set_key(&self, row: usize) {
        let Some(name) = self.function(row) else {
            return;
        };
        let spec = Spec {
            capture: true,
            ..self.question("shortcut", &name)
        };
        // Our own shortcuts would swallow the keys being chosen.
        self.drop_shortcuts();
        let mut chosen = String::new();
        let accept = |text: &str| {
            let Some(shortcut) = Shortcut::parse(text) else {
                return Err(self.text("shortcut.none"));
            };
            if let Some(other) = self.taken_by(shortcut, row) {
                let args = [("key", text), ("name", other.as_str())];
                return Err(self.i18n.t_args("shortcut.taken", &args));
            }
            chosen = text.to_owned();
            Ok(())
        };
        if self.ask(spec, accept) {
            self.store_key(row, &chosen);
            self.reopen_on(SHORTCUTS_PAGE);
        }
        self.refresh();
    }

    fn store_key(&self, row: usize, key: &str) {
        match row {
            ROW_ALL_ON => self.change(|s| s.all_on = Some(key.to_owned())),
            ROW_ALL_OFF => self.change(|s| s.all_off = Some(key.to_owned())),
            _ => {
                let entry = self.listed.borrow().get(row - 2).cloned();
                let Some(entry) = entry else { return };
                let saved = self.session.borrow().set_shortcut(&entry, key);
                if let Err(problem) = saved {
                    self.notify(&problem);
                }
            }
        }
        self.refresh();
    }

    /// One choice of the user, written to `settings.toml`.
    fn change(&self, change: impl FnOnce(&mut Settings)) {
        let saved = self.session.borrow().change_settings(change);
        if let Err(problem) = saved {
            self.notify(&problem);
        }
    }
}
