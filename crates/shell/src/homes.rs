//! Windows go home when their screen is back. One that goes to sleep is gone for Windows, which crowds what was on it onto the
//! others. Who belongs where is worked out in `smooth_core::homes`.
use crate::app::{App, Tick};
use smooth_core::homes::{Homes, Screen, Stand, Step, View, Win};
use smooth_platform::util::{self, Monitor};
use smooth_platform::{desk as os, wins};
use std::time::Instant;

/// What is known about where windows belong.
#[derive(Default)]
pub struct Homing {
    homes: Homes,
    /// The screens of the last look, none before the first, and how they are remembered.
    all: Vec<Monitor>,
    screens: Vec<Screen>,
    /// Somebody was on the way then.
    busy: bool,
    /// Since when the screens are off, or about to be.
    off: Option<Instant>,
}

/// Whoever still touches something so long after the screens went off has not come back for that, in seconds.
const LEAVES: u64 = 5;
/// After this Windows is done with what it was doing just now, in milliseconds.
const AGAIN: u64 = 100;
/// So long after they were told windows that share a screen are where they go, in milliseconds.
const REST: u64 = 1000;

fn stand(p: &os::Place) -> Stand {
    Stand { at: p.at, maximised: p.maximised, minimised: p.minimised }
}

impl App {
    /// Can nobody see where the windows are? The pointer moves before Windows says that the screens are on again, and word that
    /// the user has unlocked them may be lost.
    fn dark(&self) -> bool {
        self.locked && os::locked() != Some(false) || self.homing.off.is_some_and(|t| t.elapsed().as_secs() <= util::idle_seconds() as u64 + LEAVES)
    }
    fn clock(&self) -> u64 {
        self.begun.elapsed().as_millis() as u64
    }
    /// Are windows on their way home, or is their screen about to be back? Until then nobody else tells them where to go.
    pub fn going_home(&self) -> bool {
        let h = &self.homing;
        h.homes.busy(self.clock()) || !h.all.is_empty() && h.all != util::monitors()
    }
    /// See whether everybody is where they belong, and bring those home who are not.
    pub fn look_homes(&mut self) {
        self.look_homes_in(self.dark());
    }
    /// The screens go off, or the computer goes to sleep, or the user locks it. Where the windows are now is what counts.
    pub fn homes_before_dark(&mut self) {
        if !self.dark() {
            self.look_homes_in(false);
            self.homing.homes.sleeps();
        }
        self.homing.off.get_or_insert_with(Instant::now);
    }
    /// The screens are on again.
    pub fn homes_in_the_light(&mut self) {
        self.homing.off = None;
    }
    fn look_homes_in(&mut self, dark: bool) {
        if self.run.tame {
            return;
        }
        if self.st.desks.run.as_ref().is_some_and(|r| !r.resume.over()) {
            // Until then that one says who goes where, and what was true before does not count any more.
            self.homing = Homing { off: self.homing.off, ..Default::default() };
            return self.after(Tick::Homes, REST);
        }
        let (now, all) = (self.clock(), util::monitors());
        let changed = self.homing.all != all;
        // Nobody else has told them anything since the screens changed.
        let held = changed && !self.homing.all.is_empty();
        if changed {
            // They were on their way to a place that is somewhere else now.
            self.tiles_halt();
        }
        if changed || self.homing.homes.next(now).is_some() {
            self.windows();
        }
        let mut here = vec![];
        for h in wins::all().into_iter().map(util::id).filter(|h| self.st.wins.iter().any(|w| w.hwnd == *h) || wins::movable(*h)) {
            let Some(p) = os::place(h) else { continue };
            if let Some(screen) = all.iter().position(|m| m.id == p.monitor) {
                here.push(Win { hwnd: h, screen, stand: stand(&p), shares: self.arranges(h, p.monitor) });
            }
        }
        if util::monitors() != all {
            // Who knows which of this was before, and which after.
            return self.later(Tick::Homes, AGAIN);
        }
        let front = wins::front_app();
        let Homing { homes, all: seen, screens, busy, .. } = &mut self.homing;
        if changed {
            *screens = os::screens(&all).into_iter().zip(&all).map(|(s, m)| Screen { key: s.key, area: s.area, scale: m.scale }).collect();
            seen.clone_from(&all);
        }
        // One that hides comes back where it likes. In the dark that is only the end of its screen, and it may be back at once.
        let known = |h| wins::exists(h) && (dark || wins::visible(h));
        let steps = homes.look(&View { now, wins: &here, screens, dark, front, full: wins::fullscreen(front).is_some() }, known);
        let was = std::mem::replace(busy, homes.busy(now)) || held;
        let (rest, next) = (was && !*busy, homes.next(now));
        for s in steps {
            match s {
                Step::Put(h, n, s) => {
                    let to = os::Place { monitor: all[n].id, at: s.at, maximised: s.maximised, minimised: s.minimised };
                    if !self.tile_home(h, &to) {
                        // It runs as administrator, and stays where Windows has put it.
                        self.homing.homes.by_hand(h);
                    }
                }
                Step::Stack(order, front) => self.stack(order, front),
            }
        }
        if rest {
            // From now on those who share a screen may be told again, and what is open may be written down.
            self.after(Tick::Tiles, 0);
            self.after(Tick::Settle, REST);
            self.later(Tick::Desk, 2000);
        }
        if let Some(ms) = next {
            self.after(Tick::Homes, ms);
        }
    }
    /// The user has taken hold of a window.
    pub fn home_grabbed(&mut self, h: isize) {
        if let Some(p) = os::place(h) {
            self.homing.homes.grab(h, stand(&p));
        }
    }
    /// They have let go of it, and that is where it belongs from now on.
    pub fn home_dropped(&mut self, h: isize) {
        self.homing.homes.drop(h, os::place(h).map_or_else(Stand::default, |p| stand(&p)));
        self.after(Tick::Homes, 500);
    }
    /// The same, however else they have moved it.
    pub fn home_by_hand(&mut self, h: isize) {
        self.homing.homes.by_hand(h);
    }
    /// It has moved while they held the Windows key.
    pub fn home_by_keys(&mut self, h: isize) {
        self.homing.homes.by_keys(h, self.clock());
    }
}
