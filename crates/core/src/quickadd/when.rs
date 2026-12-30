//! The longer ways to say when: "on the 5th of every month", "in 20 minutes", "tous les lundis et jeudis soir".
use super::{day_at, ends_with, has, length, means, phrase, time_at, Of, Say, Time};
use crate::date::{minutes, Date};
use crate::every::{Each, Unit, WORK};
use crate::i18n::{Again, Words};
use crate::search::fold;

/// What such words say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Said {
    pub day: Option<Date>,
    pub minutes: Option<i64>,
    /// Only a part of the day: when it begins.
    pub part: Option<i64>,
    /// Once in so many, of what, and on which days of the week.
    pub every: Option<(u16, Unit, u8)>,
    /// By the clock: once in so many minutes.
    pub round: Option<i64>,
}
/// Morning, noon, afternoon and evening, in minutes.
const PARTS: [i64; 4] = [9 * 60, 12 * 60, 14 * 60, 19 * 60];
const UNITS: [Unit; 4] = [Unit::Day, Unit::Week, Unit::Month, Unit::Year];

/// What begins at this word, and how many words it takes. `beside`: they follow a day. With nothing said they are words that
/// only look like a time.
pub(super) fn at(say: Say, low: &[String], at: usize, now: i64, beside: bool) -> Option<(Said, usize)> {
    let today = Date::of(now);
    let day = |of: Of, d: Date| phrase(say, of, low, at).map(|n| (Said { day: Some(d), ..Default::default() }, n));
    let saturday = if today.weekday() > 4 { today } else { today.add(5 - today.weekday() as i64) };
    within(say, low, at, now)
        .or_else(|| often(say, low, at, today))
        .or_else(|| date(say, low, at, today).filter(|_| !told(say, &low[..at])).map(|f| (Said { day: Some(f.day), ..Default::default() }, f.words)))
        .or_else(|| part_of_month(say, low, at, today).filter(|_| !told(say, &low[..at])).map(|(d, n)| (Said { day: Some(d), ..Default::default() }, n)))
        .or_else(|| part_of_day(say, low, at, today, beside))
        .or_else(|| day(|w| &w.when.next_week, today.week_start(0).add(7)))
        .or_else(|| day(|w| &w.when.next_month, Date { d: 1, ..today }.add_months(1)))
        .or_else(|| day(|w| &w.when.weekend, saturday))
}

/// How many words from `at` on are exactly these.
fn fits(low: &[String], at: usize, p: &str) -> Option<usize> {
    let n = p.split(' ').count();
    (at + n <= low.len() && p.split(' ').eq(low[at..at + n].iter().map(String::as_str))).then_some(n)
}
/// Which of the lists has a phrase that begins at this word, and its length. The longest one counts.
fn one_of(say: Say, of: fn(&Words) -> &Vec<Vec<&'static str>>, low: &[String], at: usize) -> Option<(usize, usize)> {
    let all = say.iter().flat_map(|w| of(w).iter().enumerate()).flat_map(|(i, l)| l.iter().map(move |p| (i, *p)));
    all.filter_map(|(i, p)| Some((i, fits(low, at, p)?))).max_by_key(|x| x.1)
}
/// The `5 five` lists.
fn valued<'a>(say: Say<'a>, of: Of) -> impl Iterator<Item = (i64, &'static str)> + 'a {
    say.iter().flat_map(move |w| of(w)).filter_map(|p| p.split_once(' ')).filter_map(|(n, p)| Some((n.parse().ok()?, p)))
}
fn all_digits(w: &str) -> bool {
    !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit())
}
fn number(say: Say, w: &str) -> Option<i64> {
    if all_digits(w) && w.len() < 4 {
        return w.parse().ok();
    }
    valued(say, |w| &w.when.numbers).find(|x| x.1 == w).map(|x| x.0)
}
fn unit(say: Say, w: &str) -> Option<Unit> {
    let lists: [Of; 4] = [|w| &w.when.day, |w| &w.when.week, |w| &w.when.month, |w| &w.when.year];
    lists.into_iter().zip(UNITS).find(|(of, _)| has(say, *of, w)).map(|x| x.1)
}
/// The day of a month: `5`, `5th`, `1er`, and whether its ending says that it is one. `5.` is one in many languages, but it may
/// also be the end of a sentence.
fn nth(say: Say, w: &str) -> Option<(u8, bool)> {
    if has(say, |w| &w.when.first, w) {
        return Some((1, false));
    }
    let (n, end) = numbered(w)?;
    let sure = has(say, |w| &w.when.ordinals, end);
    (sure || matches!(end, "" | ".")).then_some((n, sure))
}
/// A number that a month has a day for, and what is written together with it.
fn numbered(w: &str) -> Option<(u8, &str)> {
    let (n, end) = w.split_at(w.bytes().take_while(u8::is_ascii_digit).count());
    n.parse().ok().filter(|d| n.len() <= 2 && (1..=31).contains(d)).map(|n| (n, end))
}
/// A month by its name or the beginning of it: `January`, `janv`.
fn month(say: Say, w: &str) -> Option<u8> {
    let plain = |w: &str| w.chars().map(fold).collect::<String>();
    let w = plain(w);
    if w.chars().count() < 3 || !w.chars().all(char::is_alphabetic) {
        return None;
    }
    say.iter().flat_map(|s| s.when.months.iter().enumerate()).find(|(_, m)| plain(m).starts_with(&w)).map(|(i, _)| (i % 12 + 1) as u8)
}

/// The next such day of a year.
fn yearly(m: u8, d: u8, today: Date) -> Option<Date> {
    (0..9).map(|i| Date::new(today.y + i, m, d)).find(|x| x.d <= x.month_len() && *x >= today)
}
/// The next months with such a day.
fn monthly(d: u8, today: Date) -> impl Iterator<Item = Date> {
    (0..13).map(move |i| Date { d, ..Date { d: 1, ..today }.add_months(i) }).filter(move |x| d <= x.month_len() && *x >= today)
}
/// `5/1`, `5/1/2027`, `5.1.2027`, `2027-01-05`, and whether it has a year.
fn in_digits(say: Say, w: &str, today: Date) -> Option<(Date, bool)> {
    let sep = w.chars().find(|c| !c.is_ascii_digit()).filter(|c| "/.-".contains(*c))?;
    let parts: Vec<&str> = w.split(sep).collect();
    if !parts.iter().all(|p| all_digits(p) && p.len() <= 4) {
        return None;
    }
    let n: Vec<i32> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    let (y, a, b) = match n[..] {
        [y, m, d] if parts[0].len() == 4 => (Some(y), d, m),
        [a, b, y] => (Some(if y < 100 { 2000 + y } else { y }), a, b),
        [a, b] if sep == '/' => (None, a, b),
        _ => return None,
    };
    let day_first = parts[0].len() == 4 || say.iter().any(|w| w.when.day_first);
    // Whatever is usual, there is no 13th month. With the year in front there is only one way to write it.
    let (d, m) = if if day_first { b <= 12 || parts[0].len() == 4 } else { a > 12 } { (a, b) } else { (b, a) };
    let (d, m) = (u8::try_from(d).ok().filter(|d| *d > 0)?, u8::try_from(m).ok().filter(|m| (1..=12).contains(m))?);
    match y {
        // One that is over is only mentioned.
        Some(y) => Some(Date::new(y, m, d)).filter(|x| d <= x.month_len() && *x >= today && y < today.y + 100).map(|x| (x, true)),
        None => yearly(m, d, today).map(|x| (x, false)),
    }
}

/// Is there something in front that goes with a date: "on", "le"?
fn joined(say: Say, before: &[String]) -> bool {
    let n = ends_with(say, |w| &w.joiners, before);
    n > 0 && n != ends_with(say, |w| &w.at, before) || ends_with(say, |w| &w.when.article, before) > 0 || ends_with(say, |w| &w.date_joiners, before) > 0
}
/// The date only tells which one is meant: "la facture du 5 janvier".
pub(super) fn told(say: Say, before: &[String]) -> bool {
    let n = ends_with(say, |w| &w.when.of, before);
    n > 0 && n >= ends_with(say, |w| &w.when.lead, before)
}
struct Found {
    day: Date,
    words: usize,
    /// It names a month as well.
    month: bool,
}
/// A date that begins at this word.
fn date(say: Say, low: &[String], at: usize, today: Date) -> Option<Found> {
    // A day of the week goes with the date behind it.
    let week = one_of(say, |w| &w.days, low, at);
    let i = at + week.map_or(0, |w| w.1);
    let w = low.get(i)?;
    let joined = week.is_some() || joined(say, &low[..at]);
    let ends_here = |end: usize| only_when(say, low, end, today);
    let found = |day: Date, end: usize, month: bool| Found { day, words: end - at, month };
    if let Some((day, year)) = in_digits(say, w, today) {
        return (year || joined || ends_here(i + 1)).then(|| found(day, i + 1, true));
    }
    // With the name of a month there are rules for every language. One that is over is only mentioned.
    if let Some((day, n)) = super::date_at(say, low, i, today, week.is_some()) {
        // A short form can also be a name: "Dinner with Sam 5 January".
        let named = week.is_none_or(|w| !has(say, |w| &w.short, &low[at]) || day.is_some_and(|d| d.weekday() == w.0) || super::joined(say, low, at));
        return day.filter(|_| named).map(|d| found(d, i + n, true));
    }
    if let Some((d, ends)) = nth(say, w) {
        let own = phrase(say, |w| &w.when.day_words, low, i + 1).filter(|_| numbered(w).is_some());
        let (ends, i) = (ends || own.is_some(), i + own.unwrap_or(0));
        let of = phrase(say, |w| &w.when.of, low, i + 1).unwrap_or(0);
        let behind = low.get(i + 1 + of);
        if behind.is_some_and(|w| month(say, w).is_some()) {
            return None;
        }
        let of_month = of > 0 && behind.and_then(|w| unit(say, w)) == Some(Unit::Month);
        let end = if of_month { i + 2 + of } else { i + 1 };
        // "Saturday 14" is not just any 14th.
        let day = monthly(d, today).take(2).find(|x| week.is_some_and(|w| x.weekday() == w.0)).or_else(|| monthly(d, today).next())?;
        // "the first" may be anything, but not that of every month. "nájem 5. každý měsíc"
        let of_every = (of > 0 || w.ends_with('.')) && often(say, low, i + 1 + of, today).is_some_and(|x| x.0.every.is_some_and(|e| e.1 == Unit::Month));
        let sure = of_month || of_every || (ends || joined) && w.starts_with(|c: char| c.is_ascii_digit());
        return (sure && ends_here(end)).then(|| found(day, end, false));
    }
    None
}
/// Is there nothing behind but a time, or how often?
fn only_when(say: Say, low: &[String], mut at: usize, today: Date) -> bool {
    let small: [Of; 4] = [|w| &w.joiners, |w| &w.when.lead, |w| &w.when.article, |w| &w.when.of];
    while at < low.len() {
        let n = time_at(say, low, at).map(|t| t.1).or_else(|| dash(low, at)).or_else(|| often(say, low, at, today).map(|x| x.1)).or_else(|| one_of(say, |w| &w.when.parts, low, at).map(|x| x.1));
        match n.or_else(|| small.into_iter().filter_map(|of| phrase(say, of, low, at)).max()) {
            Some(n) => at += n,
            None => return false,
        }
    }
    true
}

/// Days of the week in a row, "lundis et jeudis": their bits, and how many words.
fn week(say: Say, low: &[String], at: usize, plural: bool) -> Option<(u8, usize)> {
    let many = |i: usize| one_of(say, |w| &w.when.weekly, low, i);
    let any = |i: usize| many(i).or_else(|| one_of(say, |w| &w.days, low, i).filter(|_| !has(say, |w| &w.when.names, &low[i])));
    let (d, n) = if plural { many(at)? } else { any(at)? };
    let (mut days, mut end) = (1 << d, at + n);
    loop {
        let and = phrase(say, |w| &w.when.and, low, end).unwrap_or(0);
        let Some((d, n)) = any(end + and) else { return Some((days, end - at)) };
        days |= 1 << d;
        end += and + n;
    }
}
/// "un mardi sur deux".
fn out_of(say: Say, low: &[String], at: usize) -> Option<(Said, usize)> {
    number(say, low.get(at)?).filter(|n| *n == 1)?;
    let (unit, days, n) = match week(say, low, at + 1, false) {
        Some((days, n)) => (Unit::Week, days, n),
        None => (unit(say, low.get(at + 1)?)?, 0, 1),
    };
    let i = at + 1 + n;
    let i = i + phrase(say, |w| &w.when.out_of, low, i)?;
    let n = number(say, low.get(i)?).filter(|n| *n > 1)?;
    Some((Said { every: Some((n as u16, unit, days)), ..Default::default() }, i + 1 - at))
}
/// How often something is, if that is what begins at this word.
fn often(say: Say, low: &[String], at: usize, today: Date) -> Option<(Said, usize)> {
    in_words(say, low, at, today).or_else(|| as_shown(say, low, at, today))
}
/// What the program itself says about something that comes again: `alle 2 Tage`, `každý týden: pondělí`, `毎月`. That can be typed
/// in every language, also where nothing else is known of how people say it.
fn as_shown(say: Say, low: &[String], at: usize, today: Date) -> Option<(Said, usize)> {
    let row = |words: &[String], i: usize| words.iter().enumerate().all(|(k, w)| low.get(i + k).is_some_and(|l| means(say, l.trim_end_matches(':'), w))).then_some(i + words.len());
    let fits = |a: &Again| {
        let (mut i, mut n, mut days) = (row(&a.before, at)?, a.n as i64, 0);
        if a.gap {
            if a.each == Each::Weekdays {
                let (which, k) = week(say, low, i, false)?;
                (days, i) = (which, i + k);
            } else {
                n = number(say, low.get(i)?.trim_end_matches('.').strip_suffix(a.end.as_str())?).filter(|n| *n > 0)?;
                i += 1;
            }
            i = row(&a.behind, i)?;
        }
        let round = |m: i64| Said { round: Some(m).filter(|m| (5..=1440).contains(m)), ..Default::default() };
        let every = |unit: Unit, days: u8| Said { every: Some((n as u16, unit, days)), ..Default::default() };
        let said = match a.each {
            Each::Minutes => round(n),
            Each::Hours if a.gap || sure(say, low, i, today) => round(60 * n),
            Each::Hours => return None,
            Each::WorkingDays => every(Unit::Week, WORK),
            Each::Weekdays => every(Unit::Week, days),
            // "毎月5日"
            Each::Units(Unit::Month) => {
                let day = low.get(i).and_then(|w| numbered(w)).filter(|(_, end)| !end.is_empty() && (has(say, |w| &w.ordinals, end) || has(say, |w| &w.when.ordinals, end)));
                let day = day.and_then(|(d, _)| monthly(d, today).next());
                i += day.is_some() as usize;
                Said { day, ..every(Unit::Month, 0) }
            }
            Each::Units(unit) => every(unit, 0),
        };
        Some((said, i - at))
    };
    say.iter().flat_map(|w| &w.when.again).filter_map(fits).max_by_key(|x| x.1)
}
/// "Every hour counts" is not meant like that, "every hour from 9 to 18" is.
fn sure(say: Say, low: &[String], i: usize, today: Date) -> bool {
    let then = |i: usize| low.get(i).is_some() && times(say, low, i).is_some();
    only_when(say, low, i, today) || then(i) || low.get(i).is_some_and(|w| has(say, |w| &w.when.from, w)) && then(i + 1)
}
/// The same in the words that only some languages have.
fn in_words(say: Say, low: &[String], at: usize, today: Date) -> Option<(Said, usize)> {
    let said = |n: i64, unit: Unit, days: u8| Said { every: Some((n as u16, unit, days)), ..Default::default() };
    if let Some(n) = phrase(say, |w| &w.when.workweek, low, at) {
        return Some((said(1, Unit::Week, WORK), n));
    }
    if let Some((days, n)) = week(say, low, at, true) {
        if joined(say, &low[..at]) || only_when(say, low, at + n, today) {
            return Some((said(1, Unit::Week, days), n));
        }
    }
    if let Some((u, n)) = one_of(say, |w| &w.when.often, low, at).filter(|x| only_when(say, low, at + x.1, today)) {
        return Some((said(1, UNITS[u], 0), n));
    }
    if let Some(x) = out_of(say, low, at) {
        return Some(x);
    }
    let mut i = at + phrase(say, |w| &w.when.every, low, at)?;
    let other = phrase(say, |w| &w.when.other, low, i);
    i += other.unwrap_or(0);
    let w = low.get(i)?;
    let count = number(say, w).filter(|n| *n > 0 && other.is_none());
    let n = if other.is_some() { 2 } else { count.unwrap_or(1) };
    // "every 2 hours", "toutes les 20min", "chaque heure"
    let hour = (has(say, |w| &w.hours, w) && w.chars().count() > 1 && sure(say, low, i + 1, today)).then_some((60 * n, 1));
    if let Some((m, k)) = hour.or_else(|| span(say, low, i)) {
        // More often it would only be a nuisance, and "make the most of every minute" is not meant like that.
        return Some((Said { round: Some(m).filter(|m| (5..=1440).contains(m)), ..Default::default() }, i + k - at));
    }
    let behind = low.get(i + 1).filter(|_| count.is_some());
    // By the second nothing comes, but this is no time either.
    let seconds = |w: &str| has(say, |w| &w.seconds, w);
    if seconds(w.trim_start_matches(|c: char| c.is_ascii_digit())) {
        return Some((Said::default(), i + 1 - at));
    }
    if behind.is_some_and(|w| seconds(w)) {
        return Some((Said::default(), i + 2 - at));
    }
    if let Some(u) = behind.and_then(|w| unit(say, w)) {
        return Some((said(n, u, 0), i + 2 - at));
    }
    if let Some(f) = date(say, low, i, today) {
        // "tous les 5 du mois", "every 14 July"
        return Some((Said { day: Some(f.day), ..said(1, if f.month { Unit::Year } else { Unit::Month }, 0) }, i + f.words - at));
    }
    if let Some(k) = phrase(say, |w| &w.when.workdays, low, i) {
        return Some((said(n, Unit::Week, WORK), i + k - at));
    }
    if let Some((days, k)) = week(say, low, i, false) {
        return Some((said(n, Unit::Week, days), i + k - at));
    }
    if let Some((p, k)) = one_of(say, |w| &w.when.parts, low, i) {
        return Some((Said { part: Some(PARTS[p]), ..said(n, Unit::Day, 0) }, i + k - at));
    }
    unit(say, w).map(|u| (said(n, u, 0), i + 1 - at))
}

/// "in 20 minutes", "dans 3 jours".
fn within(say: Say, low: &[String], at: usize, now: i64) -> Option<(Said, usize)> {
    let i = at + phrase(say, |w| &w.when.within, low, at)?;
    let today = Date::of(now);
    let on = |day: Date| Said { day: Some(day), ..Default::default() };
    let days = |n: i64, u: Unit| match u {
        Unit::Day => today.add(n),
        Unit::Week => today.add(7 * n),
        Unit::Month => today.add_months(n as i32),
        Unit::Year => today.add_months(12 * n as i32),
    };
    let time = |m: i64| Said { minutes: Some(minutes(now + m * 60)), ..on(Date::of(now + m * 60)) };
    // `3j`, "3 jours"
    let w = low.get(i)?;
    let digits = w.bytes().take_while(u8::is_ascii_digit).count();
    if let Some(u) = (1..4).contains(&digits).then(|| unit(say, &w[digits..])).flatten() {
        return Some((on(days(w[..digits].parse().ok()?, u)), i + 1 - at));
    }
    if let Some((n, u)) = number(say, w).and_then(|n| Some((n, unit(say, low.get(i + 1)?)?))) {
        return Some((on(days(n, u)), i + 2 - at));
    }
    span(say, low, i).map(|(m, n)| (time(m), i + n - at))
}
/// "20 minutes", "1h30", "half an hour": how many minutes, and how many words.
fn span(say: Say, low: &[String], i: usize) -> Option<(i64, usize)> {
    if let Some(x) = valued(say, |w| &w.when.spans).filter_map(|(m, p)| Some((m, fits(low, i, p)?))).max_by_key(|x| x.1) {
        return Some(x);
    }
    let w = low.get(i)?;
    let digits = w.bytes().take_while(u8::is_ascii_digit).count();
    if (1..4).contains(&digits) && digits < w.len() {
        let m = length(say, w).map(|s| s / 60).or_else(|| Time::read(say, w).filter(|t| t.pm.is_none() && t.sure).map(|t| t.h * 60 + t.m.unwrap_or(0)))?;
        return Some((m, 1));
    }
    let n = number(say, w)?;
    let of = low.get(i + 1)?;
    if has(say, |w| &w.minutes, of) {
        return Some((n, 2));
    }
    if !has(say, |w| &w.hours, of) {
        return None;
    }
    // "1 h 30", "2 hours 15 minutes"
    let more = low.get(i + 2).filter(|w| all_digits(w)).and_then(|w| w.parse::<i64>().ok()).filter(|m| *m < 60);
    let named = more.is_some() && low.get(i + 3).is_some_and(|w| has(say, |w| &w.minutes, w));
    Some((n * 60 + more.unwrap_or(0), 2 + more.is_some() as usize + named as usize))
}

/// Does "this evening" or "tonight" begin here?
pub(super) fn this(say: Say, low: &[String], at: usize) -> bool {
    let today = Date { y: 2026, m: 1, d: 1 };
    part_of_day(say, low, at, today, false).is_some_and(|s| s.0.day.is_some())
}
/// "this evening", or "evening" behind a day.
fn part_of_day(say: Say, low: &[String], at: usize, today: Date, beside: bool) -> Option<(Said, usize)> {
    let part = |i: usize| one_of(say, |w| &w.when.parts, low, i);
    let tonight = phrase(say, |w| &w.when.tonight, low, at).map(|n| (3, n));
    let this = || {
        let n = phrase(say, |w| &w.when.this, low, at)?;
        part(at + n).map(|(p, k)| (p, n + k))
    };
    if let Some((p, n)) = tonight.or_else(this) {
        return Some((Said { day: Some(today), part: Some(PARTS[p]), ..Default::default() }, n));
    }
    let (p, n) = part(at)?;
    if beside {
        return Some((Said { part: Some(PARTS[p]), ..Default::default() }, n));
    }
    // "at noon"
    (p == 1 && ends_with(say, |w| &w.at, &low[..at]) > 0).then(|| (Said { minutes: Some(PARTS[1]), ..Default::default() }, n))
}

/// "end of January", "mid-January", "à la fin du mois prochain": the next such day, and how many words.
fn part_of_month(say: Say, low: &[String], at: usize, today: Date) -> Option<(Date, usize)> {
    let on = |m: Date, d: i64| Date { d: (d as u8).min(m.month_len()), ..m };
    let this = Date { d: 1, ..today };
    let next = |m: u8, d: i64| (0..2).map(|i| on(Date::new(today.y + i, m, 1), d)).find(|x| *x >= today);
    if let Some((d, m)) = valued(say, |w| &w.when.ends).filter(|x| x.1.ends_with('-')).find_map(|(d, p)| Some((d, month(say, low[at].strip_prefix(p)?)?))) {
        return Some((next(m, d)?, 1));
    }
    let (d, n) = valued(say, |w| &w.when.ends).filter_map(|(d, p)| Some((d, fits(low, at, p)?))).max_by_key(|x| x.1)?;
    // "fin d'avril"
    let named = |i: usize| low.get(i).and_then(|w| month(say, w.split_once('\'').map_or(w, |x| x.1)));
    let mut i = at + n;
    if let Some(n) = phrase(say, |w| &w.when.next_month, low, i) {
        return Some((on(this.add_months(1), d), i + n - at));
    }
    if named(i).is_none() {
        i += phrase(say, |w| &w.when.article, low, i).unwrap_or(0);
        unit(say, low.get(i)?).filter(|u| *u == Unit::Month)?;
        i += 1;
        // "fin du mois de janvier"
        let of = phrase(say, |w| &w.when.of, low, i).unwrap_or(0);
        if named(i + of).is_none() {
            let coming = phrase(say, |w| &w.when.coming, low, i);
            let day = [0, 1].map(|k| on(this.add_months(k), d)).into_iter().find(|x| *x >= today && (coming.is_none() || x.m != today.m))?;
            return Some((day, i + coming.unwrap_or(0) - at));
        }
        i += of;
    }
    Some((next(named(i)?, d)?, i + 1 - at))
}

/// What stands between two times or days that are written as one word.
pub(super) const DASHES: [char; 2] = ['-', '–'];
/// "9:30-10:30"
fn halves(w: &str) -> Option<(&str, &str)> {
    let digits = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
    w.split_once(DASHES).filter(|(a, b)| digits(a) && digits(b) && !b.contains(DASHES))
}
/// The same line with this word in place of the one at `at`.
fn with(low: &[String], at: usize, w: &str) -> Vec<String> {
    low.iter().enumerate().map(|(i, x)| if i == at { w.into() } else { x.clone() }).collect()
}
/// One word, if it is nothing but that.
fn dash(low: &[String], at: usize) -> Option<usize> {
    low.get(at).filter(|w| DASHES.iter().any(|d| w.chars().eq([*d]))).map(|_| 1)
}
/// How many words are between a time or a day and the next one that it goes on to.
fn between(say: Say, low: &[String], at: usize, days: bool) -> Option<usize> {
    let n = dash(low, at).or_else(|| phrase(say, |w| &w.when.until, low, at)).or_else(|| phrase(say, |w| &w.when.through, low, at).filter(|_| days))?;
    // "le 5 et le 12"
    Some(n + phrase(say, |w| &w.when.article, low, at + n).filter(|_| days).unwrap_or(0))
}
/// From one time to another, "de 14h à 15h30" or "3-4pm": both, and how many words they take.
pub(super) fn times(say: Say, low: &[String], at: usize) -> Option<(i64, i64, usize)> {
    // An hour without a word for it, up to a time that ends in `words`.
    let hour = |w: &str, end: i64, words: &[String]| {
        let h: i64 = w.parse().ok().filter(|h| all_digits(w) && *h < 24)?;
        let pm = || say.iter().flat_map(|w| &w.pm).any(|p| words.join(" ").ends_with(p));
        // Nothing takes that long: "une table de 4 à 20h" is for four.
        [h * 60 + 720, h * 60].into_iter().enumerate().find(|(i, m)| (1..=540).contains(&(end - m)) && (*i == 1 || h < 12 && pm())).map(|x| x.1)
    };
    if let Some((a, b)) = halves(&low[at]) {
        let rest = with(&low[at..], 0, b);
        let (end, n, _) = time_at(say, &rest, 0).filter(|t| !t.2)?;
        let first = Time::read(say, a).filter(|t| t.sure).and_then(|t| t.minutes());
        return Some((first.or_else(|| hour(a, end, &rest[..n]))?, end, n));
    }
    if let Some((first, n, _)) = time_at(say, low, at).filter(|t| !t.2) {
        let n = n + between(say, low, at + n, false)?;
        return time_at(say, low, at + n).filter(|t| !t.2).map(|t| (first, t.0, n + t.1));
    }
    // "de 9 à 10h", but not "les 3 à 10h".
    ((at > 0).then(|| &low[at - 1]).is_some_and(|w| has(say, |w| &w.when.from, w))).then_some(())?;
    let n = 1 + between(say, low, at + 1, false)?;
    let (end, k, _) = time_at(say, low, at + n).filter(|t| !t.2)?;
    hour(&low[at], end, &low[at + n..at + n + k]).map(|m| (m, end, n + k))
}
/// From one day to another, "du 12 au 14 janvier" or "lundi et mardi": the first one, and how many words the two of them take.
pub(super) fn days(say: Say, low: &[String], at: usize, today: Date) -> Option<(Date, usize)> {
    // The last such day before the end, but nothing is over by now.
    let from = |d: u8, end: Date| {
        let m = if d <= end.d { end } else { Date { d: 1, ..end }.add_months(-1) };
        (d <= m.month_len()).then(|| Date { d, ..m }.max(today))
    };
    let number = |w: &str| nth(say, w).filter(|_| w.starts_with(|c: char| c.is_ascii_digit())).map(|x| x.0);
    // "12-14 janvier", "January 12-14"
    let after = month(say, &low[at]).is_some() as usize;
    if let Some((a, b)) = low.get(at + after).and_then(|w| halves(w)).and_then(|(a, b)| Some((number(a)?, b))) {
        let f = date(say, &with(low, at + after, b), at, today).filter(|f| f.month)?;
        return Some((from(a, f.day)?, f.words));
    }
    if often(say, low, at, today).is_some() {
        return None;
    }
    let day = |i: usize| date(say, low, i, today).map(|f| (f.day, f.words)).or_else(|| low.get(i).and_then(|_| day_at(say, low, i, today)).and_then(|(d, n, _)| Some((d?, n))));
    if let Some((first, n)) = day(at) {
        let n = n + between(say, low, at + n, true)?;
        return day(at + n).map(|x| (first, n + x.1));
    }
    let first = number(&low[at])?;
    let n = 1 + between(say, low, at + 1, true)?;
    let end = date(say, low, at + n, today).map(|f| (f.day, f.words)).or_else(|| {
        // "du 12 au 14": this can only be days.
        phrase(say, |w| &w.when.through, low, at + 1)?;
        Some((monthly(number(low.get(at + n)?)?, today).next()?, 1))
    })?;
    Some((from(first, end.0)?, n + end.1))
}
/// "en huit": how many days later than the day in front, and how many words.
pub(super) fn later(say: Say, low: &[String], at: usize) -> Option<(i64, usize)> {
    valued(say, |w| &w.when.later).filter_map(|(d, p)| Some((d, fits(low, at, p)?))).max_by_key(|x| x.1)
}

#[cfg(test)]
mod tests {
    use super::super::read;
    use super::*;
    use crate::every::Every;
    fn say(codes: &[&str]) -> Vec<&'static Words> {
        codes.iter().map(|c| crate::i18n::find(c).unwrap().words()).collect()
    }
    /// Thursday, 10:00.
    const DAY: Date = Date { y: 2026, m: 12, d: 24 };
    const NOW: i64 = 600;
    /// What is left of the text, how many days ahead, the time, and how often: `2w` is every second week, `w135` on Monday, Wednesday and Friday.
    fn told(lang: &str, text: &str) -> String {
        let Some(e) = read(&say(&["en", lang]), text, DAY.at(NOW), DAY, true) else { return "-".into() };
        let time = e.minutes.map_or(String::new(), |m| format!(" {}:{:02}", m / 60, m % 60));
        let often = e.every.map_or(String::new(), |x| {
            assert_eq!(x.from, e.day);
            let unit = ["d", "w", "m", "y"][UNITS.iter().position(|u| *u == x.unit).unwrap()];
            let days: String = (0..7).filter(|d| x.days >> d & 1 == 1).map(|d| (d + 1).to_string()).collect();
            format!(" {}{unit}{days}", if x.n == 1 { String::new() } else { x.n.to_string() })
        });
        let clock = |m: i64| format!("{}:{:02}", m / 60, m % 60);
        let often = e.round.map_or(often.clone(), |r| format!("{often} /{}{}", clock(r.n as i64), r.hours.map_or(String::new(), |h| format!(" {}-{}", clock(h.0), clock(h.1)))));
        format!("{}|{}{}{time}{often}", e.title, if e.named { "+" } else { "" }, e.day.days() - DAY.days())
    }
    fn check(lang: &str, all: &[(&str, &str)]) {
        let wrong: Vec<_> = all.iter().filter_map(|(text, want)| Some(told(lang, text)).filter(|got| got != want).map(|got| format!("{text}: {got}, not {want}"))).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
    #[test]
    fn dates() {
        check(
            "fr",
            &[
                ("Payer le loyer le 5", "Payer le loyer|+12"),
                ("Payer le loyer le 5 à 9 h", "Payer le loyer|+12 9:00"),
                ("Payer le loyer le 24", "Payer le loyer|+0"),
                ("Impôts le 1er mars", "Impôts|+67"),
                ("Impôts le 1er", "Impôts|+8"),
                ("Dentiste le 14 janvier à 15h30", "Dentiste|+21 15:30"),
                ("Dentiste lundi 28 décembre 9h", "Dentiste|+4 9:00"),
                ("Dentiste lundi 28 à 9h", "Dentiste|+4 9:00"),
                ("Dentiste 14 janv.", "Dentiste|+21"),
                ("Dentiste le 14 fevr 2027", "Dentiste|+52"),
                ("Contrôle technique le 3 aout 2027 à 8h", "Contrôle technique|+222 8:00"),
                ("Payer EDF 12/01", "Payer EDF|+19"),
                ("Payer EDF le 12/01/2027", "Payer EDF|+19"),
                ("Payer EDF avant le 5", "Payer EDF|+12"),
                ("Rendre les livres pour le 5 janvier", "Rendre les livres|+12"),
                ("Envoyer le dossier 2027-01-12", "Envoyer le dossier|+19"),
                ("Le 5 janvier rendre les livres", "rendre les livres|+12"),
                ("Le 5 du mois payer le loyer", "Le 5 du mois payer le loyer|0"),
                ("Dentiste lundi prochain à 9h", "Dentiste|+4 9:00"),
                ("Appeler la banque la semaine prochaine", "Appeler la banque|+4"),
                ("Faire le bilan le mois prochain", "Faire le bilan|+8"),
                ("Loyer le premier du mois", "Loyer|+8"),
                ("Demain à 9h : appeler la mairie", "appeler la mairie|+1 9:00"),
                ("Relancer Paul après demain", "Relancer Paul|+2"),
                ("Envoyer le rapport d'ici à lundi 17h", "Envoyer le rapport|+4 17:00"),
                ("Préparer la réunion de lundi", "Préparer la réunion|+4"),
                ("Préparer la réunion de lundi pour demain", "Préparer la réunion de lundi|+1"),
                ("Ranger ce week-end", "Ranger|+2"),
            ],
        );
        check(
            "en",
            &[
                ("Pay rent on the 5th", "Pay rent|+12"),
                ("Pay rent on the 5th at 9am", "Pay rent|+12 9:00"),
                ("Dentist January 14 3pm", "Dentist|+21 15:00"),
                ("Dentist on jan 14th, 2027", "Dentist|+21"),
                ("Dentist 14 January", "Dentist|+21"),
                ("Taxes 4/15", "Taxes|+112"),
                ("Taxes 31/3", "Taxes|+97"),
                ("Dentist next monday 3pm", "Dentist|+4 15:00"),
                ("Call the bank next week", "Call the bank|+4"),
                ("Return the books by the 5th", "Return the books|+12"),
            ],
        );
    }
    #[test]
    fn what_comes_again() {
        check(
            "fr",
            &[
                ("Payer le loyer le 5 à 9 h tous les mois", "Payer le loyer|+12 9:00 m"),
                ("Payer le loyer tous les mois le 5", "Payer le loyer|+12 m"),
                ("Payer le loyer le 5 de chaque mois", "Payer le loyer|+12 m"),
                ("Payer le loyer tous les 5 du mois à 9h", "Payer le loyer|+12 9:00 m"),
                ("Payer le loyer tous les 5", "Payer le loyer|+12 m"),
                ("Loyer chaque 1er du mois", "Loyer|+8 m"),
                ("Payer le loyer tous les mois", "Payer le loyer|0 m"),
                ("Facture d'eau tous les 3 mois le 15", "Facture d'eau|+22 3m"),
                ("Médicament tous les jours à 8h", "Médicament|0 8:00 d"),
                ("Médicament chaque matin", "Médicament|0 9:00 d"),
                ("Arroser les plantes tous les 3 jours", "Arroser les plantes|0 3d"),
                ("Arroser les plantes tous les trois jours", "Arroser les plantes|0 3d"),
                ("Sortir les poubelles tous les mardis à 20h", "Sortir les poubelles|+5 20:00 w2"),
                ("Sortir les poubelles chaque mardi soir", "Sortir les poubelles|+5 19:00 w2"),
                ("Sortir les poubelles un mardi sur deux", "Sortir les poubelles|+5 2w2"),
                ("Réunion une semaine sur deux lundi 10h", "Réunion|+4 10:00 2w"),
                ("Réunion toutes les 2 semaines le lundi à 10h", "Réunion|+4 10:00 2w"),
                ("Sport tous les lundis et jeudis à 19h", "Sport|+0 19:00 w14"),
                ("Sport les lundis, mercredis et vendredis 19h", "Sport|+1 19:00 w135"),
                ("Lundi à 8h sport", "sport|+4 8:00"),
                ("Pointer tous les jours ouvrés 9h", "Pointer|+0 9:00 w12345"),
                ("Cantine du lundi au vendredi", "Cantine|+0 w12345"),
                ("Anniversaire de Léa le 14 mars tous les ans", "Anniversaire de Léa|+80 y"),
                ("Fête nationale tous les 14 juillet", "Fête nationale|+202 y"),
                ("Tous les lundis réunion d'équipe 10h", "réunion d'équipe|+4 10:00 w1"),
                ("Piscine à partir du 5 janvier tous les mercredis", "Piscine|+13 w3"),
                ("Sauvegarde une fois par semaine le dimanche", "Sauvegarde|+3 w"),
            ],
        );
        check(
            "en",
            &[
                ("Pay rent on the 5th of every month", "Pay rent|+12 m"),
                ("Pay rent every month on the 5th at 9am", "Pay rent|+12 9:00 m"),
                ("Pay rent every 5th", "Pay rent|+12 m"),
                ("Pay rent on the first of every month", "Pay rent|+8 m"),
                ("Pay rent monthly", "Pay rent|0 m"),
                ("Take the bins out every tuesday 8pm", "Take the bins out|+5 20:00 w2"),
                ("Take the bins out every other tuesday", "Take the bins out|+5 2w2"),
                ("Gym on mondays and thursdays 7pm", "Gym|+0 19:00 w14"),
                ("Pills daily 8am", "Pills|0 8:00 d"),
                ("Stand-up every weekday at 9am", "Stand-up|+0 9:00 w12345"),
                ("Water the plants every 3 days", "Water the plants|0 3d"),
                ("Lea's birthday every 14 march", "Lea's birthday|+80 y"),
                ("Walk every evening", "Walk|0 19:00 d"),
            ],
        );
    }
    #[test]
    fn from_now_on() {
        check(
            "fr",
            &[
                ("Sortir le gâteau dans 20 minutes", "Sortir le gâteau|+0 10:20"),
                ("Sortir le gâteau dans 20min", "Sortir le gâteau|+0 10:20"),
                ("Rappeler Luc dans une heure", "Rappeler Luc|+0 11:00"),
                ("Rappeler Luc dans 1h30", "Rappeler Luc|+0 11:30"),
                ("Rappeler Luc dans 1 h 30", "Rappeler Luc|+0 11:30"),
                ("Rappeler Luc dans une demi-heure", "Rappeler Luc|+0 10:30"),
                ("Rappeler Luc dans 15 heures", "Rappeler Luc|+1 1:00"),
                ("Relancer le client dans 3 jours", "Relancer le client|+3"),
                ("Relancer le client dans 3 jours à 14h", "Relancer le client|+3 14:00"),
                ("Relancer le client dans deux semaines", "Relancer le client|+14"),
                ("Relancer le client d'ici un mois", "Relancer le client|+31"),
                ("Ranger dans 2 cartons", "Ranger dans 2 cartons|0"),
                ("Ranger dans un carton demain", "Ranger dans un carton|+1"),
            ],
        );
        check(
            "en",
            &[
                ("Call Sam in 20 minutes", "Call Sam|+0 10:20"),
                ("Call Sam in an hour", "Call Sam|+0 11:00"),
                ("Call Sam in 2 hours 15 minutes", "Call Sam|+0 12:15"),
                ("Call Sam in half an hour", "Call Sam|+0 10:30"),
                ("Call Sam in 2 weeks", "Call Sam|+14"),
                ("Get wed in Vegas", "Get wed in Vegas|0"),
            ],
        );
    }
    #[test]
    fn parts_of_the_day() {
        check(
            "fr",
            &[
                ("Appeler maman ce soir", "Appeler maman|+0 19:00"),
                ("Appeler maman ce soir à 8h", "Appeler maman|+0 20:00"),
                ("Appeler maman demain matin", "Appeler maman|+1 9:00"),
                ("Appeler maman demain matin à 8h", "Appeler maman|+1 8:00"),
                ("Appeler maman demain après-midi à 3h", "Appeler maman|+1 15:00"),
                ("Appeler maman samedi midi", "Appeler maman|+2 12:00"),
                ("Appeler maman samedi midi à 12h30", "Appeler maman|+2 12:30"),
                ("Appeler maman cet après-midi", "Appeler maman|+0 14:00"),
                ("Appeler maman demain dans l’après-midi", "Appeler maman|+1 14:00"),
                ("Manger à midi", "Manger|0 12:00"),
                ("Prendre le train à 8h du soir", "Prendre le train|0 20:00"),
                ("Vol 3h du matin", "Vol|0 3:00"),
                ("Vol à 3h", "Vol|0 3:00"),
                ("Préparer le repas de midi", "Préparer le repas de midi|0"),
                ("Repasser la robe du soir", "Repasser la robe du soir|0"),
            ],
        );
        check(
            "en",
            &[
                ("Call mum tonight", "Call mum|+0 19:00"),
                ("Call mum tomorrow morning", "Call mum|+1 9:00"),
                ("Call mum tomorrow evening 8:30", "Call mum|+1 20:30"),
                ("Lunch at noon", "Lunch|0 12:00"),
            ],
        );
    }
    #[test]
    fn ordinary_words_stay() {
        let all = [
            "Appeler Sam",
            "Finir le jeu",
            "Aller à la mer",
            "Acheter 5 pommes",
            "Réserver une table pour 4",
            "Lire 20 pages",
            "Changer les 4 pneus",
            "Un jour peut-être",
            "Chaque chose en son temps",
            "Trier tous les documents",
            "Relire tous les 2 dossiers",
            "Sauvegarder chaque jeu",
            "Classer la facture du 12/11",
            "Relire le compte rendu du 5 janvier",
            "Faire 2h de vélo",
            "Faire 3h d'escalade",
            "Réviser 2h maths",
            "Arriver le premier",
            "Profiter de chaque minute",
            "Chaque heure compte",
            "Regarder l'écran toutes les 2 minutes",
            "Respirer toutes les 30 secondes",
            "Appeler le 3939",
            "Vendre la Clio de 2012",
            "Boire 1/2 litre d'eau",
            "Installer la version 1.2.3",
            "Aller au ciné voir mars attaque",
            "Le 5 à 7",
            "Second souffle",
            "Regarder les 5 saisons",
        ];
        check("fr", &all.map(|t| (t, [t, "|0"].concat())).iter().map(|(t, w)| (*t, w.as_str())).collect::<Vec<_>>());
        let all = [
            "Weekly report",
            "Read the daily news",
            "Every second counts",
            "Every hour counts",
            "Make the most of every minute",
            "Watch the 5th element",
            "Plan a day out",
            "Buy 2 tickets",
            "Give 5/8 of it to Sam",
        ];
        check("en", &all.map(|t| (t, [t, "|0"].concat())).iter().map(|(t, w)| (*t, w.as_str())).collect::<Vec<_>>());
    }
    #[test]
    fn by_the_clock() {
        check(
            "fr",
            &[
                ("Boire de l'eau toutes les 2 heures", "Boire de l'eau|0 /2:00"),
                ("Boire de l'eau toutes les 2h", "Boire de l'eau|0 /2:00"),
                ("Boire de l'eau toutes les heures", "Boire de l'eau|0 /1:00"),
                ("Boire de l'eau chaque heure", "Boire de l'eau|0 /1:00"),
                ("Me lever une fois par heure", "Me lever|0 /1:00"),
                ("Regarder au loin toutes les 20 min", "Regarder au loin|0 /0:20"),
                ("Regarder au loin toutes les 20min", "Regarder au loin|0 /0:20"),
                ("M'étirer toutes les demi-heures", "M'étirer|0 /0:30"),
                ("M'étirer toutes les 1h30", "M'étirer|0 /1:30"),
                ("Aérer toutes les trois heures", "Aérer|0 /3:00"),
                ("Boire toutes les 2 heures de 9h à 18h", "Boire|0 9:00 /2:00 9:00-18:00"),
                ("Boire de 9h à 18h toutes les 2 heures", "Boire|0 9:00 /2:00 9:00-18:00"),
                ("Boire toutes les heures entre 9h et 18h30", "Boire|0 9:00 /1:00 9:00-18:30"),
                ("Boire toutes les heures 9h-18h", "Boire|0 9:00 /1:00 9:00-18:00"),
                ("Toutes les heures de 9h à 18h : boire", "boire|0 9:00 /1:00 9:00-18:00"),
                ("Boire toutes les 2 heures de 9h à 18h en semaine", "Boire|+0 9:00 w12345 /2:00 9:00-18:00"),
                ("Boire toutes les 2 heures à 14h", "Boire|0 14:00 /2:00"),
                ("Boire toutes les 2 heures demain", "Boire|+1 /2:00"),
            ],
        );
        check(
            "en",
            &[
                ("Drink water every 2 hours", "Drink water|0 /2:00"),
                ("Drink water every other hour", "Drink water|0 /2:00"),
                ("Stretch every hour from 9am to 6pm", "Stretch|0 9:00 /1:00 9:00-18:00"),
                ("Stretch every half an hour", "Stretch|0 /0:30"),
                ("Stretch every half hour", "Stretch|0 /0:30"),
                ("Look away every 20 minutes between 9am and 5:30pm", "Look away|0 9:00 /0:20 9:00-17:30"),
            ],
        );
        check("de", &[("Drink water every 2 stunden", "Drink water|0 /2:00")]);
        // An event of the calendar has one place on its day: there the words stay.
        let e = read(&say(&["en", "fr"]), "Boire toutes les 2 heures de 9h à 18h", DAY.at(NOW), DAY, false).unwrap();
        assert_eq!((e.title.as_str(), e.minutes, e.round), ("Boire toutes les 2 heures de 9h à 18h", Some(540), None));
    }
    #[test]
    fn on_the_day_itself() {
        // Asked for on a Thursday, "every Thursday" begins today.
        assert_eq!(told("fr", "Marché tous les jeudis"), "Marché|+0 w4");
        let e = read(&say(&["en", "fr"]), "Piscine tous les jeudis", DAY.at(NOW), DAY.add(1), false).unwrap();
        assert_eq!((e.day, e.every), (DAY.add(7), Some(Every::new(1, Unit::Week, 0b1000, DAY.add(7)))), "on the page of another day it counts from there");
    }
    #[test]
    fn asking_for_something() {
        use super::super::{jot, reminder};
        assert_eq!(reminder("remind me to call Sam at 5pm"), Some("call Sam at 5pm"));
        assert_eq!(reminder("Reminder: call Sam"), Some("call Sam"));
        assert_eq!((reminder("todo"), reminder("todo "), reminder("todos call")), (None, None, None));
        assert_eq!((jot("Note: the code is 12"), jot("note down the code"), jot("notepad x"), jot("note")), (Some(("the code is 12", true)), Some(("the code", false)), None, None));
    }
    /// From one time or day to another. The first one counts, and the title keeps both.
    #[test]
    fn from_then_to_then() {
        check(
            "fr",
            &[
                ("Réunion 9h30-10h30", "Réunion 9h30-10h30|0 9:30"),
                ("Réunion de 14 h à 15 h 30 demain", "Réunion de 14 h à 15 h 30|+1 14:00"),
                ("Réunion lundi 14h - 15h", "Réunion 14h - 15h|+4 14:00"),
                ("Réunion de 9 à 17h lundi", "Réunion de 9 à 17h|+4 9:00"),
                ("Appeler Paul entre 14h et 16h", "Appeler Paul entre 14h et 16h|0 14:00"),
                ("Vacances du 12 au 14 janvier", "Vacances du 12 au 14 janvier|+19"),
                ("Vacances du 30 décembre au 2 janvier", "Vacances du 30 décembre au 2 janvier|+6"),
                ("Congés du 28 au 3 janvier", "Congés du 28 au 3 janvier|+4"),
                // It has begun already.
                ("Congés du 20 au 27 décembre", "Congés du 20 au 27 décembre|+0"),
                ("Congés du 12 au 14", "Congés du 12 au 14|+19"),
                ("Réserver 12-14 janvier", "Réserver 12-14 janvier|+19"),
                ("Payer le 5 et le 12", "Payer le 5 et le 12|+12"),
                ("Stage de lundi à mercredi", "Stage de lundi à mercredi|+4"),
                ("Dentiste le 12 - 14h", "Dentiste|+19 14:00"),
                // None of these is one.
                ("Cours du lundi au vendredi à 8h", "Cours|+0 8:00 w12345"),
                ("Réserver une table de 4 à 20h", "Réserver une table de 4|0 20:00"),
                ("Compter 2h à 3h de route", "Compter 2h à 3h de route|0"),
                ("Lire les chapitres 3 et 5", "Lire les chapitres 3 et 5|0"),
                ("Compter de 1 à 10", "Compter de 1 à 10|0"),
                ("Match 3-2 demain", "Match 3-2|+1"),
                ("Billets 12.50-13.50", "Billets 12.50-13.50|0"),
                ("Rapport 2024-2025", "Rapport 2024-2025|0"),
            ],
        );
        check(
            "en",
            &[
                ("Meeting tomorrow 3-4pm", "Meeting 3-4pm|+1 15:00"),
                ("Lunch 12-1pm", "Lunch 12-1pm|0 12:00"),
                ("Shift 9-5pm", "Shift 9-5pm|0 9:00"),
                ("Meeting between 3 and 4pm", "Meeting between 3 and 4pm|0 15:00"),
                ("Trip January 12-14", "Trip January 12-14|+19"),
                ("Trip from monday to wednesday", "Trip from monday to wednesday|+4"),
                ("Standup monday to friday at 9am", "Standup|+0 9:00 w12345"),
                ("Buy 2-3 apples tomorrow", "Buy 2-3 apples|+1"),
            ],
        );
        // From one to five at night they would be lengths.
        for (a, b) in (5 * 12..24 * 12).flat_map(|a| (a + 1..24 * 12).step_by(7).map(move |b| (a * 5, b * 5))) {
            let (x, y) = (format!("{}h{:02}", a / 60, a % 60), format!("{}h{:02}", b / 60, b % 60));
            for title in [format!("Point {x}-{y}"), format!("Point de {x} à {y}"), format!("Point entre {x} et {y}"), format!("Point {} – {}", x.replace('h', ":"), y.replace('h', ":"))] {
                let e = read(&say(&["en", "fr"]), &format!("{title} demain"), DAY.at(NOW), DAY, false).unwrap();
                assert_eq!((e.title, e.minutes, e.day), (title, Some(a), DAY.add(1)));
            }
        }
    }
    #[test]
    fn parts_of_a_month() {
        check(
            "fr",
            &[
                ("Payer le loyer à la fin du mois", "Payer le loyer|+7"),
                ("Payer avant la fin du mois", "Payer|+7"),
                ("Loyer tous les mois à la fin du mois", "Loyer|+7 m"),
                ("Bilan fin janvier à 9h", "Bilan|+38 9:00"),
                ("Bilan fin d'avril", "Bilan|+127"),
                ("Bilan à la fin du mois de mars", "Bilan|+97"),
                ("Bilan fin du mois prochain", "Bilan|+38"),
                ("Loyer au début du mois", "Loyer|+8"),
                ("Rendu mi-janvier", "Rendu|+22"),
                ("Lire le rapport de fin janvier", "Lire le rapport de fin janvier|0"),
                ("Regarder la fin du film", "Regarder la fin du film|0"),
                ("Fin de semaine tranquille", "Fin de semaine tranquille|0"),
            ],
        );
        check("en", &[("Pay rent at the end of the month", "Pay rent|+7"), ("Report end of next month", "Report|+38"), ("Report mid-january", "Report|+22")]);
        // Whatever day it is, it is the next one, and the last day of the month.
        for today in (0..800).map(|i| DAY.add(i)) {
            for (m, name) in ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"].iter().enumerate() {
                let day = read(&say(&["en", "fr"]), &format!("Bilan fin {name}"), today.at(NOW), today, false).unwrap().day;
                assert!(day >= today && day.days() - today.days() < 366 && day.m as usize == m + 1 && day.d == day.month_len(), "{today:?} {name} {day:?}");
            }
        }
    }
    #[test]
    fn a_week_after_that_day() {
        check(
            "fr",
            &[
                ("Dentiste lundi en huit à 9h", "Dentiste|+11 9:00"),
                ("Cinéma 20h samedi en huit", "Cinéma|+9 20:00"),
                ("Dentiste mardi en quinze", "Dentiste|+19"),
                ("Demain en huit appeler Léa", "appeler Léa|+8"),
                ("Dentiste lundi dans quinze jours", "Dentiste|+18"),
                ("Dentiste dans quinze jours", "Dentiste|+15"),
            ],
        );
        for (today, name) in (0..7).map(|i| DAY.add(i)).flat_map(|d| ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"].map(|n| (d, n))) {
            let on = |t: String| read(&say(&["en", "fr"]), &t, today.at(NOW), today, false).unwrap().day.days();
            let plain = on(format!("Dentiste {name}"));
            assert_eq!([on(format!("Dentiste {name} en huit")), on(format!("Dentiste {name} en quinze"))], [plain + 7, plain + 14]);
        }
    }
}
