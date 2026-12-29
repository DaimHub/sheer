//! What typing in Start finds.
use crate::state::*;
use crate::ui::g;
use crate::views::{start::ROWS, todo};
use smooth_core::calc::Sum;
use smooth_core::date::Date;
use smooth_core::i18n::{pair, tr};
use smooth_core::removal::Remove;
use smooth_core::{calc, config, convert, memo, quickadd, search};
use smooth_platform::apps::App;
use std::cell::RefCell;

thread_local! {
    /// Names are the same from one key to the next.
    static NAMES: RefCell<search::Names> = RefCell::default();
}

/// Pages of Windows settings and tools people look for: the name, what they might type instead, separated by commas, and
/// what to open. Without a colon in it that is a file in the folder of the system.
const PAGES: &[(&str, &str, &str, char)] = &[
    ("Display", "screen resolution, scaling, refresh rate", "ms-settings:display", g::SCREEN),
    ("Sound", "speakers, microphone, headphones", "ms-settings:sound", g::SPEAKER),
    ("Volume mixer", "", "ms-settings:apps-volume", g::SPEAKER),
    ("Bluetooth and devices", "", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "Ethernet, proxy, IP address", "ms-settings:network", g::NETWORK),
    ("VPN", "", "ms-settings:network-vpn", g::SHIELD),
    ("Wallpaper", "desktop background", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "dark mode, light mode, accent color", "ms-settings:personalization-colors", g::BRUSH),
    ("Lock screen", "", "ms-settings:lockscreen", g::LOCK),
    ("Fonts", "", "ms-settings:fonts", g::TEXT),
    ("Installed apps", "uninstall a program, add or remove programs", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "default browser, file types", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "", "ms-settings:startupapps", g::APPS),
    ("Optional features", "", "ms-settings:optionalfeatures", g::ADD),
    ("Windows Update", "check for updates", "ms-settings:windowsupdate", g::RESTART),
    ("Recovery", "reset this PC, advanced startup", "ms-settings:recovery", g::RESTART),
    ("Power and sleep", "battery, screen timeout", "ms-settings:powersleep", g::POWER),
    ("Storage", "free up space, temporary files", "ms-settings:storagesense", g::DISK),
    ("Mouse", "", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Touchpad", "", "ms-settings:devices-touchpad", g::SETTINGS),
    ("Keyboard", "on-screen keyboard, sticky keys", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "add a language, keyboard layout", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "time zone", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "", "ms-settings:printers", g::FILE),
    ("Accounts", "", "ms-settings:yourinfo", g::PERSON),
    ("Sign-in options", "password, PIN, fingerprint", "ms-settings:signinoptions", g::KEY),
    ("Privacy and security", "camera, location, permissions", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "antivirus, firewall, virus scan", "windowsdefender:", g::SHIELD),
    ("Device encryption", "BitLocker", "ms-settings:deviceencryption", g::LOCK),
    ("Notifications", "do not disturb", "ms-settings:notifications", g::BELL),
    ("Accessibility", "text size, magnifier, animation effects, contrast", "ms-settings:easeofaccess", g::ACCESS),
    ("Night light", "", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "", "ms-settings:taskbar", g::APPS),
    ("About this PC", "computer name, Windows version, system information", "ms-settings:about", g::INFO),
    ("Device Manager", "drivers", "devmgmt.msc", g::CPU),
    ("Computer Management", "", "compmgmt.msc", g::SCREEN),
    ("Disk Management", "partitions, drive letters", "diskmgmt.msc", g::DISK),
    ("Services", "", "services.msc", g::SETTINGS),
    ("Windows features", "turn Windows features on or off", "OptionalFeatures.exe", g::ADD),
    ("Event Viewer", "", "eventvwr.msc", g::TODO),
    ("Task Scheduler", "", "taskschd.msc", g::TIMER),
    ("Advanced system settings", "environment variables, virtual memory", "SystemPropertiesAdvanced.exe", g::SETTINGS),
    ("Create a restore point", "System Restore", "SystemPropertiesProtection.exe", g::RESTART),
    ("Control Panel", "", "control.exe", g::SETTINGS),
    ("Network connections", "", "shell:::{7007ACC7-3202-11D1-AAD2-00805FC1270E}", g::NETWORK),
    ("Power options", "power plan", "shell:::{025A5937-A6BE-4686-A844-36FE4BEC8B6D}", g::BOLT),
    ("Credential Manager", "saved passwords", "shell:::{1206F5F1-0569-412C-8FEC-3204630DFB70}", g::KEY),
];

/// What Enter does with it.
pub fn verb(act: &Act) -> &'static str {
    match act {
        Act::Copy(_) => tr("Copy"),
        Act::Todo(OnTodo::Add(_)) | Act::Memo(OnMemo::Write(_)) => tr("Add"),
        _ => tr("Open"),
    }
}
/// One of them by its name, if this Windows has it.
pub fn tool(name: &str) -> Option<(char, &'static str, Act)> {
    let (name, _, to, glyph) = PAGES.iter().find(|p| p.0 == name)?;
    let to = if to.contains(':') { to.to_string() } else { Some(smooth_platform::util::system(to)).filter(|p| std::path::Path::new(p).exists())? };
    Some((*glyph, tr(name), Act::Url(to)))
}

fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, kind, more: vec![], score }
}

fn app_hit(st: &State, app: &App, score: i32) -> Hit {
    let id = app.id.as_str();
    let game = id.starts_with("steam:");
    let mut h = hit(&app.name, "", IconRef::App(id.into()), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = app_actions(st, id, Some(app)).concat();
    h
}
/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    app_place(id, st.app(st.profile(id).map_or(id, |p| &p.app)))
}
fn app_place(id: &str, a: Option<&App>) -> Option<(char, &'static str, Act)> {
    let act = match a {
        // A pinned program goes by its path.
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}
/// What else can be done with an app: to run it, to have it at hand, to be rid of it.
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    app_actions(st, id, st.app(id))
}
fn app_actions(st: &State, id: &str, app: Option<&App>) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(app_place(id, app));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let pinned = st.pins().iter().any(|p| p == id);
    let start = st.cfg.bar.start_pins.as_ref().map_or(pinned, |pins| pins.contains(id));
    // One that is hidden from the bar is not there, pinned or not.
    let bar = pinned && !st.cfg.bar.hidden_apps.iter().any(|h| h == id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match app.map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        // Steam asks by itself, and the list of Windows has a button of its own.
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}
/// After something was pinned or unpinned, with the results still on the screen.
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(with_app(st, id).concat()) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}
fn file_hit(f: &smooth_platform::files::Hit) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = hit(&f.name, &dir, IconRef::File(f.path.clone()), if f.folder { tr("Folder") } else { tr("File") }, Act::Url(f.path.clone()), 60);
    h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))];
    h
}

fn answer(st: &State, s: &Sum, score: i32) -> Hit {
    let is = calc::show(s.is, st.look.comma);
    hit(&is, &s.text, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(is.clone()), score)
}
/// A length, a weight or whatever else it is, in another unit. The number alone goes into a table.
fn converted(st: &State, q: &str) -> Option<Hit> {
    let american = st.cfg.weather.units == config::Units::Fahrenheit;
    let a = convert::read(q, st.look.comma, st.look.points, american).filter(|_| st.cfg.search.units)?;
    let mut h = hit(&a.shown, q.trim_start_matches('=').trim_start(), IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(a.shown.clone()), 2000);
    h.more = vec![(g::COPY, tr("Copy only the number"), Act::Copy(a.number))];
    Some(h)
}
/// Our own settings that are called like that. A few are enough: apps and files are looked for more often.
fn settings(st: &State, q: &str) -> Vec<Hit> {
    const MOST: usize = 3;
    // A letter or two are in most of them.
    if !st.cfg.search.settings || q.is_ascii() && q.len() < 3 || q.chars().count() < 2 {
        return vec![];
    }
    let score = |q: &search::Query, name: &str| NAMES.with_borrow_mut(|n| n.score(q, name));
    let (typed, words) = (search::Query::new(q), q.split_whitespace().map(search::Query::new).collect::<Vec<_>>());
    let fits = |s: &Setting| match score(&typed, &s.title) {
        // "Shadow of the status bar" is called "Shadow", and where it is says the rest.
        None if s.row && words.len() > 1 && words.iter().any(|w| score(w, &s.title).is_some()) => Some(score(&typed, &s.whole)? / 2),
        x => x,
    };
    let mut v: Vec<(i32, &Setting)> = st.settings.iter().filter_map(|s| Some((fits(s)?, s))).collect();
    v.sort_by_key(|(x, s)| order(*x, &s.title));
    let one = |(x, s): (i32, &Setting)| {
        let act = if s.row { Act::Setting(s.page, s.title.clone()) } else { Act::Open(What::Settings(s.page)) };
        hit(&s.title, &s.from, IconRef::Glyph(s.glyph), tr("Settings"), act, x - 40)
    };
    v.into_iter().take(MOST).map(one).collect()
}
/// Calculations of before, the last one first.
fn earlier(st: &State, signs: &str, most: usize, score: i32) -> Vec<Hit> {
    let one = |(i, s): (usize, &Sum)| {
        let mut h = answer(st, s, score - i as i32);
        h.more = vec![(g::EDIT, tr("Go on with it"), Act::Sum(OnSum::Use(s.text.clone()))), (g::DELETE, tr("Forget all calculations"), Act::Sum(OnSum::Forget))];
        h
    };
    st.sums.find(signs).take(most).enumerate().map(one).collect()
}

/// Everything that can be answered at once. Files arrive later, from `file_hit`.
pub fn results(st: &State, query: &str) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut v = vec![];
    // `2027-02-01 - 2026-12-24` would also be a calculation.
    let days = quickadd::sum(q.trim_start_matches('=').trim_start(), Date::of(st.now));
    if let Some(sum) = &days {
        let (title, sub, copy) = match sum {
            quickadd::Sum::Day(d) => (smooth_core::i18n::capital(&st.long_date(*d)), d.key(), d.key()),
            quickadd::Sum::Days(n) => (smooth_core::i18n::plural(*n, "day", "days"), q.to_string(), n.to_string()),
        };
        v.push(hit(&title, &sub, IconRef::Glyph(g::CALENDAR), tr("Result"), Act::Copy(copy), 1000));
    }
    let sum = st.sums.read(q, st.look.comma, st.look.points).filter(|_| days.is_none());
    if let Some(s) = &sum {
        v.push(answer(st, s, 1000));
        // The ones before it are of use too, but not more than a file.
        v.extend(earlier(st, "", 5, 59).into_iter().filter(|h| h.sub != s.text));
    }
    let converted = converted(st, q);
    let whole = days.is_some() || sum.is_some() || converted.is_some();
    v.extend(converted);
    if let Some(signs) = q.strip_prefix('=') {
        // Whoever begins with it means nothing else.
        if !whole {
            v = earlier(st, signs, ROWS, 1000);
        }
        return v;
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let fits = |q: &search::Query, name: &str| NAMES.with_borrow_mut(|n| n.score(q, name));
    let (typed, exactly) = (search::Query::new(q), search::Query::exact(q));
    // Typed in the other layout by mistake. What was typed right comes first.
    let other = search::other_layout(q).map(|o| (o.is_ascii(), search::Query::exact(&o)));
    let mistaken = |name: &str| other.as_ref().filter(|o| o.0 || !name.is_ascii()).and_then(|o| fits(&o.1, name)).map(|s| s - 90);
    let score = |name: &str| fits(&typed, name).max(mistaken(name));
    if let Some(s) = quickadd::timer(q) {
        v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::i18n::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), Act::Timer(s), 990));
    }
    if let Some(t) = quickadd::reminder(q).filter(|_| st.cfg.home.todo).and_then(|_| todo::read(st, q)) {
        v.push(hit(&t.text, &todo::about(st, &t), IconRef::Glyph(g::BELL), tr("Reminder"), Act::Todo(OnTodo::Add(q.into())), 990));
    }
    if let Some((text, sure)) = quickadd::jot(q) {
        // Without a colon it may be the name of something as well.
        v.push(hit(text, "", IconRef::Glyph(g::MEMO), tr("New note"), Act::Memo(OnMemo::Write(text.into())), if sure { 990 } else { 45 }));
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&pair(name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    // What was chosen for these letters before is likely to be meant again, and so is something that is open or pinned.
    let habits = st.habits.lifts(q);
    let habit = |what: &str| habits.get(what).copied().unwrap_or(0);
    let known = |a: &App| st.tasks.iter().any(|t| t.id == a.id) as i32 * 25 + habit(&a.id);
    let mut apps: Vec<_> = st.apps.iter().filter_map(|a| Some((score(&a.name).max(search::program_score(q, &a.target))? + known(a), a))).collect();
    // One letter is in most of them, and nobody sees more than the best.
    apps.sort_by_key(|(s, a)| order(*s, &a.name));
    v.extend(apps.into_iter().take(ROWS).map(|(s, a)| app_hit(st, a, s)));
    let commands: [(&'static str, char, Act); 32] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Hibernate", g::HIBERNATE, Act::Session(Session::Hibernate)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Stopwatch", g::TIMER, Act::Stopwatch),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Calendar", g::CALENDAR, Act::Open(What::Calendar)),
        ("Notes", g::MEMO, Act::Open(What::Memos)),
        ("New note", g::MEMO, Act::Memo(OnMemo::New)),
        ("Downloads", g::DOWNLOAD, Act::Open(What::Downloads)),
        ("Mails", g::MAIL, Act::Open(What::Mail)),
        ("Phone", g::PHONE, Act::Open(What::Phone)),
        ("Make the phone ring", g::PHONE, Act::Phone(OnPhone::Ring)),
        ("Send files to the phone", g::PHONE, Act::Phone(OnPhone::Files)),
        ("Call in Discord", g::HEADPHONES, Act::Open(What::Discord(Pane::Call))),
        ("Microphone in Discord", g::MIC, Act::Discord(OnDiscord::Mute)),
        ("Hang up in Discord", g::HANG_UP, Act::Discord(OnDiscord::HangUp)),
        ("Windows and spaces", g::HISTORY, Act::Desk(OnDesk::Show(Shelf::Past(0)))),
        ("Arrange windows", g::TILES, Act::Tile(OnTile::Show)),
        ("Tiling, as in Hyprland", g::TILES, Act::Open(What::Settings(Page::Tiles))),
        ("Shortcuts", g::KEYBOARD, Act::Open(What::Settings(Page::Keys))),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Task Manager", g::SPEED, Act::Url(smooth_platform::util::system("taskmgr.exe"))),
        ("Run", g::WINDOW, Act::RunDialog),
        ("Show desktop", g::HIDE, Act::ShowDesktop),
        ("Weather", g::SUN, Act::Open(What::Weather)),
    ];
    for (name, glyph, act) in commands {
        let off = match &act {
            Act::Phone(_) => st.phone.ready().is_none(),
            Act::Discord(_) => st.discord.room().is_none(),
            Act::Open(What::Discord(_)) => st.cfg.discord.app.is_empty() && !st.cfg.discord.window,
            Act::Session(Session::Hibernate) => !st.can_hibernate,
            _ => name == "Weather" && st.weather.is_none(),
        };
        if off {
            continue;
        }
        // Nobody wants the computer to restart because of a slip in "reset".
        let found = |name: &str| if matches!(act, Act::Session(_)) { fits(&exactly, name) } else { score(name) };
        if let Some(s) = found(tr(name)).max(found(name)) {
            v.push(hit(tr(name), smooth_core::APP, IconRef::Glyph(glyph), tr("Command"), act, s - 30));
        }
    }
    // Some of the commands lead to the same page.
    let ours: Vec<Hit> = settings(st, q).into_iter().filter(|h| !v.iter().any(|c| matches!((&c.act, &h.act), (Act::Open(a), Act::Open(b)) if a == b))).collect();
    v.extend(ours);
    for x in &st.desks.spaces {
        if let Some(s) = score(&x.name) {
            v.push(hit(&x.name, &crate::views::desk::windows(x.desk.seats.len()), IconRef::Glyph(g::WINDOW), tr("Space"), Act::Desk(OnDesk::Go(x.slot)), s));
        }
    }
    // One letter is in all of them.
    for i in memo::find(&st.memos.all, None, q).into_iter().filter(|_| q.chars().count() >= 2).take(6) {
        let m = &st.memos.all[i];
        let (title, about) = (m.title(), m.about());
        let sub = [m.book.as_str(), about.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        // What is only in the text comes after the files that are called like that.
        let s = score(&title).map_or(55, |s| s - 10);
        let mut h = hit(&title, &sub, IconRef::Glyph(g::MEMO), tr("Note"), Act::Memo(OnMemo::Open(m.path.clone())), s);
        h.more = vec![(g::COPY, tr("Copy the text"), Act::Memo(OnMemo::Copy(m.path.clone())))];
        v.push(h);
    }
    // "Windows recovery" is the page "Recovery", while "Windows Update" has it in its name.
    let bare = q.get(..8).filter(|w| w.eq_ignore_ascii_case("windows ")).map(|w| q[w.len()..].trim_start());
    let asked: Vec<_> = [Some(q), bare].into_iter().flatten().map(|q| (q, search::Query::new(q), search::Query::exact(q))).collect();
    for (name, also, url, glyph) in PAGES {
        let tool = !url.contains(':');
        let found = |(q, typed, exactly): &(&str, search::Query, search::Query)| {
            // Exactly, and more than letters here and there: there are many of them.
            let enough = 230 * q.split_whitespace().count() as i32;
            let called = [*also, tr(also)].into_iter().flat_map(|w| w.split(", ")).filter_map(|w| fits(exactly, w)).max().filter(|s| *s > enough);
            let file = tool.then(|| search::program_score(q, url)).flatten();
            fits(typed, tr(name)).max(fits(typed, name)).max(called.map(|s| s - 25)).max(file)
        };
        let Some(s) = asked.iter().filter_map(found).max().max(mistaken(tr(name))).max(mistaken(name)) else { continue };
        // Windows has some of its tools among its apps.
        if tool && st.apps.iter().any(|a| a.target.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(url))) {
            continue;
        }
        let (sub, kind, to) = if tool { (*url, tr("App"), smooth_platform::util::system(url)) } else { (tr("Windows settings"), tr("Settings"), url.to_string()) };
        v.push(hit(tr(name), sub, IconRef::Glyph(*glyph), kind, Act::Url(to), s - 45 + habit(url)));
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = fits(&exactly, &w.title).max(mistaken(&w.title)).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    let (name, url) = st.cfg.search.web(q);
    v.push(hit(q, &tr("Search with {}").replace("{}", name), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 40));
    sort(&mut v);
    v
}
/// The name a result is remembered by when it is chosen: apps, tools and pages of the settings. What is typed to find
/// anything else, the web above all, is nobody's business and is not written down.
pub fn habit(h: &Hit) -> Option<&str> {
    match &h.act {
        Act::Launch(id) => Some(id),
        Act::Url(u) => PAGES.iter().map(|p| p.2).find(|p| u == p || !p.contains(':') && u.ends_with(p)),
        _ => None,
    }
}
/// The best first, and of two as good the shorter one.
fn order(score: i32, title: &str) -> (std::cmp::Reverse<i32>, usize) {
    (std::cmp::Reverse(score), title.len())
}
fn sort(v: &mut [Hit]) {
    v.sort_by_key(|h| order(h.score, &h.title));
}
fn file(h: &Hit) -> bool {
    matches!(h.icon, IconRef::File(_))
}
/// Something else was typed. Files take a moment to be found, so those that fit as well stay until then and nothing blinks.
pub fn typed(st: &mut State, query: &str) {
    let mut v = results(st, query);
    if !v.is_empty() && !query.trim_start().starts_with('=') {
        let low = |s: &str| s.chars().map(search::fold).collect::<String>();
        let q = low(query);
        v.extend(st.results.drain(..).filter(|h| file(h) && q.split_whitespace().all(|w| low(&h.title).contains(w))));
        sort(&mut v);
    }
    (st.results, st.selected) = (v, 0);
}
/// The files that Windows has found for it.
pub fn found(st: &mut State, files: &[smooth_platform::files::Hit]) {
    let mut v: Vec<Hit> = st.results.iter().filter(|h| !file(h)).cloned().collect();
    v.extend(files.iter().map(file_hit));
    sort(&mut v);
    exchange(st, v);
}
/// The apps or the windows have changed. The files are still the same.
pub fn refresh(st: &mut State, query: &str) {
    let mut v = results(st, query);
    if !v.is_empty() {
        v.extend(st.results.iter().filter(|h| file(h)).cloned());
        sort(&mut v);
    }
    exchange(st, v);
}
/// What was chosen by hand stays chosen, wherever it is now. Otherwise the best one is meant.
fn exchange(st: &mut State, v: Vec<Hit>) {
    let chosen = st.results.get(st.selected).filter(|_| st.selected > 0);
    let at = chosen.and_then(|c| v.iter().take(ROWS).position(|h| (&h.title, &h.sub, h.kind) == (&c.title, &c.sub, c.kind)));
    st.selected = at.unwrap_or(st.selected.min(v.len().min(ROWS).saturating_sub(1)));
    st.results = v;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let mut st = State::new(Default::default(), Default::default());
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("таймер 10"), "Timer 10m");
        assert_eq!(first("таймер 1ч 30м"), "Timer 1h 30m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("remind me to call Sam at 5pm"), "Call Sam");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
        assert!(results(&st, "  ").is_empty());
    }
    #[test]
    fn calculations_are_remembered() {
        let mut st = state();
        let all = |st: &State, q: &str| results(st, q).into_iter().filter(|h| h.kind == "Result").map(|h| (h.title, h.sub)).collect::<Vec<_>>();
        let say = |v: &[(&str, &str)]| v.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect::<Vec<_>>();
        assert!(results(&st, "=").is_empty());
        for q in ["2*(3+4)", "10/4"] {
            let s = st.sums.read(q, false, false).unwrap();
            st.sums.keep(s);
        }
        assert_eq!(all(&st, "="), say(&[("2.5", "10/4"), ("14", "2*(3+4)")]));
        assert_eq!(all(&st, "= 14"), say(&[("14", "2*(3+4)")]));
        assert_eq!(all(&st, "*2"), say(&[("5", "2.5*2"), ("2.5", "10/4"), ("14", "2*(3+4)")]));
        // The one that is being typed again is there once.
        assert_eq!(all(&st, "10/4"), say(&[("2.5", "10/4"), ("14", "2*(3+4)")]));
        assert_eq!(results(&st, "=1+1").len(), 3, "nothing but calculations");
        assert!(all(&st, "notep").is_empty());
        assert!(matches!(&results(&st, "=")[1].more[0].2, Act::Sum(OnSum::Use(t)) if t == "2*(3+4)"));
    }
    /// Files arrive while somebody is already going through the list, in any number and at any place in it.
    #[test]
    fn the_chosen_one_stays_chosen() {
        let mut n = 11u64;
        let mut roll = |most: usize| {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (n >> 33) as usize % most
        };
        let name = |st: &State| st.results.get(st.selected).map(|h| (h.title.clone(), h.sub.clone()));
        for _ in 0..2000 {
            let mut st = state();
            typed(&mut st, ["no", "not", "s", "calc", "2+2", "5 mi in km"][roll(6)]);
            for _ in 0..3 {
                st.selected = roll(st.results.len().clamp(1, ROWS));
                let (was, first) = (name(&st), st.selected == 0);
                if roll(4) == 0 {
                    let q = ["no", "s"][roll(2)];
                    refresh(&mut st, q);
                } else {
                    let files: Vec<_> =
                        (0..roll(12)).map(|_| roll(20)).map(|i| smooth_platform::files::Hit { name: format!("Note {i}.txt"), path: format!("C:\\{i}\\Note {i}.txt"), folder: false }).collect();
                    found(&mut st, &files);
                }
                assert!(st.selected < st.results.len().clamp(1, ROWS));
                let still = st.results.iter().take(ROWS).any(|h| was.as_ref().is_some_and(|w| (&w.0, &w.1) == (&h.title, &h.sub)));
                assert!(if first { st.selected == 0 } else { !still || name(&st) == was });
            }
        }
    }
    #[test]
    fn files_that_still_fit_do_not_blink() {
        let mut st = state();
        let there = |st: &State| st.results.iter().filter(|h| file(h)).map(|h| h.title.clone()).collect::<Vec<_>>();
        let files = ["Notes.txt", "Nothing.png", "Tide.pdf"].map(|n| smooth_platform::files::Hit { name: n.into(), path: format!("C:\\{n}"), folder: false });
        typed(&mut st, "not");
        found(&mut st, &files);
        assert_eq!(there(&st).len(), 3);
        // Only for the first one the next letter is right as well.
        typed(&mut st, "note");
        assert_eq!((there(&st), st.selected), (vec!["Notes.txt".to_string()], 0));
        found(&mut st, &files[2..]);
        assert_eq!(there(&st), ["Tide.pdf"]);
        for q in ["", "=2+2"] {
            typed(&mut st, "tide");
            typed(&mut st, q);
            assert!(there(&st).is_empty(), "{q}");
        }
    }
    #[test]
    fn our_own_settings_are_found() {
        let mut st = state();
        let page = |p, title: &str| Setting { page: p, glyph: 'x', row: false, title: title.into(), from: "Sheer".into(), whole: String::new() };
        let row = |p, title: &str, from: &str| Setting { page: p, glyph: 'x', row: true, title: title.into(), from: from.into(), whole: format!("{title} {from}") };
        st.settings = vec![
            page(Page::Top, "Status bar"),
            page(Page::Keys, "Shortcuts"),
            row(Page::Look, "Shadow", "Appearance · Glass"),
            row(Page::Top, "Shadow", "Status bar · Glass"),
            row(Page::Top, "Height", "Status bar"),
            row(Page::Top, "Hide it", "Status bar"),
            row(Page::Bar, "Shadow of the numbers", "Bar"),
        ];
        let ours = |st: &State, q: &str| results(st, q).into_iter().filter(|h| matches!(h.icon, IconRef::Glyph('x'))).map(|h| (h.title, h.sub)).collect::<Vec<_>>();
        let say = |v: &[(&str, &str)]| v.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect::<Vec<_>>();
        assert_eq!(ours(&st, "status bar"), say(&[("Status bar", "Sheer")]), "not everything that is on that page");
        assert_eq!(ours(&st, "shadow"), say(&[("Shadow", "Appearance · Glass"), ("Shadow", "Status bar · Glass"), ("Shadow of the numbers", "Bar")]));
        assert_eq!(ours(&st, "shadow status bar"), say(&[("Shadow", "Status bar · Glass")]));
        assert!(matches!(&results(&st, "height")[0].act, Act::Setting(Page::Top, t) if t == "Height"));
        assert!(ours(&st, "sh").is_empty(), "two letters are in too many");
        // There is a command for that page.
        assert_eq!((ours(&st, "shortcuts").len(), results(&st, "shortcuts")[0].title.as_str()), (0, "Shortcuts"));
        st.settings.extend((0..50).map(|i| row(Page::Bar, &format!("Shadow {i}"), "Bar")));
        assert_eq!(ours(&st, "shadow").len(), 3);
        st.cfg.search.settings = false;
        assert!(ours(&st, "shadow").is_empty());
    }
    #[test]
    fn units_are_converted() {
        let mut st = state();
        let first = |st: &State, q: &str| {
            let h = &results(st, q)[0];
            (h.title.clone(), h.sub.clone(), h.kind)
        };
        assert_eq!(first(&st, "5 mi in km"), ("8.04672 km".into(), "5 mi in km".into(), "Result"));
        assert_eq!(first(&st, "= 72f"), ("22.22 °C".into(), "72f".into(), "Result"));
        assert_ne!(first(&st, "20 °C").2, "Result", "nobody asked for Fahrenheit");
        let h = &results(&st, "200 min in h")[0];
        assert!(matches!((&h.act, &h.more[0].2), (Act::Copy(a), Act::Copy(b)) if a == "3h 20m" && b == "3.33333"));
        assert!(st.sums.read("5 mi in km", false, false).is_none(), "it is no calculation to go on with");
        st.cfg.weather.units = config::Units::Fahrenheit;
        assert_eq!((first(&st, "20 °C").0.as_str(), first(&st, "72f").2 == "Result"), ("68 °F", false));
        // More than one app has a five and an "mi" in its name.
        st.cfg.weather.units = config::Units::Celsius;
        st.apps.push(App { id: "office".into(), name: "5 Mi".into(), ..Default::default() });
        assert_eq!(first(&st, "5 mi").0, "8.04672 km");
        st.cfg.search.units = false;
        assert_ne!(first(&st, "5 mi in km").2, "Result");
    }
    #[test]
    fn an_app_hidden_from_the_bar_can_be_pinned_there_again() {
        let mut st = state();
        st.cfg.bar.pins = Some(vec!["notion".into()]);
        let bar = |st: &State| with_app(st, "notion")[1].last().map(|a| a.1);
        assert_eq!(bar(&st), Some("Unpin from the bar"));
        st.cfg.bar.hidden_apps.push("notion".into());
        assert_eq!(bar(&st), Some("Pin to the bar"));
        assert_eq!(with_app(&st, "notion")[1][0].1, "Unpin from Start", "there it still is");
    }
    #[test]
    fn a_slip_finds_an_app_but_ends_no_session() {
        let st = state();
        assert_eq!(results(&st, "claculator")[0].title, "Calculator");
        for q in ["reset", "shot down", "sleap"] {
            assert!(!results(&st, q).iter().any(|h| matches!(h.act, Act::Session(_))), "{q}");
        }
        assert!(matches!(results(&st, "restart")[0].act, Act::Session(Session::Restart)));
    }
    #[test]
    fn the_wrong_layout_finds_the_same() {
        let mut st = state();
        (st.apps[0].name, st.apps[1].name) = ("Discord".into(), "Блокнот".into());
        for (typed, found) in [("вшысщкв", "Discord"), (",kjryjn", "Блокнот"), ("ыщгтв", "Sound")] {
            assert_eq!(results(&st, typed)[0].title, found);
        }
        assert!(!results(&st, "куыефке").iter().any(|h| matches!(h.act, Act::Session(_))), "that is restart");
        st.apps[2].name = "вшысщкв".into();
        assert_eq!(results(&st, "вшысщкв")[0].title, "вшысщкв");
    }
    #[test]
    fn a_hit_uses_the_matched_app_for_its_name_and_actions() {
        let st = state();
        let app = App { id: "notes".into(), name: "Notes".into(), target: r"C:\Notes\notes.exe".into(), remove: Remove::Entry(Default::default()), ..Default::default() };
        let h = app_hit(&st, &app, 100);
        assert_eq!(h.title, app.name);
        assert!(h.more.iter().any(|m| matches!(&m.2, Act::Reveal(path) if path == &app.target)));
        assert!(h.more.iter().any(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == &app.id)));
    }
    #[test]
    fn what_was_chosen_before_comes_first() {
        let mut st = state();
        let first = |st: &State, q: &str| results(st, q)[0].title.clone();
        assert_eq!(first(&st, "not"), "Notion");
        let chosen = results(&st, "not").into_iter().find(|h| h.title == "Notepad").unwrap();
        st.habits.learn("not", habit(&chosen).unwrap(), 1);
        assert_eq!((first(&st, "not"), first(&st, "no"), first(&st, "noti")), ("Notepad".into(), "Notepad".into(), "Notion".into()));
        assert!(results(&st, "zzzz").iter().all(|h| habit(h).is_none()), "the web is not remembered");
    }
    #[test]
    fn settings_answer_to_what_people_call_them() {
        let st = state();
        for (q, name) in [
            ("dark mode", "Colours"),
            ("resolution", "Display"),
            ("add or remove", "Installed apps"),
            ("bitlocker", "Device encryption"),
            ("environment var", "Advanced system settings"),
            ("restore point", "Create a restore point"),
            ("time zone", "Date and time"),
        ] {
            let found: Vec<_> = results(&st, q).into_iter().filter(|h| h.title == name).collect();
            assert!(found.len() == 1 && results(&st, q)[0].title == name, "{q}");
        }
        assert!(!results(&st, "rkm").iter().any(|h| h.title == "Colours"), "letters here and there are not enough");
    }
    #[test]
    fn a_page_is_found_with_windows_in_front() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        for (typed, page) in [
            ("windows recovery", "Recovery"),
            ("Windows restore point", "Create a restore point"),
            ("windows bluetooth", "Bluetooth and devices"),
            ("windows sound", "Sound"),
            ("windows update", "Windows Update"),
        ] {
            assert_eq!(first(typed), page, "{typed}");
        }
        assert!(!results(&st, "windows notepad").iter().any(|h| h.title == "Notepad"), "only what belongs to Windows");
    }
    #[test]
    fn a_program_is_found_by_its_file() {
        let mut st = state();
        for (id, name, target) in [("git", "Git CMD", r"C:\Git\git-cmd.exe"), ("cmd", "Eingabeaufforderung", r"C:\Windows\System32\cmd.exe"), ("chat", "Chat", r"C:\Chat\Update.exe")] {
            st.apps.push(App { id: id.into(), name: name.into(), target: target.into(), ..Default::default() });
        }
        for (q, name) in [("cmd", "Eingabeaufforderung"), ("CMD.exe", "Eingabeaufforderung"), ("git cmd", "Git CMD"), ("devmgmt.msc", "Device Manager"), ("diskmgmt", "Disk Management")] {
            assert_eq!(results(&st, q)[0].title, name, "{q}");
        }
        assert!(!results(&st, "update").iter().any(|h| h.title == "Chat"));
    }
    #[test]
    fn tools_of_windows_are_found_once() {
        let mut st = state();
        let hits = |st: &State| results(st, "device man").into_iter().filter(|h| h.title.starts_with("Device")).collect::<Vec<_>>();
        let found = hits(&st);
        assert!(matches!(&found[..], [Hit { act: Act::Url(u), .. }] if u.to_lowercase().ends_with(r"\system32\devmgmt.msc")), "by its full path");
        assert_eq!(habit(&found[0]), Some("devmgmt.msc"));
        // Some have it in their Start menu.
        (st.apps[0].name, st.apps[0].target) = ("Device Manager".into(), r"C:\Windows\system32\devmgmt.msc".into());
        assert!(matches!(&hits(&st)[..], [Hit { act: Act::Launch(_), .. }]));
    }
    #[test]
    fn what_win_x_offers_is_found_by_its_name() {
        let st = state();
        for name in [
            "Installed apps",
            "Power options",
            "Event Viewer",
            "About this PC",
            "Device Manager",
            "Network connections",
            "Disk Management",
            "Computer Management",
            "Services",
            "Task Manager",
            "Run",
            "Show desktop",
        ] {
            assert_eq!(results(&st, name)[0].title, name);
        }
    }
    #[test]
    fn hibernate_is_found_only_while_windows_has_it() {
        let mut st = state();
        let found = |st: &State| results(st, "hiber").iter().any(|h| matches!(h.act, Act::Session(Session::Hibernate)));
        assert!(!found(&st));
        st.can_hibernate = true;
        assert!(found(&st));
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(smooth_core::start::StartPins::from_bar(&["notepad".into()]));
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        let pins = st.cfg.bar.start_pins.as_mut().unwrap();
        use smooth_core::start::Tile;
        pins.set_pin("notion", true);
        pins.group(&Tile::App("notepad".into()), &Tile::App("notion".into()), "Tools");
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        st.cfg.bar.start_pins.as_mut().unwrap().set_pin("notepad", false);
        pins_changed(&mut st);
        assert!(can(&st, true) && !can(&st, false));
        assert!(st.results.iter().filter(|h| !matches!(h.act, Act::Launch(_))).all(|h| h.more.is_empty()));
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        // Nothing goes without a question.
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    /// Reads the sources, so that no text of the interface is forgotten.
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut all: Vec<String> = PAGES.iter().flat_map(|p| [p.0, p.1]).filter(|t| !t.is_empty()).map(String::from).collect();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    #[test]
    fn the_web_is_always_an_option() {
        assert!(results(&state(), "zzzz").iter().any(|h| matches!(&h.act, Act::Url(u) if u.contains("zzzz"))));
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        st.results = results(&st, "notep");
        st.results.push(file_hit(&smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false }));
        st.apps.retain(|a| a.id != "notepad");
        refresh(&mut st, "notep");
        assert!(!st.results.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(st.results.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
}
