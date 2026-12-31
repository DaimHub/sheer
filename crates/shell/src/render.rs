//! Draws any view into a file, without touching the screen: `sheer --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::overlay::{self, Panel};
use crate::state::{Run as Reopening, *};
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::bluetooth::DeviceKind;
use smooth_core::claude::Job;
use smooth_core::color::{rgb, Color, Contrast};
use smooth_core::config::{
    Agents, AltTab, AppsAs, AtRest, Backing, Config, Count, Detail, Edge, Engine, Glass, Hide, Island, Isles, Layout as Order, Look, MailBox, Several, Showing, StartSize, Theme,
};
use smooth_core::date::Date;
use smooth_core::desk::{Desk, Kept, Open, Resume, Screen, Seat, Space};
use smooth_core::discord::{No, Person, Room, Side, Voice};
use smooth_core::downloads::Load;
use smooth_core::edit::TextBox;
use smooth_core::every::{Every, Unit};
use smooth_core::feeds::{Day, Hour, Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::keys::{Chord, Does, Held};
use smooth_core::layout::Seat as Along;
use smooth_core::mail::{Letter, Part as File};
use smooth_core::memo::{self, Memo};
use smooth_core::notice::Stay;
use smooth_core::pad::Pad;
use smooth_core::phone::{Ask, Battery, Call, Note as PhoneNote, Signal, Stage as Ringing};
use smooth_core::release::{Note, Release, Version, Which};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{Bell, OwnEvent, Todo};
use smooth_core::tasks::{Aside, Task};
use smooth_core::texts::{People, Text as Said, Thread, Threads, Way};
use smooth_core::tiles::{Plan as Layout, Shared};
use smooth_core::usage::{Money, Plan, Window};
use smooth_core::{rect, Between, Rect};
use smooth_phone::{Moving, Near, Pairing};
use smooth_platform as os;
use smooth_platform::discord::{Now, Way as Door};
use smooth_platform::downloads::Got;
use smooth_platform::image::Pixels;
use smooth_platform::mail::{Text, Trouble};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `much` shows a day far too full, with names as long as somebody may make them, `many` more than one plan with limits,
/// `screen=2560x720` another screen, and `open=home` what is to be open beside the whole bar, or what that tells.
///
/// `same names.txt` checks for the views named there that painting only what is new gives the whole picture.
///
/// `whole out.png at=home@960,-90 at=quick@1500,-90` puts several of them on one screen, see `whole`.
///
/// `what out.png [light] [contrast] [12h] [en|pl|ru|…] [scale=1.5] [scroll=300] [set=date.seconds=true] [wall=picture.jpg]`, and what
/// the settings call `accent`, `glass`, `glass_colour`, `tint` and `panels`: `accent=#rrggbb`, `glass=clear`.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        let has = |f: &str| args.iter().any(|a| a == f);
        // `digits=٠` for the ones that the region of Windows would ask for.
        gfx.shared.set_locale(smooth_core::i18n::tag(), val("digits").and_then(|d| d.chars().next()).unwrap_or(smooth_core::i18n::zero()));
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let screen = val("screen").and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1920.0, 1080.0));
        crate::icons::LIGHT.store(has("light"), std::sync::atomic::Ordering::Relaxed);
        let scroll: f32 = val("scroll").and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let mut st = demo(look(args), val("wall"));
        if let Some(s) = val("start") {
            st.cfg.bar.start_sign = Config::parse(&format!("[bar]\nstart_sign = \"{s}\"")).bar.start_sign;
        }
        if has("12h") {
            st.cfg.general.clock = smooth_core::config::Clock::H12;
        }
        if has("many") {
            many(&mut st);
        }
        for change in args.iter().filter_map(|a| a.strip_prefix("set=")) {
            match st.cfg.with(change) {
                Some(c) => st.cfg = c,
                None => eprintln!("no such setting: {change}"),
            }
        }
        if has("contrast") {
            // Two that come with Windows: Desert and Night sky.
            let [window, text, highlight, highlight_text, link] =
                if has("light") { [0xfffaef, 0x3d3d3d, 0x903909, 0xfff5e3, 0x1c5e75] } else { [0x000000, 0xffffff, 0xd6b4fd, 0x2b2b2b, 0x8080ff] }.map(rgb);
            st.contrast = Some(Contrast { window, text, highlight, highlight_text, link });
        }
        st.mix(st.pal.dark, st.accent);
        if !st.cfg.date.names_keyboard(&[1, 2]) {
            st.keyboard = Default::default();
        }
        crate::ui::typeface(&gfx.shared, val("font").unwrap_or(&st.cfg.look.font));
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "menu-fonts" {
            st.fonts = gfx.shared.families();
        }
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && smooth_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(look(args), None);
                st.cfg.bar.put(Island::Wallpaper, None);
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        if name == "same" {
            let names = std::fs::read_to_string(args.get(1).map_or("", |s| s.as_str())).unwrap_or_default();
            return same(&gfx, || demo(look(args), val("wall")), names.split_whitespace(), scale);
        }
        if name == "whole" {
            return whole(&gfx, || demo(look(args), val("wall")), args, scale);
        }
        if name.starts_with("search") {
            st.settings = views::settings::all(&gfx, &st);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            os::util::end(2);
        };
        // How high the status bar is, and how much colour that has and its islands.
        let part = |f: &str| val(f).and_then(|v| v.parse::<f32>().ok());
        let s = &mut st.cfg.status;
        (s.height, s.tint, s.isles_tint) = (part("top").unwrap_or(s.height), part("top_tint").unwrap_or(s.tint), part("isles_tint").unwrap_or(s.isles_tint));
        if let Some(v) = val("isles") {
            s.isles = Config::parse(&format!("[status]\nisles = \"{v}\"")).status.isles;
        }
        if has("much") {
            swell(&mut st);
        }
        let open = val("open").and_then(|name| pick(&mut st, name)).and_then(|v| v.into_iter().next()).filter(|w| !matches!(w, What::Island(_)));
        // The island of the date is as wide as before somebody pointed at it.
        if let Some(k) = st.reach.take() {
            let ctx = Ctx { monitor: k.monitor, w: screen.0, h: screen.1, ..Default::default() };
            let what = if st.edge().upright() { What::Beside } else { What::Island(Island::Status) };
            st.reach = Some(Reach { width: views::size(&st, &gfx.shared, ctx, &what).0, ..k });
        }
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            smooth_core::i18n::missed();
            let (w, h, px) = paint(&gfx, &st, &list, open.as_ref(), screen, scale, scroll)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in smooth_core::i18n::missed() {
            eprintln!("not translated: {s}");
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

/// From each view to the same one without some of its pieces and back, as a layer does it.
fn same<'a>(gfx: &Gfx, demo: impl Fn() -> State, names: impl Iterator<Item = &'a str>, scale: f32) -> Result<()> {
    let (mut dice, mut views, mut wrong, mut all, mut done) = (0x9E37_79B9_7F4A_7C15u64, 0, 0, 0, 0);
    let mut roll = move |n: u64| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        dice % n
    };
    for name in names {
        let mut st = demo();
        if name.starts_with("search") {
            st.settings = views::settings::all(gfx, &st);
        }
        let Some(list) = pick(&mut st, name) else { continue };
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, top: st.has_top(), over: 0.0 };
        for what in if list.is_empty() { st.islands_on(ctx.monitor).map(What::Island).collect() } else { list } {
            let size = views::size(&st, &gfx.shared, ctx, &what);
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                gfx.scene(size, scale, rect(0.0, 0.0, size.0, size.1), |p| out = view(p, &st, ctx, &what, p.area(), 0.0));
                for k in st.wanted.borrow_mut().drain() {
                    let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                    st.icons.borrow_mut().insert(k, i);
                }
            }
            let mut parts = vec![(size, gfx.scene(size, scale, rect(0.0, 0.0, size.0, size.1), |p| drop(view(p, &st, ctx, &what, p.area(), 0.0))))];
            for (_, r, draw) in scrolled(&out) {
                let size = (r.w, r.h.min(1600.0));
                parts.push((size, gfx.scene(size, scale, rect(0.0, 0.0, size.0, size.1), |p| draw(&mut Ui::new(p, &st, ctx, &what), &what))));
            }
            for (size, whole) in parts {
                let px = ((size.0 * scale).ceil() as i32, (size.1 * scale).ceil() as i32);
                for few in [2, 12, 12] {
                    let less = whole.some(|| roll(few) > 0);
                    for (a, b) in [(&whole, &less), (&less, &whole)] {
                        let (bad, painted) = gfx.mend(px, a, b)?;
                        if bad > 0 {
                            eprintln!("{name}: {bad} bytes are wrong");
                        }
                        (wrong, all, done) = (wrong + (bad > 0) as u32, all + px.0 as i64 * px.1 as i64, done + painted);
                    }
                }
            }
            views += 1;
        }
    }
    eprintln!("{views} views, {wrong} wrong, {} % painted", done * 100 / all.max(1));
    os::util::end((wrong > 0) as i32)
}

/// Everything there is, all at once, for `measure`.
pub fn full(look: Look) -> State {
    let mut st = demo(look, None);
    let more =
        |i: usize| os::apps::App { id: format!("app-{i}"), name: format!("{} {}", ["Paint", "Notes", "Harbour", "Tide", "Calculator", "Walker", "Sonar", "Barley"][i % 8], i), ..Default::default() };
    st.apps.extend((0..240).map(more));
    copy(&mut st);
    st.clips = st.stash.find("", st.sort);
    desks(&mut st);
    tiles(&mut st, "tiles-on");
    todos(&mut st);
    memos(&mut st);
    downloads(&mut st);
    mails(&mut st);
    phones(&mut st);
    call(&mut st);
    (st.tab, st.code, st.toast) = (Tab::Todo, None, None);
    st
}

/// The look that was asked for.
fn look(args: &[String]) -> Look {
    let said = |name: &str| args.iter().find_map(|a| a.strip_prefix(name)?.strip_prefix('='));
    let mut text = format!("[look]\ntheme = \"{}\"\nglass_colour = \"{}\"\n", if args.iter().any(|a| a == "light") { "light" } else { "dark" }, said("glass_colour").unwrap_or(""));
    for name in ["accent", "glass", "pointers", "pointer_size"] {
        text += &said(name).map_or(String::new(), |v| format!("{name} = \"{v}\"\n"));
    }
    for name in ["tint", "panels"] {
        text += &said(name).map_or(String::new(), |v| format!("{name} = {v}\n"));
    }
    Config::parse(&text).look
}

/// Words made up for the picture.
fn sing(st: &mut State) {
    let words = ["Lamps along the harbour", "Swaying in the rain", "", "Somebody is humming", "Waiting for a train", "All the windows glowing", "Someone waves goodbye"];
    st.lyrics = Some(words.iter().enumerate().map(|(i, w)| smooth_core::lyrics::Line { at: 70.0 + 6.0 * i as f64, text: w.to_string() }).collect());
    st.cfg.pill.lyrics = true;
    if let Some(t) = &mut st.track {
        t.position = 89.0;
    }
}
/// What a timer says at its end.
fn over(st: &State) -> Toast {
    let note = os::notify::Note { app: smooth_core::APP.into(), aumid: String::new(), title: tr("Time is up").into(), body: smooth_core::i18n::exact(600), source: None, ..st.notes[0].clone() };
    Toast { note, stay: Stay::new(None), to: To::Timer(false) }
}
/// Room on the bar for this island, without some of the others.
fn alone(st: &mut State, i: Island) {
    for other in [Island::Wallpaper, Island::Github, Island::Ai] {
        st.cfg.bar.put(other, None);
    }
    st.cfg.bar.bring(i);
}

/// Made ready for the picture of that name, and what is on it. Nothing stands for all islands.
pub fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "bar-numbers" => {
            (st.digits, st.main) = (true, 1);
            return Some(vec![]);
        }
        // Nothing goes on; the same with a status bar, and that with music.
        "bar-calm" | "bar-status" | "bar-both" | "bar-full" | "bar-own" | "bar-parts" | "bar-signs" | "bar-none" | "bar-isles" => {
            use smooth_core::signs::Sign::*;
            st.cfg.bar.status_bar = name != "bar-calm";
            if name == "bar-full" {
                // With all there is.
                st.cfg.status.signs = [vec![Mark, App, Title], vec![Music, Discord], vec![Cpu, Memory, Disk, Network, Ai, Github, ScreenTime, Mail, Phone, Tray, Home, Weather, Quick, Clock]];
                st.cfg.status.height = 34.0;
                phones(st);
                (st.cfg.phone.on, st.phone.moving) = (true, vec![]);
            } else if name == "bar-own" {
                // Another order, on glass of its own.
                st.cfg.status.signs = [vec![Clock, Weather], vec![App], vec![Cpu, Memory, Home, Mark]];
                (st.cfg.status.own_glass, st.cfg.status.tint, st.cfg.status.height) = (true, 0.9, 24.0);
                st.cfg.status.date_in_bar = false;
            } else if name == "bar-isles" {
                // The load of the PC, small numbers, somebody who listens, and hardly any glass below the islands.
                st.cfg.status.signs = [vec![Mark, App, Title], vec![], vec![Network, Disk, Memory, Cpu, Home, Weather, Quick, Clock]];
                (st.cfg.status.own_glass, st.cfg.status.glass, st.cfg.status.tint, st.cfg.status.isles) = (true, Glass::Clear, 0.0, Isles::Parts);
                (st.stats.cpu, st.stats.mem_used, st.stats.down, st.stats.up) = (0.07, st.stats.mem_total * 27 / 100, 3100.0, 3000.0);
                st.stats.disks[0].busy = 0.0;
                (st.in_use.microphone, st.battery) = (vec!["App".into()], None);
            } else if let "bar-parts" | "bar-signs" | "bar-none" = name {
                // Nothing but the signs, with islands behind them or without.
                (st.cfg.status.own_glass, st.cfg.status.glass, st.cfg.status.tint, st.cfg.status.height) = (true, Glass::Clear, 0.0, 32.0);
                st.cfg.status.isles = match name {
                    "bar-parts" => Isles::Parts,
                    "bar-signs" => Isles::Signs,
                    _ => Isles::None,
                };
            }
            if name != "bar-both" && name != "bar-full" {
                (st.track, st.code, st.agents, st.notes) = (None, None, None, vec![]);
            }
            return Some(vec![]);
        }
        "toast" | "toast-over" => {
            st.toast = if name == "toast" { st.notes.first().map(|n| Toast { note: n.clone(), stay: Stay::new(None), to: To::Sender }) } else { Some(over(st)) };
            st.apart = Some((1, smooth_core::config::Perch::Top));
            What::Toast
        }
        "bar-no-start" => {
            st.cfg.bar.start_button = false;
            return Some(vec![]);
        }
        "bar-apart" | "bar-titles" => {
            (st.cfg.bar.several, st.cfg.bar.titles) = (Several::Apart, name == "bar-titles");
            return Some(vec![]);
        }
        "bar-lines" => {
            st.cfg.bar.marks = smooth_core::config::Marks::Lines;
            st.tasks.iter_mut().filter(|t| t.windows.is_empty()).for_each(|t| t.pinned = true);
            let lately: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
            st.tasks.extend(smooth_core::tasks::recent(&st.tasks, lately.iter().map(String::as_str), 2));
            return Some(vec![]);
        }
        "bar-progress" => {
            use smooth_platform::tray::{Pace, Progress};
            let windows: Vec<isize> = st.tasks.iter().filter_map(|t| t.windows.first().copied()).collect();
            let all = windows.into_iter().zip([(62, Pace::Going), (35, Pace::Paused), (80, Pace::Failed)]);
            st.progress = all.map(|(w, (percent, pace))| (w, Progress { percent, pace })).collect();
            return Some(vec![]);
        }
        "bar-strip" | "bar-windows-strip" => {
            pick(st, name.strip_suffix("-strip")?);
            st.cfg.bar.backing = Backing::Always;
            return Some(vec![]);
        }
        "bar-airplane" | "bar-charging" | "bar-saver" | "bar-low" => {
            let b = st.battery.as_mut()?;
            match name {
                "bar-airplane" => st.net.flight = true,
                "bar-charging" => (b.charging, b.plugged) = (true, true),
                "bar-saver" => (b.percent, b.saver) = (18, true),
                _ => b.percent = 8,
            }
            return Some(vec![]);
        }
        "bar-windows" => {
            st.cfg.bar.put(Island::Wallpaper, None);
            st.cfg.bar.arrange(Order::Windows);
            return Some(vec![]);
        }
        // The whole bar while nothing goes on, and the date says nothing more.
        "bar-quiet" => {
            quiet(st);
            st.cfg.pill.at_rest = AtRest::Nothing;
            return Some(vec![]);
        }
        "home" | "player" => {
            st.apps.iter_mut().find(|a| a.id == "MSEdge")?.target = r"C:\Apps\msedge.exe".into();
            st.sound.sessions.push(os::audio::Session { exe: r"C:\Apps\msedge.exe".into(), volume: 0.65, muted: false, playing: true });
            if name == "player" {
                What::Player
            } else {
                What::Home
            }
        }
        "settings-top-on" | "settings-top-own" => {
            st.cfg.bar.status_bar = true;
            st.cfg.status.bring(smooth_core::signs::Sign::Cpu, Some(smooth_core::signs::RIGHT));
            if name == "settings-top-own" {
                (st.cfg.status.own_glass, st.cfg.status.isles) = (true, Isles::Parts);
            }
            What::Settings(Page::Top)
        }
        "settings-keys-new" => {
            st.cfg.choose_chord(Does::Start, Chord::parse("alt+space"));
            st.cfg.choose_chord(Does::Tray, None);
            st.keys = Choosing { asks: Some(Does::Quick), held: Held { win: true, alt: true, ..Held::default() }, said: Some((Does::Quick, tr("Taken by “{}”").replace("{}", tr("Notes")))) };
            What::Settings(Page::Keys)
        }
        "calendar" => What::Calendar,
        "month" => {
            (st.month, st.tab) = (true, Tab::Todo);
            What::Home
        }
        "calendar-day" => {
            st.day = st.today().add(1);
            What::Calendar
        }
        "notes" | "notes-many" | "notes-open" => {
            st.tab = Tab::Notes;
            if name != "notes" {
                let first = st.notes[0].clone();
                st.notes.extend([(3, "Ola Nowak", "The photos are in the shared folder now"), (4, "Newsletter", "Five walks for a rainy weekend")].map(|(id, title, body)| os::notify::Note {
                    id,
                    title: title.into(),
                    body: body.into(),
                    at: first.at - 900 * id as i64,
                    ..first.clone()
                }));
            }
            if name == "notes-open" {
                st.unfolded = st.note_rows()[0].group.clone();
            }
            What::Home
        }
        "start" => What::Start,
        "start-small" => {
            st.cfg.search.start_size = StartSize::Small;
            What::Start
        }
        "start-large" => {
            (st.cfg.search.start_size, st.cfg.search.pinned) = (StartSize::Large, false);
            // The one Windows shows for somebody without a picture.
            st.user_picture = Some(r"C:\ProgramData\Microsoft\User Account Pictures\user-192.png".into());
            What::Start
        }
        "start-list" => {
            (st.cfg.search.apps_as, st.cfg.search.folders, st.cfg.search.recent) = (AppsAs::List, true, false);
            for i in [2, 3, 4] {
                st.apps[i].folder = "Accessories".into();
            }
            st.open_folders.insert("Accessories".into());
            What::Start
        }
        "start-folders" | "start-folder" | "start-rename" => {
            use smooth_core::start::Tile;
            let mut pins = st.start_pins();
            let app = |i: usize| Tile::App(st.taskbar_pins[i].clone());
            pins.group(&app(2), &app(1), tr("Apps"));
            pins.group(&app(3), &Tile::Folder(1), tr("Apps"));
            st.cfg.bar.start_pins = Some(pins);
            if name != "start-folders" {
                st.start_folder = Some(1);
            }
            if name == "start-rename" {
                let mut field = TextBox::new(tr("Apps"));
                field.select_all();
                st.field = Some(Field::FolderName);
                st.drafts.insert(Field::FolderName, field);
            }
            What::Start
        }
        "start-new-folder" | "start-insert" => {
            use smooth_core::start::{Drag, Tile, Zone};
            let mut d = Drag::new(&st.start_pins(), None, &Tile::App(st.taskbar_pins[3].clone()))?;
            d.aim(Some(if name == "start-new-folder" { Zone::Over(1) } else { Zone::Between(1) }), false);
            d.arm();
            st.pin_drag = Some(d);
            What::Start
        }
        "start-choose" => {
            st.start = Shows::Choose;
            What::Start
        }
        "search" | "search-units" | "search-time" | "search-settings" => {
            let q = match name {
                "search-units" => "5 mi en km",
                "search-time" => "3 h 20 en minutes",
                "search-settings" => tr("Status bar"),
                _ => "no",
            };
            st.drafts.insert(Field::Search, TextBox::new(q));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, q);
            st.selected = if name == "search" { st.selected } else { 0 };
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "stuck" | "updated" | "outdated" | "offline" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                "offline" => st.update = Update { stage: Stage::Failed(tr("GitHub does not answer").into()), ..Default::default() },
                _ => {}
            }
            What::Update(if matches!(name, "update" | "updating" | "stuck") { Which::Newest } else { Which::Own })
        }
        "clips" | "clips-large" | "clips-picture" | "clips-pictures" | "clips-search" | "clips-empty" | "clips-written" | "shot" | "shot-written" | "pill-shot" | "pill-shot-written" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            if name.ends_with("written") {
                st.drafts.insert(Field::Clips, TextBox::new("tide"));
                for i in st.stash.items.iter_mut().filter(|i| i.shot()) {
                    i.written = Some("Harbour office\nOpening hours\n\nThe tide table hangs at the desk, next to the blue folder".into());
                }
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = if name == "clips-written" { 1 } else { st.newest() };
            st.peek = name.ends_with("large");
            if name.ends_with("picture") {
                st.selected = st.clips.iter().position(|c| st.stash.get(*c).is_some_and(|i| i.shot())).unwrap_or(0);
            }
            match name {
                "shot" | "shot-written" => What::Shot,
                "pill-shot" | "pill-shot-written" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Status)
                }
                _ => What::Clips,
            }
        }
        "desk" | "desk-run" | "desk-space" | "desk-delete" | "desk-new" | "desk-none" | "home-desk" | "pill-desk" | "pill-offer" => {
            (st.track, st.code) = (None, None);
            desks(st);
            let last = &st.desks.kept.past[0];
            let about = format!("{} · {}", views::desk::when(st, last.at), views::desk::windows(last.seats.len()));
            let d = &mut st.desks;
            match name {
                "desk-space" | "desk-delete" => (d.shelf, d.asks) = (Shelf::Space(2), name == "desk-delete"),
                "desk-new" => {
                    d.shelf = Shelf::New(3);
                    d.without.insert(1);
                    st.field = Some(Field::Space);
                }
                "desk-none" => d.kept = Default::default(),
                "desk-run" | "pill-desk" => {
                    let desk = d.kept.past[0].clone();
                    let mut resume = Resume::new(desk.seats.iter().map(|s| (s.clone(), false)).collect(), desk.screens.clone());
                    let come = |s: &Seat| Open { hwnd: s.place[0] as isize + 1, app: s.app.clone(), title: s.title.clone(), place: s.place, ..Default::default() };
                    resume.step(0, &desk.seats[2..5].iter().map(come).collect::<Vec<_>>(), &desk.screens);
                    d.run = Some(Reopening { resume, of: (0..desk.seats.len()).collect(), shelf: Shelf::Past(0), since: Instant::now(), stopped: false });
                }
                "pill-offer" => {
                    let note = os::notify::Note {
                        id: 0,
                        app: smooth_core::APP.into(),
                        aumid: String::new(),
                        title: tr("Pick up where you left off?").into(),
                        body: about,
                        source: None,
                        ..st.notes[0].clone()
                    };
                    st.toast = Some(Toast { note, stay: Stay::new(None), to: To::Desk });
                }
                _ => {}
            }
            match name.split_once('-') {
                Some(("home", _)) => What::Home,
                Some(("pill", _)) => What::Island(Island::Status),
                _ => What::Desk,
            }
        }
        "tiles" | "tiles-on" | "tiles-wide" | "tiles-none" | "pill-tiles" => {
            (st.track, st.code) = (None, None);
            tiles(st, name);
            if name == "pill-tiles" {
                let note = os::notify::Note {
                    id: 0,
                    app: smooth_core::APP.into(),
                    aumid: String::new(),
                    title: tr("Windows are arranged").into(),
                    body: format!("{} · {}", views::tiles::name(Layout::Main), views::desk::windows(4)),
                    source: None,
                    ..st.notes[0].clone()
                };
                st.toast = Some(Toast { note, stay: Stay::new(None), to: To::Tiles });
                What::Island(Island::Status)
            } else {
                What::Tiles
            }
        }
        "home-todo" | "todo-write" | "todo-day" | "todo-find" | "pill-todo" | "pill-due" | "pill-dues" | "menu-todo" | "menu-repeat" => {
            (st.track, st.code) = (None, None);
            todos(st);
            let calls = st.calling()[0];
            let (title, about) = (st.todos[calls].text.clone(), views::todo::about(st, &st.todos[calls]));
            match name {
                "home-todo" => What::Home,
                "todo-write" => {
                    st.drafts.insert(Field::Todo, TextBox::new("Pay the rent on the 5th at 9:00 every month"));
                    st.field = Some(Field::Todo);
                    What::Home
                }
                "todo-day" => {
                    st.day = st.day.add(1);
                    What::Home
                }
                "todo-find" => {
                    let text = "remind me to call Sam tomorrow at 9:00";
                    st.drafts.insert(Field::Search, TextBox::new(text));
                    st.field = Some(Field::Search);
                    st.results = crate::search::results(st, text);
                    st.selected = 0;
                    What::Start
                }
                "pill-due" => {
                    let note = os::notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title, body: about, source: None, ..st.notes[0].clone() };
                    st.toast = Some(Toast { note, stay: Stay::new(None), to: To::Todo(Some(calls)) });
                    What::Island(Island::Status)
                }
                "pill-dues" => {
                    st.todos[calls + 1].put_off(st.now);
                    What::Island(Island::Status)
                }
                "pill-todo" => What::Island(Island::Status),
                "menu-todo" => What::Menu(Menu::Todo(calls)),
                _ => What::Menu(Menu::Repeat(calls)),
            }
        }
        "memos" | "memos-new" | "memos-find" | "memos-name" | "memos-empty" | "home-memos" | "memos-start" | "memos-ask" | "menu-books" | "menu-memo" | "menu-memo-to" => {
            memos(st);
            st.field = Some(Field::Memo);
            let open = st.memos.open.as_ref().map(|o| o.path.clone())?;
            let mut asked = |text: &str| {
                st.drafts.insert(Field::Search, TextBox::new(text));
                st.field = Some(Field::Search);
                st.results = crate::search::results(st, text);
                st.selected = 0;
            };
            match name {
                "home-memos" => What::Home,
                "memos-start" | "memos-ask" => {
                    asked(if name == "memos-ask" { "note: the code of the bicycle lock is 4711" } else { "pack" });
                    What::Start
                }
                "menu-books" => {
                    st.memos.book = Some("House".into());
                    What::Menu(Menu::Books)
                }
                "menu-memo" => What::Menu(Menu::Memo(open)),
                "menu-memo-to" => What::Menu(Menu::MemoTo(open)),
                _ => {
                    match name {
                        "memos-new" => (st.memos.open, st.memos.pad) = (None, Pad::new("")),
                        "memos-find" => {
                            st.drafts.insert(Field::Memos, TextBox::new("paint"));
                            st.field = Some(Field::Memos);
                            st.memos.list = memo::find(&st.memos.all, None, "paint");
                        }
                        "memos-name" => {
                            st.memos.naming = Some(Naming::New(None));
                            st.field = Some(Field::Book);
                        }
                        "memos-empty" => st.memos = Memos::default(),
                        _ => {}
                    }
                    What::Memos
                }
            }
        }
        "pill-volume-app" | "pill-volume-none" => {
            (st.track, st.code) = (None, None);
            st.volume_until = Some(Instant::now() + Duration::from_secs(60));
            st.volume_of = Some(os::audio::Heard { id: st.apps[2].id.clone(), volume: (name == "pill-volume-app").then_some(0.42) });
            What::Island(Island::Status)
        }
        "downloads"
        | "downloads-over"
        | "downloads-empty"
        | "home-downloads"
        | "menu-download"
        | "pill-download"
        | "pill-downloads"
        | "pill-download-music"
        | "pill-download-timer"
        | "pill-came"
        | "pill-cames" => {
            downloads(st);
            st.code = None;
            if !matches!(name, "home-downloads" | "pill-download-music") {
                st.track = None;
            }
            let d = &mut st.downloads;
            let path = d.got[0].path.clone();
            let soon = Instant::now() + Duration::from_secs(60);
            match name {
                "downloads-over" => d.going.clear(),
                "downloads-empty" => *d = Downloads::default(),
                "downloads" | "pill-downloads" => {}
                _ => d.going.truncate(1),
            }
            match name {
                "pill-download" | "pill-downloads" => d.fresh = Some(soon),
                "pill-download-timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                "pill-came" | "pill-cames" => {
                    let one = name == "pill-came";
                    let base = |g: &Got| smooth_core::downloads::base(&g.path).to_string();
                    let all: Vec<_> = d.got.iter().take(if one { 1 } else { 3 }).collect();
                    let (title, body) = if one {
                        (base(all[0]), format!("{} · {}", tr("Downloaded"), bytes(all[0].size)))
                    } else {
                        (smooth_core::i18n::plural(3, "file has come", "files have come"), all.iter().map(|g| base(g)).collect::<Vec<_>>().join(", "))
                    };
                    let to = To::Downloads(all.iter().map(|g| g.path.clone()).collect());
                    let note = os::notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title, body, source: None, ..st.notes[0].clone() };
                    st.toast = Some(Toast { note, stay: Stay::new(None), to });
                }
                _ => {}
            }
            match name.split_once('-') {
                Some(("home", _)) => What::Home,
                Some(("pill", _)) => What::Island(Island::Status),
                Some(("menu", _)) => What::Menu(Menu::Download(path)),
                _ => What::Downloads,
            }
        }
        "mail"
        | "mail-one"
        | "mail-list"
        | "mail-wait"
        | "mail-trouble"
        | "mail-empty"
        | "mail-shut"
        | "mail-none"
        | "bar-mail"
        | "bar-mail-read"
        | "pill-mail"
        | "pill-mails"
        | "menu-mail"
        | "menu-mailboxes"
        | "settings-mail"
        | "settings-mail-new"
        | "settings-mail-refused" => {
            mails(st);
            (st.track, st.code) = (None, None);
            let m = &mut st.mail;
            let some: Vec<LetterAt> = m.list.iter().take(if name == "pill-mail" { 1 } else { 3 }).cloned().collect();
            match name {
                "mail-one" | "mail-list" => m.boxes.truncate(1),
                "mail-wait" => m.open.as_mut()?.text = None,
                "mail-trouble" => m.open.as_mut()?.text = Some(Err(Trouble::Not(String::new()))),
                "mail-empty" => m.boxes.iter_mut().for_each(|b| b.letters.clear()),
                "mail-shut" => m.boxes[1].way = Some(Err(Trouble::Refused("Invalid credentials".into()))),
                "mail-none" => *m = Mail::default(),
                "bar-mail-read" => m.boxes.iter_mut().flat_map(|b| &mut b.letters).for_each(|l| l.seen = true),
                "settings-mail-new" => {
                    st.drafts.insert(Field::MailAddress, TextBox::new("ada@gmail.com"));
                    st.drafts.insert(Field::MailServer, TextBox::new("imap.gmail.com"));
                    st.drafts.insert(Field::MailKey, TextBox::new("abcdefghijklmnop"));
                    m.form.service = smooth_core::mail::service("ada@gmail.com");
                    m.boxes.clear();
                }
                "settings-mail-refused" => {
                    st.drafts.insert(Field::MailAddress, TextBox::new("ada@example.net"));
                    st.drafts.insert(Field::MailServer, TextBox::new("imap.example.net"));
                    m.form.trouble = Some(Trouble::Refused("Invalid credentials".into()));
                    m.boxes[1].way = Some(Err(Trouble::NoKey));
                }
                _ => {}
            }
            if matches!(name, "mail-list" | "mail-empty" | "mail-shut") {
                m.open = None;
            }
            m.list = m.listed();
            if name.starts_with("pill") {
                let all: Vec<_> = some.iter().filter_map(|at| m.get(at)).collect();
                let (title, body) = match all[..] {
                    [l] => (l.from.clone(), l.subject.clone()),
                    _ => (smooth_core::i18n::plural(3, "new mail", "new mails"), all.iter().map(|l| l.from.as_str()).collect::<Vec<_>>().join(", ")),
                };
                let note = os::notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title, body, source: None, ..st.notes[0].clone() };
                st.toast = Some(Toast { note, stay: Stay::new(None), to: To::Mail(some.clone()) });
            }
            match name.split_once('-') {
                Some(("bar", _)) => {
                    alone(st, Island::Mail);
                    return Some(vec![]);
                }
                Some(("pill", _)) => What::Island(Island::Status),
                Some(("menu", "mail")) => What::Menu(Menu::Letter(some[1].clone())),
                Some(("menu", _)) => What::Menu(Menu::Mailboxes),
                Some(("settings", _)) => What::Settings(Page::Mail),
                _ => What::Mail,
            }
        }
        "phone"
        | "phone-note"
        | "phone-text"
        | "phone-group"
        | "phone-new"
        | "phone-wait"
        | "phone-late"
        | "phone-away"
        | "phone-none"
        | "phone-silent"
        | "phone-apple"
        | "bar-phone"
        | "bar-phone-quiet"
        | "bar-phone-charges"
        | "pill-phone"
        | "pill-link"
        | "pill-missed"
        | "pill-call"
        | "pill-hushed"
        | "menu-phone"
        | "menu-phones"
        | "settings-phone"
        | "settings-phone-off"
        | "settings-phone-new"
        | "settings-phone-silent"
        | "settings-phone-pair" => {
            phones(st);
            (st.track, st.code) = (None, None);
            let p = &mut st.phone;
            let on = |t: Thread| Some(Talk::Thread(t.id));
            let some = p.all[0].notes[0].clone();
            match name {
                "phone-note" => p.open = Some(Talk::Note(some.id.clone())),
                "phone-text" | "phone-group" | "phone-new" => {
                    p.tab = PhoneTab::Texts;
                    p.open = match name {
                        "phone-text" => on(p.all[0].threads.0[0].clone()),
                        "phone-group" => on(p.all[0].threads.0[2].clone()),
                        _ => Some(Talk::Thread(p.all[0].threads.begin(vec!["0639980488".into()]))),
                    };
                }
                "phone-wait" | "phone-late" => {
                    p.tab = PhoneTab::Texts;
                    let x = &mut p.all[0];
                    (x.threads, x.told) = (Default::default(), false);
                    x.asked = Instant::now().checked_sub(if name == "phone-late" { crate::phones::ANSWER } else { Duration::ZERO });
                }
                "phone-away" => (p.near[0].here, p.moving) = (false, vec![]),
                "phone-none" | "settings-phone-new" => *p = Phones::default(),
                "phone-silent" | "phone-apple" | "settings-phone-silent" => {
                    let x = &mut p.all[0];
                    x.notes.clear();
                    (x.mute, x.begged) = (name == "phone-apple", Some((crate::phones::BEGS + 1, Instant::now())));
                }
                "bar-phone-quiet" => p.all[0].notes.clear(),
                "bar-phone-charges" => p.all[0].battery = Some(Battery { percent: 41, charging: true }),
                "pill-call" | "pill-hushed" => {
                    let call = Call { stage: Ringing::Rings, name: "Mira Santos".into(), number: "+33639980417".into() };
                    p.rings = Some(Rings { phone: ADA.into(), call, hushed: name == "pill-hushed", until: Instant::now() + Duration::from_secs(60) });
                }
                "settings-phone-pair" => p.near.push(near("a_stranger", "Work tablet", Pairing::Asks("4F09C2D1".into()))),
                "settings-phone" => p.near.push(near("a_stranger", "Work tablet", Pairing::None)),
                _ => {}
            }
            st.cfg.phone.on = name != "settings-phone-off";
            if name == "settings-phone-off" {
                st.phone = Phones::default();
            }
            let told =
                |title: &str, body: &str, app: &str| os::notify::Note { id: 0, app: app.into(), aumid: String::new(), title: title.into(), body: body.into(), source: None, ..st.notes[0].clone() };
            let link = "https://parcels.example.org/4711";
            let toast = match name {
                "pill-phone" => Some((told(&some.title, &some.body, &some.app), To::Phone(ADA.into(), Some(some.id)))),
                "pill-missed" => Some((told("Mira Santos", tr("Missed call"), "Ada's phone"), To::Phone(ADA.into(), None))),
                "pill-link" => Some((told(&tr("From {}").replace("{}", "Ada's phone"), link, "Ada's phone"), To::Handed(link.into()))),
                _ => None,
            };
            if let Some((note, to)) = toast {
                st.toast = Some(Toast { note, stay: Stay::new(None), to });
            }
            match name.split_once('-') {
                Some(("bar", _)) => {
                    alone(st, Island::Phone);
                    return Some(vec![]);
                }
                Some(("pill", _)) => What::Island(Island::Status),
                Some(("menu", "phone")) => What::Menu(Menu::Talk(Talk::Note(st.phone.all[0].notes[0].id.clone()))),
                Some(("menu", _)) => {
                    st.phone.near.push(near("another", "Kitchen tablet", Pairing::Done));
                    st.phone.all.push(Phone { id: "another".into(), ..Default::default() });
                    What::Menu(Menu::Phones)
                }
                Some(("settings", _)) => What::Settings(Page::Phone),
                _ => What::Phone,
            }
        }
        "discord"
        | "discord-muted"
        | "discord-many"
        | "discord-friends"
        | "discord-refused"
        | "discord-none"
        | "discord-away"
        | "discord-asks"
        | "discord-off"
        | "discord-mic"
        | "discord-ears"
        | "discord-window"
        | "discord-window-muted"
        | "discord-window-old"
        | "discord-window-lost"
        | "discord-window-none"
        | "bar-discord"
        | "bar-discord-muted"
        | "bar-discord-alone"
        | "bar-discord-window"
        | "settings-discord"
        | "settings-discord-new"
        | "settings-discord-secret" => {
            call(st);
            let d = &mut st.discord;
            let room = d.now.room.as_mut().unwrap();
            match name {
                "discord-muted" | "bar-discord-muted" => {
                    (d.now.voice.mute, room.people[0].mute, room.people[0].talks) = (true, true, false);
                }
                "discord-many" => {
                    for i in 0..120 {
                        room.people.push(Person { id: i.to_string(), name: format!("Guest {i}"), ..Default::default() });
                    }
                }
                "discord-friends" | "bar-discord-alone" => {
                    (room.name, room.server) = (String::new(), None);
                    room.people.truncate(if name == "discord-friends" { 3 } else { 1 });
                }
                "discord-refused" => d.not = Some("Voice settings are locked by another application".into()),
                "discord-none" => d.now.room = None,
                "discord-away" => d.now = Default::default(),
                "discord-asks" => d.now.way = Door::Asks,
                "settings-discord-secret" => d.now.way = Door::No(No::Private),
                _ => {}
            }
            if matches!(name, "discord-off" | "discord-window-none" | "settings-discord-new") {
                (st.cfg.discord.app, d.now) = (String::new(), Default::default());
                st.cfg.discord.window = name != "discord-off";
            } else if name.contains("-window") {
                st.cfg.discord.app.clear();
                let mute = name == "discord-window-muted";
                let room = Room { name: "Pier".into(), linked: true, began: true, ..Default::default() };
                d.now = Now { way: Door::Window(0), voice: Voice { mute, ..Default::default() }, room: Some(room), old: name == "discord-window-old", ..Default::default() };
                d.not = (name == "discord-window-lost").then(|| tr("Open Discord and try again").into());
            }
            match name.split_once('-') {
                Some(("bar", _)) => {
                    alone(st, Island::Discord);
                    return Some(vec![]);
                }
                Some(("settings", _)) => {
                    st.cfg.bar.bring(Island::Discord);
                    What::Settings(Page::Discord)
                }
                Some((_, "mic")) => What::Discord(Pane::Mic),
                Some((_, "ears")) => What::Discord(Pane::Ears),
                _ => What::Discord(Pane::Call),
            }
        }
        "find" => {
            st.drafts.insert(Field::Find, TextBox::new("wi"));
            st.field = Some(Field::Find);
            What::Settings(Page::General)
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" | "switcher-many" | "switcher-icons" | "switcher-icons-many" | "switcher-list" | "switcher-list-many" => {
            st.cfg.general.alt_tab_shows = match name {
                "switcher-icons" | "switcher-icons-many" => AltTab::Icons,
                "switcher-list" | "switcher-list-many" => AltTab::List,
                _ => AltTab::Pictures,
            };
            if name.ends_with("-many") {
                for i in 0..23 {
                    let w = st.wins[i % st.switch.len()].clone();
                    let hwnd = 500 + i as isize;
                    st.owner.insert(hwnd, w.aumid.clone());
                    st.wins.push(os::wins::Win { hwnd, ..w });
                }
                st.switch = st.wins.iter().map(|w| w.hwnd).collect();
            }
            st.pointed = st.switch.get(st.selected).copied();
            What::Switcher
        }
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "quick-drives" => {
            let disk = |letter, label: &str, free: u64| os::stats::Disk { letter, label: label.into(), free: free << 30, total: 256 << 30, busy: 0.0 };
            st.drives = vec![os::drives::Drive { number: 2, disks: vec![disk('E', "Holiday", 28)] }, os::drives::Drive { number: 3, disks: vec![disk('F', "Backup", 81), disk('G', "Photos", 40)] }];
            st.ejecting = vec![3];
            What::Quick(Quick::Main)
        }
        "quick-all" => {
            st.cfg.quick.tiles = smooth_core::config::Tile::ALL.to_vec();
            st.cfg.quick.percent = true;
            What::Quick(Quick::Main)
        }
        "tray-quick" | "tray-pins" | "tray-bar" | "tray-arrow" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    for i in [Island::Wallpaper, Island::Github, Island::Ai] {
                        st.cfg.bar.put(i, None);
                    }
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-arrow" => {
                    st.cfg.bar.tray_arrow = true;
                    What::Widget(Island::Tray)
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        "wifi-password" => {
            st.drafts.insert(Field::WifiPassword, TextBox::new("correct horse battery"));
            (st.field, st.wifi_show) = (Some(Field::WifiPassword), true);
            What::Quick(Quick::Wifi)
        }
        "wifi-forget" => {
            st.net.networks[1].known = true;
            (st.wifi_ask, st.wifi_open, st.wifi_forget) = (None, Some("Lighthouse".into()), Some("Harbour Guest".into()));
            What::Quick(Quick::Wifi)
        }
        "wifi-joining" => {
            (st.wifi_ask, st.wifi_open, st.net.joining) = (None, Some("Lighthouse".into()), Some("Library".into()));
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "bluetooth-asked" => {
            st.net.asked = [(1, false, false), (2, true, false), (3, true, true)].map(|(n, connect, failed)| os::net::Asked { device: n, connect, failed }).into();
            What::Quick(Quick::Bluetooth)
        }
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" | "sound-empty" => {
            if name == "sound-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Sound)
        }
        "vpn" | "vpn-asked" => {
            st.net.dialing = (name == "vpn-asked").then(|| ("Home".into(), true));
            What::Quick(Quick::Vpn)
        }
        "vpn-none" => {
            st.net.vpns.clear();
            What::Quick(Quick::Vpn)
        }
        "player-lyrics" => {
            sing(st);
            st.tab = Tab::Lyrics;
            What::Player
        }
        "lyrics" => {
            sing(st);
            st.tab = Tab::Lyrics;
            What::Home
        }
        "power" => What::Quick(Quick::Power),
        "claude" | "claude-done" | "claude-quiet" | "bar-claude" | "bar-claude-done" | "bar-claude-quiet" | "bar-claude-rings" | "pill-claude" => {
            let utc = os::util::now();
            let job = |folder: &str, phase, ago| Job { id: folder.into(), folder: format!(r"C:\work\{folder}"), phase, since: utc - ago, ..Default::default() };
            let said = os::notify::Note {
                app: "Claude".into(),
                aumid: String::new(),
                title: "Release notes".into(),
                body: "The draft is ready for you to read".into(),
                at: utc - 240,
                face: None,
                id: 0,
                click: None,
                source: None,
                tray: None,
                asks: false,
            };
            let (jobs, said) = match name.rsplit_once('-') {
                Some((_, "done")) => (vec![], vec![said]),
                Some((_, "quiet")) => (vec![job("tide-table", Phase::Working, 700)], vec![]),
                _ => (vec![job("harbour", Phase::Approval, 130), job("tide-table", Phase::Working, 700)], vec![said]),
            };
            (st.claude.jobs, st.claude.said) = (Some(jobs), said);
            st.accounts.truncate(1);
            (st.cfg.ai.count, st.cfg.ai.detail) = (Count::Used, if name.ends_with("rings") { Detail::Rings } else { Detail::Numbers });
            (st.track, st.code) = (None, None);
            if name == "pill-claude" {
                let note = os::notify::Note {
                    id: 0,
                    app: "Claude Code".into(),
                    aumid: String::new(),
                    title: "harbour".into(),
                    body: crate::views::bar::doing(Phase::Approval).into(),
                    source: None,
                    ..st.notes[0].clone()
                };
                st.toast = Some(Toast { note, stay: Stay::new(None), to: To::Job("harbour".into()) });
                return Some(vec![What::Island(Island::Status)]);
            }
            if name.starts_with("bar") {
                st.cfg.bar.put(Island::Wallpaper, None);
                st.cfg.bar.put(Island::Github, None);
                return Some(vec![]);
            }
            What::Widget(Island::Ai)
        }
        "weather" | "weather-day" => {
            st.forecast = if name == "weather" { 0 } else { 2 };
            What::Weather
        }
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-recent" => {
            let files = [r"C:\Work\Garden.txt", r"C:\One\Letter.txt", r"C:\Two\Letter.txt"].map(String::from).to_vec();
            st.jumps = vec![smooth_core::jumps::Group { title: tr("Recent").into(), jumps: smooth_core::jumps::documents(files) }];
            What::Menu(Menu::App("Notes".into()))
        }
        "settings-town" => {
            st.cfg.weather.town = None;
            What::Settings(Page::Feeds)
        }
        "menu-sender" => What::Menu(Menu::Sender("Notes".into(), true)),
        "menu-tray" => {
            (st.in_tray, st.cfg.bar.by_tray) = (true, vec!["Notes".into()]);
            What::Menu(Menu::App("Notes".into()))
        }
        "menu-limits" => What::Menu(Menu::Limits),
        "menu-engine" => What::Menu(Menu::Engine),
        "settings-engine" => {
            (st.cfg.search.engine, st.cfg.search.apps_as) = (Engine::Own, AppsAs::List);
            What::Settings(Page::Search)
        }
        "menu-system" => What::Menu(Menu::System),
        "menu-letters" => What::Menu(Menu::Letters),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-language" => What::Menu(Menu::Language),
        "menu-calendar" => What::Menu(Menu::Calendar),
        "menu-calendars" => What::Menu(Menu::SecondCalendar),
        "menu-fonts" => What::Menu(Menu::Fonts),
        "menu-screens" => What::Menu(Menu::Screens),
        "menu-power" => What::Menu(Menu::Power),
        "menu-bar" => What::Menu(Menu::Bar),
        "menu-piece" => What::Menu(Menu::Piece(Some(smooth_core::config::Piece::Sound))),
        "menu-date" => What::Menu(Menu::Date),
        "menu-keyboard" => What::Menu(Menu::Keyboard),
        "menu-drive" => What::Menu(Menu::Drive),
        "menu-adapter" => What::Menu(Menu::Adapter),
        "menu-card" => What::Menu(Menu::Card),
        "menu-bin" => What::Menu(Menu::RecycleBin),
        "menu-rest" => What::Menu(Menu::AtRest),
        "menu-desktops" => What::Menu(Menu::Desktops),
        "menu-program" => What::Menu(Menu::Program(st.top.get(1)?.clone())),
        "menu-end" => What::Menu(Menu::End(st.top.get(1)?.clone())),
        "menu-reset" => What::Menu(Menu::Reset(Page::Look)),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "tip-status" => What::Tip(views::pieces::status(st).join(" · ")),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", "found")) => {
                st.drafts.insert(
                    Field::Find,
                    TextBox::new(match smooth_core::i18n::tag() {
                        "fr-FR" => "barre",
                        _ => "bar",
                    }),
                );
                What::Settings(Page::General)
            }
            Some(("settings", "hidden")) => {
                st.cfg.bar.hide = Hide::Always;
                What::Settings(Page::Bar)
            }
            Some(("settings", "pill")) => {
                (st.cfg.pill.at_rest, st.cfg.pill.words) = (AtRest::Words, "Back at two".into());
                st.bright = Some(70);
                let player = |key, app: &str| os::media::Player { key, app: app.into(), playing: true, can_play_pause: true, can_prev: true, can_next: true };
                st.players = vec![player(1, "MSEdge"), player(2, "Spotify.exe")];
                st.cfg.pill.quiet = vec!["MSEdge".into()];
                st.drafts.insert(Field::Words, TextBox::new("Back at two"));
                st.drafts.insert(Field::Find, TextBox::new(views::settings::island_name(Island::Status)));
                What::Settings(Page::Date)
            }
            Some(("settings", p)) => {
                st.tiles.screens = vec![("upper".into(), [2560, 1440]), ("lower".into(), [2560, 720])];
                st.tiles.keep(Shared { key: "upper".into(), on: true, ..Default::default() });
                // `settings-bar-screen`: for one screen alone.
                let one = p.strip_suffix("-screen");
                st.only = one.map(|_| st.displays[1].key.clone());
                What::Settings(page(one.unwrap_or(p))?)
            }
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("island", i)) => What::Island(island(i)?),
            Some(("pill", mode)) => {
                if !mode.starts_with("music") {
                    st.track = None;
                }
                if mode.starts_with("agent") {
                    // An event that soon begins comes first.
                    st.events.clear();
                    st.own.clear();
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "over" => st.toast = Some(over(st)),
                    "soon" => {
                        let note = os::notify::Note { title: "Design review".into(), body: format!("{}  Small room", st.clock(990)), ..over(st).note };
                        st.toast = Some(Toast { note, stay: Stay::new(None), to: To::Event(Some("https://meet.jit.si/a".into())) });
                    }
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), stay: Stay::new(None), to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "agent-copilot" => st.agents = Some(vec![Agent { by: Maker::Copilot, ..agent("Dark theme for the settings", Phase::Approval) }]),
                    "code" => {}
                    "music-line" => st.cfg.pill.progress = true,
                    "music-lyrics" => sing(st),
                    "music-keys" => st.reach = Some(Reach { monitor: 1, width: 0.0, hold: false }),
                    "music-long" => {
                        st.track.as_mut()?.title = "Northern Lights over the Old Harbour".into();
                        st.reach = Some(Reach { monitor: 1, width: 0.0, hold: false });
                    }
                    "music-short" => {
                        st.events.clear();
                        st.own.clear();
                        st.agents = None;
                        let t = st.track.as_mut()?;
                        (t.title, t.artist, t.playing, t.can_prev) = ("Lights".into(), "Quiet".into(), false, false);
                        st.reach = Some(Reach { monitor: 1, width: 0.0, hold: true });
                    }
                    "volume" => st.volume_until = Some(soon),
                    "louder" => {
                        st.volume_until = Some(soon);
                        st.volume_of = st.tasks.iter().find(|t| !t.windows.is_empty()).map(|t| os::audio::Heard { id: t.id.clone(), volume: Some(0.4) });
                    }
                    "keyboard" => st.keyboard_until = Some(soon),
                    "caps" => st.hint = Some(Hint { glyph: g::KEYBOARD, what: "Caps Lock".into(), how: tr("On"), until: soon }),
                    "output" => st.hint = Some(Hint { glyph: g::HEADPHONES, what: "Headphones (WH-900)".into(), how: "", until: soon }),
                    "light" => st.light = Some((0.7, soon)),
                    "greeting" | "words" => {
                        quiet(st);
                        st.cfg.pill.words = "Back at two".into();
                        st.cfg.pill.at_rest = if mode == "words" { AtRest::Words } else { AtRest::Greeting };
                    }
                    "stopwatch" => st.timer = Some(Timer::up(Duration::from_secs(754))),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                (st.cfg.alerts.agents, st.cfg.alerts.copilot) = (Agents::All, Agents::All);
                if mode != "code" {
                    st.code = None;
                }
                if mode == "call" {
                    (st.events[0].start, st.events[0].link) = (st.now + 240, Some("https://meet.jit.si/a".into()));
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Status)
            }
            _ => return None,
        },
    }])
}

/// Four windows on a screen, and two more that keep out of it.
fn tiles(st: &mut State, name: &str) {
    let wide = name == "tiles-wide";
    let (upper, lower) = ([0, 0, 2560, 1440], [0, 1440, 2560, 720]);
    let screen = if wide { lower } else { upper };
    let area = [screen[0], screen[1], screen[2], screen[3] - 66];
    let plan = if wide { Layout::Columns } else { Layout::Main };
    let app = |name: &str| st.apps.iter().find(|a| a.name == name).map_or(name.to_string(), |a| a.id.clone());
    let all = [("Microsoft Edge", "Tide table, second pier"), ("Notes", "Packing list"), ("Terminal", "cargo build"), ("Explorer", "Harbour")];
    let all = if name == "tiles-none" { &all[..0] } else { &all[..] };
    let places = smooth_core::tiles::places(plan, area, 8, 0.55, [1, 1], &vec![[0; 2]; all.len()]);
    let mut apps: Vec<(String, usize, Part)> = all.iter().map(|a| (app(a.0), 1, Part::Takes)).collect();
    if !apps.is_empty() {
        apps.extend([(app("Paint"), 1, Part::Free), (app("Calculator"), 1, Part::Fixed)]);
    }
    let wins: Vec<os::wins::Win> = (501..).zip(all).map(|(hwnd, a)| os::wins::Win { hwnd, title: a.1.into(), aumid: app(a.0), exe: String::new(), pid: 1, minimized: false, monitor: 1 }).collect();
    st.owner.extend(wins.iter().map(|w| (w.hwnd, w.aumid.clone())));
    let tiles = wins.iter().map(|w| w.hwnd).zip(places).collect();
    st.wins.extend(wins);
    let of = if wide { vec![(upper, 3), (lower, apps.len())] } else { vec![(upper, apps.len())] };
    st.tiles.floor = Floor { monitor: 1, nth: usize::from(wide), all: of, screen, area, on: matches!(name, "tiles-on" | "tiles-wide"), plan, big: 0.55, tiles, apps };
}

/// Things to be done at some time: one is late, it is time for another, and the rest is still to come.
fn todos(st: &mut State) {
    let day = st.today();
    let bell = |minutes, every| Some(Bell { minutes, every, seen: true, ..Default::default() });
    let todo = |text: &str, d: i64, bell| Todo { text: text.into(), done: false, day: day.add(d), bell };
    let now = smooth_core::date::minutes(st.now);
    st.todos = vec![
        todo("Take the parcel to the post office", -1, bell(Some(17 * 60), None)),
        Todo { bell: Some(Bell { minutes: Some(now), ..Default::default() }), ..todo("Call the garage", 0, None) },
        todo("Send the invoice", 0, None),
        todo("Water the plants", 1, bell(None, Some(Every::new(3, Unit::Day, 0, day)))),
        todo("Take out the bins", 4, bell(Some(20 * 60), Some(Every::new(1, Unit::Week, 0b1000, day)))),
        todo("Rent", 12, bell(Some(9 * 60), Some(Every::new(1, Unit::Month, 0, day)))),
    ];
    st.tab = Tab::Todo;
}

/// A few notes, some of them in notebooks. One of them is open.
fn memos(st: &mut State) {
    let note = |book: &str, hours: u64, text: &str| {
        let at = std::time::SystemTime::now() - Duration::from_secs(hours * 3600);
        let name = [memo::name(text), ".txt".into()].concat();
        Memo { path: [r"C:\Notes", book, &name].iter().collect(), book: book.into(), text: text.into(), at, crlf: true }
    };
    let pack = [
        "Packing for the coast",
        "The train leaves at 8:12, so everything has to stand at the door the evening before.",
        "# Bags",
        "- [x] Tent and pegs",
        "- [x] Rain jackets",
        "- [ ] The small stove, and a full bottle of gas for it",
        "  - [ ] Matches",
        "- [ ] Chargers",
        "# On the way",
        "- Bread and cheese from the market",
        "- Two books",
    ];
    st.memos.all = vec![
        note("Travel", 1, &pack.join("\n")),
        note("House", 5, "Colours for the kitchen\nWalls: warm white, two coats of paint.\nCupboards: the green from the hall."),
        note("", 26, "Ideas for the garden\n- Herbs by the door\n- A bench under the old tree"),
        note("House", 50, "Meter readings\nWater 1482, electricity 20917"),
        note("Work", 75, "Questions for Monday\n- [x] Who writes the minutes?\n- [x] Date of the next review"),
        note("", 200, "Films to watch\nThe one with the lighthouse, and the one Ola talked about."),
    ];
    st.memos.books = ["House", "Travel", "Work"].map(String::from).to_vec();
    st.memos.list = (0..st.memos.all.len()).collect();
    st.memos.open = Some(st.memos.all[0].clone());
    st.memos.pad = Pad::new(&st.memos.all[0].text);
    st.memos.pad.place(pack[..6].join("\n").chars().count(), false);
    st.tab = Tab::Memos;
}

/// Two files on their way, and some that have come.
fn downloads(st: &mut State) {
    let place = |name: &str| format!(r"C:\Users\Ada\Downloads\{name}");
    let load = |name: &str, done: u64, total: u64, speed: u64| Load {
        part: place(name) + ".part",
        path: place(name),
        name: name.into(),
        done: done << 20,
        total: total << 20,
        speed: speed << 20,
        ..Default::default()
    };
    let got = |name: &str, kb: u64, minutes: i64, from: &str| Got { path: place(name), size: kb << 10, at: os::util::now() - minutes * 60, from: from.into() };
    st.downloads.going = vec![load("Harbour at night.mp4", 742, 1187, 9), Load { paused: true, ..load("maps of the coast.zip", 58, 214, 0) }];
    st.downloads.got = vec![
        got("Tide table.pdf", 412, 3, "tides.example.org"),
        got("Second pier.png", 2870, 48, "pictures.example.com"),
        got("Notes setup.exe", 38_100, 190, "notes.example.com"),
        got("Minutes of the meeting.docx", 96, 1500, "mail.example.com"),
        got("Garden plan.svg", 41, 2900, ""),
        got("Walk along the coast.gpx", 730, 6100, "walks.example.org"),
        got("Songs of the harbour.zip", 184_000, 9000, "music.example.org"),
    ];
}

/// Letters in two mailboxes. One of them is open.
fn mails(st: &mut State) {
    let now = os::util::now();
    let letter = |uid, minutes: i64, seen, from: &str, address: &str, subject: &str| Letter {
        uid,
        from: from.into(),
        address: address.into(),
        subject: subject.into(),
        at: now - minutes * 60,
        seen,
        id: format!("<{uid}@example.org>"),
    };
    let inbox = |turn, address: &str, server: &str, letters| {
        let of = MailBox { address: address.into(), server: server.into(), user: String::new() };
        Inbox { of, turn, way: Some(Ok(())), letters, bin: true, archive: true }
    };
    let private = vec![
        letter(31, 4, false, "Ola Nordby", "ola@example.com", "Saturday at the harbour"),
        letter(30, 52, false, "Tide tables", "news@tides.example.org", "High water next week"),
        letter(28, 190, true, "Mira Santos", "mira@example.com", "Photos from the second pier"),
        letter(27, 1300, true, "The garage", "office@garage.example.com", "Your car is ready to be picked up"),
        letter(25, 1750, true, "Jonas Weber", "jonas@example.com", "Re: Who brings the tent?"),
        letter(24, 3100, true, "Town library", "loans@library.example.org", "Two books are due on Friday"),
        letter(22, 6200, true, "Ola Nordby", "ola@example.com", "The recipe you asked for"),
    ];
    let work = vec![
        letter(9, 21, false, "Lena Fischer", "lena@example.net", "Minutes of the meeting"),
        letter(8, 420, true, "Print shop", "orders@print.example.com", "The posters are on their way"),
        letter(6, 2900, true, "Sam Okafor", "sam@example.net", "Questions about the plan"),
    ];
    st.mail.boxes = vec![inbox(1, "ada@example.org", "imap.gmail.com", private), inbox(2, "ada@example.com", "mail.example.com", work)];
    let says = "<p>Hello Ada,</p><p>the weather looks good for Saturday. We meet at nine at the second pier, and the boat leaves at a quarter past.</p>\
        <h3>What you need</h3><ul><li>a warm jacket</li><li>something to eat for noon</li><li>good shoes, the path up to the lighthouse is steep</li></ul>\
        <p>Where to go is <a href='https://maps.example.org/harbour'>on this map</a>. The times of the boat are at <a href='https://boats.example.org/times'>boats.example.org/times</a>.</p>\
        <p>See you then<br>Ola</p><blockquote><p>Shall we go on Saturday or on Sunday?<br>I can bring the tent.</p></blockquote>";
    let file = |name: &str, size| File { name: name.into(), size, ..Default::default() };
    let text = Text { lines: smooth_core::reading::page(says), files: vec![file("Tide table.pdf", 422_000), file("The way there.png", 1_930_000)], cut: false };
    let at = LetterAt { address: "ada@example.org".into(), uid: 31 };
    let mut letter = st.mail.boxes[0].letters[0].clone();
    letter.seen = true;
    st.mail.boxes[0].letters[0].seen = true;
    st.mail.texts.push_back((at.clone(), Rc::new(text)));
    st.mail.open = Some(Reading { text: Some(Ok(st.mail.texts[0].1.clone())), at, letter, again: false });
    st.mail.list = st.mail.listed();
}

/// Far too much of everything, and every name as long as somebody may make it.
pub fn swell(st: &mut State) {
    const MORE: &str = " und das Donaudampfschifffahrtsgesellschaftskapitänsmützenabzeichen of the second harbour behind the pier, seen from the lighthouse";
    fn long(s: &mut String) {
        if !s.is_empty() {
            s.push_str(MORE);
        }
    }
    /// The same ones over and over, until there are `n`.
    fn many<T: Clone>(v: &mut Vec<T>, n: usize, mut each: impl FnMut(usize, &mut T)) {
        if !v.is_empty() {
            *v = v.iter().cycle().take(n.max(v.len())).cloned().collect();
        }
        v.iter_mut().enumerate().for_each(|(i, x)| each(i, x));
    }
    st.cfg.general.name = "Ada Wolfeschlegelsteinhausenbergerdorff".into();
    long(&mut st.user);
    st.apps.iter_mut().for_each(|a| long(&mut a.name));
    many(&mut st.apps, 300, |i, a| a.id = if i < 8 { std::mem::take(&mut a.id) } else { format!("app-{i}") });
    many(&mut st.tasks, 40, |i, t| {
        if i >= 8 {
            t.id = format!("app-{i}");
        }
    });
    many(&mut st.wins, 60, |i, w| {
        w.hwnd = if i < 12 { w.hwnd } else { 1000 + i as isize };
        long(&mut w.title);
    });
    if !st.switch.is_empty() {
        st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    }
    if let Some(t) = &mut st.track {
        [&mut t.title, &mut t.artist].into_iter().for_each(long);
        (t.position, t.duration) = (36_000.0, 90_000.0);
    }
    many(&mut st.sound.devices, 14, |i, d| (d.id, d.name) = (format!("{}{i}", d.id), format!("{}{MORE}", d.name)));
    many(&mut st.sound.sessions, 25, |_, _| {});
    long(&mut st.net.name);
    many(&mut st.net.networks, 40, |i, n| (n.ssid, n.connected) = (format!("{} {i}{MORE}", n.ssid), i == 0));
    many(&mut st.net.devices, 25, |_, d| long(&mut d.name));
    many(&mut st.plans, 9, |i, p| (p.id, p.active) = (i as _, i == 0));
    st.plans.iter_mut().for_each(|p| long(&mut p.name));
    st.stats.disks.iter_mut().for_each(|d| (d.free, d.total) = (12_345 << 30, 98_765 << 30));
    many(&mut st.stats.disks, 12, |i, d| d.letter = (b'C' + i as u8) as char);
    st.stats.disks.iter_mut().for_each(|d| long(&mut d.label));
    (st.stats.cpu, st.stats.down, st.stats.up) = (1.0, 1.24e9, 9.87e8);
    many(&mut st.notes, 80, |i, n| {
        n.id = i as u32 + 1;
        [&mut n.app, &mut n.title, &mut n.body].into_iter().for_each(long);
    });
    if let Some(t) = &mut st.toast {
        [&mut t.note.app, &mut t.note.title, &mut t.note.body].into_iter().for_each(long);
    }
    if let Some(a) = &mut st.agents {
        many(a, 30, |i, a| (a.id, a.title) = (i.to_string(), format!("{}{MORE}", a.title)));
    }
    many(&mut st.events, 40, |_, e| [&mut e.title, &mut e.place].into_iter().for_each(long));
    many(&mut st.own, 12, |_, e| long(&mut e.title));
    many(&mut st.todos, 60, |_, t| long(&mut t.text));
    if let Some(t) = &mut st.cfg.weather.town {
        [&mut t.name, &mut t.region].into_iter().for_each(long);
    }
    many(&mut st.towns, 20, |_, t| [&mut t.name, &mut t.region].into_iter().for_each(long));
    let words = |i: usize| StashKind::Text(format!("{i}{}", MORE.repeat(1 + i % 7)));
    if !st.stash.items.is_empty() {
        (0..200).for_each(|i| drop(st.stash.push(words(i), os::util::now(), None)));
        st.clips = st.stash.find("", st.sort);
    }
    many(&mut st.accounts, 6, |_, a| long(&mut a.name));
    many(&mut st.recent, 30, |_, r| long(&mut r.0));
    many(&mut st.memos.all, 60, |_, m| {
        long(&mut m.book);
        m.text = m.text.replacen('\n', &format!("{MORE}\n"), 1);
    });
    many(&mut st.memos.books, 25, |i, b| *b = format!("{b} {i}{MORE}"));
    st.memos.list = (0..st.memos.all.len()).collect();
    many(&mut st.downloads.going, 15, |_, l| long(&mut l.name));
    many(&mut st.downloads.got, 80, |_, g| {
        long(&mut g.from);
        g.path = g.path.replace(r"Downloads\", &format!(r"Downloads\{}", &MORE[1..]));
    });
    for b in &mut st.mail.boxes {
        many(&mut b.letters, 90, |i, l| {
            l.uid = if l.uid == 31 && i == 0 { 31 } else { 1000 + i as u32 };
            [&mut l.from, &mut l.subject].into_iter().for_each(long);
        });
        long(&mut b.of.address);
    }
    st.mail.list = st.mail.listed();
    if let Some(r) = &mut st.mail.open {
        [&mut r.letter.from, &mut r.letter.subject].into_iter().for_each(long);
    }
    st.phone.near.iter_mut().for_each(|n| long(&mut n.name));
    for p in &mut st.phone.all {
        many(&mut p.notes, 60, |i, n| {
            n.id = i.to_string();
            [&mut n.app, &mut n.title, &mut n.body].into_iter().for_each(long);
            n.actions.iter_mut().for_each(long);
        });
        p.threads.0.iter_mut().for_each(|t| t.texts.iter_mut().for_each(|s| long(&mut s.words)));
    }
    many(&mut st.phone.moving, 9, |i, m| (m.0.id, m.0.name) = (i as _, format!("{}{MORE}", m.0.name)));
    if let Some(r) = &mut st.discord.now.room {
        long(&mut r.name);
        r.server.iter_mut().for_each(|s| long(&mut s.1));
        many(&mut r.people, 40, |i, p| (p.id, p.name) = (i.to_string(), format!("{}{MORE}", p.name)));
    }
    st.desks.spaces.iter_mut().for_each(|s| long(&mut s.name));
}

/// A phone, what it notifies of, and the messages in it. The numbers are among those kept for stories.
const ADA: &str = "ada";
fn near(id: &str, name: &str, pairing: Pairing) -> Near {
    Near { id: id.into(), name: name.into(), pairing, here: true, ..Default::default() }
}
fn phones(st: &mut State) {
    let now = os::util::now();
    let note = |id: &str, minutes: i64, app: &str, title: &str, body: &str, reply: bool, actions: &[&str]| PhoneNote {
        id: id.into(),
        app: app.into(),
        title: title.into(),
        body: body.into(),
        at: Some(now - minutes * 60),
        clear: true,
        quiet: false,
        reply: reply.then(|| id.into()),
        actions: actions.iter().map(|a| a.to_string()).collect(),
        picture: String::new(),
    };
    let mut notes = vec![
        note("1", 2, "Chat", "Ola Nordby", "The boat is back in the harbour.\nShall I pick you up at nine?", true, &["Mark as read", "Mute"]),
        note("2", 25, "Parcels", "Your parcel arrives today", "Between two and four. Follow it at https://parcels.example.org/4711", false, &["Show the map"]),
        note("3", 64, "Weather", "Strong wind this evening", "Gusts of up to 60 km/h from the north-west", false, &[]),
        note("4", 180, "Calendar", "Dentist", "Tomorrow, 10:30", false, &["Later"]),
        note("5", 300, "Music", "Lights of the harbour", "The Second Pier", false, &["Pause"]),
    ];
    notes[4].clear = false;
    let mut id = 0;
    let mut text = |thread, minutes: i64, who: &[&str], words: &str, way| {
        id += 1;
        Said { id, thread, who: who.iter().map(|w| w.to_string()).collect(), words: words.into(), at: (now - minutes * 60) * 1000, way, seen: true, files: vec![], card: None }
    };
    let (mira, jonas, lena, sam) = ("+33639980417", "+33639980422", "+33639980435", "+33639980461");
    let day = 24 * 60;
    let mut threads = Threads::default();
    let mut all = vec![
        text(1, day + 70, &[mira], "Are you still coming to the market on Wednesday?", Way::In),
        text(1, day + 61, &[mira], "Yes, with two bags this time", Way::Sent),
        text(1, 50, &[mira], "The stall with the cheese has moved to the other side of the square", Way::In),
        text(1, 49, &[mira], "It is on the map: https://maps.example.org/market", Way::In),
        text(1, 12, &[mira], "Found it, thank you!", Way::Sent),
        text(1, 11, &[mira], "See you at ten, by the fountain. I take the tram, so I may be five minutes late.", Way::Waiting),
        text(2, 35, &[jonas], "The tent is dry again, I can bring it tomorrow", Way::In),
        text(3, 2 * day, &[lena, sam], "Who has the key to the boathouse?", Way::In),
        text(3, 2 * day - 4, &[sam, lena], "I do. It hangs in the kitchen, next to the calendar.", Way::In),
        text(3, 2 * day - 6, &[lena, sam], "Then I come by tonight", Way::In),
        text(4, 3 * day, &["LIBRARY"], "Two books are due on Friday", Way::In),
    ];
    all[6].seen = false;
    threads.add(all);
    threads.0.iter_mut().skip(1).for_each(|t| t.whole = true);
    let mut people = People::default();
    for (name, number) in [("Mira Santos", mira), ("Jonas Weber", jonas), ("Lena Fischer", lena), ("Sam Okafor", sam)] {
        people.add(&format!("BEGIN:VCARD\nVERSION:2.1\nFN:{name}\nTEL;CELL:{number}\nEND:VCARD"));
    }
    let hears = [Ask::Ring, Ask::Silence, Ask::Threads, Ask::Reply(String::new(), String::new()), Ask::Text { to: vec![], words: String::new(), card: None }].map(|a| a.packet().kind).to_vec();
    let moving = |id, name: &str, done, size, out| {
        (Moving { id, phone: ADA.into(), name: name.into(), out, done, size: Some(size), state: smooth_phone::State::Going, path: Default::default() }, Instant::now())
    };
    st.phone = Phones {
        near: vec![near(ADA, "Ada's phone", Pairing::Done)],
        all: vec![Phone {
            id: ADA.into(),
            hears,
            battery: Some(Battery { percent: 76, charging: false }),
            signal: Some(Signal { net: "5G".into(), bars: 3 }),
            notes,
            threads,
            people,
            told: true,
            ..Default::default()
        }],
        moving: vec![moving(1, "Photos of the pier.zip", 38_000_000, 61_000_000, true), moving(2, "Tide table.pdf", 120_000, 422_000, false)],
        ..Default::default()
    };
}

/// A call with three others, one of whom talks.
fn call(st: &mut State) {
    let person = |id: &str, name: &str, mute, deaf, talks| Person { id: id.into(), name: name.into(), face: None, mute, deaf, talks };
    let people = vec![person("1", "Ada", false, false, false), person("2", "Jonas", true, false, false), person("3", "Mira", false, false, true), person("4", "Sam", true, true, false)];
    let side = |device: &str, level, all: &[&str]| Side {
        device: device.into(),
        all: [("default".to_string(), "Default".to_string())].into_iter().chain(all.iter().map(|n| (n.to_string(), n.to_string()))).collect(),
        level,
    };
    let room = Room { id: "7".into(), name: "Pier".into(), server: Some(("9".into(), "Harbour club".into())), people, linked: true, began: true };
    let voice = Voice { mute: false, deaf: false, mic: side("Desk microphone", 80.0, &["Desk microphone", "Webcam"]), ears: side("default", 100.0, &["Speakers", "Headset"]) };
    st.cfg.discord.app = "990000000000000001".into();
    st.discord.now = Now { way: Door::In, me: "1".into(), name: "Ada".into(), voice, room: Some(room), old: false };
    st.discord.since = Instant::now().checked_sub(Duration::from_secs(12 * 60 + 5));
}

/// What was open last night, and two sets of windows.
fn desks(st: &mut State) {
    let main = Screen { key: "a".into(), area: [0, 0, 2560, 1440], primary: true };
    let side = Screen { key: "b".into(), area: [2560, 180, 1920, 1080], primary: false };
    let app = |name: &str| st.apps.iter().find(|a| a.name == name).map_or(String::new(), |a| a.id.clone());
    let seat = |name: &str, title: &str, screen, place| Seat { app: app(name), title: title.into(), screen, place, ..Default::default() };
    let seats = [
        seat("Notes", "Packing list", 0, [1500, 90, 960, 760]),
        seat("Microsoft Edge", "Tide table, second pier", 0, [60, 60, 1400, 1240]),
        seat("Terminal", "cargo build", 0, [1240, 620, 1200, 700]),
        Seat { open: r"C:\Users\Ada\Pictures\Harbour".into(), ..seat("Explorer", "Harbour", 1, [2620, 240, 1100, 760]) },
        seat("Calculator", "Calculator", 1, [3800, 300, 420, 640]),
        Seat { open: r"C:\Users\Ada\Pictures\pier.png".into(), minimised: true, ..seat("Paint", "pier.png - Paint", 0, [400, 200, 900, 700]) },
        Seat { maximised: true, open: r"C:\Users\Ada\Documents\todo.txt".into(), ..seat("Notepad", "todo.txt - Notepad", 0, [300, 300, 900, 700]) },
    ];
    let now = st.now + os::util::now() - os::util::local_now();
    let desk = |ago: i64, take: std::ops::Range<usize>| Desk { at: now - ago, screens: vec![main.clone(), side.clone()], seats: seats[take].to_vec() };
    let space = |slot, name: &str, take| Space { slot, name: name.into(), desk: desk(0, take) };
    let spaces = vec![space(1, "Garden", 3..6), space(2, "Travel", 0..3)];
    st.desks.now = desk(0, 0..5);
    st.desks.kept = Kept { past: vec![desk(17 * 3600, 0..7), desk(41 * 3600, 1..4)], ..Default::default() };
    st.desks.spaces = spaces;
}

/// Somebody pays for more than one plan, all of them on the bar.
fn many(st: &mut State) {
    let utc = os::util::now();
    let win = |label: &str, used, left: i64, days: i64| Window { label: label.into(), used, resets_at: utc + left, length: if days == 0 { 18000 } else { days * 86400 }, worth: None };
    let month = |used| win("", used, 12 * 86400, 30);
    let plan = |name: &str, maker: &str, windows| Plan { id: name.into(), name: name.into(), maker: maker.into(), windows, seen: utc, ..Default::default() };
    st.accounts = vec![
        plan("Claude", "Claude", vec![win("", 58.0, 7200, 0), win("", 34.0, 4 * 86400, 7), win("Opus", 12.0, 4 * 86400, 7)]),
        plan("Claude work", "Claude", vec![win("", 22.0, 11400, 0), win("", 88.0, 2 * 86400, 7)]),
        plan("Claude team", "Claude", vec![Window { worth: Money::new(1000.0, "USD"), ..win(tr("Limit"), 25.0, 12 * 86400, 30) }]),
        Plan { spare: 1, seen: utc - 4000, ..plan("Codex", "Codex", vec![win("", 81.0, 9000, 0), win("", 61.0, 2 * 86400, 7)]) },
        plan("Copilot", "Copilot", vec![month(63.0)]),
        plan("Gemini", "Antigravity", vec![win("", 24.0, 9000, 0), win("", 78.0, 5 * 86400, 7)]),
        Plan { balance: Money::new(12.4, "USD"), ..plan("OpenRouter", "OpenRouter", vec![]) },
    ];
    st.cfg.ai.accounts = st.accounts.iter().map(|p| (p.id.clone(), Showing::Bar)).collect();
}
/// Nothing is going on.
fn quiet(st: &mut State) {
    (st.track, st.code, st.agents) = (None, None, None);
    st.events.clear();
    st.own.clear();
}

// They are large, and to read all of them takes a second or two. So that is done once, and not again for every example.
thread_local!(static SCENERY: Vec<(String, Picture)> = scenery());
/// The pictures that Windows comes with, as far as this one has them.
fn scenery() -> Vec<(String, Picture)> {
    let names = [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ];
    let known = |(i, name): (usize, &str)| {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        let Pixels { w, h, .. } = os::image::load(&path, 4096).ok()?;
        let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        Some((path, Picture { w, h, bytes, shot: i % 2 == 1 }))
    };
    names.into_iter().enumerate().filter_map(known).collect()
}

/// Somebody has been copying for a while.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (path, picture) in SCENERY.with(Clone::clone) {
        put(StashKind::Image(path), at, Some(picture));
        at /= 3;
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, at: Instant::now(), stay: Stay::new(None), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        if name.starts_with("search") {
            st.settings = views::settings::all(gfx, &st);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("switcher-icons" | "switcher-list", Some(v)) => st.selected = v as usize,
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, ..Default::default() };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx, &what);
                        views::draw(&mut ui, &what);
                        out = ui.done();
                    });
                    for (a, all, draw) in scrolled(&out) {
                        p.clip(a);
                        p.inner(all, |p| draw(&mut Ui::new(p, &st, ctx, &what), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &views::palette(&st, &what, ctx.monitor), &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&st, &what, (r.w, r.h)), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim.0), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Sheer updates itself: the bar tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase, by: Maker::T3, within: vec![] }
}

/// What lies behind the glass in a picture: as it is, and as frosted glass shows it.
struct Behind {
    w: u32,
    h: u32,
    scale: f32,
    sharp: Vec<u8>,
    soft: Vec<u8>,
}
impl Behind {
    fn new(gfx: &Gfx, st: &State, w: u32, h: u32, scale: f32) -> Result<Behind> {
        let sharp = gfx.offscreen(w, h, scale, |p| {
            let a = p.area();
            match st.desktops.get(&1) {
                Some(b) => {
                    let k = (a.w / b.w as f32).max(a.h / b.h as f32);
                    p.image(b, a.center(b.w as f32 * k, b.h as f32 * k), 0.0, 1.0)
                }
                None => p.fill_gradient(a, 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
            }
        })?;
        // A quarter of the size is enough for what gets blurred.
        let mut small = Pixels { w, h, bgra: sharp.clone() }.shrink(w / 4, h / 4);
        small.blur((5.5 * scale) as usize);
        let (life, haze) = (if st.pal.dark { 1.55 } else { 1.35 }, st.pal.haze());
        for c in small.bgra.as_chunks_mut::<4>().0 {
            let grey = 0.07 * c[0] as f32 + 0.72 * c[1] as f32 + 0.21 * c[2] as f32;
            for v in &mut c[..3] {
                *v = (haze.of((grey + (*v as f32 - grey) * life) / 255.0) * 255.0) as u8;
            }
        }
        let small = Bitmap::new(small.w, small.h, small.bgra);
        let soft = gfx.offscreen(w, h, 1.0, |p| p.image(&small, p.area(), 0.0, 1.0))?;
        Ok(Behind { w, h, scale, sharp, soft })
    }
    /// Draw the part of it that lies at `r`.
    fn draw(&self, p: &Painter, soft: bool, r: Rect, radius: f32) {
        let (from, k) = (if soft { &self.soft } else { &self.sharp }, self.scale);
        let (x0, y0) = (((r.x * k).round() as u32).min(self.w), ((r.y * k).round() as u32).min(self.h));
        let (x1, y1) = (((r.right() * k).round() as u32).between(x0, self.w), ((r.bottom() * k).round() as u32).between(y0, self.h));
        let rows = (y0..y1).flat_map(|y| &from[((y * self.w + x0) * 4) as usize..((y * self.w + x1) * 4) as usize]).copied().collect();
        p.image(&Bitmap::new(x1 - x0, y1 - y0, rows), rect(x0 as f32 / k, y0 as f32 / k, (x1 - x0) as f32 / k, (y1 - y0) as f32 / k), radius, 1.0);
    }
}

/// A piece of glass with the colours that belong to `w`.
fn pane(p: &Painter, st: &State, ctx: Ctx, behind: &Behind, w: &What, r: Rect, radius: f32) {
    let (pal, how) = (views::palette(st, w, ctx.monitor), st.glass_kind(*w == What::Top));
    p.exactly(|| {
        match how {
            Glass::Solid => p.fill(r, radius, pal.solid),
            _ => behind.draw(p, how != Glass::Clear, r, radius),
        }
        p.fill_gradient(r, radius, &[(0.0, pal.tint.0), (1.0, pal.tint.1)], false);
        p.stroke(r, radius, if pal.edge.is_some() { 2.0 } else { 1.0 }, pal.rim.0);
    });
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect, scroll: f32) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx, w);
        views::draw(&mut ui, w);
        out = ui.done();
        let pal = views::palette(st, w, ctx.monitor);
        if let Some((r, q)) = out.ring {
            p.exactly(|| p.stroke(r, q, 2.0, pal.accent));
        }
        // As on the screen, where a dot goes beneath those before it.
        for s in out.sprites.iter().rev() {
            draw_sprite(p, &pal, &s.draw, s.r);
            if let Some(b) = &s.badge {
                b.draw(p, b.place(s.r));
            }
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        for (r, t, s) in out.marquee.iter().chain(&out.verse) {
            p.mirror(st.rtl);
            p.text(t, if st.rtl { r.mirror(p.size.0) } else { *r }, *s);
            p.mirror(false);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        for (r, all, draw) in scrolled(&out) {
            p.clip(r);
            // What is read from its end is shown there already.
            let down = if all.y < r.y { 0.0 } else { scroll.min(all.h - r.h).max(0.0) };
            p.inner(all.offset(0.0, -down), |p| {
                let mut ui = Ui::new(p, st, ctx, w);
                draw(&mut ui, w);
                if let Some(d) = st.pin_drag.as_ref().filter(|d| d.folder.is_some() == matches!(w, What::StartFolder(_))) {
                    for (i, tile) in d.tiles.iter().enumerate() {
                        if i != d.from {
                            if let Some(&r) = ui.out.pin_cells.get(d.position(i)) {
                                views::start::paint_tile(&ui, r, tile, d.preview(i));
                            }
                        }
                    }
                }
                let o = ui.done();
                if let Some((r, q)) = o.ring {
                    p.exactly(|| p.stroke(r, q, 2.0, pal.accent));
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
/// What a view declares, and what `see` makes of its picture: what lies around, and whole lists.
#[cfg(test)]
pub fn parts<T>(gfx: &Rc<Gfx>, st: &State, ctx: Ctx, w: &What, see: impl Fn((f32, f32), &mut dyn FnMut(&mut Painter)) -> T) -> Vec<(Out, T)> {
    let part = |size: (f32, f32), draw: Draws| {
        let mut out = Out::default();
        let seen = see(size, &mut |p| {
            let mut ui = Ui::new(p, st, ctx, w);
            draw(&mut ui, w);
            out = ui.done();
        });
        (out, seen)
    };
    let around = part(views::size(st, &gfx.shared, ctx, w), views::draw);
    let lists: Vec<_> = scrolled(&around.0).into_iter().map(|(_, all, draw)| part((all.w, all.h), draw)).collect();
    [around].into_iter().chain(lists).collect()
}
type Draws = fn(&mut Ui, &What);
/// The parts that scroll: where they are seen, where all of them is, and what draws them. What is read from its end is
/// shown there.
fn scrolled(out: &Out) -> Vec<(Rect, Rect, Draws)> {
    let part = |(r, h): (Rect, f32), tail: bool, draw: Draws| (r, rect(r.x, r.y - if tail { (h - r.h).max(0.0) } else { 0.0 }, r.w, h), draw);
    let body = out.body.map(|b| part(b, out.tail, views::body));
    body.into_iter().chain(out.side.map(|s| part(s, false, views::side))).collect()
}
/// A piece of glass and what it shows. One that lies on the strip of the bar has no glass of its own.
struct Piece<'a> {
    st: &'a State,
    what: What,
    r: Rect,
    bare: bool,
}
/// Where that would be opened from: its island, or one of the apps.
fn source(st: &State, sh: &smooth_compose::painter::Shared, mut ctx: Ctx, w: &What) -> Rect {
    let all = layout::islands(st, sh, &mut ctx, None);
    let place = |i: Island| all.iter().find(|p| p.0 == i).map(|p| p.1);
    let owner = overlay::own_island(w).and_then(place).or_else(|| overlay::panel_owner(w).filter(|i| *i != Island::Apps).and_then(place));
    owner.unwrap_or_else(|| {
        let edge = st.edge();
        let s = ctx.seat(edge, place(Island::Apps).unwrap_or_default());
        let n = if *w == What::Start { 0.0 } else { 2.0 };
        ctx.place(edge, Along { at: s.at + 5.0 + n * views::bar::SLOT, len: views::bar::SLOT, ..s })
    })
}
/// One view, or without any the bar, with what is open beside it.
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], open: Option<&What>, screen: (f32, f32), scale: f32, scroll: f32) -> Result<(u32, u32, Vec<u8>)> {
    let (sh, edge) = (&gfx.shared, st.edge());
    let mut ctx = Ctx { apps: 10, monitor: 1, w: screen.0, h: screen.1, top: st.has_top(), over: 0.0 };
    let piece = |what: What, r: Rect| Piece { st, what, r, bare: false };
    if let Some(what) = list.first() {
        let s = views::size(st, sh, ctx, what);
        let r = rect(40.0, 40.0, s.0, s.1);
        let folder = st.start_folder().filter(|_| *what == What::Start).map(|f| {
            let s = views::start::folder_size(st, ctx);
            piece(What::StartFolder(f.id), r.center(s.0, s.1))
        });
        let all: Vec<_> = [piece(what.clone(), r)].into_iter().chain(folder).collect();
        return scene(gfx, ctx, (s.0 + 80.0, s.1 + 80.0), None, &all, scale, scroll);
    }
    let line = views::top::place(st, ctx.w);
    ctx.over = if ctx.top { line.h } else { 0.0 };
    let panel = open.map(|w| {
        let (island, _) = overlay::stand(st, w, None, None, |i| st.islands_on(ctx.monitor).any(|k| k == i));
        Panel { what: w.clone(), monitor: ctx.monitor, from: source(st, sh, ctx, w).into(), island }
    });
    let grown = panel.as_ref().and_then(|p| Some((overlay::grows_from(st, p)?, views::size(st, sh, ctx, &p.what))));
    let mut row = layout::islands(st, sh, &mut ctx, grown);
    let float = panel.as_ref().filter(|_| grown.is_none()).map(|p| (p.what.clone(), overlay::place_of(st, sh, ctx, &p.what, p.from.at, None)));
    // Only the part of the screen at that edge is on the picture.
    let far = row.iter().map(|a| a.1).chain(float.iter().map(|f| f.1)).map(|r| ctx.seat(edge, r).far()).fold(90.0, f32::max);
    let (w, h) = edge.turn((edge.turn(screen).0, far + 40.0 + if edge == Edge::Top { ctx.over } else { 0.0 }));
    let cut = match edge {
        Edge::Bottom => (0.0, h - ctx.h),
        Edge::Right => (w - ctx.w, 0.0),
        Edge::Top | Edge::Left => (0.0, 0.0),
    };
    let strip = (st.cfg.bar.backing == Backing::Always).then(|| {
        let r = ctx.place(edge, Along { at: -4.0, len: edge.turn(ctx.free()).0 + 8.0, off: -4.0, deep: layout::strip(st) + 4.0 });
        r.offset(cut.0, cut.1)
    });
    let low = |r: Rect| strip.is_some() && edge.turn((r.w, r.h)).1 <= views::bar::ROW_H;
    let sunk = edge.inward(-layout::sink(st));
    row.iter_mut().filter(|p| low(p.1)).for_each(|p| p.1 = p.1.offset(sunk.0, sunk.1));
    let top = ctx.top.then(|| piece(What::Top, line));
    let panel = panel.map(|p| p.what);
    let row = row.into_iter().map(|(i, r)| {
        let what = panel.clone().filter(|_| grown.is_some_and(|g| g.0 == i)).unwrap_or(What::Island(i));
        Piece { bare: low(r), ..piece(what, r.offset(cut.0, cut.1)) }
    });
    let float = float.map(|(what, r)| piece(what, r.offset(cut.0, cut.1)));
    let all: Vec<_> = top.into_iter().chain(row).chain(float).collect();
    scene(gfx, ctx, (w, h), strip, &all, scale, scroll)
}
/// A whole screen for the docs. Each `at=view@x,y` is a view with its middle at `x` and its top at `y`, or its foot that far above
/// the lower edge if `y` is negative. `at=bar-both` is what lies along the edges of the screen. The apps have the pictures and
/// the names of the files in `icons=folder`, in their order, and what has none there has the last one.
fn whole(gfx: &Rc<Gfx>, demo: impl Fn() -> State, args: &[String], scale: f32) -> Result<()> {
    let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
    let (w, h) = val("screen").and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1920.0, 1080.0));
    let mut files: Vec<_> = val("icons").and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|f| f.path()).collect();
    files.sort();
    let pictures: Vec<_> = files.iter().filter_map(|f| os::image::load(&f.to_string_lossy(), 256).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra)).collect();
    let mut shown: Vec<(State, What, Rect)> = vec![];
    for at in args.iter().filter_map(|a| a.strip_prefix("at=")) {
        let (name, place) = at.split_once('@').unwrap_or((at, ""));
        let mut st = demo();
        // `1-notes.png`
        for (a, f) in st.apps.iter_mut().zip(&files) {
            a.name = f.file_stem().unwrap_or_default().to_string_lossy().trim_start_matches(|c: char| c.is_ascii_digit() || c == '-').into();
        }
        let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
        st.icons.borrow_mut().extend(ids.into_iter().zip(pictures.iter().cloned().map(Some)));
        // Beside each other they stand as they do when they open above the bar.
        st.cfg.bar.floating_panels = true;
        let files = ["Harbour at dusk.jpg", "Packing list.txt", "Budget 2026.xlsx", "Ideas for the garden.md"];
        st.recent.iter_mut().zip(files).for_each(|(r, f)| (r.0, r.1) = (f.into(), format!(r"C:\Users\ada\Documents\{f}")));
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let mut ctx = Ctx { apps: 10, monitor: 1, w, h, top: st.has_top(), over: 0.0 };
        let parts: Vec<(What, Rect)> = match list.first() {
            None => {
                let top = st.has_top().then(|| (What::Top, views::top::place(&st, w)));
                top.into_iter().chain(layout::islands(&st, &gfx.shared, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r))).collect()
            }
            Some(what) => {
                let (x, y) = place.split_once(',').and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))).unwrap_or((w / 2.0, 100.0));
                let s = views::size(&st, &gfx.shared, ctx, what);
                vec![(what.clone(), rect((x - s.0 / 2.0).round(), if y < 0.0 { h + y - s.1 } else { y }.round(), s.0, s.1))]
            }
        };
        for (what, r) in parts {
            let mut one = demo();
            let _ = pick(&mut one, name);
            (one.apps, one.icons, one.recent) = (st.apps.clone(), st.icons.clone(), st.recent.clone());
            one.cfg.bar.floating_panels = true;
            shown.push((one, what, r));
        }
    }
    let ctx = Ctx { apps: 10, monitor: 1, w, h, top: shown.iter().any(|s| s.0.has_top()), over: 0.0 };
    // The first pass finds out which pictures are needed.
    for _ in 0..2 {
        let all: Vec<_> = shown.iter().map(|(st, what, r)| Piece { st, what: what.clone(), r: *r, bare: false }).collect();
        let (w, h, bgra) = scene(gfx, ctx, (w, h), None, &all, scale, 0.0)?;
        for (st, ..) in &shown {
            for k in st.wanted.borrow_mut().drain() {
                let own = || crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                let picture = pictures.last().cloned().or_else(own);
                st.icons.borrow_mut().insert(k, picture);
            }
        }
        os::image::save_png(std::path::Path::new(args.get(1).map_or("out.png", |s| s.as_str())), &Pixels { w, h, bgra })?;
    }
    Ok(())
}
/// Pieces of glass in front of the wallpaper of the first. `strip`: the one that all of the bar lies on.
fn scene(gfx: &Rc<Gfx>, ctx: Ctx, (w, h): (f32, f32), strip: Option<Rect>, all: &[Piece], scale: f32, scroll: f32) -> Result<(u32, u32, Vec<u8>)> {
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let behind = Behind::new(gfx, all[0].st, pw, ph, scale)?;
    let px = gfx.offscreen(pw, ph, scale, |p| {
        behind.draw(p, false, p.area(), 0.0);
        if let Some(r) = strip {
            pane(p, all[0].st, ctx, &behind, &What::Island(Island::Apps), r, 0.0);
        }
        for Piece { st, what, r, bare } in all {
            if !bare {
                pane(p, st, ctx, &behind, what, *r, views::radius(st, what, (r.w, r.h)));
            }
            view(p, st, ctx, what, *r, scroll);
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(look: Look, wall: Option<&str>) -> State {
    let dark = look.theme == Theme::Dark;
    let mut cfg = Config { look, ..Config::default() };
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Apps, Island::Ai, Island::Disk, Island::Status];
    cfg.bar.right = vec![Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    cfg.bar.always_show = vec!["Notes".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, ..Default::default() });
    st.rtl = smooth_core::i18n::rtl();
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    if let Some(p) = wall.and_then(|f| os::image::load(f, 2560).ok()) {
        st.accent = smooth_core::color::accent(&p.shrink(96, 96).rgba()).unwrap_or(st.accent);
        st.desktops.insert(1, Bitmap::new(p.w, p.h, p.bgra));
    }
    st.mix(dark, st.accent);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    let jump = |label: &str| smooth_core::jumps::Jump { label: label.into(), ..Default::default() };
    st.jumps = vec![smooth_core::jumps::Group { title: "Recent Folders".into(), jumps: ["Letters", "Recipes", "garden-planner [SSH: greenhouse]"].map(jump).to_vec() }];
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.left_out = vec![("MSEdge".into(), Aside::ClickThrough), ("Notes".into(), Aside::Asked)];
    st.active = 21;
    st.opened = st.wins.iter().map(|w| w.hwnd).collect();
    st.attention.insert(61);
    // A red dot, the plainest badge there is.
    let round: Vec<u8> = (0..1024i32).flat_map(|i| if (i % 32 * 2 - 31).pow(2) + (i / 32 * 2 - 31).pow(2) < 900 { [60, 60, 230, 255] } else { [0; 4] }).collect();
    st.badges.insert(61, Bitmap::new(32, 32, round));
    st.numbers.insert(st.apps[1].id.to_lowercase(), "3".into());
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        source: Some(1),
        sources: 3,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        quiet: Some(false),
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: u128, name: &str, kind, connected, battery| os::net::Bluetooth { name: name.into(), connected, battery, kind, container: n, audio: n < 4 };
    let vpn = |name: &str, connected| os::vpn::Vpn { name: name.into(), connected };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        airplane: Some(false),
        flight: false,
        hotspot: Some(false),
        vpns: vec![vpn("Office", true), vpn("Home", false), vpn("University", false)],
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        joining: None,
        failed: Some("Harbour Guest".into()),
        devices: vec![
            bt(1, "Headphones", DeviceKind::Headphones, true, Some(80)),
            bt(4, "Mouse", DeviceKind::Mouse, true, Some(15)),
            bt(2, "Kitchen speaker", DeviceKind::Speaker, false, None),
            bt(3, "Car", DeviceKind::Speaker, false, None),
            bt(5, "Keyboard", DeviceKind::Keyboard, false, None),
        ],
        ..Default::default()
    };
    let layout = |id, language: &str, region: &str, name: &str| smooth_core::keyboard::Layout { id, language: language.into(), region: region.into(), name: name.into(), ..Default::default() };
    st.keyboard.layouts = vec![layout(1, "en", "US", "English"), layout(2, "pl", "PL", "Polish")];
    smooth_core::keyboard::label(&mut st.keyboard.layouts);
    st.keyboard.id = 1;
    st.virtuals.all = ["", "Work", ""].iter().enumerate().map(|(n, name)| os::desks::Desk { id: n.to_string(), name: name.to_string() }).collect();
    st.virtuals.shown = 1;
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.displays = [(1, "DELL U2723QE"), (2, "LG ULTRAGEAR (1)"), (3, "LG ULTRAGEAR (2)")].map(|(monitor, name)| Display { monitor, key: name.into(), name: name.into() }).to_vec();
    st.bars = vec![1, 2, 3];
    st.mode = Some(os::power::Mode::Balanced);
    st.can_hibernate = true;
    st.night = Some(true);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    let gpu = |id, name: &str, load, used, total, celsius| os::stats::Gpu { id, name: name.into(), load, used, total, celsius };
    st.stats = os::stats::Stats {
        cpu: 0.41,
        uptime: 3 * 86400 + 4 * 3600,
        mem_used: 27 * GB,
        mem_total: 32 * GB,
        disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)],
        down: 1.4e6,
        up: 9.2e4,
        adapter: String::new(),
        gpus: vec![gpu(1, "Example Graphics 9000 XT", 0.34, 6 * GB + GB / 5, 24 * GB, Some(52.0)), gpu(2, "Example UHD Graphics", 0.03, GB / 2, 16 * GB, None)],
    };
    st.adapters = [("1", "Ethernet"), ("2", "VPN"), ("3", "Wi-Fi")].map(|(id, name)| os::stats::Adapter { id: id.into(), name: name.into() }).into();
    for i in 0..60 {
        st.gpu.next([(1, 0.22 + 0.12 * (i as f32 * 0.21).sin()), (2, 0.03)].into_iter(), 60);
    }
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20, gpu: p.1 * 2.0, window: true, ..Default::default() })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        click: None,
        source: None,
        asks: false,
        tray: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.notes[0].source = Some("example.com".into());
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day, bell: None }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false, link: None };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30), every: None }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        at: (day, smooth_core::date::minutes(st.now)),
        air: Some([44.0, 63.0]),
        ahead: 0,
        hours: (0..7 * 24)
            .map(|i| {
                let hour = (i % 24) as u8;
                let warm = 12.0 + i as f32 / 24.0 - 5.0 * ((hour as f32 - 3.0) / 24.0 * std::f32::consts::TAU).cos();
                Hour {
                    date: day.add(i / 24),
                    hour,
                    temp: warm,
                    feels: warm - 1.6,
                    wind: 14.0,
                    humidity: 62.0,
                    sky: if i % 5 == 3 { Sky::Rain } else { Sky::Partly },
                    rain: i as f32 * 7.0 % 60.0,
                    light: (5..21).contains(&hour),
                }
            })
            .collect(),
        days: (0..7)
            .map(|i| {
                let sky = [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3];
                Day { date: day.add(i), low: 6.0 + i as f32, high: 15.0 + (i % 3) as f32 * 2.0, sky, rain: [20.0, 85.0, 0.0][i as usize % 3], uv: Some(5.6), sun: Some((312, 1228)) }
            })
            .collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length, worth: None };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, ..Default::default() };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), claude: true, copilot: true, opencode: true, ..Default::default() };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    let at = st.now;
    st.recent = [("notepad.exe", r"C:\Windows\notepad.exe", 3), ("win.ini", r"C:\Windows\win.ini", 26), ("regedit.exe", r"C:\Windows\regedit.exe", 80), ("system.ini", r"C:\Windows\system.ini", 700)]
        .map(|(name, path, hours)| (name.into(), path.into(), at - hours * 3600))
        .to_vec();
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}
