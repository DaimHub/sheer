//! The windows that come back: writing down what is open and where, asking after a restart, and opening it again. Which
//! step comes next is decided in `smooth_core::desk`.
use crate::acts::At;
use crate::app::{file, App, Tick};
use crate::jobs;
use crate::state::*;
use crate::views::{desk as view, topic};
use smooth_core::desk::{self, Browser, Desk, Open, Resume, Seat, Space, Step};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::store;
use smooth_core::tasks::EXPLORER;
use smooth_platform::{desk as os, util, wins};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What the notes are made from.
#[derive(Default)]
pub struct Notes {
    /// The seat each window had when it was last seen. Those on other virtual desktops are in no list.
    seats: HashMap<isize, Seat>,
    /// The windows of the last look, in the same order as its seats.
    order: Vec<isize>,
    /// What each window shows, looked up under the title it had then.
    shows: HashMap<isize, (String, String)>,
    asked: Option<Instant>,
    games: HashMap<isize, bool>,
    /// The session is about to end: from now on windows only go because they have to.
    ending: Option<Instant>,
    /// When what is only written now and then was written last.
    written: Option<Instant>,
}

/// Finding out what windows show takes files and other programs, so not more often than this.
const ASK: Duration = Duration::from_secs(20);
/// Titles change all the time. They are written this often when nothing else changes.
const TITLES: Duration = Duration::from_secs(300);
/// While windows come back the list is looked at this often, in milliseconds.
const STEP: u64 = 200;

impl App {
    /// Call when everything else is there.
    pub fn begin_desk(&mut self) {
        let d = &mut self.st.desks;
        d.kept = store::load(&file(crate::app::DESK));
        d.spaces = store::load(&file(crate::app::SPACES));
        d.spaces.sort_by_key(|s| s.slot);
        if d.kept.begin(os::logon()) {
            self.unsaved.desk = true;
            self.after(Tick::Save, 1000);
            // Let the programs that start by themselves come first.
            self.after(Tick::Offer, 6000);
        }
        self.after(Tick::Desk, 3000);
    }
    /// The program behind an app.
    fn program(&self, id: &str) -> String {
        if id.contains(":\\") {
            id.into()
        } else {
            self.st.app(id).map_or(String::new(), |a| a.target.clone())
        }
    }
    /// Windows go now because the session ends. What was open stays written down.
    pub fn desk_ends(&mut self) {
        self.notes.ending = Some(Instant::now());
        self.unsaved.desk |= self.st.cfg.desk.remember;
    }

    /// Write down which windows are open and where.
    pub fn note_desk(&mut self) {
        // If somebody called the end of the session off, life goes on.
        let ending = os::ending() || self.notes.ending.is_some_and(|t| t.elapsed() < Duration::from_secs(60));
        let coming = self.st.desks.run.as_ref().is_some_and(|r| !r.resume.over());
        let seen = matches!(self.st.desks.shelf, Shelf::New(_)) && self.panel() == Some(&What::Desk);
        let keep = self.st.cfg.desk.remember && !ending && !coming;
        if !keep && !seen {
            return;
        }
        self.look_at_desk();
        if seen {
            self.dirty |= topic::DESK | topic::VIEW;
        }
        if !keep {
            return;
        }
        let d = &mut self.st.desks;
        let same = d.now.same(&d.kept.now);
        d.kept.now = d.now.clone();
        if !same || self.notes.written.is_none_or(|t| t.elapsed() > TITLES) {
            self.notes.written = Some(Instant::now());
            self.unsaved.desk = true;
            self.after(Tick::Save, 1000);
        }
    }
    fn look_at_desk(&mut self) {
        let all = util::monitors();
        // With the same rights as they have there is nothing to ask for.
        let above = !wins::elevated(std::process::id());
        let mut seats: Vec<(isize, Seat)> = vec![];
        let mut unknown = vec![];
        for w in &self.st.wins {
            let Some(id) = self.st.owner.get(&w.hwnd) else { continue };
            // A program that runs as administrator would only ask for permission, and stay where it likes.
            if !desk::starts_again(id) || desk::private(&w.title) || above && wins::elevated(w.pid) {
                continue;
            }
            let Some(p) = os::place(w.hwnd) else { continue };
            let Some(screen) = all.iter().position(|m| m.id == p.monitor) else { continue };
            let game = *self.notes.games.entry(w.hwnd).or_insert_with(|| {
                let exe = w.exe.to_lowercase();
                exe.contains(r"\steamapps\common\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe)
            });
            let open = match self.notes.shows.get(&w.hwnd) {
                Some((title, open)) if *title == w.title => open.clone(),
                // Better what it showed a moment ago than nothing.
                known => {
                    if desk::browser(&w.exe).is_none() {
                        unknown.push((w.hwnd, w.title.clone(), id.eq_ignore_ascii_case(EXPLORER)));
                    }
                    known.map_or(String::new(), |k| k.1.clone())
                }
            };
            seats.push((w.hwnd, Seat { app: id.clone(), title: w.title.clone(), open, screen, place: p.at, maximised: p.maximised, minimised: p.minimised, game }));
        }
        let old = std::mem::take(&mut self.notes.seats);
        for (h, s) in old {
            if !self.st.wins.iter().any(|w| w.hwnd == h) && s.screen < all.len() && os::elsewhere(h) {
                seats.push((h, s));
            }
        }
        self.notes.seats = seats.iter().cloned().collect();
        self.notes.shows.retain(|h, _| self.notes.seats.contains_key(h));
        self.notes.games.retain(|h, _| self.notes.seats.contains_key(h));
        let order: Vec<isize> = seats.iter().map(|s| s.0).collect();
        let was = std::mem::replace(&mut self.notes.order, order);
        if matches!(self.st.desks.shelf, Shelf::New(_)) {
            // Whatever is to stay away stays away, also when its place in the list is another one.
            let out: Vec<isize> = self.st.desks.without.iter().filter_map(|i| was.get(*i).copied()).collect();
            self.st.desks.without = self.notes.order.iter().enumerate().filter(|(_, h)| out.contains(h)).map(|(i, _)| i).collect();
        }
        if !unknown.is_empty() && self.notes.asked.is_none_or(|t| t.elapsed() > ASK) {
            self.notes.asked = Some(Instant::now());
            jobs::shown(&self.link, unknown);
        }
        self.st.desks.now = Desk { at: util::now(), screens: os::screens(&all), seats: seats.into_iter().map(|s| s.1).collect() };
    }
    /// What some windows show is known now: window, title, path.
    pub fn desk_shows(&mut self, v: Vec<(isize, String, String)>) {
        for (h, title, open) in v {
            self.notes.shows.insert(h, (title, open));
        }
        self.after(Tick::Desk, 0);
    }
    /// Nothing is to be written down any more, and what was goes.
    pub fn forget_desk(&mut self) {
        let k = &mut self.st.desks.kept;
        (k.now, k.past) = (Desk::default(), vec![]);
        self.notes = Notes::default();
        self.unsaved.desk = true;
        self.after(Tick::Save, 0);
        self.dirty |= topic::DESK;
    }

    /// After a restart: is there something to open again?
    pub fn offer_desk(&mut self) {
        let Some(d) = self.st.desks.offer(&self.st.cfg) else { return };
        if !self.st.cfg.general.welcomed || self.game || self.quiet() {
            // It waits in Home.
            return;
        }
        let text = format!("{} · {}", view::when(&self.st, d.at), view::windows(d.seats.len()));
        self.say_to(tr("Pick up where you left off?"), &text, To::Desk, Duration::from_secs(12));
    }

    pub fn on_desk(&mut self, what: OnDesk, at: At) {
        match what {
            OnDesk::Show(s) => {
                self.show_desk(s);
                if self.panel() != Some(&What::Desk) {
                    self.open_at(What::Desk, at);
                }
                if matches!(s, Shelf::New(_)) && !self.run.hands_off {
                    self.set_field(Some(Field::Space));
                }
            }
            OnDesk::Pick(i) => {
                let out = &mut self.st.desks.without;
                if !out.remove(&i) {
                    out.insert(i);
                }
            }
            // Those that are open now need no opening.
            OnDesk::Open if matches!(self.st.desks.shelf, Shelf::New(_)) => {}
            OnDesk::Open => self.reopen(),
            OnDesk::Go(n) => {
                self.show_desk(Shelf::Space(n));
                self.reopen();
            }
            OnDesk::Later => {
                self.settled();
                if self.panel() == Some(&What::Desk) {
                    self.close(true);
                }
            }
            OnDesk::Stop => {
                if let Some(r) = &mut self.st.desks.run {
                    r.resume.stop();
                    r.stopped = true;
                }
                self.later(Tick::Reopen, 0);
            }
            OnDesk::Keep(n) => self.keep_space(n),
            OnDesk::Forget(_) if !self.st.desks.asks => self.st.desks.asks = true,
            OnDesk::Forget(n) => {
                self.st.desks.spaces.retain(|s| s.slot != n);
                self.spaces_changed();
                self.show_desk(Shelf::Past(0));
            }
        }
        self.dirty |= topic::DESK | topic::LIVE | topic::VIEW;
    }
    /// The shortcuts: 0 is the last session, the others are spaces.
    pub fn desk_key(&mut self, n: u8) {
        let at = At { monitor: self.here(), ..self.keyboard() };
        let to = match n {
            0 => Shelf::Past(0),
            n if self.st.desks.space(n).is_some() => Shelf::Space(n),
            n => Shelf::New(n),
        };
        let open = self.panel() == Some(&What::Desk) && !self.soft && self.st.desks.shelf == to;
        match to {
            // Once to look at it, twice to have it.
            Shelf::Past(_) if open && self.st.desks.wanted() > 0 => self.reopen(),
            Shelf::Space(n) => self.on_desk(OnDesk::Go(n), at),
            _ if open => self.close(true),
            _ => self.on_desk(OnDesk::Show(to), at),
        }
    }
    fn show_desk(&mut self, s: Shelf) {
        self.st.desks.asks = false;
        if self.st.desks.shelf != s {
            self.st.desks.shelf = s;
            self.st.desks.without.clear();
        }
        // Answered by looking.
        self.told(|t| t.to == To::Desk);
        if let Shelf::New(n) = s {
            self.windows();
            // What a folder is called now, it may not have been called a moment ago.
            self.notes.asked = None;
            self.look_at_desk();
            let name = self.st.desks.space(n).map_or(String::new(), |s| s.name.clone());
            self.st.drafts.insert(Field::Space, TextBox::new(&name));
        }
        self.set_field(None);
        self.dirty |= topic::DESK | topic::VIEW | topic::EDIT;
    }
    /// The user has said what to do with the last session.
    fn settled(&mut self) {
        self.st.desks.kept.answered = true;
        self.unsaved.desk = true;
        self.after(Tick::Save, 0);
    }
    pub fn keep_space(&mut self, slot: u8) {
        let d = &mut self.st.desks;
        let name = d_name(self.st.drafts.get(&Field::Space).map_or("", |t| t.text.trim()), slot);
        let now = &d.now;
        let seats: Vec<Seat> = now.seats.iter().enumerate().filter(|(i, _)| !d.without.contains(i)).map(|(_, s)| s.clone()).collect();
        if seats.is_empty() {
            return;
        }
        let desk = Desk { seats, ..now.clone() };
        d.spaces.retain(|s| s.slot != slot);
        d.spaces.push(Space { slot, name, desk });
        d.spaces.sort_by_key(|s| s.slot);
        self.spaces_changed();
        self.show_desk(Shelf::Space(slot));
    }
    fn spaces_changed(&mut self) {
        self.unsaved.spaces = true;
        self.after(Tick::Save, 0);
        self.dirty |= topic::DESK;
    }

    /// Open what the panel shows.
    fn reopen(&mut self) {
        let d = &self.st.desks;
        let Some(desk) = d.shown().cloned() else { return };
        let of: Vec<usize> = (0..desk.seats.len()).filter(|i| !d.without.contains(i)).collect();
        if of.is_empty() || d.running().is_some() {
            return;
        }
        let seats = of.iter().map(|i| (desk.seats[*i].clone(), desk::browser(&self.program(&desk.seats[*i].app)).is_some())).collect();
        let shelf = d.shelf;
        self.st.desks.run = Some(Run { resume: Resume::new(seats), desk, shelf, of, since: Instant::now(), stopped: false });
        if shelf == Shelf::Past(0) {
            self.settled();
        }
        self.expect();
        self.close(false);
        self.later(Tick::Reopen, 0);
        self.dirty |= topic::DESK | topic::LIVE;
    }
    /// See what has come, and what comes next.
    pub fn reopen_step(&mut self) {
        if self.st.desks.run.is_none() {
            return;
        }
        self.windows();
        let open: Vec<Open> = (self.st.wins.iter())
            .map(|w| Open { hwnd: w.hwnd, app: self.st.owner.get(&w.hwnd).cloned().unwrap_or_default(), title: w.title.clone(), place: os::place(w.hwnd).map_or([0; 4], |p| p.at) })
            .collect();
        let Some(r) = &mut self.st.desks.run else { return };
        let now = r.since.elapsed().as_millis() as u64;
        let was = r.resume.back();
        let steps = r.resume.step(now, &open);
        if r.resume.back() != was {
            self.dirty |= topic::DESK | topic::LIVE;
        }
        for s in steps {
            match s {
                Step::Start(i) => self.start_seat(i),
                Step::Place(i, h) => self.place_seat(i, h),
                Step::Stack(v) => {
                    os::stack(&v);
                    let front = wins::foreground();
                    if let Some(first) = v.first().filter(|_| v.contains(&front)) {
                        wins::activate(*first);
                    }
                    self.reopened();
                    // On a screen that is shared they only pass by the places they had.
                    self.after(Tick::Tiles, 500);
                }
            }
        }
        let Some(r) = &self.st.desks.run else { return };
        if r.resume.done(r.since.elapsed().as_millis() as u64) {
            self.st.desks.run = None;
            self.after(Tick::Desk, 2000);
        } else {
            self.after(Tick::Reopen, if r.resume.over() { 1000 } else { STEP });
        }
    }
    fn start_seat(&mut self, i: usize) {
        let Some(s) = self.st.desks.run.as_ref().map(|r| r.resume.seat(i).clone()) else { return };
        let pages = desk::browser(&self.program(&s.app)) == Some(Browser::Chromium);
        self.starts(&s.app);
        util::thread("reopen", move || jobs::reopen(&s, pages));
    }
    fn place_seat(&mut self, i: usize, h: isize) {
        let Some(r) = &self.st.desks.run else { return };
        let s = r.resume.seat(i);
        let all = util::monitors();
        let Some((n, at)) = desk::place(s, &r.desk.screens, &os::screens(&all)) else { return };
        os::put(h, &os::Place { monitor: all[n].id, at, maximised: s.maximised, minimised: s.minimised });
    }
    /// Say how it went.
    fn reopened(&mut self) {
        self.dirty |= topic::DESK | topic::LIVE;
        let Some(r) = self.st.desks.run.as_ref().filter(|r| !r.stopped) else { return };
        let (back, all) = (r.resume.back(), r.resume.len());
        let mut gone: Vec<String> = (0..all).filter(|i| r.resume.is_back(*i) != Some(true)).map(|i| self.st.app_name(&r.resume.seat(i).app)).collect();
        gone.sort();
        gone.dedup();
        if gone.is_empty() {
            self.say(tr("Everything is back in its place"), &view::windows(all));
        } else {
            let title = tr("{} of {} are back").replacen("{}", &back.to_string(), 1).replacen("{}", &view::windows(all), 1);
            self.say(&title, &tr("Did not come: {}").replace("{}", &gone.join(", ")));
        }
    }
}
fn d_name(typed: &str, slot: u8) -> String {
    if typed.is_empty() {
        tr("Space {}").replace("{}", &slot.to_string())
    } else {
        typed.into()
    }
}
