//! What typing in Start finds.
use crate::state::*;
use crate::ui::g;
use crate::views::{start::ROWS, todo};
use smooth_core::calc::Sum;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::{calc, config, convert, memo, quickadd, search};
use std::cell::RefCell;

thread_local! {
    /// Names are the same from one key to the next.
    static NAMES: RefCell<search::Names> = RefCell::default();
}

/// Pages of Windows settings people look for, with words they might type.
const PAGES: &[(&str, &str, char)] = &[
    ("Display", "ms-settings:display", g::SCREEN),
    ("Sound", "ms-settings:sound", g::SPEAKER),
    ("Bluetooth and devices", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "ms-settings:network", g::NETWORK),
    ("Wallpaper", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "ms-settings:personalization-colors", g::BRUSH),
    ("Installed apps", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "ms-settings:startupapps", g::APPS),
    ("Windows Update", "ms-settings:windowsupdate", g::RESTART),
    ("Power and sleep", "ms-settings:powersleep", g::POWER),
    ("Storage", "ms-settings:storagesense", g::DISK),
    ("Mouse", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Keyboard", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "ms-settings:printers", g::FILE),
    ("Accounts", "ms-settings:yourinfo", g::PERSON),
    ("Privacy and security", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "windowsdefender:", g::SHIELD),
    ("Night light", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "ms-settings:taskbar", g::APPS),
    ("About this PC", "ms-settings:about", g::INFO),
];

/// What Enter does with it.
pub fn verb(act: &Act) -> &'static str {
    match act {
        Act::Copy(_) => tr("Copy"),
        Act::Todo(OnTodo::Add(_)) | Act::Memo(OnMemo::Write(_)) => tr("Add"),
        _ => tr("Open"),
    }
}
fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, kind, more: vec![], score }
}

pub fn app_hit(st: &State, id: &str, score: i32) -> Hit {
    let key = st.cfg.bar.icons.get(id).cloned().unwrap_or(id.into());
    let game = id.starts_with("steam:");
    let mut h = hit(&st.app_name(id), "", IconRef::App(key), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = with_app(st, id).concat();
    h
}
/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let a = st.app(id);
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
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(place(st, id));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let start = crate::views::start::pinned(st).iter().any(|p| p == id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    let bar = st.pins().iter().any(|p| p == id);
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match st.app(id).map_or(&Remove::No, |a| &a.remove) {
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
    let is = calc::show_in(s.is, st.look.comma);
    hit(&is, &s.text, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(is.clone()), score)
}
/// A length, a weight or whatever else it is, in another unit. The number alone goes into a table.
fn converted(st: &State, q: &str) -> Option<Hit> {
    let american = st.cfg.weather.units == config::Units::Fahrenheit;
    let a = convert::read(q, st.look.comma, american).filter(|_| st.cfg.search.units)?;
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
    let sum = st.sums.read(q, st.look.comma);
    if let Some(s) = &sum {
        v.push(answer(st, s, 1000));
        // The ones before it are of use too, but not more than a file.
        v.extend(earlier(st, "", 5, 59).into_iter().filter(|h| h.sub != s.text));
    }
    let converted = converted(st, q);
    let whole = sum.is_some() || converted.is_some();
    v.extend(converted);
    if let Some(signs) = q.strip_prefix('=') {
        // Whoever begins with it means nothing else.
        if !whole {
            v = earlier(st, signs, ROWS, 1000);
        }
        return v;
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let typed = search::Query::new(q);
    let score = |name: &str| NAMES.with_borrow_mut(|n| n.score(&typed, name));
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
        v.push(hit(&format!("{}: {}", name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    // Something already open or pinned is more likely to be meant.
    let known = |a: &smooth_platform::apps::App| st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
    let mut apps: Vec<_> = st.apps.iter().filter_map(|a| Some((score(&a.name)? + known(a), a))).collect();
    // One letter is in most of them, and nobody sees more than the best.
    apps.sort_by_key(|(s, a)| order(*s, &a.name));
    v.extend(apps.into_iter().take(ROWS).map(|(s, a)| app_hit(st, &a.id, s)));
    let commands: [(&'static str, char, Act); 28] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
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
        ("Task Manager", g::SPEED, Act::Url("taskmgr.exe".into())),
        ("Weather", g::SUN, Act::Open(What::Weather)),
    ];
    for (name, glyph, act) in commands {
        let off = match &act {
            Act::Phone(_) => st.phone.ready().is_none(),
            Act::Discord(_) => st.discord.room().is_none(),
            Act::Open(What::Discord(_)) => st.cfg.discord.app.is_empty() && !st.cfg.discord.window,
            _ => name == "Weather" && st.weather.is_none(),
        };
        if off {
            continue;
        }
        if let Some(s) = score(tr(name)).max(score(name)) {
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
    for (name, url, glyph) in PAGES {
        if let Some(s) = score(tr(name)).max(score(name)) {
            v.push(hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), Act::Url(url.to_string()), s - 45));
        }
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = score(&w.title).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    let e = st.cfg.search.engine;
    v.push(hit(q, &tr("Search with {}").replace("{}", e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(e.url(q)), 40));
    sort(&mut v);
    v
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
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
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
            let s = st.sums.read(q, false).unwrap();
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
        assert!(st.sums.read("5 mi in km", false).is_none(), "it is no calculation to go on with");
        st.cfg.weather.units = config::Units::Fahrenheit;
        assert_eq!((first(&st, "20 °C").0.as_str(), first(&st, "72f").2 == "Result"), ("68 °F", false));
        // More than one app has a five and an "mi" in its name.
        st.cfg.weather.units = config::Units::Celsius;
        st.apps.push(smooth_platform::apps::App { id: "office".into(), name: "5 Mi".into(), ..Default::default() });
        assert_eq!(first(&st, "5 mi").0, "8.04672 km");
        st.cfg.search.units = false;
        assert_ne!(first(&st, "5 mi in km").2, "Result");
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(vec!["notepad".into()]);
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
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
        let mut all: Vec<String> = PAGES.iter().map(|p| p.0.to_string()).collect();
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
