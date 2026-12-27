// SPDX-License-Identifier: GPL-3.0-only
//! Monitors that exist only in memory: for the tests, and for debug builds with
//! `SCREENRY_FAKE` set, where the whole program can be tried without touching a
//! real screen.

use std::collections::VecDeque;

use super::display::{
    Connector, Layout, Mode, Model, Monitor, OutputId, Scaling, Serial, SerialNumber, layout,
};
use super::switch::{Action, Platform, PlatformError, Request};

/// A monitor on output `target`; its port has the same number.
pub fn monitor(
    target: u32,
    model: &str,
    serial: Option<&str>,
    place: Option<(i32, i32)>,
) -> Monitor {
    Monitor {
        output: OutputId {
            adapter: (0, 1),
            target,
        },
        name: Some(model.to_owned()),
        model: Some(Model {
            manufacturer: model.to_owned(),
            product: 1,
        }),
        serial: serial.map_or(Serial::Missing, |s| {
            Serial::Usable(SerialNumber(s.to_owned()))
        }),
        connector: Connector::DisplayPort,
        connector_instance: target,
        mode: place.map(|(x, y)| Mode {
            width: 1920,
            height: 1080,
            x,
            y,
            refresh: (144, 1),
            rotation: 0,
            scaling: Scaling::Identity,
        }),
    }
}

/// How the fake answers one change of the layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reply {
    Obey,
    /// An error, nothing changes.
    Fail,
    /// Reports success, but one monitor ends up at another refresh rate.
    Differ,
}

pub struct Fake {
    pub monitors: Vec<Monitor>,
    /// What the system would use after a restart.
    pub saved: Layout,
    pub reject: bool,
    pub remote: bool,
    /// Answers to the next changes; then it obeys.
    pub replies: VecDeque<Reply>,
    /// Changes made, for "nothing was touched".
    pub changes: usize,
    /// Every monitor was off at some moment.
    pub went_dark: bool,
}

impl Fake {
    pub fn new(monitors: Vec<Monitor>) -> Self {
        Self {
            saved: layout(&monitors),
            monitors,
            reject: false,
            remote: false,
            replies: VecDeque::new(),
            changes: 0,
            went_dark: false,
        }
    }

    /// Three monitors to play with.
    #[cfg(windows)]
    pub fn demo() -> Self {
        Self::new(vec![
            monitor(1, "FAKE LEFT", None, Some((0, 0))),
            monitor(2, "FAKE RIGHT", None, Some((1920, 0))),
            monitor(3, "FAKE OFF", None, None),
        ])
    }

    fn set_layout(&mut self, wanted: &Layout) {
        for monitor in &mut self.monitors {
            let found = wanted.iter().find(|(o, _)| *o == monitor.output);
            monitor.mode = found.map(|(_, mode)| *mode);
        }
        self.went_dark |= layout(&self.monitors).is_empty();
    }
}

impl Platform for Fake {
    fn monitors(&mut self) -> Result<Vec<Monitor>, PlatformError> {
        if self.remote {
            return Err(PlatformError::Remote);
        }
        Ok(self.monitors.clone())
    }

    fn set(&mut self, request: Request, action: Action) -> Result<(), PlatformError> {
        if action == Action::Validate {
            let refused = self.reject.then_some(PlatformError::Code(87));
            return refused.map_or(Ok(()), Err);
        }
        let reply = self.replies.pop_front().unwrap_or(Reply::Obey);
        if reply == Reply::Fail {
            return Err(PlatformError::Code(31));
        }
        self.changes += 1;
        let mut wanted = match request {
            Request::Layout(wanted) => wanted.clone(),
            Request::Saved => self.saved.clone(),
            Request::All => (0..)
                .zip(&self.monitors)
                .filter_map(|(n, m)| {
                    let new = monitor(0, "", None, Some((n * 1920, 0)));
                    Some((m.output, new.mode?))
                })
                .collect(),
        };
        if let (Reply::Differ, Some((_, mode))) = (reply, wanted.last_mut()) {
            mode.refresh = (60, 1);
        }
        if action == Action::Save {
            self.saved.clone_from(&wanted);
        }
        self.set_layout(&wanted);
        Ok(())
    }

    fn modes(&mut self, _: OutputId) -> Vec<(u32, u32, u32)> {
        vec![
            (1920, 1080, 144),
            (1920, 1080, 60),
            (1280, 720, 144),
            (1280, 720, 60),
        ]
    }

    fn pause(&mut self) {}
}
