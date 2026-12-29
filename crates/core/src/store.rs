//! Things the user keeps: to-dos, own events, screen time. Plain JSON files, written atomically.
use crate::date::Date;
use crate::every::{Every, Round, Unit};
use crate::quickadd::Entry;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Files that were there but could be neither read nor moved out of the way.
static UNREAD: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);

/// The text of a file, or `None` if there is no such file. What the program cannot read it would
/// replace with the next save, so a file that is busy is tried again, and one that is not proper
/// text is copied to `.bad` first.
pub fn read(path: &Path) -> Option<String> {
    for wait in [0, 50, 150, 400, 900] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        match std::fs::read(path) {
            Ok(b) => {
                if let Some(b) = b.strip_prefix(&[0xff, 0xfe]) {
                    // What Notepad calls Unicode.
                    return Some(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
                }
                let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b);
                if std::str::from_utf8(b).is_err() {
                    let _ = std::fs::copy(path, path.with_extension("bad"));
                }
                return Some(String::from_utf8_lossy(b).into_owned());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => {}
        }
    }
    // Whoever holds it from being read mostly holds it from being moved as well. Then that is left for the next save.
    if std::fs::rename(path, path.with_extension("bad")).is_err() {
        UNREAD.lock().unwrap().push(path.into());
    }
    None
}

/// Reads a file, or gives the default. A file that makes no sense is kept as `.bad`.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Some(text) = read(path) else { return T::default() };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        let _ = std::fs::rename(path, path.with_extension("bad"));
        T::default()
    })
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    write_atomic(path, serde_json::to_string_pretty(value)?.as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_by(path, &path.with_extension("tmp"), bytes)
}
/// The same, by way of a file that has to be next to it.
pub fn write_by(path: &Path, tmp: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::File::create(tmp)?;
    f.write_all(bytes)?;
    // Or a power cut could leave the new name with nothing behind it.
    f.sync_all()?;
    drop(f);
    let mut unread = UNREAD.lock().unwrap();
    if unread.iter().any(|p| p == path) {
        match std::fs::rename(path, path.with_extension("bad")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => unread.retain(|p| p != path),
        }
    }
    std::fs::rename(tmp, path)
}

/// A timer that outlives a restart of the program.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTimer {
    pub total: i64,
    /// Milliseconds that were left when it was written down.
    pub left: i64,
    /// That moment, in seconds since 1970.
    pub at: i64,
    pub paused: bool,
    pub focus: bool,
}
impl KeptTimer {
    /// Milliseconds left now, if it still runs.
    pub fn now(&self, utc: i64) -> Option<i64> {
        let gone = if self.paused { 0 } else { utc.saturating_sub(self.at).max(0).saturating_mul(1000) };
        Some(self.left.saturating_sub(gone)).filter(|l| self.total > 0 && *l > 0)
    }
    /// It ran out while the program was away, and not so long ago that nobody waits for it any more.
    pub fn just_over(&self, utc: i64) -> bool {
        let since = utc.saturating_sub(self.at).saturating_sub(self.left / 1000);
        self.total > 0 && self.left > 0 && !self.paused && self.now(utc).is_none() && since < 3600
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub done: bool,
    /// The day it is for. Without a bell only the one it was written on.
    pub day: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bell: Option<Bell>,
}
/// When to speak of something that is to be done.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bell {
    /// Minutes after midnight. Without them it is for the whole day.
    pub minutes: Option<i64>,
    pub every: Option<Every>,
    /// By the clock, on the days that `every` says. `minutes` is the time of this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<Round>,
    /// Put off until then, in local seconds; the one after it comes on its own day.
    pub later: Option<i64>,
    /// The user has seen it, and does not want to hear of it again.
    pub seen: bool,
}
/// What is for a whole day is told at this time.
pub const MORNING: i64 = 9 * 60;

impl Todo {
    /// Something that was just written down.
    pub fn new(e: Entry, now: i64) -> Todo {
        let bell = (e.named || e.minutes.is_some() || e.every.is_some()).then_some(Bell { minutes: e.minutes, every: e.every, ..Default::default() });
        let mut t = Todo { text: e.title, done: false, day: e.day, bell };
        if let Some(r) = e.round {
            t.go_round(r, e.minutes.map(|m| e.day.at(m)).or((e.day != Date::of(now)).then(|| e.day.at(MORNING))), now);
            return t;
        }
        let gone = t.at().is_some_and(|at| at <= now);
        if gone && e.minutes.is_some() {
            // At 2 pm "at 8" is tomorrow, and "every Monday at 8" next week.
            t.day = match e.every {
                Some(x) => x.after(e.day.max(Date::of(now).add(-1))),
                None if e.named => e.day,
                None => e.day.add(1),
            };
        }
        // Whoever writes it down knows about it.
        let gone = t.at().is_some_and(|at| at <= now);
        if let Some(b) = &mut t.bell {
            b.seen = gone;
        }
        t
    }
    /// When to speak of it, in local seconds.
    pub fn at(&self) -> Option<i64> {
        let b = self.bell.as_ref()?;
        Some(b.later.unwrap_or(self.day.at(b.minutes.unwrap_or(MORNING))))
    }
    /// Does it have an hour, or is it for the whole day?
    pub fn timed(&self) -> bool {
        self.bell.as_ref().is_some_and(|b| b.later.is_some() || b.minutes.is_some())
    }
    /// It is time, and the user has not answered yet.
    pub fn calls(&self, now: i64) -> bool {
        !self.done && self.bell.as_ref().is_some_and(|b| !b.seen) && self.at().is_some_and(|at| at <= now)
    }
    /// Not now, but then. What comes again keeps its days.
    pub fn put_off(&mut self, to: i64) {
        let b = self.bell.get_or_insert_default();
        b.seen = false;
        self.done = false;
        if b.every.is_some() || b.round.is_some() {
            b.later = Some(to);
        } else {
            (self.day, b.minutes, b.later) = (Date::of(to), Some(crate::date::minutes(to)), None);
        }
    }
    /// How often it comes, from its day on. Without a day that is today, and whoever says so now knows about today.
    pub fn repeat(&mut self, unit: Option<Unit>, now: i64) {
        if self.bell.is_none() {
            let (Some(_), today) = (unit, Date::of(now)) else { return };
            self.day = today;
            self.bell = Some(Bell { seen: today.at(MORNING) <= now, ..Default::default() });
        }
        let day = self.day;
        let b = self.bell.get_or_insert_default();
        (b.every, b.round) = (unit.map(|u| Every::new(1, u, 0, day)), None);
    }
    /// By the clock from then on, or with the first one so long from now.
    fn go_round(&mut self, r: Round, from: Option<i64>, now: i64) {
        let b = self.bell.get_or_insert_default();
        let (at, every) = (from.unwrap_or(now - now.rem_euclid(60)), b.every);
        b.round = Some(r);
        self.go_on(if at > now { at } else { r.after(r.last(at, now, every), every) });
    }
    /// It stays the same thing, and is for this moment now.
    fn go_on(&mut self, at: i64) {
        let b = self.bell.get_or_insert_default();
        (b.minutes, b.later, b.seen) = (Some(crate::date::minutes(at)), None, false);
        (self.day, self.done) = (Date::of(at), false);
    }
    /// Every hour, from the time it already has if that is still to come.
    pub fn hourly(&mut self, now: i64) {
        let from = self.at().filter(|at| self.timed() && *at > now);
        self.bell.get_or_insert_default().every = None;
        self.go_round(Round { n: 60, hours: None }, from, now);
    }
    /// The next one of those that come again takes the place of one that nobody ticked off. Tells whether it did.
    pub fn catch_up(&mut self, now: i64) -> bool {
        // By the clock also those that are ticked off come back: that was only the one before.
        if let Some((r, every)) = self.bell.as_ref().and_then(|b| Some((b.round?, b.every))) {
            let was = self.day.at(self.bell.as_ref().and_then(|b| b.minutes).unwrap_or(MORNING));
            let last = r.last(was, now, every);
            if last != was {
                self.go_on(last);
            }
            return last != was;
        }
        let Some((b, every)) = self.bell.as_mut().filter(|_| !self.done).and_then(|b| b.every.map(|e| (b, e))) else { return false };
        let was = self.day;
        loop {
            let next = every.after(self.day);
            if next.at(b.minutes.unwrap_or(MORNING)) > now {
                break;
            }
            (self.day, b.later, b.seen) = (next, None, false);
        }
        self.day != was
    }
    /// The day is over. Is there still a use for it? What comes again gets its next day.
    pub fn turn(&mut self, today: Date) -> bool {
        let day = self.at().map_or(self.day, |at| Date::of(at).max(self.day));
        let clock = self.bell.as_ref().is_some_and(|b| b.round.is_some());
        if !self.done || day >= today || clock {
            return true;
        }
        let Some((b, every)) = self.bell.as_mut().and_then(|b| b.every.map(|e| (b, e))) else { return false };
        // Those that nobody has ticked off meanwhile are past.
        (self.day, self.done, b.later, b.seen) = (every.after(day.max(today.add(-1))), false, None, false);
        true
    }
    /// Where it stands in the list: what is for today or late, then what has no time, then what is still to come.
    fn place(&self, today: Date) -> (u8, i64) {
        match self.at() {
            Some(at) if Date::of(at) <= today => (0, at),
            None => (1, 0),
            Some(at) => (2, at),
        }
    }
}
/// The order they are shown in. Those without a time stay as they were.
pub fn sort(todos: &mut [Todo], today: Date) {
    todos.sort_by_key(|t| t.place(today));
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnEvent {
    pub title: String,
    pub start: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<Every>,
}
impl OwnEvent {
    /// When it starts on that day, if it is on that day.
    pub fn on(&self, d: Date) -> Option<i64> {
        let first = Date::of(self.start);
        (d == first || self.every.is_some_and(|e| e.on(d))).then_some(self.start + (d.days() - first.days()) * crate::date::DAY)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScreenTime {
    /// Day → app → seconds.
    pub days: BTreeMap<String, BTreeMap<String, i64>>,
}

impl ScreenTime {
    pub fn add(&mut self, day: Date, app: &str, secs: i64) {
        *self.days.entry(day.key()).or_default().entry(app.to_string()).or_default() += secs;
        let oldest = day.add(-60).key();
        self.days.retain(|k, _| *k >= oldest);
    }
    pub fn total(&self, day: Date) -> i64 {
        self.days.get(&day.key()).map_or(0, |d| d.values().sum())
    }
    pub fn top(&self, day: Date, n: usize) -> Vec<(String, i64)> {
        let mut v: Vec<_> = self.days.get(&day.key()).into_iter().flatten().map(|(a, s)| (a.clone(), *s)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
}

/// The program is removed and the settings stay: what nobody would miss goes, copies of what is elsewhere and notes of the program to itself.
pub fn forget(dir: &Path) {
    for f in ["claude.json", "crash.txt", "update.json", "timer.json"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    for d in ["calendars", "pointers"] {
        let _ = std::fs::remove_dir_all(dir.join(d));
    }
    // Only goes if nothing is left in it.
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whatever stands in the file and whenever it is read, a timer runs, has just run out, or is of no interest.
    #[test]
    fn a_timer_is_one_thing_at_a_time() {
        let mut n = 3u64;
        let mut roll = |most: i64| {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            match (n >> 33) % 40 {
                0 => i64::MAX,
                1 => i64::MIN,
                2 => 0,
                x => (n >> 24) as i64 % most * if x == 3 { -1 } else { 1 },
            }
        };
        for i in 0..20_000 {
            let t = KeptTimer { total: roll(86_400), left: roll(9_000_000), at: roll(20_000), paused: i % 5 == 0, focus: false };
            let utc = roll(30_000);
            let (now, over) = (t.now(utc), t.just_over(utc));
            assert!(now.is_none() || !over, "{t:?} at {utc}");
            assert!(now.is_none_or(|l| l > 0 && l <= t.left), "{t:?} at {utc}");
            assert!(!(t.paused && over), "{t:?} at {utc}");
        }
        let t = KeptTimer { total: 60, left: 60_000, at: 1000, ..Default::default() };
        assert_eq!([1059, 1060, 1061, 4659, 4660].map(|u| (t.now(u).is_some(), t.just_over(u))), [(true, false), (false, true), (false, true), (false, true), (false, false)]);
    }
    #[test]
    fn a_timer_goes_on() {
        let t = KeptTimer { total: 600, left: 90_000, at: 1000, paused: false, focus: true };
        assert_eq!((t.now(1002), t.now(990), t.now(1090)), (Some(88_000), Some(90_000), None));
        assert_eq!(KeptTimer { paused: true, ..t }.now(5000), Some(90_000));
        assert_eq!(KeptTimer::default().now(0), None);
    }
    #[test]
    fn forgets_only_what_is_not_the_users() {
        let dir = std::env::temp_dir().join(format!("smooth-forget-{}", std::process::id()));
        for d in ["calendars", "pointers"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in ["claude.json", "crash.txt", "update.json", "calendars/a.ics", "pointers/arrow.cur", "config.toml", "todos.json"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        forget(&dir);
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["config.toml", "todos.json"]);
        left.iter().for_each(|f| std::fs::remove_file(dir.join(f)).unwrap());
        forget(&dir);
        assert!(!dir.exists(), "an empty folder is of no use to anyone");
    }
    #[test]
    fn broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-test-{}.json", std::process::id()));
        std::fs::write(&p, "{oops").unwrap();
        let v: Vec<Todo> = load(&p);
        assert!(v.is_empty() && p.with_extension("bad").exists());
        save(&p, &vec![Todo { text: "x".into(), done: true, day: Date::new(2026, 1, 2), bell: None }]).unwrap();
        assert_eq!(load::<Vec<Todo>>(&p).len(), 1);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("bad"));
    }
    /// Thursday.
    const DAY: Date = Date { y: 2026, m: 12, d: 24 };
    fn entry(day: Date, minutes: Option<i64>, every: Option<Every>, named: bool) -> Entry {
        Entry { title: "x".into(), day, minutes, every, round: None, named }
    }
    #[test]
    fn a_bell_only_where_a_time_is_named() {
        let now = DAY.at(14 * 60);
        assert_eq!(Todo::new(entry(DAY, None, None, false), now).bell, None);
        let t = Todo::new(entry(DAY.add(2), None, None, true), now);
        assert_eq!((t.at(), t.timed(), t.calls(DAY.add(2).at(MORNING)), t.calls(DAY.add(2).at(MORNING) - 1)), (Some(DAY.add(2).at(MORNING)), false, true, false));
        // For today, and today's morning is over: it is in the list, but there is nothing to tell.
        let t = Todo::new(entry(DAY, None, None, true), now);
        assert_eq!((t.day, t.calls(now + 9999)), (DAY, false));
        // An hour that is over means the one of tomorrow, or the next one of those that come again.
        let t = Todo::new(entry(DAY, Some(480), None, false), now);
        assert_eq!((t.day, t.calls(now), t.calls(DAY.add(1).at(480))), (DAY.add(1), false, true));
        assert_eq!(Todo::new(entry(DAY, Some(960), None, false), now).day, DAY);
        let every = Every::new(1, Unit::Week, 0b1000, DAY);
        assert_eq!(Todo::new(entry(DAY, Some(480), Some(every), true), now).day, DAY.add(7));
        assert_eq!(Todo::new(entry(DAY, Some(960), Some(every), true), now).day, DAY);
        // Said to be today: so it is, however late.
        let t = Todo::new(entry(DAY, Some(480), None, true), now);
        assert_eq!((t.day, t.calls(now)), (DAY, false));
    }
    #[test]
    fn put_off() {
        let now = DAY.at(14 * 60);
        let mut once = Todo::new(entry(DAY, Some(840), None, true), now - 60);
        assert!(once.calls(now) && !once.calls(now - 60));
        once.put_off(now + 600);
        assert_eq!((once.day, once.bell.clone().unwrap().minutes, once.calls(now), once.calls(now + 600)), (DAY, Some(850), false, true));
        once.bell.as_mut().unwrap().seen = true;
        assert!(!once.calls(now + 600));
        // What comes again keeps its hour and its days.
        let every = Every::new(1, Unit::Day, 0, DAY);
        let mut daily = Todo::new(entry(DAY, Some(840), Some(every), false), now - 60);
        daily.put_off(DAY.add(1).at(540));
        assert_eq!((daily.day, daily.at(), daily.calls(now)), (DAY, Some(DAY.add(1).at(540)), false));
        daily.done = true;
        assert!(daily.turn(DAY.add(1)) && daily.done, "its day is not over");
        assert!(daily.turn(DAY.add(2)));
        assert_eq!((daily.day, daily.at(), daily.done), (DAY.add(2), Some(DAY.add(2).at(840)), false));
        // Without a time it gets one.
        let mut plain = Todo { text: "x".into(), done: true, day: DAY, bell: None };
        plain.put_off(DAY.add(1).at(540));
        assert_eq!((plain.at(), plain.done), (Some(DAY.add(1).at(540)), false));
    }
    #[test]
    fn again_and_again() {
        let now = DAY.at(14 * 60);
        let mut milk = Todo { text: "Milk".into(), done: false, day: DAY.add(-3), bell: None };
        milk.repeat(None, now);
        assert_eq!((milk.day, &milk.bell), (DAY.add(-3), &None), "it comes once as it is");
        milk.repeat(Some(Unit::Week), now);
        assert!(!milk.calls(now) && milk.day == DAY);
        assert!(milk.catch_up(DAY.add(7).at(MORNING)) && milk.calls(DAY.add(7).at(MORNING)));
        // It keeps its hour.
        let mut call = Todo::new(entry(DAY.add(1), Some(900), None, true), now);
        call.repeat(Some(Unit::Month), now);
        assert_eq!((call.at(), call.bell.as_ref().unwrap().every.unwrap().after(call.day)), (Some(DAY.add(1).at(900)), Date::new(2027, 1, 25)));
        call.repeat(None, now);
        assert_eq!((call.at(), call.bell.unwrap().every), (Some(DAY.add(1).at(900)), None));
    }
    #[test]
    fn by_the_clock() {
        // Every two hours from nine to six, written down at half past ten.
        let day = Round { n: 120, hours: Some((540, 1080)) };
        let heard = |mut t: Todo, from: i64, to: i64, tick: bool| -> Vec<i64> {
            let mut all = vec![];
            for now in (from..to).step_by(60) {
                if Date::of(now) != Date::of(now - 60) {
                    assert!(t.turn(Date::of(now)), "it is never over");
                }
                t.catch_up(now);
                if t.calls(now) {
                    all.push(now);
                    // Seen, or ticked off: it was about this one only.
                    (t.done, t.bell.as_mut().unwrap().seen) = (tick, true);
                }
            }
            all
        };
        let now = DAY.at(630);
        let e = Entry { round: Some(day), ..entry(DAY, Some(540), None, false) };
        let hours = [660, 780, 900, 1020].map(|m| DAY.at(m)).into_iter().chain([540, 660, 780, 900, 1020].map(|m| DAY.add(1).at(m))).collect::<Vec<_>>();
        for tick in [false, true] {
            assert_eq!(heard(Todo::new(e.clone(), now), now, DAY.add(2).at(0), tick), hours);
        }
        // Without hours it begins one step from now, whatever the seconds say.
        let plain = Entry { round: Some(Round { n: 90, hours: None }), ..entry(DAY, None, None, false) };
        assert_eq!(heard(Todo::new(plain, now + 17), now, DAY.at(1000), false), [DAY.at(720), DAY.at(810), DAY.at(900), DAY.at(990)]);
        // On working days.
        let friday = Date::new(2026, 12, 25);
        let work = Entry { round: Some(day), ..entry(friday, Some(540), Some(Every::new(1, Unit::Week, 0b1_1111, friday)), true) };
        let days: Vec<i64> = heard(Todo::new(work, now), now, friday.add(4).at(0), false).iter().map(|t| Date::of(*t).days() - friday.days()).collect();
        assert_eq!(days, [0, 0, 0, 0, 0, 3, 3, 3, 3, 3]);
        // The PC was off for three days: it is said once.
        let mut t = Todo::new(e, now);
        assert!(t.catch_up(DAY.add(3).at(800)) && !t.catch_up(DAY.add(3).at(801)));
        assert_eq!((t.at(), t.calls(DAY.add(3).at(800))), (Some(DAY.add(3).at(780)), true));
        // Put off, and then as before.
        t.put_off(DAY.add(3).at(810));
        assert_eq!((t.at(), t.catch_up(DAY.add(3).at(899)), t.catch_up(DAY.add(3).at(900)), t.at()), (Some(DAY.add(3).at(810)), false, true, Some(DAY.add(3).at(900))));
        // From the menu, and back to days.
        let mut milk = Todo { text: "Milk".into(), done: true, day: DAY.add(-3), bell: None };
        milk.hourly(now);
        assert_eq!((milk.at(), milk.done), (Some(now + 3600), false));
        milk.repeat(Some(Unit::Day), now);
        assert_eq!(milk.bell.as_ref().unwrap().round, None);
        // An older version leaves out what it does not know, and nothing else.
        let text = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<Todo>(&text).unwrap(), t);
        assert!(!serde_json::to_string(&milk).unwrap().contains("round"));
    }
    #[test]
    fn the_next_day() {
        let monthly = Every::new(1, Unit::Month, 0, Date::new(2026, 10, 31));
        let mut rent = Todo { text: "Rent".into(), done: true, day: Date::new(2026, 10, 31), bell: Some(Bell { every: Some(monthly), seen: true, ..Default::default() }) };
        assert!(rent.turn(Date::new(2026, 10, 31)) && rent.done, "ticked off today, it can still be taken back");
        assert!(rent.turn(Date::new(2026, 11, 1)));
        assert_eq!((rent.day, rent.done, rent.bell.as_ref().unwrap().seen), (Date::new(2026, 11, 30), false, false));
        // Not ticked off it waits, and what was missed is not made up for.
        assert!(rent.turn(Date::new(2027, 2, 10)) && !rent.done && rent.day == Date::new(2026, 11, 30));
        rent.done = true;
        assert!(rent.turn(Date::new(2027, 2, 10)));
        assert_eq!(rent.day, Date::new(2027, 2, 28));
        // Paid before its day it stays ticked off until then.
        rent.done = true;
        assert!(rent.turn(Date::new(2027, 2, 28)) && rent.done);
        // Daily: today's comes back even if nobody was there at midnight.
        let mut pills = Todo { text: "Pills".into(), done: true, day: DAY, bell: Some(Bell { every: Some(Every::new(1, Unit::Day, 0, DAY)), ..Default::default() }) };
        assert!(pills.turn(DAY.add(5)) && pills.day == DAY.add(5));
        // Everything else has done its duty.
        assert!(!Todo { text: "x".into(), done: true, day: DAY, bell: None }.turn(DAY.add(1)));
        assert!(Todo { text: "x".into(), done: false, day: DAY, bell: None }.turn(DAY.add(1)));
    }
    #[test]
    fn nobody_ticked_it_off() {
        let mut pills = Todo::new(entry(DAY, Some(960), Some(Every::new(1, Unit::Day, 0, DAY)), false), DAY.at(600));
        pills.bell.as_mut().unwrap().seen = true;
        assert!(!pills.catch_up(DAY.add(1).at(959)) && !pills.calls(DAY.add(1).at(959)));
        assert!(pills.catch_up(DAY.add(1).at(960)) && pills.calls(DAY.add(1).at(960)), "tomorrow is another day");
        assert!(pills.catch_up(DAY.add(400).at(961)) && pills.day == DAY.add(400), "a long time away");
        pills.done = true;
        assert!(!pills.catch_up(DAY.add(500).at(0)));
        // What comes once waits for as long as it takes.
        let mut once = Todo::new(entry(DAY, Some(960), None, false), DAY.at(600));
        assert!(!once.catch_up(DAY.add(9).at(0)) && once.calls(DAY.add(9).at(0)));
    }
    #[test]
    fn what_is_next_comes_first() {
        let todo = |text: &str, day: i64, minutes: Option<i64>, bell: bool| Todo { text: text.into(), done: false, day: DAY.add(day), bell: bell.then(|| Bell { minutes, ..Default::default() }) };
        let mut all = [
            todo("later", 3, None, true),
            todo("plain", -9, None, false),
            todo("tomorrow", 1, Some(480), true),
            todo("another", 0, None, false),
            todo("at five", 0, Some(1020), true),
            todo("late", -1, Some(1200), true),
        ];
        sort(&mut all, DAY);
        assert_eq!(all.map(|t| t.text), ["late", "at five", "plain", "another", "tomorrow", "later"]);
    }
    #[test]
    fn files_of_the_original() {
        let old = r#"[{"text": "Milk", "done": false, "day": {"y": 2026, "m": 12, "d": 24}}]"#;
        let t: Vec<Todo> = serde_json::from_str(old).unwrap();
        assert_eq!(t[0], Todo { text: "Milk".into(), done: false, day: DAY, bell: None });
        assert!(!serde_json::to_string(&t).unwrap().contains("bell"));
        let e: OwnEvent = serde_json::from_str(r#"{"title": "Call", "start": 60}"#).unwrap();
        assert_eq!((e.every, e.on(Date::new(1970, 1, 1)), e.on(Date::new(1970, 1, 2))), (None, Some(60), None));
        let e = OwnEvent { title: "Gym".into(), start: DAY.at(1140), every: Some(Every::new(1, Unit::Week, 0b1001, DAY)) };
        assert_eq!((e.on(DAY), e.on(DAY.add(4)), e.on(DAY.add(5)), e.on(DAY.add(-3))), (Some(DAY.at(1140)), Some(DAY.add(4).at(1140)), None, None));
    }
    #[test]
    #[cfg(windows)]
    fn a_busy_file_is_not_replaced() {
        use std::os::windows::fs::OpenOptionsExt;
        let p = std::env::temp_dir().join(format!("smooth-busy-{}.json", std::process::id()));
        let bad = p.with_extension("bad");
        std::fs::write(&p, "[1,2,3]").unwrap();
        // As a backup or a virus scanner may hold it: nobody else can read it or move it.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap();
        assert!(load::<Vec<i32>>(&p).is_empty());
        assert!(save(&p, &vec![4]).is_err() && !bad.exists());
        drop(held);
        save(&p, &vec![4]).unwrap();
        assert_eq!((std::fs::read_to_string(&bad).unwrap().as_str(), load::<Vec<i32>>(&p)), ("[1,2,3]", vec![4]));
        // Only once: from here on it is our own.
        save(&p, &vec![5]).unwrap();
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "[1,2,3]");
        let _ = (std::fs::remove_file(&p), std::fs::remove_file(&bad), std::fs::remove_file(p.with_extension("tmp")));
    }
    #[test]
    fn reads_what_editors_write() {
        let p = std::env::temp_dir().join(format!("smooth-read-{}.txt", std::process::id()));
        let bad = p.with_extension("bad");
        assert_eq!(read(&p), None);
        for (bytes, text, kept) in [(&b"\xef\xbb\xbf\xc5\xbb"[..], "Ż", false), (b"\xff\xfe\x7b\x01a\0", "Ża", false), (b"a = \xaf", "a = \u{fffd}", true)] {
            std::fs::write(&p, bytes).unwrap();
            assert_eq!((read(&p).as_deref(), bad.exists()), (Some(text), kept));
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&bad);
    }
    #[test]
    fn screen_time() {
        let mut s = ScreenTime::default();
        let d = Date::new(2026, 12, 24);
        s.add(d.add(-100), "Old", 5);
        s.add(d, "Edge", 60);
        s.add(d, "Notepad", 90);
        s.add(d, "Edge", 60);
        assert_eq!((s.total(d), s.top(d, 1)), (210, vec![("Edge".into(), 120)]));
        assert_eq!(s.days.len(), 1);
    }
}
