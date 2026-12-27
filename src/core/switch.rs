// SPDX-License-Identifier: GPL-3.0-only
//! A safe switch: the six steps of SECURITY.md, section 1.
//!
//! [`Switcher::switch`] does the first four and either finishes or asks for a
//! confirmation; [`Switcher::keep`] and [`Switcher::go_back`] are the answers.
//! From the first change until the end the layout from before is on disk, so
//! that [`Switcher::recover`] can bring it back after a crash.

use std::fs::File;
use std::io;

use super::display::{Layout, Monitor, OutputId, layout, same_layout};
use super::matching::{self, Uncertain};
use super::profile::{Entry, Profile, Store};

/// Tries to read the wanted layout back; with [`Platform::pause`] in between
/// this gives the monitors about three seconds.
const READS: usize = 10;
const RESTORES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformError {
    /// A remote session has no real monitors.
    Remote,
    /// The error code of the system.
    Code(u32),
}

#[derive(Debug, Clone, Copy)]
pub enum Request<'a> {
    /// Exactly these outputs, everything else off.
    Layout(&'a Layout),
    /// What the system itself keeps for the connected monitors.
    Saved,
    /// Every connected monitor on.
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Only asks whether it would work.
    Validate,
    /// Until the next restart at most.
    Apply,
    /// Also after a restart.
    Save,
}

pub trait Platform {
    fn monitors(&mut self) -> Result<Vec<Monitor>, PlatformError>;
    fn set(&mut self, request: Request, action: Action) -> Result<(), PlatformError>;
    /// The pictures a monitor can show: width, height, whole Hz.
    fn modes(&mut self, output: OutputId) -> Vec<(u32, u32, u32)>;
    /// Gives the monitors a moment.
    fn pause(&mut self);
}

#[derive(Debug)]
pub enum Error {
    /// Another switch is still waiting for its end.
    Busy,
    Platform(PlatformError),
    Uncertain(Uncertain),
    /// The layout would leave no screen on.
    NoScreen,
    /// The system says the layout would not work. Nothing was changed.
    Rejected(PlatformError),
    /// The change failed; the previous layout is back.
    Failed(PlatformError),
    /// The result was another layout; the previous one is back.
    Different,
    /// Some monitors did not turn on.
    NotAll,
    /// The previous layout did not come back.
    NotRestored,
    File(io::Error),
}

impl From<PlatformError> for Error {
    fn from(e: PlatformError) -> Self {
        Self::Platform(e)
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::File(e)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// This layout was already on.
    Unchanged,
    Done,
    /// Call `keep` or, without an answer in time, `go_back`.
    Confirm,
}

struct Before {
    layout: Layout,
    profile: Profile,
}

/// A switch between its first change and its end.
struct Open {
    _lock: File,
    before: Before,
    wanted: Layout,
    /// To be marked as confirmed.
    entry: Option<Entry>,
}

pub struct Switcher {
    store: Store,
    open: Option<Open>,
    undo: Option<Profile>,
}

impl Switcher {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            open: None,
            undo: None,
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn is_waiting(&self) -> bool {
        self.open.is_some()
    }

    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }

    pub fn switch(&mut self, platform: &mut dyn Platform, entry: &Entry) -> Result<Step, Error> {
        self.start(platform, &entry.profile, Some(entry.clone()))
    }

    /// A layout made by hand. Unconfirmed, so it always asks.
    pub fn try_layout(
        &mut self,
        platform: &mut dyn Platform,
        profile: &Profile,
    ) -> Result<Step, Error> {
        self.start(platform, profile, None)
    }

    /// Back to the layout from before the last finished switch.
    pub fn undo(&mut self, platform: &mut dyn Platform) -> Result<Step, Error> {
        let Some(before) = self.undo.clone() else {
            return Ok(Step::Unchanged);
        };
        self.start(platform, &before, None)
    }

    fn start(
        &mut self,
        platform: &mut dyn Platform,
        profile: &Profile,
        entry: Option<Entry>,
    ) -> Result<Step, Error> {
        let lock = self.begin(platform)?;
        let monitors = platform.monitors()?;
        // 1. The current layout goes to disk before any change.
        let before = self.remember(&monitors)?;
        // 2. and 3. Nothing has been changed yet if one of them says no.
        let (wanted, changed) = match prepare(platform, profile, &monitors) {
            Ok(prepared) => prepared,
            Err(e) => {
                self.store.clear_pending()?;
                return Err(e);
            }
        };
        if same_layout(&wanted, &before.layout) {
            self.store.clear_pending()?;
            return Ok(Step::Unchanged);
        }
        // 4. Apply and read back.
        let result = apply(platform, &wanted);
        self.open = Some(Open {
            _lock: lock,
            before,
            wanted,
            entry,
        });
        if let Err(e) = result {
            self.go_back(platform)?;
            return Err(e);
        }
        // 5. The confirmation, unless this very layout has been confirmed.
        if changed || !profile.confirmed {
            return Ok(Step::Confirm);
        }
        self.keep(platform)?;
        Ok(Step::Done)
    }

    /// 6. Only now the layout is saved in the system.
    pub fn keep(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let Some(open) = &self.open else {
            return Ok(());
        };
        if let Err(e) = platform.set(Request::Layout(&open.wanted), Action::Save) {
            self.go_back(platform)?;
            return Err(Error::Failed(e));
        }
        let Some(open) = self.open.take() else {
            return Ok(());
        };
        self.store.clear_pending()?;
        self.remember_undo(open.before);
        if let Some(entry) = open.entry.filter(|e| !e.profile.confirmed) {
            self.store.confirm(&entry)?;
        }
        Ok(())
    }

    /// Ends an open switch with the layout from before it.
    pub fn go_back(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let Some(open) = self.open.take() else {
            return Ok(());
        };
        if !restore(platform, &open.before.layout) {
            // `pending` stays: the next start tries again.
            return Err(Error::NotRestored);
        }
        self.store.clear_pending()?;
        Ok(())
    }

    /// The emergency: every connected monitor on, without a question. Also ends
    /// a switch that is waiting for its confirmation.
    pub fn restore_all(&mut self, platform: &mut dyn Platform) -> Result<Step, Error> {
        let (lock, before) = match self.open.take() {
            Some(open) => (open._lock, open.before),
            None => {
                let lock = self.begin(platform)?;
                let monitors = platform.monitors()?;
                if monitors.iter().all(|m| m.mode.is_some()) {
                    return Ok(Step::Unchanged);
                }
                (lock, self.remember(&monitors)?)
            }
        };
        let result = match platform.set(Request::All, Action::Validate) {
            Ok(()) => platform
                .set(Request::All, Action::Apply)
                .map_err(Error::Failed),
            Err(e) => Err(Error::Rejected(e)),
        };
        let all = result.is_ok() && wait_for(platform, |m| m.iter().all(|m| m.mode.is_some()));
        let on = platform.monitors().map_or(0, |m| layout(&m).len());
        if !all && on <= before.layout.len() {
            // It did not help: at least nothing gets worse.
            self.open = Some(Open {
                _lock: lock,
                before,
                wanted: Layout::new(),
                entry: None,
            });
            self.go_back(platform)?;
            return Err(result.err().unwrap_or(Error::NotAll));
        }
        self.store.clear_pending()?;
        self.remember_undo(before);
        if all {
            Ok(Step::Done)
        } else {
            Err(Error::NotAll)
        }
    }

    /// Finishes what a killed Screenry left behind. True when a layout was
    /// brought back. Nothing happens while another copy is switching.
    pub fn recover(&mut self, platform: &mut dyn Platform) -> Result<bool, Error> {
        if self.open.is_some() || self.store.read_pending().is_none() {
            return Ok(false);
        }
        let Some(_lock) = self.store.lock()? else {
            return Ok(false);
        };
        self.recover_locked(platform)
    }

    fn recover_locked(&mut self, platform: &mut dyn Platform) -> Result<bool, Error> {
        let Some(pending) = self.store.read_pending() else {
            return Ok(false);
        };
        match pending {
            Some(before) => {
                let monitors = platform.monitors()?;
                let found = matching::find(&before, &monitors).map_err(Error::Uncertain)?;
                if !restore(platform, &found.layout) {
                    return Err(Error::NotRestored);
                }
            }
            // An unconfirmed layout is never saved in the system, so the system
            // still knows the one from before.
            None => platform.set(Request::Saved, Action::Apply)?,
        }
        self.store.clear_pending()?;
        Ok(true)
    }

    /// Only one switch at a time, here and in other copies of Screenry.
    fn begin(&mut self, platform: &mut dyn Platform) -> Result<File, Error> {
        if self.open.is_some() {
            return Err(Error::Busy);
        }
        let lock = self.store.lock()?.ok_or(Error::Busy)?;
        // Another copy was killed in the middle: its layout is not one to
        // return to. If this fails, the new switch still can go on.
        let _ = self.recover_locked(platform);
        Ok(lock)
    }

    fn remember(&self, monitors: &[Monitor]) -> io::Result<Before> {
        let profile = Profile::capture("", monitors);
        self.store.write_pending(&profile)?;
        Ok(Before {
            layout: layout(monitors),
            profile,
        })
    }

    fn remember_undo(&mut self, mut before: Before) {
        // It was on a moment ago, so it needs no confirmation.
        before.profile.confirmed = true;
        self.undo = Some(before.profile);
    }
}

/// The layout a profile means for the connected monitors, and whether they
/// have changed. The system has agreed to it.
fn prepare(
    platform: &mut dyn Platform,
    profile: &Profile,
    monitors: &[Monitor],
) -> Result<(Layout, bool), Error> {
    let found = matching::find(profile, monitors).map_err(Error::Uncertain)?;
    if found.layout.is_empty() {
        return Err(Error::NoScreen);
    }
    platform
        .set(Request::Layout(&found.layout), Action::Validate)
        .map_err(Error::Rejected)?;
    Ok((found.layout, found.changed))
}

fn apply(platform: &mut dyn Platform, wanted: &Layout) -> Result<(), Error> {
    platform
        .set(Request::Layout(wanted), Action::Apply)
        .map_err(Error::Failed)?;
    if is_on(platform, wanted) {
        Ok(())
    } else {
        Err(Error::Different)
    }
}

fn is_on(platform: &mut dyn Platform, wanted: &Layout) -> bool {
    wait_for(platform, |m| same_layout(&layout(m), wanted))
}

fn wait_for(platform: &mut dyn Platform, ready: impl Fn(&[Monitor]) -> bool) -> bool {
    for read in 0..READS {
        if read > 0 {
            platform.pause();
        }
        if platform.monitors().is_ok_and(|m| ready(&m)) {
            return true;
        }
    }
    false
}

/// True when `before` is on again. If it will not come back, at least every
/// screen is turned on.
fn restore(platform: &mut dyn Platform, before: &Layout) -> bool {
    if platform
        .monitors()
        .is_ok_and(|m| same_layout(&layout(&m), before))
    {
        return true;
    }
    // Never "everything off", even if that is what it was.
    if !before.is_empty() {
        for _ in 0..RESTORES {
            if apply(platform, before).is_ok() {
                return true;
            }
        }
        if platform.set(Request::Saved, Action::Apply).is_ok() && is_on(platform, before) {
            return true;
        }
    }
    let _ = platform.set(Request::All, Action::Apply);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fake::{Fake, Reply, monitor};
    use crate::core::profile::tests::store;

    struct Desk {
        fake: Fake,
        switcher: Switcher,
        /// The layout at the start: both monitors on.
        start: Layout,
    }

    /// Two monitors on, and a profile "one" with the second one off.
    fn desk(test: &str, confirmed: bool) -> Desk {
        let both = vec![
            monitor(1, "A", None, Some((0, 0))),
            monitor(2, "B", None, Some((1920, 0))),
        ];
        let one = [both[0].clone(), monitor(2, "B", None, None)];
        let store = store(test);
        let mut profile = Profile::capture("one", &one);
        profile.confirmed = confirmed;
        store.add(&profile).unwrap();
        Desk {
            start: layout(&both),
            fake: Fake::new(both),
            switcher: Switcher::new(store),
        }
    }

    impl Desk {
        fn entry(&self) -> Entry {
            self.switcher.store.list().find("one").unwrap().clone()
        }

        fn switch(&mut self) -> Result<Step, Error> {
            let entry = self.entry();
            self.switcher.switch(&mut self.fake, &entry)
        }

        fn on(&self) -> usize {
            layout(&self.fake.monitors).len()
        }

        fn is_pending(&self) -> bool {
            self.switcher.store.read_pending().is_some()
        }

        /// The state every failed switch has to end in.
        fn assert_as_before(&self) {
            assert!(same_layout(&layout(&self.fake.monitors), &self.start));
            assert!(same_layout(&self.fake.saved, &self.start));
            assert!(!self.is_pending());
            assert!(!self.switcher.is_waiting());
            assert!(!self.fake.went_dark);
            assert!(
                self.switcher.store.lock().unwrap().is_some(),
                "lock released"
            );
        }
    }

    #[test]
    fn a_confirmed_profile_switches_without_a_question() {
        let mut desk = desk("confirmed", true);
        assert!(matches!(desk.switch(), Ok(Step::Done)));
        assert_eq!(desk.on(), 1);
        assert_eq!(desk.fake.saved.len(), 1, "saved in the system");
        assert!(!desk.is_pending());
        assert!(matches!(desk.switch(), Ok(Step::Unchanged)));

        assert!(desk.switcher.can_undo());
        assert!(matches!(desk.switcher.undo(&mut desk.fake), Ok(Step::Done)));
        desk.assert_as_before();
    }

    #[test]
    fn a_new_profile_is_saved_only_after_the_confirmation() {
        let mut desk = desk("keep", false);
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
        assert_eq!(desk.on(), 1);
        assert_eq!(desk.fake.saved.len(), 2, "not saved in the system yet");
        assert!(desk.is_pending());
        assert!(!desk.entry().profile.confirmed);
        assert!(matches!(desk.switch(), Err(Error::Busy)));

        desk.switcher.keep(&mut desk.fake).unwrap();
        assert_eq!(desk.fake.saved.len(), 1);
        assert!(!desk.is_pending());
        assert!(desk.entry().profile.confirmed);
    }

    #[test]
    fn no_confirmation_brings_the_previous_layout_back() {
        let mut desk = desk("timeout", false);
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
        desk.switcher.go_back(&mut desk.fake).unwrap();
        desk.assert_as_before();
        assert!(!desk.entry().profile.confirmed);
        assert!(!desk.switcher.can_undo());
    }

    #[test]
    fn a_changed_set_of_monitors_asks_again() {
        let mut desk = desk("extra", true);
        desk.fake.monitors.push(monitor(3, "C", None, None));
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
    }

    #[test]
    fn an_uncertain_match_changes_nothing() {
        let mut desk = desk("uncertain", true);
        desk.fake.monitors.remove(1);
        desk.start.pop();
        desk.fake.saved.pop();
        let missing = Uncertain::Missing("B".into());
        assert!(matches!(desk.switch(), Err(Error::Uncertain(u)) if u == missing));
        assert_eq!(desk.fake.changes, 0);
        desk.assert_as_before();
    }

    #[test]
    fn a_failed_validation_changes_nothing() {
        let mut desk = desk("rejected", true);
        desk.fake.reject = true;
        assert!(matches!(
            desk.switch(),
            Err(Error::Rejected(PlatformError::Code(87)))
        ));
        assert_eq!(desk.fake.changes, 0);
        desk.assert_as_before();
    }

    #[test]
    fn a_failed_change_ends_in_the_previous_layout() {
        let mut desk = desk("failed", true);
        desk.fake.replies = [Reply::Fail].into();
        assert!(matches!(desk.switch(), Err(Error::Failed(_))));
        desk.assert_as_before();
    }

    #[test]
    fn a_different_result_ends_in_the_previous_layout() {
        let mut desk = desk("different", true);
        // The first return fails too, the second one works.
        desk.fake.replies = [Reply::Differ, Reply::Fail].into();
        assert!(matches!(desk.switch(), Err(Error::Different)));
        desk.assert_as_before();
    }

    #[test]
    fn a_layout_that_cannot_be_saved_ends_in_the_previous_one() {
        let mut desk = desk("save", true);
        desk.fake.replies = [Reply::Obey, Reply::Fail].into();
        assert!(matches!(desk.switch(), Err(Error::Failed(_))));
        desk.assert_as_before();
    }

    #[test]
    fn a_failed_return_uses_the_layout_the_system_keeps() {
        let mut desk = desk("system", true);
        desk.fake.replies = [Reply::Differ, Reply::Fail, Reply::Fail, Reply::Fail].into();
        assert!(matches!(desk.switch(), Err(Error::Different)));
        desk.assert_as_before();
    }

    #[test]
    fn when_no_return_works_the_screens_are_on_and_the_next_start_tries_again() {
        let mut desk = desk("lost", false);
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
        desk.fake.replies = [Reply::Fail; 4].into();
        let result = desk.switcher.go_back(&mut desk.fake);
        assert!(matches!(result, Err(Error::NotRestored)));
        assert_eq!(desk.on(), 2, "every screen on");
        assert!(desk.is_pending());

        let mut next = Switcher::new(desk.switcher.store.clone());
        assert!(next.recover(&mut desk.fake).unwrap());
        desk.assert_as_before();
    }

    #[test]
    fn a_killed_program_is_undone_by_the_next_start() {
        let mut desk = desk("killed", false);
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
        let mut next = Switcher::new(desk.switcher.store.clone());
        // The first one is still alive and holds the lock.
        assert!(!next.recover(&mut desk.fake).unwrap());
        assert_eq!(desk.on(), 1);
        // Killed: nothing of it runs any more, the system frees the lock.
        desk.switcher.open = None;
        assert!(next.recover(&mut desk.fake).unwrap());
        desk.assert_as_before();
        assert!(!next.recover(&mut desk.fake).unwrap());
    }

    #[test]
    fn a_switch_after_a_killed_one_returns_to_the_layout_before_both() {
        let mut desk = desk("killed-twice", false);
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
        desk.switcher.open = None;
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
        desk.switcher.go_back(&mut desk.fake).unwrap();
        desk.assert_as_before();
    }

    #[test]
    fn an_unreadable_pending_file_uses_the_layout_the_system_keeps() {
        let mut desk = desk("unreadable", false);
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
        desk.switcher.open = None;
        desk.switcher.store.break_pending();
        assert!(desk.switcher.recover(&mut desk.fake).unwrap());
        desk.assert_as_before();
    }

    #[test]
    fn a_profile_without_a_screen_is_refused() {
        let mut desk = desk("dark", true);
        let mut entry = desk.entry();
        entry.profile.monitors[0].mode = None;
        let result = desk.switcher.switch(&mut desk.fake, &entry);
        assert!(matches!(result, Err(Error::NoScreen)));
        assert_eq!(desk.fake.changes, 0);
        desk.assert_as_before();
    }

    #[test]
    fn a_remote_session_changes_nothing() {
        let mut desk = desk("remote", true);
        desk.fake.remote = true;
        let remote = PlatformError::Remote;
        assert!(matches!(desk.switch(), Err(Error::Platform(e)) if e == remote));
        assert!(desk.switcher.restore_all(&mut desk.fake).is_err());
        assert_eq!(desk.fake.changes, 0);
        desk.assert_as_before();
    }

    #[test]
    fn the_emergency_turns_everything_on_also_during_a_countdown() {
        let mut desk = desk("emergency", false);
        assert!(matches!(desk.switch(), Ok(Step::Confirm)));
        let result = desk.switcher.restore_all(&mut desk.fake);
        assert!(matches!(result, Ok(Step::Done)));
        assert_eq!(desk.on(), 2);
        assert!(!desk.is_pending() && !desk.switcher.is_waiting());
        let again = desk.switcher.restore_all(&mut desk.fake);
        assert!(matches!(again, Ok(Step::Unchanged)));
    }

    #[test]
    fn a_failed_emergency_does_not_make_it_worse() {
        let mut desk = desk("emergency-failed", true);
        assert!(matches!(desk.switch(), Ok(Step::Done)));
        desk.fake.replies = [Reply::Fail].into();
        assert!(matches!(
            desk.switcher.restore_all(&mut desk.fake),
            Err(Error::Failed(_))
        ));
        assert_eq!(desk.on(), 1);
        assert!(!desk.is_pending() && !desk.fake.went_dark);
        desk.fake.reject = true;
        assert!(matches!(
            desk.switcher.restore_all(&mut desk.fake),
            Err(Error::Rejected(_))
        ));
        assert_eq!(desk.on(), 1);
    }
}
