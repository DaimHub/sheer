//! What is to be done, in words and as a row of the list.
use crate::state::*;
use crate::ui::*;
use smooth_core::date::{minutes, Date};
use smooth_core::every::{Every, Round, Unit, WORK};
use smooth_core::i18n::{capital, day_month, tr, weekday, weekday_short};
use smooth_core::quickadd;
use smooth_core::store::{Todo, MORNING};
use smooth_core::{rect, Rect};

/// What somebody has written, as it is understood.
pub fn read(st: &State, text: &str) -> Option<Todo> {
    let asked = quickadd::reminder(text);
    let mut e = quickadd::parse_todo(asked.unwrap_or(text), st.now, st.today())?;
    if asked.is_some() {
        e.title = capital(&e.title);
    }
    Some(Todo::new(e, st.now))
}
/// `today`, `Fri`, `January 5`.
fn day(st: &State, d: Date) -> String {
    let ahead = d.days() - st.today().days();
    match ahead {
        0 => tr("today").into(),
        1 => tr("tomorrow").into(),
        -1 => tr("yesterday").into(),
        2..=6 => weekday_short(d.weekday()).into(),
        // Far away it could be the one of any year.
        _ if ahead.abs() > 300 => format!("{} {}", day_month(d), d.y),
        _ => day_month(d),
    }
}
/// `9:00`, `tomorrow 9:00`, `January 5`.
pub fn when(st: &State, t: &Todo) -> String {
    let Some(at) = t.at() else { return String::new() };
    let (d, time) = (Date::of(at), st.clock(minutes(at)));
    match t.timed() {
        true if d == st.today() => time,
        true => format!("{} {time}", day(st, d)),
        false => day(st, d),
    }
}
/// `every month`, `every Monday, Thursday`.
pub fn often(e: &Every) -> String {
    let some = |form: &str| form.replace("{}", &e.n.to_string());
    match (e.unit, e.n) {
        (Unit::Day, 1) => tr("every day").into(),
        (Unit::Day, _) => some(tr("every {} days")),
        (Unit::Week, 1) if e.days == WORK => tr("on working days").into(),
        (Unit::Week, 1) if e.days != 0 => {
            let days: Vec<_> = (0..7).filter(|d| e.days >> d & 1 == 1).map(weekday).collect();
            tr("every {}").replace("{}", &days.join(", "))
        }
        (Unit::Week, 1) => tr("every week").into(),
        (Unit::Week, _) => some(tr("every {} weeks")),
        (Unit::Month, 1) => tr("every month").into(),
        (Unit::Month, _) => some(tr("every {} months")),
        (Unit::Year, 1) => tr("every year").into(),
        (Unit::Year, _) => some(tr("every {} years")),
    }
}
/// `every 2 hours`, `every hour, 9:00–18:00`.
pub fn round(st: &State, r: &Round) -> String {
    let often = match r.n {
        60 => tr("every hour").to_string(),
        n if n % 60 == 0 => tr("every {} hours").replace("{}", &(n / 60).to_string()),
        n => tr("every {} minutes").replace("{}", &n.to_string()),
    };
    r.hours.map_or(often.clone(), |(from, to)| format!("{often}, {}–{}", st.clock(from), st.clock(to)))
}
/// Both: `9:00 · every month`. Nothing without a time.
pub fn about(st: &State, t: &Todo) -> String {
    let every = t.bell.as_ref().and_then(|b| b.every.as_ref()).map(often);
    let round = t.bell.as_ref().and_then(|b| b.round.as_ref()).map(|r| round(st, r));
    [Some(when(st, t)), round, every].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}
/// What an event is understood as, while it is being written below the calendar.
pub fn event(st: &State, text: &str) -> String {
    let Some(e) = quickadd::parse(text, st.now, st.day).filter(|e| e.named || e.minutes.is_some() || e.every.is_some()) else { return String::new() };
    let at = [(e.day != st.day).then(|| day(st, e.day)), e.minutes.map(|m| st.clock(m))].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let at = if at.is_empty() { day(st, e.day) } else { at };
    [Some(at), e.every.as_ref().map(often)].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}
/// Moments to put something off to, and what they are called.
pub fn later(st: &State) -> Vec<(String, i64)> {
    let (now, today) = (st.now - st.now.rem_euclid(60), st.today());
    let named = |name: &str, d: Date, m: i64| (format!("{name}, {}", st.clock(m)), d.at(m));
    let monday = today.week_start(true).add(7);
    let mut v = vec![(tr("In 10 minutes").to_string(), now + 600), (tr("In an hour").to_string(), now + 3600)];
    if minutes(now) < EVENING - 60 {
        v.push(named(tr("This evening"), today, EVENING));
    }
    v.push(named(tr("Tomorrow"), today.add(1), MORNING));
    if monday != today.add(1) {
        v.push(named(&capital(weekday(0)), monday, MORNING));
    }
    v
}
const EVENING: i64 = 19 * 60;

pub fn tick(ui: &mut Ui, what: impl std::hash::Hash, r: Rect, done: bool) {
    ui.tick(what, r.center(20.0, 20.0), done);
}

pub const ROW: f32 = 36.0;
pub fn row(ui: &mut Ui, r: Rect, i: usize) {
    let (st, c) = (ui.st, ui.c);
    let t = &st.todos[i];
    let (mut r, shows) = ui.settles(t.text.as_str(), r);
    ui.p.shows = shows;
    let hit = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
    if st.editing == Some(i) {
        ui.p.fill(hit, ROW_CORNER, c.track);
    }
    let when = when(st, t);
    let s = ui.spot(hit, &t.text, ROW_CORNER, Act::TodoDone(i));
    s.role = Role::Toggle(t.done);
    s.detail = about(st, t);
    s.alt = Act::Open(What::Menu(Menu::Todo(i)));
    r.cut_left(8.0);
    tick(ui, &t.text, r.cut_left(20.0), t.done);
    r.cut_left(10.0);
    ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
    if let Some(at) = t.at() {
        let late = !t.done && if t.timed() { at <= st.now } else { Date::of(at) < st.today() };
        let col = if late {
            c.warn
        } else if !t.done && Date::of(at) == st.today() {
            c.dim
        } else {
            c.faint
        };
        let w = ui.p.measure(&when, 12.0, 400).ceil() + 2.0;
        ui.right(&when, r.cut_right(w), 12.0, 400, col);
        if t.bell.as_ref().is_some_and(|b| b.every.is_some() || b.round.is_some()) {
            r.cut_right(5.0);
            ui.p.icon(g::REPEAT, r.cut_right(12.0), 11.0, col);
        }
        r.cut_right(8.0);
    }
    ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
    ui.p.shows = 1.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let mut st = State::new(Default::default(), Default::default());
        // Thursday.
        st.now = Date::new(2026, 12, 24).at(600);
        st.day = st.today();
        st
    }
    #[test]
    fn in_words() {
        let st = state();
        let say = |text: &str| about(&st, &read(&st, text).unwrap());
        assert_eq!(say("Milk"), "");
        assert_eq!(say("Call Sam 3pm"), "15:00");
        assert_eq!(say("Call Sam 9am"), "tomorrow 9:00");
        assert_eq!(say("Call Sam on saturday"), "Sat");
        assert_eq!(say("Rent on the 5th of every month at 9am"), "January 5 9:00 · every month");
        assert_eq!(say("Bins every other tuesday"), "Tue · every 2 weeks");
        assert_eq!(say("Gym on mondays and thursdays 7pm"), "19:00 · every Monday, Thursday");
        assert_eq!(say("Stand-up every weekday 11am"), "11:00 · on working days");
        assert_eq!(say("Taxes 1/4/2028"), "January 4 2028");
        assert_eq!(say("remind me to water the plants every 3 days"), "today · every 3 days");
        assert_eq!(read(&st, "remind me to call Sam at 5pm").unwrap().text, "Call Sam");
    }
    #[test]
    fn an_event_says_how_it_is_understood() {
        let mut st = state();
        let on = |st: &State, text: &str| event(st, text);
        assert_eq!((on(&st, "Lunch"), on(&st, "Lunch 13:00"), on(&st, "Lunch tomorrow 13:00")), ("".into(), "13:00".into(), "tomorrow 13:00".into()));
        st.day = st.today().add(1);
        assert_eq!((on(&st, "Lunch tomorrow"), on(&st, "Lunch today"), on(&st, "Gym every friday")), ("tomorrow".into(), "today".into(), "tomorrow · every Friday".into()));
    }
    #[test]
    fn put_off_to() {
        let mut st = state();
        let d = st.today();
        let names = |st: &State| later(st).into_iter().map(|l| l.0).collect::<Vec<_>>();
        assert_eq!(names(&st), ["In 10 minutes", "In an hour", "This evening, 19:00", "Tomorrow, 9:00", "Monday, 9:00"]);
        assert_eq!(later(&st).into_iter().map(|l| l.1).collect::<Vec<_>>(), [d.at(610), d.at(660), d.at(1140), d.add(1).at(540), d.add(4).at(540)]);
        // On Sunday evening Monday is tomorrow.
        st.now = d.add(3).at(1200);
        assert_eq!(names(&st), ["In 10 minutes", "In an hour", "Tomorrow, 9:00"]);
    }
}
