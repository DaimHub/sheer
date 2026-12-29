//! What the clock on the bar opens: the month, what is planned on a day, and a line to add to it.
use super::home::tab_hue;
use crate::state::*;
use crate::ui::*;
use smooth_core::date::{clock, minutes, Date};
use smooth_core::i18n::{capital, long_date, month_year, tr, weekday_short};
use smooth_core::{rect, Rect};

const W: f32 = 384.0;
const PAD: f32 = 18.0;
const NAMES: f32 = 24.0;
const WEEK: f32 = 40.0;
const DAY: f32 = 34.0;
const ROW: f32 = 40.0;
/// Of a day with more than that the rest is only counted.
const MOST: usize = 5;

fn first(st: &State) -> Date {
    let monday = st.cfg.general.week_starts_monday;
    if st.month { Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday)
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let one = Date::new(st.day.y, st.day.m, 1);
    ((one.days() - first(st).days()) as usize + one.month_len() as usize).div_ceil(7)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let rows = st.agenda(st.day).len().clamp(1, MOST) as f32;
    let y = PAD + HEAD + 6.0 + NAMES + weeks(st) as f32 * WEEK + 6.0 + DAY + rows * ROW + 8.0 + ROW + PAD;
    (W, y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let mut a = ui.p.area().inset(PAD, PAD);
    let step = |n: i64| Some(Act::Day(if st.month { st.day.add_months(n as i32) } else { st.day.add(n * 7) }));
    let set = Some(Act::Open(What::Settings(Page::Feeds)));
    let mut head = ui.rounds(a.cut_top(HEAD), &[(g::LEFT, tr("Earlier"), step(-1)), (g::RIGHT, tr("Later"), step(1)), (g::SETTINGS, tr("Settings"), set)]);
    a.cut_top(6.0);
    let title = capital(&month_year(st.day));
    let mut t = head.cut_left((ui.p.measure(&title, 20.0, 700) + 26.0).min(head.w));
    ui.spot(t.inset(-6.0, 5.0), tr("Whole month"), 17.0, Act::Month).role = Role::Toggle(st.month);
    ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(18.0), 10.0, c.dim);
    ui.names(t, &title, "", c.dim);
    month(ui, &mut a);
    a.cut_top(6.0);
    let mut day = a.cut_top(DAY);
    if st.day != today {
        let w = (ui.p.measure(tr("Today"), 13.0, 600).ceil() + 28.0).max(68.0);
        ui.button(day.cut_right(w).inset(0.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    ui.text(&capital(&long_date(st.day)), day.inset(4.0, 0.0), 14.0, 600, c.text);
    plans(ui, &mut a);
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field_said(a.cut_top(ROW), Field::Agenda, hint, Some(g::ADD), 13.0, &super::todo::event(st, st.draft(Field::Agenda)));
}

/// What is to be done has the colour of its list.
fn hue(st: &State, own: &Option<Mine>) -> smooth_core::color::Color {
    if matches!(own, Some(Mine::Todo(_))) {
        st.dyed(st.deep, tab_hue(st, Tab::Todo)).accent
    } else {
        st.deep.accent
    }
}

fn month(ui: &mut Ui, a: &mut Rect) {
    let (st, c, today, first) = (ui.st, ui.c, ui.st.today(), first(ui.st));
    for (i, r) in a.cut_top(NAMES).columns(7, 4.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 12.0, 400, c.faint);
    }
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(WEEK).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, ROW_CORNER, c.text);
            } else if d == today {
                ui.p.stroke(q, ROW_CORNER, 1.5, c.accent);
            }
            let col = if on {
                c.on_text
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 14.0, 600, col);
            let plans = st.agenda(d);
            let n = plans.len().min(3);
            for (k, e) in plans[..n].iter().enumerate() {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_text } else { hue(st, &e.4) });
            }
            ui.spot(q, &long_date(d), ROW_CORNER, Act::Day(d)).role = Role::Radio(on);
        }
    }
}

fn plans(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(ROW).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(MOST).enumerate() {
        let mut r = a.cut_top(ROW).inset(0.0, 2.0);
        ui.plate(r, ROW_CORNER, c.card);
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let todo = own.and_then(|o| if let Mine::Todo(k) = o { Some((k, &st.todos[k])) } else { None });
        let past = todo.is_some_and(|t| t.1.done) || if all_day { st.day < st.today() } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 8.0, r.y + 9.0, 3.0, r.h - 18.0), 1.5, if past { c.faint } else { hue(st, own) });
        r.cut_left(20.0);
        let when = match (all_day, todo) {
            (true, None) => tr("All day").to_string(),
            (true, _) => tr("To do").to_string(),
            _ => clock(minutes(*start), st.h24()),
        };
        ui.text(&when, r.cut_left(62.0), 13.0, 600, c.dim);
        if let Some((k, t)) = todo {
            let b = r.cut_right(32.0).center(26.0, 26.0);
            ui.dyed(tab_hue(st, Tab::Todo), |ui| super::todo::tick(ui, title, b, t.done));
            ui.spot(b, title, 8.0, Act::TodoDone(k)).role = Role::Toggle(t.done);
        }
        if let Some(Mine::Event(k)) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
            if st.own[*k].every.is_some() {
                // It goes with all the days it is on.
                ui.p.icon(g::REPEAT, r.cut_right(18.0), 11.0, c.faint);
            }
        }
        if i == MOST - 1 && list.len() > MOST {
            let more = format!("+{}", list.len() - MOST);
            ui.right(&more, r.cut_right(ui.p.measure(&more, 12.0, 600) + 14.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
}
