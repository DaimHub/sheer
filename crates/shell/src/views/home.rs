//! The pill's main panel: music, timer, things kept.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::color::{hue, Color};
use smooth_core::date::{countdown, minutes};
use smooth_core::i18n::{capital, long_date, tr};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Between, Rect};

const W: f32 = 464.0;
const PAD: f32 = 20.0;
const HEAD: f32 = 56.0;
const MUSIC: f32 = 124.0;
const TIMER: f32 = 80.0;
const TABS: f32 = 38.0;
/// The list lies on a card, which keeps this distance around it.
const LIST: f32 = 244.0;
const RIM: f32 = 6.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.memos, Tab::Memos), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let h = &st.cfg.home;
    let mut y = PAD + HEAD + 12.0;
    if st.desks.offer(&st.cfg).is_some() {
        y += super::desk::CARD + 10.0;
    }
    if h.media && st.track.is_some() {
        y += MUSIC + 10.0;
    }
    if !st.downloads.going.is_empty() {
        y += super::downloads::CARD + 10.0;
    }
    if h.timer {
        y += TIMER + 10.0;
    }
    if tab(st).is_some() {
        y += TABS + 10.0 + LIST + 10.0;
    }
    (W, (y + PAD - 12.0).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    a.cut_top(12.0);
    ui.round(head.cut_right(40.0).center(40.0, 40.0), g::SETTINGS, tr("Settings"), false, Act::Open(What::Settings(Page::General)));
    head.cut_right(10.0);
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(40.0).center(40.0, 40.0);
        ui.dyed(super::own_hue(st, &What::Update), |ui| ui.round(b, g::DOWNLOAD, &tr("Update to {}").replace("{}", &r.version.to_string()), true, Act::Open(What::Update)).glow = None);
        head.cut_right(10.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 46.0, 700) + 4.0;
    ui.right(&time, head.cut_right(w), 46.0, 700, c.text);
    head.cut_right(12.0);
    ui.text(&greeting(st), rect(head.x + 2.0, head.y + 5.0, head.w, 26.0), 20.0, 700, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x + 2.0, head.y + 31.0, head.w, 18.0), 13.0, 400, c.dim);

    if st.desks.offer(&st.cfg).is_some() {
        let r = a.cut_top(super::desk::CARD);
        ui.dyed(super::own_hue(st, &What::Desk), |ui| super::desk::card(ui, r));
        a.cut_top(10.0);
    }
    if h.media && st.track.is_some() {
        media(ui, a.cut_top(MUSIC));
        a.cut_top(10.0);
    }
    if !st.downloads.going.is_empty() {
        let r = a.cut_top(super::downloads::CARD);
        ui.dyed(super::own_hue(st, &What::Downloads), |ui| super::downloads::card(ui, r));
        a.cut_top(10.0);
    }
    if h.timer {
        let r = a.cut_top(TIMER);
        ui.dyed(hue::AMBER, |ui| timer(ui, r));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Memos => (tr("Notes"), 0),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(TABS), &items);
        a.cut_top(10.0);
        let r = a.cut_top(LIST);
        // Notifications are cards themselves.
        let cards = on == Tab::Notes && rows(st, on) > 0;
        if !cards {
            ui.card(r);
        }
        let mut list = if cards { r } else { r.inset(RIM, RIM) };
        a.cut_top(10.0);
        if on == Tab::Todo {
            let said = super::todo::read(st, st.draft(Field::Todo)).map_or(String::new(), |t| super::todo::about(st, &t));
            let glyph = if st.editing.is_some() { g::EDIT } else { g::ADD };
            let r = list.cut_bottom(40.0);
            ui.dyed(tab_hue(st, on), |ui| ui.field_said(r, Field::Todo, tr("To do: rent on the 5th, every month"), Some(glyph), 13.0, &said));
            list.cut_bottom(6.0);
        }
        if on == Tab::Memos {
            ui.field(list.cut_bottom(40.0), Field::Jot, tr("Begin a new note"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Memos => ui.empty(list, g::MEMO, tr("No notes yet"), tr("What you write is kept here")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let extra = if on == Tab::Todo { 0.0 } else { 34.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app);
    ui.p.fill_gradient(r, CORNER, &[(0.0, tint.alpha(0.44)), (1.0, tint.alpha(0.10))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(100.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 18.0, 1.0),
        None => {
            ui.p.fill(cover, 18.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(48.0, 48.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 18.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(16.0);
    a.cut_right(6.0);
    let mut top = a.cut_top(41.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y + 1.0, top.w, 21.0), 16.0, 700, c.text);
    ui.text(artist, rect(top.x, top.y + 22.0, top.w, 18.0), 13.0, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 16.0, 700).max(ui.p.measure(artist, 13.0, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(38.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 2.0, a.w, 16.0);
        let bar = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 3.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(6.0), 6.0), 3.0, c.text);
        if t.can_seek {
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 12.0, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 12.0, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(142.0, 38.0);
    let [p, k, n] = [(0.0, 34.0), (52.0, 38.0), (108.0, 34.0)].map(|(x, w)| rect(m.x + x, m.cy() - w / 2.0, w, w));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 19.0, c.text);
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 16.0, c.on_text);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 19.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

/// The ring is the button: it starts the time of focus, and holds what runs.
fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(13.0, 0.0);
    let ring = a.cut_left(54.0).center(54.0, 54.0);
    a.cut_left(13.0);
    a.cut_right(3.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        ui.p.ring(ring.cx(), ring.cy(), 23.0, 7.0, left / t.total.max(1) as f32, c.mark, c.track);
        let (glyph, label) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.p.icon(glyph, ring, 15.0, c.text);
        ui.spot(ring, label, 27.0, Act::TimerPause);
        ui.round(a.cut_right(40.0).center(40.0, 40.0), g::CLOSE, tr("End"), false, Act::TimerStop);
        a.cut_right(10.0);
        ui.text(&countdown(left.ceil() as i64), rect(a.x, a.cy() - 27.0, a.w, 34.0), 28.0, 700, c.text);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, rect(a.x, a.cy() + 8.0, a.w, 17.0), 12.0, 400, c.dim);
        return;
    }
    let minutes = |n: i64| format!("{n} {}", tr("min"));
    let m = st.cfg.home.focus_minutes;
    ui.p.ring(ring.cx(), ring.cy(), 23.0, 7.0, 1.0, c.mark, c.track);
    ui.p.icon(g::PLAY, ring, 15.0, c.accent);
    ui.spot(ring, tr("Focus"), 27.0, Act::Focus).detail = minutes(m);
    for n in [15, 5] {
        let b = a.cut_right(40.0).center(40.0, 40.0);
        ui.p.circle(b.cx(), b.cy(), 20.0, c.track);
        ui.center(&n.to_string(), b, 14.0, 600, c.text);
        let s = ui.spot(b, &format!("{} {}", tr("Timer"), minutes(n)), 20.0, Act::Timer(n * 60));
        s.tip = Some(s.label.clone());
        a.cut_right(6.0);
    }
    a.cut_right(2.0);
    // The word is not cut off as long as there is room to type in.
    let word = ui.p.measure(tr("Focus"), 16.0, 700).ceil() + 1.0;
    let w = (a.w - 8.0 - word).between(84.0, 116.0);
    let own = a.cut_right(w).center(w, 40.0);
    ui.p.fill(own, 20.0, c.well);
    let s = ui.spot(own, tr("Set a timer"), 20.0, Act::Field(Field::Timer));
    (s.role, s.glow) = (Role::Field, None);
    ui.edit(own.inset(14.0, 0.0), Field::Timer, tr("1h 30…"), 13.0);
    a.cut_right(8.0);
    ui.text(tr("Focus"), rect(a.x, a.cy() - 21.0, a.w, 20.0), 16.0, 700, c.text);
    ui.text(&minutes(m), rect(a.x, a.cy() + 1.0, a.w, 17.0), 13.0, 400, c.dim);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Memos => st.memos.all.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => super::todo::ROW,
        Tab::Memos => 46.0,
        Tab::Notes => 74.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}
/// The same, and the room it takes: a short word in one language is a long one in another.
pub fn since(ui: &Ui, utc: i64) -> (String, f32) {
    let s = ago(ui.st, utc);
    let w = ui.p.measure(&s, 12.0, 400).ceil() + 2.0;
    (s, w)
}

/// The light of an app from the left, on what it has to say.
pub fn tinted(ui: &Ui, r: Rect, radius: f32, tone: Option<Color>) {
    if let Some(t) = tone {
        ui.p.fill_gradient(r, radius, &[(0.0, t.alpha(0.30)), (0.55, t.alpha(0.09)), (1.0, t.alpha(0.0))], true);
    }
}

pub(super) fn tab_hue(st: &State, t: Tab) -> Color {
    match t {
        Tab::Stash => super::own_hue(st, &What::Clips),
        Tab::Todo => hue::LEAF,
        Tab::Memos => super::own_hue(st, &What::Memos),
        Tab::Notes => super::own_hue(st, &What::Home),
    }
}
pub fn body(ui: &mut Ui) {
    if let Some(t) = tab(ui.st) {
        ui.dyed(tab_hue(ui.st, t), |ui| list(ui, t));
    }
}
fn list(ui: &mut Ui, t: Tab) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), ROW_CORNER, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(Take::Clip(i.id));
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 12.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                let (when, w) = since(ui, i.at);
                ui.right(&when, r.cut_right(w.max(58.0)), 12.0, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 12.0, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for i in 0..st.todos.len() {
                super::todo::row(ui, a.cut_top(h), i);
            }
        }
        Tab::Memos => {
            for m in &st.memos.all {
                super::memos::row(ui, m, a.cut_top(h).inset(0.0, 1.5), ROW_CORNER, Act::Memo(OnMemo::Open(m.path.clone())), true);
            }
            ui.button(a.center(170.0, 28.0), None, tr("Show everything"), Kind::Quiet, Act::Open(What::Memos));
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(h);
                r = rect(r.x, r.y, r.w, h - 6.0);
                ui.card(r);
                tinted(ui, r, CORNER, st.tone(&st.sender(n)));
                ui.spot(r, &format!("{}: {}. {}", n.app, n.title, n.body), CORNER, Act::NoteOpen(n.id));
                r.cut_left(14.0);
                ui.sender(n, r.cut_left(38.0).center(38.0, 38.0));
                r.cut_left(12.0);
                ui.icon_button(r.cut_right(36.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                let (when, w) = since(ui, n.at);
                let w = w.max(56.0);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                // With one line below its title it stands in the middle, next to the picture.
                let y = r.y + if ui.p.shared().measure(&body, 12.0, 400, Some(r.w)).1 < 20.0 { 8.0 } else { 0.0 };
                ui.right(&when, rect(r.right() - w - 4.0, y + 8.0, w, 16.0), 12.0, 400, c.faint);
                ui.text(&n.title, rect(r.x, y + 6.0, r.w - w - 8.0, 20.0), 13.0, 600, c.text);
                ui.p.text(&body, rect(r.x, y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        }
    }
}
