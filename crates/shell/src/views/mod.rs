//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod claude;
pub mod clips;
pub mod desk;
pub mod discord;
pub mod downloads;
pub mod home;
pub mod mail;
pub mod marks;
pub mod memos;
pub mod menu;
pub mod phone;
pub mod pieces;
pub mod quick;
pub mod settings;
pub mod start;
pub mod switcher;
pub mod tiles;
pub mod todo;
pub mod top;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;
use smooth_core::color::{hue, Color, Palette};
use smooth_core::config::Island;
use smooth_core::release::Which;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u64 = 1;
    pub const MEDIA: u64 = 1 << 1;
    pub const SOUND: u64 = 1 << 2;
    pub const NET: u64 = 1 << 3;
    pub const POWER: u64 = 1 << 4;
    pub const CPU: u64 = 1 << 5;
    pub const APPS: u64 = 1 << 6;
    pub const ICONS: u64 = 1 << 7;
    pub const NOTES: u64 = 1 << 8;
    pub const TRAY: u64 = 1 << 9;
    pub const WEATHER: u64 = 1 << 10;
    pub const AGENDA: u64 = 1 << 11;
    pub const LISTS: u64 = 1 << 12;
    pub const TIMER: u64 = 1 << 13;
    pub const SEARCH: u64 = 1 << 14;
    pub const LIMITS: u64 = 1 << 15;
    pub const GITHUB: u64 = 1 << 16;
    pub const SCREEN: u64 = 1 << 17;
    pub const WALL: u64 = 1 << 18;
    pub const EDIT: u64 = 1 << 19;
    pub const PRIVACY: u64 = 1 << 20;
    /// What goes on at the moment, on the island of the date.
    pub const LIVE: u64 = 1 << 21;
    pub const VIEW: u64 = 1 << 22;
    pub const UPDATE: u64 = 1 << 23;
    pub const PLAYERS: u64 = 1 << 24;
    pub const DESK: u64 = 1 << 25;
    pub const TILES: u64 = 1 << 26;
    /// Notes that are written here.
    pub const MEMOS: u64 = 1 << 27;
    pub const DOWNLOADS: u64 = 1 << 28;
    pub const MAIL: u64 = 1 << 29;
    pub const PHONE: u64 = 1 << 30;
    pub const DISCORD: u64 = 1 << 31;
    pub const MEMORY: u64 = 1 << 32;
    pub const DISKS: u64 = 1 << 33;
    pub const TRAFFIC: u64 = 1 << 34;
    pub const GPU: u64 = 1 << 35;
    pub const STATS: u64 = CPU | MEMORY | DISKS | TRAFFIC | GPU;
    pub const KEYBOARD: u64 = 1 << 36;
    /// Another second on the clock of the bar.
    pub const SECOND: u64 = 1 << 37;
    pub const ALL: u64 = u64::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Player => tr("Music").into(),
        What::StartFolder(_) => st.start_folder().map_or_else(|| tr("Folder").into(), |f| f.name.clone()),
        What::Calendar => tr("Calendar").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update(_) => tr("New version").into(),
        What::Desk => tr("Windows and spaces").into(),
        What::Tiles => tr("Arrange windows").into(),
        What::Memos => tr("Notes").into(),
        What::Downloads => tr("Downloads").into(),
        What::Mail => tr("Mails").into(),
        What::Phone => tr("Phone").into(),
        What::Discord(_) => "Discord".into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(Menu::End(p)) => menu::ending(st, p),
        What::Menu(Menu::Reset(p)) => settings::reset(*p).0.into(),
        What::Menu(Menu::Keyboard) => tr("Keyboard language").into(),
        What::Menu(Menu::Desktops) => tr("Virtual desktops").into(),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Toast => tr("Notification").into(),
        What::Beside => settings::island_name(Island::Status).into(),
        What::Top => tr("Status bar").into(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(st: &State, w: &What) -> u64 {
    use smooth_core::config::Island as I;
    use smooth_core::signs::Sign as S;
    use topic::*;
    match w {
        What::Island(I::Status) | What::Beside => {
            LIVE | MEDIA | TIMER | NOTES | APPS | ICONS | AGENDA | CLOCK | SECOND | SOUND | LISTS | DESK | DOWNLOADS | PHONE | NET | POWER | WEATHER | PRIVACY | KEYBOARD
        }
        What::Island(I::Tray) | What::Widget(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Desktops) => APPS,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory) => MEMORY,
        What::Island(I::Cpu) => CPU,
        What::Island(I::Gpu) => GPU,
        What::Island(I::Disk) => DISKS,
        What::Island(I::Network) => TRAFFIC,
        What::Widget(I::Memory | I::Cpu | I::Gpu | I::Disk) => STATS | ICONS,
        What::Widget(I::Network) => STATS | NET,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK | ICONS | APPS,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | CLOCK | APPS | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Island(I::Mail) => MAIL | CLOCK,
        What::Island(I::Phone) => PHONE,
        What::Island(I::Discord) => DISCORD,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | SOUND | TIMER | NOTES | APPS | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE | DESK | MEMOS | DOWNLOADS,
        What::Player => MEDIA | SOUND | APPS | ICONS | VIEW,
        What::Calendar => AGENDA | CLOCK | LISTS | EDIT | VIEW,
        What::Start | What::StartFolder(_) => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Code => LIVE | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => LIVE | LISTS | ICONS | VIEW,
        What::Update(_) => UPDATE | VIEW,
        What::Desk => DESK | CLOCK | APPS | ICONS | EDIT | VIEW,
        What::Tiles => TILES | APPS | ICONS | VIEW,
        What::Memos => MEMOS | EDIT | VIEW | CLOCK,
        What::Downloads => DOWNLOADS | ICONS | VIEW | CLOCK,
        What::Mail => MAIL | VIEW | CLOCK,
        What::Phone => PHONE | ICONS | EDIT | VIEW | CLOCK,
        What::Discord(_) => DISCORD | ICONS | VIEW | CLOCK,
        What::Switcher => VIEW | APPS | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | PRIVACY | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER | VIEW,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Menu(Menu::Keyboard) => VIEW | KEYBOARD,
        What::Menu(Menu::Date) => VIEW | CLOCK,
        What::Menu(_) => VIEW | APPS,
        What::Tip(_) => 0,
        What::Toast => LIVE | NOTES | ICONS | LISTS | PHONE | DESK | DOWNLOADS | MAIL,
        What::Top => {
            let one = |s: &S| match s {
                S::Mark => 0,
                S::App | S::Title => APPS | ICONS,
                S::Music => MEDIA,
                S::Home => NOTES,
                S::Weather => WEATHER,
                S::Quick => SOUND | NET | POWER | PRIVACY | KEYBOARD | TIMER,
                S::Clock => CLOCK | SECOND,
                s => s.island().map_or(0, |i| topics(st, &What::Island(i))),
            };
            st.cfg.status.signs.iter().flatten().fold(0, |all, s| all | one(s))
        }
        // What is found there comes from all pages, and they are about all there is. Only what never stands still is left out.
        What::Settings(_) | What::Welcome(_) => !(MEDIA | SOUND | TIMER | SECOND | SEARCH | TRAY | PRIVACY | CPU | MEMORY),
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
    /// What the second list shows, where there is one.
    side: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades. An island has no list: what is
    /// different on it cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if lists(old, new) != (false, false) {
        Change::Content
    } else {
        Change::InPlace
    }
}
/// Whether the list is another one, and the second list.
pub fn lists(old: &Key, new: &Key) -> (bool, bool) {
    (old.content != new.content, old.side != new.side)
}

pub fn key(st: &State, w: &What, monitor: isize) -> Key {
    use smooth_core::config::Island as I;
    let mut side = String::new();
    let (shell, content) = match w {
        // An upright one only shows by a sign what goes on. What there is to say has a place of its own.
        What::Island(I::Status) if st.edge().upright() => ("date".into(), format!("{:?}", std::mem::discriminant(&st.rests()))),
        What::Island(I::Status) => told_key(st, &st.live(monitor), monitor),
        What::Beside => st.beside(monitor).map_or_else(Default::default, |l| told_key(st, &l, monitor)),
        What::Toast => (if st.message() == Some(Live::Call) { "call".into() } else { said(st) }, String::new()),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        What::Player => ("player".into(), (st.tab == Tab::Lyrics).to_string()),
        What::Clips => (format!("clips{}", st.peek), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).trim().is_empty()), format!("{:?}", st.start)),
        // What this one has brought stays the same while GitHub is asked.
        What::Update(Which::Own) => ("updated".into(), String::new()),
        What::Update(Which::Newest) => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Desk => ("desk".into(), format!("{:?}", st.desks.shelf)),
        What::Memos => {
            side = format!("{:?}", st.memos.book);
            ("memos".into(), st.memos.page.to_string())
        }
        What::Mail => {
            side = format!("{:?}{}", st.mail.only, st.mail.unread);
            (format!("mail{}", st.mail.boxes.is_empty()), st.mail.page.to_string())
        }
        What::Phone => {
            side = format!("{:?}{:?}", st.phone.tab, st.phone.now().map(|p| &p.id));
            (format!("phone{}", st.phone.all.is_empty()), st.phone.page.to_string())
        }
        // In another room there are others, and a list of its own.
        What::Discord(p) => (format!("discord{p:?}{:?}", std::mem::discriminant(&st.discord.now.way)), st.discord.room().map_or(String::new(), |r| r.id.clone())),
        // What is found takes the place of the page.
        What::Settings(p) => ("settings".into(), if st.sought().is_empty() { format!("{p:?}") } else { String::new() }),
        What::Tip(_) => ("tip".into(), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content, side }
}

/// What the island of the date tells, and in which form.
fn told_key(st: &State, live: &Live, monitor: isize) -> (String, String) {
    let shell = match live {
        Live::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
        Live::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
        Live::Toast => said(st),
        Live::Hint => st.hint.as_ref().map_or(String::new(), |h| format!("h{}{}", h.what, h.how)),
        Live::Desk(..) => "desk".into(),
        Live::Todo(_) => format!("todo{:?}", st.calling()),
        Live::Call => "call".into(),
        Live::Idle => format!("{:?}", st.cfg.pill.at_rest),
        other => format!("{other:?}"),
    };
    let form = match st.reach {
        _ if *live != Live::Media => "",
        Some(k) if k.monitor == monitor => "keys",
        _ if bar::singing(st) => "words",
        _ => "",
    };
    (shell, form.into())
}
/// One message from the next.
fn said(st: &State) -> String {
    st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title))
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Toast => bar::toast_size(st, sh),
        What::Beside => bar::beside_size(st, sh, ctx),
        What::Top => (top::place(st, ctx.w).w, top::place(st, ctx.w).h),
        What::Home => home::size(st, ctx),
        What::Player => home::player_size(st),
        What::Calendar => home::month_size(st, ctx),
        What::Start => start::size(st, sh, ctx),
        What::StartFolder(_) => start::folder_size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update(which) => update::size(st, sh, ctx, *which),
        What::Desk => desk::size(st, ctx),
        What::Tiles => tiles::size(st, ctx),
        What::Memos => memos::size(ctx),
        What::Downloads => downloads::size(st, ctx),
        What::Mail => mail::size(st, ctx),
        What::Phone => phone::size(st, ctx),
        What::Discord(p) => discord::size(st, ctx, *p),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => (sh.measure(t, 13.0, 400, None).0.min(640.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// The point between its left edge, 0, and its right one, 1, that a page hangs on where that is not the middle of the glass. The
/// apps do not move while Start opens around them.
pub fn hold(st: &State, w: &What) -> Option<f32> {
    match w {
        _ if st.edge().upright() => None,
        What::Island(Island::Apps) => Some(crate::layout::hinge(st, Island::Apps)),
        What::Start if !crate::overlay::floats(st, w) => Some(crate::layout::hinge(st, Island::Apps)),
        // The time neither, while something comes and goes before it.
        What::Island(Island::Status) => Some(if st.rtl { 0.0 } else { 1.0 }),
        _ => None,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// The colours of a surface.
pub fn palette(st: &State, w: &What, monitor: isize) -> Palette {
    if let (What::Top, true) = (w, st.cfg.status.own_glass) {
        return st.dyed(st.top_glass(), own_hue(st, w, monitor));
    }
    st.glass(own_hue(st, w, monitor), matches!(w, What::Island(_) | What::Toast | What::Beside | What::Top))
}
/// What stands out on it where every panel has a colour of its own. What it is about has the same one everywhere: in the
/// bar, in its panel and in Home.
fn own_hue(st: &State, w: &What, monitor: isize) -> Color {
    use hue::*;
    use smooth_core::config::Island as I;
    match w {
        What::Island(I::Status) | What::Beside => match st.live(monitor) {
            Live::Media | Live::Volume => ROSE,
            Live::Timer => AMBER,
            Live::Shot => SUN,
            Live::Todo(_) | Live::Call => LEAF,
            Live::Desk(..) => IRIS,
            Live::Downloads => MINT,
            Live::Toast => told_hue(st),
            _ => SKY,
        },
        What::Toast => told_hue(st),
        What::Island(i) | What::Widget(i) => island_hue(*i),
        What::Clips | What::Shot => SUN,
        What::Desk | What::Switcher | What::Discord(_) | What::Quick(Quick::Bluetooth) => IRIS,
        What::Quick(Quick::Sound) | What::Player => ROSE,
        What::Tiles => CORAL,
        What::Memos | What::Weather => SUN,
        What::Downloads | What::Update(_) => MINT,
        What::Phone | What::Quick(Quick::Power) => LEAF,
        _ => SKY,
    }
}
fn told_hue(st: &State) -> Color {
    use hue::*;
    match st.toast.as_ref().filter(|_| st.phone.rings.is_none()).map(|t| &t.to) {
        None => LEAF,
        Some(To::Desk) => IRIS,
        Some(To::Tiles) => CORAL,
        Some(To::Memo(_)) => SUN,
        Some(To::Downloads(_) | To::Update(_)) => MINT,
        Some(To::Todo(_) | To::Phone(..) | To::Handed(_)) => LEAF,
        _ => SKY,
    }
}
pub fn island_hue(i: smooth_core::config::Island) -> Color {
    use hue::*;
    use smooth_core::config::Island as I;
    match i {
        // Not amber or coral where a ring turns yellow and red by itself.
        I::Ai => CLAY,
        I::Memory | I::Discord => IRIS,
        I::Cpu | I::Github | I::Phone => LEAF,
        I::Disk => MINT,
        I::Gpu => ROSE,
        I::ScreenTime => AMBER,
        _ => SKY,
    }
}

/// What the user makes of the roundness everything was designed with: 1 is just that, 0 is square.
pub fn corners(st: &State) -> f32 {
    st.cfg.look.corners / 100.0
}
/// Corner radius of glass of that size.
pub fn radius(st: &State, what: &What, size: (f32, f32)) -> f32 {
    round(what, size) * corners(st)
}
/// The one it was designed with.
fn round(what: &What, (w, h): (f32, f32)) -> f32 {
    match what {
        What::Island(_) => (w.min(h) / 2.0).min(24.0),
        What::Menu(_) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Toast => bar::TOLD_ROUND,
        What::Top => 0.0,
        What::Widget(Island::Tray) => 24.0,
        What::Widget(_) | What::Weather | What::Calendar | What::Windows(_) | What::Beside => (w.min(h) / 2.0).min(24.0),
        _ => 28.0,
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Toast => bar::toast(ui),
        What::Beside => bar::beside(ui),
        What::Top => top::draw(ui),
        What::Home => home::draw(ui),
        What::Player => home::draw_player(ui),
        What::Calendar => home::month(ui),
        What::Start => start::draw(ui),
        What::StartFolder(_) => start::folder(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update(which) => update::draw(ui, *which),
        What::Desk => desk::draw(ui),
        What::Tiles => tiles::draw(ui),
        What::Memos => memos::draw(ui),
        What::Downloads => downloads::draw(ui),
        What::Mail => mail::draw(ui),
        What::Phone => phone::draw(ui),
        What::Discord(p) => discord::draw(ui, *p),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 13.0, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

pub use bar::singing;
pub use home::{crowded_out, day_row};
/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home | What::Player => home::body(ui),
        What::Start => start::body(ui),
        What::StartFolder(_) => start::folder_body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update(which) => update::body(ui, *which),
        What::Desk => desk::body(ui),
        What::Tiles => tiles::body(ui),
        What::Memos => memos::body(ui),
        What::Downloads => downloads::body(ui),
        What::Mail => mail::body(ui),
        What::Phone => phone::body(ui),
        What::Discord(p) => discord::body(ui, *p),
        What::Menu(m) => menu::body(ui, m),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}
/// The second scrolled part, if there is one.
pub fn side(ui: &mut Ui, w: &What) {
    match w {
        What::Home | What::Calendar => home::day(ui),
        What::Memos => memos::side(ui),
        What::Mail => mail::side(ui),
        What::Phone => phone::side(ui),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;
    use crate::ui::{
        tests::{lots, paint},
        Role,
    };
    use smooth_compose::Painter;
    use smooth_core::rect;
    fn state() -> State {
        State::new(Default::default(), Default::default())
    }

    /// What of the state each topic is about: two of them trade it, as when the app hears of something and says so.
    type Trade = fn(&mut State, &mut State);
    fn trades() -> Vec<(&'static str, u64, Trade)> {
        use topic::*;
        macro_rules! trades {
            ($($name:literal $topics:expr, $($f:ident).+ $(, $($g:ident).+)*;)*) => {
                vec![$(($name, $topics, |a, b| {
                    std::mem::swap(&mut a.$($f).+, &mut b.$($f).+);
                    $(std::mem::swap(&mut a.$($g).+, &mut b.$($g).+);)*
                })),*]
            };
        }
        trades! {
            "the time" CLOCK | AGENDA | GITHUB, now;
            "a song" MEDIA, track, cover, silent;
            "its words" MEDIA, lyrics;
            "the sound" SOUND, sound;
            "how bright it is" SOUND, screens;
            "how loud an app is" SOUND | LIVE, volume_of;
            "the network" NET, net;
            "the battery" POWER, battery;
            "the ways to save power" POWER, saver, mode, plans;
            "the night light" POWER, night;
            "the dark mode" POWER, all_dark;
            "the drives" POWER, drives, ejecting;
            "the windows" APPS, wins, owner, away, tasks, order, active, opened;
            "who asks for a look" APPS, attention, blinking;
            "the badges" APPS, badges;
            "how far they are" APPS, progress;
            "their numbers" APPS, numbers;
            "the desktops" APPS, virtuals;
            "the names of programs" APPS | STATS, names;
            "the apps" APPS | SEARCH, apps;
            "the icons" ICONS, icons;
            "the notifications" NOTES, notes, notes_denied, unfolded;
            "the tray" TRAY, tray;
            "the weather" WEATHER, weather;
            "the calendars" AGENDA, events;
            "own events" AGENDA, own;
            "what is to be done" LISTS | AGENDA, todos;
            "what was copied" LISTS, stash, clips;
            "a timer" TIMER, timer;
            "what is found" SEARCH, results, sums;
            "the row that is chosen" SEARCH | VIEW, selected;
            "files of late" SEARCH, recent;
            "the limits" LIMITS, accounts, found;
            "the agents" LIMITS, agents, claude;
            "the days at GitHub" GITHUB, github;
            "the time at the screen" SCREEN, screen;
            "the wallpapers" WALL, wallpapers;
            "the wallpaper" WALL, desktops;
            "what is written" EDIT, drafts, field;
            "who listens" PRIVACY, in_use;
            "a message" LIVE | NOTES, toast;
            "a code" LIVE, code;
            "a picture of the screen" LIVE, shot;
            "a hint" LIVE, hint;
            "a new version" UPDATE, update;
            "the players" PLAYERS, players;
            "the spaces" DESK, desks;
            "the tiles" TILES, tiles;
            "the notes" MEMOS, memos;
            "the downloads" DOWNLOADS, downloads;
            "the mails" MAIL, mail;
            "the phone" PHONE, phone;
            "a call" DISCORD, discord;
            "the processor" CPU, cpu, stats.cpu;
            "the memory" MEMORY, stats.mem_used, stats.mem_total;
            "the disks" DISKS, stats.disks;
            "the traffic" TRAFFIC, traffic, stats.down, stats.up;
            "the graphics card" GPU, gpu, stats.gpus;
            "what uses them" STATS, top;
            "the keyboard" KEYBOARD, keyboard;
        }
    }

    /// All that `render` has a picture of, read from its code: a new one is in here by itself.
    fn pictures() -> Vec<String> {
        let code = include_str!("../render.rs").split_once("pub fn pick(").unwrap().1.split_once("\n}").unwrap().0;
        let named = |line: &str| line.split("=>").next().unwrap().split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
        let at = |depth: usize| code.lines().filter(move |l| l.find(|c| c != ' ') == Some(depth)).filter(|l| l.trim_start().starts_with(['"', '|'])).flat_map(named);
        let mut all: Vec<_> = at(8).chain(at(20).map(|mode| format!("pill-{mode}"))).collect();
        all.extend(Page::ALL.map(|p| format!("settings-{p:?}")));
        all.extend(Island::ALL.iter().flat_map(|i| [format!("island-{i:?}"), format!("widget-{i:?}")]));
        all.extend(["settings-found", "settings-hidden", "settings-pill"].map(str::to_string));
        assert!(all.len() > 300, "only {} pictures", all.len());
        all.into_iter().map(|n| n.to_lowercase()).collect()
    }
    /// Otherwise what is on the screen would be out of date until something else happens. So nothing that a view does not hear of makes any
    /// difference to it: not all of that at once, nor some of it drawn by lot, as one thing can hide another.
    #[test]
    fn a_view_hears_of_all_that_it_shows() {
        paint(|easel| {
            let (gfx, picture, mut below) = (easel.gfx(), smooth_compose::Bitmap::new(8, 8, vec![200; 256]), lots());
            let (all, mut looked, mut deaf) = (trades(), 0, std::collections::BTreeSet::new());
            for name in pictures() {
                easel.at(&name);
                let mut st = render::full(Default::default());
                if name.starts_with("search") {
                    st.settings = settings::all(gfx, &st);
                }
                let list = render::pick(&mut st, &name).unwrap_or_else(|| panic!("nothing is called {name}"));
                // The settings name the apps that something was chosen for.
                let c = &mut st.cfg;
                for v in [&mut c.bar.hidden_apps, &mut c.bar.always_show, &mut c.search.hidden, &mut c.alerts.muted, &mut c.alerts.no_flash, &mut c.pill.quiet, &mut c.tiles.free] {
                    v.push("app-3".into());
                }
                // Nothing goes on by itself in the meantime.
                if let Some(t) = &mut st.track {
                    t.playing = false;
                }
                if let Some(t) = &mut st.timer {
                    t.paused.get_or_insert(std::time::Duration::from_secs(90));
                }
                // From a day that is full to one where there is nothing at all.
                let mut other = state();
                other.notes_denied = true;
                let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, top: st.has_top(), over: 0.0 };
                for w in if list.is_empty() { st.islands_on(1).map(What::Island).chain(st.has_top().then_some(What::Top)).collect() } else { list } {
                    let frame = |st: &State| (key(st, &w, 1), size(st, &gfx.shared, ctx, &w));
                    let look = |st: &State| {
                        let size = size(st, &gfx.shared, ctx, &w);
                        gfx.scene(size, 1.0, rect(0.0, 0.0, size.0, size.1), |p| drop(render::view(p, st, ctx, &w, p.area(), 0.0)))
                    };
                    let (was, mut before) = (frame(&st), look(&st));
                    let px = (was.1 .0.ceil() as i32, was.1 .1.ceil() as i32);
                    other.icons.borrow_mut().extend(st.wanted.borrow_mut().drain().map(|k| (k, Some(picture.clone()))));
                    // While these are traded. Each of them is on its own, so the order does not matter.
                    let traded = |st: &mut State, other: &mut State, some: &[usize], then: &mut dyn FnMut(&State) -> bool| {
                        some.iter().for_each(|i| all[*i].2(st, other));
                        let end = then(st);
                        some.iter().for_each(|i| all[*i].2(st, other));
                        end
                    };
                    // Nobody tells it, and it stays as large as it is. One of another size is painted in any case, and so is another page.
                    let quiet = |st: &mut State, other: &mut State, some: &[usize]| {
                        let told = some.iter().fold(0, |told, i| told | all[*i].1);
                        traded(st, other, some, &mut |st| {
                            let now = frame(st);
                            topics(st, &w) & told == 0 && was.1 == now.1 && change(&was.0, &now.0) == Change::InPlace
                        })
                    };
                    let mut unheard: Vec<_> = (0..all.len()).filter(|i| quiet(&mut st, &mut other, &[*i])).collect();
                    // Two of them can do together what none does alone.
                    let alone = if quiet(&mut st, &mut other, &unheard) { vec![] } else { std::mem::take(&mut unheard) };
                    let some = (0..3).map(|_| unheard.iter().copied().filter(|_| below(2) == 0).collect::<Vec<_>>()).filter(|s| quiet(&mut st, &mut other, s)).collect::<Vec<_>>();
                    // Some of them show how much time is left, and that goes on in the meantime. What is missed is missed every time.
                    let mut misses = |st: &mut State, other: &mut State, some: &[usize]| {
                        (0..4).all(|n| {
                            if n > 0 {
                                before = look(st);
                            }
                            looked += 1;
                            traded(st, other, some, &mut |st| before.apart(&look(st), px) > 0)
                        })
                    };
                    for some in std::iter::once(unheard).chain(some).chain(alone.into_iter().map(|i| vec![i])).filter(|s| !s.is_empty()) {
                        if misses(&mut st, &mut other, &some) {
                            let mut which: Vec<_> = some.iter().filter(|i| misses(&mut st, &mut other, &[**i])).map(|i| all[*i].0.to_string()).collect();
                            if which.is_empty() {
                                which.push(some.iter().map(|i| all[*i].0).collect::<Vec<_>>().join(" with "));
                            }
                            deaf.extend(which.iter().map(|about| format!("{w:?} shows {about}")));
                        }
                    }
                }
            }
            assert!(looked > 1000, "only {looked}");
            assert!(deaf.is_empty(), "and does not hear of it: {deaf:#?}");
        });
    }
    /// Whatever does something when it is clicked lights up under the pointer, and the light is the same one everywhere. What is written in
    /// or dragged shows where the pointer is by itself. Over a large picture light would only dull it.
    #[test]
    fn what_can_be_clicked_lights_up() {
        paint(|easel| {
            let gfx = easel.gfx();
            let (mut all, mut dark) = (0, std::collections::BTreeSet::new());
            for name in pictures() {
                let mut st = render::full(Default::default());
                if name.starts_with("search") {
                    st.settings = settings::all(gfx, &st);
                }
                let list = render::pick(&mut st, &name).unwrap_or_else(|| panic!("nothing is called {name}"));
                let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, top: st.has_top(), over: 0.0 };
                for w in if list.is_empty() { st.islands_on(1).map(What::Island).chain(st.has_top().then_some(What::Top)).collect() } else { list } {
                    let only_said = |size: (f32, f32), draw: &mut dyn FnMut(&mut Painter)| drop(gfx.scene(size, 1.0, rect(0.0, 0.0, size.0, size.1), draw));
                    for s in render::parts(gfx, &st, ctx, &w, only_said).iter().flat_map(|part| &part.0.spots) {
                        // The frame of the chosen window comes with the pointer.
                        let picture = matches!((&w, &s.act), (What::Switcher, Act::Window(_)) | (What::Clips, Act::Peek) | (What::Shot, Act::Edit(_)));
                        let itself = matches!(s.role, Role::Slider | Role::Progress | Role::Field);
                        if s.glow.is_none() && !matches!(s.act, Act::None) && !picture && !itself {
                            dark.insert(format!("{w:?}: {}", s.label));
                        }
                        all += 1;
                    }
                }
            }
            assert!(all > 5000, "only {all} places");
            assert!(dark.is_empty(), "nothing shows that these can be clicked: {dark:#?}");
        });
    }
    /// White on white is no light. On whatever is painted in a place, in the dark and in the light, one sees that the pointer is there.
    #[test]
    fn the_light_can_be_seen_on_everything() {
        paint(|easel| {
            let gfx = easel.gfx();
            let (mut all, mut other, mut lost) = (0, 0, std::collections::BTreeSet::new());
            for theme in ["dark", "light"] {
                for name in ["quick", "home", "calendar-day", "clips-written", "search", "wifi", "discord", "memos", "settings-mail", "settings-bar", "welcome0", "bar-isles"] {
                    let mut st = render::full(smooth_core::config::Config::parse(&format!("[look]\ntheme = \"{theme}\"\nglass_colour = \"\"\n")).look);
                    let list = render::pick(&mut st, name).unwrap_or_else(|| panic!("nothing is called {name}"));
                    assert_eq!(st.pal.dark, theme == "dark");
                    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, top: st.has_top(), over: 0.0 };
                    for w in if list.is_empty() { st.islands_on(1).map(What::Island).chain([What::Top]).collect() } else { list } {
                        let pal = palette(&st, &w, 1);
                        let painted = |(w, h): (f32, f32), draw: &mut dyn FnMut(&mut Painter)| {
                            let (w, h) = (w.ceil() as u32, h.ceil() as u32);
                            (w as usize, h as usize, gfx.offscreen(w, h, 1.0, draw).unwrap())
                        };
                        let shows = |light: Color, on: [f32; 3]| [light.b, light.g, light.r].iter().zip(on).map(|(l, c)| (l - c).abs() * light.a).sum::<f32>();
                        let glass = [pal.solid.b, pal.solid.g, pal.solid.r];
                        for (out, (w1, h1, px)) in render::parts(gfx, &st, ctx, &w, painted) {
                            for s in out.spots.iter().filter(|s| s.glow.is_some()) {
                                let along = |a: f32, b: f32, end: usize| (a.max(0.0) as usize..(b.max(0.0) as usize).min(end)).step_by(3);
                                let at = |x: usize, y: usize| {
                                    let c: [f32; 4] = std::array::from_fn(|i| px[(y * w1 + x) * 4 + i] as f32 / 255.0);
                                    shows(s.light, std::array::from_fn(|i| c[i] + glass[i] * (1.0 - c[3])))
                                };
                                let seen: Vec<f32> = along(s.r.y, s.r.bottom(), h1).flat_map(|y| along(s.r.x, s.r.right(), w1).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
                                if seen.is_empty() {
                                    continue;
                                }
                                let part = seen.iter().sum::<f32>() / seen.len() as f32 / shows(pal.glow, glass);
                                all += 1;
                                other += (s.light != pal.glow) as usize;
                                if part < 0.3 {
                                    lost.insert(format!("{theme} {w:?}: {}, {part:.2}", s.label));
                                }
                            }
                        }
                    }
                }
            }
            assert!(all > 500 && other > 20, "{other} of {all}");
            assert!(lost.is_empty(), "the light is lost on these: {lost:#?}");
        });
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let mut st = state();
        let home = key(&st, &What::Home, 0);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home, 0);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General), 0), &key(&st, &What::Settings(Page::Look), 0)), Change::Content);
        let clips = key(&st, &What::Clips, 0);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips, 0)), Change::Content);
        let start = key(&st, &What::Start, 0);
        st.start_folder = Some(1);
        assert_eq!(change(&start, &key(&st, &What::Start, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main), 0), &key(&st, &What::Quick(Quick::Wifi), 0)), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0), 0), &key(&st, &What::Welcome(1), 0)), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General), 0)), Change::Page);
        let tip = |t: &str| What::Tip(t.into());
        assert_eq!(change(&key(&st, &tip("12 MB/s"), 0), &key(&st, &tip("13 MB/s"), 0)), Change::InPlace);
        assert!(flows(&tip("#ff0000"), &tip("#ff0011")) && !flows(&tip("One icon"), &tip("Another")));
        let date = |st: &State, monitor| key(st, &What::Island(Island::Status), monitor);
        st.track = Some(crate::state::tests::track("player", true));
        let plain = date(&st, 1);
        st.reach = Some(Reach { monitor: 1, width: 200.0, hold: false });
        assert_eq!((change(&plain, &date(&st, 1)), change(&plain, &date(&st, 2))), (Change::Content, Change::InPlace));
        // The words take the place of the title, and that of the next line is no news.
        let line = |at| smooth_core::lyrics::Line { at, text: "La".into() };
        st.lyrics = Some([line(0.0), line(1.0)].into());
        let words = date(&st, 2);
        assert_eq!((change(&plain, &words), change(&words, &date(&st, 1))), (Change::Content, Change::Content));
        st.track.as_mut().unwrap().position = 1.5;
        assert_eq!(change(&words, &date(&st, 2)), Change::InPlace);
    }
}
