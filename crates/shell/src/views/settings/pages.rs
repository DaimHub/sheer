//! What stands on each page of the settings.
use super::*;

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub(super) fn name_of(at: Perch) -> &'static str {
    match at {
        Perch::Bar => tr("On the bar, with the date"),
        Perch::TopLeft => tr("Top left"),
        Perch::Top => tr("At the top"),
        Perch::TopRight => tr("Top right"),
        Perch::BottomLeft => tr("Bottom left"),
        Perch::Bottom => tr("At the bottom"),
        Perch::BottomRight => tr("Bottom right"),
    }
}

/// What a shortcut is for.
pub fn does(d: Does) -> &'static str {
    match d {
        Does::Start => tr("Start and search"),
        Does::Search => tr("Search"),
        Does::Quick => tr("Quick settings"),
        Does::Notifications => tr("Notifications"),
        Does::Tray => tr("Apps in the background"),
        Does::Clips => tr("What you copied"),
        Does::Sound => tr("Sound"),
        Does::App => tr("Open or switch to an app on the bar"),
        Does::NewWindow => tr("New window of that app"),
        Does::Space => tr("Open or create a space"),
        Does::Sums => tr("Calculations"),
        Does::Todo => tr("What is to be done"),
        Does::Mail => tr("Mails"),
        Does::Downloads => tr("Downloads"),
        Does::Memos => tr("Notes"),
        Does::Phone => tr("Phone"),
        Does::Call => tr("Call in Discord"),
        Does::Mute => tr("Microphone on or off during such a call"),
        Does::Tile => tr("Arrange windows"),
        Does::TileWay => tr("Arrange them in another way"),
        Does::Focus => tr("Go to the arranged window beside it"),
        Does::Swap => tr("Swap an arranged window with its neighbour"),
        Does::Size => tr("Give it more room, or less"),
    }
}
/// The keys for something, where they are only named.
fn known(st: &State, d: Does) -> String {
    st.keys_for(d).map_or(tr("No keys lead there").into(), |k| format!("{k} · {}", does(d)))
}
/// A word about an island whose name does not say it all.
fn shows(i: Island) -> &'static str {
    match i {
        Island::Ai => tr("Your limits, and a light when it needs you"),
        Island::Github => tr("How much you have contributed"),
        Island::Mail => tr("How many mails are not read yet"),
        Island::Phone => tr("How full its battery is, and whether something has come"),
        Island::Discord => tr("Only during a call"),
        _ => "",
    }
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => "Claude",
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Mail => tr("Mails"),
        Island::Phone => tr("Phone"),
        Island::Discord => "Discord",
        Island::ShowDesktop => tr("Show desktop"),
    }
}

fn sign_name(s: Sign) -> &'static str {
    match s {
        Sign::Mark => tr("Menu of the bar"),
        Sign::App => tr("The app in front"),
        Sign::Title => tr("Title of its window"),
        Sign::Music => tr("Music"),
        Sign::Home => tr("Home and notifications"),
        Sign::Weather => tr("Weather"),
        Sign::Quick => tr("Network, sound and battery"),
        Sign::Clock => tr("Date and time"),
        s => s.island().map_or("", island_name),
    }
}

/// What stands on a page.
pub(super) fn rows(l: &mut List, p: Page) {
    match p {
        Page::General => general(l),
        Page::Look => look(l),
        Page::Bar => bar(l),
        Page::Islands => islands(l),
        Page::Top => top(l),
        Page::Home => home(l),
        Page::Kept => kept(l),
        Page::Search => search(l),
        Page::Alerts => alerts(l),
        Page::Desk => windows(l),
        Page::Tiles => arranged(l),
        Page::Keys => keys(l),
        Page::Ai => claude(l),
        Page::Feeds => feeds(l),
        Page::Mail => mails(l),
        Page::Phone => phone_page(l),
        Page::Discord => discord_page(l),
        Page::About => about(l),
    }
}

fn general(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("When the PC starts"));
    l.switch(tr("Open Sheer when Windows starts"), tr("Right after you sign in"), st.autostart, Act::Autostart(!st.autostart));
    match st.other {
        Some(o) if o.gone => l.button(&tr("{} has ended").replace("{}", o.name), tr("The taskbar and the keys are free"), tr("Take them"), Act::TakePlace),
        Some(o) => drop(l.row(&tr("Beside {}").replace("{}", o.name), tr("It keeps the taskbar and the keys"), 0.0)),
        None => {}
    }
    l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
    l.section(tr("Language and time"));
    let all = smooth_core::i18n::locales();
    let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
    let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
    l.select(tr("Language"), "", label, widest, Menu::Language);
    l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
    l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
    l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
    l.section(tr("Stop"));
    let after = st.other.filter(|o| !o.gone).map(|o| tr("{} stays as it is").replace("{}", o.name));
    l.button(&tr("Quit {}").replace("{}", smooth_core::APP), after.as_deref().unwrap_or(tr("The Windows taskbar comes back at once")), tr("Quit"), Act::Quit);
}

/// What the glass can be coloured with.
fn colours(l: &List) -> Vec<Swatch> {
    let look = &l.ui.st.cfg.look;
    let same = (look.accent != Look::NEUTRAL).then(|| (Look::ACCENT, l.ui.c.fill, "", tr("The bright colour")));
    let hues = ["#142a49", "#2c1d4a", "#0c3130", "#46182c", "#38270f"].map(hex);
    [("", COAL, "", tr("Neutral"))].into_iter().chain(hues).chain(same).collect()
}
fn look(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("Theme and size"));
    l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
    l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
    l.section(tr("Colours"));
    let windows = st.look.accent.map_or(st.accent, |c| readable(rgb(c)));
    let glass = colours(l);
    let sub = if l.ui.c.dark { tr("From this colour it fades to black") } else { tr("Only a trace of it in white glass") };
    swatches(l, tr("Colour of the glass"), sub, &glass, &cfg.look.glass_colour, |c| &mut c.look.glass_colour);
    let own = [
        (Look::NEUTRAL, l.ui.c.text, "", tr("Neutral")),
        (Look::EACH, l.ui.c.track, "", tr("One for each panel")),
        ("", st.accent, "A", tr("Like the wallpaper")),
        ("windows", windows, "W", tr("As in Windows")),
    ];
    let bright: Vec<_> = own.into_iter().chain(hue::ALL.iter().map(|h| hex(h))).collect();
    swatches(l, tr("Bright colours"), tr("Neutral keeps them to small signs"), &bright, &cfg.look.accent, |c| &mut c.look.accent);
    l.toggle(tr("Colour from the album cover"), tr("For the music, while it plays"), cfg.look.album_colour, |c| c.look.album_colour ^= true);
    l.section(tr("Glass"));
    l.pick(
        tr("Kind of glass"),
        tr("Frosted blurs what lies behind"),
        picks!(cfg.look.glass, look.glass; tr("Frosted") => Glass::Live, tr("See-through") => Glass::Clear, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
    );
    if cfg.look.glass != Glass::Solid {
        for (name, sub, tint, least, s) in [
            (tr("Transparency of the bar"), tr("How much shines through"), cfg.look.tint, Look::TINT_MIN, Slide::Tint),
            (tr("Transparency of the panels"), tr("Low keeps their colour over white windows"), cfg.look.deep(), cfg.look.panels_least(), Slide::Panels),
        ] {
            l.slider(name, sub, (1.0 - tint) / (1.0 - least), &percent(1.0 - tint), s);
        }
    }
    l.section(tr("Typeface"));
    let written = |name: &'static str| Act::Set(Rc::new(move |c| c.look.font = name.into()));
    let faces = [("Inter", ""), ("Windows", Look::WINDOWS_FONT)].map(|(name, font)| (name.to_string(), cfg.look.font == font, written(font)));
    l.choose(tr("Typeface"), tr("Inter comes along with Sheer"), &faces);
    l.field(tr("Another typeface"), tr("The name of one that is installed"), Field::Font, "Segoe UI");
    l.section(tr("Motion"));
    l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
    l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
    l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
    if !st.look.animations {
        l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
    }
    l.section(tr("Mouse pointers"));
    l.pick(
        tr("Set of pointers"),
        tr("Unchanged keeps yours"),
        picks!(cfg.look.pointers, look.pointers; tr("Unchanged") => Pointers::Windows, "Windows" => Pointers::Plain, tr("Dark") => Pointers::Dark, tr("Light") => Pointers::Light, tr("In colour") => Pointers::Bright),
    );
    if let Some(ink) = st.ink() {
        l.pick(
            tr("Size of the pointers"),
            tr("They follow the size set in Windows"),
            picks!(cfg.look.pointer_size, look.pointer_size; tr("Small") => PointerSize::Small, tr("Normal") => PointerSize::Normal, tr("Large") => PointerSize::Large),
        );
        pointers(l, ink);
    }
}

fn bar(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("Place"));
    match st.other {
        Some(o) => l.pick(tr("Place on the screen"), &tr("Beside {}").replace("{}", o.name), picks!(cfg.bar.beside, bar.beside; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top)),
        None => l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top)),
    }
    l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
    if cfg.bar.all_screens {
        l.pick(
            tr("Open apps"),
            tr("On the bar of each screen"),
            picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
        );
    }
    l.section(tr("Hiding"));
    l.pick(
        tr("Hide by itself"),
        tr("Touch the screen edge to bring it back"),
        picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
    );
    match cfg.bar.hide {
        Hide::Never if st.other.is_none() => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
        _ => {}
    }
    if st.hide() != Hide::Never || cfg.bar.status_bar && cfg.status.hide != Hide::Never {
        l.toggle(tr("Hold the pointer at the edge"), tr("If another screen begins there, so that the bar comes out. Keep pushing to get across"), cfg.bar.hold, |c| c.bar.hold ^= true);
        if cfg.bar.hold {
            l.pick(tr("How long it is held"), "", picks!(cfg.bar.hold_for, bar.hold_for; tr("Briefly") => Hold::Briefly, tr("Longer") => Hold::Longer));
        }
    }
    l.toggle(tr("Step aside for games"), tr("Hidden in full-screen games. Win and Alt+Tab stay as you set them"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
    match cfg.bar.hide {
        Hide::Never if st.other.is_some() => l.note(tr("Beside another program that has the taskbar, the bar leaves while a window reaches it. Touch the middle of the edge to bring it back.")),
        Hide::Never => {}
        Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The date still comes out for notifications, codes and the volume.")),
        Hide::Always => l.note(tr("The date still comes out for notifications, codes and the volume.")),
    }
    l.section(tr("Start button"));
    let own = cfg.bar.icons.contains_key(Bar::START);
    if !own {
        start_signs(l);
        // Only the first two have colours of their own.
        let sign = cfg.bar.start_sign;
        let coloured = matches!(sign, StartSign::Mark | StartSign::Drops);
        let itself = if sign == StartSign::Mark { smooth_core::mark::LIGHT[1] } else { l.ui.c.accent };
        let (itself, text) = (("", itself, "", tr("Its own colours")), (Look::NEUTRAL, l.ui.c.text, "", tr("Like the text")));
        let all = if coloured { vec![itself, text] } else { vec![("", text.1, "", text.3)] };
        let all: Vec<_> = all.into_iter().chain(hue::ALL.iter().map(|h| hex(h))).collect();
        // Who has chosen that of the text for one of those has the same with the others.
        let cur = if !coloured && cfg.bar.start_colour == Look::NEUTRAL { "" } else { &cfg.bar.start_colour };
        swatches(l, tr("Colour of the sign"), "", &all, cur, |c| &mut c.bar.start_colour);
    }
    let start = Bar::START.to_string();
    let (label, act) = if own { (tr("Original icon"), Act::ResetIcon(start)) } else { (tr("Change icon…"), Act::ChooseIcon(start)) };
    l.button(tr("A picture of your own"), tr("Instead of a sign, on the bar and the status bar"), label, act);
    l.section(tr("App icons"));
    if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
        let size = cfg.bar.icon_size;
        let slider = rect(q.right() - 198.0, q.cy() - 13.0, 132.0, 26.0);
        let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
        l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
        let color = l.ui.c.text;
        l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 13.0, 400, color);
    }
    l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
    l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
    l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
    l.toggle(tr("Turn the wheel over an app to change its volume"), tr("Only the sound of that app. The bar shows how loud it is"), cfg.bar.wheel_on_apps, |c| c.bar.wheel_on_apps ^= true);
    l.toggle(tr("Number the apps while the Windows key is held"), tr("The Windows key and that number open the app"), cfg.bar.numbers, |c| c.bar.numbers ^= true);
    for id in &cfg.bar.hidden_apps {
        let k = id.clone();
        l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
    }
    l.section(tr("Panels"));
    l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
}

fn islands(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    use Island::*;
    let groups = [(tr("Apps and services"), &[Ai, Mail, Phone, Discord, Github][..]), (tr("This PC"), &[Memory, Cpu, Disk, Network, ScreenTime]), (tr("Also there"), &[Wallpaper, ShowDesktop])];
    for (name, all) in groups {
        l.section(name);
        for i in all.iter().copied() {
            let on = cfg.bar.order.contains(&i);
            l.switch(island_name(i), shows(i), on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.bring(i) })));
            if i == Disk && on {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
        }
    }
    l.button(tr("Tray icons"), tr("Those with a pin stay on the bar"), tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
    l.note(tr("Drag islands along the bar to arrange them."));
}

fn top(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    use Sign::*;
    l.section(tr("Status bar"));
    l.toggle(tr("Status bar"), tr("Along the top: the app in front, signs, weather and time"), cfg.bar.status_bar, |c| c.bar.status_bar ^= true);
    if let Some(o) = st.other {
        l.note(&tr("While {} has the taskbar there is no status bar.").replace("{}", o.name));
    }
    if !cfg.bar.status_bar {
        return;
    }
    l.toggle(tr("Keep the date in the bar"), tr("With Home, weather, sound and network, as without a status bar"), cfg.status.date_in_bar, |c| c.status.date_in_bar ^= true);
    l.section(tr("Size"));
    let (h, range) = (cfg.status.height, StatusBar::HEIGHT_MAX - StatusBar::HEIGHT_MIN);
    l.slider(tr("Height"), tr("What is on it grows along"), (h - StatusBar::HEIGHT_MIN) / range, &format!("{} px", h as u32), Slide::TopHeight);
    l.section(tr("Glass"));
    let own = cfg.status.own_glass;
    l.toggle(tr("Glass like that of the bar"), tr("Without that it has a kind, a colour and a transparency of its own"), !own, |c| {
        // It begins with what it was like.
        if !c.status.own_glass {
            (c.status.glass, c.status.tint, c.status.glass_colour) = (c.look.glass, c.look.tint, c.look.glass_colour.clone());
        }
        c.status.own_glass ^= true;
    });
    if own {
        l.pick(
            tr("Kind of glass"),
            "",
            picks!(cfg.status.glass, status.glass; tr("Frosted") => Glass::Live, tr("See-through") => Glass::Clear, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
        );
        if cfg.status.glass != Glass::Solid {
            transparency(l, tr("Transparency of the status bar"), cfg.status.tint, Slide::TopTint);
        }
        let all = colours(l);
        swatches(l, tr("Colour of the glass"), "", &all, &cfg.status.glass_colour, |c| &mut c.status.glass_colour);
    }
    l.section(tr("Islands"));
    l.pick(
        tr("Islands behind the signs"),
        tr("One for each group, each side or each sign"),
        picks!(cfg.status.isles, status.isles; tr("None") => Isles::None, tr("Groups") => Isles::Parts, tr("Sides") => Isles::Sides, tr("Signs") => Isles::Signs),
    );
    if cfg.status.isles != Isles::None {
        transparency(l, tr("Transparency of the islands"), cfg.status.isles_tint, Slide::IslesTint);
    }
    let groups = [
        (tr("What is on it"), &[Mark, App, Title, Music, Home, Weather, Quick, Clock][..]),
        (tr("Apps and services"), &[Ai, Mail, Phone, Discord, Github, Tray]),
        (tr("This PC"), &[Cpu, Memory, Disk, Network, ScreenTime]),
    ];
    for (name, all) in groups {
        l.section(name);
        for s in all.iter().copied() {
            let now = cfg.status.side(s);
            let sides = [(tr("Off"), None), (tr("Left end"), Some(LEFT)), (tr("Middle"), Some(MIDDLE)), (tr("Right end"), Some(RIGHT))];
            let to = |side| Act::Set(Rc::new(move |c: &mut Config| c.status.bring(s, side)));
            l.choose(sign_name(s), "", &sides.map(|(name, side)| (name.to_string(), now == side, to(side))));
        }
    }
    if cfg.status.signs != StatusBar::default().signs {
        l.button(tr("As it was at first"), tr("The app in front at the left, the time at the right"), tr("Put back"), Act::Set(Rc::new(|c| c.status.signs = StatusBar::default().signs)));
    }
    l.note(tr("Drag what is on the status bar to arrange it."));
    l.section(tr("Hiding"));
    l.pick(
        tr("Hide by itself"),
        tr("Touch the screen edge to bring it back"),
        picks!(cfg.status.hide, status.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
    );
    if cfg.status.hide == Hide::Never {
        l.toggle(tr("Keep space for the status bar"), tr("Maximised windows begin below it"), cfg.status.reserve_space, |c| c.status.reserve_space ^= true);
    }
    if cfg.bar.all_screens {
        l.toggle(tr("On every screen"), tr("Otherwise only on the main one"), cfg.status.all_screens, |c| c.status.all_screens ^= true);
    }
}

fn transparency(l: &mut List, name: &str, tint: f32, s: Slide) {
    l.slider(name, tr("How much shines through"), (1.0 - tint) / (1.0 - Look::TINT_MIN), &percent(1.0 - tint), s);
}

fn home(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    // With the date only up there, the house is where somebody has put it.
    let house = !st.date_above() || cfg.status.side(Sign::Home).is_some();
    let way = match (house, st.keys_for(Does::Notifications)) {
        (true, Some(k)) => tr("With the house beside the date, or with {}").replace("{}", &k),
        (true, None) => tr("With the house beside the date").into(),
        (false, Some(k)) => tr("With {}. Its house is not on the status bar").replace("{}", &k),
        (false, None) => tr("Its house is not on the status bar").into(),
    };
    l.section(tr("How to get there"));
    l.button(tr("Open the home panel"), &way, tr("Open"), Act::Open(What::Home));
    l.section(tr("What it shows"));
    l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
    l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
    l.toggle(tr("Stash"), tr("What you copied last"), cfg.home.stash, |c| c.home.stash ^= true);
    l.toggle(tr("To do"), tr("With a day or a time you are reminded when it comes"), cfg.home.todo, |c| c.home.todo ^= true);
    l.toggle(tr("Notes"), "", cfg.home.memos, |c| c.home.memos ^= true);
    l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
    l.section(tr("Focus"));
    l.pick(tr("Length of the focus, in minutes"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
}

fn kept(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    l.section(tr("What you copied"));
    l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
    if cfg.feeds.clipboard {
        l.toggle(tr("Read what is written in pictures"), tr("A screenshot is found by its words, and they can be copied. It all happens on this PC"), cfg.feeds.written, |c| c.feeds.written ^= true);
        l.toggle(tr("Keep a picture on the screen"), tr("It floats above everything. The wheel changes its size, a double click closes it"), cfg.feeds.float, |c| c.feeds.float ^= true);
    }
    l.section(tr("Notes"));
    let folder = cfg.memos.folder.as_str();
    l.button(tr("Folder of the notes"), if folder.is_empty() { tr("With the settings, on this PC only") } else { folder }, tr("Choose"), Act::Memo(OnMemo::Choose));
    l.button(tr("They are plain text files, a notebook is a folder"), "", tr("Show the files"), Act::Memo(OnMemo::Folder));
    l.section(tr("Downloads"));
    l.toggle(tr("Follow downloads"), tr("How far they are, going by what the browsers on this PC write down"), cfg.downloads.follow, |c| c.downloads.follow ^= true);
    if cfg.downloads.follow {
        l.toggle(tr("Tell me when a file has come"), tr("A message says so. It can be opened or dragged from there"), cfg.downloads.tell, |c| c.downloads.tell ^= true);
    }
    let folder = cfg.downloads.folder.as_str();
    l.button(tr("Folder of the downloads"), if folder.is_empty() { tr("The one Windows has for them") } else { folder }, tr("Choose"), Act::Download(OnDownload::Choose));
}

fn search(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    l.section(tr("Search"));
    l.pick(tr("Search the web with"), "", picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave));
    l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
    l.toggle(tr("Remember calculations"), tr("An equals sign in the search lists them. They stay on this PC"), cfg.search.sums, |c| c.search.sums ^= true);
    l.toggle(tr("Convert units"), tr("“5 mi in km” or “72 °F”, worked out on this PC"), cfg.search.units, |c| c.search.units ^= true);
    l.toggle(tr("Find settings"), tr("Those of Sheer, by what they are called"), cfg.search.settings, |c| c.search.settings ^= true);
    l.section(tr("Start"));
    l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
    l.section(tr("Good to know"));
    l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
}

fn alerts(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("New notifications"));
    l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
    l.toggle(tr("Show new ones"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
    l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
    l.section(tr("Where they show"));
    l.perch(tr("While the bar is in sight"), false, cfg.alerts.place, |c| &mut c.alerts.place);
    l.perch(tr("While it is hidden"), true, cfg.alerts.place_hidden, |c| &mut c.alerts.place_hidden);
    l.button(tr("See what it looks like"), tr("On the screen with the pointer"), tr("Try it"), Act::Sample);
    l.section(tr("Codes and screenshots"));
    l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
    l.toggle(tr("Screenshots"), tr("They wait beside the date for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
    if cfg.alerts.shots {
        l.pick(
            tr("For how long"),
            tr("Not counting the time you look at one"),
            picks!(cfg.alerts.shot_seconds, alerts.shot_seconds; tr("6 s") => 6, tr("12 s") => 12, tr("30 s") => 30, tr("Until I close it") => 0),
        );
    }
    l.section(tr("With Windows"));
    for id in &cfg.alerts.muted {
        let k = id.clone();
        l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
    }
    if st.notes_denied {
        l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
    }
    l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
}

fn windows(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    let c = &cfg.desk;
    let show = |s| Act::Desk(OnDesk::Show(s));
    l.section(tr("After a restart"));
    l.toggle(tr("Remember open windows"), tr("Apps, titles and places. They stay on this PC"), c.remember, |c| c.desk.remember ^= true);
    l.toggle(tr("Offer to reopen them"), tr("A message asks. Nothing opens by itself"), c.offer, |c| c.desk.offer ^= true);
    if let Some(d) = st.desks.kept.past.first() {
        l.button(tr("Last session"), &format!("{} · {}", desk::when(st, d.at), desk::windows(d.seats.len())), tr("Show"), show(Shelf::Past(0)));
    }
    l.section(tr("Spaces"));
    for s in &st.desks.spaces {
        l.button(&s.name, &format!("{} · {}", tr("Space {}").replace("{}", &s.slot.to_string()), desk::windows(s.desk.seats.len())), tr("Show"), show(Shelf::Space(s.slot)));
    }
    if let Some(n) = (1..10).find(|n| st.desks.space(*n).is_none()) {
        l.button(tr("New space"), tr("Keeps the windows that are open now, to open them together later"), tr("Create"), show(Shelf::New(n)));
    }
    l.section(tr("Keys"));
    l.button(tr("With the keyboard"), &known(st, Does::Space), tr("Shortcuts"), Act::Open(What::Settings(Page::Keys)));
}

fn arranged(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    let t = &st.tiles;
    l.note(tr("The windows of a screen lie side by side, as in Hyprland: a new one takes half of the place of the one in front. Drag one onto another to swap them or to go beside it, or pull an edge to give it more room."));
    l.section(tr("Screens"));
    for (n, (key, [w, h])) in t.screens.iter().enumerate() {
        let of = t.of(key);
        let title = if t.screens.len() > 1 { tr("Screen {}").replace("{}", &(n + 1).to_string()) } else { tr("Arrange the windows").to_string() };
        let how = if of.on { tr("New windows find their place by themselves") } else { tr("Windows stay where you put them") };
        l.switch(&title, &format!("{w} × {h} · {how}"), of.on, Act::Tile(OnTile::Switch(n)));
    }
    l.section(tr("How they lie"));
    l.button(tr("Layout"), tr("Halves as in Hyprland, one big window, columns or a grid"), tr("Choose"), Act::Tile(OnTile::Show));
    for (title, n, slide) in [(tr("Space between windows"), cfg.tiles.gap, Slide::Gap), (tr("Space at the edges of the screen"), cfg.tiles.at_edges(), Slide::Edge)] {
        l.slider(title, "", n as f32 / TilesCfg::GAP_MAX as f32, &format!("{n} px"), slide);
    }
    if cfg.bar.hide == Hide::Never {
        l.note(tr("They leave room for the bar. If it hides by itself, under Place and apps, they take the whole screen and it comes back at the edge."));
    } else {
        l.note(tr("The bar hides by itself, so they take the whole screen. Touch the edge to bring it back."));
    }
    l.section(tr("Movement and outline"));
    l.toggle(tr("Glide to their places"), tr("As fast as everything else, see Motion under Appearance"), cfg.tiles.glide, |c| c.tiles.glide ^= true);
    let none = (TilesCfg::NO_LINE, l.ui.c.track, "×", tr("None"));
    let lines: Vec<_> = [none, ("", st.deep.sign, "", tr("Like everything active"))].into_iter().chain(hue::ALL.iter().map(|h| hex(h))).collect();
    swatches(l, tr("Outline of the window in front"), "", &lines, &cfg.tiles.outline, |c| &mut c.tiles.outline);
    if cfg.tiles.outline != TilesCfg::NO_LINE {
        let (part, width) = (cfg.tiles.outline_part, cfg.tiles.outline_width);
        l.slider(tr("Opacity of the outline"), "", (part - TilesCfg::LINE_LEAST) / (1.0 - TilesCfg::LINE_LEAST), &percent(part), Slide::Line);
        l.slider(tr("Thickness of the outline"), "", (width - 1.0) / (TilesCfg::LINE_MAX - 1.0), &format!("{} px", width as u32), Slide::LineWidth);
    }
    l.section(tr("Keys"));
    l.button(tr("With the keyboard"), &known(st, Does::Tile), tr("Shortcuts"), Act::Open(What::Settings(Page::Keys)));
    if !cfg.tiles.free.is_empty() {
        l.section(tr("Apps whose windows stay where they are"));
        for id in &cfg.tiles.free {
            l.button(&st.app_name(id), "", tr("Arrange again"), Act::Tile(OnTile::Free(id.clone())));
        }
    }
}

fn keys(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.note(tr("Click on the keys of a shortcut, then press others. Esc leaves them, Backspace takes them away."));
    if let Some(o) = st.other.filter(|o| !o.gone) {
        l.note(&tr("While {} runs it has the usual keys. Those you choose here work all the same.").replace("{}", o.name));
    }
    l.section(tr("Open"));
    l.chord(Does::Start, "");
    if cfg.own_chord(Does::Start).is_some_and(|c| c != Some(Chord::WIN)) {
        let win = cfg.keys.win;
        let sub = match win {
            WinKey::Windows => tr("Opens the Start menu of Windows"),
            WinKey::Start => tr("Opens the same as your keys"),
            WinKey::Nothing => tr("Does nothing"),
        };
        l.pick(tr("The Windows key on its own"), sub, picks!(win, keys.win; "Windows" => WinKey::Windows, smooth_core::APP => WinKey::Start, tr("Nothing") => WinKey::Nothing));
    }
    let copied = if cfg.feeds.clipboard { "" } else { tr("Needs “Remember what I copy”, under Clipboard, notes, files") };
    [Does::Search, Does::Quick, Does::Notifications, Does::Tray, Does::Sound].into_iter().for_each(|d| l.chord(d, ""));
    l.section(tr("Clipboard, notes, files"));
    l.chord(Does::Clips, copied);
    [Does::Memos, Does::Todo, Does::Sums, Does::Downloads].into_iter().for_each(|d| l.chord(d, ""));
    l.section(tr("Apps and services"));
    [Does::Mail, Does::Phone, Does::Call, Does::Mute].into_iter().for_each(|d| l.chord(d, ""));
    l.section(tr("Your windows"));
    l.chord(Does::App, "");
    l.chord(Does::NewWindow, "");
    l.chord(Does::Space, tr("0 for the last session, 1–9 for the spaces"));
    [Does::Tile, Does::TileWay, Does::Focus, Does::Swap, Does::Size].into_iter().for_each(|d| l.chord(d, ""));
    l.section(tr("Always the same"));
    for (k, t) in [("Alt + Tab", tr("Switch windows")), (&format!("Ctrl + {}", tr("Enter")), tr("Open a result as administrator")), ("Esc", tr("Close"))] {
        l.key(t, k);
    }
    l.section(tr("Taken over from Windows"));
    l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
    l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
    if cfg.general.alt_tab {
        let shows = cfg.general.alt_tab_shows;
        l.pick(
            tr("Alt+Tab shows"),
            match shows {
                AltTab::Pictures => tr("A live picture of every window"),
                AltTab::Icons => tr("An icon for every window and the name of the chosen one"),
                AltTab::List => tr("The names of the windows and a large picture of the chosen one"),
            },
            picks!(shows, general.alt_tab_shows; tr("Pictures") => AltTab::Pictures, tr("Icons") => AltTab::Icons, tr("List") => AltTab::List),
        );
    }
    l.toggle(tr("Volume keys"), tr("The bar shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
    l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
}

fn claude(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("When it needs you"));
    l.pick(
        tr("Tell me"),
        if cfg.ai.tell == Agents::Off { "" } else { tr("With a message, and a light stays on") },
        picks!(cfg.ai.tell, ai.tell; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
    );
    if cfg.ai.tell != Agents::Off {
        if st.notes_denied {
            l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
        } else if st.claude_app().is_some() {
            l.row(tr("Claude app"), tr("Whatever it notifies you of counts: chats, Cowork, projects"), 0.0);
        }
        match st.claude.tells {
            true => l.button("Claude Code", tr("Connected: it says when it asks for something"), tr("Disconnect"), Act::Claude(OnClaude::Listen(false))),
            false => l.button("Claude Code", tr("In a terminal, an editor or the app. Adds hooks to its settings"), tr("Connect"), Act::Claude(OnClaude::Listen(true))),
        }
        l.note(tr("The Claude app does not say whether it asks something or has finished, so each of its notifications counts. They have to be on in its own settings."));
    }
    if st.found.t3.is_some() {
        l.pick(
            tr("Agents in T3 Code"),
            tr("A message tells, a click opens the thread"),
            picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
        );
    }
    l.section(tr("Where the numbers come from"));
    match st.found.t3 {
        Some(n) => {
            let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
            l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
        }
        None => {
            l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
        }
    }
    let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
        (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
        (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
        (false, _, true) => (Claude::Off, tr("Nothing is read")),
        _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
    };
    let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
    ways.retain(|w| w.1 != Claude::App || st.found.claude);
    l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(OnClaude::Limits(c)))).collect::<Vec<_>>());
    l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
    for (i, s) in cfg.ai.sources.iter().enumerate() {
        let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
        let sub = match st.found.own.get(i) {
            Some(0) => tr("No limits in there").to_string(),
            Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
            None => String::new(),
        };
        let gone = s.clone();
        l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
    }
    l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
    l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
    if !st.accounts.is_empty() {
        l.section(tr("Accounts"));
        for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
            let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
            let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
            let to = |s: Seat| -> Change {
                let id = p.id.clone();
                Rc::new(move |c: &mut Config| {
                    c.ai.accounts.insert(id.clone(), s);
                })
            };
            l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
        }
    }
    l.section(tr("On the bar"));
    l.pick(
        tr("How much to show"),
        tr("A click always shows everything"),
        picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
    );
    l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
    l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
    l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
}

fn feeds(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("Weather"));
    match &cfg.weather.town {
        Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
        None => {
            l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
            for t in st.towns.iter().take(6) {
                l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
            }
        }
    }
    l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
    l.section(tr("Calendars"));
    for (i, u) in cfg.feeds.calendars.iter().enumerate() {
        l.button(
            &short_url(u),
            tr("Refreshes every half hour"),
            tr("Remove"),
            Act::Set(Rc::new(move |c| {
                if i < c.feeds.calendars.len() {
                    c.feeds.calendars.remove(i);
                }
            })),
        );
    }
    l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
    l.section("GitHub");
    l.field(tr("User name"), tr("Shows public contributions of this user"), Field::Github, tr("User name"));
}

fn mails(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    let m = &st.mail;
    if !m.boxes.is_empty() {
        l.section(tr("Mailboxes"));
    }
    for b in &m.boxes {
        let address = b.of.address.clone();
        let new = b.letters.iter().filter(|x| !x.seen).count();
        let (how, again) = match &b.way {
            None => (tr("Connecting…").to_string(), false),
            Some(Ok(())) if new > 0 => (format!("{} · {}", tr("Connected"), plural(new as u64, "unread mail", "unread mails")), false),
            Some(Ok(())) => (tr("Connected").to_string(), false),
            Some(Err(t)) => (mail::trouble(t).0.to_string(), matches!(t, Trouble::Refused(_) | Trouble::NoKey)),
        };
        let drop = (tr("Remove"), Kind::Normal, Act::Mail(OnMail::Drop(address.clone())));
        if m.asks.as_ref() == Some(&address) {
            // Where the first click was there is now the one that changes nothing.
            l.buttons(&address, tr("Its password is forgotten as well"), vec![drop, (tr("Keep"), Kind::Quiet, Act::Mail(OnMail::Stay))]);
            continue;
        }
        let mut offers = vec![drop];
        if again {
            offers.insert(0, (tr("Sign in again"), Kind::Primary, Act::Mail(OnMail::Again(address.clone()))));
        }
        l.buttons(&address, &how, offers);
    }
    mailbox(l);
    if !m.boxes.is_empty() {
        l.section(tr("Notifications"));
        l.toggle(tr("Tell me about new mails"), tr("A message says who has written, and what about"), cfg.mail.tell, |c| c.mail.tell ^= true);
    }
}

fn phone_page(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("Your phone"));
    l.toggle(tr("Link a phone"), tr("With Android and the free app KDE Connect, in the same network"), cfg.phone.on, |c| c.phone.on ^= true);
    if !cfg.phone.on {
        l.note(tr("Its notifications, messages and calls then come up here, and files go both ways. All of it stays between the two, encrypted."));
        l.note(tr("Windows asks once whether this program may be reached in private networks. Without that a phone does not find this PC."));
        return l.button("KDE Connect", tr("By the KDE community, from Google Play or F-Droid"), tr("Get it"), Act::Url(APP.into()));
    }
    l.field(tr("Name of this PC"), tr("The phone shows it"), Field::PhoneName, &std::env::var("COMPUTERNAME").unwrap_or_default());
    phones(l);
    if !st.phone.all.is_empty() {
        l.section(tr("Notifications"));
        l.toggle(tr("Tell me what comes in on the phone"), tr("A message shows new notifications, and who is calling"), cfg.phone.tell, |c| c.phone.tell ^= true);
    }
}

fn discord_page(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    let d = &st.discord;
    let app = &cfg.discord.app;
    if app.is_empty() {
        l.section(tr("During a call"));
        l.toggle(tr("Buttons during a call"), tr("Microphone, sound and hang up. There is nothing to set up"), cfg.discord.window, |c| c.discord.window ^= true);
        l.note(tr("Sheer finds the buttons in the window of Discord and presses them without bringing it to the front. Of all the rest it only looks at the name of the room."));
        l.section(tr("Optional: who talks, volumes and devices"));
        l.note(tr("This Discord only tells an application that you have registered there yourself. It is free, and done once."));
        // Opening its page closes this one, so whatever is needed there comes first.
        l.button(tr("1. Copy this address for step 3"), ADDRESS, tr("Copy"), Act::Copy(ADDRESS.into()));
        l.button(tr("2. Create an application in Discord"), tr("Its name does not matter, for example Sheer"), tr("Open"), Act::Url(DESK.into()));
        l.row(tr("3. On its page OAuth2, add the address and switch on Public Client"), tr("The address goes under Redirects. Save both at the end"), 0.0);
        l.field(tr("4. Enter its Application ID here"), tr("From the page General Information"), Field::DiscordApp, "123456789012345678");
        let typed = st.draft(Field::DiscordApp);
        let (good, sub) = (app_id(typed).is_some(), tr("Discord then asks you whether you agree"));
        let sub = if good || typed.trim().is_empty() { sub } else { tr("An Application ID is a number with 17 to 20 digits") };
        return l.buttons(tr("5. Connect"), sub, vec![(tr("Connect"), if good { Kind::Primary } else { Kind::Normal }, Act::Submit(Field::DiscordApp))]);
    }
    l.section(tr("Connection"));
    let (title, sub) = discord::about(d);
    let drop = (tr("Remove"), Kind::Normal, Act::Discord(OnDiscord::Forget));
    if d.asks {
        // Where the first click was there is now the one that changes nothing.
        l.buttons(title, tr("The key for it is thrown away"), vec![drop, (tr("Keep"), Kind::Quiet, Act::Discord(OnDiscord::Stay))]);
    } else if discord::could_ask(d) {
        l.buttons(title, &sub, vec![(tr("Connect"), Kind::Primary, Act::Discord(OnDiscord::Connect)), drop]);
    } else {
        l.buttons(title, &sub, vec![drop]);
    }
    l.button(tr("Your application in Discord"), app, tr("Open"), Act::Url(format!("{DESK}/{app}/oauth2")));
    l.note(tr("What you change from here lasts as long as the two are connected. After that Discord goes back to its own settings."));
}

fn about(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    let u = &st.update;
    let title = format!("{} {}", tr("Version"), Version::own());
    l.section(smooth_core::APP);
    let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
    match (&u.stage, u.newer()) {
        (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
        (_, Some(r)) => l.button(&title, &tr("Sheer {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
        (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
        (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
        (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
        (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
    }
    l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
    let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
    l.button(tr("The file that runs"), &exe, tr("Show"), Act::Reveal(exe.clone()));
    l.button(tr("Your data"), tr("Settings, notes and what you copied"), tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
    l.section(tr("Free software"));
    let page = |repo: &str, rest: &str| Act::Url(format!("https://github.com/{repo}{rest}"));
    l.button(tr("Source code"), tr("Yours to use, to change and to pass on"), tr("Open"), page(SOURCE, ""));
    l.button(&format!("Smooth {}", smooth_core::BASE), tr("By fursonek and others. Sheer is built on it"), tr("The original"), page(ORIGINAL, ""));
    l.button(tr("Licences"), tr("Of the typeface and of everything else in here"), tr("Open"), page(SOURCE, &format!("/blob/v{}/THIRD-PARTY.md", Version::own())));
    l.note(tr("Free software under the GPL 3.0 licence, written with the typeface Inter. An independent project, not connected with Microsoft."));
    l.section(tr("What stays here"));
    l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
    l.note(tr("Login codes are forgotten when Sheer closes, unless you pin one. Notifications are only read while the home panel, messages or login codes need them."));
    l.section(tr("What goes online"));
    l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
    l.note(tr("If you add a mailbox, its server is asked for new mails. The password is in the vault of Windows, and nothing of the mails is written down on this PC."));
    l.note(tr("If you link a phone, the two talk to each other directly, without the internet. Nothing of its messages and notifications is written down on this PC."));
    l.note(tr("During a call in Discord its buttons and the name of the room are read off its window. Nothing of that is written down or leaves this PC."));
    l.note(tr("If you connect Discord, only the program on this PC is talked to. Its server hands out the key for that, which is in the vault of Windows, and the pictures of those in a call."));
}

/// Everything it takes to look into a mailbox, one thing after the other.
fn mailbox(l: &mut List) {
    let st = l.ui.st;
    let (m, form) = (&st.mail, &st.mail.form);
    let address = st.draft(Field::MailAddress).trim();
    l.section(if m.inbox(address).is_some() { tr("Sign in again") } else { tr("Add a mailbox") });
    l.field(tr("Address"), "", Field::MailAddress, tr("name@example.org"));
    if domain(address).is_none() {
        return l.note(tr("Gmail, iCloud, Yahoo and all others that can be read with IMAP. Outlook and Hotmail take no passwords from other programs, so they cannot be added yet."));
    }
    let of = form.service;
    if of.is_some_and(|s| s.host.is_empty()) {
        return l.note(tr("Microsoft has this mailbox, and takes no passwords from other programs any more. It cannot be added yet."));
    }
    l.field(tr("Server"), tr("Only this one gets to know the password"), Field::MailServer, "imap.example.org");
    if let Some(s) = of.filter(|s| !s.keys.is_empty()) {
        let sub = if s.name == "Gmail" { tr("Google makes one once sign-in in two steps is switched on") } else { tr("You make one on the page of your account") };
        l.button(&tr("{} wants a password only for this program").replace("{}", s.name), sub, tr("Make one"), Act::Url(s.keys.into()));
    }
    l.field(tr("Password"), tr("It is kept in the vault of Windows"), Field::MailKey, "");
    if of.is_none() && (matches!(form.trouble, Some(Trouble::Refused(_))) || !st.draft(Field::MailUser).is_empty()) {
        l.field(tr("Name to sign in with"), tr("If it is not the address"), Field::MailUser, address);
    }
    let (title, sub) = match &form.trouble {
        Some(t) => mail::trouble(t),
        None if form.trying => (tr("Connecting…"), st.draft(Field::MailServer).trim().to_string()),
        None => (tr("The mails stay where they are"), tr("The latest ones are shown here, and nothing of them is written down").to_string()),
    };
    l.buttons(title, &sub, vec![(tr("Connect"), if form.trying { Kind::Normal } else { Kind::Primary }, Act::Submit(Field::MailKey))]);
}

/// Where the app for the phone comes from.
const APP: &str = "https://kdeconnect.kde.org/download.html";

/// The phones that are linked, and those that could be.
fn phones(l: &mut List) {
    let p = &l.ui.st.phone;
    let on = |a: OnPhone| Act::Phone(a);
    let (friends, others): (Vec<_>, Vec<_>) = p.near.iter().partition(|n| n.pairing == Pairing::Done);
    if !friends.is_empty() {
        l.section(tr("Linked devices"));
    }
    for n in friends {
        let drop = (tr("Remove"), Kind::Normal, on(OnPhone::Forget(n.id.clone())));
        if p.asks.as_ref() == Some(&n.id) {
            // Where the first click was there is now the one that changes nothing.
            l.buttons(&n.name, tr("The phone forgets this PC as well"), vec![drop, (tr("Keep"), Kind::Quiet, on(OnPhone::Stay))]);
        } else {
            let how = match p.get(&n.id).filter(|_| n.here) {
                Some(x) => phone::how(x),
                None if n.old => tr("The app on it is too old for this. A newer one is in its store").into(),
                None => tr("Out of reach").into(),
            };
            l.buttons(&n.name, &how, vec![drop]);
            if p.ready().is_some_and(|x| x.id == n.id && x.silent() && !x.mute) {
                l.button(tr("No notifications yet"), tr("The phone may not be allowed to tell them"), tr("Ask again"), on(OnPhone::Beg));
                l.note(phone::leave());
            }
        }
    }
    l.section(tr("In your network"));
    for n in &others {
        let no = |label| (label, Kind::Normal, on(OnPhone::Answer(n.id.clone(), false)));
        match &n.pairing {
            Pairing::Asked(code) => l.buttons(&n.name, &tr("Accept there if it shows the code {}").replace("{}", code), vec![no(tr("Cancel"))]),
            Pairing::Asks(code) => {
                let yes = (tr("Accept"), Kind::Primary, on(OnPhone::Answer(n.id.clone(), true)));
                l.buttons(&n.name, &tr("Does it show the code {}?").replace("{}", code), vec![no(tr("Refuse")), yes]);
            }
            _ if n.old => drop(l.row(&n.name, tr("The app on it is too old for this. A newer one is in its store"), 0.0)),
            _ => {
                let sub = p.failed.as_ref().filter(|f| f.0 == n.id).map_or(tr("Not linked yet"), |f| phone::refusal(f.1));
                l.buttons(&n.name, sub, vec![(tr("Link"), Kind::Primary, on(OnPhone::Pair(n.id.clone())))]);
            }
        }
    }
    if others.is_empty() {
        l.button(tr("Looking for phones…"), tr("Open KDE Connect on the phone, in the same Wi-Fi"), tr("Search again"), on(OnPhone::Look));
    }
    if !p.all.is_empty() {
        // It has been done once, so it is known how.
        return;
    }
    if others.is_empty() {
        l.button("KDE Connect", tr("By the KDE community, from Google Play or F-Droid"), tr("Get it"), Act::Url(APP.into()));
    }
    l.button(tr("The phone is not found?"), tr("The firewall of Windows has to let this program be reached in private networks"), tr("Open"), Act::Url("firewall.cpl".into()));
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

/// A colour to choose: as the settings name it, how it looks, the letter on it and what it is called.
/// The signs that the Start button can have.
fn start_signs(l: &mut List) {
    const STEP: f32 = 36.0;
    let name = |s: StartSign| match s {
        StartSign::Mark => tr("Light behind glass"),
        StartSign::Drops => tr("Four drops"),
        StartSign::Dots => tr("Four dots"),
        StartSign::Grid => tr("Nine dots"),
        StartSign::Dot => tr("Dot"),
        StartSign::Ring => tr("Ring"),
        StartSign::Square => tr("Square"),
        StartSign::Lines => tr("Two lines"),
        StartSign::Arrow => tr("Arrow"),
        StartSign::Plus => tr("Plus"),
        StartSign::Magnifier => tr("Magnifier"),
    };
    let all = StartSign::ALL;
    let whole = all.len() as f32 * STEP - 4.0;
    let Some(q) = l.row(tr("Sign"), "", whole) else { return };
    let (c, cur) = (l.ui.c, l.ui.st.cfg.bar.start_sign);
    for (i, (s, name)) in all.iter().map(|s| (*s, name(*s))).enumerate() {
        let r = rect(q.right() - whole + i as f32 * STEP, q.cy() - 16.0, STEP - 4.0, 32.0);
        let v = l.ui.turns(("sign", name), s == cur);
        l.ui.p.fill(r, 10.0, c.track);
        l.ui.p.stroke(r, 10.0, 1.6, c.text.alpha(v));
        start_sign(l.ui.p, &c, s, None, r.center(27.0, 27.0));
        let spot = l.ui.spot(r, name, 10.0, Act::Set(Rc::new(move |c| c.bar.start_sign = s)));
        spot.role = Role::Radio(s == cur);
        spot.detail = tr("Start button").into();
        spot.tip = Some(name.to_string());
    }
}

type Swatch = (&'static str, Color, &'static str, &'static str);

fn hex(v: &'static str) -> Swatch {
    (v, Color::parse(v).unwrap_or(COAL), "", v)
}

/// What our pointers look like, some of them.
fn pointers(l: &mut List, ink: Ink) {
    use Pointer::*;
    const SHOWN: [Pointer; 9] = [Arrow, Hand, Text, Busy, Wait, Help, No, Move, Falling];
    let Some(r) = l.place(72.0, tr("Set of pointers"), "") else { return };
    let (st, scale) = (l.ui.st, l.ui.p.scale);
    let q = r.inset(ROW_PAD, 0.0);
    let step = q.w / SHOWN.len() as f32;
    for (i, b) in st.pointers(&SHOWN, ink, (32.0 * scale).round() as u32).iter().enumerate() {
        let to = rect(q.x + i as f32 * step, q.y, step, q.h).center(b.w as f32 / scale, b.h as f32 / scale);
        // On whole pixels, as Windows draws them.
        l.ui.p.image_fit(b, rect((to.x * scale).round() / scale, (to.y * scale).round() / scale, to.w, to.h), 1.0);
    }
}
fn swatches(l: &mut List, title: &str, sub: &str, choices: &[Swatch], cur: &str, field: fn(&mut Config) -> &mut String) {
    const STEP: f32 = 31.0;
    let whole = choices.len() as f32 * STEP - 5.0;
    let Some(q) = l.row(title, sub, whole) else { return };
    let c = l.ui.c;
    for (i, (value, col, letter, name)) in choices.iter().enumerate() {
        let r = rect(q.right() - whole + i as f32 * STEP, q.cy() - 13.0, 26.0, 26.0);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, *col);
        if *value == Look::EACH {
            for (k, h) in [hue::SKY, hue::ROSE, hue::SUN, hue::MINT].into_iter().enumerate() {
                l.ui.p.circle(r.cx() + if k % 2 == 0 { -3.6 } else { 3.6 }, r.cy() + if k < 2 { -3.6 } else { 3.6 }, 2.9, h);
            }
        }
        l.ui.center(letter, r, 11.0, 600, smooth_core::color::ink(Color::WHITE));
        let v = l.ui.turns(("chosen", name), *value == cur);
        // A dark one would be lost on the glass.
        let line = c.line.mix(c.text, v);
        l.ui.p.ring(r.cx(), r.cy(), 9.6 + 3.0 * v, 0.8 + v, 1.0, line, line);
        let to = value.to_string();
        let s = l.ui.spot(r, name, 12.0, Act::Set(Rc::new(move |c| *field(c) = to.clone())));
        s.role = Role::Radio(*value == cur);
        s.detail = title.into();
        s.tip = (name != value).then(|| name.to_string());
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
