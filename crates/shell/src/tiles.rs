//! Windows that share a screen: who takes part, what the keys and the mouse do with them, and seeing to it that everybody
//! gets there. The places themselves are worked out in `smooth_core::tiles`.
use crate::acts::At;
use crate::app::{file, App, Tick};
use crate::jobs;
use crate::ring::{thick, Around, Line, Ring};
use crate::state::*;
use crate::views::{desk::windows as so_many, tiles::name, topic};
use smooth_core::color::Color;
use smooth_core::config::TilesCfg;
use smooth_core::config::{Edge, Hide};
use smooth_core::desk::carry;
use smooth_core::i18n::tr;
use smooth_core::store;
use smooth_core::tiles::{self, Gap, Ground, Place, Plan, Shared, Table, Way, BIG_MAX, BIG_MIN};
use smooth_core::{rect, Rect};
use smooth_motion::Spring;
use smooth_platform::glide::Glide;
use smooth_platform::util::{self, Monitor};
use smooth_platform::{desk, taskbar, tiles as os, wins};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_LBUTTON, VK_RBUTTON};

/// What is known about windows that share a screen.
#[derive(Default)]
pub struct Tiling {
    /// The screens, and the names they are remembered by.
    screens: Vec<(Monitor, String)>,
    /// Who sits where, by the name of the screen.
    tables: HashMap<String, Table>,
    seats: HashMap<isize, Seated>,
    /// Where they were before, and the screen that was on.
    before: HashMap<isize, (desk::Place, Place)>,
    /// How small each can be made; `None` for one that nobody may move.
    least: HashMap<isize, Option<[i32; 2]>>,
    asked: HashSet<isize>,
    /// On their way to another screen, which the list of windows does not know yet.
    going: HashMap<isize, (isize, Instant)>,
    held: Option<Held>,
    /// How windows lay on each other, and which had the keyboard. One that is maximised, or is so no longer, comes to the
    /// front by that.
    order: Option<(Vec<isize>, isize)>,
    glide: Glide,
    /// The window in front is one of those that are arranged.
    pub arranged: bool,
    /// The one with a line around it that Windows draws, and the colour of that.
    line: Option<(isize, [u8; 3])>,
    /// The line that is ours.
    ring: Option<Ring>,
}
/// The place a window was given.
struct Seated {
    to: Place,
    /// It has been there.
    arrived: bool,
    tries: u8,
    /// When it was told last.
    told: Instant,
}
/// A window in the hand of the user.
struct Held {
    win: isize,
    was: Place,
    /// It is being moved, and not made bigger or smaller.
    moved: bool,
    to: Option<Aim>,
}
/// Where it goes when it is let go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aim {
    monitor: isize,
    /// What it will have there.
    place: Place,
    /// The one that is there now, and what becomes of that.
    whose: Option<isize>,
    how: How,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    /// They change places.
    Swap,
    /// It comes before that one, or after it.
    Before,
    After,
}
/// What a window does with the one it is let go over: `part` is how far along that is, from 0 to 1.
fn how(plan: Plan, neighbours: bool, part: f32) -> How {
    let halves = plan == Plan::Halves;
    match (neighbours, part) {
        (true, p) if !halves || (0.3..=0.7).contains(&p) => How::Swap,
        (_, p) if halves && p > 0.5 => How::After,
        _ => How::Before,
    }
}
fn come(t: &mut Table, h: isize, to: Option<isize>, how: How) {
    match to {
        Some(o) if how == How::Swap => t.swap(h, o),
        _ => t.join(h, to, how != How::Before),
    }
}

/// Programs take a moment to do what they are told, in milliseconds.
const SETTLE: u64 = 250;
/// So often a window is told where it belongs. One that knows better may stay.
const TRIES: u8 = 3;
/// After this it may be told again.
const CALM: Duration = Duration::from_secs(5);
/// How long a window may be on its way to another screen.
const TRIP: Duration = Duration::from_secs(2);
/// After this our line is looked at again, in milliseconds: the window in front only comes there while we hear of it.
const RING: u64 = 400;
/// While a window is dragged its new place is looked for this often, in milliseconds.
const DRAG: u64 = 30;
/// How much more room the keys give a window, as a part of the screen or of what it shares with another.
const MORE: f32 = 0.05;

fn near(a: i32, b: i32) -> bool {
    (a - b).abs() <= 2
}
/// Is it where it belongs? Some windows only come in whole lines of text, and stay a little smaller.
fn fits(is: Place, to: Place) -> bool {
    near(is[0], to[0]) && near(is[1], to[1]) && [2, 3].iter().all(|i| (-2..=40).contains(&(to[*i] - is[*i])))
}
/// Whoever changes the size of a window by hand leaves the edges on the other side where they are.
fn moved(was: Place, is: Place) -> bool {
    let stays = |i: usize| near(was[i], is[i]) || near(was[i] + was[i + 2], is[i] + is[i + 2]);
    let same = near(was[2], is[2]) && near(was[3], is[3]);
    was != is && (same || !stays(0) || !stays(1))
}
fn inside(p: Place, (x, y): (i32, i32)) -> bool {
    x >= p[0] && y >= p[1] && x < p[0] + p[2] && y < p[1] + p[3]
}
fn as_rect(p: Place) -> Rect {
    rect(p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32)
}
fn all_of(m: &Monitor) -> Place {
    [m.x, m.y, m.w, m.h]
}
/// The same place on this screen, where the window may only have come in the meantime.
fn back((b, was): (desk::Place, Place), m: &Monitor) -> desk::Place {
    desk::Place { monitor: m.id, at: carry(b.at, was, all_of(m)), ..b }
}

impl App {
    /// Call when everything else is there.
    pub fn begin_tiles(&mut self) {
        self.st.tiles.kept = store::load(&file(crate::app::TILES));
        if self.trial() {
            // Whoever only tries it out has not asked for anything yet.
            self.st.tiles.kept.iter_mut().for_each(|s| s.on = false);
        }
        self.know_screens();
        self.sharing();
        // Let the windows that come back after a restart come first.
        self.after(Tick::Tiles, 1000);
    }
    /// Listen to as much as is needed now.
    fn sharing(&mut self) {
        self.take_keys();
    }
    /// Is there a screen that is shared?
    pub fn shares(&self) -> bool {
        self.tiling.screens.iter().any(|s| self.st.tiles.of(&s.1).on)
    }
    fn know_screens(&mut self) {
        let all = util::monitors();
        if !self.tiling.screens.iter().map(|s| &s.0).eq(&all) {
            let names = desk::screens(&all);
            // Without a name of its own it goes by its number.
            let name = |m: &Monitor, key: String| if key.is_empty() { m.name.clone() } else { key };
            self.tiling.screens = all.into_iter().zip(names).map(|(m, s)| (m.clone(), name(&m, s.key))).collect();
            self.st.tiles.screens = self.tiling.screens.iter().map(|(m, key)| (key.clone(), [m.w, m.h])).collect();
        }
    }
    fn tile_screen(&self, monitor: isize) -> Option<(Monitor, Shared)> {
        self.tiling.screens.iter().find(|s| s.0.id == monitor).map(|(m, key)| (m.clone(), self.st.tiles.of(key)))
    }
    fn remember_tiles(&mut self, s: Shared) {
        self.st.tiles.keep(s);
        self.unsaved.tiles = true;
        self.after(Tick::Save, 1000);
        self.dirty |= topic::TILES;
    }

    /// What a window does while others share the screen.
    fn part(&self, w: &wins::Win) -> Part {
        if self.st.owner.get(&w.hwnd).is_some_and(|a| self.st.cfg.tiles.free.contains(a)) {
            Part::Free
        } else if self.tiling.least.get(&w.hwnd) == Some(&None) {
            Part::Above
        } else if !os::bends(w.hwnd) {
            Part::Fixed
        } else {
            Part::Takes
        }
    }
    /// The windows on a screen, front to back.
    fn on_screen(&self, monitor: isize) -> impl Iterator<Item = &wins::Win> {
        let is_on = move |w: &wins::Win| self.tiling.going.get(&w.hwnd).map_or(w.monitor, |g| g.0) == monitor;
        self.st.wins.iter().filter(move |w| !w.minimized && is_on(w))
    }
    /// Those of them that share it.
    fn takers(&self, monitor: isize) -> Vec<isize> {
        self.on_screen(monitor).filter(|w| self.part(w) == Part::Takes).map(|w| w.hwnd).collect()
    }
    /// What there is to share of a screen: not the taskbar, and not our own bar if it always stays. One that hides by itself
    /// leaves for windows that share the screen as it does for one that is maximised. And the space around the windows.
    fn ground(&self, m: &Monitor) -> (Place, Gap) {
        let (mut l, mut t, mut r, mut b) = taskbar::work_area(m.id).unwrap_or((m.x, m.y, m.x + m.w, m.y + m.h));
        // The status bar never hides, so it is off this even when Windows does not know of it.
        t = self.screen(m.id).map_or(t, |s| t.max(s.under(&self.st)));
        let stays = self.st.cfg.bar.hide_on(self.st.key(m.id)) == Hide::Never;
        if let Some(s) = self.screen(m.id).filter(|_| stays) {
            let bar = s.area(&self.st);
            match self.st.edge() {
                Edge::Bottom => b = b.min(bar.1),
                Edge::Top => t = t.max(bar.3),
                Edge::Left => l = l.max(bar.2),
                Edge::Right => r = r.min(bar.0),
            }
        }
        let (cfg, px) = (&self.st.cfg.tiles, |n: u32| (n as f32 * m.scale).round() as i32);
        // A line of our own goes around the windows, and at the edge of the screen it would be cut off.
        let line = cfg.own_line().map_or(0, |(_, width)| thick(width, m.scale) as i32 - 1);
        ([l, t, (r - l).max(1), (b - t).max(1)], Gap { between: px(cfg.gap), edge: px(cfg.at_edges()).max(line) })
    }
    /// Who goes where. Without a table one is laid, so that as little as possible has to move.
    fn seating(&self, m: &Monitor, s: &Shared) -> (Table, Vec<Place>) {
        let here = self.takers(m.id);
        let mut table = self.tiling.tables.get(&s.key).cloned().unwrap_or_default();
        if table.all().is_empty() {
            let now: Vec<Place> = here.iter().map(|h| os::seen(*h).unwrap_or_default()).collect();
            let order = tiles::settle(&now, &self.on_ground(m, &Table::default(), |g| tiles::places(self.plan(m, s), g.area, g.gap, s.big, g.least, &vec![[0; 2]; here.len()])));
            table = Table::new(order.into_iter().map(|i| here[i]));
        }
        table.look(&here, wins::exists);
        let v = self.laid(m, s, &table);
        (table, v)
    }
    fn plan(&self, m: &Monitor, s: &Shared) -> Plan {
        s.plan.unwrap_or_else(|| Plan::for_screen(self.ground(m).0))
    }
    /// Do something with a screen and what is known about the windows at this table.
    fn on_ground<R>(&self, m: &Monitor, table: &Table, f: impl FnOnce(&Ground) -> R) -> R {
        let (area, gap) = self.ground(m);
        let needs: Vec<[i32; 2]> = table.here().iter().map(|h| self.tiling.least.get(h).copied().flatten().unwrap_or_default()).collect();
        f(&Ground { area, gap, least: [320.0, 200.0].map(|n: f32| (n * m.scale) as i32), needs: &needs })
    }
    /// The places of those who sit at this table.
    fn laid(&self, m: &Monitor, s: &Shared, table: &Table) -> Vec<Place> {
        self.on_ground(m, table, |g| table.places(self.plan(m, s), s.big, g))
    }

    /// Let a window go to where `to` is what is seen of it. `false` when Windows does not allow it.
    fn lay(&mut self, h: isize, to: Place) -> bool {
        let spring = self.gliding();
        os::around(h, to).is_some_and(|at| self.tiling.glide.go(h, at, spring))
    }
    fn gliding(&self) -> Option<Spring> {
        self.motion.glide().filter(|_| self.st.cfg.tiles.glide)
    }
    /// It goes back to where it was before others shared the screen with it.
    fn take_back(&mut self, h: isize, to: desk::Place) {
        let spring = self.gliding().filter(|_| !to.maximised && !to.minimised);
        match spring {
            Some(_) => drop(self.tiling.glide.go(h, to.at, spring)),
            None => {
                self.tiling.glide.stop(h);
                desk::put(h, &to);
            }
        }
    }
    /// The program ends: nobody stays on the way, and nobody keeps our line.
    pub fn end_tiles(&mut self) {
        self.tiling.glide.land();
        if let Some((h, _)) = self.tiling.line.take() {
            os::outline(h, None);
        }
        self.tiling.ring = None;
    }
    /// See whether the window in front is an arranged one. That one has a line around it, and some keys of its own.
    pub fn mark_front(&mut self) {
        let front = self.front_tile().filter(|_| !self.game).map(|f| f.0);
        let colour = match self.st.cfg.tiles.outline.as_str() {
            TilesCfg::NO_LINE => None,
            c => Some(Color::parse(c).unwrap_or(self.st.deep.accent)),
        };
        // With something of ours in front, like the settings, the line stays where it was. Nobody could see what they change
        // about it otherwise.
        let ours = || !self.game && self.screens.iter().any(|s| s.input == wins::foreground());
        let first = || self.st.wins.iter().find(|w| !w.minimized && self.tiling.seats.contains_key(&w.hwnd)).map(|w| w.hwnd);
        let lined = front.or_else(|| first().filter(|_| ours()));
        let own = self.st.cfg.tiles.own_line().zip(colour);
        self.ring(lined, own.map(|((part, width), c)| Line { colour: c.alpha(part), width }));
        let line = lined.zip(colour.filter(|_| own.is_none()).map(|c| c.bytes()));
        if line != self.tiling.line {
            if let Some((h, _)) = self.tiling.line.filter(|l| Some(l.0) != line.map(|l| l.0)) {
                os::outline(h, None);
            }
            if let Some((h, c)) = line {
                os::outline(h, Some(c));
            }
            self.tiling.line = line;
        }
        if self.tiling.arranged != front.is_some() {
            self.tiling.arranged = front.is_some();
            self.take_keys();
        }
    }

    /// Let our own line go around this window, or around none. Without a look for it there is none at all.
    fn ring(&mut self, front: Option<isize>, line: Option<Line>) {
        if line.is_none() && self.tiling.ring.is_none() {
            return;
        }
        // Whatever fills the screen has no edge to see.
        let shown = |h: &isize| !os::minimised(*h) && !os::maximised(*h) && wins::fullscreen(*h).is_none();
        let to = front.filter(shown).zip(line).and_then(|(win, line)| {
            let at = util::monitor_of(win);
            let scale = self.tiling.screens.iter().find(|s| s.0.id == at)?.0.scale;
            Some((Around { win, seen: os::seen(win)?, scale }, line))
        });
        wins::every_step(front.filter(|_| line.is_some()).unwrap_or(0));
        if self.tiling.ring.is_none() && to.is_some() {
            self.tiling.ring = Ring::new(&self.gfx).ok();
        }
        let Some(r) = &mut self.tiling.ring else { return };
        let new = r.win() != to.map(|t| t.0.win);
        if r.go(to, self.motion.popover()).is_err() {
            self.tiling.ring = None;
        }
        if new {
            self.later(Tick::Ring, RING);
        }
    }
    /// The window with our line around it has moved.
    pub fn ring_follows(&mut self) {
        wins::caught_up();
        self.mark_front();
    }
    /// It is where it goes, and so are all others.
    pub fn ring_rests(&mut self) {
        self.mark_front();
        if let Some(r) = &mut self.tiling.ring {
            r.rest();
        }
    }

    /// See who shares the screens, and give everybody their place.
    pub fn tile(&mut self) {
        let coming = self.st.desks.run.as_ref().is_some_and(|r| !r.resume.over());
        if self.tiling.held.is_some() || self.game || coming {
            // Whoever ends that calls again.
            return;
        }
        self.know_screens();
        let wins = &self.st.wins;
        self.tiling.going.retain(|h, (m, since)| since.elapsed() < TRIP && wins.iter().any(|w| w.hwnd == *h && w.monitor != *m));
        for (m, key) in self.tiling.screens.clone() {
            let s = self.st.tiles.of(&key);
            if s.on && !self.covered.contains(&m.id) {
                self.seat(&m, &s);
            }
        }
        let t = &mut self.tiling;
        for (key, table) in &mut t.tables {
            // Of a screen that is gone the table stays, in case it comes back.
            if !t.screens.iter().any(|s| s.1 == *key) {
                table.look(&[], wins::exists);
            }
        }
        let seated: HashSet<isize> = t.tables.values().flat_map(|t| t.here()).collect();
        t.seats.retain(|h, _| seated.contains(h));
        t.before.retain(|h, _| wins::exists(*h));
        t.least.retain(|h, _| wins::exists(*h));
        t.asked.retain(|h| wins::exists(*h));
        self.look_at_floor();
        self.mark_front();
    }
    fn seat(&mut self, m: &Monitor, s: &Shared) {
        if self.ask(m.id) {
            // They do not keep us waiting for long.
            return;
        }
        let (mut table, places) = self.seating(m, s);
        let (all, here) = (table.all(), table.here());
        let left: Vec<isize> = self.st.wins.iter().filter(|w| !w.minimized && all.contains(&w.hwnd) && !here.contains(&w.hwnd)).map(|w| w.hwnd).collect();
        for h in left {
            if wins::fullscreen(h).is_some() {
                // It has only taken its frame off for a while.
                continue;
            }
            table.leave(h);
            self.tiling.seats.remove(&h);
            // One that was taken to another screen is where it should be. One that need not share any more goes back.
            let freed = self.on_screen(m.id).any(|w| w.hwnd == h && self.part(w) == Part::Free);
            if let Some(b) = self.tiling.before.remove(&h).filter(|_| freed) {
                self.take_back(h, back(b, m));
            }
        }
        let order: Vec<isize> = self.on_screen(m.id).map(|w| w.hwnd).collect();
        let mut told = false;
        for (h, to) in table.here().into_iter().zip(places) {
            let old = self.tiling.seats.get(&h);
            if old.is_some_and(|o| o.to == to) {
                continue;
            }
            let big = os::maximised(h);
            // The user made it that big, and it stays so until they have seen enough.
            let stays = big && old.is_some_and(|o| o.arrived);
            if let (None, Some(p)) = (self.tiling.before.get(&h), desk::place(h)) {
                self.tiling.before.insert(h, (p, all_of(m)));
            }
            if !stays && !self.lay(h, to) {
                // The others share what it leaves.
                self.tiling.least.insert(h, None);
                self.after(Tick::Tiles, 0);
                continue;
            }
            if big && !stays && self.tiling.order.is_none() {
                self.tiling.order = Some((order.clone(), wins::foreground()));
            }
            self.tiling.seats.insert(h, Seated { to, arrived: stays, tries: 0, told: Instant::now() });
            told = true;
        }
        self.tiling.tables.insert(s.key.clone(), table);
        if told {
            self.later(Tick::Settle, SETTLE);
        }
    }
    /// Ask those that are new on a screen how small they can be. `true` while we wait for an answer.
    fn ask(&mut self, monitor: isize) -> bool {
        let new: Vec<isize> = self.takers(monitor).into_iter().filter(|h| !self.tiling.least.contains_key(h)).collect();
        let ask: Vec<(isize, u32)> = self.st.wins.iter().filter(|w| new.contains(&w.hwnd) && self.tiling.asked.insert(w.hwnd)).map(|w| (w.hwnd, w.pid)).collect();
        if !ask.is_empty() {
            jobs::least(&self.link, ask);
        }
        !new.is_empty()
    }
    /// They have answered.
    pub fn least(&mut self, v: Vec<(isize, Option<[i32; 2]>)>) {
        for (h, least) in v {
            self.tiling.asked.remove(&h);
            self.tiling.least.insert(h, least);
        }
        self.tile();
    }

    /// The window in front has gone to another screen by the keys of Windows, or it takes part again: it has its frame
    /// back after a video that filled the screen. The list of windows does not hear of either.
    fn front_changed(&self) -> bool {
        let front = wins::root_owner(wins::foreground());
        let at = util::monitor_of(front);
        let waits = |w: &wins::Win| !self.tiling.seats.contains_key(&front) && self.part(w) == Part::Takes && self.tile_screen(at).is_some_and(|s| s.1.on);
        let w = self.st.wins.iter().find(|w| w.hwnd == front && !w.minimized && !self.tiling.going.contains_key(&front));
        w.is_some_and(|w| w.monitor != at || waits(w))
    }
    /// Is everybody where they belong? Some windows have to be told more than once, and some have a mind of their own.
    pub fn settle_tiles(&mut self) {
        if self.tiling.held.is_some() || self.game {
            return;
        }
        if util::pressed(VK_LBUTTON) || util::pressed(VK_RBUTTON) {
            // Some programs move their windows in a way of their own, and nobody hears of it.
            return self.later(Tick::Settle, SETTLE);
        }
        if self.front_changed() {
            self.windows();
            return self.after(Tick::Tiles, 0);
        }
        let (mut again, mut learnt) = (false, false);
        let t = &mut self.tiling;
        for (h, s) in &mut t.seats {
            let h = *h;
            if t.glide.moves(h) {
                // What counts is where it ends.
                (s.told, again) = (Instant::now(), true);
                continue;
            }
            if os::minimised(h) || s.arrived && os::maximised(h) || wins::fullscreen(h).is_some() {
                continue;
            }
            let Some(is) = os::seen(h) else { continue };
            if fits(is, s.to) && !os::maximised(h) {
                s.arrived = true;
                continue;
            }
            if s.told.elapsed() > CALM {
                s.tries = 0;
            }
            if s.tries < TRIES {
                (s.tries, s.told) = (s.tries + 1, Instant::now());
                os::lay(h, s.to);
                again = true;
            } else if near(is[0], s.to[0]) && near(is[1], s.to[1]) {
                // It needs more than it said.
                let known = t.least.get(&h).copied().flatten().unwrap_or_default();
                let needs = [0, 1].map(|i| if is[i + 2] > s.to[i + 2] + 2 { known[i].max(is[i + 2]) } else { known[i] });
                learnt |= needs != known;
                t.least.insert(h, Some(needs));
            }
        }
        if again {
            self.later(Tick::Settle, SETTLE);
        } else if learnt {
            self.after(Tick::Tiles, 0);
        } else if let Some((order, front)) = self.tiling.order.take() {
            desk::stack(&order);
            if order.contains(&front) && wins::foreground() != front {
                wins::activate(front);
            }
        }
    }

    /// Let the windows of a screen share it, or let them go back to where they were.
    fn share(&mut self, monitor: isize, on: bool) {
        self.know_screens();
        let Some((m, s)) = self.tile_screen(monitor) else { return };
        if s.on == on {
            return;
        }
        self.windows();
        if !on {
            self.unseat(&m, &s.key);
        }
        self.remember_tiles(Shared { on, ..s });
        self.sharing();
        self.tile();
    }
    fn unseat(&mut self, m: &Monitor, key: &str) {
        let order: Vec<isize> = self.on_screen(m.id).map(|w| w.hwnd).collect();
        let Some(table) = self.tiling.tables.remove(key) else { return };
        for h in table.all() {
            self.tiling.seats.remove(&h);
            let Some(b) = self.tiling.before.remove(&h) else { continue };
            let (b, big, small) = (back(b, m), os::maximised(h), os::minimised(h));
            self.take_back(h, desk::Place { maximised: b.maximised || big, minimised: small, ..b });
            if b.maximised && !small && self.tiling.order.is_none() {
                self.tiling.order = Some((order.clone(), wins::foreground()));
                self.later(Tick::Settle, SETTLE);
            }
        }
    }
    /// Change something about how a screen is shared.
    fn share_so(&mut self, monitor: isize, f: impl FnOnce(&mut Shared, Plan)) {
        self.know_screens();
        let Some((m, mut s)) = self.tile_screen(monitor) else { return };
        let plan = self.plan(&m, &s);
        f(&mut s, plan);
        self.remember_tiles(s);
        self.tile();
    }
    /// It takes a place on another screen: before or after `whose`, or the last one.
    fn sit(&mut self, h: isize, monitor: isize, whose: Option<isize>, how: How) {
        let Some((to, s)) = self.tile_screen(monitor) else { return };
        self.tiling.tables.values_mut().for_each(|t| t.leave(h));
        self.tiling.going.insert(h, (monitor, Instant::now()));
        let table = self.seating(&to, &s).0;
        let table = self.tiling.tables.entry(s.key).or_insert(table);
        come(table, h, whose, how);
    }

    pub fn on_tile(&mut self, what: OnTile, at: At) {
        let here = self.st.tiles.floor.monitor;
        match what {
            OnTile::Show => {
                self.show_floor(at.monitor);
                if self.panel() != Some(&What::Tiles) {
                    self.open_at(What::Tiles, at);
                }
            }
            OnTile::Screen(n) => {
                if let Some(id) = self.tiling.screens.get(n).map(|s| s.0.id) {
                    self.show_floor(id);
                }
            }
            OnTile::Switch(n) => {
                if let Some((m, key)) = self.tiling.screens.get(n) {
                    let (id, on) = (m.id, self.st.tiles.of(key).on);
                    self.share(id, !on);
                }
            }
            OnTile::Turn if self.st.tiles.floor.on => {
                self.close(true);
                self.share(here, false);
                self.tiles_stopped();
            }
            // It stays open, to try out the other ways.
            OnTile::Turn => self.share(here, true),
            OnTile::Plan(p) => self.share_so(here, |s, _| s.plan = Some(p)),
            OnTile::First(h) => {
                let Some((m, s)) = self.tile_screen(here) else { return };
                let mut table = self.seating(&m, &s).0;
                if let Some(first) = table.here().first() {
                    table.swap(*first, h);
                }
                self.tiling.tables.insert(s.key, table);
                self.tile();
            }
            OnTile::Free(app) => self.set(|c| {
                let free = &mut c.tiles.free;
                match free.iter().position(|a| *a == app) {
                    Some(i) => drop(free.remove(i)),
                    None => free.push(app),
                }
            }),
        }
        self.look_at_floor();
        self.dirty |= topic::TILES;
    }
    /// The slider in the panel: how much of the screen the big window has.
    pub fn tile_big(&mut self, big: f32) {
        if let Some((_, s)) = self.tile_screen(self.st.tiles.floor.monitor) {
            self.remember_tiles(Shared { big, ..s });
            self.look_at_floor();
            // The windows need not follow every step.
            self.after(Tick::Tiles, 40);
        }
    }
    fn show_floor(&mut self, monitor: isize) {
        self.know_screens();
        self.windows();
        if let Some((_, s)) = self.tile_screen(monitor).filter(|s| !s.1.on) {
            // What somebody tried out here before has nothing to do with the windows of today.
            self.tiling.tables.remove(&s.key);
        }
        self.st.tiles.floor = self.floor(monitor);
        self.ask(monitor);
        self.dirty |= topic::TILES;
    }
    /// Bring what the panel shows up to date.
    pub fn look_at_floor(&mut self) {
        if self.panel() != Some(&What::Tiles) {
            return;
        }
        let monitor = self.st.tiles.floor.monitor;
        self.ask(monitor);
        let floor = self.floor(monitor);
        if floor != self.st.tiles.floor {
            self.st.tiles.floor = floor;
            self.dirty |= topic::TILES;
        }
    }
    fn floor(&self, monitor: isize) -> Floor {
        let Some((m, s)) = self.tile_screen(monitor).or_else(|| self.tile_screen(self.tiling.screens.first()?.0.id)) else { return Floor::default() };
        let (table, places) = self.seating(&m, &s);
        let order = table.here();
        let (area, _) = self.ground(&m);
        let owner = |w: &wins::Win| self.st.owner.get(&w.hwnd);
        let all = self.tiling.screens.iter().map(|(m, _)| (all_of(m), self.on_screen(m.id).filter_map(owner).collect::<HashSet<_>>().len())).collect();
        let mut apps: Vec<(String, usize, Part)> = vec![];
        let first = order.iter().filter_map(|h| self.st.wins.iter().find(|w| w.hwnd == *h));
        let rest = self.on_screen(m.id).filter(|w| !order.contains(&w.hwnd));
        for w in first.chain(rest) {
            let Some(id) = owner(w) else { continue };
            match apps.iter_mut().find(|a| a.0 == *id) {
                // A dialog that cannot be made bigger does not speak for the whole app.
                Some(a) => a.1 += 1,
                None => apps.push((id.clone(), 1, self.part(w))),
            }
        }
        // In an order that does not change with a click. Whoever has no choice comes last.
        apps.sort_by_cached_key(|a| (matches!(a.2, Part::Fixed | Part::Above), self.st.app_name(&a.0).to_lowercase()));
        Floor {
            monitor: m.id,
            nth: self.tiling.screens.iter().position(|x| x.0.id == m.id).unwrap_or(0),
            all,
            screen: all_of(&m),
            area,
            on: s.on,
            plan: self.plan(&m, &s),
            big: s.big,
            tiles: order.into_iter().zip(places).collect(),
            apps,
        }
    }

    // The keys.

    /// The screen a shortcut is about: the one with the window in front, or else the one with the pointer.
    fn tile_here(&self) -> isize {
        let front = wins::root_owner(wins::foreground());
        let of_front = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.monitor);
        of_front.unwrap_or_else(|| {
            let (x, y) = self.pointer();
            util::monitor_at(x, y)
        })
    }
    /// Ctrl+Alt+G; with Shift the windows share the screen in another way.
    pub fn tile_key(&mut self, other: bool) {
        self.know_screens();
        let seen = self.panel() == Some(&What::Tiles);
        let monitor = if seen { self.st.tiles.floor.monitor } else { self.tile_here() };
        let Some((_, s)) = self.tile_screen(monitor) else { return };
        if s.on && !other {
            self.share(monitor, false);
            self.look_at_floor();
            return self.tiles_stopped();
        }
        if s.on {
            self.share_so(monitor, |s, plan| s.plan = Some(plan.next()));
        } else {
            if !seen {
                // What was tried out in the panel has nothing to do with the windows of now.
                self.tiling.tables.remove(&s.key);
            }
            self.share(monitor, true);
        }
        self.look_at_floor();
        if let Some((m, s)) = self.tile_screen(monitor).filter(|_| !seen) {
            let plan = self.plan(&m, &s);
            self.tiles_say(tr("Windows are arranged"), &format!("{} · {}", name(plan), so_many(self.takers(monitor).len())));
        }
    }
    fn tiles_stopped(&mut self) {
        self.tiles_say(tr("Windows are no longer arranged"), tr("They are back where they were"));
    }
    fn tiles_say(&mut self, title: &str, sub: &str) {
        self.say_to(title, sub, To::Tiles, Duration::ZERO);
    }
    /// The window in front, the screen it shares and what is known about that.
    fn front_tile(&self) -> Option<(isize, Monitor, Shared, Vec<isize>)> {
        let front = wins::root_owner(wins::foreground());
        self.tiling.screens.iter().find_map(|(m, key)| {
            let here = self.tiling.tables.get(key).map(|t| t.here()).filter(|t| t.contains(&front))?;
            Some((front, m.clone(), self.st.tiles.of(key), here)).filter(|t| t.2.on)
        })
    }
    /// The window beside the one in front, which is one of `here`.
    fn next_to(&self, front: isize, here: &[isize], way: Way) -> Option<isize> {
        let places: Vec<Place> = here.iter().map(|h| self.sits_at(*h)).collect();
        let i = here.iter().position(|h| *h == front)?;
        tiles::beside(&places, i, way).map(|j| here[j])
    }
    fn sits_at(&self, h: isize) -> Place {
        self.tiling.seats.get(&h).map_or([0; 4], |s| s.to)
    }
    /// The screen beside this one, and the arranged window there that is next to `h`.
    fn over_there(&self, m: &Monitor, h: isize, way: Way) -> Option<(Monitor, Shared, Option<isize>)> {
        let screens: Vec<Place> = self.tiling.screens.iter().map(|s| all_of(&s.0)).collect();
        let i = self.tiling.screens.iter().position(|s| s.0.id == m.id)?;
        let (next, key) = &self.tiling.screens[tiles::beside(&screens, i, way)?];
        let from = self.sits_at(h);
        let far = |h: &isize| {
            let a = self.sits_at(*h);
            [0, 1].map(|i| (2 * a[i] + a[i + 2] - 2 * from[i] - from[i + 2]).abs() as i64).iter().sum::<i64>()
        };
        let whose = self.tiling.tables.get(key).and_then(|t| t.here().into_iter().min_by_key(far));
        Some((next.clone(), self.st.tiles.of(key), whose))
    }
    /// Win and an arrow: the keyboard goes to the window there, also on the next screen.
    pub fn tile_focus(&mut self, way: Way) {
        let Some((front, m, _, here)) = self.front_tile() else { return };
        let there = || {
            let (next, s, whose) = self.over_there(&m, front, way)?;
            // Where nothing is arranged it is the one in front there.
            whose.filter(|_| s.on).or_else(|| self.on_screen(next.id).next().map(|w| w.hwnd))
        };
        if let Some(to) = self.next_to(front, &here, way).or_else(there) {
            wins::activate(to);
        }
    }
    /// Win+Alt and an arrow: it changes places with the one beside it, or goes to the screen there.
    pub fn tile_swap(&mut self, way: Way) {
        let Some((front, m, s, here)) = self.front_tile() else { return };
        if let Some(other) = self.next_to(front, &here, way) {
            if let Some(t) = self.tiling.tables.get_mut(&s.key) {
                t.swap(front, other);
            }
            return self.tile();
        }
        let Some((next, _, whose)) = self.over_there(&m, front, way).filter(|n| n.1.on) else { return };
        self.sit(front, next.id, whose, How::Before);
        self.tile();
    }
    /// The same with Shift: the big one takes more of the screen, or less. Where nobody is the big one, that is the window
    /// in front.
    pub fn tile_grow(&mut self, more: bool) {
        let by = if more { MORE } else { -MORE };
        if let Some((front, m, s, _)) = self.front_tile().filter(|f| self.plan(&f.1, &f.2) == Plan::Halves) {
            self.reshape(&m, &s.key, |t, g| t.grow(front, by, g));
            return self.tile();
        }
        let monitor = self.tile_here();
        let Some((m, s)) = self.tile_screen(monitor).filter(|s| s.1.on) else { return };
        let ((area, gap), places) = (self.ground(&m), self.seating(&m, &s).1);
        self.share_so(monitor, |s, plan| {
            // Beginning with what can be seen.
            let now = tiles::big_now(plan, area, gap, &places).unwrap_or(s.big);
            s.big = (now + by).clamp(BIG_MIN, BIG_MAX);
        });
    }

    /// Change who has how much of the screen.
    fn reshape(&mut self, m: &Monitor, key: &str, f: impl FnOnce(&mut Table, &Ground)) {
        let Some(mut table) = self.tiling.tables.get(key).cloned() else { return };
        let old = table.clone();
        self.on_ground(m, &old, |g| f(&mut table, g));
        self.tiling.tables.insert(key.into(), table);
    }

    // The mouse.

    /// The user has taken hold of a window.
    pub fn tile_grabbed(&mut self, h: isize) {
        if !self.shares() || !self.st.wins.iter().any(|w| w.hwnd == h && self.part(w) == Part::Takes) {
            return;
        }
        if let Some(was) = os::seen(h) {
            // An earlier press does not count.
            util::pressed(VK_ESCAPE);
            self.tiling.held = Some(Held { win: h, was, moved: false, to: None });
            self.later(Tick::Drag, DRAG);
        }
    }
    /// See what they do with it, and show where it would go.
    pub fn tile_dragged(&mut self) {
        let Some(h) = &self.tiling.held else { return };
        let (win, was) = (h.win, h.was);
        let Some(is) = os::seen(win).filter(|_| os::in_hand(win)) else { return self.tile_dropped(win) };
        let moves = h.moved || moved(was, is);
        let to = if moves { self.aim_at(win) } else { None };
        if let Some(h) = &mut self.tiling.held {
            (h.moved, h.to) = (moves, to);
        }
        self.point_out(to);
        self.later(Tick::Drag, DRAG);
    }
    /// The place under the pointer, if it is not the one the window has already.
    fn aim_at(&self, h: isize) -> Option<Aim> {
        let at = self.pointer();
        let (m, key) = self.tiling.screens.iter().find(|s| inside(all_of(&s.0), at))?;
        if !self.st.tiles.of(key).on || self.covered.contains(&m.id) {
            return None;
        }
        let here = self.tiling.tables.get(key).map(|t| t.here()).unwrap_or_default();
        if here.is_empty() {
            let (area, gap) = self.ground(m);
            return Some(Aim { monitor: m.id, place: tiles::inside(area, gap), whose: None, how: How::After });
        }
        let under = here.iter().filter_map(|h| Some((*h, self.tiling.seats.get(h)?.to))).find(|(_, p)| inside(*p, at));
        let (whose, p) = under.filter(|u| u.0 != h)?;
        let s = self.st.tiles.of(key);
        let along = if p[3] > p[2] { (at.1 - p[1]) as f32 / p[3] as f32 } else { (at.0 - p[0]) as f32 / p[2].max(1) as f32 };
        let how = how(self.plan(m, &s), here.contains(&h), along);
        // As if it had been let go already.
        let mut table = self.tiling.tables.get(key)?.clone();
        come(&mut table, h, Some(whose), how);
        let i = table.here().iter().position(|x| *x == h)?;
        Some(Aim { monitor: m.id, place: *self.laid(m, &s, &table).get(i)?, whose: Some(whose), how })
    }
    fn point_out(&mut self, to: Option<Aim>) {
        let to = to.map(|a| (a.monitor, as_rect(a.place)));
        if to == self.shown.aim {
            return;
        }
        self.shown.aim = to;
        self.dirty |= topic::VIEW;
    }
    /// They have let go of it.
    pub fn tile_dropped(&mut self, h: isize) {
        self.cancel(Tick::Drag);
        self.point_out(None);
        let Some(held) = self.tiling.held.take_if(|x| x.win == h) else { return };
        // The others may have changed in the meantime.
        self.after(Tick::Tiles, 0);
        // Escape takes it back to where it was, perhaps in a moment.
        let stays = util::pressed(VK_ESCAPE) || os::maximised(h);
        let Some(is) = os::seen(h).filter(|is| *is != held.was && !stays) else { return self.later(Tick::Settle, SETTLE) };
        let seat = self.tiling.tables.iter().find(|t| t.1.here().contains(&h)).map(|t| t.0.clone());
        let at = seat.as_ref().and_then(|key| self.tiling.screens.iter().find(|s| s.1 == *key)).map(|s| s.0.clone());
        if held.moved || moved(held.was, is) {
            match held.to {
                Some(Aim { monitor, whose, how, .. }) if at.as_ref().is_some_and(|m| m.id == monitor) => {
                    if let Some(t) = seat.and_then(|key| self.tiling.tables.get_mut(&key)) {
                        come(t, h, whose, how);
                    }
                }
                Some(a) => self.sit(h, a.monitor, a.whose, a.how),
                None => {}
            }
        } else if let (Some(key), Some(m)) = (seat, at) {
            let ((area, gap), mut s) = (self.ground(&m), self.st.tiles.of(&key));
            let here = self.tiling.tables[&key].here();
            let places: Vec<Place> = here.iter().map(|h| self.tiling.seats.get(h).map_or([0; 4], |s| s.to)).collect();
            let i = here.iter().position(|x| *x == h).unwrap_or(0);
            let plan = self.plan(&m, &s);
            if plan == Plan::Halves {
                self.reshape(&m, &key, |t, g| t.pull(h, held.was, is, g));
            } else if let Some(big) = tiles::pulled(plan, area, gap, &places, i, is) {
                s.big = big;
                self.remember_tiles(s);
            }
        }
        // Wherever it is now, it has to be told where it belongs.
        self.tiling.seats.remove(&h);
        self.windows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn let_go_over_another_window() {
        let halves = |p| [true, false].map(|n| how(Plan::Halves, n, p));
        assert_eq!(halves(0.1), [How::Before; 2]);
        assert_eq!(halves(0.9), [How::After; 2]);
        assert_eq!((halves(0.4), halves(0.6)), ([How::Swap, How::Before], [How::Swap, How::After]));
        assert_eq!([0.1, 0.5, 0.9].map(|p| how(Plan::Main, true, p)), [How::Swap; 3]);
        assert_eq!([0.1, 0.5, 0.9].map(|p| how(Plan::Grid, false, p)), [How::Before; 3]);
        let mut t = Table::new([1, 2, 3]);
        come(&mut t, 3, Some(1), How::After);
        assert_eq!(t.here(), [1, 3, 2]);
        come(&mut t, 1, Some(2), How::Swap);
        come(&mut t, 9, None, How::After);
        assert_eq!(t.here(), [2, 3, 1, 9]);
    }
    #[test]
    fn moving_is_not_pulling() {
        let was = [100, 100, 800, 600];
        for is in [[140, 90, 800, 600], [100, 130, 800, 600], [160, 100, 800, 600], [0, 0, 960, 1080], [300, 220, 500, 400]] {
            assert!(moved(was, is), "{is:?}");
        }
        for is in [was, [100, 100, 900, 600], [50, 100, 850, 600], [100, 100, 700, 700], [60, 40, 840, 660]] {
            assert!(!moved(was, is), "{is:?}");
        }
    }
    #[test]
    fn whole_lines_of_text_are_close_enough() {
        let to = [8, 8, 948, 1000];
        assert!(fits(to, to) && fits([8, 8, 940, 985], to) && fits([7, 9, 949, 1001], to));
        for is in [[8, 8, 960, 1000], [8, 8, 948, 900], [20, 8, 948, 1000]] {
            assert!(!fits(is, to), "{is:?}");
        }
    }
}
