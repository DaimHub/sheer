//! Windows that were open before, and sets of them: the screens in small, a list, and the button that brings them back.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::date::{minutes, Date};
use smooth_core::desk::{Desk, Seat};
use smooth_core::i18n::{capital, long_date, plural, tr};
use smooth_core::keys::{Chord, Does, Row};
use smooth_core::{rect, Rect};
use smooth_platform::keys;
use smooth_platform::util::to_local;

const W: f32 = 456.0;
const PAD: f32 = 20.0;
const HEAD: f32 = 46.0;
/// The last session and the nine spaces.
const RAIL: f32 = 38.0;
const ROW: f32 = 42.0;
/// So many windows are in view, and half of one more: there is something to scroll.
const ROWS: f32 = 4.5;
const EMPTY: f32 = 132.0;
const FIELD: f32 = 36.0;
const FOOT: f32 = 38.0;
const GAP: f32 = 12.0;

pub fn windows(n: usize) -> String {
    plural(n as u64, "window", "windows")
}
/// `Yesterday, 23:12`.
pub fn when(st: &State, utc: i64) -> String {
    let at = to_local(utc);
    let (day, today) = (Date::of(at), st.today());
    let name = if day == today {
        tr("Today").into()
    } else if day.add(1) == today {
        tr("Yesterday").into()
    } else {
        capital(&long_date(day))
    };
    format!("{name}, {}", st.clock(minutes(at)))
}

/// All screens together: left, top, width, height.
fn bounds(d: &Desk) -> [f32; 4] {
    let edge = |i: usize, far: bool| d.screens.iter().map(move |s| s.area[i] + if far { s.area[i + 2] } else { 0 });
    let (l, t) = (edge(0, false).min().unwrap_or(0) as f32, edge(1, false).min().unwrap_or(0) as f32);
    let (r, b) = (edge(0, true).max().unwrap_or(0) as f32, edge(1, true).max().unwrap_or(0) as f32);
    [l, t, (r - l).max(1.0), (b - t).max(1.0)]
}
/// Screens on top of each other take more of the panel than screens side by side.
fn map_height(d: &Desk) -> f32 {
    let [.., w, h] = bounds(d);
    ((W - 2.0 * (PAD + 14.0)) * h / w + 24.0).clamp(120.0, 196.0).round()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let list = match st.desks.shown().filter(|d| !d.seats.is_empty()) {
        Some(d) => map_height(d) + GAP + (d.seats.len() as f32).min(ROWS) * ROW,
        None => EMPTY,
    };
    let name = if matches!(st.desks.shelf, Shelf::New(_)) { FIELD + GAP } else { 0.0 };
    (W, (PAD + HEAD + GAP + RAIL + GAP + list + name + GAP + FOOT + PAD - 4.0).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desks;
    let n = d.shown().map_or(0, |x| x.seats.len());
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 4.0;
    let mut head = a.cut_top(HEAD);
    ui.icon_button(rect(head.right() - 26.0, head.y - 4.0, 30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(34.0);
    if let Shelf::Past(i) = d.shelf {
        // Sessions before this one are to the left, as on a line of time.
        let ways = [(i > 0, g::RIGHT, tr("The session after it"), i.saturating_sub(1)), (i + 1 < d.kept.past.len(), g::LEFT, tr("The session before it"), i + 1)];
        for (on, glyph, label, to) in ways.into_iter().filter(|_| d.kept.past.len() > 1) {
            let b = head.cut_right(30.0);
            let b = rect(b.x, b.y - 4.0, 30.0, 30.0);
            if on {
                ui.icon_button(b, glyph, label, Act::Desk(OnDesk::Show(Shelf::Past(to))));
            } else {
                // It keeps its place, so that the other one stays under the pointer.
                ui.p.icon(glyph, b, 14.0, c.faint.alpha(0.5 * c.faint.a));
            }
        }
    }
    let (title, sub) = match d.shelf {
        Shelf::Past(_) => (tr("Pick up where you left off").to_string(), d.shown().map_or(tr("Nothing to bring back yet").into(), |x| format!("{} · {}", when(st, x.at), windows(n)))),
        Shelf::Space(s) => (d.space(s).map_or(String::new(), |x| x.name.clone()), format!("{} · {}", tr("Space {}").replace("{}", &s.to_string()), windows(n))),
        Shelf::New(s) => {
            let own = st.cfg.chords(Does::Space).first().map(|c| Chord { key: c.key + s as u16, ..*c }.show(Row::One, keys::name));
            let keep = own.map_or(tr("Keep it as space {}").into(), |k| tr("Keep it as space {}, for {keys}").replace("{keys}", &k));
            (tr("What is open now").into(), keep.replace("{}", &s.to_string()))
        }
    };
    ui.text(&title, rect(head.x, head.y, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&sub, rect(head.x, head.y + 26.0, head.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(GAP);
    rail(ui, a.cut_top(RAIL));
    a.cut_top(GAP);

    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(GAP);
    if let Shelf::New(s) = d.shelf {
        ui.field(a.cut_bottom(FIELD), Field::Space, &tr("Space {}").replace("{}", &s.to_string()), Some(g::EDIT), 13.0);
        a.cut_bottom(GAP);
    }
    match d.shown().filter(|_| n > 0) {
        Some(x) => {
            map(ui, a.cut_top(map_height(x)), x);
            a.cut_top(GAP);
            ui.out.body = Some((a, n as f32 * ROW));
        }
        None => ui.empty(a, g::WINDOW, tr("No windows"), if matches!(d.shelf, Shelf::Past(_)) { tr("After a restart, what was open waits here") } else { "" }),
    }

    if let Some(r) = d.running() {
        // The button has become as wide as the work is long, and fills up.
        let label = tr("Stop");
        let w = (ui.p.measure(label, 13.0, 600) + 36.0).max(92.0);
        ui.button(foot.cut_right(w), None, label, Kind::Quiet, Act::Desk(OnDesk::Stop));
        foot.cut_right(6.0);
        let done = foot.w * r.resume.back() as f32 / r.resume.len().max(1) as f32;
        let label = tr("{} of {} are back").replacen("{}", &r.resume.back().to_string(), 1).replacen("{}", &r.resume.len().to_string(), 1);
        for (x, w, back, ink) in [(done, foot.w - done, c.track, c.text), (0.0, done, c.accent, c.on_accent)] {
            ui.p.clip(rect(foot.x + x, foot.y, w, foot.h));
            ui.p.fill(foot, SOFT, back);
            ui.center(&label, foot, 13.0, 600, ink);
            ui.p.unclip();
        }
        ui.spot(foot, &label, SOFT, Act::None).glow = None;
        return;
    }
    if let (Shelf::Space(s), true) = (d.shelf, d.asks) {
        for (label, kind, act) in [(tr("Delete"), Kind::Normal, OnDesk::Forget(s)), (tr("Keep"), Kind::Quiet, OnDesk::Show(d.shelf))] {
            let w = (ui.p.measure(label, 13.0, 600) + 36.0).max(92.0);
            ui.button(foot.cut_right(w), None, label, kind, Act::Desk(act));
            foot.cut_right(6.0);
        }
        return ui.text(tr("Delete this space?"), foot.inset(4.0, 0.0), 13.0, 600, c.warn);
    }
    if let Shelf::Space(s) = d.shelf {
        for (glyph, label, act) in [(g::DELETE, tr("Delete this space"), OnDesk::Forget(s)), (g::REFRESH, tr("Replace it with what is open now"), OnDesk::Show(Shelf::New(s)))] {
            ui.icon_button(foot.cut_left(38.0), glyph, label, Act::Desk(act)).tip = Some(label.into());
            foot.cut_left(4.0);
        }
    }
    let mut last = |label: &str, kind, act| {
        let w = (ui.p.measure(label, 13.0, 600) + 36.0).max(92.0);
        ui.button(foot.cut_right(w), None, label, kind, act);
        foot.cut_right(6.0);
    };
    let (some, all) = (d.wanted(), windows(d.wanted()));
    match d.shelf {
        // Nothing has been restarted yet, but there is something to begin with.
        Shelf::Past(_) if n == 0 => match (1..10).find(|n| d.space(*n).is_none()) {
            Some(free) => last(tr("Keep what is open"), Kind::Primary, Act::Desk(OnDesk::Show(Shelf::New(free)))),
            None => last(tr("Close"), Kind::Normal, Act::Close),
        },
        _ if some == 0 => last(tr("Close"), Kind::Normal, Act::Close),
        Shelf::New(s) => last(tr("Save"), Kind::Primary, Act::Desk(OnDesk::Keep(s))),
        Shelf::Space(_) => last(&tr("Open {}").replace("{}", &all), Kind::Primary, Act::Desk(OnDesk::Open)),
        Shelf::Past(i) => {
            last(&tr("Reopen {}").replace("{}", &all), Kind::Primary, Act::Desk(OnDesk::Open));
            if i == 0 && d.offer(&st.cfg).is_some() {
                last(tr("Not now"), Kind::Quiet, Act::Desk(OnDesk::Later));
            }
        }
    }
}

/// The last session, and a place for each space: its number is the one on the keyboard.
fn rail(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desks;
    ui.p.fill(r, 13.0, c.well);
    let mut a = r.inset(3.0, 3.0);
    let label = tr("Session");
    let first = a.cut_left(ui.p.measure(label, 12.5, 600) + 42.0);
    a.cut_left(3.0);
    let on = matches!(d.shelf, Shelf::Past(_));
    if on {
        ui.p.fill(first, 10.0, c.raised);
    }
    let ink = if on { c.text } else { c.dim };
    let mut q = first.inset(11.0, 0.0);
    ui.p.icon(g::HISTORY, q.cut_left(14.0), 13.0, ink);
    q.cut_left(6.0);
    ui.text(label, q, 12.5, if on { 600 } else { 400 }, ink);
    ui.spot(first, label, 10.0, Act::Desk(OnDesk::Show(Shelf::Past(0)))).role = Role::Radio(on);
    for (n, cell) in (1u8..).zip(a.columns(9, 3.0)) {
        let space = d.space(n);
        let on = matches!(d.shelf, Shelf::Space(s) | Shelf::New(s) if s == n);
        if on {
            ui.p.fill(cell, 10.0, c.raised);
        }
        ui.center(&n.to_string(), cell, 12.5, if space.is_some() { 600 } else { 400 }, if on || space.is_some() { c.text } else { c.faint });
        if space.is_some() {
            ui.p.circle(cell.cx(), cell.bottom() - 5.0, 1.6, c.accent);
        }
        let (name, to) = match space {
            Some(s) => (s.name.clone(), Shelf::Space(n)),
            None => (tr("Keep what is open here").into(), Shelf::New(n)),
        };
        let s = ui.spot(cell, &format!("{n}: {name}"), 10.0, Act::Desk(OnDesk::Show(to)));
        s.role = Role::Radio(on);
        s.tip = Some(name);
    }
}

/// Where each screen goes, and with it everything on it.
fn scale(d: &Desk, r: Rect) -> impl Fn([i32; 4]) -> Rect {
    let [l, t, w, h] = bounds(d);
    let k = (r.w / w).min(r.h / h);
    let (x, y) = (r.cx() - w * k / 2.0, r.cy() - h * k / 2.0);
    move |a| rect(x + (a[0] as f32 - l) * k, y + (a[1] as f32 - t) * k, a[2] as f32 * k, a[3] as f32 * k)
}
/// The part of `r` that is in `s`.
fn within(r: Rect, s: Rect) -> Rect {
    let (x, y) = (r.x.max(s.x), r.y.max(s.y));
    rect(x, y, (r.right().min(s.right()) - x).max(0.0), (r.bottom().min(s.bottom()) - y).max(0.0))
}
/// How much of `r` lies behind `front`, 0–1.
fn covered(r: Rect, front: Rect) -> f32 {
    let both = within(r, front);
    both.w * both.h / (r.w * r.h).max(1.0)
}

/// The screens in small, with the windows on them. A click leaves one out.
fn map(ui: &mut Ui, r: Rect, d: &Desk) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let to = scale(d, r.inset(14.0, 12.0));
    let busy = st.desks.running().is_some();
    let paper = if c.dark { c.solid.mix(c.text, 0.24) } else { Color::WHITE };
    for (n, screen) in d.screens.iter().enumerate() {
        let s = to(screen.area).inset(1.5, 1.5);
        ui.p.fill(s, 7.0, c.well);
        // Every window has its picture somewhere: in its middle, or at the edge of the screen when nothing is left of
        // the middle.
        let (mut front, mut below) = (Vec::<(usize, Rect, Option<Rect>)>::new(), vec![]);
        for (i, w) in d.seats.iter().enumerate().filter(|(_, w)| w.screen == n) {
            let q = if w.maximised { s.inset(1.5, 1.5) } else { within(to(w.place).inset(0.75, 0.75), s.inset(1.5, 1.5)) };
            let there = !w.minimised && q.w >= 8.0 && q.h >= 6.0 && front.iter().all(|f| covered(q, f.1) < 0.85);
            let size = (q.w.min(q.h) * 0.5).clamp(9.0, 26.0);
            let picture = Some(q.center(size, size)).filter(|m| there && front.iter().all(|f| covered(*m, f.1) < 0.35));
            if picture.is_none() {
                below.push(i);
            }
            if there {
                front.push((i, q, picture));
            }
        }
        for (i, q, picture) in front.into_iter().rev() {
            let on = !st.desks.without.contains(&i);
            if on {
                // Nothing shines through a window.
                ui.p.fill(q, 5.0, paper);
            }
            ui.p.stroke(q, 5.0, 1.0, c.line);
            if let Some(m) = picture {
                small(ui, &d.seats[i].app, m, if on { 1.0 } else { 0.3 });
            }
            spot(ui, q, i, &d.seats[i], on, busy);
        }
        let size: f32 = 13.0;
        let step = (size + 5.0).min((s.w - 8.0) / below.len().max(1) as f32);
        let from = s.cx() - (step * below.len() as f32 - (step - size)) / 2.0;
        for (k, i) in below.into_iter().enumerate() {
            let on = !st.desks.without.contains(&i);
            let q = rect(from + k as f32 * step, s.bottom() - size - 5.0, size, size);
            small(ui, &d.seats[i].app, q, if on { 1.0 } else { 0.3 });
            spot(ui, q.inset(-2.0, -2.0), i, &d.seats[i], on, busy);
        }
    }
}
fn small(ui: &Ui, app: &str, r: Rect, alpha: f32) {
    match ui.st.icon(app) {
        Some(b) => ui.p.image_fit(&b, r, alpha),
        None => letter(ui.p, &ui.c, &ui.st.app_name(app), r),
    }
}
fn spot(ui: &mut Ui, r: Rect, i: usize, w: &Seat, on: bool, busy: bool) {
    let act = if busy { Act::None } else { Act::Desk(OnDesk::Pick(i)) };
    let name = ui.st.app_name(&w.app);
    let s = ui.spot(r, &name, 5.0, act);
    s.glow = s.glow.filter(|_| !busy);
    s.role = Role::Toggle(on);
    s.tip = Some(if w.title.is_empty() { name } else { w.title.clone() });
}

/// What a window shows besides its title: the app, and where the document or folder is.
fn about(st: &State, w: &Seat) -> String {
    let name = st.app_name(&w.app);
    if w.open.is_empty() {
        name
    } else {
        format!("{name} · {}", w.open)
    }
}
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desks;
    let Some(x) = d.shown() else { return };
    let mut a = ui.p.area();
    for (i, w) in x.seats.iter().enumerate() {
        let r = a.cut_top(ROW);
        let hit = rect(r.x, r.y + 1.0, r.w, ROW - 2.0);
        let on = !d.without.contains(&i);
        let title = if w.title.is_empty() { st.app_name(&w.app) } else { w.title.clone() };
        let state = d.running().map(|run| run.of.iter().position(|k| *k == i).map(|k| run.resume.is_back(k)));
        if state.is_none() {
            ui.spot(hit, &title, ROW_CORNER, Act::Desk(OnDesk::Pick(i))).role = Role::Toggle(on);
        }
        let mut q = r.inset(8.0, 0.0);
        ui.picture(&IconRef::App(w.app.clone()), q.cut_left(26.0).center(26.0, 26.0));
        q.cut_left(11.0);
        let mut end = q.cut_right(24.0);
        match state {
            None => ui.tick(i, end.center(20.0, 20.0), on),
            Some(Some(Some(true))) => ui.p.icon(g::CHECK, end, 14.0, c.good),
            Some(Some(None)) => ui.p.ring(end.cx(), end.cy(), 6.0, 2.2, 0.25, c.accent, c.track),
            Some(Some(Some(false))) => {
                let label = tr("Did not come");
                end = rect(end.right() - ui.p.measure(label, 11.5, 400) - 4.0, end.y, ui.p.measure(label, 11.5, 400) + 4.0, end.h);
                q.w = end.x - q.x;
                ui.right(label, end, 11.5, 400, c.warn);
            }
            // Left out.
            Some(None) => {}
        }
        q.cut_right(10.0);
        let ink = if on { (c.text, c.dim) } else { (c.dim, c.faint) };
        ui.text(&title, rect(q.x, q.y + 4.0, q.w, 19.0), 13.0, 600, ink.0);
        ui.text(&about(st, w), rect(q.x, q.y + 22.0, q.w, 16.0), 11.5, 400, ink.1);
    }
}

/// A line in Home, as long as nobody has decided about the last session.
pub const CARD: f32 = 56.0;
pub fn card(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(d) = st.desks.offer(&st.cfg) else { return };
    ui.card(r);
    ui.spot(r, tr("Pick up where you left off"), CORNER, Act::Desk(OnDesk::Show(Shelf::Past(0))));
    let mut a = r.inset(12.0, 0.0);
    let b = a.cut_left(32.0).center(32.0, 32.0);
    ui.p.fill(b, 16.0, c.accent.alpha(0.18));
    ui.p.icon(g::HISTORY, b, 15.0, c.accent);
    a.cut_left(12.0);
    ui.icon_button(a.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Not now"), Act::Desk(OnDesk::Later));
    a.cut_right(6.0);
    ui.text(tr("Pick up where you left off"), rect(a.x, a.y + 10.0, a.w, 20.0), 13.5, 600, c.text);
    ui.text(&format!("{} · {}", when(st, d.at), windows(d.seats.len())), rect(a.x, a.y + 29.0, a.w, 17.0), 12.0, 400, c.dim);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_screens_fit_into_the_picture() {
        use smooth_core::desk::Screen;
        let screen = |area| Screen { area, ..Default::default() };
        let d = Desk { screens: vec![screen([0, 0, 3840, 2160]), screen([640, 2160, 2560, 720])], ..Default::default() };
        let r = rect(10.0, 10.0, 400.0, 144.0);
        let to = scale(&d, r);
        let (a, b) = (to(d.screens[0].area), to(d.screens[1].area));
        assert!((b.bottom() - r.bottom()).abs() < 0.1 && (a.y - r.y).abs() < 0.1, "as high as it goes");
        assert!((a.cx() - r.cx()).abs() < 0.1 && (b.cx() - r.cx()).abs() < 0.1);
        assert!((a.bottom() - b.y).abs() < 0.1, "one below the other");
        assert_eq!(within(rect(0.0, 0.0, 10.0, 10.0), rect(5.0, 5.0, 10.0, 10.0)), rect(5.0, 5.0, 5.0, 5.0));
        assert_eq!(covered(rect(0.0, 0.0, 10.0, 10.0), rect(0.0, 0.0, 5.0, 20.0)), 0.5);
        assert_eq!(covered(rect(0.0, 0.0, 10.0, 10.0), rect(20.0, 0.0, 5.0, 5.0)), 0.0);
        // Nothing at all does no harm.
        let _ = scale(&Desk::default(), r)([0, 0, 1, 1]);
    }
}
