//! The pill's main panel: music, timer, things kept, the day.
use super::bar::music_color;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::color::{hue, Color};
use smooth_core::date::{countdown, minutes, part, Part};
use smooth_core::i18n::{capital, pair, tr, weekday_short};
use smooth_core::release::Which;
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
/// The list under the tabs, with three notifications in it, and with six.
const LIST: f32 = 186.0;
const LIST_MOST: f32 = 406.0;
/// Shorter than this a list is of no use.
const SHORT: f32 = 120.0;
/// A row in the list of the day, and how many of them show at once.
const EVENT: f32 = 40.0;
const EVENTS: usize = 4;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.memos, Tab::Memos), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
fn has_lyrics(st: &State) -> bool {
    st.cfg.pill.lyrics && st.music().is_some()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    // The words have their button where the song is.
    if st.tab == Tab::Lyrics && has_lyrics(st) {
        return Some(Tab::Lyrics);
    }
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let (first, len) = st.month_of(st.day);
    let start = first.week_start(st.first_day());
    ((first.days() - start.days() + len) as usize).div_ceil(7)
}

/// What there is room for.
struct Parts {
    desk: bool,
    media: bool,
    loads: bool,
    timer: bool,
    /// How tall the list under the tabs is.
    list: Option<f32>,
    events: usize,
}
impl Parts {
    fn height(&self, st: &State, weeks: usize) -> f32 {
        let cards = [(self.desk, super::desk::CARD), (self.media, MEDIA), (self.loads, super::downloads::CARD), (self.timer, TIMER)];
        let mut y = PAD + 50.0 + 12.0 + cards.iter().filter(|c| c.0).map(|c| c.1 + 10.0).sum::<f32>();
        if let Some(list) = self.list {
            // A single list needs no switch above it.
            y += if tabs(st).len() > 1 { 36.0 + 10.0 } else { 0.0 } + list + 10.0;
        }
        if st.cfg.home.calendar {
            y += month_height(weeks, self.events) + PAD - 4.0;
        }
        y
    }
}
/// The field for a new event is at the very end. To keep it in reach on a low screen the day shows fewer events and the
/// list gets shorter. What is above the calendar leaves only for the whole month, and is back when that is closed.
fn parts(st: &State, ctx: Ctx) -> Parts {
    let (h, room) = (&st.cfg.home, crate::layout::room(st, ctx));
    let mut p = Parts { desk: st.desks.offer(&st.cfg).is_some(), media: h.media && st.track.is_some(), loads: !st.downloads.going.is_empty(), timer: h.timer, list: tab(st).map(|_| SHORT), events: 1 };
    if h.calendar && st.month {
        // As for the longest month, so that nothing comes and goes from one to the next.
        let leaving: [fn(&mut Parts); 5] = [|p| p.list = None, |p| p.timer = false, |p| p.desk = false, |p| p.loads = false, |p| p.media = false];
        for leave in leaving {
            if p.height(st, WEEKS) > room {
                leave(&mut p);
            }
        }
    }
    let weeks = weeks(st);
    let more = ((room - p.height(st, weeks)) / EVENT).max(0.0) as usize;
    p.events = st.agenda(st.day).len().min(EVENTS).min(1 + more).max(1);
    let most = SHORT + room - p.height(st, weeks);
    // A longer list leaves the bar free, and a little air above the panel.
    let roomy = needs(st).min(LIST_MOST).min(most - crate::layout::strip(st) - 16.0);
    p.list = p.list.map(|_| most.min(LIST).max(roomy).max(SHORT));
    p
}
/// How tall the list has to be for all that waits there. The same for every tab, so that they stay where they are when
/// another one is chosen. What was copied is always a lot, and has a window of its own, as the notes do.
fn needs(st: &State) -> f32 {
    let tall = |t| match t {
        Tab::Stash | Tab::Memos => 0.0,
        Tab::Todo => rows(st, t) as f32 * row_height(t) + 42.0,
        _ => rows(st, t) as f32 * row_height(t) + 34.0,
    };
    tabs(st).into_iter().map(tall).fold(0.0, f32::max)
}
/// Whether the whole month leaves no room for the lists.
pub fn crowded_out(st: &State, ctx: Ctx) -> bool {
    tab(st).is_some() && parts(st, ctx).list.is_none()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (W, parts(st, ctx).height(st, weeks(st)).min(ctx.h - 24.0))
}

pub fn player_size(st: &State) -> (f32, f32) {
    (W, PAD * 2.0 + MEDIA + if tab(st) == Some(Tab::Lyrics) { 10.0 + LIST } else { 0.0 })
}
pub fn draw_player(ui: &mut Ui) {
    let mut a = ui.p.area().inset(PAD, PAD);
    media(ui, a.cut_top(MEDIA));
    a.cut_top(10.0);
    if tab(ui.st) == Some(Tab::Lyrics) {
        match rows(ui.st, Tab::Lyrics) {
            0 => no_words(ui, a),
            n => ui.out.body = Some((a, n as f32 * row_height(Tab::Lyrics))),
        }
    }
}
fn no_words(ui: &mut Ui, list: Rect) {
    let st = ui.st;
    // Until there is an answer it only says whose words they are going to be.
    let title = if st.lyrics.is_some() { tr("No lyrics for this song") } else { st.track.as_ref().map_or("", |t| &t.title) };
    ui.empty(list, g::TEXT, title, tr("They come from lrclib.net"));
}

pub fn draw(ui: &mut Ui) {
    let (st, c, at) = (ui.st, ui.c, ui.ctx.monitor);
    let own = |w: What| super::own_hue(st, &w, at);
    let parts = parts(st, ui.ctx);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.dyed(own(What::Update(Which::Newest)), |ui| {
            ui.chosen(b, 15.0, 0.18);
            ui.p.icon(g::DOWNLOAD, b, 14.0, ui.c.accent);
        });
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update(Which::Newest)));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    // The same day in the other calendar goes below it.
    let also = st.second(st.today());
    let y = if also.is_some() { head.y + 2.0 } else { head.cy() - 13.0 };
    ui.text(&capital(&st.long_date(st.today())), rect(head.x, y, head.w, 26.0), 19.0, 600, c.text);
    if let Some(d) = also {
        ui.text(&d.full, rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);
    }

    if parts.desk {
        let r = a.cut_top(super::desk::CARD);
        ui.dyed(own(What::Desk), |ui| super::desk::card(ui, r));
        a.cut_top(10.0);
    }
    if parts.media {
        media(ui, a.cut_top(MEDIA));
        a.cut_top(10.0);
    }
    if parts.loads {
        let r = a.cut_top(super::downloads::CARD);
        ui.dyed(own(What::Downloads), |ui| super::downloads::card(ui, r));
        a.cut_top(10.0);
    }
    if parts.timer {
        let r = a.cut_top(TIMER);
        ui.dyed(hue::AMBER, |ui| timer(ui, r));
        a.cut_top(10.0);
    }
    if let (Some(on), Some(height)) = (tab(st), parts.list) {
        if tabs(st).len() > 1 {
            let items: Vec<_> = tabs(st)
                .into_iter()
                .map(|t| {
                    let (name, n) = match t {
                        Tab::Stash => (tr("Stash"), 0),
                        Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                        Tab::Memos => (tr("Notes"), 0),
                        Tab::Notes => (tr("Notifications"), st.unread()),
                        Tab::Lyrics => (tr("Lyrics"), 0),
                    };
                    (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
                })
                .collect();
            ui.segments(a.cut_top(36.0), &items);
            a.cut_top(10.0);
        }
        let mut list = a.cut_top(height);
        a.cut_top(10.0);
        if on == Tab::Todo {
            let said = super::todo::read(st, st.draft(Field::Todo)).map_or(String::new(), |t| super::todo::about(st, &t));
            let glyph = if st.editing.is_some() { g::EDIT } else { g::ADD };
            let r = list.cut_bottom(36.0);
            ui.dyed(tab_hue(ui, on), |ui| ui.field_said(r, Field::Todo, tr("To do: rent on the 5th, every month"), Some(glyph), 13.0, &said));
            list.cut_bottom(6.0);
        }
        if on == Tab::Memos {
            ui.field(list.cut_bottom(36.0), Field::Jot, tr("Begin a new note"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if on == Tab::Notes && rows > 0 {
            ui.button(list.cut_bottom(28.0).center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
            list.cut_bottom(6.0);
        }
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
                Tab::Lyrics => no_words(ui, list),
            }
        } else {
            // The buttons after the last row.
            let extra = if matches!(on, Tab::Stash | Tab::Memos) { 34.0 } else { 0.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
    if st.cfg.home.calendar {
        calendar(ui, a, parts.events, None);
    }
}

/// How many weeks the calendar of the clock shows: always as many as the longest month has, so that it stays as it is while
/// one turns its leaves.
const WEEKS: usize = 6;
fn month_height(weeks: usize, events: usize) -> f32 {
    34.0 + 22.0 + weeks as f32 * 40.0 + 8.0 + events as f32 * EVENT + 8.0 + 40.0
}
/// How many events it has room for, and how tall it is with them.
fn month_events(st: &State, ctx: Ctx) -> (usize, f32) {
    let tall = |events| PAD * 2.0 - 4.0 + month_height(WEEKS, events);
    let most = ((crate::layout::room(st, ctx) - tall(0)) / EVENT).max(1.0) as usize;
    let n = st.agenda(st.day).len().clamp(1, EVENTS).min(most);
    (n, tall(n))
}
pub fn month_size(st: &State, ctx: Ctx) -> (f32, f32) {
    (384.0, month_events(st, ctx).1)
}
/// The month on its own, for the clock.
pub fn month(ui: &mut Ui) {
    let a = ui.p.area().inset(PAD, PAD);
    calendar(ui, a, month_events(ui.st, ui.ctx).0, Some(WEEKS));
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
    let idx = smooth_core::tasks::media_app(source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

/// The name of a program that plays. Some go by a file, others by a number.
pub fn player_name(st: &State, source: &str) -> String {
    match player_target(st, source) {
        Some(Act::App(id) | Act::Launch(id)) => st.app_name(&id),
        _ => st.app_name(source),
    }
}

const MEDIA: f32 = 116.0;
fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app).map(|act| match act {
        Act::App(id) => Act::Playing(id),
        other => other,
    });
    ui.wash(r, 18.0, tint, 0.07);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.plate(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        use smooth_platform::media::Cmd;
        // With a dot for each, one goes straight to the right one. A long row of them says nothing.
        let dots = if t.sources <= 5 { t.sources } else { 0 };
        let b = top.cut_right((dots as f32 * 13.0).max(30.0));
        ui.icon_button(rect(b.cx() - 14.0, b.y - 3.0, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(Cmd::Source(t.source.map_or(0, |i| (i + 1) % t.sources))));
        for i in 0..dots {
            let r = rect(b.cx() + (i as f32 - dots as f32 / 2.0) * 13.0, b.y + 25.0, 13.0, 15.0);
            let on = t.source == Some(i);
            ui.p.circle(r.cx(), r.cy(), if on { 3.0 } else { 2.5 }, if on { c.text } else { c.faint });
            let who = st.players.get(i).filter(|_| st.players.len() == t.sources).map(|p| player_name(st, &p.app));
            let s = ui.spot(r, who.as_deref().unwrap_or(tr("Another player")), 6.5, Act::Media(Cmd::Source(i)));
            s.role = Role::Toggle(on);
            s.tip = who;
        }
        top.cut_right(6.0);
    }
    if has_lyrics(st) {
        let on = tab(st) == Some(Tab::Lyrics);
        let b = top.cut_right(34.0);
        let b = rect(b.x, b.y - 3.0, 28.0, 28.0);
        if on {
            ui.p.fill(b, 14.0, tint.alpha(0.3));
        }
        let back = tabs(st).first().copied().unwrap_or_default();
        ui.icon_button(b, g::TEXT, tr("Lyrics"), Act::Tab(if on { back } else { Tab::Lyrics })).role = Role::Toggle(on);
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        // A song runs from left to right in every language.
        let mut ends = [now, t.duration].map(|s| countdown(s as i64));
        let w = ui.p.measure(&ends[1], 11.5, 400) + 10.0;
        if st.rtl {
            ends.reverse();
        }
        let mut row = rect(a.x, a.y + 3.0, a.w, 14.0);
        ui.text(&ends[0], row.cut_left(w), 11.5, 400, c.dim);
        ui.right(&ends[1], row.cut_right(w), 11.5, 400, c.dim);
        let line = row;
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(ui.fixed(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), bar), 2.0, tint);
        if t.can_seek {
            ui.p.circle(ui.fixed(rect(bar.x + bar.w * v, bar.y, 0.0, 4.0), bar).x, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys.cut_left(128.0), t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    keys.cut_left(18.0);
    loudness(ui, keys, &t.app);
}

/// The volume of the program that plays, not of the computer.
fn loudness(ui: &mut Ui, mut r: Rect, source: &str) {
    let (st, c) = (ui.st, ui.c);
    let app = st.apps.iter().find(|a| a.id.eq_ignore_ascii_case(source));
    let windows = st.wins.iter().flat_map(|w| [w.aumid.as_str(), st.owner.get(&w.hwnd).map_or("", String::as_str)].map(|id| (id, w.exe.as_str())));
    let programs = windows.chain(app.map(|a| (a.id.as_str(), a.target.as_str())));
    let mixer = &st.sound.sessions;
    let found = smooth_core::tasks::media_audio(source, mixer.iter().map(|s| s.exe.as_str()), programs, app.map_or("", |a| a.place.trim_end_matches('\\')));
    let Some(s) = found.and_then(|exe| mixer.iter().find(|s| s.exe == exe)) else { return };
    let (name, v) = (player_name(st, source), if s.muted { 0.0 } else { s.volume.clamp(0.0, 1.0) });
    let icon = ui.icon_button(
        r.cut_left(28.0).center(28.0, 28.0),
        if s.muted { g::MUTE } else { super::bar::loud(v) },
        &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }),
        Act::MuteApp(s.exe.clone(), !s.muted),
    );
    icon.role = Role::Toggle(s.muted);
    let line = rect(r.x + 4.0, r.y, r.w - 10.0, r.h);
    let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, c.dim);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, c.text);
    let spot = ui.spot(line, &pair(tr("Volume"), &name), 0.0, Act::Slide(Slide::App(s.exe.clone())));
    (spot.role, spot.glow, spot.value) = (Role::Slider, None, v);
    spot.tip = Some(format!("{name}{}{}", smooth_core::i18n::comma(), super::bar::percent(v)));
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
    let m = keys.center(128.0, 32.0);
    // They point along the song, so they stay in their order.
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| ui.fixed(rect(m.x + x, m.y, 32.0, 32.0), m));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.fill(k, 16.0, c.text);
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, c.on_text);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

const TIMER: f32 = 52.0;
fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let (time, full) = t.shown();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, full, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&time, a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        let what = match t {
            t if t.focus => tr("Focus: alerts are quiet"),
            t if t.counts_up() => tr("Stopwatch"),
            _ => tr("Timer"),
        };
        ui.text(what, a, 12.5, 400, c.dim);
        return;
    }
    let label = format!("{} {}", tr("Focus"), st.cfg.home.focus_minutes);
    let focus = a.cut_right((ui.p.measure(&label, 13.0, 600) + 40.0).max(118.0));
    ui.button(focus, Some(g::FOCUS), &label, Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    // A time that was typed can be started without Enter too, and has more room.
    if st.drafts.get(&Field::Timer).is_some_and(|t| !t.composing() && smooth_core::quickadd::duration(&t.text).is_some()) {
        ui.icon_button(a.cut_right(34.0), g::PLAY, tr("Set a timer"), Act::Submit(Field::Timer));
    } else {
        for n in st.cfg.home.timers.into_iter().rev() {
            let label = format!("{n} {}", tr("min"));
            let w = (ui.p.measure(&label, 13.0, 600) + 24.0).max(55.0);
            ui.button(a.cut_right(w), None, &label, Kind::Normal, Act::Timer(n * 60)).label = format!("{} {label}", tr("Timer"));
            a.cut_right(6.0);
        }
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.icon_button(a.cut_left(24.0).center(28.0, 28.0), g::TIMER, tr("Stopwatch"), Act::Stopwatch).tip = Some(tr("Stopwatch").into());
    a.cut_left(4.0);
    let hint = tr("Timer: 1h 30…");
    // Without room for all of it the sign alone says what it is.
    let short = hint.rsplit_once([':', '：']).map_or(hint, |h| h.1.trim());
    ui.edit(a, Field::Timer, if ui.p.measure(hint, 13.0, 400) > a.w { short } else { hint }, 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Memos => st.memos.all.len(),
        Tab::Notes => st.note_rows().len(),
        Tab::Lyrics => st.lyrics.as_ref().map_or(0, |l| l.len()),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash | Tab::Memos => 46.0,
        Tab::Todo => super::todo::ROW,
        Tab::Notes => 62.0,
        Tab::Lyrics => 34.0,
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
    let w = ui.p.measure(&s, 11.5, 400).ceil() + 2.0;
    (s, w)
}

/// The colour of a list, where every panel has one of its own.
fn tab_hue(ui: &Ui, t: Tab) -> Color {
    let own = |w: What| super::own_hue(ui.st, &w, ui.ctx.monitor);
    match t {
        Tab::Stash => own(What::Clips),
        Tab::Todo => hue::LEAF,
        Tab::Memos => own(What::Memos),
        Tab::Notes => own(What::Home),
        Tab::Lyrics => own(What::Player),
    }
}
pub fn body(ui: &mut Ui) {
    if let Some(t) = tab(ui.st) {
        ui.dyed(tab_hue(ui, t), |ui| list(ui, t));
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
                let s = ui.spot(hit, &pair(tr("Copy"), &title), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(Take::Clip(i.id));
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                let (when, w) = since(ui, i.at);
                ui.right(&when, r.cut_right(w.max(58.0)), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.p.verbatim(|| ui.text(&title, r, 13.0, 400, c.text));
                } else {
                    ui.p.verbatim(|| ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text));
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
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
        Tab::Lyrics => {
            let now = st.line();
            let seek = st.track.as_ref().is_some_and(|t| t.can_seek);
            for (i, l) in st.lyrics.iter().flat_map(|l| l.iter()).enumerate() {
                let r = a.cut_top(h);
                let words = if l.text.is_empty() { "♪" } else { &l.text };
                if i == now.unwrap_or(0) {
                    ui.out.centre = Some(r);
                }
                if seek {
                    ui.spot(r.inset(0.0, 1.0), words, 10.0, Act::Seek(l.at));
                }
                let (size, weight, color) = if now == Some(i) { (14.5, 600, c.text) } else { (13.5, 400, c.dim) };
                ui.text(words, r.inset(12.0, 0.0), size, weight, color);
            }
        }
        Tab::Notes => {
            let rows = st.note_rows();
            if let Some(first) = rows.iter().position(|r| r.open) {
                let n = rows.iter().filter(|r| r.open).count();
                ui.plate(rect(a.x, a.y + first as f32 * h + 1.0, a.w, n as f32 * h - 2.0), 12.0, c.card);
            }
            for row in rows {
                let n = &st.notes[row.i];
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &pair(n.whole_sender(), format!("{}. {}", n.title, n.body)), 12.0, Act::NoteOpen(n.id));
                s.alt = super::bar::about(st, n, false).unwrap_or(Act::None);
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                let close = r.cut_right(30.0).center(28.0, 28.0);
                if row.open || row.behind.is_empty() {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                } else {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss all"), Act::NotesDismiss(std::iter::once(n.id).chain(row.behind.iter().copied()).collect()));
                }
                let (when, w) = since(ui, n.at);
                let w = w.max(56.0);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                let wide = r.w - if row.group.is_some() { 60.0 } else { 0.0 };
                // With one line below its title it stands in the middle, next to the picture.
                let y = r.y + if ui.p.height(&body, 12.0, 400, wide) < 20.0 { 7.0 } else { 0.0 };
                ui.right(&when, rect(r.right() - w - 4.0, y + 8.0, w, 16.0), 11.5, 400, c.faint);
                ui.headline(&n.title, n.source.as_deref(), rect(r.x, y + 6.0, r.w - w - 8.0, 20.0), 13.0);
                if let Some(from) = row.group {
                    let b = rect(r.x + wide + 4.0, y + 28.0, 54.0, 24.0);
                    let label = if row.open { tr("Only the newest") } else { tr("Show all of them") };
                    ui.plate(b, 12.0, c.card);
                    ui.p.icon(if row.open { g::UP } else { g::DOWN }, rect(b.right() - 24.0, b.y, 20.0, b.h), 10.0, c.dim);
                    ui.right(&format!("+{}", row.behind.len()), rect(b.x, b.y, b.w - 26.0, b.h), 11.5, 600, c.dim);
                    ui.spot(b, label, 12.0, Act::Unfold(from)).detail = n.app.clone();
                }
                ui.p.text(&body, rect(r.x, y + 25.0, wide, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
        }
    }
}

/// What is to be done has the colour of its list.
fn day_hue(ui: &Ui, own: &Option<Mine>) -> Color {
    match own {
        Some(Mine::Todo(_)) => ui.st.dyed(ui.c, tab_hue(ui, Tab::Todo)).accent,
        _ => ui.c.accent,
    }
}

/// `fixed`: so many weeks of the whole month, whatever is chosen for the panel of the pill.
fn calendar(ui: &mut Ui, mut a: Rect, events: usize, fixed: Option<usize>) {
    let (st, c) = (ui.st, ui.c);
    let (whole, weeks) = (fixed.is_some() || st.month, fixed.unwrap_or_else(|| weeks(st)));
    let today = st.today();
    ui.out.leaves = Some(rect(a.x, a.y, a.w, 34.0 + 22.0 + weeks as f32 * 40.0));
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(st.leaf(n, whole));
    if fixed.is_some() {
        ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Feeds)));
    }
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        let w = (ui.p.measure(tr("Today"), 13.0, 600).ceil() + 28.0).max(68.0);
        ui.button(head.cut_right(w).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = st.month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    if fixed.is_none() {
        ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
        ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
        head.cut_left(8.0);
    }
    ui.text(&title, t, 14.0, 600, c.text);
    // What the chosen day is called in the second calendar, if that fits.
    if let Some(d) = st.second(st.day).filter(|d| ui.p.measure(&d.full, 12.0, 400) <= head.w) {
        ui.text(&d.full, head, 12.0, 400, c.faint);
    }

    let (from, len) = st.month_of(st.day);
    let first = if whole { from } else { st.day }.week_start(st.first_day());
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, ROW_CORNER, c.accent);
            } else if d == today {
                ui.p.stroke(q, ROW_CORNER, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if whole && !(0..len).contains(&(d.days() - from.days())) {
                c.faint
            } else {
                c.text
            };
            let mut number = rect(q.x, q.y - 1.0, q.w, q.h - 4.0);
            let mut dots = q.bottom() - 6.5;
            let mut detail = String::new();
            // The day of the second calendar goes between the two, so that the month needs no more room.
            if let Some(o) = st.second(d) {
                number.y -= 4.5;
                dots += 2.5;
                let color = if on || col == c.faint {
                    col
                } else if o.marked(st.cfg.general.second_calendar) {
                    c.accent
                } else {
                    c.dim
                };
                // The first of a month says which one it is.
                let short = if o.first() && ui.p.measure(&o.title, 9.0, 400) <= r.w { &o.title } else { &o.number };
                ui.center(short, rect(r.x, q.y + 18.0, r.w, 12.0), 9.0, 400, color);
                detail = o.full.clone();
            }
            ui.center(&st.day_number(d), number, 13.5, 600, col);
            let plans = st.dots(d, 3);
            for (k, own) in plans.iter().enumerate() {
                let x = q.cx() + (k as f32 - (plans.len() as f32 - 1.0) / 2.0) * 5.0;
                ui.p.circle(x, dots, 1.7, if on { c.on_accent } else { day_hue(ui, own) });
            }
            let spot = ui.spot(q, &st.long_date(d), ROW_CORNER, Act::Day(d));
            spot.role = Role::Radio(on);
            spot.detail = detail;
        }
    }
    a.cut_top(8.0);
    let list = a.cut_top(events as f32 * EVENT);
    match st.agenda(st.day).len() {
        0 => ui.text(tr("Nothing planned"), list.inset(4.0, 0.0), 13.0, 400, c.dim),
        n => ui.out.side = Some((list, n as f32 * EVENT)),
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field_said(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0, &super::todo::event(st, st.draft(Field::Agenda)));
}

/// Where a row of the list of the day is.
pub fn day_row(w: f32, i: usize) -> Rect {
    rect(0.0, i as f32 * EVENT, w, EVENT)
}
/// The list of the day, which scrolls when it is long.
pub fn day(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let list = st.agenda(st.day);
    let times: Vec<(bool, String)> = list
        .iter()
        .map(|(start, end, _, _, own, _)| match (part(*start, *end, st.day), own) {
            // What is written here without a time is kept at midnight.
            (Part::From(0), Some(Mine::Todo(_))) => (true, tr("To do").into()),
            (Part::Whole, _) | (Part::From(0), Some(_)) => (true, tr("All day").into()),
            (Part::From(m), _) => (false, st.clock(m)),
            (Part::Until(m), _) => (false, format!("– {}", st.clock(m))),
        })
        .collect();
    // The titles stay in line, also behind a long time.
    let wide = times.iter().map(|t| ui.p.measure(&t.1, 12.5, 600) + 8.0).fold(62.0, f32::max);
    for (i, ((_, end, title, place, own, link), (all_day, when))) in list.iter().zip(&times).enumerate() {
        let mut r = day_row(w, i).inset(0.0, 2.0);
        ui.plate(r, 11.0, c.card);
        let done = matches!(own, Some(Mine::Todo(k)) if st.todos[*k].done);
        let past = done || st.day < st.today() || !all_day && *end < st.now;
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { day_hue(ui, own) });
        r.cut_left(18.0);
        ui.text(when, r.cut_left(wide), 12.5, 600, c.dim);
        match own {
            Some(Mine::Event(k)) => {
                ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
                if st.own[*k].every.is_some() {
                    // It goes with all the days it is on.
                    ui.p.icon(g::REPEAT, r.cut_right(18.0), 11.0, c.faint);
                }
            }
            Some(Mine::Todo(k)) => {
                let b = r.cut_right(32.0).center(26.0, 26.0);
                ui.dyed(tab_hue(ui, Tab::Todo), |ui| super::todo::tick(ui, title, b, done));
                ui.spot(b, title, 8.0, Act::TodoDone(*k)).role = Role::Toggle(done);
            }
            None => {}
        }
        if let Some(link) = link.as_ref().filter(|_| !past) {
            let w = ui.p.measure(tr("Join"), 12.5, 600) + 22.0;
            ui.button(r.cut_right(w + 5.0).center(w, 26.0), None, tr("Join"), Kind::Normal, Act::Join(link.clone())).detail = title.clone();
            r.cut_right(6.0);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{paint, screen, state};
    use smooth_core::config::Edge;
    use smooth_platform::notify::Note;

    fn notes(n: u32) -> Vec<Note> {
        (1..=n)
            .map(|id| Note { id, app: "Mail".into(), aumid: String::new(), title: "Hi".into(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false })
            .collect()
    }

    #[test]
    fn many_notifications_do_not_push_the_button_to_clear_them_out_of_sight() {
        paint(|easel| {
            let mut st = state();
            st.tab = Tab::Notes;
            let clear = |out: &Out| out.spots.iter().find(|s| matches!(s.act, Act::NotesClear)).map(|s| s.r);
            let ctx = screen(1080.0);
            assert!(clear(&easel.draw(&st, ctx, size(&st, ctx), draw)).is_none(), "nothing to clear");
            st.notes = notes(5);
            let out = easel.draw(&st, ctx, size(&st, ctx), draw);
            let (list, total) = out.body.unwrap();
            assert!(clear(&out).unwrap().y >= list.bottom());
            assert!(clear(&easel.draw(&st, ctx, (list.w, total), body)).is_none(), "one is enough");
        });
    }
    #[test]
    fn older_ones_of_a_sender_wait_behind_the_newest() {
        paint(|easel| {
            let (ctx, mut st) = (screen(1080.0), state());
            st.tab = Tab::Notes;
            st.notes = notes(5);
            assert_eq!(st.note_rows().len(), 5, "one sender needs no group");
            st.notes[1].app = "Clock".into();
            let shown = |st: &State| easel.draw(st, ctx, (420.0, 400.0), body).spots.iter().filter_map(|s| if let Act::NoteOpen(id) = s.act { Some(id) } else { None }).collect::<Vec<_>>();
            assert_eq!(shown(&st), [1, 2]);
            let all = easel.draw(&st, ctx, (420.0, 400.0), body).spots.into_iter().find_map(|s| if let Act::NotesDismiss(ids) = s.act { Some(ids) } else { None });
            assert_eq!(all, Some(vec![1, 3, 4, 5]), "what cannot be seen goes as well");
            st.unfolded = st.note_rows()[0].group.clone();
            assert_eq!(shown(&st), [1, 3, 4, 5, 2]);
        });
    }
    #[test]
    fn a_typed_time_has_one_button_to_start_it() {
        paint(|easel| {
            let (ctx, mut st) = (screen(1080.0), state());
            st.drafts.insert(Field::Timer, smooth_core::edit::TextBox::new("1h 30"));
            let out = easel.draw(&st, ctx, size(&st, ctx), draw);
            let buttons: Vec<_> = out.spots.iter().filter(|s| s.label == tr("Set a timer") && s.role != Role::Field).map(|s| &s.act).collect();
            assert!(matches!(buttons[..], [Act::Submit(Field::Timer)]), "{} buttons", buttons.len());
        });
    }
    #[test]
    fn the_list_grows_with_what_waits_in_it() {
        let mut st = state();
        let list = |st: &State, h: f32| parts(st, screen(h)).list.unwrap();
        let few = size(&st, screen(1080.0)).1;
        assert_eq!(list(&st, 1080.0), LIST);
        st.notes = notes(5);
        let five = 5.0 * row_height(Tab::Notes) + 34.0;
        assert_eq!((list(&st, 1080.0), size(&st, screen(1080.0)).1), (five, few + five - LIST));
        st.tab = Tab::Notes;
        assert_eq!(list(&st, 1080.0), five, "the tabs stay where they are, whichever is chosen");
        st.notes = notes(40);
        assert_eq!(list(&st, 1080.0), LIST_MOST);
        assert_eq!(list(&st, 680.0), LIST, "a low screen keeps it as it was");
    }
    #[test]
    fn every_event_of_a_full_day_can_be_reached() {
        paint(|easel| {
            let mut st = state();
            st.own = (8..15).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60), every: None }).collect();
            let ctx = screen(1080.0);
            let (list, total) = easel.draw(&st, ctx, size(&st, ctx), draw).side.unwrap();
            assert_eq!((list.h, total), (4.0 * EVENT, 7.0 * EVENT));
            let rows = easel.draw(&st, ctx, (list.w, total), day).spots;
            assert_eq!(rows.iter().filter(|s| matches!(s.act, Act::EventDelete(_))).count(), 7);
        });
    }
    #[test]
    fn the_month_of_the_clock_keeps_its_height() {
        paint(|easel| {
            let mut st = state();
            for h in [1080.0, 617.0, 540.0] {
                let ctx = screen(h);
                // Four, five and six weeks.
                let tall: Vec<f32> = [(2027, 2), (2026, 9), (2026, 8)]
                    .map(|(y, m)| {
                        st.day = smooth_core::date::Date::new(y, m, 1);
                        month_size(&st, ctx).1
                    })
                    .into();
                assert!(tall.iter().all(|t| *t == tall[0] && *t <= crate::layout::room(&st, ctx)), "{tall:?} on {h}");
                let out = easel.draw(&st, ctx, month_size(&st, ctx), month);
                assert_eq!(out.spots.iter().filter(|s| matches!(s.role, Role::Radio(_))).count(), 42);
                assert!(out.spots.iter().any(|s| matches!(s.act, Act::Field(Field::Agenda)) && s.r.bottom() <= tall[0]));
            }
        });
    }
    #[test]
    fn a_new_event_can_be_typed_on_a_low_screen() {
        paint(|easel| {
            let mut st = state();
            // Six weeks, and more on that day than is ever shown.
            st.day = smooth_core::date::Date::new(2026, 8, 14);
            st.own = (8..14).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60), every: None }).collect();
            st.track = Some(smooth_platform::media::Track {
                app: String::new(),
                title: "Song".into(),
                artist: String::new(),
                cover: None,
                playing: false,
                position: 0.0,
                duration: 60.0,
                at: std::time::Instant::now(),
                can_next: false,
                can_prev: false,
                can_seek: false,
                source: Some(0),
                sources: 1,
            });
            // 1080 lines at 100, 125, 150, 175 and 200 %, and a small laptop.
            for h in [1080.0, 864.0, 768.0, 720.0, 617.0, 540.0] {
                for (month, floating, edge) in [false, true].into_iter().flat_map(|m| [(m, false, Edge::Bottom), (m, true, Edge::Bottom), (m, false, Edge::Left)]) {
                    (st.month, st.cfg.bar.floating_panels, st.cfg.bar.edge) = (month, floating, edge);
                    let ctx = screen(h);
                    assert!(month || !crowded_out(&st, ctx), "only the month takes the place of the list");
                    if !month && h < 730.0 {
                        continue;
                    }
                    let (w, tall) = size(&st, ctx);
                    let field = easel.draw(&st, ctx, (w, tall), draw).spots.into_iter().find(|s| matches!(s.act, Act::Field(Field::Agenda))).unwrap().r;
                    let room = crate::layout::room(&st, ctx);
                    // Beside a floating bar the lowest screen cuts a little of its edge.
                    assert!(field.h >= 36.0 && field.bottom() <= tall && field.bottom() - 8.0 <= room, "{field:?} in {tall} of {room} on {h}, month: {month}");
                }
            }
        });
    }
}
