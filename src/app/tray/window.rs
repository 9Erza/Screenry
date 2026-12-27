// SPDX-License-Identifier: GPL-3.0-only
//! The main window: the screens to arrange, the profiles and the settings.

use super::*;
use crate::core::arrange::settle;
use crate::core::display::{Mode, Monitor, Scaling};
use crate::core::settings::Settings;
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
const REPORT: usize = 11;
const ABOUT_US: usize = 12;

const ON: usize = 0;
const MAIN: usize = 1;
const START: usize = 2;
const OFF_SHORTCUT: usize = 3;

const MONITOR: usize = 0;
const RESOLUTION: usize = 1;
const REFRESH: usize = 2;
const LANGUAGE: usize = 3;

const LANGUAGES: [&str; 3] = ["", "en", "pl"];

/// The screens as the user arranges them, before "Apply".
#[derive(Default)]
pub(super) struct Draft {
    monitors: Vec<Monitor>,
    chosen: usize,
    main: usize,
    changed: bool,
    /// Width, height and Hz of every monitor, read once per look.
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
        settle(&mut self.monitors, self.main, last);
        self.changed = true;
    }

    fn drag(&mut self, screen: usize, by: (i32, i32)) {
        let on = |m: &&(usize, &Monitor)| m.1.mode.is_some();
        let found = self
            .monitors
            .iter()
            .enumerate()
            .filter(|m| on(&m))
            .nth(screen);
        let Some(n) = found.map(|m| m.0) else { return };
        self.chosen = n;
        if by == (0, 0) || self.on() < 2 {
            return;
        }
        if let Some(mode) = self.mode() {
            (mode.x, mode.y) = (mode.x + by.0, mode.y + by.1);
            self.arrange(Some(n));
        }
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
        *self.draft.borrow_mut() = Draft::default();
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
        let tab = |key, widgets| Page {
            tab: text(key),
            widgets,
        };
        Spec {
            title: text("app.name"),
            page,
            pages: vec![
                tab(
                    "window.screens",
                    vec![
                        Widget::Map,
                        combo("window.monitor"),
                        check("window.on"),
                        check("window.main"),
                        combo("window.resolution"),
                        combo("window.refresh"),
                        buttons(&["window.apply", "window.revert"]),
                        Widget::Note(text("window.hint")),
                        buttons(&["tray.all_on", "tray.sleep"]),
                        Widget::Note(self.wake_note()),
                    ],
                ),
                tab(
                    "window.profiles",
                    vec![
                        Widget::List,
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
                    "window.settings",
                    vec![
                        combo("window.language"),
                        check("tray.autostart"),
                        check("window.sleep_shortcut"),
                        Widget::Note(text("window.sleep_note")),
                        buttons(&["settings.report", "tray.about"]),
                    ],
                ),
            ],
            ..Spec::default()
        }
    }

    /// How to get the monitors back; it has to be read before they go off.
    fn wake_note(&self) -> String {
        let mut note = self.text("window.sleep_note");
        if self.shortcuts.borrow().contains(&0) {
            let key = self.shortcut(0);
            let all = self.i18n.t_args("window.wake_key", &[("key", &key)]);
            note = format!("{note} {all}");
        }
        note
    }

    fn window_state(&self) -> State {
        let (profiles, active) = self.refresh();
        let row = |(n, entry): (usize, &Entry)| {
            let name = entry.profile.name.as_str();
            match active == Some(n) {
                true => self.i18n.t_args("profile.active", &[("name", name)]),
                false => name.to_owned(),
            }
        };
        let rows: Vec<String> = profiles.iter().enumerate().map(row).collect();
        let empty = rows.is_empty();
        *self.listed.borrow_mut() = profiles;

        let changed = self.draft.borrow().changed;
        if !changed {
            let monitors = self.session.borrow_mut().monitors().unwrap_or_default();
            let modes = monitors
                .iter()
                .map(|m| self.session.borrow_mut().modes(m.output))
                .collect();
            let mut draft = self.draft.borrow_mut();
            let main = monitors
                .iter()
                .position(|m| m.mode.is_some_and(|m| m.is_main()));
            draft.main = main.unwrap_or(0);
            draft.chosen = draft.chosen.min(monitors.len().saturating_sub(1));
            draft.monitors = monitors;
            draft.modes = modes;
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
        let screens = draft.monitors.iter().enumerate().filter_map(|(n, m)| {
            let mode = m.mode?;
            Some(Screen {
                area: (mode.x, mode.y, mode.width as i32, mode.height as i32),
                label: (n + 1).to_string(),
                chosen: n == draft.chosen,
            })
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
        if empty {
            disabled.extend([SWITCH, RENAME, UPDATE, EXPORT, DELETE]);
        }
        State {
            rows,
            checks: vec![
                mode.is_some(),
                draft.chosen == draft.main && mode.is_some(),
                crate::platform::autostart(),
                settings.sleep_shortcut,
            ],
            combos: vec![
                (monitors.collect(), draft.chosen),
                (shown(mode.is_some(), sizes), size.unwrap_or(0)),
                (shown(mode.is_some(), rates), rate),
                (languages.into(), language.unwrap_or(0)),
            ],
            disabled,
            screens: screens.collect(),
        }
    }

    fn window_press(&self, press: Press) {
        match press {
            Press::Button(button, row) => self.window_button(button, row),
            Press::Screen(screen, x, y) => self.draft.borrow_mut().drag(screen, (x, y)),
            Press::Combo(MONITOR, n) => self.draft.borrow_mut().chosen = n,
            Press::Combo(RESOLUTION, n) => self.draft.borrow_mut().resize(n),
            Press::Combo(REFRESH, n) => self.draft.borrow_mut().set_rate(n),
            Press::Combo(LANGUAGE, n) => {
                let language = LANGUAGES.get(n).copied().unwrap_or("");
                self.change(|s| s.language = language.to_owned());
                I18n::choose(language);
                self.reopen.set(Some(2));
                dialog::close_panel();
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
                self.refresh();
            }
            Press::Combo(..) | Press::Check(_) => {}
        }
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
            REPORT => self.report(),
            ABOUT_US => {
                self.ask(about(&self.i18n), |_| Ok(()));
            }
            _ => {}
        }
    }

    /// One choice of the user, written to `settings.toml`.
    fn change(&self, change: impl FnOnce(&mut Settings)) {
        let saved = self.session.borrow().change_settings(change);
        if let Err(problem) = saved {
            self.notify(&problem);
        }
    }
}
