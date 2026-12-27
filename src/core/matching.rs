// SPDX-License-Identifier: GPL-3.0-only
//! Which connected monitor is which in a profile (docs/PLAN.md, section 5).
//! Without certain or high confidence there is no match at all.

use super::display::{Layout, Monitor, Serial};
use super::profile::{Profile, Saved};

#[derive(Debug, PartialEq)]
pub struct Match {
    pub layout: Layout,
    /// Something else is connected too, or a serial number is another one.
    pub changed: bool,
}

/// Names of the monitors in question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uncertain {
    Missing(String),
    Ambiguous(String),
}

pub fn find(profile: &Profile, connected: &[Monitor]) -> Result<Match, Uncertain> {
    let mut free: Vec<&Monitor> = connected.iter().collect();
    let mut pairs: Vec<(&Saved, &Monitor)> = Vec::new();

    // Certain: the same model and serial number, on any port.
    let mut left: Vec<&Saved> = Vec::new();
    for saved in &profile.monitors {
        let same = |m: &&Monitor| {
            same_model(saved, m) && saved.serial.is_some() && serial(m) == saved.serial.as_ref()
        };
        match free.iter().position(same) {
            Some(at) => pairs.push((saved, free.remove(at))),
            None => left.push(saved),
        }
    }

    while let Some(&first) = left.first() {
        let (group, rest): (Vec<&Saved>, Vec<&Saved>) =
            left.into_iter().partition(|s| same_kind(s, first));
        left = rest;
        let candidates: Vec<&Monitor> = free
            .iter()
            .copied()
            .filter(|m| same_model(first, m))
            .collect();
        if candidates.len() < group.len() {
            return Err(Uncertain::Missing(name(first)));
        }
        // High: the only one of its model.
        let single = group.len() == 1 && candidates.len() == 1;
        for saved in group {
            let mut on_port = candidates.iter().copied().filter(|m| {
                single
                    || (saved.connector, saved.connector_instance)
                        == (m.connector, m.connector_instance)
                        && saved.serial.is_none()
                        && serial(m).is_none()
            });
            let found = match (on_port.next(), on_port.next()) {
                (Some(only), None) => free.iter().position(|m| m.output == only.output),
                _ => None,
            };
            // Not free any more: two saved monitors on the same port.
            let at = found.ok_or_else(|| Uncertain::Ambiguous(name(first)))?;
            pairs.push((saved, free.remove(at)));
        }
    }

    let changed = !free.is_empty() || pairs.iter().any(|(s, m)| s.serial.as_ref() != serial(m));
    let layout = pairs
        .into_iter()
        .filter_map(|(saved, monitor)| Some((monitor.output, saved.mode?)))
        .collect();
    Ok(Match { layout, changed })
}

fn serial(monitor: &Monitor) -> Option<&super::display::SerialNumber> {
    match &monitor.serial {
        Serial::Usable(number) => Some(number),
        Serial::Missing | Serial::Unknown => None,
    }
}

/// Without an EDID the name is all there is.
fn same_model(saved: &Saved, monitor: &Monitor) -> bool {
    saved.model == monitor.model && (saved.model.is_some() || saved.name == monitor.name)
}

fn same_kind(a: &Saved, b: &Saved) -> bool {
    a.model == b.model && (a.model.is_some() || a.name == b.name)
}

fn name(saved: &Saved) -> String {
    let model = saved.model.as_ref();
    let model = || model.map(|m| format!("{} {:04X}", m.manufacturer, m.product));
    saved
        .name
        .clone()
        .or_else(model)
        .unwrap_or_else(|| "?".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fake::monitor;

    /// Which output each saved monitor got, by its x position.
    fn outputs(profile: &Profile, connected: &[Monitor]) -> Vec<(i32, u32, bool)> {
        let found = find(profile, connected).unwrap();
        let mut list: Vec<_> = found
            .layout
            .iter()
            .map(|(o, m)| (m.x, o.target, found.changed))
            .collect();
        list.sort();
        list
    }

    fn on(target: u32, model: &str, serial: Option<&str>, x: i32) -> Monitor {
        monitor(target, model, serial, Some((x, 0)))
    }

    #[test]
    fn same_serial_is_certain_also_on_another_port() {
        let saved = [on(1, "A", Some("S1"), 0), on(2, "A", Some("S2"), 1920)];
        let profile = Profile::capture("p", &saved);
        // Swapped cables: the monitors keep their places on the desk.
        let now = [on(1, "A", Some("S2"), 0), on(2, "A", Some("S1"), 1920)];
        assert_eq!(outputs(&profile, &now), [(0, 2, false), (1920, 1, false)]);
    }

    #[test]
    fn the_only_monitor_of_its_model_is_enough() {
        let profile = Profile::capture("p", &[on(1, "A", None, 0), on(2, "B", None, 1920)]);
        let now = [on(8, "B", None, 0), on(9, "A", None, 1920)];
        assert_eq!(outputs(&profile, &now), [(0, 9, false), (1920, 8, false)]);
    }

    #[test]
    fn another_unit_of_the_same_model_has_to_be_confirmed() {
        let profile = Profile::capture("p", &[on(1, "A", Some("S1"), 0)]);
        assert_eq!(
            outputs(&profile, &[on(1, "A", Some("S9"), 0)]),
            [(0, 1, true)]
        );
    }

    #[test]
    fn identical_monitors_are_told_apart_by_port_only() {
        let twins = [on(1, "A", None, 0), on(2, "A", None, 1920)];
        let profile = Profile::capture("p", &twins);
        assert_eq!(outputs(&profile, &twins), [(0, 1, false), (1920, 2, false)]);
        let moved = [on(1, "A", None, 0), on(3, "A", None, 1920)];
        assert_eq!(
            find(&profile, &moved),
            Err(Uncertain::Ambiguous("A".into()))
        );
        // One saved, two connected: only the port decides, and it is a change.
        let one = Profile::capture("p", &[on(2, "A", None, 0)]);
        assert_eq!(outputs(&one, &twins), [(0, 2, true)]);
        let none = Profile::capture("p", &[on(7, "A", None, 0)]);
        assert_eq!(find(&none, &twins), Err(Uncertain::Ambiguous("A".into())));
    }

    #[test]
    fn the_port_does_not_overrule_different_serial_numbers() {
        let profile =
            Profile::capture("p", &[on(1, "A", Some("S1"), 0), on(2, "A", Some("S2"), 9)]);
        let others = [on(1, "A", Some("S8"), 0), on(2, "A", Some("S9"), 9)];
        assert_eq!(
            find(&profile, &others),
            Err(Uncertain::Ambiguous("A".into()))
        );
    }

    #[test]
    fn a_missing_monitor_stops_the_switch_even_if_it_would_be_off() {
        let off = monitor(2, "B", None, None);
        let profile = Profile::capture("p", &[on(1, "A", None, 0), off]);
        let now = [on(1, "A", None, 0)];
        assert_eq!(find(&profile, &now), Err(Uncertain::Missing("B".into())));
    }

    #[test]
    fn an_extra_monitor_is_a_change_and_stays_out() {
        let profile = Profile::capture("p", &[on(1, "A", None, 0)]);
        let now = [on(1, "A", None, 0), on(2, "B", None, 1920)];
        assert_eq!(outputs(&profile, &now), [(0, 1, true)]);
    }
}
