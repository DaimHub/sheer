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
        Does::System => tr("System tools"),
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

pub fn calendar_name(of: Calendar) -> &'static str {
    match of {
        Calendar::Off => tr("Off"),
        Calendar::Gregorian => tr("Gregorian calendar"),
        Calendar::Persian => tr("Persian calendar"),
        Calendar::Islamic => tr("Islamic calendar"),
        Calendar::Hebrew => tr("Hebrew calendar"),
        Calendar::Chinese => tr("Chinese lunar calendar"),
        Calendar::Vietnamese => tr("Vietnamese lunar calendar"),
        Calendar::Korean => tr("Korean lunar calendar"),
    }
}
/// A way to show the date is called what it looks like today.
pub fn date_name(st: &State, d: DateShows) -> String {
    if d == DateShows::Off {
        tr("Off").into()
    } else {
        st.bar_date(d)
    }
}
/// What there can be before the date while nothing is going on.
pub fn at_rest() -> [(AtRest, &'static str); 3] {
    [(AtRest::Nothing, tr("Nothing")), (AtRest::Greeting, tr("Greeting")), (AtRest::Words, tr("Your own words"))]
}
/// How much of the limits the bar can show.
pub fn details() -> [(Detail, &'static str); 5] {
    [(Detail::Rings, tr("Only rings")), (Detail::Apart, tr("A ring for each account")), (Detail::Numbers, tr("Numbers")), (Detail::Marks, tr("Symbols too")), (Detail::Names, tr("Names too"))]
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Desktops => tr("Virtual desktops"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Gpu => tr("Graphics card"),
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

/// The keys whose settings are on a page.
fn keys_of(p: Page) -> &'static [&'static str] {
    match p {
        Page::General => &[
            "general.replace_taskbar",
            "general.language",
            "general.clock",
            "general.week",
            "general.calendar",
            "general.second_calendar",
            "tools.task_manager",
            "tools.file_manager",
            "tools.settings",
        ],
        Page::Look => &[
            "look.theme",
            "general.size",
            "look.corners",
            "look.border",
            "look.glass_colour",
            "look.accent",
            "look.album_colour",
            "look.glass",
            "look.tint",
            "look.panels",
            "look.font",
            "look.animations",
            "look.style",
            "look.speed",
            "look.marquee",
            "look.saving",
            "look.pointers",
            "look.pointer_size",
        ],
        Page::Keys => &["keys.own", "keys.win", "general.win_key", "general.alt_tab", "general.media_keys", "switcher.same_app"],
        Page::Bar => &[
            "bar.edge",
            "bar.beside",
            "bar.distance",
            "bar.all_screens",
            "bar.screens",
            "bar.apps_on",
            "bar.hide",
            "bar.reserve_space",
            "bar.edge_glow",
            "bar.line",
            "bar.on_alert",
            "bar.hold",
            "bar.hold_for",
            "games.step_aside",
            "bar.backing",
            "bar.locked",
            "bar.floating_panels",
            "bar.scrolling",
            "bar.start_button",
            "bar.start_sign",
            "bar.start_colour",
        ],
        Page::Islands => &["bar.order", "bar.left", "bar.right", "bar.meters", "bar.disk", "bar.drive", "bar.adapter", "bar.bits", "bar.gpu", "bar.card", "bar.desktops", "bar.tray_arrow"],
        Page::Date => &[
            "date.order",
            "date.hidden",
            "date.devices",
            "date.keyboard",
            "date.size",
            "date.space",
            "date.colour",
            "date.plates",
            "date.click",
            "date.network_name",
            "date.volume_percent",
            "date.battery_percent",
            "date.keyboard_pill",
            "date.seconds",
            "date.date",
            "date.two_lines",
            "date.calendar",
            "pill.at_rest",
            "pill.brightness",
            "pill.changes",
            "pill.music",
            "pill.keys",
            "pill.progress",
            "pill.player",
            "pill.lyrics",
            "home.new_songs",
        ],
        Page::Apps => &[
            "bar.icon_size",
            "bar.magnify",
            "bar.growth",
            "bar.hop",
            "bar.round_icons",
            "bar.recycle_bin",
            "bar.middle_click_closes",
            "bar.numbers",
            "bar.several",
            "bar.wheel",
            "bar.marks",
            "bar.recent",
            "bar.titles",
            "bar.labels",
            "bar.jumps",
            "bar.badges",
            "bar.previews",
            "bar.peek",
            "general.alt_tab_shows",
            "switcher.place",
            "switcher.by_click",
            "switcher.this_screen",
        ],
        Page::Top => &[
            "bar.status_bar",
            "status.signs",
            "status.height",
            "status.own_glass",
            "status.glass",
            "status.glass_colour",
            "status.tint",
            "status.isles",
            "status.isles_tint",
            "status.all_screens",
            "status.hide",
            "status.reserve_space",
            "status.date_in_bar",
        ],
        Page::Search => &[
            "search.engine",
            "search.files",
            "search.everything",
            "search.sums",
            "search.units",
            "search.settings",
            "search.windows_start",
            "search.start_at",
            "search.start_size",
            "search.pinned",
            "search.recent",
            "search.places",
            "search.all_apps",
            "search.apps_as",
            "search.folders",
        ],
        Page::Home => &[
            "home.media",
            "home.timer",
            "home.stash",
            "home.todo",
            "home.memos",
            "home.notifications",
            "home.calendar",
            "home.focus_minutes",
            "home.break_minutes",
            "home.timers",
            "home.remind_minutes",
            "home.ring",
        ],
        Page::Quick => &["quick.tiles", "quick.percent", "quick.all_screens", "quick.chime", "quick.drives"],
        Page::Alerts => &[
            "alerts.do_not_disturb",
            "alerts.quiet_shared",
            "alerts.in_pill",
            "alerts.seconds",
            "alerts.over_full",
            "alerts.place",
            "alerts.place_hidden",
            "alerts.screen",
            "alerts.codes",
            "alerts.shots",
            "alerts.shot_seconds",
            "alerts.only_ours",
            "alerts.flashing",
        ],
        Page::Kept => &["feeds.clipboard", "feeds.written", "feeds.float", "feeds.skip_secrets", "feeds.forget_days", "feeds.remember", "downloads.follow", "downloads.tell"],
        Page::Tiles => &["tiles.gap", "tiles.edge", "tiles.glide", "tiles.outline", "tiles.outline_part", "tiles.outline_width"],
        Page::Desk => &["desk.remember", "desk.offer"],
        Page::Ai => &[
            "ai.tell",
            "alerts.agents",
            "alerts.copilot",
            "alerts.opencode",
            "ai.t3",
            "ai.claude",
            "ai.codex",
            "ai.ask_claude",
            "ai.ask_codex",
            "ai.orca",
            "ai.number",
            "ai.both",
            "ai.count",
            "ai.detail",
            "ai.grouped",
            "ai.warn",
        ],
        Page::Mail => &["mail.tell"],
        Page::Phone => &["phone.tell"],
        Page::Discord => &["discord.window"],
        Page::Feeds => &["weather.units", "weather.air"],
        Page::About => &["general.updates"],
    }
}
/// What starts over with a page and what that is called. With About it is everything that is on a page.
pub fn reset(p: Page) -> (&'static str, Vec<&'static str>) {
    match p {
        Page::About => (tr("Reset all settings"), Page::ALL.into_iter().flat_map(keys_of).copied().collect()),
        p => (tr("Reset this page"), keys_of(p).into()),
    }
}

/// What stands on a page.
pub(super) fn rows(l: &mut List, p: Page) {
    match p {
        Page::General => general(l),
        Page::Look => look(l),
        Page::Bar => bar(l),
        Page::Islands => islands(l),
        Page::Date => date(l),
        Page::Apps => apps(l),
        Page::Top => top(l),
        Page::Home => home(l),
        Page::Quick => quick(l),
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
    let there = if l.names.is_some() {
        // Start finds one of them, and not the same words for every page.
        p == Page::About
    } else {
        // While something is looked for this is done for every page, and then only what is found is worth the time.
        l.seeks.is_some() || l.ui.st.strays(p)
    };
    if there {
        l.apart();
        l.button(reset(p).0, tr("What you pinned, hid or named stays"), tr("Reset"), Act::Open(What::Menu(Menu::Reset(p))));
    }
}

fn general(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("When the PC starts"));
    if !st.installed {
        l.button(tr("Install Sheer"), tr("Copies it to your programs and adds it to Start and to Installed apps"), tr("Install"), Act::Install);
    }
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
    let widest = l.widest(all.iter().map(|l| l.name()).chain([tr("Auto")]));
    l.select(tr("Language"), "", label, widest, Menu::Language);
    l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
    l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
    let [monday, saturday, sunday] = [0, 5, 6].map(|w| capital(weekday_alone(w)));
    l.pick(tr("First day of the week"), "", picks!(cfg.general.week, general.week; tr("Automatic") => Week::Auto, &monday => Week::Monday, &saturday => Week::Saturday, &sunday => Week::Sunday));
    let widest = l.widest(Calendar::ALL.iter().map(|of| calendar_name(*of)));
    l.select(tr("Calendar"), "", calendar_name(cfg.general.calendar), widest, Menu::Calendar);
    // The one in use already is no second one.
    let second = Some(cfg.general.second_calendar).filter(|of| *of != cfg.general.calendar).unwrap_or(Calendar::Off);
    l.select(tr("Second calendar"), tr("Such as lunar days, below those of the month"), calendar_name(second), widest, Menu::SecondCalendar);
    // The three programs of Windows another one can take the place of.
    l.section(tr("Programs"));
    for (t, title) in [(Tool::TaskManager, tr("Task Manager")), (Tool::Files, tr("File manager")), (Tool::Settings, tr("Windows settings"))] {
        match cfg.tools.chosen(t) {
            Some(p) => l.button(title, p, tr("Reset"), Act::Set(Rc::new(move |c| c.tools.slot(t).clear()))),
            None => l.button(title, tr("The one that comes with Windows"), tr("Choose"), Act::ChooseTool(t)),
        }
    }
    l.section(tr("Stop"));
    let after = st.other.filter(|o| !o.gone).map(|o| tr("{} stays as it is").replace("{}", o.name));
    l.button(&tr("Quit {}").replace("{}", smooth_core::APP), after.as_deref().unwrap_or(tr("The Windows taskbar comes back at once")), tr("Quit"), Act::Quit);
}

/// What the glass can be coloured with.
fn colours(l: &List) -> Vec<Swatch> {
    let look = &l.ui.st.cfg.look;
    let same = (look.accent != Look::NEUTRAL).then(|| (Look::ACCENT, l.ui.c.accent, "", tr("Accent")));
    let hues = ["#142a49", "#2c1d4a", "#0c3130", "#46182c", "#38270f"].map(hex);
    [("", COAL, "", tr("Neutral"))].into_iter().chain(hues).chain(same).collect()
}
fn look(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    // What would change nothing is not there, and the reason is.
    let own = st.contrast.is_none();
    l.section(tr("Theme, size and corners"));
    if own {
        l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
    } else {
        l.note(tr("A contrast theme is switched on in Windows, so its colours are used here too."));
    }
    let size = st.size.unwrap_or(cfg.general.size);
    l.slider(tr("Size"), "", (size - General::SIZE_MIN) / (General::SIZE_MAX - General::SIZE_MIN), &against(size / 100.0), Slide::Size);
    l.slider(tr("Round corners"), tr("Of the bars, the panels and everything on them"), cfg.look.corners / Look::CORNERS_MAX, &against(cfg.look.corners / 100.0), Slide::Corners);
    if own {
        l.pick(tr("Border"), tr("The thin line around the glass"), picks!(cfg.look.border, look.border; tr("Off") => Border::Off, tr("Normal") => Border::Normal, tr("Clearer") => Border::Clear));
        l.section(tr("Colours"));
        let windows = st.look.accent.map_or(st.accent, |c| readable(rgb(c)));
        let glass = colours(l);
        let sub = if l.ui.c.dark { tr("From this colour it fades to black") } else { tr("Only a trace of it in white glass") };
        swatches(l, tr("Colour of the glass"), sub, &glass, &cfg.look.glass_colour, |c| &mut c.look.glass_colour);
        let known = [
            (Look::NEUTRAL, l.ui.c.text, "", tr("Neutral")),
            (Look::EACH, l.ui.c.track, "", tr("One for each panel")),
            ("", st.accent, "A", tr("Automatic")),
            ("windows", windows, "W", tr("As in Windows")),
        ];
        let bright: Vec<_> = known.into_iter().chain(hue::ALL.iter().map(|h| hex(h))).collect();
        swatches(l, tr("Accent"), tr("Automatic follows the wallpaper"), &bright, &cfg.look.accent, |c| &mut c.look.accent);
        l.toggle(tr("Colour from the album cover"), tr("For the music, while it plays"), cfg.look.album_colour, |c| c.look.album_colour ^= true);
        l.section(tr("Glass"));
        if st.look.transparency {
            l.pick(
                tr("Kind of glass"),
                tr("Frosted blurs what lies behind"),
                picks!(cfg.look.glass, look.glass; tr("Frosted") => Glass::Live, tr("See-through") => Glass::Clear, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
        } else {
            l.note(tr("Transparency effects are switched off in Windows, so the glass is solid."));
        }
        if st.look.transparency && cfg.look.glass != Glass::Solid {
            for (name, sub, tint, least, s) in [
                (tr("Transparency of the bar"), tr("How much shines through"), cfg.look.tint, Look::TINT_MIN, Slide::Tint),
                (tr("Transparency of the panels"), tr("Low keeps their colour over white windows"), cfg.look.deep(), cfg.look.panels_least(), Slide::Panels),
            ] {
                l.slider(name, sub, (1.0 - tint) / (1.0 - least), &percent(1.0 - tint), s);
            }
        }
        if st.look.transparency && cfg.look.glass == Glass::Live && st.saving() {
            l.note(tr("Power is being saved, so the glass is made from the wallpaper for now."));
        }
    }
    l.section(tr("Typeface"));
    let written = |name: &'static str| Act::Set(Rc::new(move |c| c.look.font = name.into()));
    let faces = [("Windows", ""), ("Inter", Look::INTER)].map(|(name, font)| (name.to_string(), cfg.look.font == font, written(font)));
    l.choose(tr("Typeface"), tr("Inter comes along with Sheer"), &faces);
    let another = Some(cfg.look.another_font()).filter(|f| !f.is_empty()).unwrap_or(tr("Choose"));
    let widest = l.widest([another]).max(100.0);
    l.select(tr("Another typeface"), tr("One of those that are installed"), another, widest, Menu::Fonts);
    l.section(tr("Motion"));
    l.pick(tr("Animations"), "", picks!(cfg.look.animations, look.animations; tr("Like Windows") => Animations::Windows, tr("On") => Animations::On, tr("Off") => Animations::Off));
    if st.moves() {
        l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
        l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
        l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
    }
    l.pick(
        tr("Save power"),
        tr("Calmer, with the wallpaper as glass"),
        picks!(cfg.look.saving, look.saving; tr("Like Windows") => Saving::Windows, tr("Always") => Saving::Always, tr("Never") => Saving::Never),
    );
    if !st.moves() && cfg.look.animations == Animations::Windows {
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

/// The choice of the screen that the rest of the page is about, if it is one alone. What is looked for is found among the
/// settings for all of them.
fn only(l: &mut List) -> Option<String> {
    let st = l.ui.st;
    if st.choice().is_empty() {
        return None;
    }
    let widest = l.widest(st.choice().iter().map(|d| d.name.as_str()).chain([tr("All screens")]));
    l.select(tr("Settings for"), "", st.only().map_or(tr("All screens"), |d| &d.name), widest, Menu::Screens);
    st.only().filter(|_| l.seeks.is_none()).map(|d| d.key.clone())
}
/// Whether that screen has a bar. Returns what it is now.
fn has_bar(l: &mut List, key: &str) -> bool {
    let st = l.ui.st;
    let all: Vec<String> = st.displays.iter().map(|d| d.key.clone()).collect();
    let bars = st.cfg.bar.bars(&all.iter().map(|k| k.as_str()).collect::<Vec<_>>());
    let on = bars.iter().any(|n| all[*n] == key);
    let screen = key.to_owned();
    let toggle = Act::Set(Rc::new(move |c| c.bar.toggle_screen(&screen, &all.iter().map(|k| k.as_str()).collect::<Vec<_>>())));
    l.switch(tr("Bar on this screen"), if on && bars.len() == 1 { tr("One screen always keeps its bar") } else { "" }, on, toggle);
    on
}
fn hiding(l: &mut List, now: Hide, set: impl Fn(Hide) -> Change) {
    let items = [(tr("Never"), Hide::Never), (tr("When in the way"), Hide::Covered), (tr("Always"), Hide::Always)];
    l.pick(tr("Hide by itself"), tr("Touch the screen edge to bring it back"), &items.map(|(name, h)| (name, now == h, set(h))));
}
fn hiding_note(l: &mut List, now: Hide) {
    match now {
        Hide::Never if l.ui.st.other.is_some() => l.note(tr("Beside another program that has the taskbar, the bar leaves while a window reaches it. Touch the middle of the edge to bring it back.")),
        Hide::Never => {}
        Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The date still comes out for notifications, codes and the volume.")),
        Hide::Always => l.note(tr("The date still comes out for notifications, codes and the volume.")),
    }
}

fn bar(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    if let Some(key) = only(l) {
        if has_bar(l, &key) {
            let (now, all) = (cfg.bar.hide_on(&key), cfg.bar.hide);
            // What is like on the other screens goes on following them.
            hiding(l, now, |h| {
                let key = key.clone();
                Rc::new(move |c: &mut Config| c.bar.on_screen(&key, |s| s.hide = (h != all).then_some(h)))
            });
            hiding_note(l, now);
        }
        return;
    }
    let upright = st.edge().upright();
    l.section(tr("Place"));
    let edges = |now: Edge, set: fn(&mut Config) -> &mut Edge| {
        let all = [(tr("Bottom"), Edge::Bottom), (tr("Top"), Edge::Top), (tr("Left"), Edge::Left), (tr("Right"), Edge::Right)];
        all.map(|(name, e)| (name, now == e, Rc::new(move |c: &mut Config| *set(c) = e) as Change))
    };
    match st.other {
        Some(o) => l.pick(tr("Place on the screen"), &tr("Beside {}").replace("{}", o.name), &edges(cfg.bar.beside, |c| &mut c.bar.beside)),
        None => l.pick(tr("Place on the screen"), "", &edges(cfg.bar.edge, |c| &mut c.bar.edge)),
    }
    l.slider(tr("Distance from the edge"), "", cfg.bar.distance / Bar::DISTANCE_MAX, &format!("{} px", cfg.bar.distance as u32), Slide::Distance);
    l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
    if cfg.bar.all_screens {
        l.pick(
            tr("Open apps"),
            tr("On the bar of each screen"),
            picks!(cfg.bar.apps_on, bar.apps_on; tr("Every app") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
        );
    }
    l.section(tr("Hiding"));
    hiding(l, cfg.bar.hide, |h| Rc::new(move |c: &mut Config| c.bar.hide = h));
    if cfg.bar.hide == Hide::Never && st.other.is_none() {
        let ends = match cfg.bar.edge {
            Edge::Bottom => tr("Maximised windows end above it"),
            Edge::Top => tr("Maximised windows begin below it"),
            Edge::Left | Edge::Right => tr("Maximised windows end beside it"),
        };
        l.toggle(tr("Keep space for the bar"), ends, cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true);
    }
    // Beside another program that has the taskbar it leaves in any case, and one screen can differ from the others.
    let hides = st.other.is_some() || cfg.bar.hide != Hide::Never || st.choice().iter().any(|d| cfg.bar.hide_on(&d.key) != Hide::Never);
    if hides {
        l.toggle(tr("Glow at the screen edge"), "", cfg.bar.edge_glow, |c| c.bar.edge_glow ^= true);
        l.toggle(tr("Thin line while hidden"), tr("Shows where the bar comes out, and turns amber when a program wants you"), cfg.bar.line, |c| c.bar.line ^= true);
        l.toggle(tr("Come out when a program wants you"), tr("And stay until you have looked at it"), cfg.bar.on_alert, |c| c.bar.on_alert ^= true);
    }
    if hides || cfg.bar.status_bar && cfg.status.hide != Hide::Never {
        l.toggle(tr("Hold the pointer at the edge"), tr("If another screen begins there, so that the bar comes out. Keep pushing to get across"), cfg.bar.hold, |c| c.bar.hold ^= true);
        if cfg.bar.hold {
            l.pick(tr("How long it is held"), "", picks!(cfg.bar.hold_for, bar.hold_for; tr("Briefly") => Hold::Briefly, tr("Longer") => Hold::Longer));
        }
    }
    l.toggle(tr("Step aside for games"), tr("Hidden in full-screen games. Win and Alt+Tab stay as you set them"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
    hiding_note(l, cfg.bar.hide);
    l.section(tr("Layout"));
    let (now, layout) = (cfg.bar.layout(), |to: Layout| -> Change { Rc::new(move |c: &mut Config| c.bar.arrange(to)) });
    l.pick(tr("Islands"), "", &[(tr("Middle"), Layout::Middle), (tr("As in Windows"), Layout::Windows)].map(|(name, to)| (name, now == Some(to), layout(to))));
    l.pick(
        tr("Background behind the bar"),
        tr("One strip of glass from side to side"),
        picks!(cfg.bar.backing, bar.backing; tr("Off") => Backing::Off, tr("When maximised") => Backing::Filled, tr("Always") => Backing::Always),
    );
    l.toggle(tr("Lock the layout"), tr("Islands and apps stay where they are"), cfg.bar.locked, |c| c.bar.locked ^= true);
    l.button(tr("Reset the layout"), tr("The islands you see at the start come back to their places"), tr("Reset"), Act::Set(Rc::new(|c| c.reset_layout())));
    if !upright {
        l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
    }
    l.pick(tr("Mouse wheel over the bar"), "", picks!(cfg.bar.scrolling, bar.scrolling; tr("Volume") => Scrolling::Volume, tr("Switch desktops") => Scrolling::Desktops));
    l.section(tr("Start button"));
    let shown = cfg.bar.start_button;
    // Without the key nothing else would open it.
    if cfg.general.win_key || !shown {
        l.toggle(tr("On the bar"), if shown { "" } else { tr("The Windows key still opens Start") }, shown, |c| c.bar.start_button ^= true);
    }
    // The status bar has it too.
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
}

fn apps(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    let upright = st.edge().upright();
    l.section(tr("On the bar"));
    l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
    l.pick(tr("Several windows of an app"), "", picks!(cfg.bar.several, bar.several; tr("Next one") => Several::Next, tr("Show all") => Several::Show, tr("An icon each") => Several::Apart));
    if cfg.bar.several == Several::Apart && !upright {
        l.toggle(tr("Titles next to the icons"), tr("While there is room for them"), cfg.bar.titles, |c| c.bar.titles ^= true);
    }
    l.pick(
        tr("Scrolling over an app"),
        if cfg.bar.wheel == Wheel::Volume { tr("Only the sound of that app. The bar shows how loud it is") } else { "" },
        picks!(cfg.bar.wheel, bar.wheel; tr("Off") => Wheel::Nothing, tr("Its windows") => Wheel::Windows, tr("Volume") => Wheel::Volume),
    );
    let n = cfg.bar.recent;
    l.slider(tr("Recently used apps"), "", n as f32 / Bar::RECENT_MAX as f32, &n.to_string(), Slide::Recent);
    l.toggle(tr("Recycle Bin"), tr("Behind the apps, to drop files on"), cfg.bar.recycle_bin, |c| c.bar.recycle_bin ^= true);
    l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
    if cfg.bar.several != Several::Apart {
        let which = picks!(cfg.bar.previews, bar.previews; tr("Always") => Previews::Always, tr("Several windows") => Previews::Several, tr("Off") => Previews::Never);
        l.pick(tr("Window previews"), tr("While pointing at an app"), which);
    }
    l.toggle(tr("Peek at windows"), tr("Shows a window while pointing at its preview, and the desktop at its button"), cfg.bar.peek, |c| c.bar.peek ^= true);
    l.toggle(tr("What apps offer in their menu"), tr("Recent folders and the like, on a right click"), cfg.bar.jumps, |c| c.bar.jumps ^= true);
    l.toggle(tr("Show badges on apps"), tr("Such as unread messages, or how far a copy is"), cfg.bar.badges, |c| c.bar.badges ^= true);
    l.toggle(tr("Number the apps while the Windows key is held"), tr("The Windows key and that number open the app"), cfg.bar.numbers, |c| c.bar.numbers ^= true);
    for id in &cfg.bar.hidden_apps {
        let k = id.clone();
        l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
    }
    l.section(tr("Icons of the apps"));
    let size = cfg.bar.icon_size;
    l.slider(tr("App icon size"), "", (size - Bar::ICON_SIZE_MIN) / (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN), &format!("{} px", size as u32), Slide::IconSize);
    l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
    if cfg.bar.magnify {
        l.slider(tr("How much they grow"), "", (cfg.bar.growth - Bar::GROWTH_MIN) / (Bar::GROWTH_MAX - Bar::GROWTH_MIN), &against(cfg.bar.growth), Slide::Growth);
    }
    if cfg.look.style == MotionStyle::Springy {
        l.toggle(tr("Let icons hop"), tr("On a click, while an app starts and when it wants attention"), cfg.bar.hop, |c| c.bar.hop ^= true);
    }
    l.toggle(tr("Round off square icons"), "", cfg.bar.round_icons, |c| c.bar.round_icons ^= true);
    l.pick(tr("Marks under open apps"), "", picks!(cfg.bar.marks, bar.marks; tr("Dots") => Marks::Dots, tr("Lines") => Marks::Lines, tr("Off") => Marks::None));
    switcher(l);
    // Those that were chosen stay in the list while they are closed, or they could not be switched off.
    let closed = cfg.bar.always_show.iter().filter(|id| !st.left_out.iter().any(|a| a.0 == **id)).map(|id| (id, None));
    let left_out: Vec<_> = st.left_out.iter().map(|(id, why)| (id, Some(*why))).chain(closed).collect();
    if !left_out.is_empty() {
        l.section(tr("Always show"));
        l.note(tr("Windows of these apps stay out of the bar and Alt+Tab, as in Windows. Switch on the ones you miss."));
    }
    for (id, why) in left_out {
        let (k, on) = (id.clone(), cfg.bar.always_show.contains(id));
        let sub = match why {
            Some(Aside::Asked) => tr("Asks to be left out"),
            Some(Aside::ClickThrough) => tr("Lets clicks through"),
            None => "",
        };
        l.switch(&st.app_name(id), sub, on, Act::Set(Rc::new(move |c| if on { c.bar.always_show.retain(|x| *x != k) } else { c.bar.always_show.push(k.clone()) })));
    }
}

fn switcher(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    if !cfg.general.alt_tab {
        return;
    }
    l.section("Alt+Tab");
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
    l.pick(tr("Place on the screen"), "", picks!(cfg.switcher.place, switcher.place; tr("Middle") => SwitcherAt::Middle, tr("At the bar") => SwitcherAt::Bar));
    l.toggle(tr("Only windows of this screen"), tr("The one the pointer is on"), cfg.switcher.this_screen, |c| c.switcher.this_screen ^= true);
    l.toggle(tr("Choose only by click"), tr("Pointing at a window does not select it"), cfg.switcher.by_click, |c| c.switcher.by_click ^= true);
}

fn islands(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    if let Some(key) = only(l) {
        if !has_bar(l, &key) {
            return;
        }
        l.section(tr("On the bar of this screen"));
        for i in cfg.bar.islands().filter(|i| *i != Island::Status && (*i != Island::Tray || cfg.bar.has_tray())) {
            let (on, key) = (cfg.bar.is_on(i, &key), key.clone());
            let act = Act::Set(Rc::new(move |c: &mut Config| {
                c.bar.on_screen(&key, |s| {
                    s.without.retain(|x| *x != i);
                    s.without.extend(on.then_some(i));
                })
            }));
            let here = st.only().is_some_and(|d| d.monitor == l.ui.ctx.monitor);
            let sub = if here { l.room(i, "") } else { "" };
            l.switch(island_name(i), sub, on, act);
        }
        return;
    }
    use Island::*;
    let groups = [
        (tr("On the bar"), &[Apps, Status, Tray][..]),
        (tr("Apps and services"), &[Ai, Mail, Phone, Discord, Github]),
        (tr("This PC"), &[Memory, Cpu, Gpu, Disk, Network, ScreenTime]),
        (tr("Also there"), &[Desktops, Wallpaper, ShowDesktop]),
    ];
    for (name, all) in groups {
        l.section(name);
        for i in all.iter().copied() {
            island(l, i);
        }
        if name == groups[2].0 && !st.edge().upright() && all.iter().any(|i| i.meter() && cfg.bar.zone(*i).is_some()) {
            // On an upright bar there is only room for the compact form.
            l.pick(
                tr("Meters"),
                tr("Memory, processor and the like"),
                picks!(cfg.bar.meters, bar.meters; tr("Full") => Meters::Full, tr("Compact") => Meters::Compact, tr("Only the number") => Meters::Number),
            );
        }
    }
    if !cfg.bar.locked {
        l.note(tr("Drag islands along the bar to arrange them."));
    }
    l.section(tr("Tray icons"));
    l.button(tr("Tray icons"), tr("Those with a pin stay on the bar"), tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
    l.toggle(tr("An arrow for the other tray icons"), tr("Opens them next to the bar instead of in quick settings"), cfg.bar.tray_arrow, |c| {
        c.bar.tray_arrow ^= true;
        c.bar.place_tray();
    });
}
/// Where one island is on the bar, and what it shows.
fn island(l: &mut List, i: Island) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    // The tray is there as soon as something is pinned to it.
    if i == Island::Tray && !cfg.bar.has_tray() {
        return;
    }
    let ends = match st.edge().upright() {
        true => [tr("Top"), tr("Bottom")],
        // Where one reads from right to left, the first group is on the right.
        false if st.rtl => [tr("Right"), tr("Left")],
        false => [tr("Left"), tr("Right")],
    };
    let now = cfg.bar.zone(i);
    let places = [(tr("Off"), None), (ends[0], Some(Zone::Left)), (tr("Middle"), Some(Zone::Middle)), (ends[1], Some(Zone::Right))];
    let places = places.into_iter().filter(|p| p.1.is_some() || !i.fixed() && i != Island::Tray);
    let places: Vec<_> = places.map(|(name, z)| (name, now == z, Rc::new(move |c: &mut Config| c.bar.put(i, z)) as Change)).collect();
    let sub = l.room(i, shows(i));
    l.pick(island_name(i), sub, &places);
    if now.is_none() {
        return;
    }
    match i {
        Island::Status => l.button(tr("What is on this island"), "", tr("Choose"), Act::Open(What::Settings(Page::Date))),
        Island::Disk => {
            l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            // Known since the island measures them.
            if st.stats.disks.len() > 1 {
                let all: Vec<_> = [tr("All together").to_string()].into_iter().chain(st.stats.disks.iter().map(|d| d.name())).collect();
                let widest = l.widest(all.iter().map(|n| n.as_str()));
                let name = match cfg.bar.drives(&st.stats.disks, |d| d.letter) {
                    [d] => d.name(),
                    _ => all[0].clone(),
                };
                l.select(tr("Drive"), "", &name, widest, Menu::Drive);
            }
        }
        Island::Network => {
            // Its name is known from the menu, and before that from measuring it.
            let id = &cfg.bar.adapter;
            let name = match st.adapters.iter().find(|a| a.id == *id) {
                _ if id.is_empty() => tr("Automatic"),
                Some(a) => &a.name,
                None if st.stats.adapter.is_empty() => tr("Not connected"),
                None => &st.stats.adapter,
            };
            let widest = l.widest([name]);
            l.select(tr("Network adapter"), "", name, widest, Menu::Adapter);
            let bytes = format!("{}{}", tr("MB"), tr("/s"));
            l.pick(tr("Speeds"), "", picks!(cfg.bar.bits, bar.bits; bytes.as_str() => false, tr("Mbps") => true));
        }
        Island::Gpu => {
            let (cards, card) = (st.cards(), cfg.bar.card.as_str());
            if cards.len() > 1 || !card.is_empty() {
                let name = match card {
                    "" => tr("Automatic"),
                    _ if cards.contains(&card) || cards.is_empty() => card,
                    _ => tr("Not connected"),
                };
                let widest = l.widest([name]);
                l.select(tr("Card to show"), "", name, widest, Menu::Card);
            }
            // One that was chosen may only be asleep.
            l.warn = cfg.bar.gpu == GpuShows::Temperature && card.is_empty() && st.stats.gpus.first().is_some_and(|g| g.celsius.is_none());
            let sub = if l.warn { tr("This card does not tell its temperature") } else { "" };
            l.pick(
                tr("On the graphics card island"),
                sub,
                picks!(cfg.bar.gpu, bar.gpu; tr("Load") => GpuShows::Load, tr("Video memory") => GpuShows::Memory, tr("Temperature") => GpuShows::Temperature),
            );
        }
        Island::Desktops => {
            l.pick(tr("On the desktops island"), "", picks!(cfg.bar.desktops, bar.desktops; tr("Dots") => smooth_core::config::Desks::Dots, tr("Numbers") => smooth_core::config::Desks::Numbers))
        }
        _ => {}
    }
}

/// What the island of the date is made of, and how that looks.
fn date(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("What is on this island"));
    let there: Vec<Piece> = cfg.date.order.iter().copied().filter(|p| pieces::useful(st, *p)).collect();
    for (i, p) in there.iter().enumerate() {
        piece(l, *p, i.checked_sub(1).map(|b| there[b]), there.get(i + 1).copied());
    }
    if (&cfg.date.order[..], &cfg.date.hidden[..]) != (&Piece::OWN[..], &[]) {
        let first = |c: &mut Config| (c.date.order, c.date.hidden) = (Piece::OWN.into(), vec![]);
        l.button(tr("As it was at first"), "", tr("Put back"), Act::Set(Rc::new(first)));
    }
    l.note(tr("While this page is open you can drag the signs on the island to arrange them."));
    buttons(l);
    l.section(tr("Appearance"));
    let part_of = |v: f32, (least, most): (f32, f32)| (v - least) / (most - least);
    l.slider(tr("Size"), "", part_of(cfg.date.size, Status::SIZE), &against(cfg.date.size / 100.0), Slide::PieceSize);
    l.slider(tr("Space between the signs"), "", part_of(cfg.date.space, Status::SPACE), &against(cfg.date.space / 100.0), Slide::PieceSpace);
    if st.contrast.is_none() {
        let accent = (cfg.look.accent != Look::NEUTRAL).then_some((Look::ACCENT, l.ui.c.accent, "", tr("Accent")));
        let known = [("", l.ui.c.text, "", tr("Like the text")), (Look::EACH, l.ui.c.track, "", tr("One for each sign"))];
        let all: Vec<_> = known.into_iter().chain(accent).chain(hue::ALL.iter().map(|h| hex(h))).collect();
        swatches(l, tr("Colour of the signs"), "", &all, &cfg.date.colour, |c| &mut c.date.colour);
    }
    l.toggle(tr("Round buttons behind the signs"), "", cfg.date.plates, |c| c.date.plates ^= true);
    l.section(tr("Network, sound and battery"));
    l.pick(tr("A click on a sign opens"), "", picks!(cfg.date.click, date.click; tr("Quick settings") => Opens::Quick, tr("Its own panel") => Opens::Own));
    if !st.edge().upright() {
        l.toggle(tr("Name of the network"), "", cfg.date.network_name, |c| c.date.network_name ^= true);
    }
    l.toggle(tr("Volume percentage"), "", cfg.date.volume_percent, |c| c.date.volume_percent ^= true);
    if st.battery.is_some() {
        l.pick(
            tr("Battery percentage"),
            &tr("Low is {} or less").replace("{}", &smooth_core::i18n::percent(Status::LOW)),
            picks!(cfg.date.battery_percent, date.battery_percent; tr("Always") => Percentage::Always, tr("When low") => Percentage::Low, tr("Never") => Percentage::Never),
        );
    }
    if !pieces::opens_quick(st) {
        l.note(tr("Right-click the bar to open the quick settings."));
    }
    l.section(tr("Language and time"));
    let clock = cfg.date.shows(Symbol::Clock);
    if clock {
        l.toggle(tr("Show seconds"), "", cfg.date.seconds, |c| c.date.seconds ^= true);
    }
    let names: Vec<_> = DateShows::ALL.iter().map(|d| date_name(st, *d)).collect();
    let widest = l.widest(names.iter().map(|n| n.as_str()));
    l.select(tr("Date"), "", &date_name(st, cfg.date.date), widest, Menu::Date);
    if clock && cfg.date.date != DateShows::Off {
        l.toggle(tr("Date below the time"), "", cfg.date.two_lines, |c| c.date.two_lines ^= true);
    }
    l.pick(tr("A click on the clock opens"), "", picks!(cfg.date.calendar, date.calendar; tr("Home") => false, tr("Calendar") => true));
    use smooth_core::config::Shows;
    if cfg.date.wants(Piece::Keyboard) {
        l.pick(tr("Keyboard language"), tr("Automatic: when there is more than one"), picks!(cfg.date.keyboard, date.keyboard; tr("Automatic") => Shows::Auto, tr("Always") => Shows::Always));
        l.toggle(tr("Say when it changes"), tr("For a moment, when the language changes"), cfg.date.keyboard_pill, |c| c.date.keyboard_pill ^= true);
    }
    beside_the_date(l);
}
/// Something on that island: whether it is there, and its place among the others. `before` and `after`: its neighbours.
fn piece(l: &mut List, p: Piece, before: Option<Piece>, after: Option<Piece>) {
    let (st, name) = (l.ui.st, pieces::name(p));
    let cfg = &st.cfg.date;
    // The date has a choice of its own, and stands in the same place.
    let clock = p == Piece::Clock;
    let on = if clock { cfg.shows(Symbol::Clock) } else { cfg.wants(p) };
    let sub = if p == Piece::Devices { tr("A small ring for each one that is connected over Bluetooth") } else { "" };
    l.sign = Some(pieces::glyph(st, p));
    let Some(r) = l.card(name, sub, 120.0) else { return };
    let turn = move |c: &mut Config| if clock { c.date.show(Symbol::Clock, !on) } else { c.date.bring(p, !on) };
    l.ui.toggle(r.inset(5.0, 4.0), ROW_PAD - 5.0, ROW_CORNER + 3.0, on, name, Act::Set(Rc::new(turn)));
    let mut a = rect(r.right() - ROW_PAD - 122.0, r.cy() - 16.0, 68.0, 32.0);
    for (other, glyph, label) in [(before, g::UP, tr("Move up")), (after, g::DOWN, tr("Move down"))] {
        let b = a.cut_left(34.0).center(32.0, 32.0);
        if let Some(other) = other {
            l.ui.icon_button(b, glyph, label, Act::Set(Rc::new(move |c| c.date.swap(p, other)))).detail = name.into();
        }
    }
}
/// What else can be put there, all of it side by side. What is on the island is lit.
fn buttons(l: &mut List) {
    const COLS: usize = 3;
    const HIGH: f32 = 38.0;
    const GAP: f32 = 8.0;
    /// The smallest letters.
    const LEAST: f32 = 10.5;
    let st = l.ui.st;
    l.section(tr("More buttons"));
    let all: Vec<Piece> = Piece::buttons().filter(|p| pieces::useful(st, *p)).collect();
    // Whoever looks for one of them finds all of them.
    let names = all.iter().map(|p| pieces::name(*p)).collect::<Vec<_>>().join(" ");
    let Some(r) = l.place(all.len().div_ceil(COLS) as f32 * (HIGH + GAP) + 16.0, tr("More buttons"), &names) else { return };
    let mut a = r.inset(12.0, 12.0);
    for row in all.chunks(COLS) {
        for (p, r) in row.iter().copied().zip(a.cut_top(HIGH).columns(COLS, GAP)) {
            let (c, name, on) = (l.ui.c, pieces::name(p), st.cfg.date.wants(p));
            let v = l.ui.turns(("button", name), on);
            l.ui.plate(r, 12.0, c.track.alpha(c.track.a * (1.0 - v)));
            if v > 0.0 {
                l.ui.chosen(r, 12.0, 0.24 * v);
            }
            let mut q = r.inset(12.0, 0.0);
            l.ui.p.icon(pieces::glyph(st, p), q.cut_left(18.0), 15.0, c.dim.mix(c.accent, v));
            q.cut_left(9.0);
            // Some languages need a little more room, and that one is long in most of them.
            let size = |ui: &Ui, s: &str| 12.5 * (q.w - 1.0) / ui.p.measure(s, 12.5, 400);
            let words = if p == Piece::Off && size(l.ui, name) < 12.5 { tr("Shut down") } else { name };
            let fits = size(l.ui, words);
            l.ui.text(words, q, fits.clamp(LEAST, 12.5), 400, c.text);
            let s = l.ui.spot(r, name, 12.0, Act::Set(Rc::new(move |c| c.date.bring(p, !on))));
            (s.role, s.detail) = (Role::Toggle(on), tr("More buttons").into());
            s.tip = (fits < LEAST || words != name).then(|| name.into());
        }
        a.cut_top(GAP);
    }
}
/// What it tells besides.
fn beside_the_date(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("What it tells beside the date"));
    let rests = at_rest();
    let widest = l.widest(rests.map(|r| r.1));
    let label = rests.iter().find(|r| r.0 == cfg.pill.at_rest).map_or("", |r| r.1);
    l.select(tr("While nothing is going on"), "", label, widest, Menu::AtRest);
    if cfg.pill.at_rest == AtRest::Words {
        l.field(tr("Your own words"), tr("Without any, it greets you"), Field::Words, &super::super::bar::greeting(st));
    }
    l.toggle(tr("Music"), tr("What plays is listed below, so that you can leave it out"), cfg.pill.music, |c| c.pill.music ^= true);
    if cfg.pill.music {
        let mut all: Vec<&String> = cfg.pill.quiet.iter().chain(st.players.iter().map(|p| &p.app)).collect();
        all.sort();
        all.dedup();
        for app in all {
            let (on, app) = (!cfg.pill.quiet.contains(app), app.clone());
            let title = tr("Music from {}").replace("{}", &super::super::home::player_name(st, &app));
            l.switch(&title, "", on, Act::Set(Rc::new(move |c| if on { c.pill.quiet.push(app.clone()) } else { c.pill.quiet.retain(|q| *q != app) })));
        }
        l.toggle(tr("Show new songs"), tr("For a moment, also while it shows something else"), cfg.home.new_songs, |c| c.home.new_songs ^= true);
        l.toggle(tr("Keys for the music"), tr("Previous, pause and next while you point at it"), cfg.pill.keys, |c| c.pill.keys ^= true);
        l.toggle(tr("How far the song is"), tr("A thin line below it"), cfg.pill.progress, |c| c.pill.progress ^= true);
        l.toggle(tr("The player on its own"), tr("A click on the music opens only the player instead of all of Home"), cfg.pill.player, |c| c.pill.player ^= true);
        l.toggle(tr("Lyrics"), tr("Title and artist of what plays go to lrclib.net"), cfg.pill.lyrics, |c| c.pill.lyrics ^= true);
    }
    if st.bright.is_some() {
        l.toggle(tr("Brightness"), tr("The bar shows it instead of the Windows bubble"), cfg.pill.brightness, |c| c.pill.brightness ^= true);
    }
    l.toggle(tr("Small changes"), tr("Caps Lock, Num Lock and another sound output show for a moment"), cfg.pill.changes, |c| c.pill.changes ^= true);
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
    // With the date only up there, the house is where somebody has put it. Beside the date it can be hidden.
    let (above, below) = (st.has_top() && cfg.status.side(Sign::Home).is_some(), !st.date_above());
    let hidden = below && !cfg.date.wants(Piece::Home) && !above;
    let house = above || below && !hidden;
    let way = match (house, st.keys_for(Does::Notifications)) {
        (false, keys) if hidden => keys.into_iter().chain([tr("Its house is hidden").into()]).collect::<Vec<_>>().join(" · "),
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
    l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
    l.section(tr("Timer and focus"));
    l.toggle(tr("Ring when the time is up"), "", cfg.home.ring, |c| c.home.ring ^= true);
    l.pick(tr("Quick timers"), tr("Minutes"), picks!(cfg.home.timers, home.timers; "3 · 10" => [3, 10], "5 · 15" => [5, 15], "10 · 30" => [10, 30], "20 · 60" => [20, 60]));
    l.pick(tr("Focus"), tr("Minutes"), picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
    l.pick(tr("Break after focus"), tr("Starts by itself"), picks!(cfg.home.break_minutes, home.break_minutes; tr("Off") => 0, "5" => 5, "10" => 10, "15" => 15));
    l.section(tr("Calendar"));
    l.pick(tr("Remind before events"), tr("Minutes"), picks!(cfg.home.remind_minutes, home.remind_minutes; tr("Off") => 0, "5" => 5, "10" => 10, "15" => 15, "30" => 30, "60" => 60));
}

fn quick(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    let there = |t: &Tile, wide| t.wide() == wide && super::super::quick::useful(st, *t);
    for (wide, title) in [(true, tr("Wide tiles")), (false, tr("Small tiles"))] {
        l.section(title);
        let shown: Vec<Tile> = cfg.quick.tiles.iter().copied().filter(|t| there(t, wide)).collect();
        for (i, t) in shown.iter().enumerate() {
            tile(l, *t, Some((i > 0, i + 1 < shown.len())));
        }
        for t in Tile::ALL.iter().filter(|t| there(t, wide) && !shown.contains(t)) {
            tile(l, *t, None);
        }
    }
    l.section(tr("Sliders"));
    l.toggle(tr("Show percentages"), "", cfg.quick.percent, |c| c.quick.percent ^= true);
    l.toggle(tr("One brightness slider for all screens"), "", cfg.quick.all_screens, |c| c.quick.all_screens ^= true);
    l.toggle(tr("Sound after changing the volume"), "", cfg.quick.chime, |c| c.quick.chime ^= true);
    l.section(tr("Below them"));
    l.toggle(tr("Sticks and disks to eject"), tr("A line for each one, only while it is plugged in"), cfg.quick.drives, |c| c.quick.drives ^= true);
}
/// `places`: whether there is another one before and after it, if it is shown.
fn tile(l: &mut List, t: Tile, places: Option<(bool, bool)>) {
    let name = super::super::quick::tile(t).1;
    let detail = if t == Tile::DarkMode { tr("Of Windows and the apps") } else { "" };
    let Some(r) = l.card(name, detail, 120.0) else { return };
    l.ui.toggle(r.inset(5.0, 4.0), ROW_PAD - 5.0, ROW_CORNER + 3.0, places.is_some(), name, Act::Set(Rc::new(move |c| c.quick.toggle(t))));
    let Some((before, after)) = places else { return };
    let mut a = rect(r.right() - ROW_PAD - 122.0, r.cy() - 16.0, 68.0, 32.0);
    for (there, back, glyph, label) in [(before, true, g::UP, tr("Move up")), (after, false, g::DOWN, tr("Move down"))] {
        let b = a.cut_left(34.0).center(32.0, 32.0);
        if there {
            l.ui.icon_button(b, glyph, label, Act::Set(Rc::new(move |c| c.quick.step(t, back)))).detail = name.into();
        }
    }
}

fn kept(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    l.section(tr("What you copied"));
    l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
    if cfg.feeds.clipboard {
        l.toggle(tr("Read what is written in pictures"), tr("A screenshot is found by its words, and they can be copied. It all happens on this PC"), cfg.feeds.written, |c| c.feeds.written ^= true);
        l.toggle(tr("Keep a picture on the screen"), tr("It floats above everything. The wheel changes its size, a double click closes it"), cfg.feeds.float, |c| c.feeds.float ^= true);
        l.toggle(tr("Leave out keys and tokens"), tr("Text that looks like an access key or a private key is not remembered"), cfg.feeds.skip_secrets, |c| c.feeds.skip_secrets ^= true);
    }
    // Things can also be dragged there while copying is not remembered.
    l.pick(tr("Forget copied things after"), tr("What you keep stays"), picks!(cfg.feeds.forget_days, feeds.forget_days; tr("Never") => 0, tr("1 day") => 1, tr("1 week") => 7, tr("1 month") => 30));
    l.pick(
        tr("How many copied things are remembered"),
        &tr("And up to {} pictures").replace("{}", &Stash::pictures(cfg.feeds.remember).to_string()),
        picks!(cfg.feeds.remember, feeds.remember; "50" => 50, "150" => 150, "500" => 500),
    );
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
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("Search"));
    let name = Engine::KNOWN.iter().find(|k| k.0 == cfg.search.engine).map_or(tr("Another one"), |k| k.1);
    let widest = l.widest(Engine::KNOWN.iter().map(|k| k.1).chain([tr("Another one")]));
    l.select(tr("Search the web with"), "", name, widest, Menu::Engine);
    if cfg.search.engine == Engine::Own {
        let fits = cfg.search.own.is_empty() || site(&cfg.search.own).is_some();
        l.warn = !fits;
        l.field(tr("Address of the search"), if fits { tr("With %s where your words go") } else { tr("This is not an address with %s in it") }, Field::Engine, "https://example.com/?q=%s");
    }
    l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
    if cfg.search.files {
        l.toggle("Everything", tr("While that program is running, it finds the files, on all disks"), cfg.search.everything, |c| c.search.everything ^= true);
    }
    l.toggle(tr("Remember calculations"), tr("An equals sign in the search lists them. They stay on this PC"), cfg.search.sums, |c| c.search.sums ^= true);
    l.toggle(tr("Convert units"), tr("“5 mi in km” or “72 °F”, worked out on this PC"), cfg.search.units, |c| c.search.units ^= true);
    l.toggle(tr("Find settings"), tr("Those of Sheer, by what they are called"), cfg.search.settings, |c| c.search.settings ^= true);
    l.section(tr("Start"));
    // Whatever keys lead to the search, the text has the usual ones.
    let still = st.keys_for(Does::Search).map_or(String::new(), |k| tr("Win+S still opens this one").replace("Win+S", &k));
    l.toggle(tr("Use the Start menu of Windows"), &still, cfg.search.windows_start, |c| c.search.windows_start ^= true);
    // Floating panels are at their buttons, and so is Start then.
    let places = [(tr("On the bar"), StartAt::Pill), (tr("In the middle"), StartAt::Middle), (tr("At its button"), StartAt::Button)];
    let places = &places[st.floats() as usize..];
    let now = places.iter().map(|p| p.1).find(|p| *p == cfg.search.start_at).unwrap_or(StartAt::Button);
    let put = |to: StartAt| -> Change { Rc::new(move |c: &mut Config| c.search.start_at = to) };
    l.pick(tr("Where Start opens"), "", &places.iter().map(|(name, to)| (*name, now == *to, put(*to))).collect::<Vec<_>>());
    l.pick(tr("Size of Start"), "", picks!(cfg.search.start_size, search.start_size; tr("Small") => StartSize::Small, tr("Normal") => StartSize::Normal, tr("Large") => StartSize::Large));
    l.toggle(tr("Show pinned apps"), "", cfg.search.pinned, |c| c.search.pinned ^= true);
    if cfg.search.pinned {
        l.button(tr("Pins of the Windows menu"), tr("Adds them to those here, once. What is in a folder comes as single apps"), tr("Take over"), Act::TakePins);
    }
    l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
    l.toggle(tr("Folders beside the power button"), tr("Documents, downloads and pictures"), cfg.search.places, |c| c.search.places ^= true);
    l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
    if cfg.search.all_apps {
        l.pick(tr("Arrange all apps"), "", picks!(cfg.search.apps_as, search.apps_as; tr("Grid") => AppsAs::Grid, tr("List") => AppsAs::List));
        if cfg.search.apps_as == AppsAs::List {
            l.toggle(tr("Folders of the Windows menu"), tr("Apps that Windows keeps together stay together"), cfg.search.folders, |c| c.search.folders ^= true);
        }
        for id in &cfg.search.hidden {
            let k = id.clone();
            l.button(&st.app_name(id), tr("Hidden from Start"), tr("Show again"), Act::Set(Rc::new(move |c| c.search.hidden.retain(|x| *x != k))));
        }
    }
    l.section(tr("Good to know"));
    l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
}

fn alerts(l: &mut List) {
    let (st, cfg) = (l.ui.st, &l.ui.st.cfg);
    l.section(tr("New notifications"));
    l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
    l.toggle(tr("Quiet while the screen is shared"), tr("Or recorded, or shown the same by a projector"), cfg.alerts.quiet_shared, |c| c.alerts.quiet_shared ^= true);
    l.toggle(tr("Show new ones"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
    l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
    l.toggle(tr("Over full screen"), tr("New ones and login codes also show over a video or a game"), cfg.alerts.over_full, |c| c.alerts.over_full ^= true);
    l.section(tr("Where they show"));
    l.perch(tr("While the bar is in sight"), false, cfg.alerts.place, |c| &mut c.alerts.place);
    l.perch(tr("While it is hidden"), true, cfg.alerts.place_hidden, |c| &mut c.alerts.place_hidden);
    if cfg.bar.all_screens {
        l.pick(tr("On which screen"), "", picks!(cfg.alerts.screen, alerts.screen; tr("All screens") => TellOn::All, tr("Main screen") => TellOn::Main, tr("The one in use") => TellOn::Used));
    }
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
    l.section(tr("From other programs"));
    if st.notes_denied {
        l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
    }
    if cfg.alerts.in_pill {
        l.toggle(tr("Hide the banners of Windows"), tr("Except for calls, alarms and reminders, which have buttons"), cfg.alerts.only_ours, |c| c.alerts.only_ours ^= true);
        l.toggle(tr("When a window or a tray icon flashes"), tr("Some messengers do nothing else when somebody writes"), cfg.alerts.flashing, |c| c.alerts.flashing ^= true);
    }
    for id in &cfg.alerts.muted {
        let k = id.clone();
        l.button(&st.app_name(id), tr("New ones wait quietly in the home panel"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
    }
    for id in &cfg.alerts.no_flash {
        let k = id.clone();
        l.button(&st.app_name(id), tr("Ignore when it flashes"), tr("Remove"), Act::Set(Rc::new(move |c| c.alerts.no_flash.retain(|x| *x != k))));
    }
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
        l.note(tr("They leave room for the bar. If it hides by itself, under Place and layout, they take the whole screen and it comes back at the edge."));
    } else {
        l.note(tr("The bar hides by itself, so they take the whole screen. Touch the edge to bring it back."));
    }
    l.section(tr("Movement and outline"));
    l.toggle(tr("Glide to their places"), tr("As fast as everything else, see Motion under Appearance"), cfg.tiles.glide, |c| c.tiles.glide ^= true);
    let none = (TilesCfg::NO_LINE, l.ui.c.track, "×", tr("None"));
    let lines: Vec<_> = [none, ("", st.deep.accent, "", tr("Like everything active"))].into_iter().chain(hue::ALL.iter().map(|h| hex(h))).collect();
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
    [Does::Search, Does::Quick, Does::Notifications, Does::Tray, Does::Sound, Does::System].into_iter().for_each(|d| l.chord(d, ""));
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
    l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S, Win+X"), cfg.general.win_key, |c| c.general.win_key ^= true);
    l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del or Ctrl+W closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
    if cfg.general.alt_tab {
        l.toggle(tr("Alt and the key above Tab"), tr("Goes through the windows of the app in front"), cfg.switcher.same_app, |c| c.switcher.same_app ^= true);
    }
    l.toggle(tr("Volume keys"), tr("The bar shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
    l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
}

/// How it went when a program was asked for its limits.
fn asked(o: Outcome, who: Who) -> String {
    match o {
        Outcome::None | Outcome::Limits => tr("Starts it for a moment now and then. That costs nothing from the limit"),
        Outcome::Missing if who == Who::Claude => tr("Claude Code was not found on this computer"),
        Outcome::Missing => tr("Codex was not found on this computer"),
        Outcome::Old => tr("Your Claude Code is too old for this. Please update it"),
        Outcome::Silent => return tr("{} did not answer. Sheer will try again").replace("{}", if who == Who::Claude { "Claude Code" } else { "Codex" }),
        Outcome::Nothing => tr("It named no limits. Is it up to date and signed in with a plan?"),
        Outcome::Spent => tr("Stopped until Sheer restarts, as asking was not free"),
    }
    .into()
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
    if st.found.copilot || cfg.alerts.copilot != Agents::Off {
        l.pick(
            "GitHub Copilot",
            tr("A message tells, a click opens its window"),
            picks!(cfg.alerts.copilot, alerts.copilot; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
        );
    }
    if st.found.opencode || cfg.alerts.opencode != Agents::Off {
        l.pick(
            "OpenCode",
            tr("Cannot tell when it asks for permission"),
            picks!(cfg.alerts.opencode, alerts.opencode; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
        );
    }
    l.section(tr("Where the numbers come from"));
    match st.found.t3 {
        Some(n) => {
            let sub = if cfg.ai.t3 { format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits")) } else { tr("Nothing is read").into() };
            l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
        }
        None => {
            l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
        }
    }
    if cfg.ai.orca || st.found.orca.is_some() {
        let sub = match st.found.orca {
            Some(n) if cfg.ai.orca => format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits")),
            _ => tr("Nothing is read").into(),
        };
        l.toggle("Orca", &sub, cfg.ai.orca, |c| c.ai.orca ^= true);
    }
    let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
        (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
        (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
        (false, _, true) => (Claude::Off, tr("Nothing is read")),
        // It is asked instead of connected.
        (true, ..) if cfg.ai.ask_claude => (Claude::Code, tr("Reads your limits from Claude Code, never your account")),
        _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
    };
    let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
    ways.retain(|w| w.1 != Claude::App || st.found.claude);
    l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(OnClaude::Limits(c)))).collect::<Vec<_>>());
    l.toggle(tr("Ask Claude Code for its limits"), &asked(st.found.asked[Who::Claude as usize], Who::Claude), cfg.ai.claude && cfg.ai.ask_claude, |c| {
        c.ai.ask_claude = !(c.ai.claude && c.ai.ask_claude);
        c.ai.claude |= c.ai.ask_claude;
    });
    l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| {
        c.ai.codex ^= true;
        c.ai.ask_codex &= c.ai.codex;
    });
    l.toggle(tr("Ask Codex for its limits"), &asked(st.found.asked[Who::Codex as usize], Who::Codex), cfg.ai.codex && cfg.ai.ask_codex, |c| {
        c.ai.ask_codex = !(c.ai.codex && c.ai.ask_codex);
        c.ai.codex |= c.ai.ask_codex;
    });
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
            let left = match &p.shown(&cfg.ai, utc(st))[..] {
                [] => p.balance.as_ref().map_or(String::new(), |b| tr("{} left").replace("{}", &b.text())),
                [w] => limit(&cfg.ai, w.used),
                all => all.iter().map(|w| percent(cfg.ai.shown(w.used / 100.0))).collect::<Vec<_>>().join(" · "),
            };
            let sub = [&p.maker, &left].into_iter().filter(|s| !s.is_empty() && **s != p.name).cloned().collect::<Vec<_>>().join(smooth_core::i18n::comma());
            let to = |s: Showing| -> Change {
                let id = p.id.clone();
                Rc::new(move |c: &mut Config| {
                    c.ai.accounts.insert(id.clone(), s);
                })
            };
            l.pick(&p.name, &sub, &[(tr("On the bar"), Showing::Bar), (tr("In the panel"), Showing::Panel), (tr("Hidden"), Showing::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
        }
    }
    l.section(tr("On the bar"));
    let all = details();
    let widest = l.widest(all.map(|d| d.1));
    let label = all.iter().find(|d| d.0 == cfg.ai.detail).map_or("", |d| d.1);
    l.select(tr("How much to show"), tr("A click always shows everything"), label, widest, Menu::Limits);
    l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
    l.toggle(tr("Session and week together"), tr("Each account has a ring of its own, the session around the week"), cfg.ai.both, |c| c.ai.both ^= true);
    if !cfg.ai.both {
        l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
    }
    l.toggle(tr("Accounts of one service together"), tr("In short lines, for those who have many"), cfg.ai.grouped, |c| c.ai.grouped ^= true);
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
            if st.towns.is_empty() {
                l.button(tr("Where I am"), tr("Asks Windows once, to about a kilometre"), tr("Choose"), Act::Here);
            }
        }
    }
    l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
    if cfg.weather.town.is_some() {
        l.toggle(tr("Air quality"), tr("With °C by the European index, with °F by the American one"), cfg.weather.air, |c| c.weather.air ^= true);
    }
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
    l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://… or C:\\…ics");
    l.note(tr("Holidays come the same way: from the .ics address of a calendar with those of your country."));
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
        (_, Some(r)) => l.button(&title, &tr("Sheer {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update(Which::Newest))),
        (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
        (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
        (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
        (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
    }
    l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
    let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
    l.button(tr("The file that runs"), &exe, tr("Show"), Act::Reveal(exe.clone()));
    l.section(tr("Your data"));
    l.button(tr("Your data"), tr("Settings, notes and what you copied"), tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
    l.button(tr("Settings in a file"), tr("For another PC or to be safe. The addresses of your calendars are in it too"), tr("Save…"), Act::KeepSettings);
    l.button(tr("Settings from a file"), tr("Takes the place of what is set now"), tr("Load…"), Act::LoadSettings);
    l.section(tr("Free software"));
    let page = |repo: &str, rest: &str| Act::Url(format!("https://github.com/{repo}{rest}"));
    l.button(tr("Source code"), tr("Yours to use, to change and to pass on"), tr("Open"), page(SOURCE, ""));
    l.button(&format!("Smooth {}", smooth_core::BASE), tr("By fursonek and others. Sheer is built on it"), tr("The original"), page(ORIGINAL, ""));
    // One that was never published has no place of its own there.
    let at = u.show(Which::Own).page.map_or("main".into(), |_| format!("v{}", Version::own()));
    l.button(tr("Licences"), tr("Of the typeface and of everything else in here"), tr("Open"), page(SOURCE, &format!("/blob/{at}/THIRD-PARTY.md")));
    l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
    l.section(tr("What stays here"));
    l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
    l.note(tr("Login codes are forgotten when Sheer closes, unless you pin one. Notifications are only read while the home panel, messages or login codes need them."));
    l.section(tr("What goes online"));
    l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
    l.note(tr("Lyrics come from lrclib.net, also only if you switch them on. It is told the title and the artist of each song, once."));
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

/// A colour to choose: as the settings name it, how it looks, the letter on it and what it is called.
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

/// Where a calendar comes from, without what is secret in its address.
fn short_url(u: &str) -> String {
    match u.split_once("://") {
        Some((_, rest)) => format!("{}/…", rest.split('/').next().unwrap_or(rest)),
        None => u.rsplit('\\').next().unwrap_or(u).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_setting_is_on_one_page_or_stays_when_all_start_over() {
        // What people have put together themselves, or what is not on a page at all.
        let stays = [
            "general.name",
            "general.welcomed",
            "general.window",
            "games.exes",
            "bar.pins",
            "bar.start_pins",
            "bar.hidden_apps",
            "bar.always_show",
            "bar.icons",
            "bar.profiles",
            "bar.tray_pins",
            "bar.tray_order",
            "bar.by_tray",
            "bar.tray_hidden",
            "pill.words",
            "pill.quiet",
            "search.own",
            "search.hidden",
            "alerts.muted",
            "alerts.no_flash",
            "weather.town",
            "feeds.github",
            "feeds.calendars",
            "ai.sources",
            "ai.accounts",
            "tiles.free",
            "memos.folder",
            "downloads.folder",
            "mail.boxes",
            "phone.on",
            "phone.name",
            "discord.app",
        ];
        let on_pages = reset(Page::About).1;
        let mut all: Vec<&str> = on_pages.iter().chain(&stays).copied().collect();
        all.sort();
        assert!(all.windows(2).all(|w| w[0] != w[1]), "twice: {all:?}");
        let first = serde_json::to_value(Config::default()).unwrap();
        for (section, keys) in first.as_object().unwrap() {
            for key in keys.as_object().unwrap().keys() {
                let name = format!("{section}.{key}");
                assert!(all.contains(&name.as_str()), "{name} is on no page, see keys_of");
            }
        }
        // A key that was renamed would not be reset any more.
        for name in on_pages {
            let (section, key) = name.split_once('.').unwrap();
            assert!(first[section].get(key).is_some(), "{name}");
        }
    }
}
