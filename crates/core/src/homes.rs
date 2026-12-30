//! Where every window is at home. A screen that goes to sleep is gone for Windows, which crowds what was on it onto the
//! others and need not bring it back. So the place of each window is kept in mind for as long as the screens stay as they
//! are, and it goes there again as soon as its screen is back. Nothing is touched here: whoever asks says what there is to
//! see, and hears who has to go where. All times are in milliseconds.
use crate::desk::carry;
use std::collections::HashMap;

/// A screen as it is now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    /// Stays the same for one monitor on one socket. Empty when Windows does not say.
    pub key: String,
    /// On the desktop, in pixels: left, top, width, height.
    pub area: [i32; 4],
    /// How large everything is on it.
    pub scale: f32,
}
impl Screen {
    /// Is it the same monitor?
    fn same(&self, o: &Screen) -> bool {
        self.key == o.key && (!self.key.is_empty() || self.area == o.area)
    }
    /// The same, with as much room as before? It may be somewhere else: once the main screen is gone, the next one is where
    /// that was.
    fn is(&self, o: &Screen) -> bool {
        self.same(o) && self.area[2..] == o.area[2..] && self.scale == o.scale
    }
}
fn has(all: &[Screen], s: &Screen) -> bool {
    all.iter().any(|a| a.is(s))
}
/// Was this monitor there at some time since `first`, before it came now?
fn knew(were: &[(Screen, u64)], s: &Screen, first: u64) -> bool {
    were.iter().any(|w| w.1 >= first && w.0.same(s))
}

/// How a window stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand {
    /// While it is neither maximised nor minimised, on the desktop: left, top, width, height.
    pub at: [i32; 4],
    pub maximised: bool,
    pub minimised: bool,
}
/// A window that is there now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    /// Which of the screens it is on.
    pub screen: usize,
    pub stand: Stand,
    /// It shares that screen with others, and somebody else says who gets which part of it.
    pub shares: bool,
}
/// What there is to see.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub now: u64,
    /// Front to back.
    pub wins: &'a [Win],
    pub screens: &'a [Screen],
    /// Nobody is there to see it.
    pub dark: bool,
    /// The window with the keyboard, and whether it fills its screen.
    pub front: isize,
    pub full: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// This window belongs on that screen, and this is how it stood there.
    Put(isize, usize, Stand),
    /// Everybody is home. So they lay on each other, front to back, and this one had the keyboard. If the user has chosen
    /// another in the meantime it is that one, and it lies in front.
    Stack(Vec<isize>, isize),
}

/// Where a window belongs.
#[derive(Clone, Debug)]
struct Place {
    /// The screen as it was then.
    on: Screen,
    stand: Stand,
}
/// The screens are others than before, so it may not be where it belongs.
#[derive(Clone, Copy, Debug, Default)]
struct Back {
    /// Its own was there all the time, and so was the window until a monitor came that nobody knew.
    stayed: bool,
    /// When it was seen first since. One on another virtual desktop only is when the user goes there.
    since: Option<u64>,
    /// When it was told last where it belongs, and how often.
    told: Option<u64>,
    times: u32,
    /// It is told once somebody can see it, or once that disturbs nobody.
    waits: bool,
    /// It has been there for a while, or has a mind of its own.
    rests: bool,
}
#[derive(Clone, Debug, Default)]
struct Home {
    /// The first is the best. It is only left for the next while its screen is gone.
    places: Vec<Place>,
    /// It has to go to the last of them.
    back: Option<Back>,
    /// The best cannot be had.
    astray: bool,
    /// Since it had the best, a monitor was taken away from under it, or could have been in the dark. Only then Windows
    /// minimises windows.
    gone: bool,
    /// Where it was seen last.
    seen: Screen,
    /// When it moved while the user held the key for that.
    keyed: Option<u64>,
    /// Since when anybody knows of it.
    first: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Homes {
    /// The screens of the last look, and those that are gone with the time when they were there last.
    are: Vec<Screen>,
    were: Vec<(Screen, u64)>,
    changed: Option<u64>,
    homes: HashMap<isize, Home>,
    /// How they lay on each other when all had come to rest, front to back, and who had the keyboard.
    order: Vec<isize>,
    front: isize,
    /// Who had it when the user was back, or when the screens changed before their eyes.
    found: isize,
    /// The screens have changed, and not all have come to rest since. Was anybody somewhere else?
    stirred: Option<bool>,
    dark: bool,
    /// It is dark, or somebody watches a film or plays.
    quiet: bool,
    /// Until then a screen that is gone may only be waking up.
    until: u64,
    /// In the hand of the user, and how it stood before.
    held: Option<(isize, Stand)>,
}

/// So often somebody looks while windows go home, and while they may still leave again.
const LOOK: u64 = 300;
const WATCH: u64 = 1000;
/// Windows brings some of them back by itself.
const MOMENT: u64 = 300;
/// Programs take their time to do what they are told, and move once more when the scale is another one.
const SETTLE: u64 = 600;
/// So often a window is told where it belongs. One that knows better may stay, as long as it is on its screen.
const TIMES: u32 = 3;
/// For so long after a change a window that goes to another screen does so by itself.
const LOADS: u64 = 15_000;
/// A plug that sits loosely, or a screen that is asked for its size again, is back after this.
const BLINKS: u64 = 3000;
/// Screens that wake up take longer than that, and each its own time.
const WAKES: u64 = 8000;
/// After this a window has not moved because of the key any more.
const KEYED: u64 = 1500;

fn near(a: [i32; 4], b: [i32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 2)
}

impl Homes {
    /// The user takes hold of this window. From now on nobody tells it anything.
    pub fn grab(&mut self, h: isize, stand: Stand) {
        self.held = Some((h, stand));
    }
    /// They let go of it.
    pub fn drop(&mut self, h: isize, stand: Stand) {
        if self.held.take_if(|x| x.0 == h).is_some_and(|x| x.1 != stand) {
            self.by_hand(h);
        }
    }
    /// It is where the user wants it, so that is its home, and the only one.
    pub fn by_hand(&mut self, h: isize) {
        if let Some(h) = self.homes.get_mut(&h) {
            h.free();
        }
    }
    /// This window moves while the user holds the key that windows are moved with. That key chooses the screens as well, and
    /// then everybody moves.
    pub fn by_keys(&mut self, h: isize, now: u64) {
        if let Some(h) = self.homes.get_mut(&h).filter(|_| self.changed.is_none_or(|t| now - t >= KEYED)) {
            h.keyed = Some(now);
        }
    }
    /// Are there windows that go home, or whose screen may be back any moment? Until then nobody else tells them where to
    /// go.
    pub fn busy(&self, now: u64) -> bool {
        let soon = self.stirred.is_some() && (self.quiet || now < self.until);
        self.homes.values().any(|h| soon && h.astray || h.back.is_some_and(|b| b.waits || b.since.is_some() && !b.rests && b.times < TIMES))
    }
    /// The screens go off. Once there is light again the user finds everything as it was at the last look.
    pub fn sleeps(&mut self) {
        self.dark = true;
    }
    /// Look again after this, if nothing else happens before.
    pub fn next(&self, now: u64) -> Option<u64> {
        if self.homes.values().any(|h| h.back.is_some_and(|b| b.since.is_some())) {
            return Some(if self.busy(now) { LOOK } else { WATCH });
        }
        let maybe = !self.quiet && self.stirred.is_some() && self.homes.values().any(|h| h.astray);
        maybe.then(|| self.until.saturating_sub(now).max(1))
    }

    /// See who has to go home. A window that is in no list is forgotten once it is not `alive` any more.
    pub fn look(&mut self, v: &View, alive: impl Fn(isize) -> bool) -> Vec<Step> {
        self.homes.retain(|h, home| {
            let there = v.wins.iter().any(|w| w.hwnd == *h);
            if let Some(b) = home.back.as_mut().filter(|_| !there || v.dark) {
                // Its time begins when somebody can see it.
                (b.since, b.waits) = (None, there);
            }
            there || alive(*h)
        });
        self.held.take_if(|h| !alive(h.0));
        let light = std::mem::replace(&mut self.dark, v.dark) && !v.dark;
        if light {
            (self.until, self.found) = (v.now + WAKES, v.front);
        }
        if self.are.len() != v.screens.len() || v.screens.iter().any(|s| !self.are.contains(s)) {
            self.change(v);
        } else if light {
            self.wake();
        }
        if light {
            // Whoever was put aside in the meantime was not put aside by the user.
            self.homes.values_mut().for_each(|h| h.gone = true);
        }
        // Whoever watches a film or plays is not disturbed, unless that is on the wrong screen itself.
        let full = v.full && !self.homes.get(&v.front).is_some_and(|h| h.gone);
        self.quiet = v.dark || full;
        let mut out = vec![];
        for w in v.wins.iter().filter(|w| w.screen < v.screens.len()) {
            if self.held.is_some_and(|h| h.0 == w.hwnd) {
                continue;
            }
            let home = self.homes.entry(w.hwnd).or_insert_with(|| Home { first: v.now, ..Default::default() });
            let there = !home.astray && home.places.last().is_some_and(|p| v.screens[w.screen].is(&p.on));
            if v.full && v.front == w.hwnd && (there || !home.gone) && (home.astray || home.back.is_some()) {
                // A game that changes the resolution does so by itself, and knows where it wants to be.
                home.free();
            }
            if !v.dark {
                out.extend(home.goes(v.now, w, v.screens, full, |s, first| knew(&self.were, s, first)));
            }
            home.seen = v.screens[w.screen].clone();
            // Whatever moves in the dark was not moved by the user.
            if home.back.is_none() && (!v.dark || home.places.is_empty()) {
                home.note(v.now, w, v.screens, !self.quiet && (self.stirred.is_none() || v.now >= self.until));
            }
        }
        self.tidy(v, &mut out);
        out
    }
    /// The screens are others now.
    fn change(&mut self, v: &View) {
        let was = std::mem::replace(&mut self.are, v.screens.to_vec());
        if self.stirred.is_none() && !v.dark {
            self.found = v.front;
        }
        let mut astray = self.stirred.unwrap_or(false);
        for h in self.homes.values_mut() {
            let Some(last) = h.places.last() else { continue };
            h.keyed = None;
            h.gone |= !self.are.iter().any(|a| a.same(&h.seen));
            let to = h.places.iter().position(|p| has(&self.are, &p.on));
            let home = h.seen.same(&last.on) || !knew(&self.were, &h.seen, h.first);
            let stayed = home && has(&was, &last.on) && to == Some(h.places.len() - 1) && h.back.is_none_or(|b| b.stayed);
            astray |= !stayed;
            h.astray = to != Some(0);
            h.back = to.map(|_| Back { stayed, ..Default::default() });
            if let Some(i) = to {
                h.places.truncate(i + 1);
            }
        }
        self.were.retain(|w| !has(&was, &w.0));
        self.were.extend(was.into_iter().map(|s| (s, v.now)));
        (self.changed, self.stirred) = (Some(v.now), Some(astray));
        self.until = self.until.max(v.now + BLINKS);
    }
    /// There is light again, on the same screens as before. One of them may have been gone nevertheless, for so short a time
    /// that nobody saw it. So nobody rests any more.
    fn wake(&mut self) {
        for h in self.homes.values_mut().filter(|h| h.places.last().is_some_and(|p| has(&self.are, &p.on))) {
            let stayed = h.back.is_some_and(|b| b.stayed && !b.rests);
            h.back = Some(Back { stayed, ..Default::default() });
        }
        self.stirred.get_or_insert(false);
    }
    /// Once nobody is on the way any more.
    fn tidy(&mut self, v: &View, out: &mut Vec<Step>) {
        if let Some(astray) = &mut self.stirred {
            *astray |= !out.is_empty();
        }
        if v.dark || self.busy(v.now) || self.quiet && self.stirred.is_some() {
            return;
        }
        let astray = self.stirred.take() == Some(true);
        if astray && !self.order.is_empty() && !self.homes.values().any(|h| h.astray) {
            // One that is maximised comes to the front when it is told. Any other was chosen by the user, and stays there.
            let told = self.homes.get(&v.front).and_then(|h| h.back).is_some_and(|b| b.told.is_some());
            let itself = told && v.wins.iter().any(|w| w.hwnd == v.front && w.stand.maximised);
            if v.front != 0 && v.front != self.found && !itself {
                self.front = v.front;
                if let Some(i) = self.order.iter().position(|h| *h == v.front) {
                    self.order[..=i].rotate_right(1);
                }
            }
            out.push(Step::Stack(self.order.clone(), self.front));
        }
        if !self.homes.values().any(|h| h.back.is_some_and(|b| b.since.is_some())) {
            (self.order, self.front) = (v.wins.iter().map(|w| w.hwnd).collect(), v.front);
        }
    }
}

impl Home {
    /// Where it is now is its home. `rest`: whoever opens it or puts it aside now is the user, and not Windows to make room.
    fn note(&mut self, now: u64, w: &Win, are: &[Screen], rest: bool) {
        let (on, mut stand) = (&are[w.screen], w.stand);
        if let Some(p) = self.places.pop_if(|p| has(are, &p.on)) {
            let was = carry(p.stand.at, p.on.area, on.area);
            if on.is(&p.on) && p.stand.maximised && stand.maximised {
                // What it would go back to is counted from a bar at the edge, which may not be there yet when the screen is.
                stand.at = was;
            }
            let moved = !on.is(&p.on) || !w.shares && !near(stand.at, was);
            if moved && self.keyed(now) {
                self.free();
            }
            if rest && p.stand.minimised != stand.minimised {
                self.places.iter_mut().for_each(|p| p.stand.minimised = stand.minimised);
            }
        }
        self.places.push(Place { on: on.clone(), stand });
    }
    fn keyed(&self, now: u64) -> bool {
        self.keyed.is_some_and(|t| now - t < KEYED)
    }
    /// Whatever was known about it does not count any more. Wherever it is seen next is its home.
    fn free(&mut self) {
        *self = Home { first: self.first, seen: std::mem::take(&mut self.seen), ..Default::default() };
    }
    /// Does it have to be told where it belongs? `full`: somebody watches a film. `knew`: was this monitor there since then,
    /// before it came now?
    fn goes(&mut self, now: u64, w: &Win, are: &[Screen], full: bool, knew: impl Fn(&Screen, u64) -> bool) -> Option<Step> {
        let keyed = self.keyed(now);
        let (p, b) = (self.places.last()?, self.back.as_mut()?);
        let i = are.iter().position(|a| a.is(&p.on))?;
        let to = Stand { at: carry(p.stand.at, p.on.area, are[i].area), minimised: if self.gone { p.stand.minimised } else { w.stand.minimised }, ..p.stand };
        let here = w.screen == i;
        // A maximised one only has to be on the right screen.
        let there = here && (w.shares || w.stand.maximised && to.maximised || near(w.stand.at, to.at));
        let fits = there && (w.stand.maximised, w.stand.minimised) == (to.maximised, to.minimised);
        // That would bring it to the front, and take the keyboard from the film.
        b.waits = full && !fits && !b.rests && to.maximised && !to.minimised;
        if b.waits {
            b.since = None;
            return None;
        }
        let since = *b.since.get_or_insert(now);
        let mut out = None;
        if b.rests && !there && keyed {
            self.free();
            return None;
        } else if b.rests && here {
            // Whoever has moved it since then knows better.
            self.note(now, w, are, true);
        } else if !fits && b.stayed && b.told.is_none() && !knew(&are[w.screen], self.first) {
            // Windows knows where it was before anybody looked here.
            self.back = None;
            return None;
        } else if fits || here && b.times >= TIMES {
            b.rests = now - b.told.unwrap_or(since) >= SETTLE;
        } else if b.told.map_or(now - since >= MOMENT, |t| now - t >= SETTLE << b.times.saturating_sub(TIMES - 1)) {
            (b.told, b.times) = (Some(now), b.times + 1);
            out = Some(Step::Put(w.hwnd, i, to));
        }
        if now - since >= LOADS {
            (self.back, self.gone) = (None, self.gone && self.astray);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big() -> Screen {
        Screen { key: "big".into(), area: [0, 0, 3840, 2160], scale: 1.5 }
    }
    fn low() -> Screen {
        Screen { key: "low".into(), area: [640, 2160, 2560, 720], scale: 1.0 }
    }
    /// The lower one while it is alone: then it is the main one, where everything is counted from.
    fn alone() -> Screen {
        Screen { area: [0, 0, 2560, 720], ..low() }
    }
    fn at(x: i32, y: i32, w: i32, h: i32) -> Stand {
        Stand { at: [x, y, w, h], ..Default::default() }
    }

    /// A desk, and what Windows and the user do with it.
    #[derive(Clone, Default)]
    struct World {
        homes: Homes,
        now: u64,
        screens: Vec<Screen>,
        /// Front to back.
        wins: Vec<Win>,
        /// On another virtual desktop.
        hidden: Vec<Win>,
        dark: bool,
        front: isize,
        full: bool,
        /// Where windows share the room.
        shared: Vec<&'static str>,
        /// Who does not do what they are told.
        stubborn: Vec<isize>,
        /// What Windows remembers of those whose screen was taken away, until somebody moves them.
        known: HashMap<isize, (Screen, Stand)>,
        /// Everything anybody was told since somebody asked.
        said: Vec<Step>,
    }
    impl World {
        fn new(screens: &[Screen]) -> World {
            World { now: 1_000_000, screens: screens.to_vec(), ..Default::default() }
        }
        /// With one window on each screen that is only there, and one that is maximised on the big one.
        fn usual() -> World {
            let mut w = World::new(&[big(), low()]);
            w.open(1, at(100, 100, 1600, 1200));
            w.open(2, Stand { maximised: true, ..at(300, 200, 2000, 1500) });
            w.open(3, at(700, 2200, 1200, 600));
            w.wait(1000);
            w
        }
        /// The screen with the middle of this place. Windows sees to it that there is one.
        fn at(&self, [x, y, w, h]: [i32; 4]) -> Option<usize> {
            let (x, y) = (x + w / 2, y + h / 2);
            self.screens.iter().position(|s| x >= s.area[0] && y >= s.area[1] && x < s.area[0] + s.area[2] && y < s.area[1] + s.area[3])
        }
        fn on(&self, at: [i32; 4]) -> usize {
            self.at(at).unwrap_or_else(|| panic!("{at:?} is on none of {:?}", self.screens))
        }
        fn open(&mut self, hwnd: isize, stand: Stand) {
            let screen = self.on(stand.at);
            self.wins.insert(0, Win { hwnd, screen, stand, shares: false });
        }
        /// Somebody puts it there, whoever it is.
        fn set(&mut self, h: isize, stand: Stand) {
            let screen = self.on(stand.at);
            let w = self.wins.iter_mut().find(|w| w.hwnd == h).unwrap();
            (w.screen, w.stand) = (screen, stand);
        }
        fn win(&self, h: isize) -> Win {
            *self.wins.iter().find(|w| w.hwnd == h).unwrap()
        }
        fn stand(&self, h: isize) -> Stand {
            self.win(h).stand
        }
        /// The user drags it there.
        fn drag(&mut self, h: isize, stand: Stand) {
            self.homes.grab(h, self.stand(h));
            self.look();
            self.set(h, stand);
            self.homes.drop(h, stand);
            self.look();
        }
        /// The user sends it there with the keys.
        fn send(&mut self, h: isize, stand: Stand) {
            self.set(h, stand);
            self.homes.by_keys(h, self.now);
            self.look();
        }
        fn look(&mut self) {
            for w in &mut self.wins {
                w.shares = self.shared.contains(&self.screens[w.screen].key.as_str());
            }
            let there: Vec<isize> = self.wins.iter().chain(&self.hidden).map(|w| w.hwnd).collect();
            let steps = self.homes.look(&View { now: self.now, wins: &self.wins, screens: &self.screens, dark: self.dark, front: self.front, full: self.full }, |h| there.contains(&h));
            assert!(steps.is_empty() || !self.dark, "nobody is told anything in the dark");
            for s in &steps {
                match s {
                    Step::Put(h, on, to) => {
                        if !self.stubborn.contains(h) {
                            self.known.remove(h);
                            self.set(*h, *to);
                            assert_eq!(self.win(*h).screen, *on);
                        }
                    }
                    Step::Stack(order, front) => {
                        self.wins.sort_by_key(|w| order.iter().position(|h| *h == w.hwnd));
                        self.front = *front;
                    }
                }
            }
            self.said.extend(steps);
        }
        /// Let time go by. Somebody looks whenever that was asked for.
        fn wait(&mut self, ms: u64) {
            let end = self.now + ms;
            loop {
                self.look();
                match self.homes.next(self.now) {
                    Some(n) if self.now + n < end => self.now += n,
                    _ => break,
                }
            }
            self.now = end;
        }
        /// The screens are others from now on. Windows moves whoever has none any more to the first of them, on a heap.
        fn screens(&mut self, now: &[Screen]) {
            let was = std::mem::replace(&mut self.screens, now.to_vec());
            for i in 0..self.wins.len() {
                let mut w = self.wins[i];
                let old = &was[w.screen];
                match now.iter().find(|s| s.key == old.key) {
                    Some(s) => w.stand.at = carry(w.stand.at, old.area, s.area),
                    None => w.stand.at = [now[0].area[0] + 26 * i as i32, now[0].area[1] + 26 * i as i32, w.stand.at[2].min(now[0].area[2]) * 2 / 3, w.stand.at[3].min(now[0].area[3]) * 2 / 3],
                }
                w.screen = self.on(w.stand.at);
                self.wins[i] = w;
            }
            self.look();
        }
        /// The same, but Windows does with each window what it likes. `i` chooses. `true` when one has not gone with its screen,
        /// which takes a moment to be put right.
        fn shove(&mut self, set: &[Screen], i: usize) -> bool {
            let was = std::mem::replace(&mut self.screens, set.to_vec());
            let mut late = false;
            for n in 0..self.wins.len() {
                let mut x = self.wins[n];
                let old = &was[x.screen];
                let there = set.iter().find(|s| s.key == old.key);
                // It remembers one that was on a screen which has just come.
                let back = self.known.get(&x.hwnd).filter(|k| !has(&was, &k.0)).and_then(|k| Some((set.iter().find(|s| s.is(&k.0))?, k.clone())));
                if let Some((s, k)) = back.filter(|_| i % 3 > 0) {
                    x.stand = Stand { at: carry(k.1.at, k.0.area, s.area), ..k.1 };
                    self.known.remove(&x.hwnd);
                } else if let Some(s) = there {
                    // Its own screen is another part of the desktop now, and it does not always go with that.
                    if (i + n) % 5 == 0 && self.at(x.stand.at).is_some_and(|i| has(&was, &set[i])) {
                        late = true;
                    } else {
                        x.stand.at = carry(x.stand.at, old.area, s.area);
                    }
                } else {
                    self.known.insert(x.hwnd, (old.clone(), x.stand));
                    let to = &set[(i + n) % set.len()].area;
                    x.stand.at = [to[0] + 26 * n as i32, to[1] + 26 * n as i32, 400, 300];
                    x.stand.minimised |= i % 7 == 0;
                }
                x.screen = self.on(x.stand.at);
                self.wins[n] = x;
            }
            late
        }
        fn dark(&mut self, on: bool) {
            self.dark = on;
            self.look();
        }
        fn stands(&self) -> Vec<(isize, usize, Stand)> {
            let mut v: Vec<_> = self.wins.iter().map(|w| (w.hwnd, w.screen, w.stand)).collect();
            v.sort_by_key(|w| w.0);
            v
        }
        fn order(&self) -> Vec<isize> {
            self.wins.iter().map(|w| w.hwnd).collect()
        }
        /// Is anybody not where they belong, or was until a moment ago?
        fn waits(&self) -> bool {
            self.homes.homes.values().any(|h| h.astray || h.back.is_some())
        }
        fn puts(&mut self) -> Vec<isize> {
            std::mem::take(&mut self.said).iter().filter_map(|s| if let Step::Put(h, ..) = s { Some(*h) } else { None }).collect()
        }
    }

    #[test]
    fn everybody_is_back_when_their_screen_is() {
        let mut w = World::usual();
        let (was, order) = (w.stands(), w.order());
        w.dark(true);
        w.wait(20_000);
        w.screens(&[alone()]);
        assert!(w.stands() != was && w.homes.busy(w.now), "nobody else may tell them anything in the dark");
        w.wins.rotate_left(1);
        w.wait(3_600_000);
        // The mouse moves, and that wakes the big one up.
        w.dark(false);
        w.wait(2000);
        assert!(w.puts().is_empty() && w.homes.busy(w.now), "it may only be waking up");
        w.screens(&[big(), low()]);
        w.wait(1000);
        assert_eq!((w.stands(), w.order()), (was.clone(), order));
        assert_eq!(w.puts(), [2, 1], "each of them once, and only those that were away");
        assert!(!w.homes.busy(w.now));
        w.wait(60_000);
        assert_eq!((w.stands(), w.puts().len(), w.waits()), (was, 0, false));
        assert_eq!(w.homes.next(w.now), None, "nobody looks for no reason");
    }
    #[test]
    fn the_keyboard_is_where_it_was_unless_the_user_has_chosen() {
        let away = |meanwhile: isize, then: isize| {
            let mut w = World::usual();
            w.front = 3;
            w.wait(1000);
            let order = w.order();
            w.dark(true);
            w.screens(&[alone()]);
            w.front = meanwhile;
            w.wait(60_000);
            w.dark(false);
            w.screens(&[big(), low()]);
            w.wait(400);
            w.front = then;
            w.wait(20_000);
            (w.front, w.order(), order)
        };
        // Another one gets it when a window is put aside, and the maximised one while it goes home.
        let (front, is, was) = away(1, 2);
        assert_eq!((front, &is), (3, &was));
        assert_eq!(was, [3, 2, 1]);
        // The user clicks on one that has only just come home.
        let (front, is, _) = away(2, 1);
        assert_eq!((front, is), (1, vec![1, 3, 2]));
        // One that has never been away is in front of the others now, and has the keyboard.
        let mut w = World::usual();
        w.open(4, at(900, 2300, 700, 400));
        (w.front, w.wins) = (4, w.wins.iter().rev().copied().collect());
        w.wait(1000);
        w.dark(true);
        w.screens(&[alone()]);
        w.dark(false);
        w.front = 3;
        w.screens(&[big(), low()]);
        w.wait(20_000);
        assert_eq!((w.front, w.order()), (3, vec![3, 1, 2, 4]));
    }
    #[test]
    fn they_lie_on_each_other_as_before_time_and_again() {
        let mut w = World::usual();
        w.front = 3;
        w.wait(1000);
        let order = w.order();
        for _ in 0..3 {
            w.screens(&[alone()]);
            // Whoever is pushed around comes to the front, and for a moment nobody has the keyboard.
            w.wins.rotate_left(1);
            w.front = 0;
            w.wait(2000);
            w.screens(&[big(), low()]);
            w.wait(3000);
            assert_eq!((w.order(), w.front), (order.clone(), 3));
        }
    }
    #[test]
    fn what_is_behind_a_maximised_window_does_not_wander() {
        // Night after night the bar at the upper edge is only there when the window is.
        let mut w = World::usual();
        let was = w.homes.homes[&2].places.clone();
        for _ in 0..5 {
            w.dark(true);
            w.screens(&[alone()]);
            w.dark(false);
            w.screens(&[big(), low()]);
            w.wait(2000);
            let s = w.stand(2);
            assert!(s.maximised);
            w.set(2, Stand { at: [s.at[0], s.at[1] + 45, s.at[2], s.at[3]], ..s });
            w.wait(60_000);
        }
        assert_eq!(w.homes.homes[&2].places[0].stand, was[0].stand);
    }
    #[test]
    fn whoever_is_back_already_is_told_nothing() {
        let mut w = World::usual();
        let was = w.wins.clone();
        w.dark(true);
        w.screens(&[alone()]);
        w.dark(false);
        w.wait(1000);
        w.screens(&[big(), low()]);
        // Windows remembers where they were, and takes a moment for it.
        w.now += 200;
        w.wins = was;
        w.wait(60_000);
        assert!(w.puts().is_empty());
    }
    #[test]
    fn the_whole_computer_sleeps() {
        // All screens are gone at once and come one by one, the lower one first.
        for quick in [false, true] {
            let mut w = World::usual();
            let was = w.stands();
            w.dark(true);
            if quick {
                w.dark(false);
            }
            w.screens(&[alone()]);
            w.wait(700);
            w.screens(&[big()]);
            w.wait(700);
            w.dark(false);
            w.screens(&[big(), low()]);
            w.wait(5000);
            // Windows has brought the maximised one home by itself, only what it would go back to is another place now.
            w.set(2, Stand { at: was[1].2.at, ..w.stand(2) });
            assert_eq!(w.stands(), was);
        }
    }
    #[test]
    fn what_happens_in_the_dark_is_undone_even_if_nobody_saw_it() {
        // The computer sleeps. Before anybody looks again a screen is gone and back, and everything is on the other one.
        for looks in [false, true] {
            let mut w = World::usual();
            w.open(4, Stand { minimised: true, ..at(900, 500, 800, 600) });
            w.wait(1000);
            let (was, order) = (w.stands(), w.order());
            w.homes.sleeps();
            w.set(1, at(700, 2200, 900, 500));
            w.set(2, Stand { minimised: true, ..at(750, 2250, 900, 500) });
            w.wins.rotate_left(1);
            if looks {
                w.dark(true);
                w.wait(600_000);
                // Another one is opened, and stays.
                w.open(5, at(800, 2200, 700, 400));
                w.wait(600_000);
                w.dark(false);
            }
            w.wait(5000);
            assert_eq!(w.stands()[..4], was, "{looks}");
            assert_eq!(w.order()[looks as usize..], order, "{looks}");
            assert_eq!(w.wins.iter().find(|w| w.hwnd == 5).map(|w| w.stand.at), looks.then_some([800, 2200, 700, 400]));
            w.wait(60_000);
            assert!(!w.waits());
        }
        // Where windows share a screen they may get other parts of it.
        let mut w = World::usual();
        w.shared = vec!["big"];
        w.dark(true);
        w.set(1, at(0, 0, 1900, 2000));
        w.dark(false);
        w.wait(60_000);
        assert_eq!((w.puts(), w.stand(1)), (vec![], at(0, 0, 1900, 2000)));
    }
    #[test]
    fn windows_that_were_put_aside_to_make_room_are_opened_again() {
        let mut w = World::usual();
        w.open(4, Stand { minimised: true, ..at(900, 500, 800, 600) });
        w.wait(1000);
        let was = w.stands();
        w.dark(true);
        w.screens(&[alone()]);
        for h in [1, 2] {
            w.set(h, Stand { minimised: true, ..w.stand(h) });
        }
        w.wait(60_000);
        w.dark(false);
        w.screens(&[big(), low()]);
        w.wait(5000);
        assert_eq!(w.stands(), was, "but not the one that was put aside before");
    }
    #[test]
    fn a_window_stays_where_the_user_takes_it() {
        let mut w = World::usual();
        let was = w.stands();
        w.screens(&[alone()]);
        assert!(w.homes.busy(w.now), "it may be back any moment");
        w.wait(3500);
        assert!(!w.homes.busy(w.now), "the user goes on with one screen");
        w.wait(600_000);
        // One is dragged, one is put aside, a new one is opened.
        let here = at(1500, 60, 900, 600);
        w.drag(1, here);
        w.set(2, Stand { minimised: true, ..w.stand(2) });
        w.open(4, at(40, 40, 700, 500));
        w.wait(600_000);
        w.screens(&[big(), low()]);
        w.wait(60_000);
        let there = |s: Stand| Stand { at: carry(s.at, alone().area, low().area), ..s };
        assert_eq!((w.stand(1), w.stand(4)), (there(here), there(at(40, 40, 700, 500))));
        assert_eq!(w.stand(2), Stand { minimised: true, ..was[1].2 }, "that one waits on its own screen");
        assert_eq!(w.stand(3), was[2].2);
    }
    #[test]
    fn the_same_right_after_they_are_back() {
        let mut w = World::usual();
        let home = w.stand(3);
        w.screens(&[alone()]);
        w.wait(10_000);
        w.screens(&[big(), low()]);
        w.wait(200);
        // It is not even home yet when the user takes it.
        let here = at(800, 2300, 900, 500);
        w.drag(1, here);
        w.wait(3000);
        w.send(2, at(1000, 2250, 1000, 500));
        w.wait(3000);
        w.set(3, Stand { minimised: true, ..home });
        w.wait(60_000);
        assert_eq!((w.stand(1), w.stand(2)), (here, at(1000, 2250, 1000, 500)));
        assert!(w.stand(3).minimised);
        // That counts from then on.
        let was = w.stands();
        w.dark(true);
        w.screens(&[big()]);
        w.wait(100_000);
        w.dark(false);
        w.screens(&[big(), low()]);
        w.wait(5000);
        assert_eq!(w.stands(), was);
    }
    #[test]
    fn one_that_loads_long_is_brought_back() {
        let mut w = World::usual();
        let was = w.stands();
        w.screens(&[alone()]);
        w.wait(10_000);
        w.screens(&[big(), low()]);
        w.wait(4000);
        w.puts();
        // An app gives its window the place it was told of in between.
        w.set(1, at(800, 2300, 900, 500));
        w.wait(2000);
        assert_eq!((w.stands(), w.puts()), (was, vec![1]));
        w.wait(20_000);
        w.set(1, at(800, 2300, 900, 500));
        w.wait(20_000);
        assert!(w.puts().is_empty(), "later it knows why");
    }
    #[test]
    fn whoever_has_a_mind_of_its_own_may_stay() {
        let mut w = World::usual();
        w.stubborn = vec![1];
        w.screens(&[alone()]);
        w.wait(10_000);
        w.screens(&[big(), low()]);
        w.wait(3000);
        assert!(!w.homes.busy(w.now), "nobody waits for it for long");
        w.wait(60_000);
        let n = w.puts().iter().filter(|h| **h == 1).count();
        assert!((4..=8).contains(&n), "it was told {n} times");
        // One that is on its screen is told less often.
        let mut w = World::usual();
        w.stubborn = vec![1];
        w.screens(&[alone()]);
        w.wait(10_000);
        w.screens(&[big(), low()]);
        w.set(1, at(120, 100, 1600, 1200));
        w.wait(60_000);
        assert_eq!(w.puts().iter().filter(|h| **h == 1).count(), TIMES as usize);
        assert!(!w.waits());
    }
    #[test]
    fn those_on_another_virtual_desktop_go_when_they_are_seen() {
        let mut w = World::usual();
        let was = w.stands();
        w.dark(true);
        w.hidden = w.wins.extract_if(.., |w| w.hwnd == 1).collect();
        w.screens(&[alone()]);
        w.wait(1000);
        w.dark(false);
        w.screens(&[big(), low()]);
        w.wait(3_600_000);
        assert!(!w.homes.busy(w.now), "nobody waits for it");
        w.puts();
        // Windows has moved it as well.
        w.hidden[0] = Win { screen: 1, stand: at(700, 2200, 800, 500), ..w.hidden[0] };
        w.wins.append(&mut w.hidden);
        w.wait(3000);
        assert_eq!((w.stands(), w.puts()), (was, vec![1]));
    }
    #[test]
    fn where_windows_share_a_screen_only_that_counts() {
        let mut w = World::usual();
        w.shared = vec!["big", "low"];
        w.wait(1000);
        w.screens(&[alone()]);
        w.wait(10_000);
        w.puts();
        w.screens(&[big(), low()]);
        // One goes home by itself, and gets another part of the screen there.
        w.set(1, at(1900, 0, 1900, 2100));
        w.wait(60_000);
        assert_eq!(w.puts(), [2]);
        assert_eq!(w.stand(1), at(1900, 0, 1900, 2100));
        // Sent to another screen by the keys while one is gone it stays there, but not if only its part is another one.
        let side = Screen { key: "side".into(), area: [3840, 0, 1000, 1000], scale: 1.0 };
        for (to, stays) in [([700, 2200, 500, 600], false), ([3900, 0, 500, 900], true)] {
            let mut w = World::new(&[big(), low(), side.clone()]);
            w.open(1, at(0, 0, 1900, 2000));
            w.shared = vec!["big", "low", "side"];
            w.wait(1000);
            w.screens(&[low(), side.clone()]);
            w.wait(10_000);
            w.send(1, Stand { at: to, ..w.stand(1) });
            w.wait(10_000);
            w.puts();
            w.screens(&[big(), low(), side.clone()]);
            w.wait(10_000);
            assert_eq!(w.puts().is_empty(), stays, "{to:?}");
        }
    }
    #[test]
    fn a_game_changes_the_resolution() {
        let less = || Screen { area: [0, 0, 1920, 1080], ..big() };
        let mut w = World::usual();
        let was = w.stands();
        // It opens a window, takes the screen, and shows as many pixels as it likes.
        w.open(9, at(1000, 600, 1280, 720));
        w.wait(3000);
        w.set(9, at(0, 0, 3840, 2160));
        (w.front, w.full) = (9, true);
        w.look();
        let low = Screen { area: [0, 1080, 2560, 720], ..low() };
        w.screens(&[less(), low.clone()]);
        w.set(9, at(0, 0, 1920, 1080));
        // Its launcher makes room, and another window lies about under it.
        w.set(2, Stand { minimised: true, ..w.stand(2) });
        w.set(1, at(0, 0, 1500, 1000));
        w.wait(3_600_000);
        assert!(w.puts().is_empty(), "nobody disturbs it");
        // The user looks at something else, so the game puts itself aside.
        (w.full, w.screens) = (false, vec![big(), super::tests::low()]);
        w.set(9, Stand { minimised: true, ..at(0, 0, 1920, 1080) });
        w.set(3, was[2].2);
        w.wait(5000);
        assert_eq!(w.puts(), [1]);
        assert_eq!(w.stand(1), was[0].2);
        assert!(w.stand(2).maximised && w.stand(2).minimised && w.win(2).screen == 0, "whoever has made room may still do so");
        assert_eq!(w.stand(9), Stand { minimised: true, ..at(0, 0, 1920, 1080) });
    }
    #[test]
    fn a_film_is_not_disturbed_but_brought_back_itself() {
        // It fills the big one when the lower one comes back.
        let mut w = World::usual();
        w.open(4, Stand { maximised: true, ..at(900, 2300, 700, 400) });
        w.open(5, Stand { maximised: true, minimised: true, ..at(950, 2350, 700, 400) });
        w.wait(1000);
        let (was, order) = (w.stands(), w.order());
        w.open(9, at(0, 0, 3840, 2160));
        (w.front, w.full) = (9, true);
        w.wait(1000);
        w.screens(&[big()]);
        w.wait(10_000);
        w.screens(&[big(), low()]);
        w.wait(60_000);
        assert_eq!((w.puts(), w.homes.next(w.now)), (vec![5, 3], None), "one that is maximised would come to the front");
        assert!(w.homes.busy(w.now), "so it waits");
        w.full = false;
        w.wins.retain(|w| w.hwnd != 9);
        w.wait(5000);
        assert_eq!((w.puts(), w.stands(), w.order()), (vec![4], was, order));
        assert!(!w.homes.busy(w.now));
        // And here it was on the one that has gone to sleep.
        let mut w = World::usual();
        w.open(9, at(0, 0, 3840, 2160));
        (w.front, w.full) = (9, true);
        w.wait(1000);
        let was = w.stands();
        w.dark(true);
        w.screens(&[alone()]);
        w.set(9, at(0, 0, 2560, 720));
        w.look();
        w.wait(10_000);
        w.dark(false);
        // The big one takes its time, and until then the film fills the other one.
        w.wait(2000);
        w.screens(&[big(), low()]);
        w.wait(5000);
        assert_eq!(w.stands(), was);
    }
    #[test]
    fn the_last_place_counts_while_there_is_no_better_one() {
        // The big one shows everything a little smaller for a while, and goes to sleep like that.
        let less = || Screen { scale: 1.25, ..big() };
        let mut w = World::usual();
        let first = w.stands();
        w.screens(&[less(), low()]);
        w.wait(10_000);
        assert!(w.puts().is_empty(), "nobody has to move for that");
        w.set(1, at(200, 200, 1400, 1000));
        w.wait(10_000);
        let second = w.stands();
        w.dark(true);
        w.screens(&[alone()]);
        w.wait(10_000);
        w.dark(false);
        w.screens(&[less(), low()]);
        w.wait(20_000);
        assert_eq!(w.stands(), second);
        w.screens(&[big(), low()]);
        w.wait(20_000);
        assert_eq!(w.stands(), first);
    }
    #[test]
    fn what_was_there_before_is_not_undone() {
        // Somebody begins to look while the big one sleeps, so nobody knows who belongs there. Windows may know.
        let mut w = World::new(&[alone()]);
        w.open(1, at(26, 26, 1000, 500));
        w.open(3, at(60, 40, 1200, 600));
        w.wait(20_000);
        w.screens(&[big(), low()]);
        let known = at(500, 300, 1600, 1200);
        w.set(1, known);
        w.wait(20_000);
        assert_eq!((w.puts(), w.stand(1), w.stand(3)), (vec![], known, at(700, 2200, 1200, 600)));
        w.dark(true);
        w.screens(&[alone()]);
        w.dark(false);
        w.screens(&[big(), low()]);
        w.wait(20_000);
        assert_eq!(w.stand(1), known, "from now on it is known");
    }
    /// Whatever the screens, Windows and the programs do, in the end everybody is where the user has put them.
    #[test]
    fn nobody_is_lost_whatever_happens() {
        let less = Screen { scale: 1.25, ..big() };
        let side = Screen { key: "side".into(), area: [0, 0, 1000, 1600], scale: 1.0 };
        let kinds = [big(), low(), side, less];
        // The first is in the corner, and the others lie below it and to the right.
        let laid = |on: &[usize]| {
            let mut v: Vec<Screen> = on.iter().map(|i| kinds[*i].clone()).collect();
            let (w, h) = (v[0].area[2], v[0].area[3]);
            for (i, s) in v.iter_mut().enumerate() {
                [s.area[0], s.area[1]] = [[0, 0], [300, h], [w, 40]][i];
            }
            v
        };
        let seed = std::cell::Cell::new(1u64);
        let dice = |n: usize| {
            seed.set(seed.get().wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407));
            (seed.get() >> 33) as usize % n
        };
        let some = |on: &Screen| {
            let [x, y, w, h] = on.area;
            let (wide, high) = (200 + dice(w as usize - 200) as i32, 150 + dice(h as usize - 150) as i32);
            let at = [x + dice((w - wide) as usize + 1) as i32, y + dice((h - high) as usize + 1) as i32, wide, high];
            Stand { at, maximised: dice(4) == 0, minimised: dice(6) == 0 }
        };
        for run in 0..1000 {
            let mut w = World::new(&laid(&[0, 1]));
            // Where the user wants each to be: the screen as it was then, and how it stands there.
            let mut wish: HashMap<isize, (Screen, Stand)> = HashMap::new();
            w.shared = ["big", "low"].into_iter().filter(|_| dice(3) == 0).collect();
            let (mut next, mut changed, mut unseen) = (1, 0, false);
            let mut log = vec![];
            for step in 0..60 {
                let calm = !w.dark && !w.homes.busy(w.now) && w.now > changed + 20_000;
                let i = dice(1 << 20);
                let one = (!w.wins.is_empty()).then(|| w.wins[i % w.wins.len()].hwnd);
                let what = dice(16);
                let to = some(&w.screens[dice(w.screens.len())]);
                let set = laid([&[0, 1][..], &[1], &[0], &[0, 1, 2], &[1, 2], &[2], &[3, 1], &[1, 0], &[3]][i % 9]);
                let fresh = set.iter().any(|s| !w.screens.iter().any(|o| o.same(s)));
                unseen &= w.dark;
                let mut pause = [0, 150, 900, 4000, 30_000, 400_000][dice(6)];
                match (what, one) {
                    (0 | 1, _) if w.wins.len() < 6 => {
                        let on = w.screens[w.on(to.at)].clone();
                        w.open(next, to);
                        wish.insert(next, (on, to));
                        next += 1;
                    }
                    (2, Some(h)) if step % 3 == 0 => {
                        w.wins.retain(|w| w.hwnd != h);
                        wish.remove(&h);
                    }
                    // Taken with the mouse, or sent with the keys once everybody has come to rest.
                    (3, Some(h)) if !w.dark => {
                        w.drag(h, to);
                        wish.insert(h, (w.screens[w.win(h).screen].clone(), to));
                        w.known.remove(&h);
                    }
                    (4, Some(h)) if calm => {
                        let to = Stand { minimised: false, ..to };
                        let away = w.win(h).screen != w.on(to.at);
                        // One that is maximised and stays so has not gone anywhere.
                        let same = w.win(h).stand.maximised && to.maximised;
                        w.send(h, to);
                        if away || !same && !w.win(h).shares {
                            wish.insert(h, (w.screens[w.win(h).screen].clone(), to));
                        }
                        let to_be = wish.get_mut(&h).unwrap();
                        to_be.1.minimised = false;
                        if has(&w.screens, &to_be.0) {
                            to_be.1.maximised = to.maximised;
                        }
                        w.known.remove(&h);
                    }
                    (5 | 6, Some(h)) if calm => {
                        let s = Stand { minimised: !w.stand(h).minimised, ..w.stand(h) };
                        w.set(h, s);
                        wish.get_mut(&h).unwrap().1.minimised = s.minimised;
                        w.known.remove(&h);
                    }
                    (7, _) => w.dark(true),
                    (8 | 9, _) => w.dark(false),
                    (10..=14, _) if set != w.screens && !(fresh && unseen) => {
                        pause = pause.max(w.shove(&set, i) as u64 * 900);
                        changed = w.now;
                        w.look();
                    }
                    // Some are gone for so short a time that nobody sees it. No monitor comes just before that or after it: whoever
                    // is on it then may have been there before anybody looked, and nobody can tell the two apart.
                    (15, _) if w.dark && !fresh && !w.homes.homes.values().any(|h| h.back.is_some_and(|b| b.stayed)) => {
                        unseen = true;
                        let is = w.screens.clone();
                        w.shove(&set, i);
                        w.shove(&is, i + 1);
                    }
                    _ => {}
                }
                log.push((step, what, w.now, w.dark, w.screens.iter().map(|s| format!("{}{}", s.key, s.scale)).collect::<Vec<_>>(), w.wins.clone()));
                // Those who share a screen are told where to go by somebody else, but only if nobody goes home.
                w.look();
                for (n, x) in w.wins.iter_mut().enumerate().filter(|(_, x)| x.shares && !x.stand.minimised && !w.homes.busy(w.now)) {
                    let on = w.screens[x.screen].area;
                    x.stand.at = [on[0] + 10 * n as i32, on[1], 200, 200];
                }
                w.look();
                w.wait(pause);
            }
            for on in [[0, 1, 2], [3, 1, 2]] {
                w.dark(false);
                w.screens(&laid(&on));
                let long = w.now;
                while w.homes.busy(w.now) {
                    w.wait(100);
                    assert!(w.now < long + 12_000, "run {run}: the others wait for too long");
                }
                w.wait(40_000);
                assert!(w.homes.next(w.now).is_none(), "run {run}: it comes to rest");
                for x in &w.wins {
                    let (on, to) = &wish[&x.hwnd];
                    let Some(i) = w.screens.iter().position(|s| s.is(on)) else { continue };
                    let place = x.shares || to.maximised || near(x.stand.at, carry(to.at, on.area, w.screens[i].area));
                    let right = x.screen == i && place && (x.stand.maximised, x.stand.minimised) == (to.maximised, to.minimised);
                    let story = || log.iter().filter_map(|l| Some(format!("{:?} {:?}", (l.0, l.1, l.2, l.3, &l.4), l.5.iter().find(|w| w.hwnd == x.hwnd)?))).collect::<Vec<_>>();
                    assert!(right, "run {run}: {x:?} belongs to {on:?}, {to:?}\n{:#?}", story());
                }
            }
        }
    }
    #[test]
    fn a_screen_without_a_name_is_known_by_its_place() {
        let nameless = |s: Screen| Screen { key: String::new(), ..s };
        let mut w = World::new(&[nameless(big()), nameless(low())]);
        w.open(1, at(100, 100, 1600, 1200));
        w.open(3, at(700, 2200, 1200, 600));
        w.wait(1000);
        let was = w.stands();
        w.dark(true);
        w.screens = vec![nameless(low())];
        w.set(1, at(700, 2200, 900, 500));
        w.set(3, was[1].2);
        w.wait(1000);
        w.dark(false);
        w.screens = vec![nameless(big()), nameless(low())];
        w.set(1, w.stand(1));
        w.set(3, was[1].2);
        w.wait(5000);
        assert_eq!(w.stands(), was);
    }
}
