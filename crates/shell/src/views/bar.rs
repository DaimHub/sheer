//! The bar: the islands at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Bar, Count, Detail, DiskShows, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::mail::Place as Folder;
use smooth_core::phone::is_link;
use smooth_core::texts::pretty;
use smooth_core::{rect, Between, Rect};
use smooth_phone::Ask;

pub const H: f32 = 40.0;
/// What they take of the screen, and how high a message is.
pub const ROW_H: f32 = 46.0;
const TOLD: f32 = 62.0;
pub const TOLD_ROUND: f32 = 26.0;
pub const SLOT: f32 = 42.0;
/// The sprite of the mark, among those of the apps.
/// What is between the end of the island of the date and its first part, and around every part.
const END: f32 = 6.0;
pub const PART: f32 = 9.0;
/// The picture of a screenshot on it.
const SHOT_H: f32 = 30.0;
pub const SHOT_ROUND: f32 = 8.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);
/// What the name of a room may take of the bar.
const ROOM: f32 = 140.0;
/// The ring around the phone, somebody who has written, and an app that has rung on the phone.
const RING: f32 = 26.0;
const FACE: f32 = 24.0;
const APP: f32 = 20.0;

/// Lays things out from left to right. Without a painter it only measures.
pub struct Flow<'u, 'a, 'p> {
    pub ui: Option<&'u mut Ui<'a, 'p>>,
    pub sh: &'u Shared,
    pub c: Palette,
    pub x: f32,
    pub y: f32,
    pub h: f32,
    /// How large everything on it is, where 1 is the bar.
    pub k: f32,
    /// Beside what can be clicked by itself, and how much further than that its light goes at both ends.
    pub air: f32,
    pub reach: (f32, f32),
}
impl<'u, 'a, 'p> Flow<'u, 'a, 'p> {
    /// On the bar itself, or to find out how wide something would be there.
    fn new(ui: Option<&'u mut Ui<'a, 'p>>, sh: &'u Shared, c: Palette, r: Rect) -> Self {
        Flow { ui, sh, c, x: r.x, y: r.y, h: r.h, k: 1.0, air: PART, reach: (0.0, 0.0) }
    }
    pub fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, self.y, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    pub fn gap(&mut self, w: f32) {
        self.x += w * self.k;
    }
    pub fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    pub fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let size = size * self.k;
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    /// What lights up under the pointer, for something in `r`.
    pub fn lit(&self, r: Rect) -> Rect {
        let air = if self.h < H { 2.0 } else { 4.0 };
        rect(r.x - self.reach.0, r.y + air, r.w + self.reach.0 + self.reach.1, r.h - 2.0 * air)
    }
    pub fn icon(&mut self, glyph: char, size: f32, col: Color) {
        let size = size * self.k;
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Status { status_height(st) } else { H };
    let mut f = Flow::new(None, sh, st.pal, rect(0.0, 0.0, 0.0, h));
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn status_height(st: &State) -> f32 {
    match st.live() {
        Live::Toast | Live::Call => TOLD,
        _ => H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = if i == Island::Status { taken(st, &st.live()) } else { None };
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::Mail | Island::Phone => Some(s.detail.clone()),
            Island::ShowDesktop => Some(s.label.clone()),
            _ => None,
        };
    }
    island(&mut Flow::new(Some(ui), sh, c, rect(0.0, 0.0, 0.0, h)), st, ctx, i);
}

/// A message on glass of its own.
pub fn toast_size(st: &State, sh: &Shared) -> (f32, f32) {
    let mut f = Flow::new(None, sh, st.pal, rect(0.0, 0.0, 0.0, TOLD));
    message(&mut f, st);
    (f.x.ceil(), TOLD)
}
pub fn toast(ui: &mut Ui) {
    let (st, c, a, sh) = (ui.st, ui.c, ui.p.area(), ui.p.shared());
    if let Some((live, (label, act))) = st.message().and_then(|m| Some((m.clone(), leads(st, m)?))) {
        ui.spot(a, &label, TOLD_ROUND, act).take = taken(st, &live);
    }
    message(&mut Flow::new(Some(ui), sh, c, rect(0.0, 0.0, 0.0, a.h)), st);
}

/// What can be dragged from there: the screenshot, or the file that has just come.
fn taken(st: &State, live: &Live) -> Option<Take> {
    match (live, &st.toast) {
        (Live::Shot, _) => st.shot.map(|s| Take::Clip(s.id)),
        (Live::Toast, Some(Toast { to: To::Downloads(v), .. })) if v.len() == 1 => Some(Take::File(v[0].clone())),
        _ => None,
    }
}

/// What an island says, in words.
pub fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            let light = super::claude::light(st).map(|l| l.0);
            light.into_iter().chain((!all.is_empty()).then(|| what + &all.join(", "))).collect::<Vec<_>>().join(". ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Mail => super::mail::tells(st),
        Island::Phone => super::phone::about(st),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
pub fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Status => matches!(st.live(), Live::Toast | Live::Call).then(|| leads(st, st.live())).flatten(),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => Some((super::settings::island_name(i).into(), Act::Toggle(What::Widget(i)))),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Mail => Some((tr("Mails").into(), Act::Mail(OnMail::Show))),
        Island::Phone => Some((tr("Phone").into(), Act::Phone(OnPhone::Show))),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Apps | Island::Tray | Island::Discord => None,
    }
}

/// What goes on at the moment, in words, and where a click on it leads.
pub fn leads(st: &State, live: Live) -> Option<(String, Act)> {
    Some(match live {
        Live::Toast => {
            let t = st.toast.as_ref()?;
            (
                format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                match &t.to {
                    To::Sender => Act::NoteOpen(t.note.id),
                    To::Thread(id) => Act::Agent(id.clone()),
                    To::Job(id) => Act::Claude(OnClaude::Go(id.clone())),
                    To::Update => Act::Open(What::Update),
                    To::Desk => Act::Desk(OnDesk::Show(Shelf::Past(0))),
                    To::Tiles => Act::Tile(OnTile::Show),
                    To::Todo(_) => Act::Todo(OnTodo::Show),
                    To::Memo(path) => Act::Memo(OnMemo::Open(path.clone())),
                    To::Downloads(_) => Act::Download(OnDownload::Show),
                    To::Mail(v) if v.len() == 1 => Act::Mail(OnMail::Open(v[0].clone())),
                    To::Mail(_) => Act::Mail(OnMail::Show),
                    To::Phone(phone, Some(note)) => Act::Phone(OnPhone::OpenAt(phone.clone(), note.clone())),
                    To::Phone(..) => Act::Phone(OnPhone::Show),
                    To::Handed(t) if is_link(t) => Act::Url(t.trim().into()),
                    To::Handed(t) => Act::Copy(t.clone()),
                },
            )
        }
        Live::Call => (smooth_core::i18n::about(tr("Incoming call"), super::phone::caller(&st.phone.rings.as_ref()?.call)), Act::Phone(OnPhone::Show)),
        Live::Agents => match st.busy_agents()[..] {
            [a] => (smooth_core::i18n::about(&a.title, doing(a.phase)), Act::Agent(a.id.clone())),
            _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
        },
        Live::Volume => (tr("Volume").into(), Act::Toggle(What::Quick(Quick::Sound))),
        Live::Timer => (tr("Timer").into(), Act::Toggle(What::Home)),
        Live::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
        Live::Code => (smooth_core::i18n::about(tr("Copy"), &st.code.as_ref()?.digits), Act::CopyCode),
        Live::Desk(..) => (tr("Reopening").into(), Act::Desk(OnDesk::Show(st.desks.run.as_ref()?.shelf))),
        Live::Todo(_) => (st.calling().iter().map(|i| st.todos[*i].text.as_str()).collect::<Vec<_>>().join(", "), Act::Todo(OnTodo::Show)),
        Live::Downloads => (tr("Downloads").into(), Act::Download(OnDownload::Show)),
        Live::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
        Live::Next(start, title) => (format!("{}: {title}", st.clock(minutes(start))), Act::Toggle(What::Calendar)),
        _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
    })
}

/// The AI accounts on the bar, each with the limit that stands for it.
pub fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.mark
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

pub fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 12.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Status => return status(f, st, ctx),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Phone if !st.cfg.phone.on => return,
        Island::Discord => return call(f, st),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), &smooth_core::i18n::percent(88), 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 13.0, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), &smooth_core::i18n::percent(88), 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 13.0, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), &smooth_core::i18n::percent(88), 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 13.0, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let cfg = &st.cfg.ai;
            let all: Vec<_> = on_bar(st).collect();
            let light = super::claude::light(st);
            // How much is used goes around whose it is, as round as the end of the island.
            f.x = (f.h - RING) / 2.0;
            let of = |f: &mut Flow, p: &smooth_core::usage::Plan, v: f32| {
                f.add(RING, |ui, r| {
                    let col = if cfg.detail == Detail::Rings && v <= 0.8 { c.dim } else { load_color(&c, v) };
                    ui.p.ring(r.cx(), r.cy(), RING / 2.0 - 1.2, 2.4, cfg.shown(v), col, load_track(&c, v));
                    super::widgets::maker(ui, &p.maker, r.center(14.0, 14.0));
                })
            };
            match &all[..] {
                [] => f.add(RING, |ui, r| super::widgets::maker(ui, "Claude", r.center(20.0, 20.0))),
                [(p, w)] if cfg.detail == Detail::Rings => of(f, p, w.used / 100.0),
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                _ if cfg.detail == Detail::Rings => f.add(RING, |ui, r| {
                    for (i, (_, w)) in all.iter().take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                }),
                _ => {
                    for (i, (p, w)) in all.iter().enumerate() {
                        let v = w.used / 100.0;
                        f.gap(if i > 0 { 12.0 } else { 0.0 });
                        of(f, p, v);
                        f.gap(7.0);
                        if cfg.detail == Detail::Names {
                            f.text(&p.name, 13.0, 400, c.dim);
                            f.gap(5.0);
                        }
                        f.sized(&percent(cfg.shown(v)), &smooth_core::i18n::percent(88), 13.0, 600, c.text);
                    }
                }
            }
            let Some((says, waits)) = light else {
                if cfg.detail == Detail::Rings || all.is_empty() {
                    f.x += (f.h - RING) / 2.0;
                    return;
                }
                return f.gap(14.0);
            };
            // Something is to be clicked on there.
            let col = if waits { c.warn } else { c.accent };
            f.gap(10.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 4.0, col));
            f.gap(6.0);
            f.text(&says, 13.0, 600, col);
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 13.0, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        Island::Mail => {
            let (n, stuck, from) = (st.mail.news(), st.mail.stuck().is_some(), super::mail::senders(st, 3));
            if from.is_empty() || stuck && n == 0 {
                f.x = 0.0;
                return f.add(H, |ui, r| ui.p.icon(g::MAIL, r, 16.0, if stuck { c.warn } else { c.dim }));
            }
            // Who has written, as round as the end of the island.
            f.x = (f.h - FACE) / 2.0;
            if stuck {
                f.gap(4.0);
                f.icon(g::MAIL, 16.0, c.warn);
                f.gap(6.0);
            }
            for (i, l) in from.iter().enumerate() {
                f.gap(if i > 0 { 3.0 } else { 0.0 });
                f.add(FACE, |ui, r| face(ui.p, l.sender(), &l.address, r.center(FACE, FACE), if n > 0 { 1.0 } else { 0.55 }));
            }
            f.gap(7.0);
            if n > 0 {
                f.text(&super::mail::count(n), 13.0, 600, c.text);
            } else {
                f.text(&super::home::ago(st, from[0].at), 13.0, 400, c.dim);
            }
        }
        Island::Phone => {
            let p = st.phone.ready();
            let (news, apps) = p.map_or((0, vec![]), |p| (super::phone::news(p), super::phone::apps(p, 3)));
            // How full it is goes around it, as round as the end of the island.
            f.x = (f.h - RING) / 2.0;
            match p.and_then(|p| p.battery) {
                Some(b) => f.add(RING, |ui, r| {
                    let col = if super::phone::low(b) { c.bad } else { c.good };
                    ui.p.ring(r.cx(), r.cy(), RING / 2.0 - 1.2, 2.4, b.percent as f32 / 100.0, col, c.track);
                    let (glyph, size, col) = if b.charging { (g::BOLT, 11.0, c.good) } else { (g::PHONE, 12.0, c.text) };
                    ui.p.icon(glyph, r, size, col);
                }),
                None if apps.is_empty() => {
                    f.x = 0.0;
                    return f.add(H, |ui, r| ui.p.icon(g::PHONE, r, 16.0, if p.is_some() { c.dim } else { c.faint }));
                }
                None => f.add(RING, |ui, r| ui.p.icon(g::PHONE, r, 16.0, c.text)),
            }
            f.gap(7.0);
            if let (true, Some(b)) = (apps.is_empty(), p.and_then(|p| p.battery)) {
                f.sized(&super::phone::charge(b), &smooth_core::i18n::percent(88), 13.0, 600, if super::phone::low(b) { c.bad } else { c.text });
            }
            // What has rung on it.
            for n in &apps {
                f.add(APP, |ui, r| super::phone::picture(ui, &n.app, &n.picture, r.center(APP, APP)));
                f.gap(3.0);
            }
            if news > apps.len() {
                f.gap(3.0);
                f.text(&super::mail::count(news), 13.0, 600, c.text);
            }
        }
        _ => {}
    }
    f.gap(14.0);
}

/// As long as somebody talks in Discord: whether they are heard, whether they hear the others, where they are, and the
/// way out.
fn call(f: &mut Flow, st: &State) {
    let (c, d) = (f.c, &st.discord);
    let Some(room) = d.room() else { return };
    let press = |f: &mut Flow, glyph: char, col: Color, label: &str, act: OnDiscord| {
        f.add(34.0, |ui, r| {
            let q = r.center(34.0, 32.0);
            ui.p.icon(glyph, q, 15.0, col);
            let s = ui.spot(q, label, 16.0, Act::Discord(act));
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.tip = Some(label.into());
        });
    };
    let v = &d.now.voice;
    f.gap(4.0);
    let (glyph, col, label) = match v.silent() {
        true => (g::MIC_OFF, c.bad, tr("Switch the microphone on")),
        false => (g::MIC, if d.heard() { c.good } else { c.text }, tr("Mute the microphone")),
    };
    press(f, glyph, col, label, OnDiscord::Mute);
    let (glyph, col, label) = if v.deaf { (g::MUTE, c.bad, tr("Hear the others again")) } else { (g::HEADPHONES, c.text, tr("Mute the others")) };
    press(f, glyph, col, label, OnDiscord::Deafen);
    let (title, from) = (super::discord::title(d), f.x);
    f.gap(9.0);
    let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 1.0;
    f.add(w.min(ROOM), |ui, r| ui.text(&title, r, 13.0, 600, if room.linked { c.text } else { c.dim }));
    f.gap(9.0);
    let r = rect(from, 4.0, f.x - from, f.h - 8.0);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, tr("Call in Discord"), 16.0, Act::Discord(OnDiscord::Show));
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = title;
    }
    press(f, g::HANG_UP, c.bad, tr("Hang up"), OnDiscord::HangUp);
    f.gap(4.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// The apps as they are on the bar, for the foot of what comes out of them.
pub fn dock(ui: &mut Ui, r: Rect) {
    let (st, ctx, c, sh) = (ui.st, ui.ctx, ui.c, ui.p.shared());
    apps(&mut Flow::new(Some(ui), sh, c, r), st, ctx);
}
/// What is on the Start button: a picture of one's own, or a sign.
pub fn start(st: &State) -> Drawn {
    let cfg = &st.cfg.bar;
    let colour = match cfg.start_colour.as_str() {
        "" => None,
        c => Some(Color::parse(c).unwrap_or(st.pal.text)),
    };
    match cfg.icons.get(Bar::START).and_then(|k| st.icon(k)) {
        Some(b) => Drawn::Icon(b, 1.0),
        None => Drawn::Mark(cfg.start_sign, colour),
    }
}
fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let icon = st.cfg.bar.icon_size;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: Bar::START.into(), r: a.center(icon, icon), draw: start(st), magnify: true });
        let s = ui.spot(a, tr("Start"), 12.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(Bar::START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for (n, t) in tasks[..n].iter().enumerate() {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 12.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if st.numbers && n < 9 && ctx.monitor == st.main {
                let at = rect(icon.right() - 10.0, icon.y - 4.0, 17.0, 17.0);
                ui.out.sprites.push(Sprite { key: format!("number:{}", t.id), r: at, draw: Drawn::Number(n + 1), magnify: false });
            }
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 12.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits on the island of the date.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(END + PART, (H - SHOT_H) / 2.0, w, SHOT_H))
}

/// A part of an island that can be clicked by itself. What `draw` puts on it lies above.
pub fn part(f: &mut Flow, label: &str, detail: String, act: Act, take: Option<Take>, draw: impl FnOnce(&mut Flow)) {
    let (from, below) = (f.x, f.ui.as_ref().map_or(0, |ui| ui.out.spots.len()));
    f.gap(f.air);
    draw(f);
    f.gap(f.air);
    let r = f.lit(rect(from, f.y, f.x - from, f.h));
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, label, r.h / 2.0, act);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        (s.detail, s.take) = (detail, take);
        let s = ui.out.spots.split_off(ui.out.spots.len() - 1);
        ui.out.spots.splice(below..below, s);
    }
}
/// The island of the date: what goes on at the moment, and then what is always there. A message has it for itself.
fn status(f: &mut Flow, st: &State, ctx: Ctx) {
    let (c, live) = (f.c, st.live());
    if matches!(live, Live::Toast | Live::Call) {
        return message(f, st);
    }
    let lives = leads(st, live.clone()).filter(|_| live != Live::Idle);
    // The rest can be on the status bar alone. Without anything that goes on there is no such island then.
    let above = ctx.top && st.date_above();
    if lives.is_none() && above {
        return;
    }
    f.gap(END);
    if let Some((label, act)) = lives {
        // Files come in while it speaks of something that lasts longer: a small ring at its end says so.
        let beside = !st.downloads.going.is_empty() && matches!(live, Live::Timer | Live::Media | Live::Next(..) | Live::Agents);
        let detail = if st.downloads.going.is_empty() { String::new() } else { smooth_core::i18n::about(super::downloads::title(&st.downloads.going), super::downloads::briefly(&st.downloads.going)) };
        part(f, &label, detail, act, taken(st, &live), |f| {
            goes_on(f, st, live, if ctx.w < 1500.0 { 130.0 } else { 210.0 });
            if beside {
                f.gap(9.0);
                f.add(18.0, |ui, r| {
                    let v = smooth_core::downloads::share(&st.downloads.going).unwrap_or(0.0);
                    let c = st.dyed(ui.c, super::own_hue(st, &What::Downloads));
                    ui.p.ring(r.cx(), r.cy(), 7.0, 2.4, v, c.mark, c.track);
                });
            }
        });
        if !above {
            f.add(1.0, |ui, r| ui.p.fill(r.center(1.0, 16.0), 0.0, c.line));
        }
    }
    if !above {
        always(f, st);
    }
    f.gap(END);
}
/// The way to Home, the weather, the signs and the time.
fn always(f: &mut Flow, st: &State) {
    way_home(f, st);
    weather(f, st);
    quick(f, st);
    clock(f, st);
}
pub fn way_home(f: &mut Flow, st: &State) {
    let c = f.c;
    let n = st.unread() as u64;
    let about = if n > 0 { plural(n, "notification", "notifications") } else { String::new() };
    part(f, tr("Home"), about, Act::Toggle(What::Home), None, |f| {
        if n > 0 {
            f.icon(g::BELL, 14.0, c.accent);
            f.gap(5.0);
            f.text(&super::mail::count(n as usize), 13.0, 600, c.text);
        } else {
            f.icon(g::HOME, 14.5, c.text);
        }
    });
}
pub fn weather(f: &mut Flow, st: &State) {
    let c = f.c;
    if let Some(w) = &st.weather {
        part(f, tr("Weather"), degrees(st, w.now.temp), Act::Toggle(What::Weather), None, |f| {
            f.add(18.0, |ui, r| crate::ui::weather(ui.p, &ui.c, w.now.sky, w.now.day, r.center(18.0, 18.0)));
            f.gap(5.0);
            f.text(&degrees(st, w.now.temp), 13.0, 600, c.text);
        });
    }
}
/// The network, the volume and the battery, and who listens or looks.
pub fn quick(f: &mut Flow, st: &State) {
    let c = f.c;
    let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
    part(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), None, |f| {
        if !st.in_use.microphone.is_empty() {
            f.icon(g::MIC, 13.0, c.warn);
            f.gap(7.0);
        }
        if !st.in_use.camera.is_empty() {
            f.icon(g::CAMERA, 13.0, c.good);
            f.gap(7.0);
        }
        f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
        f.gap(8.0);
        f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
        if let Some(b) = &st.battery {
            f.gap(8.0);
            f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
            f.gap(3.0);
            f.sized(&smooth_core::i18n::percent(b.percent), &smooth_core::i18n::percent(88), 13.0, 400, c.dim);
        }
    });
}
pub fn clock(f: &mut Flow, st: &State) {
    let (c, day) = (f.c, Date::of(st.now));
    let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
    part(f, tr("Calendar"), now, Act::Toggle(What::Calendar), None, |f| {
        f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
        f.gap(7.0);
        f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 14.0, 600, c.text);
    });
}
/// The two lines of something with a title.
fn two(r: Rect) -> (Rect, Rect) {
    (rect(r.x, r.cy() - 17.0, r.w, 18.0), rect(r.x, r.cy(), r.w, 16.0))
}
/// What goes on at the moment, as the first part of the island of the date.
fn goes_on(f: &mut Flow, st: &State, shows: Live, most: f32) {
    let c = f.c;
    match shows {
        Live::Idle | Live::Toast | Live::Call => {}
        Live::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.add(24.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(24.0, 24.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.between(60.0, most), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                let (over, under) = two(r);
                ui.text(&title, over, 13.0, 600, c.text);
                ui.text(doing(a.phase), under, 12.0, 400, if waits { c.warn } else { c.dim });
            });
        }
        Live::Media => {
            let Some(t) = &st.track else { return };
            f.add(28.0, |ui, r| {
                let r = r.center(28.0, 28.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 8.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 12.0, 400, None).0).ceil() + 2.0;
            let shown = w.between(60.0, most);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (two(r).0, Some(two(r).1)) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 12.0, 400, c.dim);
                }
            });
            f.gap(12.0);
            f.add(24.0, |ui, r| ui.out.wave = Some((r.center(24.0, 18.0), music_color(st))));
        }
        Live::Desk(back, all) => {
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, back as f32 / all.max(1) as f32, c.mark, c.track);
                ui.p.icon(g::HISTORY, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.text(tr("Reopening"), 14.0, 600, c.text);
            f.gap(8.0);
            f.sized(&format!("{back} / {all}"), &format!("{all} / {all}"), 13.0, 400, c.dim);
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(30.0, 30.0), g::STOP, tr("Stop"), Act::Desk(OnDesk::Stop));
            });
        }
        Live::Todo(n) => {
            let Some(t) = st.calling().first().map(|i| (*i, &st.todos[*i])) else { return };
            f.icon(g::BELL, 15.0, c.accent);
            f.gap(9.0);
            let title = if n == 1 { t.1.text.clone() } else { plural(n as u64, "reminder", "reminders") };
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(most).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            if n > 1 {
                return;
            }
            f.gap(8.0);
            f.text(&super::todo::when(st, t.1), 13.0, 400, c.dim);
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(30.0, 30.0), g::CHECK, tr("Done"), Act::TodoDone(t.0));
            });
        }
        Live::Downloads => {
            let l = &st.downloads.going;
            f.add(28.0, |ui, r| super::downloads::ring(ui, r, 12.0, 3.0, l));
            f.gap(10.0);
            let (title, about) = (super::downloads::title(l), super::downloads::briefly(l));
            // The numbers change all the time, and the bar is not to breathe with them.
            let w = f.sh.measure(&title, 13.0, 600, None).0.max(f.sh.measure(&about, 12.0, 400, None).0).max(f.sh.measure("88% · 88m 88s", 12.0, 400, None).0);
            f.add((w / 8.0).ceil().mul_add(8.0, 2.0).min(most), |ui, r| {
                ui.text(&title, two(r).0, 13.0, 600, c.text);
                ui.text(&about, two(r).1, 12.0, 400, c.dim);
            });
        }
        Live::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.mark, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 16.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                13.0,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
        }
        Live::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 12.0, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, two(r).0, 13.0, 600, c.text);
                ui.text(sub, two(r).1, 12.0, 400, c.dim);
            });
            if item.written().is_some() {
                f.gap(8.0);
                f.add(30.0, |ui, r| {
                    let label = tr("Copy the text");
                    ui.p.fill(r.center(30.0, 30.0), 15.0, c.track);
                    ui.icon_button(r.center(30.0, 30.0), g::TEXT, label, Act::StashText(item.id)).tip = Some(label.into());
                });
            }
        }
        Live::Code => {
            let Some(k) = &st.code else { return };
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
        }
        Live::Volume => {
            let v = match &st.volume_of {
                Some(h) => {
                    f.add(24.0, |ui, r| ui.picture(&IconRef::App(h.id.clone()), r.center(24.0, 24.0)));
                    let Some(v) = h.volume else {
                        let name = st.app_name(&h.id);
                        f.gap(10.0);
                        let w = f.sh.measure(&name, 13.0, 600, None).0.max(f.sh.measure(tr("Plays no sound"), 12.0, 400, None).0).ceil() + 2.0;
                        f.add(w.min(most), |ui, r| {
                            ui.text(&name, two(r).0, 13.0, 600, c.text);
                            ui.text(tr("Plays no sound"), two(r).1, 12.0, 400, c.dim);
                        });
                        return;
                    };
                    v
                }
                None => {
                    f.icon(volume_glyph(st), 16.0, c.text);
                    if st.sound.muted {
                        0.0
                    } else {
                        st.sound.volume
                    }
                }
            };
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                let v = ui.ease("volume", v).clamp(0.0, 1.0);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), &smooth_core::i18n::percent(100), 13.0, 600, c.text);
        }
        Live::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(9.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(most).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 13.0, 400, c.dim);
        }
    }
}

/// A message has all of the island for itself, or lies on glass of its own.
fn message(f: &mut Flow, st: &State) {
    if st.message() == Some(Live::Call) {
        rings(f, st);
    } else {
        told(f, st);
    }
}
fn told(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(Toast { note: n, to, .. }) = &st.toast else { return };
    let todo = if let To::Todo(i) = to { *i } else { None };
    let files = if let To::Downloads(v) = to { &v[..] } else { &[] };
    let mails = if let To::Mail(v) = to { &v[..] } else { &[] };
    let told = if let To::Phone(phone, Some(note)) = to { st.phone.get(phone).and_then(|p| p.note(note)) } else { None };
    let tone = if n.aumid.is_empty() { (!matches!(to, To::Sender)).then_some(c.accent) } else { st.tone(&st.sender(n)) };
    f.add(0.0, |ui, _| {
        let a = ui.p.area();
        super::home::tinted(ui, a, TOLD_ROUND, tone);
    });
    f.gap(16.0);
    f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
        _ if matches!(to, To::Todo(_)) => ui.p.icon(g::BELL, r, 20.0, c.accent),
        _ if matches!(to, To::Memo(_)) => ui.p.icon(g::MEMO, r, 20.0, c.accent),
        _ if files.len() == 1 => ui.picture(&IconRef::File(files[0].clone()), r.center(32.0, 32.0)),
        _ if !files.is_empty() => ui.p.icon(g::DOWNLOAD, r, 20.0, c.accent),
        _ if !mails.is_empty() => ui.p.icon(g::MAIL, r, 20.0, c.accent),
        _ if matches!(to, To::Phone(_, None)) => ui.p.icon(g::CALL, r, 20.0, c.accent),
        _ if matches!(to, To::Phone(..)) => super::phone::picture(ui, &n.app, told.map_or("", |n| &n.picture), r.center(34.0, 34.0)),
        _ if matches!(to, To::Handed(_)) => ui.p.icon(g::PHONE, r, 20.0, c.accent),
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => mark(ui.p, &ui.c, None, r.center(24.0, 24.0)),
        None => ui.p.icon(g::BELL, r, 20.0, c.dim),
    });
    f.gap(13.0);
    let body = n.body.replace('\n', " · ");
    let w = f.sh.measure(&n.title, 14.0, 600, None).0.max(f.sh.measure(&body, 13.0, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
    f.add(w, |ui, r| {
        ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 14.0, 600, c.text);
        ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 13.0, 400, c.dim);
    });
    f.gap(8.0);
    let mut offers = vec![];
    if let Some(i) = todo {
        let later = OnTodo::Later(i, st.now - st.now.rem_euclid(60) + 600);
        offers = vec![(tr("Done"), Kind::Primary, Act::TodoDone(i)), (tr("Later"), Kind::Normal, Act::Todo(later))];
    }
    match files {
        [] => {}
        [f] => offers = vec![(tr("Open"), Kind::Primary, Act::Download(OnDownload::Open(f.clone()))), (tr("Folder"), Kind::Normal, Act::Download(OnDownload::Reveal(f.clone())))],
        _ => offers = vec![(tr("Show"), Kind::Primary, Act::Download(OnDownload::Show))],
    }
    match mails {
        [] => {}
        [at] => {
            offers = vec![(tr("Open"), Kind::Primary, Act::Mail(OnMail::Open(at.clone())))];
            if st.mail.inbox(&at.address).is_some_and(|b| b.archive) {
                offers.push((tr("Archive"), Kind::Normal, Act::Mail(OnMail::Move(at.clone(), Folder::Archive))));
            }
        }
        _ => offers = vec![(tr("Show"), Kind::Primary, Act::Mail(OnMail::Show))],
    }
    match to {
        To::Phone(phone, Some(note)) => {
            let label = if told.is_some_and(|n| n.reply.is_some()) { tr("Reply") } else { tr("Open") };
            offers = vec![(label, Kind::Primary, Act::Phone(OnPhone::OpenAt(phone.clone(), note.clone())))];
        }
        To::Handed(t) if is_link(t) => offers = vec![(tr("Open"), Kind::Primary, Act::Url(t.trim().into())), (tr("Copy"), Kind::Normal, Act::Copy(t.clone()))],
        To::Handed(t) => offers = vec![(tr("Copy"), Kind::Primary, Act::Copy(t.clone()))],
        _ => {}
    }
    let any = !offers.is_empty();
    for (label, kind, act) in offers {
        let w = f.sh.measure(label, 13.0, 600, None).0.ceil() + 26.0;
        f.gap(6.0);
        f.add(w, |ui, r| {
            ui.button(r.center(w, 30.0), None, label, kind, act);
        });
    }
    f.gap(if any { 6.0 } else { 0.0 });
    let away = match to {
        To::Todo(_) => Act::Todo(OnTodo::Seen(todo)),
        To::Downloads(_) => Act::Download(OnDownload::Seen),
        To::Mail(_) => Act::Mail(OnMail::Told),
        To::Phone(phone, Some(note)) => Act::Phone(OnPhone::Dismiss(phone.clone(), note.clone())),
        To::Phone(..) | To::Handed(_) => Act::Phone(OnPhone::Told),
        _ => Act::NoteDismiss(n.id),
    };
    let label = if matches!(to, To::Phone(_, Some(_))) { tr("Dismiss on the phone too") } else { tr("Dismiss") };
    f.add(30.0, |ui, r| {
        ui.icon_button(r.center(28.0, 28.0), g::CLOSE, label, away);
    });
    f.gap(12.0);
}
fn rings(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(Rings { phone, call, hushed, .. }) = &st.phone.rings else { return };
    let name = super::phone::caller(call);
    f.gap(16.0);
    f.add(32.0, |ui, r| {
        if call.name.is_empty() {
            ui.p.icon(g::CALL, r, 20.0, c.accent);
        } else {
            face(ui.p, &name, &name, r.center(34.0, 34.0), 1.0);
        }
    });
    f.gap(13.0);
    let what = if *hushed { tr("It rings without a sound") } else { tr("Incoming call") };
    let about = if call.name.is_empty() || call.number.is_empty() { what.to_string() } else { format!("{what} · {}", pretty(&call.number)) };
    let w = f.sh.measure(&name, 14.0, 600, None).0.max(f.sh.measure(&about, 13.0, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
    f.add(w, |ui, r| {
        ui.text(&name, rect(r.x, 11.0, r.w, 20.0), 14.0, 600, c.text);
        ui.text(&about, rect(r.x, 31.0, r.w, 18.0), 13.0, 400, c.dim);
    });
    f.gap(8.0);
    if !hushed && st.phone.get(phone).is_some_and(|p| p.can(&Ask::Silence)) {
        let label = tr("Stop the ringing");
        let w = f.sh.measure(label, 13.0, 600, None).0.ceil() + 26.0;
        f.gap(6.0);
        f.add(w, |ui, r| {
            ui.button(r.center(w, 30.0), None, label, Kind::Primary, Act::Phone(OnPhone::Silence));
        });
        f.gap(6.0);
    }
    f.add(30.0, |ui, r| {
        ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Close"), Act::Phone(OnPhone::Ignore));
    });
    f.gap(12.0);
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 12.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let st = State::new(Default::default(), Default::default());
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
