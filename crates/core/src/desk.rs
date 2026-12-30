//! Which windows were open and where, so that they can be opened again: after a restart of Windows, or as a set of
//! their own.
use crate::Between;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A screen as it was when the windows on it were noted.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    /// Stays the same for one monitor on one socket. Empty when Windows does not say.
    pub key: String,
    /// On the desktop, in pixels: left, top, width, height.
    pub area: [i32; 4],
    pub primary: bool,
}

/// A window and its place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seat {
    /// The app, by the id the bar has for it.
    pub app: String,
    pub title: String,
    /// The document or folder it showed, if that is known.
    pub open: String,
    /// Which of the screens it was on.
    pub screen: usize,
    /// Where it is while it is neither maximised nor minimised, on the desktop.
    pub place: [i32; 4],
    pub maximised: bool,
    /// Whatever it is when it comes back.
    pub minimised: bool,
    /// Nobody wants to be in a game only because Windows was restarted.
    pub game: bool,
}

/// Everything that was open at one time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    /// Seconds since 1970.
    pub at: i64,
    pub screens: Vec<Screen>,
    /// Front to back.
    pub seats: Vec<Seat>,
}
impl Desk {
    /// The same windows in the same places? What they are called changes all the time, and which of them is in front
    /// with every click: neither is worth writing down for its own sake.
    pub fn same(&self, o: &Desk) -> bool {
        let bare = |d: &Desk| {
            let mut v: Vec<_> = d.seats.iter().map(|s| (s.app.clone(), s.open.clone(), s.screen, s.place, s.maximised, s.minimised)).collect();
            v.sort();
            v
        };
        self.screens == o.screens && bare(self) == bare(o)
    }
}

/// How many sessions are kept.
const PAST: usize = 5;
/// A session shorter than this may have been nothing but one restart after another.
const BRIEF: i64 = 15 * 60;

/// What outlives the session of Windows it was noted in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// When the user signed in, which tells one session from the next.
    pub logon: i64,
    /// The session that is running.
    pub now: Desk,
    /// Those before it, the latest first.
    pub past: Vec<Desk>,
    /// The user has said what to do with the latest.
    pub answered: bool,
}
impl Kept {
    /// Whether something has been noted since the user signed in. `logon`: when that was, 0 if nobody knows.
    pub fn begun(&self, logon: i64) -> bool {
        // Two readings of the same moment may differ by a rounding.
        logon != 0 && (logon - self.logon).abs() < 3
    }
    /// Call at the start. `true` when the user has signed in after what has been noted.
    pub fn begin(&mut self, logon: i64) -> bool {
        if logon == 0 || self.begun(logon) {
            return false;
        }
        let mut was = std::mem::take(&mut self.now);
        was.seats.retain(|s| !s.game);
        // An update restarts Windows twice, and nobody was there to answer in between.
        let brief = !self.answered && !self.past.is_empty() && was.at - self.logon < BRIEF;
        self.logon = logon;
        // With everything closed there is nothing new to ask about.
        if !was.seats.is_empty() {
            self.past.insert(usize::from(brief), was);
            self.past.truncate(PAST);
            self.answered = false;
        }
        true
    }
    /// What can be opened again, as long as nobody has decided about it.
    pub fn offer(&self) -> Option<&Desk> {
        self.past.first().filter(|_| !self.answered)
    }
}

/// A set of windows with a name, opened together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Space {
    /// The number it is called by, 1–9.
    pub slot: u8,
    pub name: String,
    pub desk: Desk,
}

/// Which of the screens there are now stands in for one of old.
pub fn stand_in(was: &Screen, are: &[Screen]) -> usize {
    let find = |f: &dyn Fn(&Screen) -> bool| are.iter().position(f);
    find(&|s| !s.key.is_empty() && s.key == was.key)
        .or_else(|| find(&|s| s.area == was.area))
        .or_else(|| find(&|s| s.primary && was.primary))
        .or_else(|| find(&|s| s.area[2..] == was.area[2..]))
        .or_else(|| find(&|s| s.primary))
        .unwrap_or(0)
}
/// Smaller than this no window is of use.
const LEAST: [i32; 2] = [240, 160];
/// The place that belongs to `place` when its screen has moved or changed its size: the same part of it.
pub fn carry(place: [i32; 4], was: [i32; 4], is: [i32; 4]) -> [i32; 4] {
    if was == is || was[2] <= 0 || was[3] <= 0 {
        return place;
    }
    if was[2..] == is[2..] {
        // Whatever stood out over its edges still does: with their invisible borders most windows do.
        return [place[0] + is[0] - was[0], place[1] + is[1] - was[1], place[2], place[3]];
    }
    let mut out = [0; 4];
    for i in 0..2 {
        let k = is[i + 2] as f32 / was[i + 2] as f32;
        let size = ((place[i + 2] as f32 * k).round() as i32).max(LEAST[i]).min(is[i + 2]);
        let at = is[i] + ((place[i] - was[i]) as f32 * k).round() as i32;
        // Nothing may end up where nobody can get hold of it.
        out[i] = at.between(is[i], is[i] + is[i + 2] - size);
        out[i + 2] = size;
    }
    out
}
/// A place on this screen for a window whose middle would be on another one.
fn onto(place: [i32; 4], screen: [i32; 4]) -> [i32; 4] {
    let middle = |i: usize| place[i] + place[i + 2] / 2 - screen[i];
    if [0, 1].iter().all(|i| (0..screen[i + 2]).contains(&middle(*i))) {
        return place;
    }
    let size = [0, 1].map(|i| place[i + 2].min(screen[i + 2]));
    let at = [0, 1].map(|i| place[i].between(screen[i], screen[i] + screen[i + 2] - size[i]));
    [at[0], at[1], size[0], size[1]]
}
/// Where a window belongs on the screens there are now: which one, and its place on the desktop.
pub fn place(seat: &Seat, was: &[Screen], are: &[Screen]) -> Option<(usize, [i32; 4])> {
    let old = was.get(seat.screen)?;
    // One that was maximised or minimised may go back to a place on another screen, and Windows would take it there.
    let at = if seat.maximised || seat.minimised { onto(seat.place, old.area) } else { seat.place };
    let i = stand_in(old, are);
    Some((i, carry(at, old.area, are.get(i)?.area)))
}

/// The file name of a program without its extension, in small letters.
fn stem(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase();
    name.strip_suffix(".exe").map(str::to_string).unwrap_or(name)
}
/// Whether starting it with nothing else said gives a window like the one it had. `id` is a path when the program is in
/// no list of apps.
pub fn starts_again(id: &str) -> bool {
    if !id.contains(":\\") {
        return !id.is_empty();
    }
    // These only run something for somebody else.
    const HOSTS: [&str; 14] = ["rundll32", "msiexec", "mmc", "dllhost", "conhost", "java", "javaw", "python", "pythonw", "wscript", "cscript", "mshta", "node", "applicationframehost"];
    let (p, name) = (id.to_lowercase(), stem(id));
    // Nobody wants to install anything a second time.
    let installs = ["setup", "install", "unins", "update"].iter().any(|w| name.contains(w));
    !p.contains(r"\temp\") && !installs && !HOSTS.contains(&name.as_str())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    /// Opens the pages it had when it is asked to.
    Chromium,
    /// Does so only if that is in its own settings.
    Other,
}
/// Started again a browser gives one window more, but none of the pages. So it is started once, and what comes, comes.
pub fn browser(program: &str) -> Option<Browser> {
    match stem(program).as_str() {
        "chrome" | "msedge" | "brave" | "vivaldi" | "chromium" | "opera" => Some(Browser::Chromium),
        "firefox" | "librewolf" | "waterfox" | "floorp" | "zen" => Some(Browser::Other),
        _ => None,
    }
}
/// With this a browser on the base of Chromium opens the pages it had.
pub const PAGES_AGAIN: &str = "--restore-last-session";
/// A window for which the user asked to leave no traces.
pub fn private(title: &str) -> bool {
    let t = title.to_lowercase();
    ["inprivate", "incognito", "navigation privée", "private browsing", "inkognito", "privates fenster"].iter().any(|w| t.contains(w))
}

/// The document a window shows, going by its title. `recent` are names and paths of files used lately, newest first.
pub fn document(title: &str, recent: &[(String, String)]) -> Option<String> {
    let t = title.trim_start_matches(['*', '●', '•', ' ']);
    // The name comes first and the program last. With more in between it is a project, which opens its files itself.
    let parts: Vec<&str> = t.split(" - ").flat_map(|p| p.split(" – ")).flat_map(|p| p.split(" — ")).collect();
    if parts.len() > 2 {
        return None;
    }
    let name = parts[0].trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    let whole = recent.iter().find(|r| r.0.to_lowercase() == name);
    let same = || {
        // Without its extension only if there is no doubt which one is meant.
        let mut v = recent.iter().filter(|r| r.0.to_lowercase().rsplit_once('.').is_some_and(|(s, _)| s == name));
        let first = v.next()?;
        v.all(|r| r.1.eq_ignore_ascii_case(&first.1)).then_some(first)
    };
    // A program that shows no document is called by its own name, and so may a file be.
    whole.or_else(|| same().filter(|_| parts.len() == 2)).map(|r| r.1.clone())
}
/// The folder an Explorer window shows. `tabs` are the names and paths of what is open in it.
pub fn folder(title: &str, tabs: &[(String, String)]) -> Option<String> {
    let t = title.to_lowercase();
    let shown = tabs.iter().filter(|f| !f.0.is_empty() && t.starts_with(&f.0.to_lowercase())).max_by_key(|f| f.0.len());
    shown.or(tabs.first()).map(|f| f.1.clone()).filter(|p| !p.is_empty())
}

/// A window that is open now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Open {
    pub hwnd: isize,
    pub app: String,
    pub title: String,
    pub place: [i32; 4],
    /// Which of the screens it is on. Nothing when that is not to change now, because it covers all of it.
    pub screen: Option<usize>,
    /// Nobody can make it bigger or smaller.
    pub fixed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Start the app of this seat, or open what it showed.
    Start(usize),
    /// This window has this seat.
    Place(usize, isize),
    /// All that will come has come. The first belongs in front.
    Stack(Vec<isize>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Waiting,
    Started(u64),
    There {
        hwnd: isize,
        /// When it came, or the screens became others.
        since: u64,
        /// It may be no more than what its app shows while it loads. The window itself takes its place then.
        picture: bool,
        /// When it was told last where it belongs, and how often since it has settled.
        told: u64,
        again: u32,
        settled: bool,
        /// It has been on its screen.
        arrived: bool,
        /// When it has moved since while the user held the key for that.
        keyed: Option<u64>,
        /// The user has moved it since, and there it stays.
        by_hand: bool,
    },
    /// Nothing came. If it still does, the seat is free.
    Missing,
}

#[derive(Clone, Debug)]
struct Wanted {
    seat: Seat,
    /// Start this app only once, however many windows it had.
    once: bool,
    stage: Stage,
}

/// Opens what was open. It touches nothing itself: it is told what time it is and which windows and screens there are,
/// and says what to do next. All times are in milliseconds.
#[derive(Clone, Debug)]
pub struct Resume {
    /// Front to back.
    wanted: Vec<Wanted>,
    /// The screens they were on, and those there were at the last look.
    was: Vec<Screen>,
    are: Vec<Screen>,
    /// When each window was seen first.
    seen: HashMap<isize, u64>,
    began: Option<u64>,
    started: Option<u64>,
    held: bool,
    over: bool,
}

/// So many apps start at the same time.
const AT_ONCE: usize = 3;
/// Between one start and the next.
const GAP: u64 = 350;
/// An app that takes longer than this no longer holds up the others.
const PATIENCE: u64 = 4000;
/// After this nobody waits for it any more.
const GIVE_UP: u64 = 20_000;
/// Many apps bring back all their windows by themselves. This is how long they may take for the next one.
const MORE: u64 = 2500;
/// For so long an app may still be loading. A window that goes again was only a picture, and one that goes to another screen
/// did so by itself.
const LOADS: u64 = 15_000;
/// Some apps move their window once more after they have shown it.
const SETTLE: u64 = 900;
/// On its way to another screen a window may stop more than once, and the next look at it may be a second away.
const KEYED: u64 = 1500;
/// When it is not clear which window this is, its title may still change.
const NAME: u64 = 1200;
/// Windows that come later than this were opened by the user.
const LISTEN: u64 = 90_000;

impl Resume {
    /// `seats` front to back, with `once` for apps that are not to be started a second time; `was` are the screens of then.
    pub fn new(seats: Vec<(Seat, bool)>, was: Vec<Screen>) -> Resume {
        let wanted = seats.into_iter().map(|(seat, once)| Wanted { seat, once, stage: Stage::Waiting }).collect();
        Resume { wanted, was, are: vec![], seen: HashMap::new(), began: None, started: None, held: false, over: false }
    }
    pub fn seat(&self, i: usize) -> &Seat {
        &self.wanted[i].seat
    }
    /// Where that is on the screens there are now.
    pub fn place(&self, i: usize, are: &[Screen]) -> Option<(usize, [i32; 4])> {
        place(self.seat(i), &self.was, are)
    }
    pub fn len(&self) -> usize {
        self.wanted.len()
    }
    pub fn is_empty(&self) -> bool {
        self.wanted.is_empty()
    }
    /// The windows that have a seat, front to back.
    pub fn windows(&self) -> Vec<isize> {
        self.wanted.iter().filter_map(|w| if let Stage::There { hwnd, .. } = w.stage { Some(hwnd) } else { None }).collect()
    }
    /// How many are back.
    pub fn back(&self) -> usize {
        self.windows().len()
    }
    /// Is it back? `None` while that is open.
    pub fn is_back(&self, i: usize) -> Option<bool> {
        match self.wanted.get(i)?.stage {
            Stage::There { .. } => Some(true),
            Stage::Missing => Some(false),
            Stage::Waiting | Stage::Started(_) => None,
        }
    }
    /// Nothing more is started.
    pub fn over(&self) -> bool {
        self.over
    }
    /// Nor is anything put in its place any more. That all are back is not enough: it may be a picture that sits there, or
    /// a window that still goes elsewhere.
    pub fn done(&self, now: u64) -> bool {
        let late = self.began.is_some_and(|b| now - b > LISTEN);
        let rests = |w: &Wanted| match w.stage {
            Stage::There { since, picture, .. } => now - since >= LOADS && (late || !picture),
            _ => late,
        };
        self.over && self.wanted.iter().all(rests)
    }
    /// The user has taken hold of this window, so it stays wherever they leave it.
    pub fn by_hand(&mut self, h: isize) {
        for w in &mut self.wanted {
            if let Stage::There { hwnd, settled, by_hand, .. } = &mut w.stage {
                if *hwnd == h {
                    (*settled, *by_hand) = (true, true);
                }
            }
        }
    }
    /// This window moves while the user holds the key that windows are moved with. If it is on another screen soon, they have sent it there.
    pub fn by_keys(&mut self, h: isize, now: u64) {
        for w in &mut self.wanted {
            if let Stage::There { hwnd, arrived: true, keyed, .. } = &mut w.stage {
                if *hwnd == h {
                    *keyed = Some(now);
                }
            }
        }
    }
    /// Windows is still starting programs by itself, and may come to one of these. Until it has done with that what is there only finds
    /// its place, and nothing is started that would be there twice then.
    pub fn hold(&mut self, on: bool) {
        self.held = on;
    }
    /// Start nothing more. What is on its way still finds its place.
    pub fn stop(&mut self) {
        for w in &mut self.wanted {
            if w.stage == Stage::Waiting {
                w.stage = Stage::Missing;
            }
        }
    }

    /// `are` are the screens there are now.
    pub fn step(&mut self, now: u64, open: &[Open], are: &[Screen]) -> Vec<Step> {
        let began = *self.began.get_or_insert(now);
        let mut out = vec![];
        let others = self.are != are;
        if others {
            self.are = are.to_vec();
        }
        for w in &mut self.wanted {
            if let Stage::There { hwnd, since, picture, again, arrived, by_hand, .. } = &mut w.stage {
                if !open.iter().any(|o| o.hwnd == *hwnd) {
                    // What comes next has its seat, unless it was the user who closed it.
                    if !*by_hand && (*picture || now - *since < LOADS) {
                        w.stage = Stage::Started(now);
                    }
                } else if others {
                    // The one it belongs on may have come only now.
                    (*since, *again, *arrived) = (now, 0, false);
                }
            }
        }
        self.seen.retain(|h, _| open.iter().any(|o| o.hwnd == *h));
        for o in open {
            self.seen.entry(o.hwnd).or_insert(now);
        }
        self.seat_all(now, began, open, &mut out);
        for i in 0..self.wanted.len() {
            let home = self.place(i, are).map(|p| p.0);
            let w = &mut self.wanted[i];
            match &mut w.stage {
                Stage::There { hwnd, since, told, again, settled, arrived, keyed, by_hand, .. } => {
                    let at = open.iter().find(|o| o.hwnd == *hwnd).and_then(|o| o.screen);
                    let astray = at.zip(home).is_some_and(|(at, home)| at != home);
                    *by_hand |= astray && keyed.is_some_and(|t| now - t < KEYED);
                    *arrived |= at.is_some() && at == home;
                    if *by_hand {
                        *settled = true;
                    } else if now - *told >= SETTLE << *again && (!*settled || astray && now - *since < LOADS) {
                        // One that knows better is told less and less often.
                        *again += u32::from(*settled);
                        (*settled, *told) = (true, now);
                        out.push(Step::Place(i, *hwnd));
                    }
                }
                Stage::Started(at) if now - *at >= GIVE_UP => w.stage = Stage::Missing,
                _ => {}
            }
        }
        if let Some(i) = self.next(now) {
            self.wanted[i].stage = Stage::Started(now);
            self.started = Some(now);
            out.push(Step::Start(i));
        }
        let settled = |w: &Wanted| matches!(w.stage, Stage::There { settled: true, .. } | Stage::Missing);
        if !self.over && self.wanted.iter().all(settled) {
            self.over = true;
            out.push(Step::Stack(self.windows()));
        }
        out
    }

    /// Give the windows that have none a seat.
    fn seat_all(&mut self, now: u64, began: u64, open: &[Open], out: &mut Vec<Step>) {
        // The one that fits best first, so that it is not left with what another one takes.
        loop {
            let mut best: Option<(u32, usize, &Open)> = None;
            for o in open {
                if self.wanted.iter().any(|w| matches!(w.stage, Stage::There { hwnd, .. } if hwnd == o.hwnd)) {
                    continue;
                }
                let fits = |warm: bool| -> Vec<(u32, usize)> {
                    let free = |w: &Wanted| match w.stage {
                        Stage::There { picture, .. } => warm && picture,
                        _ => !warm,
                    };
                    self.wanted.iter().enumerate().filter(|(_, w)| free(w)).filter_map(|(i, w)| Some((fit(w, o)?, i))).collect()
                };
                let mut free = fits(false);
                if free.is_empty() && !o.fixed {
                    // The picture was there first, but it only keeps the seat warm.
                    free = fits(true);
                }
                // Among several of the same app the title decides, once there is one.
                let clear = free.len() == 1 || self.seen[&o.hwnd] == began || now - self.seen[&o.hwnd] >= NAME;
                let Some((score, i)) = free.into_iter().max_by_key(|f| f.0) else { continue };
                if (clear || score >= SURE) && best.is_none_or(|b| score > b.0) {
                    best = Some((score, i, o));
                }
            }
            let Some((_, i, o)) = best else { return };
            let w = &mut self.wanted[i];
            // One that is as big as the one it had will be that one.
            let picture = o.fixed && (2..4).any(|i| (w.seat.place[i] - o.place[i]).abs() > 8);
            w.stage = Stage::There { hwnd: o.hwnd, since: now, picture, told: now, again: 0, settled: false, arrived: false, keyed: None, by_hand: false };
            out.push(Step::Place(i, o.hwnd));
        }
    }

    /// What to start now.
    fn next(&mut self, now: u64) -> Option<usize> {
        let busy = self.wanted.iter().filter(|w| matches!(w.stage, Stage::Started(at) if now - at < PATIENCE)).count();
        if self.held || busy >= AT_ONCE || self.started.is_some_and(|t| now - t < GAP) {
            return None;
        }
        // From the back to the front, the way they lay on each other.
        for i in (0..self.wanted.len()).rev() {
            let w = &self.wanted[i];
            if w.stage != Stage::Waiting {
                continue;
            }
            if !w.seat.open.is_empty() && !w.once {
                return Some(i);
            }
            let others = || self.wanted.iter().enumerate().filter(|(j, o)| *j != i && o.seat.app.eq_ignore_ascii_case(&w.seat.app)).map(|(_, o)| o);
            // Its other window comes first: more may come with it.
            let coming = others().any(|o| matches!(o.stage, Stage::Started(_)) || matches!(o.stage, Stage::There { since, .. } if now - since < MORE));
            if coming {
                continue;
            }
            let ran = others().any(|o| o.stage != Stage::Waiting);
            if w.once && ran {
                self.wanted[i].stage = Stage::Missing;
                continue;
            }
            return Some(i);
        }
        None
    }
}

/// From here on there is no doubt that a window and a seat belong together.
const SURE: u32 = 100;
/// How well a window fits a seat, `None` if not at all.
fn fit(w: &Wanted, o: &Open) -> Option<u32> {
    let (same_app, started) = (w.seat.app.eq_ignore_ascii_case(&o.app), matches!(w.stage, Stage::Started(_)));
    let shows = !w.seat.open.is_empty() && {
        let name = w.seat.open.trim_end_matches('\\').rsplit('\\').next().unwrap_or_default().to_lowercase();
        let name = name.rsplit_once('.').map_or(name.as_str(), |n| n.0);
        !name.is_empty() && o.title.to_lowercase().contains(name)
    };
    // A document may meanwhile belong to another program.
    if !same_app && !(started && shows) {
        return None;
    }
    let near = (0..4).all(|i| (w.seat.place[i] - o.place[i]).abs() <= 8);
    let titled = !w.seat.title.is_empty() && w.seat.title == o.title;
    Some(if titled { 2 * SURE } else { 0 } + if shows { SURE } else { 0 } + if near { SURE / 2 } else { 0 } + if started { 1 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    const UHD: [i32; 4] = [0, 0, 3840, 2160];
    fn screen(key: &str, area: [i32; 4], primary: bool) -> Screen {
        Screen { key: key.into(), area, primary }
    }
    fn seat(app: &str, title: &str, x: i32) -> Seat {
        Seat { app: app.into(), title: title.into(), place: [x, 0, 800, 600], ..Default::default() }
    }
    /// The big one, and another one below it.
    fn two() -> Vec<Screen> {
        vec![screen("a", UHD, true), screen("b", [640, 2160, 2560, 720], false)]
    }
    fn desk(at: i64, apps: &[&str]) -> Desk {
        Desk { at, screens: vec![screen("a", UHD, true)], seats: apps.iter().map(|a| seat(a, "", 0)).collect() }
    }

    #[test]
    fn only_what_moves_is_worth_noting() {
        let a = desk(1, &["one", "two"]);
        let mut b = desk(2, &["two", "one"]);
        b.seats[0].title = "another page".into();
        assert!(a.same(&b), "time, title and order do not count");
        b.seats[1].place[0] = 40;
        assert!(!a.same(&b));
        assert!(!a.same(&desk(1, &["one"])));
        let mut c = a.clone();
        c.screens[0].area[2] = 2560;
        assert!(!a.same(&c));
    }

    #[test]
    fn a_new_session_offers_the_one_before() {
        let mut k = Kept::default();
        assert!(!k.begun(1000) && k.begin(1000) && k.begun(1000), "the first of all");
        assert_eq!(k.offer(), None);
        k.now = desk(9000, &["mail", "code"]);
        assert!(!k.begin(1001), "we were only started again");
        assert_eq!(k.now.seats.len(), 2);
        assert!(!k.begin(0) && !k.begun(0) && !Kept::default().begun(0), "Windows does not say");
        assert!(k.begin(100_000));
        assert_eq!(k.offer().map(|d| d.seats.len()), Some(2));
        assert!(k.now.seats.is_empty());
        k.answered = true;
        assert_eq!(k.offer(), None);
        assert_eq!(k.past.len(), 1, "but it is still there");
    }
    #[test]
    fn an_update_that_restarts_twice_keeps_the_offer() {
        let mut k = Kept::default();
        k.begin(1000);
        k.now = desk(30_000, &["mail", "code", "music"]);
        k.begin(40_000);
        k.now = desk(40_060, &["chat"]);
        k.begin(40_300);
        assert_eq!(k.offer().unwrap().seats.len(), 3);
        assert_eq!(k.past[1].seats[0].app, "chat");
        // A day without an answer is an answer.
        k.now = desk(70_000, &["mail"]);
        k.begin(90_000);
        assert_eq!(k.offer().unwrap().seats[0].app, "mail");
        // So is a short session after the question has been settled.
        k.answered = true;
        k.now = desk(90_060, &["code"]);
        k.begin(91_000);
        assert_eq!(k.offer().unwrap().seats[0].app, "code");
    }
    #[test]
    fn a_session_without_windows_leaves_the_one_before() {
        let mut k = Kept::default();
        k.begin(1000);
        k.now = desk(30_000, &["mail"]);
        k.begin(40_000);
        k.now = desk(80_000, &[]);
        k.begin(90_000);
        assert_eq!(k.offer().unwrap().seats[0].app, "mail");
        // But not when that has been settled, and everything was closed on purpose since.
        k.answered = true;
        k.now = desk(95_000, &[]);
        k.begin(100_000);
        assert_eq!(k.offer(), None);
    }
    #[test]
    fn a_game_does_not_come_back_by_itself() {
        let mut k = Kept::default();
        k.begin(1000);
        k.now = desk(30_000, &["mail", "game"]);
        k.now.seats[1].game = true;
        k.begin(40_000);
        assert_eq!(k.offer().unwrap().seats.iter().map(|s| s.app.as_str()).collect::<Vec<_>>(), ["mail"]);
        for i in 2..12 {
            k.now = desk(i * 100_000 + 50_000, &["x"]);
            k.begin((i + 1) * 100_000);
        }
        assert_eq!(k.past.len(), PAST);
    }
    #[test]
    fn what_was_kept_can_be_read_again() {
        let mut k = Kept { logon: 5, now: desk(7, &["mail"]), past: vec![desk(3, &["code"])], answered: true };
        k.now.seats[0].minimised = true;
        let text = serde_json::to_string(&k).unwrap();
        assert_eq!(serde_json::from_str::<Kept>(&text).unwrap(), k);
        assert_eq!(serde_json::from_str::<Kept>("{}").unwrap(), Kept::default());
    }

    #[test]
    fn a_screen_is_known_by_its_name_first() {
        let was = [screen("tv", [0, 0, 1920, 1080], true), screen("desk", [1920, 0, 2560, 1440], false)];
        let swapped = [screen("desk", [0, 0, 2560, 1440], true), screen("tv", [2560, 0, 1920, 1080], false)];
        assert_eq!(stand_in(&was[0], &swapped), 1);
        assert_eq!(stand_in(&was[1], &swapped), 0);
        let other = [screen("", [0, 0, 1920, 1080], false), screen("x", [1920, 0, 2560, 1440], true)];
        assert_eq!(stand_in(&was[0], &other), 0, "the same place");
        let laptop = [screen("panel", [0, 0, 2880, 1800], true)];
        assert_eq!(stand_in(&was[1], &laptop), 0);
        assert_eq!(stand_in(&was[1], &[]), 0);
    }
    #[test]
    fn places_follow_their_screen() {
        let below = [640, 2160, 2560, 720];
        assert_eq!(carry([700, 2200, 900, 500], below, below), [700, 2200, 900, 500]);
        assert_eq!(carry([-20, 10, 900, 500], UHD, UHD), [-20, 10, 900, 500], "where the user had it");
        assert_eq!(carry([700, 2200, 900, 500], below, [0, 1440, 2560, 720]), [60, 1480, 900, 500], "it only moved");
        assert_eq!(carry([1920, 0, 1920, 2160], UHD, [0, 0, 2560, 1440]), [1280, 0, 1280, 1440], "half stays half");
        let small = carry([3600, 2000, 400, 300], UHD, [0, 0, 1280, 720]);
        assert_eq!(small, [1040, 560, 240, 160]);
        assert_eq!(carry([0, 0, 5000, 3000], UHD, [0, 0, 1280, 720]), [0, 0, 1280, 720]);
    }
    #[test]
    fn a_window_of_a_screen_that_is_gone_comes_to_the_one_that_is_left() {
        let was = two();
        let s = Seat { screen: 1, place: [640, 2160, 1280, 720], ..Default::default() };
        assert_eq!(place(&s, &was, &was[..1]), Some((0, [0, 0, 1920, 2160])));
        assert_eq!(place(&s, &was, &was), Some((1, [640, 2160, 1280, 720])));
        assert_eq!(place(&s, &was, &[]), None);
        assert_eq!(place(&Seat { screen: 7, ..Default::default() }, &was, &was), None);
    }
    #[test]
    fn what_fills_a_screen_comes_back_to_the_one_it_filled() {
        let was = two();
        // It was maximised there with its common place still on the screen above.
        let s = Seat { screen: 1, place: [100, 100, 900, 800], ..Default::default() };
        assert_eq!(place(&Seat { maximised: true, ..s.clone() }, &was, &was), Some((1, [640, 2160, 900, 720])));
        assert_eq!(place(&Seat { minimised: true, ..s.clone() }, &was, &was), Some((1, [640, 2160, 900, 720])));
        assert_eq!(place(&s, &was, &was), Some((1, s.place)), "nobody has to help a common one");
        let there = Seat { maximised: true, place: [600, 2150, 2000, 700], ..s };
        assert_eq!(place(&there, &was, &was), Some((1, there.place)), "most of it is there already");
    }

    #[test]
    fn installers_and_helpers_are_not_started_again() {
        assert!(starts_again("Chrome"));
        assert!(starts_again(r"C:\Program Files\Tool\tool.exe"));
        assert!(starts_again(r"C:\Windows\System32\cmd.exe"));
        assert!(!starts_again(""));
        assert!(!starts_again(r"C:\Users\me\AppData\Local\Temp\7z1\app.exe"));
        assert!(!starts_again(r"C:\Users\me\Downloads\VLC-setup-3.0.exe"));
        assert!(!starts_again(r"C:\Windows\System32\msiexec.exe"));
        assert!(!starts_again(r"C:\Program Files\Java\bin\javaw.exe"));
    }
    #[test]
    fn browsers_are_known() {
        assert_eq!(browser(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), Some(Browser::Chromium));
        assert_eq!(browser(r"C:\Program Files (x86)\Microsoft\Edge\Application\MSEDGE.EXE"), Some(Browser::Chromium));
        assert_eq!(browser(r"C:\Program Files\Mozilla Firefox\firefox.exe"), Some(Browser::Other));
        assert_eq!(browser(r"C:\Windows\explorer.exe"), None);
        assert!(private("Nouvel onglet - [InPrivate] - Microsoft Edge"));
        assert!(private("Mozilla Firefox (Navigation privée)"));
        assert!(!private("Privé.docx - Word"));
    }
    #[test]
    fn a_title_tells_the_document() {
        let recent: Vec<(String, String)> = [
            ("Rapport.docx", r"C:\d\Rapport.docx"),
            ("Devis.xlsx", r"C:\d\Devis.xlsx"),
            ("Plan.docx", r"C:\d\Plan.docx"),
            ("Plan.pdf", r"C:\d\Plan.pdf"),
            ("main.rs", r"C:\p\main.rs"),
            ("Word.txt", r"C:\d\Word.txt"),
        ]
        .map(|(a, b)| (a.into(), b.into()))
        .into();
        let of = |t: &str| document(t, &recent);
        assert_eq!(of("Rapport.docx - Word").as_deref(), Some(r"C:\d\Rapport.docx"));
        assert_eq!(of("rapport - Word").as_deref(), Some(r"C:\d\Rapport.docx"), "Windows hides extensions");
        assert_eq!(of("*Devis.xlsx – Excel").as_deref(), Some(r"C:\d\Devis.xlsx"));
        assert_eq!(of("Plan - Word"), None, "which one?");
        assert_eq!(of("Plan.pdf - Adobe Acrobat").as_deref(), Some(r"C:\d\Plan.pdf"));
        assert_eq!(of("main.rs - sheer - Visual Studio Code"), None, "a project");
        assert_eq!(of("Word"), None, "the program itself");
        assert_eq!(of("Boîte de réception - Outlook"), None);
        assert_eq!(of(""), None);
    }
    #[test]
    fn an_explorer_window_shows_the_folder_it_is_named_after() {
        let tabs: Vec<(String, String)> = [("Documents", r"C:\Users\me\Documents"), ("Doc", r"D:\Doc"), ("Ce PC", "")].map(|(a, b)| (a.into(), b.into())).into();
        assert_eq!(folder("Documents et 2 onglets supplémentaires - Explorateur de fichiers", &tabs).as_deref(), Some(r"C:\Users\me\Documents"));
        assert_eq!(folder("Doc - Explorateur de fichiers", &tabs).as_deref(), Some(r"D:\Doc"));
        assert_eq!(folder("Ce PC - Explorateur de fichiers", &tabs), None, "has no path");
        assert_eq!(folder("Ce PC", &[]), None);
    }

    /// What an app shows while it loads.
    const LOADING: &str = "Loading";
    /// A little Windows: apps that take their time to show a window, and always do so on the first screen.
    struct World {
        now: u64,
        r: Resume,
        are: Vec<Screen>,
        /// The user holds the key that windows are moved with.
        keys: bool,
        /// How often somebody looks.
        looks: u64,
        open: Vec<Open>,
        /// What appears when: time, window.
        coming: Vec<(u64, Open)>,
        /// When an app takes its window to which screen by itself.
        wander: Vec<(u64, isize, usize)>,
        /// What an app does when it is started for the nth time: windows with their delay.
        apps: HashMap<&'static str, Vec<Vec<(u64, &'static str)>>>,
        starts: Vec<(u64, String)>,
        placed: Vec<(usize, isize)>,
        stack: Option<Vec<isize>>,
        hwnd: isize,
    }
    impl World {
        fn new(seats: Vec<(Seat, bool)>) -> World {
            World {
                now: 5000,
                r: Resume::new(seats, two()),
                are: two(),
                keys: false,
                looks: 50,
                open: vec![],
                coming: vec![],
                wander: vec![],
                apps: HashMap::new(),
                starts: vec![],
                placed: vec![],
                stack: None,
                hwnd: 100,
            }
        }
        fn app(mut self, name: &'static str, runs: &[&[(u64, &'static str)]]) -> World {
            self.apps.insert(name, runs.iter().map(|r| r.to_vec()).collect());
            self
        }
        fn opened(mut self, app: &str, title: &str) -> World {
            self.show(app, title);
            self
        }
        fn window(&mut self, app: &str, title: &str) -> Open {
            self.hwnd += 1;
            Open { hwnd: self.hwnd, app: app.into(), title: title.into(), place: [9, 9, 9, 9], screen: Some(0), fixed: title == LOADING }
        }
        fn show(&mut self, app: &str, title: &str) -> isize {
            let w = self.window(app, title);
            self.open.push(w);
            self.hwnd
        }
        fn close(&mut self, title: &str) {
            self.open.retain(|o| o.title != title);
        }
        fn at(&mut self, h: isize) -> &mut Open {
            self.open.iter_mut().find(|o| o.hwnd == h).unwrap()
        }
        /// On which screen each window is.
        fn on(&self) -> Vec<(&str, usize)> {
            self.open.iter().map(|o| (o.title.as_str(), o.screen.unwrap())).collect()
        }
        fn run(&mut self, ms: u64) {
            let end = self.now + ms;
            while self.now < end {
                self.now += 50;
                let now = self.now;
                let (due, later) = std::mem::take(&mut self.coming).into_iter().partition(|c| c.0 <= now);
                self.coming = later;
                self.open.extend(Vec::<(u64, Open)>::into_iter(due).map(|c| c.1));
                for (_, h, screen) in self.wander.extract_if(.., |m| m.0 <= now).collect::<Vec<_>>() {
                    self.at(h).screen = Some(screen);
                    self.moved(h);
                }
                if self.r.done(now) || !now.is_multiple_of(self.looks) {
                    // Nobody asks any more, or not now.
                    continue;
                }
                for s in self.r.step(self.now, &self.open, &self.are) {
                    match s {
                        Step::Start(i) => {
                            let app = self.r.seat(i).app.clone();
                            let nth = self.starts.iter().filter(|s| s.1 == app).count();
                            self.starts.push((self.now, app.clone()));
                            for (delay, title) in self.apps.get(app.as_str()).and_then(|r| r.get(nth)).cloned().unwrap_or_default() {
                                let w = self.window(&app, title);
                                self.coming.push((self.now + delay, w));
                            }
                        }
                        Step::Place(i, h) => {
                            self.placed.push((i, h));
                            let (screen, place) = self.r.place(i, &self.are).unwrap();
                            (self.at(h).screen, self.at(h).place) = (Some(screen), place);
                            self.moved(h);
                        }
                        Step::Stack(v) => {
                            assert!(self.stack.is_none(), "only once");
                            self.stack = Some(v);
                        }
                    }
                }
            }
        }
        /// Windows says so whoever has moved it.
        fn moved(&mut self, h: isize) {
            if self.keys {
                self.r.by_keys(h, self.now);
            }
        }
        fn title(&self, h: isize) -> &str {
            self.open.iter().find(|o| o.hwnd == h).map_or("", |o| &o.title)
        }
        /// The titles of the windows on the seats.
        fn seated(&self) -> Vec<String> {
            self.r
                .wanted
                .iter()
                .map(|w| match w.stage {
                    Stage::There { hwnd, .. } => self.title(hwnd).to_string(),
                    s => format!("{s:?}"),
                })
                .collect()
        }
    }

    #[test]
    fn everything_comes_back_from_the_back_to_the_front() {
        let mut w = World::new(vec![(seat("code", "a", 0), false), (seat("mail", "b", 1), false), (seat("music", "c", 2), false)])
            .app("code", &[&[(900, "a")]])
            .app("mail", &[&[(300, "b")]])
            .app("music", &[&[(2000, "c")]]);
        w.run(10_000);
        assert_eq!(w.starts.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["music", "mail", "code"]);
        assert!(w.starts.windows(2).all(|p| p[1].0 - p[0].0 >= GAP));
        assert_eq!(w.seated(), ["a", "b", "c"]);
        assert!(w.r.over() && w.r.back() == 3);
        assert_eq!(w.stack.clone().unwrap().iter().map(|h| w.title(*h)).collect::<Vec<_>>(), ["a", "b", "c"]);
        for i in 0..3 {
            assert_eq!(w.placed.iter().filter(|p| p.0 == i).count(), 2, "once more after it has settled");
        }
        assert!(!w.r.done(w.now), "somebody may still be loading");
        w.run(LOADS);
        assert!(w.r.done(w.now));
        assert_eq!(w.placed.len(), 6, "and all stay where they are");
    }
    #[test]
    fn what_is_open_already_only_moves() {
        let mut w = World::new(vec![(seat("code", "project", 0), false), (seat("mail", "Inbox", 1), false)]).opened("Mail", "Inbox (3)").opened("other", "x").app("code", &[&[(100, "project")]]);
        w.run(3000);
        assert_eq!(w.starts.len(), 1);
        assert_eq!(w.seated(), ["project", "Inbox (3)"]);
        assert_eq!(w.stack.as_ref().map(Vec::len), Some(2));
    }
    #[test]
    fn an_app_that_brings_back_all_its_windows_is_started_once() {
        let two = vec![(seat("code", "one - Code", 0), false), (seat("code", "two - Code", 500), false)];
        let mut w = World::new(two).app("code", &[&[(600, "one - Code"), (1800, "two - Code")]]);
        w.run(12_000);
        assert_eq!(w.starts.len(), 1);
        assert_eq!(w.seated(), ["one - Code", "two - Code"]);
    }
    #[test]
    fn an_app_that_opens_one_window_each_time_is_started_for_each() {
        let two = vec![(seat("term", "", 0), false), (seat("term", "", 500), false)];
        let mut w = World::new(two).app("term", &[&[(200, "x")], &[(200, "y")]]);
        w.run(12_000);
        assert_eq!(w.starts.len(), 2);
        assert!(w.starts[1].0 - w.starts[0].0 >= MORE);
        assert_eq!(w.r.back(), 2);
    }
    #[test]
    fn a_browser_is_started_once() {
        let two = vec![(seat("web", "a", 0), true), (seat("web", "b", 500), true)];
        let mut w = World::new(two.clone()).app("web", &[&[(200, "New tab")], &[(200, "New tab")]]);
        w.run(30_000);
        assert_eq!(w.starts.len(), 1);
        assert_eq!((w.r.back(), w.r.len(), w.r.over()), (1, 2, true));
        // Its pages came after all.
        w.show("web", "b");
        w.run(3000);
        assert_eq!(w.r.back(), 2);
        // One that is running is not started at all.
        let mut w = World::new(two).opened("web", "b");
        w.run(30_000);
        assert!(w.starts.is_empty());
        assert_eq!(w.seated()[1], "b");
    }
    #[test]
    fn windows_of_one_app_find_their_own_seats() {
        let seats = vec![(seat("web", "News", 0), true), (seat("web", "Mail", 500), true), (seat("web", "Maps", 900), true)];
        // The titles come late, and in another order.
        let mut w = World::new(seats).app("web", &[&[(200, "…"), (210, "…"), (220, "…")]]);
        w.run(900);
        assert_eq!(w.r.back(), 0, "it is not clear yet");
        for (o, t) in w.open.iter_mut().zip(["Maps", "News", "Mail"]) {
            o.title = t.into();
        }
        w.run(5000);
        assert_eq!(w.seated(), ["News", "Mail", "Maps"]);
    }
    #[test]
    fn a_window_that_put_itself_in_its_place_keeps_it() {
        let seats = vec![(seat("web", "old", 0), true), (seat("web", "older", 500), true)];
        let mut w = World::new(seats).app("web", &[&[]]);
        w.run(300);
        let (a, b) = (w.show("web", "new"), w.show("web", "newer"));
        w.open[0].place = [502, 0, 798, 600];
        w.run(3000);
        assert!(w.placed.contains(&(1, a)) && w.placed.contains(&(0, b)));
    }
    #[test]
    fn what_an_app_shows_while_it_loads_gives_its_seat_back() {
        // With an update to fetch first that takes longer than any of the others.
        for loads in [2000, 12_000, 40_000] {
            let below = Seat { screen: 1, place: [700, 2200, 900, 600], ..seat("chat", "", 0) };
            let mut w = World::new(vec![(below, false), (seat("mail", "", 0), false)]).app("chat", &[&[(300, LOADING), (loads + 700, "Friends")]]).app("mail", &[&[(100, "Inbox")]]);
            w.run(loads);
            assert_eq!((w.seated(), w.r.over()), (vec![LOADING.to_string(), "Inbox".into()], true));
            w.close(LOADING);
            w.run(5000);
            assert_eq!(w.on(), [("Inbox", 0), ("Friends", 1)], "after {loads} ms");
            assert_eq!(w.starts.len(), 2);
            w.run(LISTEN);
            assert!(w.r.done(w.now));
        }
    }
    #[test]
    fn the_window_itself_need_not_wait_until_the_picture_is_gone() {
        let mut w = World::new(vec![(Seat { screen: 1, ..seat("chat", "", 0) }, false)]).opened("chat", LOADING);
        w.run(1000);
        w.show("chat", "Friends");
        w.run(100);
        assert_eq!((w.seated(), w.on()), (vec!["Friends".to_string()], vec![(LOADING, 1), ("Friends", 1)]));
        w.show("chat", LOADING);
        w.run(100);
        assert_eq!(w.seated(), ["Friends"], "but nobody gives way to a picture");
        // Something small that was there before is no picture, and stays the only one.
        let mut w = World::new(vec![(Seat { place: [0, 0, 9, 9], ..seat("clock", "", 0) }, false)]).opened("clock", LOADING);
        w.run(1000);
        w.show("clock", "Alarms");
        w.run(LOADS);
        assert_eq!((w.seated(), w.r.done(w.now)), (vec![LOADING.to_string()], true));
    }
    #[test]
    fn what_the_user_closes_is_not_waited_for() {
        let mut w = World::new(vec![(seat("files", "Music", 0), false), (seat("gone", "", 0), false)]).app("files", &[&[(100, "Music")]]);
        w.run(30_000);
        w.close("Music");
        w.run(1000);
        let h = w.show("files", "Films");
        w.run(5000);
        assert!(w.placed.iter().all(|p| p.1 != h), "it is another one, and opens where it likes");
    }
    #[test]
    fn a_window_that_goes_to_another_screen_by_itself_is_fetched_back() {
        let below = || vec![(Seat { screen: 1, place: [700, 2200, 900, 600], ..seat("chat", "", 0) }, false)];
        for at in [300, 1500, 4000, 14_000] {
            let mut w = World::new(below()).opened("chat", "Friends");
            w.wander = vec![(w.now + at, 101, 0)];
            w.run(at + 2000);
            assert_eq!(w.on(), [("Friends", 1)], "after {at} ms");
        }
        // One that knows better may stay in the end.
        let mut w = World::new(below()).opened("chat", "Friends");
        w.wander = (1..400).map(|i| (w.now + i * 100, 101, 0)).collect();
        w.run(LISTEN);
        assert!((3..8).contains(&w.placed.len()), "{:?}", w.placed);
        assert_eq!(w.on(), [("Friends", 0)]);
        // So may one that fills a screen, as long as it does.
        let mut w = World::new(below()).opened("chat", "Friends");
        w.run(2000);
        w.at(101).screen = None;
        w.run(LISTEN);
        assert_eq!(w.placed.len(), 2);
    }
    #[test]
    fn what_the_user_moves_stays_there() {
        let mut both = vec![(seat("chat", "", 0), false), (seat("mail", "", 0), false)];
        both.iter_mut().for_each(|s| s.0.screen = 1);
        let mut w = World::new(both).opened("chat", "Friends").opened("mail", "Inbox");
        w.keys = true;
        w.run(400);
        w.keys = false;
        assert_eq!(w.on(), [("Friends", 1), ("Inbox", 1)], "whoever has asked for them by a key still holds it");
        w.r.by_hand(101);
        w.at(101).screen = Some(0);
        w.run(1600);
        (w.wander, w.keys) = (vec![(w.now, 102, 0)], true);
        w.run(50);
        w.keys = false;
        w.run(LISTEN);
        assert_eq!(w.on(), [("Friends", 0), ("Inbox", 0)]);
        assert_eq!(w.placed.len(), 3, "and the one in their hand is not even told a second time");
    }
    /// The key is let go of at any time after the first step, nobody looks for a while, and the windows of others go to the same screen by
    /// themselves meanwhile.
    #[test]
    fn what_is_sent_away_by_keys_is_told_from_what_goes_by_itself() {
        let mut seed = 11u64;
        let mut lot = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % n
        };
        for round in 0..400 {
            let seats = ["a", "b", "c"].map(|a| (Seat { screen: 1, place: [700, 2200, 900, 600], ..seat(a, a, 0) }, false));
            let mut w = World::new(seats.into()).opened("a", "a").opened("b", "b").opened("c", "c");
            w.looks = [50, 250, 1000][lot(3) as usize];
            w.run(3000);
            let (from, sent) = (w.now, lot(3) as isize);
            let press = from + 50 * lot(160);
            let mut home = [1; 3];
            for i in 0..3 {
                if i == sent {
                    // It may be there at once, or stop on the way.
                    (home[i as usize], w.wander) = (0, [w.wander, vec![(press + 1 + lot(449), 101 + i, 0)]].concat());
                } else if lot(2) == 0 {
                    w.wander.push((from + lot(8000), 101 + i, 0));
                }
            }
            w.run(press - from);
            w.r.by_keys(101 + sent, w.now);
            w.run(LISTEN);
            assert_eq!(w.on().iter().map(|o| o.1).collect::<Vec<_>>(), home, "round {round}, {} was sent", sent + 1);
        }
    }
    #[test]
    fn a_screen_that_comes_late_gets_its_windows() {
        let mut w = World::new(vec![(Seat { screen: 1, place: [700, 2200, 900, 600], ..seat("chat", "", 0) }, false), (seat("gone", "", 0), false)]).opened("chat", "Friends");
        w.are.truncate(1);
        w.run(30_000);
        assert_eq!((w.on(), w.placed.len()), (vec![("Friends", 0)], 2));
        w.are = two();
        w.run(200);
        assert_eq!(w.on(), [("Friends", 1)]);
        assert_eq!(w.at(101).place, [700, 2200, 900, 600]);
        // The list of screens begins with the main one, and that may be another one now.
        w.are.reverse();
        w.at(101).screen = Some(0);
        w.run(5000);
        assert_eq!((w.on(), w.placed.len()), (vec![("Friends", 0)], 3));
    }
    #[test]
    fn nobody_waits_for_ever() {
        let mut w = World::new(vec![(seat("gone", "", 0), false), (seat("mail", "", 0), false)]).app("mail", &[&[(100, "Inbox")]]);
        w.run(GIVE_UP + 2000);
        assert!(w.r.over());
        assert_eq!((w.r.back(), w.r.is_back(0), w.r.is_back(1), w.r.is_back(9)), (1, Some(false), Some(true), None));
        assert!(!w.r.done(w.now), "it may still come");
        w.show("gone", "here I am");
        w.run(200);
        assert_eq!(w.r.back(), 2);
        w.run(LOADS);
        assert!(w.r.done(w.now));
    }
    #[test]
    fn a_slow_app_does_not_hold_up_the_others() {
        let seats: Vec<_> = ["a", "b", "c", "slow1", "slow2", "slow3"].into_iter().map(|a| (seat(a, "", 0), false)).collect();
        let mut w = World::new(seats).app("a", &[&[(100, "a")]]).app("b", &[&[(100, "b")]]).app("c", &[&[(100, "c")]]);
        w.run(PATIENCE + 4000);
        assert_eq!(w.r.back(), 3);
    }
    #[test]
    fn documents_are_each_opened_and_found_by_their_name() {
        let doc = |app: &str, path: &str, x| (Seat { open: path.into(), ..seat(app, "", x) }, false);
        let seats = vec![doc("word", r"C:\d\Rapport.docx", 0), doc("word", r"C:\d\Lettre.docx", 500)];
        let mut w = World::new(seats).app("word", &[&[(700, "Lettre - Word")], &[(100, "Rapport - LibreOffice")]]);
        // The second one opens in another program.
        w.run(300);
        w.run(100);
        for c in &mut w.coming {
            if c.1.title.starts_with("Rapport") {
                c.1.app = "office".into();
            }
        }
        w.run(4000);
        assert_eq!(w.starts.len(), 2);
        assert_eq!(w.seated(), ["Rapport - LibreOffice", "Lettre - Word"]);
    }
    /// Whoever asks for the last session right after signing in asks while Windows is still starting programs, some of them the same, and
    /// all of them on the first screen.
    #[test]
    fn what_windows_starts_by_itself_is_not_started_twice() {
        const APPS: [&str; 6] = ["a", "b", "c", "d", "e", "f"];
        let mut seed = 7u64;
        let mut lot = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % n
        };
        for round in 0..200 {
            let listed: Vec<&str> = APPS.into_iter().filter(|_| lot(2) == 0).collect();
            let homes = APPS.map(|a| (a, lot(2) as usize));
            let of = |(a, screen)| (Seat { screen, place: [700, [0, 2200][screen], 800, 600], ..seat(a, a, 0) }, false);
            let mut w = World::new(homes.map(of).into());
            for a in APPS {
                w = w.app(a, &[&[(300, a)]]);
            }
            let done = 1000 + lot(20_000);
            for a in &listed {
                let (at, o) = (w.now + lot(done), w.window(a, a));
                w.coming.push((at, o));
            }
            w.r.hold(true);
            w.run(done);
            assert!(w.starts.is_empty() && w.r.back() == listed.len() && !(w.r.over() && w.r.back() < APPS.len()), "round {round}: {listed:?}, {:?}", w.starts);
            w.r.hold(false);
            w.run(20_000);
            let mut starts: Vec<&str> = w.starts.iter().map(|s| s.1.as_str()).chain(listed).collect();
            starts.sort();
            assert_eq!(starts, APPS, "round {round}: each once");
            assert!(w.r.over() && w.r.back() == APPS.len());
            let mut on = w.on();
            on.sort();
            assert_eq!(on, homes, "round {round}: each on the screen it was on");
        }
    }
    #[test]
    fn it_can_be_stopped() {
        let seats: Vec<_> = ["a", "b", "c", "d", "e"].into_iter().map(|a| (seat(a, "", 0), false)).collect();
        let mut w = World::new(seats).app("e", &[&[(500, "e")]]);
        w.run(100);
        w.r.stop();
        w.run(GIVE_UP + 2000);
        assert_eq!(w.starts.len(), 1);
        assert_eq!((w.r.back(), w.r.over()), (1, true));
        assert!(Resume::new(vec![], vec![]).is_empty());
    }
}
