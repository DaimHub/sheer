//! The bar: the islands at rest, and what the one of the date has to say.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::bluetooth::DeviceKind;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, AtRest, Bar, Count, DateShows, Desks, Detail, DiskShows, Edge, GpuShows, Island, Marks, Meters, Percentage, Several, Showing, Status, Symbol};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::i18n::{capital, comma, pair, plural, span, tr};
use smooth_core::mail::Place as Folder;
use smooth_core::phone::is_link;
use smooth_core::texts::pretty;
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_phone::Ask;
use smooth_platform::media::{Cmd, Track};
use smooth_platform::power::Battery;
use smooth_platform::stats::{Disk, Gpu};
use smooth_platform::tray::Pace;
use std::collections::VecDeque;

pub const H: f32 = 40.0;
/// What they take of the screen, and how high a message is.
pub const ROW_H: f32 = 46.0;
const TOLD: f32 = 62.0;
pub const TOLD_ROUND: f32 = 24.0;
pub const SLOT: f32 = 42.0;
pub const BIN: &str = "shell:RecycleBinFolder";
/// What is between the end of the island of the date and its first part, and around every part.
const END: f32 = 6.0;
pub const PART: f32 = 9.0;
/// The picture of a screenshot on it.
const SHOT_H: f32 = 30.0;
pub const SHOT_ROUND: f32 = 8.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);
/// The most room for words of one's own, and for the name of a room.
const WORDS: f32 = 320.0;
const ROOM: f32 = 140.0;
/// How wide the words of a song may be. One width for all of them, or the neighbours would move with every line.
const LYRIC: f32 = 300.0;
/// The picture of a song, and one of the keys that take the place of its wave.
const COVER: f32 = 28.0;
const KEY: f32 = 30.0;
/// The ring around the phone, somebody who has written, and an app that has rung on the phone.
const RING: f32 = 26.0;
const FACE: f32 = 24.0;
const APP: f32 = 20.0;

/// Lays things out along the bar: from left to right, or `down`. Without a painter it only measures.
pub struct Flow<'u, 'a, 'p> {
    pub ui: Option<&'u mut Ui<'a, 'p>>,
    pub sh: &'u Shared,
    pub c: Palette,
    /// How far it has got, where it is on the other axis, and how thick it is there.
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub down: bool,
    /// How large everything on it is, where 1 is the bar.
    pub k: f32,
    /// Beside what can be clicked by itself.
    pub air: f32,
}
impl<'u, 'a, 'p> Flow<'u, 'a, 'p> {
    /// On the bar itself, or to find out how much of it something would take.
    fn new(ui: Option<&'u mut Ui<'a, 'p>>, sh: &'u Shared, c: Palette, h: f32, down: bool) -> Self {
        Flow { ui, sh, c, x: 0.0, y: 0.0, h, down, k: 1.0, air: PART }
    }
    /// The same from the start, only to measure.
    fn blank(&self) -> Self {
        Flow { ui: None, x: 0.0, ..*self }
    }
    fn size(&self) -> (f32, f32) {
        if self.down {
            (self.h, self.x.ceil())
        } else {
            (self.x.ceil(), self.h)
        }
    }
    /// All from there to here.
    fn since(&self, from: f32) -> Rect {
        if self.down {
            rect(self.y, from, self.h, self.x - from)
        } else {
            rect(from, self.y, self.x - from, self.h)
        }
    }
    pub fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = if self.down { rect(self.y, self.x, self.h, w) } else { rect(self.x, self.y, w, self.h) };
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    pub fn gap(&mut self, w: f32) {
        self.x += w * self.k;
    }
    /// Between a sign and its number. They are closer below each other.
    pub fn step(&mut self, w: f32) {
        self.gap(if self.down { 2.0 } else { w });
    }
    /// Between the last text and the end of the island.
    fn end(&mut self) {
        self.gap(if self.down { 9.0 } else { 14.0 });
    }
    pub fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    pub fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let (sh, k, size) = (self.sh, self.k, size * self.k);
        let w = self.wide(s, size, weight).max(self.wide(like, size, weight));
        if self.down {
            // Smaller, if it has to be, but with the same height.
            let fit = ((self.h - 7.0) / w.max(1.0)).min(1.0);
            return self.add((size * 1.2).ceil(), |ui, r| ui.center(s, r, (size * fit * 4.0).floor().max(32.0) / 4.0, weight, col));
        }
        self.add(w.ceil() + 1.0, |ui, r| {
            // Each in the middle of the island, two sizes next to each other could be a pixel apart. What is bigger stands alone.
            let up = if size < 14.0 * k { sh.baseline(s, size, weight) - sh.baseline("0", 13.0 * k, 400) } else { 0.0 };
            ui.text(s, r.offset(0.0, -up), size, weight, col)
        });
    }
    /// How wide that would be, as large as it is given here.
    fn wide(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.sh.measure(s, size, weight, None).0
    }
    /// What lights up under the pointer, for something in `r`.
    pub fn lit(&self, r: Rect) -> Rect {
        let air = if self.h < H { 2.0 } else { 4.0 };
        if self.down {
            r.inset(air, 0.0)
        } else {
            r.inset(0.0, air)
        }
    }
    pub fn icon(&mut self, glyph: char, size: f32, col: Color) {
        let size = size * self.k;
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

/// A part of an island that can be clicked by itself. What `draw` puts on it lies above.
pub fn chunk<'f>(f: &'f mut Flow, label: &str, detail: String, act: Act, draw: impl FnOnce(&mut Flow)) -> Option<&'f mut Spot> {
    let (from, below) = (f.x, f.ui.as_ref().map_or(0, |ui| ui.out.spots.len()));
    let air = if f.down { 7.0 } else { f.air };
    f.gap(air);
    draw(f);
    f.gap(air);
    let r = f.lit(f.since(from));
    let ui = f.ui.as_mut()?;
    let s = ui.spot(r, label, r.w.min(r.h) / 2.0, act);
    s.alt = Act::Open(What::Menu(Menu::Bar));
    s.detail = detail;
    ui.out.spots[below..].rotate_right(1);
    ui.out.spots.get_mut(below)
}

/// An island on an upright bar is as wide as others are high, so its texts have a line each.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let down = st.edge().upright();
    let h = if i == Island::Status && !down { status_height(st, ctx.monitor) } else { H };
    let mut f = Flow::new(None, sh, st.pal, h, down);
    island(&mut f, st, ctx, i);
    f.size()
}
/// Messages have two lines and buttons. What an upright bar tells next to it is as high.
pub fn status_height(st: &State, monitor: isize) -> f32 {
    if tells_all(&st.live(monitor)) {
        TOLD
    } else {
        H
    }
}
/// Whether that has all of the glass for itself.
fn tells_all(live: &Live) -> bool {
    matches!(live, Live::Toast | Live::Call)
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, a) = (ui.st, ui.ctx, ui.c, ui.p.area());
    let (sh, down) = (ui.p.shared(), st.edge().upright());
    if let Some((label, act)) = whole(st, i) {
        let s = ui.spot(a, &label, super::round(&What::Island(i), (a.w, a.h)), act);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.tip = match i {
            // A number alone says neither which limit it is nor whether that much is used or left.
            Island::Ai | Island::Mail | Island::Phone => Some(s.detail.clone()).filter(|d| !d.is_empty()),
            Island::ShowDesktop => Some(label),
            // What was left out, and which number it is.
            i if i.meter() && (down || st.cfg.bar.meters != Meters::Full) => Some(format!("{label} · {}", s.detail)),
            Island::ScreenTime | Island::Github if down => Some([label.as_str(), &s.detail].join(" · ").trim_end_matches(" · ").into()),
            _ => None,
        };
    }
    if i == Island::Status && !down {
        message_spot(ui, &st.live(ctx.monitor));
    }
    island(&mut Flow::new(Some(ui), sh, c, if down { a.w } else { a.h }, down), st, ctx, i);
}

/// A message on glass of its own.
pub fn toast_size(st: &State, sh: &Shared) -> (f32, f32) {
    let mut f = Flow::new(None, sh, st.pal, TOLD, false);
    message(&mut f, st);
    f.size()
}
pub fn toast(ui: &mut Ui) {
    let (st, c, h, sh) = (ui.st, ui.c, ui.p.area().h, ui.p.shared());
    if let Some(live) = st.message() {
        message_spot(ui, &live);
    }
    message(&mut Flow::new(Some(ui), sh, c, h, false), st);
}
/// Wherever one clicks on a message, it leads there. A file can be dragged away from it.
fn message_spot(ui: &mut Ui, live: &Live) {
    let (st, a) = (ui.st, ui.p.area());
    let Some((label, act)) = leads(st, live).filter(|_| tells_all(live)) else { return };
    let s = ui.spot(a, &label, super::round(&What::Toast, (a.w, a.h)), act);
    let sender = st.toast.as_ref().filter(|_| *live == Live::Toast).and_then(|t| about(st, &t.note, t.to == To::Flash));
    s.alt = sender.unwrap_or(Act::Open(What::Menu(Menu::Bar)));
    s.take = taken(st, live);
}
/// A right click on it leads to a menu about whoever sent it, if that is not us.
pub fn about(st: &State, n: &smooth_platform::notify::Note, flash: bool) -> Option<Act> {
    (!n.aumid.is_empty()).then(|| Act::Open(What::Menu(Menu::Sender(st.sender(n), flash))))
}

/// What an upright bar tells on glass of its own next to it: the same as the island of the date on one that lies, without what
/// is always there.
pub fn beside_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let mut f = Flow::new(None, sh, st.pal, status_height(st, ctx.monitor), false);
    beside_it(&mut f, st, ctx);
    f.size()
}
pub fn beside(ui: &mut Ui) {
    let (st, ctx, c, h, sh) = (ui.st, ui.ctx, ui.c, ui.p.area().h, ui.p.shared());
    message_spot(ui, &st.live(ctx.monitor));
    beside_it(&mut Flow::new(Some(ui), sh, c, h, false), st, ctx);
}
fn beside_it(f: &mut Flow, st: &State, ctx: Ctx) {
    let live = st.live(ctx.monitor);
    if tells_all(&live) {
        return message(f, st);
    }
    f.gap(END);
    tells(f, st, ctx, &live, 2.0 * END);
    f.gap(END);
}
/// What can be dragged from there: the screenshot, or the file that has just come.
fn taken(st: &State, live: &Live) -> Option<Take> {
    match (live, &st.toast) {
        (Live::Shot, _) => st.shot.map(|s| Take::Clip(s.id)),
        (Live::Toast, Some(Toast { to: To::Downloads(v), .. })) if v.len() == 1 => Some(Take::File(v[0].clone())),
        _ => None,
    }
}

/// The meters, which need no new picture while what they say stays the same.
pub fn meters(st: &State) -> [(u64, String); 5] {
    use super::topic::*;
    [(MEMORY, Island::Memory), (CPU, Island::Cpu), (GPU, Island::Gpu), (DISKS, Island::Disk), (TRAFFIC, Island::Network)].map(|(t, i)| (t, detail(st, i)))
}
/// Those with a curve. It moves on even then.
pub fn curves(st: &State) -> u64 {
    use super::topic::*;
    match st.cfg.bar.meters {
        _ if st.edge().upright() => 0,
        Meters::Full if gpu(st).1 == GpuShows::Load => CPU | GPU,
        Meters::Full => CPU,
        _ => 0,
    }
}
/// The letter of all drives together.
const ALL: char = '*';
/// What the disk island is about. Several drives are as busy as the busiest.
pub fn disk(st: &State) -> Option<Disk> {
    disk_of(&st.cfg.bar, &st.stats.disks)
}
pub fn disk_of(cfg: &Bar, disks: &[Disk]) -> Option<Disk> {
    let mut all = cfg.drives(disks, |d| d.letter).iter().cloned();
    let one = all.next()?;
    Some(all.fold(one, |a, d| Disk { letter: ALL, free: a.free + d.free, total: a.total + d.total, busy: a.busy.max(d.busy), ..a }))
}
/// The graphics card, and what there is to tell about it. Not every one knows its temperature.
fn gpu(st: &State) -> (Option<&Gpu>, GpuShows) {
    let g = st.stats.gpus.first();
    (g, if g.is_some_and(|g| g.celsius.is_none()) && st.cfg.bar.gpu == GpuShows::Temperature { GpuShows::Load } else { st.cfg.bar.gpu })
}

/// What an island says, in words.
pub fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => percent(part(s.mem_used, s.mem_total)) + comma() + &bytes(s.mem_used),
        Island::Cpu => percent(s.cpu),
        Island::Gpu => match gpu(st) {
            (None, _) => String::new(),
            (Some(g), GpuShows::Load) => percent(g.load),
            (Some(g), GpuShows::Memory) => percent(part(g.used, g.total)) + comma() + &bytes(g.used),
            (Some(g), GpuShows::Temperature) => g.celsius.map(|t| temperature(st, t)).unwrap_or_default(),
        },
        Island::Disk => disk(st).map_or(String::new(), |d| {
            let which = if d.letter == ALL { String::new() } else { format!("{}: ", d.letter) };
            which
                + &match st.cfg.bar.disk {
                    DiskShows::Free => tr("{} free").replace("{}", &bytes(d.free)),
                    DiskShows::Activity => tr("{} active").replace("{}", &percent(d.busy)),
                }
        }),
        Island::Network => format!("{} {}{}{} {}", tr("Download"), speed(&st.cfg.bar, s.down), comma(), tr("Upload"), speed(&st.cfg.bar, s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st)
                .flat_map(|(p, all)| {
                    let b = p.balance.as_ref().filter(|_| all.is_empty()).map(|b| pair(&p.name, tr("{} left").replace("{}", &b.text())));
                    all.into_iter().map(|w| pair(format!("{} {}", p.name, super::widgets::window_name(&w)), limit(&st.cfg.ai, w.used))).chain(b)
                })
                .collect();
            let light = super::claude::light(st).map(|l| l.0);
            light.into_iter().chain((!all.is_empty()).then(|| all.join(comma()))).collect::<Vec<_>>().join(". ")
        }
        Island::ScreenTime => span(st.screen.total(st.today())),
        Island::Mail => super::mail::tells(st),
        Island::Phone => super::phone::about(st),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
pub fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Gpu => w("Graphics card"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => Some((super::settings::island_name(i).into(), Act::Toggle(What::Widget(i)))),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Mail => Some((tr("Mails").into(), Act::Mail(OnMail::Show))),
        Island::Phone if st.cfg.phone.on => Some((tr("Phone").into(), Act::Phone(OnPhone::Show))),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray | Island::Desktops | Island::Discord | Island::Phone => None,
    }
}

/// What goes on at the moment, in words, and where a click on it leads. Nothing if nothing does.
fn leads(st: &State, live: &Live) -> Option<(String, Act)> {
    Some(match live {
        Live::Idle => return None,
        Live::Toast => {
            let t = st.toast.as_ref()?;
            (
                pair(t.note.whole_sender(), format!("{}. {}", t.note.title, t.note.body)),
                match &t.to {
                    To::Sender | To::Flash | To::Timer(_) | To::Event(_) => Act::NoteOpen(t.note.id),
                    To::Thread(id) => Act::Agent(id.clone()),
                    To::Job(id) => Act::Claude(OnClaude::Go(id.clone())),
                    To::Update(which) => Act::Open(What::Update(*which)),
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
        Live::Call => (pair(tr("Incoming call"), super::phone::caller(&st.phone.rings.as_ref()?.call)), Act::Phone(OnPhone::Show)),
        Live::Agents => match st.busy_agents()[..] {
            [a] => (pair(&a.title, doing(a.phase)), Act::Agent(a.id.clone())),
            [a, ..] if a.by != Maker::T3 => (a.by.name().into(), Act::Agent(a.id.clone())),
            _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
        },
        Live::Volume => (tr("Volume").into(), Act::Toggle(What::Quick(Quick::Sound))),
        Live::Light => (tr("Brightness").into(), Act::Toggle(What::Quick(Quick::Main))),
        Live::Keyboard => (pair(tr("Keyboard language"), &st.keyboard.layout()?.name), Act::Open(What::Menu(Menu::Keyboard))),
        Live::Hint => (st.hint.as_ref().map(|h| format!("{} {}", h.what, h.how).trim().into())?, Act::Toggle(What::Home)),
        Live::Timer => (tr("Timer").into(), Act::Toggle(What::Home)),
        Live::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
        Live::Code => (pair(tr("Copy"), &st.code.as_ref()?.digits), Act::CopyCode),
        Live::Desk(..) => (tr("Reopening").into(), Act::Desk(OnDesk::Show(st.desks.run.as_ref()?.shelf))),
        Live::Todo(_) => (st.calling().iter().map(|i| st.todos[*i].text.as_str()).collect::<Vec<_>>().join(comma()), Act::Todo(OnTodo::Show)),
        Live::Downloads => (tr("Downloads").into(), Act::Download(OnDownload::Show)),
        Live::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Player)),
        Live::Next(start, title) => (pair(st.clock(minutes(*start)), title), Act::Toggle(What::Calendar)),
    })
}

/// The AI accounts on the bar, each with the limits that stand for it. One that has none has a balance.
pub fn on_bar(st: &State) -> impl Iterator<Item = (&Plan, Vec<Window>)> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 == Showing::Bar).map(|(p, _)| (p, p.shown(&st.cfg.ai, utc(st))))
}
/// Limits around each other, the first one outside, in this colour until one is nearly used up.
fn limit_rings(ui: &Ui, r: Rect, all: &[Window], radius: f32, width: f32, quiet: Color) {
    for (i, w) in all.iter().enumerate() {
        let (c, v) = (&ui.c, w.used / 100.0);
        let col = if v > 0.8 { load_color(c, v) } else { quiet };
        ui.p.ring(r.cx(), r.cy(), radius - (width + 1.4) * i as f32, width, ui.st.cfg.ai.shown(v), col, load_track(c, v));
    }
}

/// 0–1, also of nothing.
pub fn part(used: u64, total: u64) -> f32 {
    used as f32 / total.max(1) as f32
}
pub fn percent(v: f32) -> String {
    against(v.clamp(0.0, 1.0))
}
/// Not a part of something, but how large it is against what it was designed with. That can be more than 100%.
pub fn against(v: f32) -> String {
    smooth_core::i18n::percent((v.max(0.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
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
pub fn words(ai: &Ai) -> &'static str {
    if ai.count == Count::Left {
        tr("{} left")
    } else {
        tr("{} used")
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    words(ai).replace("{}", &percent(ai.shown(used / 100.0)))
}
/// Bytes in a second, told in bits if that is what is wanted.
pub fn speed(bar: &Bar, v: f64) -> String {
    if !bar.bits {
        return format!("{}{}", bytes(v as u64), tr("/s"));
    }
    // Not in steps of 1024: that is how connections are sold and Windows tells their speed.
    let (v, unit) = match v * 8.0 {
        v if v >= 1e9 => (v / 1e9, tr("Gbps")),
        v if v >= 1e6 => (v / 1e6, tr("Mbps")),
        v => (v / 1e3, tr("Kbps")),
    };
    let v = if v >= 100.0 || unit == tr("Kbps") { format!("{v:.0}") } else { tenths(v) };
    format!("{v} {unit}")
}
/// One that is as wide as they usually get, so that the island does not change its size all the time.
fn wide_speed(bar: &Bar) -> String {
    speed(bar, if bar.bits { 11.1e6 } else { 93.1e6 })
}

/// Stands for the graphics card, for which the font has no sign.
const CARD: char = '\0';
fn sign(ui: &Ui, glyph: char, r: Rect, size: f32, col: Color) {
    if glyph != CARD {
        return ui.p.icon(glyph, r, size, col);
    }
    // A board with two fans, and its connector below.
    let k = size / 15.0;
    let (w, line) = (1.2 * k.max(0.8), |x, y, w, h| rect(r.cx() + x * k, r.cy() + y * k, w * k, h * k));
    ui.p.stroke(line(-7.5, -5.0, 15.0, 9.5), 1.8 * k, w, col);
    for x in [-5.7, 0.7] {
        ui.p.stroke(line(x, -2.8, 5.0, 5.0), 2.5 * k, w, col);
    }
    ui.p.fill(line(-5.0, 5.3, 6.5, 1.6), 0.5 * k, col);
}
fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        sign(ui, glyph, r, 10.0, c.dim);
    });
}
/// The last `n` loads.
pub fn curve(ui: &Ui, r: Rect, loads: &VecDeque<f32>, n: usize, width: f32) {
    let last = loads.back().copied().unwrap_or(0.0);
    let all: Vec<f32> = std::iter::repeat_n(0.0, n.saturating_sub(loads.len())).chain(loads.iter().skip(loads.len().saturating_sub(n)).copied()).collect();
    ui.p.chart(r, &all, width, load_color(&ui.c, last), true);
}

fn in_units(st: &State, t: f32) -> (i32, &'static str) {
    let (t, unit) = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { (t * 1.8 + 32.0, "°F") } else { (t, "°C") };
    (t.round() as i32, unit)
}
pub fn degrees(st: &State, t: f32) -> String {
    format!("{}°", in_units(st, t).0)
}
/// That of a part of the computer. Beside loads and sizes the unit is part of it.
pub fn temperature(st: &State, t: f32) -> String {
    let (t, unit) = in_units(st, t);
    format!("{t} {unit}")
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
    if st.sound.muted {
        g::MUTE
    } else {
        loud(st.sound.volume)
    }
}
pub fn loud(v: f32) -> char {
    match (v * 100.0) as u32 {
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else if b.saver {
        g::SAVER[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}
/// What stands out about a battery. `rest` is for one that is simply there.
pub fn battery_color(b: &Battery, c: &Palette, rest: Color) -> Color {
    if b.percent <= 10 && !b.plugged {
        c.bad
    } else if b.saver {
        c.warn
    } else if b.charging {
        c.good
    } else {
        rest
    }
}
pub fn device_glyph(k: DeviceKind) -> char {
    match k {
        DeviceKind::Other => g::BLUETOOTH,
        DeviceKind::Headphones => g::HEADPHONES,
        DeviceKind::Speaker => g::SPEAKER,
        DeviceKind::Keyboard => g::KEYBOARD,
        DeviceKind::Mouse => g::MOUSE,
        DeviceKind::Gamepad => g::GAMEPAD,
        DeviceKind::Phone => g::PHONE,
    }
}
/// The battery of a device is nobody's business until it runs out.
pub fn device_color(percent: u8, c: &Palette) -> Color {
    match percent {
        0..=10 => c.bad,
        11..=Status::LOW => c.warn,
        _ => c.dim,
    }
}

/// The symbols that open the quick settings, from left to right.
fn symbols(st: &State) -> Vec<Symbol> {
    let all = [
        (Symbol::Microphone, !st.in_use.microphone.is_empty()),
        (Symbol::Camera, !st.in_use.camera.is_empty()),
        (Symbol::Network, true),
        (Symbol::Sound, true),
        (Symbol::Battery, st.battery.is_some()),
    ];
    all.into_iter().filter(|(s, there)| *there && st.cfg.date.shows(*s)).map(|(s, _)| s).collect()
}
/// Is there always one of them to click on? What is only in use now and then does not count.
pub fn opens_quick(st: &State) -> bool {
    symbols(st).iter().any(|s| !matches!(s, Symbol::Microphone | Symbol::Camera))
}
/// What they say, in words.
pub fn status(st: &State) -> Vec<String> {
    let words = |s: &Symbol| match s {
        Symbol::Microphone => Some(tr("{} is listening").replace("{}", &st.app_name(st.in_use.microphone.first()?))),
        Symbol::Camera => Some(pair(tr("Camera in use"), st.app_name(st.in_use.camera.first()?))),
        Symbol::Network if st.net.flight => Some([tr("Airplane mode"), &st.net.name].join(" ").trim_end().to_string()),
        Symbol::Network if st.net.name.is_empty() => Some(tr("Not connected").to_string()),
        Symbol::Network => Some(st.net.name.clone()),
        Symbol::Sound if st.sound.muted => Some(tr("Muted").to_string()),
        Symbol::Sound => Some(format!("{} {}", tr("Volume"), percent(st.sound.volume))),
        Symbol::Battery => st.battery.as_ref().map(|b| smooth_core::i18n::percent(b.percent) + comma() + &super::quick::battery(b)),
        _ => None,
    };
    symbols(st).iter().filter_map(words).collect()
}

/// The pinned icons, and how many of them a screen has room for. Without the arrow one place is for the number of the others.
fn pinned_tray(st: &State, ctx: Ctx) -> (Vec<usize>, usize) {
    let (pins, slots) = (st.tray_pins(), ((st.edge().turn((ctx.w, ctx.h)).0 * 0.18 / 32.0) as usize).max(2));
    let visible = if pins.len() > slots && !st.cfg.bar.tray_arrow { slots - 1 } else { pins.len().min(slots) };
    (pins, visible)
}
/// What is behind the arrow.
pub fn other_tray(st: &State, ctx: Ctx) -> Vec<usize> {
    let (pins, visible) = pinned_tray(st, ctx);
    let mut all = if st.cfg.bar.tray_arrow { st.tray_icons() } else { vec![] };
    all.retain(|i| !pins[..visible].contains(i));
    all
}

/// The edge of the screen the bar is at, for what is painted: in a language that is read from right to left the painter turns
/// both sides around, but an upright bar stays where it is.
fn edge(st: &State) -> Edge {
    match st.edge() {
        Edge::Left if st.rtl => Edge::Right,
        Edge::Right if st.rtl => Edge::Left,
        e => e,
    }
}
/// The middle of a slot, so long along the bar and so deep.
fn cell(slot: Rect, edge: Edge, long: f32, deep: f32) -> Rect {
    let (w, h) = edge.turn((long, deep));
    slot.center(w, h)
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let ((pins, visible), arrow) = (pinned_tray(st, ctx), st.cfg.bar.tray_arrow);
    let others = !other_tray(st, ctx).is_empty();
    if pins.is_empty() && !others {
        return;
    }
    let edge = edge(st);
    f.gap(5.0);
    if others {
        f.add(28.0, |ui, r| {
            let q = cell(r, edge, 28.0, 32.0);
            // To where they open.
            let way = match edge {
                Edge::Bottom => g::UP,
                Edge::Top => g::DOWN,
                Edge::Left => g::RIGHT,
                Edge::Right => g::LEFT,
            };
            ui.p.icon(way, q, 11.0, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Widget(Island::Tray))).alt = Act::Open(What::Quick(Quick::Tray));
        });
    }
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0), 11.0));
    }
    if visible < pins.len() && !arrow {
        f.add(36.0, |ui, r| {
            let q = cell(r, edge, 36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

/// What a virtual desktop is called.
pub fn desk_name(st: &State, n: usize) -> String {
    match st.virtuals.all.get(n).map_or("", |d| &d.name) {
        "" => tr("Desktop {}").replace("{}", &(n + 1).to_string()),
        name => format!("{} · {name}", n + 1),
    }
}
fn desks(f: &mut Flow, st: &State) {
    let (c, edge) = (f.c, st.edge());
    f.gap(8.0);
    for (n, d) in st.virtuals.all.iter().enumerate() {
        let on = n == st.virtuals.shown;
        let w = if st.cfg.bar.desktops == Desks::Numbers || on { 26.0 } else { 18.0 };
        f.add(w, |ui, r| {
            let name = desk_name(st, n);
            let s = ui.spot(cell(r, edge, w, 30.0), &name, 10.0, Act::Desktop(n));
            s.alt = Act::Open(What::Menu(Menu::Desktops));
            s.role = Role::Radio(on);
            s.tip = Some(name);
            if st.cfg.bar.desktops == Desks::Dots {
                let (w, col) = if on { (20.0, c.accent) } else { (7.0, c.faint) };
                // It keeps its identity, so it stretches when it becomes the one that is shown.
                return ui.out.sprites.push(Sprite { key: format!("desk:{}", d.id), r: cell(r, edge, w, 7.0), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
            if on {
                ui.p.fill(r.center(22.0, 22.0), 11.0, c.accent);
            }
            ui.center(&(n + 1).to_string(), r, 12.0, 600, if on { c.on_accent } else { c.dim });
        });
    }
    f.gap(8.0);
}

/// One number with a ring around the sign, or all by itself. Then its colour has to say when it is too much.
fn short(f: &mut Flow, form: Meters, glyph: char, v: f32, says: &str, like: &str) {
    let c = f.c;
    if form == Meters::Number {
        let w = f.wide(says, 13.0, 600).max(f.wide(like, 13.0, 600)).ceil() + 1.0;
        return f.add(w, |ui, r| ui.center(says, r, 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text }));
    }
    gauge(f, v, glyph);
    f.step(6.0);
    f.sized(says, like, 13.0, 600, c.text);
}
/// How much of some memory is taken.
fn filled(f: &mut Flow, form: Meters, glyph: char, used: u64, total: u64) {
    let (c, v) = (f.c, part(used, total));
    if form != Meters::Full {
        return short(f, form, glyph, v, &percent(v), &percent(1.0));
    }
    gauge(f, v, glyph);
    f.gap(8.0);
    f.sized(&percent(v), &percent(1.0), 13.0, 600, c.text);
    f.gap(6.0);
    // As wide as with a digit after the point, which is not always there.
    const GB: u64 = 1 << 30;
    f.sized(&bytes(used), &bytes(total / GB * GB + GB * 4 / 5), 12.5, 400, c.dim);
}
/// How hard something works, now and lately. `None`: nobody knows.
fn busy(f: &mut Flow, form: Meters, glyph: char, load: Option<f32>, lately: &VecDeque<f32>) {
    let (c, says) = (f.c, load.map_or("–".into(), percent));
    if form != Meters::Full {
        return short(f, form, glyph, load.unwrap_or(0.0), &says, &percent(1.0));
    }
    f.add(17.0, |ui, r| sign(ui, glyph, r, 15.0, c.dim));
    f.gap(7.0);
    f.sized(&says, &percent(1.0), 13.0, 600, c.text);
    f.gap(8.0);
    f.add(52.0, |ui, r| curve(ui, r.center(52.0, 18.0), lately, 30, 1.6));
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let (c, day) = (f.c, st.today());
    match i {
        Island::Status => return date(f, st, ctx),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Desktops => return desks(f, st),
        Island::Ai => return limits(f, st),
        Island::Mail => return letters(f, st),
        Island::Phone => return phone(f, st),
        Island::Discord => return talk(f, st),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        _ => {}
    }
    let form = match i.meter() {
        true if f.down => Meters::Compact,
        true => st.cfg.bar.meters,
        false => Meters::Full,
    };
    // A ring is as far from the round end as from the edges.
    let (before, after) = match form {
        _ if f.down => (8.0, 9.0),
        Meters::Full => (10.0, 14.0),
        Meters::Compact if i != Island::Network => (8.0, 11.0),
        _ => (12.0, 12.0),
    };
    f.gap(before);
    match i {
        Island::Memory => filled(f, form, g::MEMORY, st.stats.mem_used, st.stats.mem_total),
        Island::Cpu => busy(f, form, g::CPU, Some(st.stats.cpu), &st.cpu),
        Island::Gpu => match gpu(st) {
            (Some(g), GpuShows::Memory) => filled(f, form, CARD, g.used, g.total),
            (Some(Gpu { celsius: Some(t), .. }), GpuShows::Temperature) => {
                if form != Meters::Number {
                    f.gap(12.0 - before);
                    f.add(17.0, |ui, r| sign(ui, CARD, r, 15.0, c.dim));
                    f.step(7.0);
                }
                f.sized(&temperature(st, *t), &temperature(st, 88.0), 13.0, 600, c.text);
            }
            (g, _) => busy(f, form, CARD, g.map(|g| g.load), st.gpu.of(g.map_or(0, |g| g.id))),
        },
        Island::Disk => {
            let d = disk(st).unwrap_or_default();
            let v = if d.total > 0 { 1.0 - part(d.free, d.total) } else { 0.0 };
            match st.cfg.bar.disk {
                DiskShows::Free if form != Meters::Full => short(f, form, g::DISK, v, &bytes(d.free), ""),
                DiskShows::Activity if form != Meters::Full => short(f, form, g::DISK, d.busy, &percent(d.busy), &percent(1.0)),
                DiskShows::Free => {
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), &percent(1.0), 13.0, 600, c.text);
                }
            }
        }
        // The unit has a line of its own.
        Island::Network if f.down => {
            for (way, v) in [('↑', st.stats.up), ('↓', st.stats.down)] {
                let says = speed(&st.cfg.bar, v);
                let (n, unit) = says.rsplit_once(' ').unwrap_or((&says, ""));
                let w = f.wide(n, 12.0, 600).ceil() + 1.0;
                f.gap(if way == '↓' { 4.0 } else { 1.0 });
                f.add(14.0, |ui, r| {
                    let mut l = r.center(w + 9.0, r.h);
                    ui.text(&way.to_string(), l.cut_left(9.0), 11.0, 600, c.accent);
                    ui.text(n, l, 12.0, 600, c.text);
                });
                f.text(unit, 10.5, 400, c.dim);
            }
        }
        // One above the other, and the one that comes in at the bottom.
        Island::Network if form != Meters::Full => {
            let lines = [('↑', st.stats.up, -14.5), ('↓', st.stats.down, 0.5)].map(|(way, v, y)| (way.to_string(), speed(&st.cfg.bar, v), y));
            let w = lines.iter().map(|l| f.wide(&l.1, 11.5, 400)).fold(f.wide(&wide_speed(&st.cfg.bar), 11.5, 400), f32::max).ceil() + 1.0;
            f.add(13.0 + w, |ui, r| {
                for (way, v, y) in &lines {
                    let l = rect(r.x, r.cy() + y, r.w, 14.0);
                    ui.text(way, l, 11.5, 600, c.accent);
                    ui.text(v, rect(l.x + 13.0, l.y, w, l.h), 11.5, 400, c.text);
                }
            });
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(&st.cfg.bar, v), &wide_speed(&st.cfg.bar), 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        // The week is a line below the number.
        Island::Github if f.down => {
            let (today, week) = week(st, day);
            f.gap(3.0);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(2.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(4.0);
            f.add(10.0, |ui, r| {
                for (i, level) in week.into_iter().enumerate() {
                    ui.p.fill(rect(r.cx() - 16.5 + 5.0 * i as f32, r.y, 3.0, r.h), 1.5, level_color(&c, level));
                }
            });
            f.gap(4.0);
        }
        Island::Github => {
            let (today, week) = week(st, day);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for (i, level) in week.into_iter().enumerate() {
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i < 6 { 3.0 } else { 0.0 });
            }
        }
        // Only the app used most, and the hours above the minutes.
        Island::ScreenTime if f.down => {
            for (id, _) in st.screen.top(day, 1) {
                f.add(24.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(2.0);
            }
            for part in span(st.screen.total(day)).split(' ') {
                f.text(part, 12.5, 600, c.text);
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
            let down = f.down;
            f.add(if down { 30.0 } else { 74.0 }, |ui, r| {
                let r = if down { r.inset(5.0, 0.0) } else { r.inset(0.0, 5.0) };
                match st.desktops.get(&ctx.monitor) {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(after);
}

/// How far the limits of the AI accounts are used, and a light as long as something there is to be clicked on.
fn limits(f: &mut Flow, st: &State) {
    let (c, cfg) = (f.c, &st.cfg.ai);
    let mut all: Vec<_> = on_bar(st).filter(|(p, w)| !w.is_empty() || p.balance.is_some()).map(|(p, w)| (Some(p), w)).collect();
    // Small things, quiet until a limit is nearly used up. The rest is a click away.
    let quiet = matches!(cfg.detail, Detail::Rings | Detail::Apart);
    let ringed = all.iter().filter(|x| !x.1.is_empty()).count();
    // The rings of only one account can say whose they are.
    let marks = matches!(cfg.detail, Detail::Apart | Detail::Marks) || quiet && ringed == 1;
    if cfg.detail == Detail::Rings && !cfg.both && ringed > 1 {
        let first = all.iter().filter_map(|x| x.1.first().cloned()).take(3).collect();
        all.retain(|x| x.1.is_empty());
        all.insert(0, (None, first));
    }
    // The rings, their lines, and the mark in them.
    let (size, width, mark) = match (marks, cfg.both) {
        _ if all.is_empty() => (RING, 0.0, 17.0),
        (true, true) => (29.0, 2.2, 11.0),
        (true, false) => (26.0, 2.3, 13.0),
        (false, both) if quiet || both => (23.5, 2.3, 0.0),
        _ => (20.0, 3.0, 0.0),
    };
    let edge = (f.h - size) / 2.0;
    if all.is_empty() {
        f.gap(edge);
        f.add(size, |ui, r| super::marks::draw(ui.p, "Claude", r.center(mark, mark), c.text));
    }
    for (i, (p, windows)) in all.iter().enumerate() {
        let ringed = !windows.is_empty();
        f.gap(match i {
            0 if quiet && ringed => edge,
            0 if f.down => 11.0,
            0 => 10.0,
            _ if quiet && ringed => 8.0,
            _ => 12.0,
        });
        let mark = if ringed { mark } else { 16.0 };
        if ringed || marks {
            f.add(if ringed { size } else { mark }, |ui, r| {
                limit_rings(ui, r, windows, (size - width) / 2.0, width, if quiet { c.dim } else { c.accent });
                if let Some(p) = p.filter(|_| marks) {
                    super::marks::draw(ui.p, &p.maker, r.center(mark, mark), c.text);
                }
            });
        }
        let Some(p) = p.filter(|_| !(quiet && ringed)) else { continue };
        f.step(if ringed || marks { 7.0 } else { 0.0 });
        if cfg.detail == Detail::Names && !f.down {
            f.text(&p.name, 12.5, 400, c.dim);
            f.gap(5.0);
        }
        for (i, w) in windows.iter().enumerate() {
            f.step(if i > 0 { 6.0 } else { 0.0 });
            // A limit changes every few minutes, not all the time like a load, so no room is kept for more digits.
            f.sized(&percent(cfg.shown(w.used / 100.0)), "", 13.0, 600, if i > 0 { c.dim } else { c.text });
        }
        if let Some(b) = p.balance.as_ref().filter(|_| !ringed) {
            f.text(&b.text(), 13.0, 600, if b.amount > 0.0 { c.text } else { c.bad });
        }
    }
    if let Some((says, waits)) = super::claude::light(st) {
        let col = if waits { c.warn } else { c.accent };
        f.gap(if f.down { 5.0 } else { 10.0 });
        f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 4.0, col));
        if !f.down {
            f.gap(6.0);
            f.text(&says, 13.0, 600, col);
        }
        f.end();
    } else if all.last().is_none_or(|x| quiet && !x.1.is_empty()) {
        f.gap(edge);
    } else {
        f.end();
    }
}

/// Who has written, and how many letters are new. An upright bar has room for one of them.
fn letters(f: &mut Flow, st: &State) {
    let c = f.c;
    let (n, stuck, from) = (st.mail.news(), st.mail.stuck().is_some(), super::mail::senders(st, if f.down { 1 } else { 3 }));
    if from.is_empty() || stuck && n == 0 {
        return f.add(H, |ui, r| ui.p.icon(g::MAIL, r, 16.0, if stuck { c.warn } else { c.dim }));
    }
    // As round as the end of the island.
    f.gap((f.h - FACE) / 2.0);
    if stuck {
        f.step(4.0);
        f.icon(g::MAIL, 16.0, c.warn);
        f.step(6.0);
    }
    for (i, l) in from.iter().enumerate() {
        f.gap(if i > 0 { 3.0 } else { 0.0 });
        f.add(FACE, |ui, r| face(ui.p, &ui.c, l.sender(), r.center(FACE, FACE), if n > 0 { 1.0 } else { 0.55 }));
    }
    f.step(7.0);
    if n > 0 {
        f.text(&super::mail::count(n), 13.0, 600, c.text);
    } else {
        f.text(&super::home::ago(st, from[0].at), 12.5, 400, c.dim);
    }
    f.end();
}
/// How full the phone is, and what has rung on it.
fn phone(f: &mut Flow, st: &State) {
    if !st.cfg.phone.on {
        return;
    }
    let (c, p) = (f.c, st.phone.ready());
    let battery = p.and_then(|p| p.battery);
    let (news, apps) = p.map_or((0, vec![]), |p| (super::phone::news(p), super::phone::apps(p, if f.down { 1 } else { 3 })));
    if battery.is_none() && apps.is_empty() {
        return f.add(H, |ui, r| ui.p.icon(g::PHONE, r, 16.0, if p.is_some() { c.dim } else { c.faint }));
    }
    // That goes around it, as round as the end of the island.
    f.gap((f.h - RING) / 2.0);
    f.add(RING, |ui, r| {
        let (sign, lit) = (super::phone::sign(p), if news > 0 { c.accent } else { c.text });
        let Some(b) = battery else { return ui.p.icon(sign, r, 16.0, lit) };
        let col = if super::phone::low(b) { c.bad } else { c.good };
        ui.p.ring(r.cx(), r.cy(), RING / 2.0 - 1.2, 2.4, b.percent as f32 / 100.0, col, c.track);
        // News come first. That it is being charged is still to be seen by the colour.
        let (glyph, size) = if b.charging && news == 0 { (g::BOLT, 11.0) } else { (sign, 12.0) };
        ui.p.icon(glyph, r, size, if b.charging { c.good } else { lit });
    });
    f.step(7.0);
    if let (true, Some(b)) = (apps.is_empty(), battery) {
        f.sized(&super::phone::charge(b), &smooth_core::i18n::percent(88), 13.0, 600, if super::phone::low(b) { c.bad } else { c.text });
    }
    for n in &apps {
        f.add(APP, |ui, r| super::phone::picture(ui, &n.app, &n.picture, r.center(APP, APP)));
        f.gap(3.0);
    }
    if news > apps.len() {
        f.gap(if f.down { 0.0 } else { 3.0 });
        f.text(&super::mail::count(news), 13.0, 600, c.text);
    }
    f.end();
}
/// As long as somebody talks in Discord: whether they are heard, whether they hear the others, where they are, and the
/// way out.
fn talk(f: &mut Flow, st: &State) {
    let (c, d, edge) = (f.c, &st.discord, st.edge());
    let Some(room) = d.room() else { return };
    let press = |f: &mut Flow, glyph: char, col: Color, label: &str, act: OnDiscord| {
        f.add(34.0, |ui, r| {
            let q = cell(r, edge, 34.0, 32.0);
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
    let (title, col) = (super::discord::title(d), if room.linked { c.text } else { c.dim });
    if f.down {
        // Its name has no room there, only in the tip.
        press(f, g::CHAT, col, &title, OnDiscord::Show);
    } else {
        chunk(f, tr("Call in Discord"), title.clone(), Act::Discord(OnDiscord::Show), |f| {
            let w = f.wide(&title, 13.0, 600).ceil() + 1.0;
            f.add(w.min(ROOM), |ui, r| ui.text(&title, r, 13.0, 600, col));
        });
    }
    press(f, g::HANG_UP, c.bad, tr("Hang up"), OnDiscord::HangUp);
    f.gap(4.0);
}

/// What was done on GitHub today, and how much on each of the last seven days.
fn week(st: &State, day: Date) -> (u32, [u8; 7]) {
    let on = |d: Date| st.github.iter().find(|x| x.0 == d);
    (on(day).map_or(0, |d| d.2), std::array::from_fn(|i| on(day.add(i as i64 - 6)).map_or(0, |d| d.1)))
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

/// Where the icon of an app goes.
fn place(r: Rect, icon: f32, edge: Edge) -> Rect {
    let (x, y) = edge.inward(1.0);
    rect(r.cx() - icon / 2.0 + x, r.cy() - icon / 2.0 + y, icon, icon)
}
/// The place of a mark that begins there along the bar. Icons grow away from the edge of the screen, so it is on the side
/// of the edge.
fn mark(r: Rect, edge: Edge, from: f32, len: f32) -> Rect {
    match edge {
        Edge::Bottom => rect(from, r.bottom() - 6.0, len, 3.4),
        Edge::Top => rect(from, r.y + 2.6, len, 3.4),
        Edge::Left => rect(r.x + 2.6, from, 3.4, len),
        Edge::Right => rect(r.right() - 6.0, from, 3.4, len),
    }
}

/// What the icon of a task is about: its app, or one window when each has its own.
pub struct AppButton {
    pub name: String,
    pub act: Act,
    pub menu: Act,
    key: String,
}
pub fn button(st: &State, t: &smooth_core::tasks::Task) -> AppButton {
    let id = t.id.clone();
    match st.one(t) {
        Some(w) => AppButton { name: w.title.clone(), act: Act::One(id.clone(), w.hwnd), key: st.icon_of(&id, w.hwnd), menu: Act::Open(What::Menu(Menu::One(id, w.hwnd))) },
        None => AppButton { name: st.app_name(&id), act: Act::App(id.clone()), key: id.clone(), menu: Act::Open(What::Menu(Menu::App(id))) },
    }
}

/// How wide the title next to an icon is, and all of them together. They share what the icons leave of a good part of the
/// screen, and go when that is too little to read.
pub fn titles(st: &State, ctx: Ctx) -> (f32, f32) {
    if !st.cfg.bar.titles || st.cfg.bar.several != Several::Apart || st.edge().upright() {
        return (0.0, 0.0);
    }
    let all = st.tasks_on(ctx.monitor);
    let n = all.iter().filter(|t| !t.windows.is_empty()).count() as f32;
    let each = ((ctx.w * 0.42 - all.len() as f32 * SLOT) / n.max(1.0)).min(130.0).floor();
    if each < 44.0 {
        (0.0, 0.0)
    } else {
        (each, each * n)
    }
}

/// The apps as they are on the bar, for the foot of what comes out of them.
pub fn dock(ui: &mut Ui, r: Rect) {
    let (st, ctx, c, sh) = (ui.st, ui.ctx, ui.c, ui.p.shared());
    apps(&mut Flow { x: r.x, y: r.y, ..Flow::new(Some(ui), sh, c, r.h, false) }, st, ctx);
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
    let (c, edge) = (f.c, edge(st));
    let icon = st.cfg.bar.icon_size;
    let title = titles(st, ctx).0;
    f.gap(5.0);
    let tasks = st.tasks_on(ctx.monitor);
    // Without the button there has to be another way to Start, and something else on the island.
    if st.cfg.bar.start_button || !st.cfg.general.win_key || tasks.is_empty() {
        f.add(SLOT, |ui, r| {
            let a = cell(r, edge, 36.0, 32.0);
            ui.out.sprites.push(Sprite { key: Bar::START.into(), r: a.center(icon, icon), draw: start(st), badge: None, magnify: true });
            let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
            s.alt = Act::Open(What::Menu(Menu::System));
            s.pic = Some(Bar::START.into());
        });
    }
    let n = tasks.len().min(ctx.apps);
    for (i, t) in tasks[..n].iter().enumerate() {
        let title = if t.windows.is_empty() { 0.0 } else { title };
        f.add(SLOT + title, |ui, all| {
            let r = rect(all.x, all.y, all.w - title, all.h);
            let AppButton { name, act, menu, key } = button(st, t);
            let on = t.windows.contains(&st.active);
            let recent = |t: &smooth_core::tasks::Task| t.windows.is_empty() && !t.pinned;
            if recent(t) && (i == 0 || !recent(&tasks[i - 1])) {
                let line = if edge.upright() { rect(all.cx() - 9.0, all.y - 0.5, 18.0, 1.0) } else { rect(all.x - 0.5, all.cy() - 9.0, 1.0, 18.0) };
                ui.p.fill(line, 0.5, c.track);
            }
            if title > 0.0 {
                ui.text(&name, rect(r.right() - 2.0, r.y, title - 6.0, r.h), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            }
            let alert = st.alert(t);
            let open = if t.windows.is_empty() || key != t.id { String::new() } else { comma().to_string() + &plural(t.windows.len() as u64, "window", "windows") };
            let s = ui.spot(cell(all, edge, SLOT + title - 4.0, 34.0), &format!("{name}{open}"), 11.0, act);
            s.alt = menu;
            let progress = st.progress(t);
            let far = progress.map(|p| smooth_core::i18n::percent(p.percent));
            s.tip = st.cfg.bar.labels.then(|| far.as_ref().map_or(name.clone(), |p| format!("{name} · {p}")));
            s.drag = Some(key.clone());
            s.pic = s.drag.clone();
            let badge = st.badge(t);
            s.detail = match (far, &badge) {
                (Some(p), _) => p,
                (_, Some(Badge::Number(n))) => n.clone(),
                _ if alert => tr("Wants your attention").into(),
                _ => String::new(),
            };
            let icon = place(r, icon, edge);
            let draw = match st.app_icon(&t.id) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: key.clone(), r: icon, draw, badge, magnify: true });
            if st.digits && i < 9 && ctx.monitor == st.main {
                let at = rect(icon.right() - 10.0, icon.y - 4.0, 17.0, 17.0);
                ui.out.sprites.push(Sprite { key: format!("number:{key}"), r: at, draw: Drawn::Number(i + 1), badge: None, magnify: false });
            }
            if alert {
                ui.p.fill(cell(r, edge, 36.0, 34.0), 11.0, c.warn.alpha(0.22));
            }
            if let Some(p) = progress {
                // The dot grows along a line below it, or next to it from the bottom up. It comes first, since each goes
                // beneath the ones before.
                let col = match p.pace {
                    Pace::Going => c.accent,
                    Pace::Paused => c.warn,
                    Pace::Failed => c.bad,
                };
                let mut line = |key: String, w, col| {
                    let from = if edge.upright() { icon.bottom() - w } else { icon.x };
                    ui.out.sprites.push(Sprite { key, r: mark(r, edge, from, w), draw: Drawn::Dot(col), badge: None, magnify: false })
                };
                line(format!("dot:{key}"), (icon.w * p.percent as f32 / 100.0).max(4.0), col);
                line(format!("line:{key}"), icon.w, c.faint.alpha(c.faint.a * 0.6));
            } else if !t.windows.is_empty() && (alert || st.cfg.bar.marks != Marks::None) {
                let lines = st.cfg.bar.marks == Marks::Lines;
                let w = match t.windows.len() {
                    _ if lines => icon.w * if on || alert { 1.0 } else { 0.6 },
                    _ if on || alert => 16.0,
                    1 => 4.0,
                    _ => 9.0,
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{key}"), r: mark(r, edge, edge.turn(r.center_point()).0 - w / 2.0, w), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(cell(r, edge, 36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    if st.cfg.bar.recycle_bin {
        f.add(SLOT, |ui, r| {
            ui.p.icon(g::DELETE, r, 18.0, c.dim);
            let s = ui.spot(cell(r, edge, 38.0, 34.0), tr("Recycle Bin"), 11.0, Act::Url(BIN.into()));
            s.alt = Act::Open(What::Menu(Menu::RecycleBin));
            s.tip = st.cfg.bar.labels.then(|| tr("Recycle Bin").into());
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
        format!("{hello}{}{name}", comma())
    }
}
/// What the island of the date says before all the rest while nothing is going on.
fn resting(st: &State) -> Option<String> {
    match st.cfg.pill.at_rest {
        AtRest::Nothing => None,
        AtRest::Greeting => Some(greeting(st)),
        AtRest::Words => Some(st.cfg.pill.words.trim().to_string()).filter(|w| !w.is_empty()),
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour && st.pal.edge.is_none()).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits on the island of the date.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(END + PART, (H - SHOT_H) / 2.0, w, SHOT_H))
}

/// The island of the date: what goes on at the moment, and then what is always there. A message has it for itself.
fn date(f: &mut Flow, st: &State, ctx: Ctx) {
    let (c, live) = (f.c, if f.down { st.rests() } else { st.live(ctx.monitor) });
    if !f.down && tells_all(&live) {
        return message(f, st);
    }
    // The rest can be on the status bar alone. Without anything that goes on there is no such island then.
    let (idle, above) = (live == Live::Idle, ctx.top && st.date_above());
    if idle && above {
        return;
    }
    f.gap(END);
    if f.down {
        sign_of(f, st, ctx);
    } else {
        let others = 2.0 * END + always_wide(f, st, ctx, &live);
        tells(f, st, ctx, &live, others);
    }
    if !above {
        if !idle {
            let (w, h) = if f.down { (16.0, 1.0) } else { (1.0, 16.0) };
            f.add(1.0, |ui, r| ui.p.fill(r.center(w, h), 0.0, c.line));
        }
        always(f, st, idle);
    }
    f.gap(END);
}
/// The way to Home, the weather, what the keyboard types, the devices, the signs and the time.
fn always(f: &mut Flow, st: &State, idle: bool) {
    let words = if idle && !f.down { resting(st) } else { None };
    way_home(f, st, words);
    if st.cfg.date.shows(Symbol::Weather) {
        weather(f, st);
    }
    language(f, st);
    devices(f, st);
    quick(f, st);
    clock(f, st, st.cfg.date.shows(Symbol::Clock));
}
/// How much of the island all that takes, with the line before it.
fn always_wide(f: &Flow, st: &State, ctx: Ctx, live: &Live) -> f32 {
    if ctx.top && st.date_above() {
        return 0.0;
    }
    let mut f = f.blank();
    always(&mut f, st, *live == Live::Idle);
    f.x + 1.0
}
pub fn way_home(f: &mut Flow, st: &State, words: Option<String>) {
    let (c, n) = (f.c, st.unread());
    let about = if n > 0 { plural(n as u64, "notification", "notifications") } else { String::new() };
    chunk(f, tr("Home"), about, Act::Toggle(What::Home), |f| {
        if n > 0 {
            f.icon(g::BELL, 14.0, c.accent);
            f.step(5.0);
            f.text(&super::mail::count(n), 13.0, 600, c.text);
        } else {
            f.icon(g::HOME, 14.5, c.text);
        }
        if let Some(words) = words {
            f.gap(9.0);
            let w = f.wide(&words, 13.5, 600).min(WORDS).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&words, r, 13.5, 600, c.text));
        }
    });
}
pub fn weather(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(w) = &st.weather else { return };
    chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), |f| {
        f.add(18.0, |ui, r| crate::ui::weather(ui.p, &ui.c, w.sky, w.day, r.center(18.0, 18.0)));
        f.step(5.0);
        f.text(&degrees(st, w.temp), 13.0, 600, c.text);
    });
}
/// What the keyboard types.
pub fn language(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(l) = st.keyboard.layout() else { return };
    let s = chunk(f, tr("Keyboard language"), l.name.clone(), Act::Open(What::Menu(Menu::Keyboard)), |f| {
        // As wide as the widest of them, so that the clock stays where it is.
        let widest = st.keyboard.layouts.iter().map(|l| l.short.as_str()).max_by(|a, b| f.wide(a, 12.5, 600).total_cmp(&f.wide(b, 12.5, 600)));
        f.sized(st.keyboard.sign.unwrap_or(&l.short), widest.unwrap_or(""), 12.5, 600, c.dim);
    });
    if let Some(s) = s {
        s.tip = Some(l.name.clone());
    }
}
/// How full what is connected without a wire is.
pub fn devices(f: &mut Flow, st: &State) {
    let c = f.c;
    let all = if st.cfg.date.devices { smooth_core::bluetooth::rings(&st.net.devices) } else { vec![] };
    if all.is_empty() {
        return;
    }
    let words: Vec<_> = all.iter().map(|(d, v)| format!("{} {}", d.name, smooth_core::i18n::percent(*v))).collect();
    let s = chunk(f, "Bluetooth", words.join(comma()), Act::Toggle(What::Quick(Quick::Bluetooth)), |f| {
        for (n, (d, v)) in all.iter().enumerate() {
            f.gap(if n > 0 { 7.0 } else { 0.0 });
            f.add(20.0, |ui, r| {
                let col = device_color(*v, &c);
                ui.p.ring(r.cx(), r.cy(), 9.0, 2.0, *v as f32 / 100.0, col, c.track);
                ui.p.icon(device_glyph(d.kind), r, 9.0, col);
            });
        }
    });
    if let Some(s) = s {
        s.tip = Some(words.join(" · "));
    }
}
/// The network, the volume and the battery, and who listens or looks.
pub fn quick(f: &mut Flow, st: &State) {
    let (c, shown) = (f.c, symbols(st));
    if shown.is_empty() {
        return;
    }
    let words = status(st);
    let s = chunk(f, tr("Quick settings"), words.join(comma()), Act::Toggle(What::Quick(Quick::Main)), |f| {
        for (n, s) in shown.iter().enumerate() {
            if n > 0 {
                f.gap(if matches!(shown[n - 1], Symbol::Microphone | Symbol::Camera) { 7.0 } else { 8.0 });
            }
            match (s, &st.battery) {
                (Symbol::Microphone, _) => f.icon(g::MIC, 13.0, c.warn),
                (Symbol::Camera, _) => f.icon(g::CAMERA, 13.0, c.good),
                // Wi-Fi can stay on in airplane mode, and then nothing else would tell.
                (Symbol::Network, _) if st.net.flight => f.icon(g::AIRPLANE, 15.0, c.text),
                (Symbol::Network, _) => f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim }),
                (Symbol::Sound, _) => f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text }),
                (Symbol::Battery, Some(b)) => {
                    f.icon(battery_glyph(b), 17.0, battery_color(b, &c, c.text));
                    let number = match st.cfg.date.battery_percent {
                        Percentage::Always => true,
                        Percentage::Low => b.percent <= Status::LOW && !b.plugged,
                        Percentage::Never => false,
                    };
                    if number {
                        f.step(3.0);
                        f.sized(&smooth_core::i18n::percent(b.percent), &percent(1.0), if f.down { 11.0 } else { 12.5 }, 400, c.dim);
                    }
                }
                _ => {}
            }
        }
    });
    if let Some(s) = s {
        s.tip = Some(words.join(" · "));
    }
}
/// The date, and the time if that is `shown`.
pub fn clock(f: &mut Flow, st: &State, shown: bool) {
    let (c, day, cfg) = (f.c, st.today(), &st.cfg.date);
    // All of a date in numbers is too long for an upright bar.
    let date = st.bar_date(if f.down && cfg.date != DateShows::Off { DateShows::Day } else { cfg.date });
    if !shown && date.is_empty() {
        return;
    }
    let long = st.long_date(day) + &st.second(day).map_or(String::new(), |d| format!(" · {}", d.full));
    let (name, opens) = if cfg.calendar { (tr("Calendar"), What::Calendar) } else { (tr("Home"), What::Home) };
    let s = chunk(f, name, format!("{long}{}{}", comma(), st.clock(minutes(st.now))), Act::Toggle(opens), |f| {
        let (time, like) = (st.bar_clock(st.now), st.bar_clock(20 * 3600));
        if f.down {
            return lines(f, if shown { &time } else { "" }, &date);
        }
        if !shown {
            return f.text(&date, 13.0, 400, c.dim);
        }
        // Along the top of the screen there is only room for one.
        if cfg.two_lines && !date.is_empty() && f.h >= H {
            let w = f.wide(&date, 11.0, 400).max(f.wide(&time, 12.5, 600)).max(f.wide(&like, 12.5, 600)).ceil() + 1.0;
            return f.add(w, |ui, r| {
                ui.center(&time, rect(r.x, r.cy() - 16.0, r.w, 17.0), 12.5, 600, c.text);
                ui.center(&date, rect(r.x, r.cy() + 1.0, r.w, 14.0), 11.0, 400, c.dim);
            });
        }
        if !date.is_empty() {
            f.text(&date, 13.0, 400, c.dim);
            f.gap(7.0);
        }
        f.sized(&time, &like, 13.5, 600, c.text);
    });
    if let Some(s) = s {
        s.tip = Some(capital(&long));
    }
}
/// The clock of an upright bar: a line for the hours, the minutes and whatever else belongs to the time, and one for the date.
fn lines(f: &mut Flow, time: &str, date: &str) {
    let c = f.c;
    let numbers = time.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty());
    for (i, n) in numbers.enumerate() {
        // The seconds are not as important.
        if i < 2 {
            f.text(n, 17.0, 600, c.text);
        } else {
            f.text(n, 12.0, 400, c.dim);
        }
    }
    let half: String = time.chars().filter(|c| c.is_alphabetic() || *c == '.').collect();
    for part in [half.as_str(), date].into_iter().filter(|p| !p.is_empty()) {
        f.text(part, 11.0, 400, c.dim);
    }
}

/// Files come in while the island speaks of something that lasts longer: a small ring at its end says so.
fn also_comes(st: &State, live: &Live) -> bool {
    !st.downloads.going.is_empty() && matches!(live, Live::Timer | Live::Media | Live::Next(..) | Live::Agents)
}
/// What that ring is about, or what there is to see of the files themselves.
fn coming(st: &State) -> String {
    let all = &st.downloads.going;
    if all.is_empty() {
        String::new()
    } else {
        pair(super::downloads::title(all), super::downloads::briefly(&st.cfg.bar, all))
    }
}
/// How much of it is there, in the colour of the downloads.
fn small_ring(f: &mut Flow, st: &State, ctx: Ctx) {
    f.add(18.0, |ui, r| {
        let v = smooth_core::downloads::share(&st.downloads.going).unwrap_or(0.0);
        let c = st.dyed(ui.c, super::own_hue(st, &What::Downloads, ctx.monitor));
        ui.p.ring(r.cx(), r.cy(), 7.0, 2.4, v, c.accent, c.track);
    });
}
/// What goes on at the moment, as the first part of the island. `others` is what all the rest of that takes.
fn tells(f: &mut Flow, st: &State, ctx: Ctx, live: &Live, others: f32) {
    let Some((label, act)) = leads(st, live) else { return };
    // What comes up only for a moment stays as wide as what was there, as far as it can, so that the neighbours keep their places.
    let short = matches!(live, Live::Volume | Live::Light | Live::Keyboard | Live::Hint);
    let below = if short { st.live_below(ctx.monitor) } else { live.clone() };
    let ring = also_comes(st, &below);
    // The keys of the music leave it as wide as it was, too.
    let kept = st.reach.filter(|k| k.monitor == ctx.monitor && st.cfg.pill.keys && below == Live::Media);
    let wide = match kept {
        Some(k) => k.width - others - 2.0 * PART - if ring { 27.0 } else { 0.0 },
        None if short => {
            let mut f = f.blank();
            goes_on(&mut f, st, ctx, &below, 0.0);
            f.x
        }
        None => 0.0,
    };
    let s = chunk(f, &label, coming(st), act, |f| {
        goes_on(f, st, ctx, live, wide);
        if ring {
            f.gap(9.0);
            small_ring(f, st, ctx);
        }
    });
    if let Some(s) = s {
        s.take = taken(st, live);
    }
}
/// The two lines of something with a title.
fn two(r: Rect) -> (Rect, Rect) {
    (rect(r.x, r.cy() - 17.0, r.w, 18.0), rect(r.x, r.cy(), r.w, 16.0))
}
/// A picture for whoever is at work there.
fn worker(ui: &mut Ui, r: Rect, a: &Agent) {
    match ui.st.app_by(a.by) {
        Some(app) => ui.picture(&IconRef::App(app.id.clone()), r.center(24.0, 24.0)),
        None if a.by != Maker::T3 => super::marks::draw(ui.p, a.by.name(), r.center(18.0, 18.0), ui.c.text),
        None => ui.p.icon(g::CODE, r, 16.0, ui.c.dim),
    }
}
/// The cover of what plays, or the app it plays in.
fn cover(ui: &mut Ui, r: Rect, t: &Track) {
    let r = r.center(COVER, COVER);
    match &ui.st.cover {
        Some(k) => ui.p.image(&k.1, r, 8.0, 1.0),
        None => ui.picture(&IconRef::App(t.app.clone()), r),
    }
}
/// How far the song is, on a line.
fn how_far(ui: &Ui, line: Rect, t: &Track) {
    ui.p.fill(line, 1.0, ui.c.track);
    let w = (line.w * (t.now() / t.duration) as f32).max(2.0).min(line.w);
    ui.p.fill(ui.fixed(rect(line.x, line.y, w, line.h), line), 1.0, music_color(ui.st));
}
fn song(ui: &mut Ui, t: &Track, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let full = ui.p.measure(&t.title, 13.0, 600);
    let (title, artist) = if t.artist.is_empty() { (r, None) } else { (two(r).0, Some(two(r).1)) };
    let style = Ui::style(13.0, 600, c.text, Align::Left);
    if full > r.w && st.cfg.look.marquee && st.moves() && !st.saving() {
        ui.out.marquee = Some((title, t.title.clone(), style));
    } else {
        ui.p.text(&t.title, title, style);
    }
    if let Some(a) = artist {
        ui.text(&t.artist, a, 11.5, 400, c.dim);
    }
}
/// Whether the island shows the words of the song.
pub fn singing(st: &State) -> bool {
    st.lyrics.as_ref().is_some_and(|l| !l.is_empty()) && st.music().is_some_and(|t| t.playing)
}
fn sung(ui: &mut Ui, t: &Track, r: Rect) {
    let st = ui.st;
    let line = st.line().and_then(|i| Some(st.lyrics.as_ref()?.get(i)?.text.as_str())).filter(|l| !l.is_empty());
    let song = [t.title.as_str(), t.artist.as_str()];
    let (line, below) = match line {
        Some(l) => (l, song.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" – ")),
        None => (song[0], song[1].to_string()),
    };
    // A long line is written smaller before it is cut short.
    let size = [13.5, 12.5, 11.5].into_iter().find(|s| ui.p.measure(line, *s, 600) <= r.w).unwrap_or(11.5);
    let high = if below.is_empty() { r.center(r.w, 22.0) } else { rect(r.x, r.cy() - 18.0, r.w, 20.0) };
    ui.out.verse = Some((high, line.into(), Ui::style(size, 600, ui.c.text, Align::Center)));
    ui.center(&below, rect(r.x, r.cy() + 1.0, r.w, 15.0), 11.0, 400, ui.c.dim);
}
/// The keys of the music take the place of its wave, and what else they need from the title. If too little is left of that, all of
/// it.
fn keys(f: &mut Flow, st: &State, t: &Track, room: f32) {
    let (c, left) = (f.c, room - 3.0 * KEY - 6.0);
    let step = if left >= 84.0 {
        f.add(left, |ui, r| song(ui, t, r));
        f.gap(6.0);
        KEY
    } else {
        let step = (room / 3.0).clamp(KEY, KEY + 10.0);
        f.gap(((room - 3.0 * step) / 2.0).max(0.0));
        step
    };
    let play = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
    let mut all = [(t.can_prev, g::PREV, tr("Previous"), Cmd::Prev), (true, play.0, play.1, Cmd::Toggle), (t.can_next, g::NEXT, tr("Next"), Cmd::Next)];
    if st.rtl {
        // A song runs from left to right in every language.
        all.reverse();
    }
    for (can, glyph, label, cmd) in all {
        f.add(step, |ui, r| {
            let r = r.center(KEY, KEY);
            if can {
                ui.icon_button(r, glyph, label, Act::Media(cmd));
            } else {
                // It keeps its place, so that the others keep theirs.
                ui.p.icon(glyph, r, 15.0, c.faint);
                ui.spot(r, label, 0.0, Act::None).glow = None;
            }
        });
    }
}
/// What goes on. If there is a width it is to keep, that is `wide`.
fn goes_on(f: &mut Flow, st: &State, ctx: Ctx, what: &Live, wide: f32) {
    let (c, from) = (f.c, f.x);
    let most = if ctx.w < 1500.0 { 130.0 } else { 210.0 };
    match what {
        Live::Idle | Live::Toast | Live::Call => {}
        Live::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.add(24.0, |ui, r| worker(ui, r, a));
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.wide(&title, 13.0, 600).ceil() + 2.0;
            f.add(w.max(60.0).min(most), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                let (over, under) = two(r);
                ui.text(&title, over, 13.0, 600, c.text);
                ui.text(doing(a.phase), under, 11.5, 400, if waits { c.warn } else { c.dim });
            });
        }
        Live::Media => {
            let Some(t) = &st.track else { return };
            f.add(COVER, |ui, r| cover(ui, r, t));
            f.gap(10.0);
            if wide > 0.0 {
                keys(f, st, t, wide - COVER - 10.0);
                f.x = from + wide;
            } else {
                if singing(st) {
                    f.add(LYRIC.min(ctx.w * 0.16), |ui, r| sung(ui, t, r));
                } else {
                    let w = f.wide(&t.title, 13.0, 600).max(f.wide(&t.artist, 11.5, 400)).ceil() + 2.0;
                    f.add(w.max(60.0).min(most), |ui, r| song(ui, t, r));
                }
                f.gap(12.0);
                f.add(24.0, |ui, r| ui.out.wave = Some((r.center(24.0, 18.0), music_color(st))));
            }
            if st.cfg.pill.progress && t.duration > 0.0 {
                let all = f.since(from);
                if let Some(ui) = &f.ui {
                    how_far(ui, rect(all.x, all.bottom() - 4.0, all.w, 2.0), t);
                }
            }
        }
        Live::Desk(back, all) => {
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, *back as f32 / (*all).max(1) as f32, c.accent, c.track);
                ui.p.icon(g::HISTORY, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.text(tr("Reopening"), 13.5, 600, c.text);
            f.gap(8.0);
            f.sized(&format!("{back} / {all}"), &format!("{all} / {all}"), 12.5, 400, c.dim);
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(30.0, 30.0), g::STOP, tr("Stop"), Act::Desk(OnDesk::Stop));
            });
        }
        Live::Todo(n) => {
            let Some((i, t)) = st.calling().first().map(|i| (*i, &st.todos[*i])) else { return };
            f.icon(g::BELL, 15.0, c.accent);
            f.gap(9.0);
            let title = if *n == 1 { t.text.clone() } else { plural(*n as u64, "reminder", "reminders") };
            let w = f.wide(&title, 13.0, 600).min(most).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            if *n > 1 {
                return;
            }
            f.gap(8.0);
            f.text(&super::todo::when(st, t), 12.5, 400, c.dim);
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(30.0, 30.0), g::CHECK, tr("Done"), Act::TodoDone(i));
            });
        }
        Live::Downloads => {
            let l = &st.downloads.going;
            f.add(28.0, |ui, r| super::downloads::ring(ui, r, 12.0, 3.0, l));
            f.gap(10.0);
            let (title, about) = (super::downloads::title(l), super::downloads::briefly(&st.cfg.bar, l));
            // The numbers change all the time, and the bar is not to breathe with them.
            let w = f.wide(&title, 13.0, 600).max(f.wide(&about, 11.5, 400)).max(f.wide("88% · 88m 88s", 11.5, 400));
            f.add((w / 8.0).ceil().mul_add(8.0, 2.0).min(most), |ui, r| {
                ui.text(&title, two(r).0, 13.0, 600, c.text);
                ui.text(&about, two(r).1, 11.5, 400, c.dim);
            });
        }
        Live::Timer => {
            let Some(t) = &st.timer else { return };
            let (time, full) = t.shown();
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, full, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            let like = if t.counts_up() { time.replace(|c: char| c.is_ascii_digit(), "0") } else { countdown(t.total) };
            f.sized(&time, &like, 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else if t.counts_up() {
                    tr("Stopwatch")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r.center(30.0, 30.0), gl, l, Act::TimerPause);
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
            let w = f.wide(title, 13.0, 600).max(f.wide(sub, 11.5, 400)).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, two(r).0, 13.0, 600, c.text);
                ui.text(sub, two(r).1, 11.5, 400, c.dim);
            });
            if item.written.is_some() {
                f.gap(8.0);
                f.add(30.0, |ui, r| {
                    let label = tr("Copy the text");
                    ui.plate(r.center(30.0, 30.0), 15.0, c.track);
                    ui.icon_button(r.center(30.0, 30.0), g::TEXT, label, Act::StashText(item.id));
                });
            }
        }
        Live::Code => {
            let Some(k) = &st.code else { return };
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            // With the digits that have to be typed.
            let digits = spaced(&k.digits);
            f.add(f.sh.typed(&digits, 16.0, 600, false).ceil() + 1.0, |ui, r| ui.p.typed(&digits, r, 16.0, 600, c.text, false));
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
                        let w = f.wide(&name, 13.0, 600).max(f.wide(tr("Plays no sound"), 11.5, 400)).ceil() + 2.0;
                        f.add(w.min(most).max(from + wide - f.x), |ui, r| {
                            ui.text(&name, two(r).0, 13.0, 600, c.text);
                            ui.text(tr("Plays no sound"), two(r).1, 11.5, 400, c.dim);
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
            level(f, "volume", v, from + wide);
        }
        Live::Light => {
            let Some((v, _)) = st.light else { return };
            f.icon(g::SUN, 16.0, c.text);
            f.gap(12.0);
            level(f, "light", v, from + wide);
        }
        Live::Keyboard => {
            let Some(l) = st.keyboard.layout() else { return };
            hint(f, g::KEYBOARD, &l.name, "", wide);
        }
        Live::Hint => {
            let Some(Hint { glyph, what, how, .. }) = &st.hint else { return };
            hint(f, *glyph, what, how, wide);
        }
        Live::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(9.0);
            let w = f.wide(title, 13.0, 600).min(most).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            if let Some(link) = st.call(*start) {
                let w = f.wide(tr("Join"), 13.0, 600).ceil() + 24.0;
                f.gap(10.0);
                f.add(w, |ui, r| {
                    ui.button(r.center(w, 28.0), None, tr("Join"), Kind::Primary, Act::Join(link.clone()));
                });
            }
        }
    }
}
/// What has changed, in the middle of its part.
fn hint(f: &mut Flow, glyph: char, what: &str, how: &str, wide: f32) {
    let c = f.c;
    let w = f.wide(what, 13.5, 600).min(230.0).ceil() + 1.0;
    let more = if how.is_empty() { 0.0 } else { 9.0 + f.wide(how, 12.5, 400).ceil() };
    let side = ((wide - 29.0 - w - more) / 2.0).max(0.0);
    f.gap(side);
    f.icon(glyph, 16.0, c.dim);
    f.gap(11.0);
    f.add(w, |ui, r| ui.text(what, r, 13.5, 600, c.text));
    if more > 0.0 {
        f.gap(8.0);
        f.text(how, 12.5, 400, c.dim);
    }
    f.gap(side);
}
/// A line that shows how much, and the number. It goes on up to `end`, if that is far enough.
fn level(f: &mut Flow, name: &'static str, v: f32, end: f32) {
    let c = f.c;
    let room = end - f.x - 13.0 - f.wide(&percent(1.0), 13.0, 600).ceil();
    f.add(if room < 80.0 { 130.0 } else { room }, |ui, r| {
        let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        let v = ui.ease(name, v).clamp(0.0, 1.0);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
    });
    f.gap(12.0);
    f.sized(&percent(v), &percent(1.0), 13.0, 600, c.text);
}

/// The same on an upright bar, where there is room for a sign and a number below it. What only comes for a moment is told next to
/// that, see `beside`.
fn sign_of(f: &mut Flow, st: &State, ctx: Ctx) {
    let live = st.rests();
    let Some((label, act)) = leads(st, &live) else { return };
    chunk(f, &label, coming(st), act, |f| {
        brief(f, st, &live);
        if also_comes(st, &live) {
            f.gap(5.0);
            small_ring(f, st, ctx);
        }
    });
}
fn brief(f: &mut Flow, st: &State, what: &Live) {
    let c = f.c;
    match what {
        Live::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            f.add(26.0, |ui, r| worker(ui, r, a));
            f.gap(3.0);
            f.text(&list.len().to_string(), 13.0, 600, if a.phase.waits() { c.warn } else { c.text });
        }
        Live::Media => {
            let Some(t) = &st.track else { return };
            f.add(COVER, |ui, r| cover(ui, r, t));
            if st.cfg.pill.progress && t.duration > 0.0 {
                f.gap(5.0);
                f.add(2.0, |ui, r| how_far(ui, r.center(26.0, 2.0), t));
            }
            f.gap(6.0);
            f.add(18.0, |ui, r| ui.out.wave = Some((r.center(24.0, 18.0), music_color(st))));
        }
        Live::Timer => {
            let Some(t) = &st.timer else { return };
            let (time, full) = t.shown();
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, full, c.accent, c.track);
                let sign = match t.paused {
                    Some(_) => g::PAUSE,
                    None if t.focus => g::FOCUS,
                    None => g::TIMER,
                };
                ui.p.icon(sign, r, 11.0, c.dim);
            });
            f.gap(2.0);
            f.sized(&time, &time.replace(|c: char| c.is_ascii_digit(), "0"), 12.5, 600, c.text);
        }
        Live::Next(start, _) => {
            let min = (start - st.now + 59) / 60;
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(2.0);
            f.text(&if min > 0 { min.to_string() } else { tr("now").to_string() }, 13.0, 600, c.text);
            if min > 0 {
                f.text(tr("min"), 10.5, 400, c.dim);
            }
        }
        Live::Desk(back, all) => {
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, *back as f32 / (*all).max(1) as f32, c.accent, c.track);
                ui.p.icon(g::HISTORY, r, 11.0, c.dim);
            });
            f.gap(2.0);
            f.text(&format!("{back}/{all}"), 11.0, 400, c.dim);
        }
        Live::Todo(n) => {
            f.icon(g::BELL, 15.0, c.accent);
            f.gap(2.0);
            f.text(&n.to_string(), 13.0, 600, c.text);
        }
        Live::Downloads => {
            let l = &st.downloads.going;
            f.add(28.0, |ui, r| super::downloads::ring(ui, r, 12.0, 3.0, l));
            if let Some(v) = smooth_core::downloads::share(l) {
                f.gap(2.0);
                f.sized(&percent(v), &percent(1.0), 12.0, 400, c.dim);
            }
        }
        _ => {}
    }
}

/// A message has all of the island for itself, or lies on glass of its own.
fn message(f: &mut Flow, st: &State) {
    if st.message() == Some(Live::Call) {
        ringing(f, st);
    } else {
        told(f, st);
    }
}
/// What can be done about it with one click: the words on the button, what they mean, and how much it stands out.
fn offers(st: &State, to: &To) -> Vec<(String, &'static str, Kind, Act)> {
    let one = |what: &'static str, kind, act| (what.to_string(), what, kind, act);
    match to {
        To::Todo(Some(i)) => {
            let later = OnTodo::Later(*i, st.now - st.now.rem_euclid(60) + 600);
            vec![one(tr("Done"), Kind::Primary, Act::TodoDone(*i)), one(tr("Later"), Kind::Normal, Act::Todo(later))]
        }
        To::Timer(_) => vec![(format!("+5 {}", tr("min")), tr("Five more minutes"), Kind::Normal, Act::Snooze)],
        To::Event(Some(link)) => vec![one(tr("Join"), Kind::Primary, Act::Join(link.clone()))],
        To::Downloads(v) => match &v[..] {
            [] => vec![],
            [f] => vec![one(tr("Open"), Kind::Primary, Act::Download(OnDownload::Open(f.clone()))), one(tr("Folder"), Kind::Normal, Act::Download(OnDownload::Reveal(f.clone())))],
            _ => vec![one(tr("Show"), Kind::Primary, Act::Download(OnDownload::Show))],
        },
        To::Mail(v) => match &v[..] {
            [] => vec![],
            [at] => {
                let mut all = vec![one(tr("Open"), Kind::Primary, Act::Mail(OnMail::Open(at.clone())))];
                if st.mail.inbox(&at.address).is_some_and(|b| b.archive) {
                    all.push(one(tr("Archive"), Kind::Normal, Act::Mail(OnMail::Move(at.clone(), Folder::Archive))));
                }
                all
            }
            _ => vec![one(tr("Show"), Kind::Primary, Act::Mail(OnMail::Show))],
        },
        To::Phone(phone, Some(note)) => {
            let answers = st.phone.get(phone).and_then(|p| p.note(note)).is_some_and(|n| n.reply.is_some());
            vec![one(if answers { tr("Reply") } else { tr("Open") }, Kind::Primary, Act::Phone(OnPhone::OpenAt(phone.clone(), note.clone())))]
        }
        To::Handed(t) if is_link(t) => vec![one(tr("Open"), Kind::Primary, Act::Url(t.trim().into())), one(tr("Copy"), Kind::Normal, Act::Copy(t.clone()))],
        To::Handed(t) => vec![one(tr("Copy"), Kind::Primary, Act::Copy(t.clone()))],
        _ => vec![],
    }
}
/// Who it is from, or the file or the colour it is about.
fn sender(ui: &mut Ui, r: Rect, t: &Toast) {
    let (st, c, n) = (ui.st, ui.c, &t.note);
    let sign = |ui: &Ui, glyph| ui.p.icon(glyph, r, 20.0, c.accent);
    match &t.to {
        To::Todo(_) => sign(ui, g::BELL),
        To::Memo(_) => sign(ui, g::MEMO),
        To::Downloads(v) if v.len() == 1 => ui.picture(&IconRef::File(v[0].clone()), r.center(32.0, 32.0)),
        To::Downloads(_) => sign(ui, g::DOWNLOAD),
        To::Mail(_) => sign(ui, g::MAIL),
        To::Phone(_, None) => sign(ui, g::CALL),
        To::Phone(phone, Some(note)) => {
            let (picture, r) = (st.phone.get(phone).and_then(|p| p.note(note)).map_or("", |n| &n.picture), r.center(34.0, 34.0));
            super::phone::picture(ui, &n.app, picture, r);
            super::phone::badge(ui, r);
        }
        To::Handed(_) => sign(ui, g::PHONE),
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        _ => match Color::parse(&n.body) {
            Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
            None if n.app == smooth_core::APP => crate::ui::mark(ui.p, &c, None, r.center(24.0, 24.0)),
            None => ui.p.icon(g::BELL, r, 20.0, c.dim),
        },
    }
}
fn told(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(t @ Toast { note: n, to, .. }) = &st.toast else { return };
    f.gap(16.0);
    f.add(32.0, |ui, r| sender(ui, r, t));
    f.gap(13.0);
    let (title, body) = (if n.title.is_empty() { &n.app } else { &n.title }, n.body.replace('\n', " · "));
    let site = n.source.as_ref().map_or(0.0, |s| (f.wide(s, 11.5, 400) + 10.0).min(165.0));
    let w = (f.wide(title, 13.5, 600) + site).max(f.wide(&body, 12.5, 400)).clamp(150.0, 330.0).ceil() + 2.0;
    f.add(w, |ui, r| {
        ui.headline(title, n.source.as_deref(), rect(r.x, 11.0, r.w, 20.0), 13.5);
        ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
    });
    f.gap(8.0);
    let offers = offers(st, to);
    let any = !offers.is_empty();
    for (label, name, kind, act) in offers {
        let w = f.wide(&label, 13.0, 600).ceil() + 26.0;
        f.gap(6.0);
        f.add(w, |ui, r| ui.button(r.center(w, 30.0), None, &label, kind, act).label = name.into());
    }
    f.gap(if any { 6.0 } else { 0.0 });
    let away = match to {
        To::Todo(i) => Act::Todo(OnTodo::Seen(*i)),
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
fn ringing(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(Rings { phone, call, hushed, .. }) = &st.phone.rings else { return };
    let name = super::phone::caller(call);
    f.gap(16.0);
    f.add(32.0, |ui, r| {
        if call.name.is_empty() {
            ui.p.icon(g::CALL, r, 20.0, c.accent);
        } else {
            let r = r.center(34.0, 34.0);
            face(ui.p, &ui.c, &name, r, 1.0);
            super::phone::badge(ui, r);
        }
    });
    f.gap(13.0);
    let what = if *hushed { tr("It rings without a sound") } else { tr("Incoming call") };
    let about = if call.name.is_empty() || call.number.is_empty() { what.to_string() } else { format!("{what} · {}", pretty(&call.number)) };
    let w = f.wide(&name, 13.5, 600).max(f.wide(&about, 12.5, 400)).clamp(150.0, 330.0).ceil() + 2.0;
    f.add(w, |ui, r| {
        ui.text(&name, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
        ui.text(&about, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
    });
    f.gap(8.0);
    if !hushed && st.phone.get(phone).is_some_and(|p| p.can(&Ask::Silence)) {
        let label = tr("Stop the ringing");
        let w = f.wide(label, 13.0, 600).ceil() + 26.0;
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
        let r = ui.fixed(rect(x, row.y, w, row.h), row);
        ui.plate(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        let ch = ch.to_string();
        ui.p.typed(&ch, r.center(ui.p.shared().typed(&ch, 28.0, 600, false), r.h), 28.0, 600, if k.copied { c.good } else { c.text }, false);
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::track;
    use crate::ui::tests::{paint, screen, state};
    use smooth_platform::desks::Desk as Virtual;
    use std::time::{Duration, Instant};

    fn fonts() -> Shared {
        smooth_compose::Gfx::fonts().unwrap()
    }
    fn soon() -> Option<Instant> {
        Some(Instant::now() + Duration::from_secs(60))
    }

    #[test]
    fn a_size_can_be_more_than_all_of_it() {
        assert_eq!([percent(0.5), percent(1.5), against(1.5), against(0.35)], ["50%", "100%", "150%", "35%"]);
    }
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        assert!(matches!(whole(&state(), Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn the_island_of_the_date_keeps_its_width_while_the_volume_is_turned() {
        let (sh, mut st) = (fonts(), state());
        let wide = |st: &State| size(st, &sh, screen(1080.0), Island::Status).0;
        for title in ["Ode", "A song with a name that takes a good deal more room"] {
            let mut t = track("player", true);
            t.title = title.into();
            st.track = Some(t);
            let rest = wide(&st);
            st.volume_until = soon();
            // That of everything, of one app, and of one that plays nothing.
            for of in [None, Some(Some(0.4)), Some(None)] {
                st.volume_of = of.map(|volume| smooth_platform::audio::Heard { id: "player".into(), volume });
                assert!(wide(&st) >= rest - 0.5, "{title}: {} is not {rest}", wide(&st));
                if title.len() > 9 {
                    assert!((wide(&st) - rest).abs() <= 1.0, "{title}: {} is not {rest}", wide(&st));
                }
            }
            (st.volume_until, st.volume_of) = (None, None);
        }
    }
    #[test]
    fn the_keys_of_the_music_leave_the_island_as_wide_as_it_was() {
        let (sh, mut st) = (fonts(), state());
        for upright in [false, true] {
            st.cfg.bar.edge = if upright { Edge::Left } else { Edge::Bottom };
            let wide = |st: &State| if upright { beside_size(st, &sh, screen(1080.0)).0 } else { size(st, &sh, screen(1080.0), Island::Status).0 };
            for title in ["Ode", "A song with a name that takes a good deal more room"] {
                let mut t = track("player", true);
                t.title = title.into();
                (st.track, st.reach) = (Some(t), None);
                let width = wide(&st);
                st.reach = Some(Reach { monitor: screen(1080.0).monitor, width, hold: false });
                assert!((wide(&st) - width).abs() <= 1.0, "{title}: {} is not {width}", wide(&st));
            }
        }
    }
    #[test]
    fn an_upright_date_begins_with_the_sign_of_what_goes_on() {
        paint(|easel| {
            let mut st = state();
            st.cfg.bar.edge = Edge::Left;
            // What is told next to it belongs to that one part, see `overlay::SIGN`.
            let first = |st: &State| easel.draw(st, screen(1080.0), (H, 400.0), |ui| draw(ui, Island::Status)).spots[0].label.clone();
            assert_eq!((st.rests(), first(&st)), (Live::Idle, tr("Home").into()));
            st.track = Some(track("player", true));
            assert_eq!((st.rests(), first(&st)), (Live::Media, leads(&st, &Live::Media).unwrap().0));
            st.timer = Some(Timer { ends: Instant::now() + Duration::from_secs(60), total: 60, paused: None, focus: false });
            assert_eq!((st.rests(), first(&st)), (Live::Timer, tr("Timer").into()));
            // The volume is only there for a moment, and has no sign.
            st.volume_until = soon();
            assert_eq!((st.beside(screen(1080.0).monitor), first(&st)), (Some(Live::Volume), tr("Timer").into()));
        });
    }
    #[test]
    fn the_house_says_something_only_if_it_is_asked_to() {
        let (sh, mut st) = (fonts(), state());
        let wide = |st: &State| size(st, &sh, screen(1080.0), Island::Status).0;
        let plain = wide(&st);
        st.cfg.pill.at_rest = AtRest::Words;
        assert_eq!(wide(&st), plain, "there are none");
        st.cfg.pill.words = "Back at two".into();
        assert!(wide(&st) > plain + 40.0);
        // While something goes on there is that to say.
        st.track = Some(track("player", true));
        let with = wide(&st);
        st.cfg.pill.at_rest = AtRest::Nothing;
        assert_eq!(wide(&st), with);
    }
    #[test]
    fn the_island_of_the_desktops_stays_as_wide_whichever_is_shown() {
        let (sh, mut st) = (fonts(), state());
        st.virtuals.all = ["", "Work", ""].iter().enumerate().map(|(n, name)| Virtual { id: n.to_string(), name: name.to_string() }).collect();
        for look in [Desks::Dots, Desks::Numbers] {
            st.cfg.bar.desktops = look;
            let w = [0, 1, 2].map(|n| {
                st.virtuals.shown = n;
                size(&st, &sh, screen(1080.0), Island::Desktops).0
            });
            assert!(w[0] == w[1] && w[1] == w[2], "{w:?}");
        }
        assert_eq!((desk_name(&st, 0), desk_name(&st, 1)), ("Desktop 1".into(), "2 · Work".into()));
    }

    #[test]
    fn temperatures_follow_the_chosen_units() {
        let mut st = state();
        assert_eq!((degrees(&st, 20.4), temperature(&st, 51.6)), ("20°".into(), "52 °C".into()));
        st.cfg.weather.units = smooth_core::config::Units::Fahrenheit;
        assert_eq!((degrees(&st, 20.0), temperature(&st, 52.0)), ("68°".into(), "126 °F".into()));
    }
    #[test]
    fn a_limit_says_whether_it_is_used_or_left() {
        let says = |count| limit(&Ai { count, ..Default::default() }, 62.0);
        assert_eq!((says(Count::Used), says(Count::Left)), ("62% used".into(), "38% left".into()));
    }

    #[test]
    fn a_meter_is_painted_again_only_when_it_says_something_else() {
        let mut st = state();
        (st.stats.mem_total, st.stats.mem_used) = (32 << 30, 8 << 30);
        let was = meters(&st);
        st.stats.mem_used += 1000;
        assert_eq!(meters(&st), was);
        st.stats.mem_used += 1 << 30;
        let now = meters(&st);
        assert_ne!(now[0], was[0]);
        assert_eq!(now[1..], was[1..]);
    }

    #[test]
    fn the_disk_island_is_about_the_drive_that_was_chosen() {
        let mut st = state();
        let one = |letter, free: u64, busy| Disk { letter, free: free << 30, total: 500 << 30, busy, ..Default::default() };
        st.stats.disks = vec![one('A', 4, 0.5), one('D', 60, 0.25)];
        let mut says = |drive: &str| {
            st.cfg.bar.drive = drive.into();
            DiskShows::ALL.iter().map(|shows| (st.cfg.bar.disk = *shows, detail(&st, Island::Disk)).1).collect::<Vec<_>>()
        };
        assert_eq!(says(""), ["A: 4 GB free", "A: 50% active"]);
        assert_eq!(says("D"), ["D: 60 GB free", "D: 25% active"]);
        assert_eq!(says("all"), ["64 GB free", "50% active"]);
    }

    #[test]
    fn a_connection_in_bits_is_what_it_was_sold_as() {
        let says = |bits| {
            let bar = Bar { bits, ..Default::default() };
            [0.0, 9e4, 1.4e6, 125e6 / 8.0, 312.5e6].map(|v| speed(&bar, v))
        };
        assert_eq!(says(false), ["0 KB/s", "88 KB/s", "1.3 MB/s", "14.9 MB/s", "298 MB/s"]);
        assert_eq!(says(true), ["0 Kbps", "720 Kbps", "11.2 Mbps", "125 Mbps", "2.5 Gbps"]);
        assert_eq!([false, true].map(|bits| wide_speed(&Bar { bits, ..Default::default() })), ["88.8 MB/s", "88.8 Mbps"]);
    }

    #[test]
    fn the_recycle_bin_stays_when_the_apps_are_many() {
        let (sh, mut st) = (fonts(), state());
        st.cfg.bar.recycle_bin = true;
        st.tasks = (0..40).map(|i| smooth_core::tasks::Task { id: i.to_string(), ..Default::default() }).collect();
        let mut ctx = Ctx { apps: 0, monitor: 1, w: 900.0, h: 600.0, ..Default::default() };
        let all = crate::layout::islands(&st, &sh, &mut ctx, None);
        assert!((4..40).contains(&ctx.apps) && all.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= ctx.w), "{} in {all:?}", ctx.apps);
        let wide = size(&st, &sh, ctx, Island::Apps).0;
        st.cfg.bar.recycle_bin = false;
        assert_eq!(wide - size(&st, &sh, ctx, Island::Apps).0, SLOT);
    }

    #[test]
    fn less_to_say_takes_less_room() {
        let (sh, mut st) = (fonts(), state());
        st.stats.gpus = vec![Gpu { celsius: Some(50.0), total: 8 << 30, ..Default::default() }];
        for shows in GpuShows::ALL {
            st.cfg.bar.gpu = *shows;
            for i in Island::ALL.iter().copied().filter(|i| i.meter()) {
                let mut width = |form| {
                    st.cfg.bar.meters = form;
                    size(&st, &sh, screen(1080.0), i).0
                };
                let [full, compact, number] = [Meters::Full, Meters::Compact, Meters::Number].map(&mut width);
                assert!(compact < full || *shows == GpuShows::Temperature && i == Island::Gpu, "{i:?} {compact} {full}");
                assert!(number < compact || i == Island::Network, "{i:?} {number} {compact}");
            }
        }
    }

    #[test]
    fn nothing_on_an_upright_bar_is_wider_than_the_bar() {
        let (sh, mut st) = (fonts(), state());
        st.cfg.date.seconds = true;
        st.battery = Some(Battery { percent: 100, charging: false, plugged: true, saver: false, minutes: None });
        st.track = Some(track("player", true));
        for edge in [Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            for i in Island::ALL.iter().copied() {
                let (w, h) = size(&st, &sh, screen(1080.0), i);
                assert_eq!(w, H, "{i:?}");
                assert!(h > 0.0 || matches!(i, Island::Tray | Island::Phone | Island::Discord), "{i:?}");
            }
            // What it tells next to itself has a line as high as on a bar that lies.
            assert_eq!(beside_size(&st, &sh, screen(1080.0)).1, H);
        }
    }

    #[test]
    fn a_magnified_icon_leaves_its_dot_free() {
        for size in [Bar::ICON_SIZE_MIN, 26.0, Bar::ICON_SIZE_MAX] {
            let big = size * Bar::GROWTH_MAX;
            for edge in Edge::ALL.iter().copied() {
                let on = edge.turn((SLOT, ROW_H));
                let slot = rect(0.0, 0.0, on.0, on.1);
                let (icon, dot) = (place(slot, size, edge), mark(slot, edge, 10.0, 16.0));
                let (icon, dot) = (edge.seat(on, icon), edge.seat(on, dot));
                assert!(dot.off > 0.0 && dot.far() <= icon.off + 0.01, "{edge:?} {size}: {dot:?} {icon:?}");
                assert!(icon.off + big > icon.far(), "it grows away from the edge");
            }
        }
    }

    #[test]
    fn the_island_says_only_what_it_shows() {
        let mut st = state();
        st.sound.volume = 0.4;
        let says = |st: &State| status(st).join(" · ");
        assert_eq!(says(&st), "Not connected · Volume 40%");
        st.battery = Some(Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(125) });
        assert_eq!(says(&st), "Not connected · Volume 40% · 78%, 2h 5m left");
        (st.battery, st.sound.muted) = (None, true);
        assert_eq!(says(&st), "Not connected · Muted");
        st.net.name = "Lighthouse".into();
        st.cfg.date.show(Symbol::Sound, false);
        assert_eq!((says(&st), opens_quick(&st)), ("Lighthouse".into(), true));
        st.net.flight = true;
        assert_eq!(says(&st), "Airplane mode Lighthouse");
        st.cfg.date.show(Symbol::Network, false);
        st.in_use.microphone = vec!["C:\\Recorder.exe".into()];
        assert_eq!((symbols(&st), opens_quick(&st)), (vec![Symbol::Microphone], false), "a program that listens does not do so for ever");
        assert_eq!(says(&st), "Recorder is listening");
        // With nothing left there is still the way to Home.
        let sh = fonts();
        st.cfg.date.date = DateShows::Off;
        st.cfg.date.hidden = Symbol::ALL.to_vec();
        let (home, _) = size(&st, &sh, screen(1080.0), Island::Status);
        st.cfg.date.hidden = vec![];
        assert!(home > 40.0 && home < size(&st, &sh, screen(1080.0), Island::Status).0);
    }
    #[test]
    fn a_battery_stands_out_when_something_is_up() {
        let c = state().pal;
        let look = |percent, charging, plugged, saver| {
            let b = Battery { percent, charging, plugged, saver, minutes: None };
            (battery_glyph(&b), battery_color(&b, &c, c.text))
        };
        assert_eq!(look(48, false, false, false), (g::BATTERY[5], c.text));
        assert_eq!(look(62, true, true, false), (g::CHARGING[6], c.good));
        assert_eq!(look(100, false, true, false), (g::CHARGING[10], c.text), "full and plugged in all day is no news");
        assert_eq!(look(18, false, false, true), (g::SAVER[2], c.warn));
        assert_eq!(look(8, false, false, true), (g::SAVER[1], c.bad), "nearly empty counts for more");
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(spaced("482913"), "482 913");
        assert_eq!(spaced("1234"), "1234");
        assert_eq!(spaced("AB-12-CD"), "AB-12-CD");
    }
}
