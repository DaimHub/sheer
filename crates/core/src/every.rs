//! What comes again: every day, every second Tuesday, on the 5th of each month, every two hours from nine to six.
use crate::date::{minutes, Date};
use crate::i18n::{comma, counted, tr, weekday};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
}

/// Monday to Friday.
pub const WORK: u8 = 0b1_1111;

/// What is counted between two of something that comes again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    Minutes,
    Hours,
    Units(Unit),
    WorkingDays,
    /// Certain days of the week.
    Weekdays,
}
impl Each {
    /// Of one of the texts that `said` has.
    pub fn of(en: &str) -> Each {
        match en {
            "every {} minutes" => Each::Minutes,
            "every hour" | "every {} hours" => Each::Hours,
            "on working days" => Each::WorkingDays,
            "every {}" => Each::Weekdays,
            "every day" | "every {} days" => Each::Units(Unit::Day),
            "every week" | "every {} weeks" => Each::Units(Unit::Week),
            "every month" | "every {} months" => Each::Units(Unit::Month),
            _ => Each::Units(Unit::Year),
        }
    }
}

/// How often something comes again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Every {
    /// Once in so many of them.
    pub n: u16,
    pub unit: Unit,
    /// On these days of the week, Monday is the first bit. None: on the one it began with.
    #[serde(default)]
    pub days: u8,
    /// Its first day. Everything is counted from there, so that the 31st is not forgotten over a short month.
    pub from: Date,
}
impl Every {
    pub fn new(n: u16, unit: Unit, days: u8, from: Date) -> Self {
        Self { n: n.max(1), unit, days, from }
    }
    /// The days of the week it is on, as far as they matter.
    fn week(&self) -> u8 {
        match self.days & 0x7f {
            0 => 1 << self.from.weekday(),
            d => d,
        }
    }
    /// The first day of it after this one.
    pub fn after(&self, d: Date) -> Date {
        let n = self.n.max(1) as i64;
        if d < self.from {
            return self.from;
        }
        let by_month = |months: i64| {
            let gone = (d.y as i64 * 12 + d.m as i64) - (self.from.y as i64 * 12 + self.from.m as i64);
            // The one of this very month may still come.
            let k = gone / months;
            [k, k + 1].into_iter().map(|k| self.from.add_months((k * months) as i32)).find(|x| *x > d).unwrap_or(d.add(1))
        };
        match self.unit {
            Unit::Day => self.from.add(((d.days() - self.from.days()) / n + 1) * n),
            Unit::Week => {
                let first = self.from.week_start(0).days();
                let fits = |x: &Date| (x.week_start(0).days() - first) / 7 % n == 0 && self.week() >> x.weekday() & 1 == 1;
                (1..=7 * (n + 1)).map(|i| d.add(i)).find(fits).unwrap_or(d.add(7 * n))
            }
            Unit::Month => by_month(n),
            Unit::Year => by_month(12 * n),
        }
    }
    /// Whether it is on that day.
    pub fn on(&self, d: Date) -> bool {
        d >= self.from && (d == self.from || self.after(d.add(-1)) == d)
    }
    /// `every month`, `every Monday, Thursday`. `quickadd` understands what is said here, see `i18n::Again`.
    pub fn said(&self) -> String {
        let n = self.n as u64;
        match (self.unit, n) {
            (Unit::Day, 1) => tr("every day").into(),
            (Unit::Day, _) => counted("every {} days", n),
            (Unit::Week, 1) if self.days == WORK => tr("on working days").into(),
            (Unit::Week, 1) if self.days != 0 => {
                let days: Vec<_> = (0..7).filter(|d| self.days >> d & 1 == 1).map(weekday).collect();
                tr("every {}").replace("{}", &days.join(comma()))
            }
            (Unit::Week, 1) => tr("every week").into(),
            (Unit::Week, _) => counted("every {} weeks", n),
            (Unit::Month, 1) => tr("every month").into(),
            (Unit::Month, _) => counted("every {} months", n),
            (Unit::Year, 1) => tr("every year").into(),
            (Unit::Year, _) => counted("every {} years", n),
        }
    }
}
/// What comes again by the clock, on its days.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Round {
    /// Minutes from one to the next.
    pub n: u16,
    /// Only between these two, in minutes after midnight. Without them it goes on through the night.
    #[serde(default)]
    pub hours: Option<(i64, i64)>,
}
impl Round {
    /// `every 2 hours`, without the time of day.
    pub fn said(&self) -> String {
        match self.n as u64 {
            60 => tr("every hour").into(),
            n if n % 60 == 0 => counted("every {} hours", n / 60),
            n => counted("every {} minutes", n),
        }
    }
    /// The one after that, in local seconds. `every` says on which days, without it on all of them.
    pub fn after(&self, at: i64, every: Option<Every>) -> i64 {
        let (day, next) = (Date::of(at), at.saturating_add(self.n.max(1) as i64 * 60));
        let coming = || every.map_or(day.add(1), |e| e.after(day));
        match self.hours {
            Some((from, to)) if Date::of(next) != day || minutes(next) > to => coming().at(from),
            // Past midnight, into a day that it is not on.
            None if Date::of(next) != day && every.is_some_and(|e| !e.on(Date::of(next))) => coming().at(0),
            _ => next,
        }
    }
    /// The last one that is over by now, from one that is. What came while nobody was there is not told one by one.
    pub fn last(&self, at: i64, now: i64, every: Option<Every>) -> i64 {
        let (mut at, yesterday) = (at, Date::of(now).add(-1));
        if Date::of(at) < yesterday.add(-40) {
            let near = every.map_or(yesterday, |e| e.after(yesterday.add(-1))).at(self.hours.map_or(minutes(at), |h| h.0));
            at = if near <= now { near } else { at };
        }
        loop {
            let next = self.after(at, every);
            if next > now || next <= at {
                return at;
            }
            at = next;
        }
    }
}
/// The first of these days of the week, from this one on.
pub fn first(days: u8, from: Date) -> Date {
    (0..7).map(|i| from.add(i)).find(|d| days >> d.weekday() & 1 == 1).unwrap_or(from)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(y: i32, m: u8, d: u8) -> Date {
        Date::new(y, m, d)
    }
    fn list(e: Every, n: usize) -> Vec<Date> {
        std::iter::successors(Some(e.from), |x| Some(e.after(*x))).take(n).collect()
    }
    #[test]
    fn days_and_weeks() {
        let t = d(2026, 12, 24); // Thursday
        assert_eq!(list(Every::new(1, Unit::Day, 0, t), 3), [t, t.add(1), t.add(2)]);
        assert_eq!(list(Every::new(3, Unit::Day, 0, t), 3), [t, t.add(3), t.add(6)]);
        assert_eq!(list(Every::new(1, Unit::Week, 0, t), 3), [t, t.add(7), t.add(14)]);
        assert_eq!(list(Every::new(2, Unit::Week, 0, t), 3), [t, t.add(14), t.add(28)]);
        // Monday and Thursday.
        assert_eq!(list(Every::new(1, Unit::Week, 0b1001, t), 4), [t, t.add(4), t.add(7), t.add(11)]);
        // The same in every second week.
        assert_eq!(list(Every::new(2, Unit::Week, 0b1001, t), 4), [t, t.add(11), t.add(14), t.add(25)]);
        assert_eq!(list(Every::new(1, Unit::Week, WORK, t), 4), [t, t.add(1), t.add(4), t.add(5)]);
    }
    #[test]
    fn the_31st_is_not_forgotten() {
        let e = Every::new(1, Unit::Month, 0, d(2026, 12, 31));
        assert_eq!(list(e, 5), [d(2026, 12, 31), d(2027, 1, 31), d(2027, 2, 28), d(2027, 3, 31), d(2027, 4, 30)]);
        let e = Every::new(3, Unit::Month, 0, d(2026, 11, 30));
        assert_eq!(list(e, 4), [d(2026, 11, 30), d(2027, 2, 28), d(2027, 5, 30), d(2027, 8, 30)]);
        let e = Every::new(1, Unit::Year, 0, d(2024, 2, 29));
        assert_eq!(list(e, 5), [d(2024, 2, 29), d(2025, 2, 28), d(2026, 2, 28), d(2027, 2, 28), d(2028, 2, 29)]);
    }
    #[test]
    fn from_any_day() {
        let e = Every::new(1, Unit::Month, 0, d(2026, 12, 5));
        assert_eq!((e.after(d(2020, 1, 1)), e.after(d(2027, 2, 4)), e.after(d(2027, 2, 5))), (d(2026, 12, 5), d(2027, 2, 5), d(2027, 3, 5)));
        // Whatever it is, the next day comes after the one asked for, and it is on that day.
        for unit in [Unit::Day, Unit::Week, Unit::Month, Unit::Year] {
            for (n, days) in [(1, 0), (2, 0), (5, 0), (1, WORK), (3, 0b100_0001)] {
                let e = Every::new(n, unit, days, d(2026, 1, 31));
                let mut hits = vec![];
                for i in 0..2500 {
                    let x = e.from.add(i);
                    assert!(e.after(x) > x, "{e:?} {x:?}");
                    if e.on(x) {
                        hits.push(x);
                    }
                }
                assert_eq!(hits, list(e, hits.len()), "{e:?}");
                assert!(!e.on(e.from.add(-1)));
            }
        }
    }
    #[test]
    fn by_the_clock() {
        let t = d(2026, 12, 24); // Thursday
        let run = |r: Round, at: i64, e: Option<Every>, n: usize| -> Vec<i64> { std::iter::successors(Some(at), |x| Some(r.after(*x, e))).take(n).collect() };
        let two = Round { n: 120, hours: None };
        assert_eq!(run(two, t.at(1290), None, 3), [t.at(1290), t.add(1).at(-30), t.add(1).at(90)]);
        // From nine to six, on every day and on working days.
        let day = Round { n: 180, hours: Some((540, 1080)) };
        assert_eq!(run(day, t.add(1).at(900), None, 3), [t.add(1).at(900), t.add(1).at(1080), t.add(2).at(540)]);
        let work = Some(Every::new(1, Unit::Week, WORK, t));
        assert_eq!(run(day, t.add(1).at(900), work, 3), [t.add(1).at(900), t.add(1).at(1080), t.add(4).at(540)]);
        assert_eq!(run(two, t.add(1).at(1350), work, 2), [t.add(1).at(1350), t.add(4).at(0)]);
    }
    #[test]
    fn the_last_one_by_the_clock() {
        let t = d(2026, 1, 31);
        let all = [None, Some(Every::new(1, Unit::Day, 0, t)), Some(Every::new(1, Unit::Week, WORK, t)), Some(Every::new(2, Unit::Week, 0b10_0001, t)), Some(Every::new(1, Unit::Month, 0, t))];
        for (n, hours) in [(1, None), (20, None), (60, Some((540, 1080))), (90, Some((0, 1439))), (420, Some((600, 630))), (1440, None), (5000, Some((1, 2)))] {
            for every in all {
                let r = Round { n, hours };
                for (days, gone) in [(0, 0), (0, 59), (1, 700), (3, 1439), (39, 5), (45, 601), (800, 610)] {
                    let (at, now) = (t.at(600), t.add(days).at(600 + gone));
                    let last = r.last(at, now, every);
                    assert!((at..=now).contains(&last), "{r:?} {every:?} {days} {gone}");
                    // The next one is not over yet, unless nothing of it is near.
                    assert!(r.after(last, every) > now || last == at && days > 40, "{r:?} {every:?} {days} {gone}");
                    assert!(hours.is_none_or(|h| last == at || (h.0..=h.1).contains(&minutes(last))));
                    assert!(every.is_none_or(|e| last == at || e.on(Date::of(last)) || days == 0), "{r:?} {every:?} {days} {gone}");
                }
            }
        }
    }
    #[test]
    fn a_broken_file_does_no_harm() {
        let e = Every { n: 0, unit: Unit::Month, days: 0xff, from: d(2026, 1, 31) };
        assert_eq!(e.after(e.from), d(2026, 2, 28));
        assert_eq!(Every { unit: Unit::Week, days: 0x80, ..e }.after(e.from), e.from.add(7));
        // Numbers that nobody wrote: it goes on, and it comes to an end.
        for r in [Round { n: 0, hours: None }, Round { n: 0, hours: Some((2000, -5)) }, Round { n: u16::MAX, hours: Some((i64::from(i32::MIN), 0)) }] {
            for at in [i64::from(i32::MIN) * 400, 0, d(2026, 1, 31).at(5)] {
                r.last(at, d(2026, 1, 31).at(700), Some(e));
            }
        }
        assert_eq!((first(0b1, d(2026, 12, 24)), first(0b1000, d(2026, 12, 24)), first(0, d(2026, 12, 24))), (d(2026, 12, 28), d(2026, 12, 24), d(2026, 12, 24)));
    }
}
