// SPDX-License-Identifier: GPL-3.0-only
//! The commands that use the engine. Every result is text for the user.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::session::Session;
use crate::core::switch::Step;

const SECONDS: u64 = 15;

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
        println!("{text}");
    }
}

pub fn save(session: &mut Session, name: &str) -> Result<String, String> {
    recover(session);
    session.save(name)
}

pub fn apply(session: &mut Session, name: &str) -> Result<String, String> {
    recover(session);
    let list = session.list();
    let entry = list.find(name).ok_or_else(|| {
        let args = [("name", name)];
        session.i18n.t_args("error.no_profile", &args)
    })?;
    match session.switch(entry)? {
        Step::Unchanged => return Ok(session.i18n.t("switch.unchanged").to_owned()),
        Step::Done => {}
        Step::Confirm if confirmed(session) => session.keep()?,
        Step::Confirm => {
            session.go_back()?;
            return Ok(session.i18n.t("switch.back").to_owned());
        }
    }
    let args = [("name", entry.profile.name.as_str())];
    Ok(session.i18n.t_args("switch.done", &args))
}

/// Asks in the console; no answer in time means no.
fn confirmed(session: &Session) -> bool {
    let seconds = SECONDS.to_string();
    let args = [("seconds", seconds.as_str())];
    println!("{}", session.i18n.t_args("switch.console_question", &args));
    let (sender, receiver) = mpsc::channel();
    // Left behind when the time is up; the program ends soon after.
    thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        let _ = sender.send(line.trim().to_lowercase());
    });
    let answer = receiver.recv_timeout(Duration::from_secs(SECONDS));
    answer.is_ok_and(|a| matches!(a.as_str(), "y" | "t"))
}

pub fn restore_all(session: &mut Session) -> Result<String, String> {
    recover(session);
    session.restore_all()?;
    Ok(session.i18n.t("switch.all_on").to_owned())
}
