//! The status bar along the top of the screen: what is on it is up to the user, as is how it looks.
use crate::state::{Act, Menu, OnDiscord, OnMail, OnPhone, State, What};
use crate::ui::{bytes, draw_sprite, g, Ctx, Ui};
use crate::views::{bar, bar::Flow, marks};
use smooth_compose::painter::Shared;
use smooth_core::color::Palette;
use smooth_core::config::{Bar, DiskShows, Island, Isles};
use smooth_core::i18n::{span, tr};
use smooth_core::signs::{self, Room, Sides, Sign, Stands, Want};
use smooth_core::{rect, Between, Rect};

/// Before the first thing on it, and after the last.
const END: f32 = 6.0;
/// Between two of its three parts, at least.
const GAP: f32 = 16.0;
/// So far an island reaches beyond its signs, which lie closer on it. And between two islands.
const AIR: f32 = 4.0;
const PART: f32 = 6.0;
const APART: f32 = 6.0;
/// What the names of apps, windows and songs may take of it.
const NAME: f32 = 260.0;
const TITLE: f32 = 520.0;
const SONG: f32 = 280.0;

/// On a screen of that width. Only the lower one of its edges is to be seen.
pub fn place(st: &State, w: f32) -> Rect {
    rect(-1.0, -1.0, w + 2.0, st.cfg.status.height + 1.0)
}
fn has_isles(st: &State) -> bool {
    st.cfg.status.isles != Isles::None
}
/// How large the signs are. They grow slower than the bar itself, which gets more air, and are a little smaller on islands.
fn size(st: &State) -> f32 {
    use smooth_core::config::StatusBar;
    (1.0 + (st.cfg.status.height / StatusBar::HEIGHT - 1.0) * 0.6) * if has_isles(st) { 0.94 } else { 1.0 }
}
/// Above and below an island, and between the first one and the edge of the screen a little more than that.
fn air(st: &State) -> f32 {
    (st.cfg.status.height * 0.145).round()
}
/// Where the signs are, from top to bottom.
fn lane(st: &State) -> (f32, f32) {
    let (h, air) = (st.cfg.status.height, if has_isles(st) { air(st) } else { 0.0 });
    (air, h - 2.0 * air)
}
fn flow<'u, 'a, 'p>(ui: Option<&'u mut Ui<'a, 'p>>, sh: &'u Shared, st: &State, c: Palette, (x, y): (f32, f32)) -> Flow<'u, 'a, 'p> {
    let (top, h) = lane(st);
    Flow { ui, sh, c, x, y: y + top, h, down: false, k: size(st), air: if has_isles(st) { PART } else { bar::PART } }
}
fn ends(st: &State, ctx: Ctx) -> (f32, f32) {
    let end = if has_isles(st) { air(st) + 2.0 + AIR } else { END };
    (end, ctx.w - end)
}
/// Where the signs stand on a screen. Those that have nothing to say are not there. `without`: as if that one had gone.
pub fn line(st: &State, sh: &Shared, ctx: Ctx, without: Option<Sign>) -> Vec<Stands> {
    let want = |sign: Sign| {
        let w = wide(st, sh, ctx, sign);
        let least = match sign {
            Sign::Title | Sign::Music => 80.0,
            _ => w,
        };
        (w > 0.0).then_some(Want { sign, w, least: least.min(w) })
    };
    let sides: Sides<Want> = st.cfg.status.signs.clone().map(|v| v.into_iter().filter(|s| Some(*s) != without).filter_map(want).collect());
    let isles = st.cfg.status.isles;
    let space = |a: Sign, b: Sign| match isles {
        Isles::None => 0.0,
        _ if !a.shares(b, isles) => APART + 2.0 * AIR,
        // On a long one it can be seen what belongs together.
        _ if a.about() != b.about() => APART,
        _ => 0.0,
    };
    signs::stand(sides, ends(st, ctx), GAP, space)
}
fn wide(st: &State, sh: &Shared, ctx: Ctx, sign: Sign) -> f32 {
    let mut f = flow(None, sh, st, st.pal, (0.0, 0.0));
    draw_sign(&mut f, st, ctx, sign, f32::MAX);
    f.x.ceil()
}
/// Which of them is at `x`.
pub fn sign_at(st: &State, sh: &Shared, ctx: Ctx, x: f32) -> Option<Sign> {
    // The end of an island belongs to the sign beside it.
    let more = if has_isles(st) { AIR } else { 0.0 };
    line(st, sh, ctx, None).into_iter().find(|l| x >= l.x - more && x < l.x + l.w + more).map(|l| l.sign)
}
/// The order they would be in with one of them let go at `x`.
pub fn put(st: &State, sh: &Shared, ctx: Ctx, who: Sign, x: f32) -> Sides<Sign> {
    signs::put(&st.cfg.status.signs, &line(st, sh, ctx, Some(who)), who, x, ends(st, ctx))
}

/// How much room the numbers get that change with every look at the PC.
#[derive(Default)]
pub struct Rooms {
    pub cpu: Room,
    pub disk: Room,
    pub down: Room,
    pub up: Room,
}
impl Rooms {
    pub fn say(&mut self, cfg: &Bar, s: &smooth_platform::stats::Stats) {
        self.cpu.say(&bar::percent(s.cpu));
        self.disk.say(&bar::percent(bar::disk_of(cfg, &s.disks).map_or(0.0, |d| d.busy)));
        self.down.say(&bar::speed(cfg, s.down));
        self.up.say(&bar::speed(cfg, s.up));
    }
}

/// An island behind signs, from `x` on, `w` wide.
fn isle(ui: &mut Ui, x: f32, w: f32) {
    let (c, (top, h)) = (ui.c, lane(ui.st));
    let r = rect(x, ui.p.area().y + 1.0 + top, w, h);
    ui.p.fill(r, h / 2.0, c.tint.0);
    // A little lighter than the glass, so that there is one in front of something dark too.
    ui.p.fill(r, h / 2.0, c.card);
    ui.p.stroke(r, h / 2.0, 1.0, c.line);
}

pub fn draw(ui: &mut Ui) {
    let (st, ctx, sh) = (ui.st, ui.ctx, ui.p.shared());
    let (isles, a) = (st.cfg.status.isles, ui.p.area());
    // Without its upper edge, which is not to be seen.
    let (left, top) = (a.x + 1.0, a.y + 1.0);
    if has_isles(st) {
        // What is read on an island has that behind it, not the glass of the bar.
        ui.c = st.dyed(st.isles_glass(), super::own_hue(st, &What::Top, ctx.monitor));
        ui.p.halo = ui.c.halo;
    }
    let c = ui.c;
    let held = st.held_sign.filter(|h| h.1 == ctx.monitor);
    let is_held = |l: &Stands| held.is_some_and(|h| h.0 == l.sign);
    let line = line(st, sh, ctx, None);
    // The names of the app and its window are other ones all the time. What comes after them on the same side goes along at once,
    // or with the island they are on. The other sides stand by themselves.
    let varies = |l: &Stands| l.side == signs::LEFT && matches!(l.sign, Sign::App | Sign::Title | Sign::Music);
    let mut names = std::collections::HashMap::new();
    let (mut to, mut now) = (0.0, 0.0);
    for l in &line {
        names.insert(l.sign, if l.side == signs::LEFT { (to, now) } else { (0.0, 0.0) });
        if varies(l) && !is_held(l) {
            ui.within(l.sign);
            to += l.w;
            now += if has_isles(st) { ui.ease("long", l.w) } else { l.w };
        }
    }
    let on = signs::isles(&line, isles);
    for all in &on {
        let who = all[0].sign;
        ui.within(("isle", all[0].side, (isles != Isles::Sides).then(|| who.about()), (isles == Isles::Signs).then_some(who)));
        let there: Vec<_> = all.iter().filter(|l| !is_held(l)).collect();
        let (Some(first), Some(last)) = (there.first(), there.last()) else {
            // The one that is held takes its island along, and is let go with it.
            if let Some((_, _, x)) = held {
                ui.holds("x", x - all[0].w / 2.0 - AIR - names[&who].0);
                ui.holds("w", all[0].w + 2.0 * AIR);
                ui.holds("new", 1.0);
            }
            continue;
        };
        let (to, now) = names[&first.sign];
        let (x, w) = (ui.ease("x", first.x - AIR - to) + now, ui.ease("w", last.x + last.w - first.x + 2.0 * AIR));
        ui.p.shows = ui.ease_from("new", 0.0, 1.0).clamp(0.0, 1.0);
        isle(ui, left + x, w);
    }
    for l in &line {
        ui.within(l.sign);
        let (to, now) = names[&l.sign];
        if let Some((_, _, x)) = held.filter(|_| is_held(l)) {
            ui.holds(("at", l.side), x - l.w / 2.0 - to);
            ui.holds("new", 1.0);
            continue;
        }
        let x = left + ui.ease(("at", l.side), l.x - to) + now;
        ui.p.shows = ui.ease_from("new", 0.0, 1.0).clamp(0.0, 1.0);
        let below = ui.out.spots.len();
        let mut f = flow(Some(ui), sh, st, c, (x, top));
        draw_sign(&mut f, st, ctx, l.sign, l.w);
        // What stands at the end of an island lights up as far as that. A sign can be several things next to each other.
        let end = f.x;
        let Some(all) = on.iter().find(|v| v.iter().any(|s| s.sign == l.sign)) else { continue };
        let more = |s: Option<&Stands>, at_end: bool| if at_end && s.is_some_and(|s| s.sign == l.sign) { AIR - 2.0 } else { 0.0 };
        for s in &mut ui.out.spots[below..] {
            let (before, after) = (more(all.first(), s.r.x < x + 0.5), more(all.last(), s.r.right() > end - 0.5));
            s.r = rect(s.r.x - before, s.r.y, s.r.w + before + after, s.r.h);
        }
    }
    ui.p.shows = 1.0;
    let Some((sign, _, x)) = held else { return };
    let w = wide(st, sh, ctx, sign);
    let x = left + (x - w / 2.0).between(0.0, ctx.w - w);
    if has_isles(st) {
        isle(ui, x - AIR, w + 2.0 * AIR);
    } else {
        ui.p.fill(rect(x, top + 2.0, w, a.h - 5.0), (a.h - 5.0) / 2.0, c.card);
    }
    draw_sign(&mut flow(Some(ui), sh, st, c, (x, top)), st, ctx, sign, w);
}

/// One of them, in a place `room` wide. What has nothing to say takes none.
fn draw_sign(f: &mut Flow, st: &State, ctx: Ctx, sign: Sign, room: f32) {
    let (c, k) = (f.c, f.k);
    // One that says the same as an island of the bar, and leads to the same.
    let as_island = |f: &mut Flow, draw: &dyn Fn(&mut Flow)| {
        let Some((i, (label, act))) = sign.island().and_then(|i| Some((i, bar::whole(st, i)?))) else { return };
        bar::chunk(f, &label, bar::detail(st, i), act, draw);
    };
    let s = &st.stats;
    match sign {
        Sign::Mark => {
            // It fills a good half of that.
            let s = (27.0 * k).min(f.h * 0.94);
            let lit = f.lit(rect(f.x, f.y, s + 5.0 * k, f.h));
            f.add(lit.w, |ui, r| {
                ui.spot(lit, smooth_core::APP, lit.h / 2.0, Act::Open(What::Menu(Menu::Bar)));
                draw_sprite(ui.p, &ui.c, &bar::start(st), r.center(s, s));
            });
        }
        Sign::App => {
            let Some((name, id, active)) = front(st, ctx) else {
                return name_of(f, tr("Desktop"), 600, c.dim, NAME.min(room), None, Act::None);
            };
            let act = if id.is_empty() { Act::None } else { Act::Open(What::Menu(Menu::App(id))) };
            name_of(f, &name, 600, if active { c.text } else { c.dim }, NAME.min(room), None, act);
        }
        Sign::Title => {
            let Some(w) = st.wins.iter().find(|w| w.monitor == ctx.monitor && !w.minimized) else { return };
            let Some((name, id, _)) = front(st, ctx) else { return };
            let about = title(&w.title, &name);
            if !about.is_empty() {
                let act = if id.is_empty() { Act::None } else { Act::Open(What::Windows(id)) };
                name_of(f, about, 400, c.dim, TITLE.min(room), None, act);
            }
        }
        Sign::Music => {
            let Some(t) = &st.track else { return };
            let says = if t.artist.is_empty() { t.title.clone() } else { format!("{} – {}", t.title, t.artist) };
            let glyph = if t.playing { g::PLAY } else { g::PAUSE };
            name_of(f, &says, 600, if t.playing { c.text } else { c.dim }, SONG.min(room), Some(glyph), Act::Toggle(What::Player));
        }
        Sign::Cpu => as_island(f, &|f| {
            f.icon(g::CPU, 13.5, c.dim);
            f.gap(5.0);
            f.sized(&bar::percent(s.cpu), st.rooms.cpu.like(), 13.0, 600, if s.cpu > 0.8 { bar::load_color(&c, s.cpu) } else { c.text });
        }),
        Sign::Memory => as_island(f, &|f| {
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            f.icon(g::MEMORY, 13.5, c.dim);
            f.gap(5.0);
            f.text(&bar::percent(v), 13.0, 600, if v > 0.8 { bar::load_color(&c, v) } else { c.text });
        }),
        Sign::Disk => as_island(f, &|f| {
            let d = bar::disk(st).unwrap_or_default();
            f.icon(g::DISK, 13.5, c.dim);
            f.gap(5.0);
            match st.cfg.bar.disk {
                DiskShows::Free => f.text(&bytes(d.free), 13.0, 600, c.text),
                DiskShows::Activity => f.sized(&bar::percent(d.busy), st.rooms.disk.like(), 13.0, 600, c.text),
            }
        }),
        Sign::Network => as_island(f, &|f| {
            for (i, (glyph, v, room)) in [("↓", s.down, &st.rooms.down), ("↑", s.up, &st.rooms.up)].into_iter().enumerate() {
                f.gap(if i > 0 { 9.0 } else { 0.0 });
                f.text(glyph, 12.5, 600, c.dim);
                f.gap(3.0);
                f.sized(&bar::speed(&st.cfg.bar, v), room.like(), 13.0, 400, c.text);
            }
        }),
        Sign::Ai => as_island(f, &|f| {
            let all: Vec<_> = bar::on_bar(st).filter(|(p, w)| !w.is_empty() || p.balance.is_some()).collect();
            let mark = |f: &mut Flow, maker: &str| f.add(16.0 * k, |ui, r| marks::draw(ui.p, maker, r.center(16.0 * k, 16.0 * k), c.text));
            if all.is_empty() {
                mark(f, "Claude");
            }
            for (i, (p, windows)) in all.iter().enumerate() {
                f.gap(if i > 0 { 9.0 } else { 0.0 });
                mark(f, &p.maker);
                for (n, w) in windows.iter().enumerate() {
                    let (v, quiet) = (w.used / 100.0, if n > 0 { c.dim } else { c.text });
                    f.gap(if n > 0 { 6.0 } else { 5.0 });
                    f.text(&bar::percent(st.cfg.ai.shown(v)), 13.0, 600, if v > 0.8 { bar::load_color(&c, v) } else { quiet });
                }
                if let Some(b) = p.balance.as_ref().filter(|_| windows.is_empty()) {
                    f.gap(5.0);
                    f.text(&b.text(), 13.0, 600, if b.amount > 0.0 { c.text } else { c.bad });
                }
            }
            if let Some((says, waits)) = super::claude::light(st) {
                let col = if waits { c.warn } else { c.accent };
                f.gap(8.0);
                f.add(7.0 * k, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5 * k, col));
                f.gap(5.0);
                f.text(&says, 13.0, 600, col);
            }
        }),
        Sign::Github => as_island(f, &|f| {
            let today = st.today();
            f.icon(g::CODE, 13.5, c.dim);
            f.gap(5.0);
            f.text(&st.github.iter().find(|d| d.0 == today).map_or(0, |d| d.2).to_string(), 13.0, 600, c.text);
        }),
        Sign::ScreenTime => as_island(f, &|f| {
            f.icon(g::SCREEN, 13.5, c.dim);
            f.gap(5.0);
            f.text(&span(st.screen.total(st.today())), 13.0, 600, c.text);
        }),
        Sign::Mail => {
            let (n, stuck) = (st.mail.news(), st.mail.stuck().is_some());
            bar::chunk(f, tr("Mails"), bar::detail(st, Island::Mail), Act::Mail(OnMail::Show), |f| {
                f.icon(
                    g::MAIL,
                    13.5,
                    if stuck {
                        c.warn
                    } else if n > 0 {
                        c.text
                    } else {
                        c.dim
                    },
                );
                if n > 0 {
                    f.gap(5.0);
                    f.text(&super::mail::count(n), 13.0, 600, c.text);
                }
            });
        }
        Sign::Phone if st.cfg.phone.on => {
            let p = st.phone.ready();
            let news = p.map_or(0, super::phone::news);
            bar::chunk(f, tr("Phone"), bar::detail(st, Island::Phone), Act::Phone(OnPhone::Show), |f| {
                // As the house becomes a bell: what is new comes first.
                let (lit, quiet) = if news > 0 { (c.accent, c.dim) } else { (c.text, c.text) };
                f.icon(super::phone::sign(p), 13.5, if p.is_some() { lit } else { c.faint });
                if news > 0 {
                    f.gap(5.0);
                    f.text(&super::mail::count(news), 13.0, 600, c.text);
                }
                if let Some(b) = p.and_then(|p| p.battery) {
                    f.gap(if news > 0 { 7.0 } else { 4.0 });
                    f.text(&super::phone::charge(b), 13.0, 600, if super::phone::low(b) { c.bad } else { quiet });
                }
            });
        }
        Sign::Phone => {}
        Sign::Discord => {
            let d = &st.discord;
            if d.room().is_none() {
                return;
            }
            let silent = d.now.voice.silent();
            let says = super::discord::title(d);
            bar::chunk(f, tr("Call in Discord"), says.clone(), Act::Discord(OnDiscord::Show), |f| {
                f.icon(
                    if silent { g::MIC_OFF } else { g::MIC },
                    13.5,
                    if silent {
                        c.bad
                    } else if d.heard() {
                        c.good
                    } else {
                        c.text
                    },
                );
                f.gap(6.0);
                let w = f.sh.measure(&says, 13.0 * k, 600, None).0.ceil() + 1.0;
                f.add(w.min(140.0 * k), |ui, r| ui.text(&says, r, 13.0 * k, 600, c.text));
            });
        }
        Sign::Tray => {
            for i in st.tray_pins() {
                let lit = f.lit(rect(f.x, f.y, 24.0 * k, f.h));
                f.add(lit.w, |ui, _| super::quick::tray_icon(ui, i, lit, lit.h / 2.0));
            }
        }
        Sign::Home => bar::way_home(f, st, None),
        Sign::Weather => bar::weather(f, st),
        Sign::Quick => {
            bar::language(f, st);
            bar::devices(f, st);
            bar::quick(f, st);
        }
        Sign::Clock => bar::clock(f, st, true),
    }
}
/// The name of the front app of a screen, what that is, and whether it has the keyboard. Its first window that is not minimised
/// is the front one, also while another screen has the keyboard.
fn front(st: &State, ctx: Ctx) -> Option<(String, String, bool)> {
    let w = st.wins.iter().find(|w| w.monitor == ctx.monitor && !w.minimized)?;
    let app = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
    let name = Some(st.app_name(&app)).filter(|n| !n.is_empty()).unwrap_or_else(|| w.title.clone());
    Some((name, app, w.hwnd == st.active))
}
/// A name that is cut off where it gets longer than that.
fn name_of(f: &mut Flow, says: &str, weight: u16, col: smooth_core::color::Color, most: f32, glyph: Option<char>, act: Act) {
    let (k, air) = (f.k, f.air - 1.0);
    let sign = if glyph.is_some() { 17.0 * k } else { 0.0 };
    let w = (f.sh.measure(says, 13.0 * k, weight, None).0.ceil() + 1.0 + sign + 2.0 * air * k).min(most);
    let lit = f.lit(rect(f.x, f.y, w, f.h));
    f.add(w, |ui, r| {
        if !matches!(act, Act::None) {
            let s = ui.spot(lit, says, lit.h / 2.0, act);
            s.alt = Act::Open(What::Menu(Menu::Bar));
        }
        let mut q = r.inset(air * k, 0.0);
        if let Some(g) = glyph {
            ui.p.icon(g, q.cut_left(sign).center(12.0 * k, 12.0 * k).offset(-2.0, 0.0), 10.5 * k, ui.c.dim);
        }
        ui.text(says, q, 13.0 * k, weight, col);
    });
}

/// What a window says about itself, without the name of its app, which most of them put at the end.
fn title<'a>(all: &'a str, app: &str) -> &'a str {
    let all = all.trim();
    let Some(rest) = all.get(all.len().saturating_sub(app.len())..).filter(|end| !app.is_empty() && end.eq_ignore_ascii_case(app)).map(|_| &all[..all.len() - app.len()]) else {
        return all;
    };
    rest.trim_end_matches([' ', '-', '–', '—', '|', '·', ':'])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Moves;
    use smooth_core::config::StatusBar;
    fn screen(w: f32) -> (State, Shared, Ctx) {
        let mut st = State::new(Default::default(), Default::default());
        st.cfg.bar.status_bar = true;
        st.cfg.phone.on = true;
        (st, smooth_compose::Gfx::fonts().unwrap(), Ctx { apps: 0, monitor: 1, w, h: 1080.0, top: true, over: StatusBar::HEIGHT })
    }
    /// Whatever is on it, however high and wide it is.
    #[test]
    fn everything_fits_at_every_size() {
        for (w, isles) in [320.0, 1280.0, 2560.0].into_iter().flat_map(|w| Isles::ALL.iter().map(move |i| (w, *i))) {
            let (mut st, sh, ctx) = screen(w);
            st.cfg.status.isles = isles;
            st.cfg.status.signs = [Sign::ALL[..6].to_vec(), Sign::ALL[6..10].to_vec(), Sign::ALL[10..].to_vec()];
            for h in [StatusBar::HEIGHT_MIN, StatusBar::HEIGHT, StatusBar::HEIGHT_MAX] {
                st.cfg.status.height = h;
                let line = line(&st, &sh, ctx, None);
                assert!(line.iter().any(|l| l.sign == Sign::Clock), "the time is always there");
                assert!(line.windows(2).all(|p| p[1].x >= p[0].x + p[0].w - 0.01) && line.iter().all(|l| l.x >= END - 0.01 && l.x + l.w <= w - END + 0.01), "{line:?}");
                // An island has air on all sides, and what is on it has some at its ends.
                let (top, high) = lane(&st);
                let least = if isles == Isles::None { 0.0 } else { 3.0 };
                assert!(top >= least && top + high <= h - least, "{top} {high} of {h}");
                for all in signs::isles(&line, isles).windows(2) {
                    assert!(all[1][0].x - AIR >= all[0].last().map_or(0.0, |l| l.x + l.w) + AIR + APART - 0.01, "{all:?}");
                }
                for l in &line {
                    assert_eq!(sign_at(&st, &sh, ctx, l.x + l.w / 2.0), Some(l.sign));
                }
            }
        }
    }
    /// Another window comes to the front. Nothing moves on the other sides, not even for a moment.
    #[test]
    fn a_longer_title_moves_only_what_stands_after_it() {
        let spring = Some(smooth_motion::Spring::new(18.0, 0.7));
        for isles in Isles::ALL {
            for signs in [
                [vec![Sign::Mark, Sign::App, Sign::Title], vec![Sign::Weather], vec![Sign::Cpu, Sign::Memory, Sign::Quick, Sign::Clock]],
                [vec![Sign::Title, Sign::Cpu], vec![Sign::Quick, Sign::Clock], vec![Sign::Memory, Sign::Github]],
            ] {
                let (mut st, sh, ctx) = screen(2560.0);
                (st.cfg.status.isles, st.cfg.status.signs) = (*isles, signs.clone());
                let win = |title: &str| smooth_platform::wins::Win { hwnd: 5, title: title.into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 1 };
                let (moves, start) = (Moves::default(), std::time::Instant::now());
                let mut seen: Vec<Vec<(String, Rect)>> = vec![];
                for (n, title) in std::iter::repeat_n("A page", 2).chain(std::iter::repeat_n("A page with a name that goes on for much longer than that", 40)).enumerate() {
                    st.wins = vec![win(title)];
                    moves.begin(start + std::time::Duration::from_millis(16 * n as u64), spring);
                    let size = (place(&st, ctx.w).w, place(&st, ctx.w).h);
                    sh.scene(size, 1.0, Rect::default(), |p| {
                        let mut ui = Ui::moving(p, &st, ctx, &What::Top, &moves);
                        draw(&mut ui);
                        // What stands right of all that begins with the title.
                        seen.push(ui.out.spots.iter().filter(|s| s.r.x > 900.0).map(|s| (s.label.clone(), s.r)).collect());
                    });
                    moves.end();
                }
                assert!(seen[0].len() > 2, "{seen:?}");
                assert!(seen.iter().all(|s| *s == seen[0]), "{isles:?} {signs:?}: {seen:?}");
            }
        }
    }
    #[test]
    fn a_dragged_sign_goes_where_it_is_let_go() {
        let (mut st, sh, ctx) = screen(1920.0);
        st.cfg.status.signs = put(&st, &sh, ctx, Sign::Clock, 960.0);
        assert_eq!(st.cfg.status.side(Sign::Clock), Some(signs::MIDDLE));
        st.cfg.status.signs = put(&st, &sh, ctx, Sign::Clock, 0.0);
        assert_eq!(st.cfg.status.signs[signs::LEFT][0], Sign::Clock);
        st.cfg.status.signs = put(&st, &sh, ctx, Sign::Clock, 1920.0);
        assert_eq!(st.cfg.status.signs, StatusBar::default().signs);
    }
    #[test]
    fn a_title_does_not_repeat_the_app() {
        for (all, app, want) in [
            ("notes.txt - Notepad", "Notepad", "notes.txt"),
            ("Weather — notepad", "Notepad", "Weather"),
            ("Notepad", "Notepad", ""),
            ("Notepad help", "Notepad", "Notepad help"),
            ("Été", "Editor", "Été"),
            ("é", "x", "é"),
            ("", "Notepad", ""),
            ("A page", "", "A page"),
        ] {
            assert_eq!(title(all, app), want, "{all}");
        }
    }
}
