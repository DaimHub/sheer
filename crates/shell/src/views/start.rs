//! Start and search are one panel: typing turns the first into the second.
use super::bar;
use crate::layout::resting;
use crate::search::verb;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{capital, day_month, tr, weekday};
use smooth_core::{rect, Rect};
use smooth_platform::util::to_local;

const PAD: f32 = 18.0;
/// The line one writes in, with nothing around it, and what is below it up to the first apps.
const LOOK: f32 = 46.0;
const AIR: f32 = 14.0;
/// The buttons in its last row, and what is above them.
const FOOT: f32 = 36.0;
const RECENT: f32 = 60.0;
const HEAD: f32 = 34.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

/// Start comes out of the apps, and they stay where they are: at its foot, or above it when the bar is up there. When panels
/// float it is on its own.
fn apart(st: &State, mut a: Rect) -> (Rect, Option<Rect>) {
    if st.cfg.bar.floating_panels {
        return (a, None);
    }
    let row = if st.edge() == Edge::Bottom { a.cut_bottom(bar::H) } else { a.cut_top(bar::H) };
    (a, Some(row))
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let (w, h) = own_size(st, ctx);
    if st.cfg.bar.floating_panels {
        return (w, h);
    }
    (w.max(bar::size(st, sh, ctx, Island::Apps).0), (h + bar::H).min(ctx.h - 24.0))
}
fn own_size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + LOOK + AIR + list + 12.0 + 20.0 + PAD);
    }
    let list = match st.start {
        // With many pins they scroll, and what was open lately comes after them.
        Shows::Pins => length(st).min(3.0 * TILE + HEAD + 2.0 * RECENT),
        // The last row is cut, so that it is clear there is more below.
        _ => length(st).min(4.4 * TILE),
    };
    (640.0, (PAD + LOOK + AIR + list + AIR + FOOT + PAD - 4.0).min(ctx.h - 24.0))
}
/// How long all of the list is.
fn length(st: &State) -> f32 {
    let rows = |n: usize| n.div_ceil(COLS).max(1) as f32 * TILE;
    match st.start {
        Shows::Pins => rows(pinned(st).len()) + if recent(st) > 0 { HEAD + recent(st).div_ceil(2) as f32 * RECENT } else { 0.0 },
        _ => rows(st.apps.len()),
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let (a, row) = apart(st, ui.p.area());
    inside(ui, a.inset(PAD, PAD));
    let Some(r) = row else { return };
    let y = if st.edge() == Edge::Bottom { r.y } else { r.bottom() - 1.0 };
    ui.p.fill(rect(r.x + PAD, y, r.w - PAD * 2.0, 1.0), 0.5, c.line);
    let w = bar::size(st, ui.p.shared(), ui.ctx, Island::Apps).0;
    bar::dock(ui, rect(r.x + (r.w - w) * resting(st, Island::Apps), r.y, w, r.h));
}
fn inside(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    look(ui, a.cut_top(LOOK));
    a.cut_top(AIR);
    if searching(st) {
        return results(ui, a);
    }
    let foot = rect(a.x, a.bottom() - FOOT + 4.0, a.w, FOOT);
    a.cut_bottom(FOOT - 4.0 + AIR);
    ui.out.body = Some((a, length(st)));
    ends(ui, foot);
}
/// Where one writes: no more than a line across the glass, which lights up as soon as there is something in it.
fn look(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let label = tr("Find an app, a file or a word on the web");
    let s = ui.spot(r, label, SOFT, Act::Field(Field::Search));
    (s.role, s.glow) = (Role::Field, None);
    let mut a = r.inset(6.0, 0.0);
    a.cut_bottom(4.0);
    ui.p.icon(g::SEARCH, a.cut_left(22.0), 17.0, c.text);
    a.cut_left(12.0);
    let key = a.cut_right(ui.p.measure("Esc", 12.0, 600).ceil() + 16.0).center(ui.p.measure("Esc", 12.0, 600).ceil() + 16.0, 24.0);
    ui.p.fill(key, 8.0, c.track);
    ui.center("Esc", key, 12.0, 600, c.dim);
    ui.spot(key, tr("Close"), 8.0, Act::Close);
    a.cut_right(12.0);
    ui.edit(a, Field::Search, label, 18.0);
    let lit = ui.turns("line", searching(st));
    ui.p.fill(rect(r.x, r.bottom() - 1.0, r.w, 1.0), 0.5, c.line.mix(c.faint, lit));
}
/// The last row: what the list shows on the left, and on the right what is about the computer.
fn ends(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    // Restarting and shutting down are behind a menu, so that no single click does that.
    let computer = [
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Off))),
    ];
    for (glyph, label, act) in computer.into_iter().rev() {
        let r = a.cut_right(FOOT);
        ui.p.icon(glyph, r, 16.0, c.text);
        ui.spot(r, label, FOOT / 2.0, act).tip = Some(label.into());
        a.cut_right(4.0);
    }
    a.cut_right(8.0);
    if st.start == Shows::Choose {
        let done = a.cut_left(ui.p.measure(tr("Done"), 13.0, 600).ceil() + 36.0);
        ui.button(done.inset(0.0, 1.0), None, tr("Done"), Kind::Primary, Act::Start(Shows::Pins));
        a.cut_left(12.0);
        return ui.text(tr("Tick the apps you want here"), a, 13.0, 400, c.dim);
    }
    let first = if st.start == Shows::All { (g::BACK, tr("Pinned apps"), Shows::Pins) } else { (g::APPS, tr("All apps"), Shows::All) };
    for (glyph, label, to) in [first, (g::PIN, tr("Choose apps"), Shows::Choose)] {
        let mut r = a.cut_left(ui.p.measure(label, 13.0, 600).ceil() + 46.0);
        ui.spot(r, label, FOOT / 2.0, Act::Start(to));
        r.cut_left(12.0);
        ui.p.icon(glyph, r.cut_left(16.0), 14.0, c.dim);
        r.cut_left(8.0);
        ui.text(label, r, 13.0, 600, c.text);
        a.cut_left(4.0);
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(4)
    } else {
        0
    }
}

/// `chosen`: apps are being chosen, and whether this one is.
fn tile(ui: &mut Ui, r: Rect, id: &str, chosen: Option<bool>) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    let act = chosen.map_or_else(|| Act::Launch(id.into()), |on| Act::StartPin(id.into(), !on));
    let words = rect(q.x + 1.0, q.bottom() - 28.0, q.w - 2.0, 20.0);
    let cut = ui.p.measure(&name, 12.0, 600) > words.w;
    let s = ui.spot(q, &name, 16.0, act);
    s.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    s.tip = cut.then(|| name.clone());
    if let Some(on) = chosen {
        s.role = Role::Toggle(on);
    }
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 21.0, q.y + 10.0, 42.0, 42.0));
    ui.center(&name, words, 12.0, 600, ui.c.text);
    if let Some(on) = chosen {
        ui.tick(id, rect(q.right() - 28.0, q.y + 6.0, 20.0, 20.0), on);
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let pins = pinned(st);
    if st.start != Shows::Pins {
        for row in st.apps.chunks(COLS) {
            for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
                tile(ui, r, &app.id, (st.start == Shows::Choose).then(|| pins.contains(&app.id)));
            }
        }
        return;
    }
    if pins.is_empty() {
        ui.text(tr("Nothing is pinned yet. “Choose apps” below changes that"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, id, None);
        }
    }
    if recent(st) == 0 {
        return;
    }
    ui.text(tr("Open lately"), a.cut_top(HEAD).inset(6.0, 0.0), 13.0, 600, c.dim);
    for row in st.recent[..recent(st)].chunks(2) {
        for ((name, path, at), r) in row.iter().zip(a.cut_top(RECENT).columns(2, 8.0)) {
            let mut r = r.inset(0.0, 3.0);
            ui.plate(r, ROW_CORNER, c.card);
            let about = about(st, path, *at);
            let s = ui.spot(r, name, ROW_CORNER, Act::Url(path.clone()));
            s.alt = Act::Open(What::Menu(Menu::File(path.clone())));
            s.detail = about.clone();
            r.cut_left(13.0);
            ui.picture(&IconRef::File(path.clone()), r.cut_left(30.0).center(28.0, 28.0));
            r.cut_left(12.0);
            r.cut_right(12.0);
            ui.text(name, rect(r.x, r.cy() - 19.0, r.w, 20.0), 13.0, 600, c.text);
            ui.text(&about, rect(r.x, r.cy() + 1.0, r.w, 17.0), 12.0, 400, c.dim);
        }
    }
}
/// When a file was open, and the folder it is in.
fn about(st: &State, path: &str, utc: i64) -> String {
    let at = to_local(utc);
    let (day, today) = (Date::of(at), st.today());
    let when = if day >= today {
        st.clock(minutes(at))
    } else if day.add(1) == today {
        tr("Yesterday").into()
    } else if day.add(7) > today {
        capital(weekday(day.weekday()))
    } else {
        capital(&day_month(day))
    };
    let folder = std::path::Path::new(path).parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy();
    if folder.is_empty() {
        when
    } else {
        format!("{when} · {folder}")
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let foot = a.cut_bottom(20.0);
    let verb = st.results.get(st.selected).map_or(tr("Open"), |h| verb(&h.act));
    let (some, admin) = (!st.results.is_empty(), st.results.get(st.selected).is_some_and(|h| h.more.iter().any(|m| matches!(m.2, Act::Admin(_)))));
    ui.keys(foot, &[(some, tr("Enter"), verb), (admin, &format!("Ctrl + {}", tr("Enter")), tr("As administrator")), (st.results.len() > 1, "↑ ↓", tr("Choose"))]);
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        match st.draft(Field::Search).trim() {
            "=" => ui.empty(a, g::CALC, tr("Type a calculation"), tr("15% of 80, 80+20%, 2*(3+4)")),
            q => ui.empty(a, g::SEARCH, tr("Nothing found"), q),
        }
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.plate = Some((q, ROW_CORNER));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), ROW_CORNER, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 12.0, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 12.0, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 14.0, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 12.0, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, verb, Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, ROW_CORNER, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_say_when_they_were_open_and_where_they_are() {
        let mut st = State::new(Default::default(), Default::default());
        // What was open is counted in UTC, and the clock here need not be.
        let utc = smooth_platform::util::now();
        st.now = to_local(utc);
        let day = 86400;
        let said = |days: i64, path: &str| about(&st, path, utc - days * day);
        assert_eq!(said(0, r"C:\Users\Ada\Documents\list.txt"), format!("{} · Documents", st.clock(minutes(st.now))));
        assert_eq!(said(1, r"C:\Users\Ada\Desktop\list.txt"), "Yesterday · Desktop");
        assert_eq!(said(3, r"C:\list.txt"), capital(weekday(st.today().add(-3).weekday())));
        assert_eq!(said(40, r"D:\a\b.txt"), format!("{} · a", capital(&day_month(st.today().add(-40)))));
    }
}
