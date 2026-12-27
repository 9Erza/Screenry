// SPDX-License-Identifier: GPL-3.0-only
//! The commands that use the engine. Every result is text for the user.

use super::cli::print;
use super::session::Session;
use super::{keep_layout, tray};
use crate::core::switch::Step;

pub fn profiles(session: &mut Session) -> String {
    let list = session.list();
    let active = session.active(&list);
    let mut lines: Vec<String> = list
        .profiles
        .iter()
        .enumerate()
        .map(|(n, entry)| {
            let name = &entry.profile.name;
            match active == Some(n) {
                true => session.i18n.t_args("profile.active", &[("name", name)]),
                false => name.clone(),
            }
        })
        .collect();
    if lines.is_empty() {
        lines.push(session.i18n.t("profile.none").to_owned());
    }
    for broken in &list.broken {
        lines.push(
            session
                .i18n
                .t_args("profile.broken", &[("file", &broken.file)]),
        );
    }
    lines.join("\n")
}

/// Before every command that saves or changes a layout.
fn recover(session: &mut Session) {
    if let Some(text) = session.recover() {
        print(&text);
    }
}

pub fn save(session: &mut Session, name: &str) -> Result<String, String> {
    recover(session);
    let saved = session.save(name)?;
    tray::profiles_changed();
    Ok(saved)
}

pub fn apply(session: &mut Session, name: &str) -> Result<String, String> {
    recover(session);
    let list = session.list();
    let entry = list.find(name).ok_or_else(|| {
        let args = [("name", name)];
        session.i18n.t_args("error.no_profile", &args)
    })?;
    let step = session.switch(entry)?;
    // Nobody can end this switch from outside: always open.
    let kept = step == Step::Confirm && keep_layout(&session.i18n, || true);
    match step {
        Step::Unchanged => return Ok(session.i18n.t("switch.unchanged").to_owned()),
        Step::Done => {}
        Step::Confirm if kept => session.keep()?,
        Step::Confirm => {
            session.go_back()?;
            return Ok(session.i18n.t("switch.back").to_owned());
        }
    }
    let args = [("name", entry.profile.name.as_str())];
    Ok(session.i18n.t_args("switch.done", &args))
}

pub fn restore_all(session: &mut Session) -> Result<String, String> {
    recover(session);
    session.restore_all()?;
    Ok(session.i18n.t("switch.all_on").to_owned())
}
