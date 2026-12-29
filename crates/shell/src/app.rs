//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::acts::At;
use crate::icons::{DISCORD, FACE, PHONE};
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::layout;
use crate::overlay::{grows_from, in_the_middle, own_island, panel_owner, stand, Overlay, Panel, Scene, Shown, Side, Slot, Stem};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::{settings, topic};
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Early, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::config::{Agents, Config, DiskShows, Edge, Glass, Hide, Hold, Island, MotionSpeed, MotionStyle, Pointers, Seat, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::notice::Stay;
use smooth_core::pointer;
use smooth_core::release::{Memory, News, Version, SOURCE};
use smooth_core::rim::Rim;
use smooth_core::signs::Sign;
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, rim, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Milliseconds until the computer is measured again; `None` when nobody would see it. `looks`: how often it was since somebody could see it.
fn measure_every(on_bar: bool, opened: bool, game: bool, looks: u32) -> Option<u64> {
    match () {
        _ if !on_bar && !opened => None,
        // What is there may be old. The processor's load needs two looks.
        _ if looks == 0 => Some(0),
        _ if looks == 1 => Some(250),
        _ if opened => Some(1000),
        // A game needs the computer more than the bar does.
        _ if game => Some(5000),
        _ => Some(2000),
    }
}

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    /// Paint what may be opened next.
    Rehearse,
    /// Something that is only told for a while has run out.
    Live,
    /// The time of a message or a screenshot is up. Who is next is found out in every round.
    Turn,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the bar.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    /// Make the mouse pointers that go with the colours and the screens.
    Pointers,
    Reveal,
    /// The space kept free at the edges is another one.
    Room,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    /// The Windows key is held.
    Numbers,
    Switcher,
    Apps,
    Files,
    /// What can be set, for the search.
    Settings,
    Towns,
    /// Ask the mailboxes for new letters.
    Mail,
    /// Who runs the mailbox that is being written down?
    Mailbox,
    /// A phone has had its time to answer.
    Phone,
    /// Call out for phones once more.
    Phones,
    /// Discord has let go of the microphone. Is the call over?
    Call,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// How is Claude getting on?
    Claude,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    /// Write down which windows are open.
    Desk,
    /// Ask whether to open those of the last session.
    Offer,
    /// Windows are coming back.
    Reopen,
    /// Give the windows that share a screen their places.
    Tiles,
    /// Are they there?
    Settle,
    /// Look at our line around the window in front once more.
    Ring,
    /// One of them is being dragged.
    Drag,
    /// Nobody has pressed new keys for a shortcut.
    Keys,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How much longer what is pointed at stays.
const LINGER: Duration = Duration::from_millis(2500);
/// The same for a screenshot, with which there is more to be done.
const SHOT_LINGER: Duration = Duration::from_secs(6);
/// So long a screenshot waits for somebody to read what is written on it.
const READING: Duration = Duration::from_secs(12);
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub desk: bool,
    pub spaces: bool,
    pub tiles: bool,
    pub sums: bool,
    pub memo: bool,
    pub timer: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub loader: Loader,
    /// While somebody wants to know about them.
    pub downloads: Option<os::downloads::Follow>,
    /// Each with the number its mailbox has.
    pub mail: Vec<(u32, os::mail::Watch)>,
    /// While they are switched on.
    pub phones: Option<smooth_phone::Phones>,
    /// Once the user has registered an application there.
    pub discord: Option<os::discord::Line>,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// The program that had the taskbar already.
    pub other: Option<&'static str>,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Nothing but this program itself may change; for clicks drawn by lot.
    pub tame: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// There is a message, and where it shows is settled.
    telling: bool,
    /// The input window under which the apps grow with the pointer.
    pub lens: Option<isize>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    pub turned: Option<crate::input::Turned>,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// The same for the status bar.
    reached_top: Vec<isize>,
    called_top: Option<isize>,
    pub game: bool,
    /// How long after the last look at the windows the next one is.
    wait: u64,
    visible: bool,
    /// How often the computer was measured since the numbers came into view.
    looks: u32,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// Up to when it was said what it is time for; see `todos`.
    pub told: i64,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The windows by when they were used, the last one first. Also those that are in no list right now, because they
    /// are on another virtual desktop.
    pub recent: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the bar does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// The pictures somebody is reading at this moment.
    pub reading: Vec<u64>,
    /// The last click in a note.
    pub clicks: Option<crate::memos::Clicks>,
    /// The last press on an empty part of the settings.
    pub taps: Option<((i32, i32), Instant)>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// When it was found out what can be set, and with which settings.
    settings_at: Option<(Instant, Config)>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// What is noted about open windows; see `desk`.
    pub notes: crate::desk::Notes,
    /// Who shares a screen; see `tiles`.
    pub tiling: crate::tiles::Tiling,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    /// Our mouse pointers, if they are there: what they are made of, and in which sizes.
    worn: Option<os::pointer::Set>,
    pub begun: Instant,
    /// When to paint the next step of what moves within a picture.
    beat: os::beat::Beat,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

impl App {
    pub fn new(run: Run, early: Early) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        crate::install::inherit();
        if !run.trial && !run.hands_off {
            crate::install::stay();
        }
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        crate::measure::stamp("windows");
        let (link, rx) = Link::new(host);
        let beat = os::beat::Beat::new(link.post(|()| Msg::Beat));
        let mut st = State::new(cfg, look);
        st.other = run.other.map(|name| Other { name, gone: false });
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.sums = store::load(&file("sums.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.claude.tells = crate::install::claude_tells();
        st.autostart = crate::install::autostart();
        crate::measure::stamp("state");
        let to = Services {
            audio: audio::start(link.post(Msg::Sound), link.post(Msg::Heard)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
            downloads: None,
            mail: vec![],
            phones: None,
            discord: None,
        };
        crate::measure::stamp("services");
        // As late as possible: until here other threads were at it.
        let gfx = Gfx::after(early)?;
        crate::measure::stamp("graphics");
        crate::ui::typeface(&gfx.shared, &st.cfg.look.font);
        crate::measure::stamp("typeface");
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            telling: false,
            lens: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: None,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            reached_top: vec![],
            called_top: None,
            game: false,
            wait: 0,
            visible: true,
            looks: 0,
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            told: 0,
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            recent: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            sketch: None,
            reading: vec![],
            clicks: None,
            taps: None,
            taking: None,
            reveal: false,
            apps_at: None,
            settings_at: None,
            apps_again: vec![],
            notes: Default::default(),
            tiling: Default::default(),
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            worn: None,
            begun: Instant::now(),
            beat,
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_secrets() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        a.windows();
        crate::measure::stamp("seen");
        a.build()?;
        crate::measure::stamp("built");
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        crate::measure::stamp("taken");
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Claude, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        a.begin_desk();
        a.begin_tiles();
        a.follow_downloads();
        a.follow_mail();
        a.follow_phones();
        a.follow_discord(false);
        jobs::others(&a.link, run.other);
        a.beside();
        // Once the colours of the wallpaper are known.
        a.later(Tick::Pointers, 1500);
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this when the clock goes on. What is done every minute is done at once, so that this thread wakes up once for it.
    pub fn with_the_minute(&mut self, t: Tick) {
        let left = 60 - util::local_now().rem_euclid(60) as u64;
        self.after(t, if left < 5 { left + 60 } else { left } * 1000 + 20);
    }
    /// Something about the windows is different. Look at them, and again for some time.
    fn stir(&mut self, ms: u64) {
        self.wait = 0;
        self.after(Tick::Look, ms);
    }
    /// Nothing has been open for a while.
    pub fn trim(&mut self) {
        if self.shown.panel.is_none() {
            self.thin_out();
            self.gfx.trim();
            util::give_back();
        }
    }
    /// Paint what the bar has buttons for while nobody is waiting, one panel at a time, so that each is there at once when it is
    /// opened for the first time.
    pub fn rehearse(&mut self) {
        if self.game || !self.on_show() || !self.idle() || !matches!(self.grab, crate::input::Grab::None) {
            // After the next panel has closed.
            return;
        }
        for s in &mut self.screens {
            for w in s.panels() {
                match s.rehearse(&self.st, self.motion, &w) {
                    Ok(false) => {}
                    Ok(true) => return self.after(Tick::Rehearse, 100),
                    Err(_) => return,
                }
            }
        }
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            crate::measure::woke();
            self.turn();
        }
        self.leave();
    }
    /// Whatever has come in, and what is due.
    pub fn turn(&mut self) {
        while let Some(e) = win::next() {
            self.event(e);
        }
        self.link.awake();
        while let Ok(m) = self.rx.try_recv() {
            self.message(m);
        }
        let now = Instant::now();
        let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
        for t in due {
            self.cancel(t);
            crate::measure::ticked(t);
            self.tick(t);
        }
    }

    /// Repaint what changed and find out when something happens next.
    pub fn settle(&mut self) -> Option<Instant> {
        self.take_turns();
        // The picture before this is out.
        if self.screens.iter_mut().fold(false, |any, s| s.follow() | any) {
            self.tell_caret();
        }
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
            self.go_on();
        }
        let now = Instant::now();
        // Not at once: the picture goes out while this thread waits.
        let mut next = self.screens.iter().any(Overlay::behind).then(|| now + Duration::from_millis(1));
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The pointer is still over the same app, while the page around that may have grown.
        if let Some((w, x, _)) = self.pointer.filter(|p| self.lens == Some(p.0)) {
            if let Some(n) = self.index(w) {
                self.screens[n].lens_to(x);
            }
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// As long as something painted is on its way, the next picture needs the next step.
    pub fn go_on(&self) {
        if self.screens.iter().any(|s| s.under_way()) {
            self.beat.next();
        }
    }

    /// Can the whole bar be seen on some screen? Next to a game it can, on another one.
    fn on_show(&self) -> bool {
        self.visible && self.screens.iter().any(|s| s.side == Side::Here)
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let above = self.crowned() && self.st.cfg.status.signs.iter().flatten().filter_map(|s| s.island()).any(|i| measured(&i));
        let on_bar = self.on_show() && self.st.cfg.bar.order.iter().any(measured) || above;
        if let Some(ms) = measure_every(on_bar, widget.is_some_and(|i| measured(&i)), self.game, self.looks) {
            if !self.waiting(Tick::Stats) {
                self.after(Tick::Stats, ms);
            }
        } else {
            self.cancel(Tick::Stats);
            self.looks = 0;
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing {
            self.after(Tick::Second, 1000);
        }
        self.seek_phones();
        // When does what the bar tells run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.code.as_ref().map(|c| c.until), self.st.downloads.fresh, self.st.phone.rings.as_ref().map(|r| r.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Live);
            self.at(Tick::Live, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                let was = std::mem::replace(&mut self.st.now, util::local_now());
                self.dirty |= topic::CLOCK | topic::AGENDA;
                if self.st.weather.as_mut().is_some_and(|w| w.turn(util::now())) {
                    self.st.weather.take_if(|w| w.hours.is_empty());
                    self.dirty |= topic::WEATHER;
                }
                self.power();
                self.screen_time();
                self.remind(was);
                self.look_around();
                self.after(Tick::Desk, 0);
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                self.looks = self.looks.saturating_add(1);
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let disk_bar = self.on_show() && self.st.cfg.bar.order.contains(&Island::Disk) || self.crowned() && self.st.cfg.status.side(Sign::Disk).is_some();
                let ask = StatsAsk {
                    disks: widget == Some(Island::Disk) || disk_bar,
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    top: match widget {
                        Some(Island::Memory) => Some(true),
                        Some(Island::Cpu) => Some(false),
                        _ => None,
                    },
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Live => {
                let now = Instant::now();
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.st.phone.rings.take_if(|r| r.until <= now);
                self.dirty |= topic::LIVE | topic::NOTES;
            }
            Tick::Turn => {}
            Tick::Desk => self.note_desk(),
            Tick::Offer => self.offer_desk(),
            Tick::Reopen => self.reopen_step(),
            Tick::Tiles => self.tile(),
            Tick::Settle => self.settle_tiles(),
            Tick::Ring => self.ring_rests(),
            Tick::Drag => self.tile_dragged(),
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.browses();
                self.look_around();
                self.stir(1000);
                self.mark_front();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                // Windows are heard of when they change. What nobody tells, such as a game that takes a screen for itself, comes
                // soon after such a change.
                self.wait = longer(self.wait);
                if self.wait < SELDOM {
                    self.after(Tick::Look, self.wait);
                }
            }
            Tick::Room => self.reserve(),
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
                if let Some(s) = self.screens.iter().find(|s| self.st.top_on(s.m.id) && !s.crowned() && !self.covered.contains(&s.m.id) && self.at_top(s)) {
                    self.called_top = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Numbers => self.hold_on(),
            Tick::Keys => self.stop_asking(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Settings => self.know_settings(),
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Mail => self.look_at_mail(),
            Tick::Mailbox => self.who_runs_it(),
            Tick::Phone => self.phone_tick(),
            Tick::Phones => self.look_at_phones(),
            Tick::Call => self.discord_rests(),
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                if self.st.cfg.shows(Island::Ai) {
                    self.with_the_minute(Tick::Limits);
                } else {
                    self.after(Tick::Limits, 600_000);
                }
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::LIVE;
            }
            Tick::Claude => self.look_at_claude(),
            Tick::Update => {
                let wanted = self.st.cfg.general.updates && !self.st.update.busy();
                if wanted {
                    crate::update::look(&self.link, SOURCE);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => {
                self.rebuild();
                self.after(Tick::Tiles, 400);
                self.later(Tick::Pointers, 200);
            }
            Tick::Pointers => self.pointers(),
            Tick::Rehearse => self.rehearse(),
            Tick::Trim => self.trim(),
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
        }
    }

    // What the system says.

    pub fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                keys::renew();
                rim::renew();
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github, Tick::Mail] {
                    self.later(t, 8000);
                }
                self.later(Tick::Phones, 4000);
                let _ = self.to.net.send(net::Cmd::Refresh);
                let _ = self.to.audio.send(audio::Cmd::Refresh);
                let _ = self.to.media.send(media::Cmd::Sessions);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
                if on {
                    keys::renew();
                    rim::renew();
                    rim::renew();
                    self.after(Tick::Display, 1500);
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.trial() {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.desk_ends();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Claude) => jobs::claude(&self.link),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let front = wins::foreground();
        let h = wins::root_owner(front);
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        // A window can belong to another one and still have a place of its own in the list.
        let own = self.st.wins.iter().any(|w| w.hwnd == front);
        smooth_core::tasks::used(&mut self.recent, if own { front } else { h });
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
        self.browses();
        self.been_at_claude();
    }

    /// Downloads begin where somebody is in a browser.
    pub fn browses(&self) {
        if let Some(d) = &self.to.downloads {
            let exe = self.st.wins.iter().find(|w| w.hwnd == self.st.active).map_or("", |w| w.exe.as_str());
            d.browses(smooth_core::desk::browser(exe).is_some());
        }
    }
    /// Only for `measure`: hear those that are wanted, and lose the others.
    pub fn take_in(&mut self, wanted: impl Fn(&Msg) -> bool) {
        while let Ok(m) = self.rx.try_recv() {
            if wanted(&m) {
                self.message(m);
            }
        }
    }
    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                st.track = t;
                self.dirty |= topic::MEDIA;
            }
            Msg::Beat => {
                for s in &mut self.screens {
                    let _ = s.step(&self.st, self.motion);
                }
                self.go_on();
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Heard(h) => self.volume_shown(Some(h)),
            Msg::Net(n) => {
                if st.net != n {
                    // Whatever was open before leads nowhere now.
                    let back = n.online && (!st.net.online || st.net.name != n.name);
                    st.net = n;
                    self.dirty |= topic::NET;
                    if back {
                        self.later(Tick::Mail, 1500);
                        self.later(Tick::Phones, 1500);
                        for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                            self.later(t, 3000);
                        }
                    }
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                let talked = std::mem::replace(&mut st.in_use, v).discord();
                self.dirty |= topic::PRIVACY;
                if talked != self.st.in_use.discord() {
                    self.discord_listens();
                }
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.stir(60);
                self.tray_foreground(false);
                self.mark_front();
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Grabbed(h)) => self.tile_grabbed(h),
            Msg::Windows(wins::Change::Dropped(h)) => {
                self.tile_dropped(h);
                self.after(Tick::Windows, 40);
            }
            Msg::Windows(wins::Change::Moved) => {
                self.stir(60);
                if self.shares() {
                    self.after(Tick::Settle, 300);
                }
            }
            Msg::Windows(wins::Change::Followed) => self.ring_follows(),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.trial() {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.rooms.say(&s);
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Written(id, text) => self.written(id, text),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:") || k.starts_with(PHONE) || k.starts_with(DISCORD));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Memos(turn, all, books) => self.memos_read(turn, all, books),
            Msg::Recycled(path, gone) => self.recycled(path, gone),
            Msg::MemoFolder(dir) => self.memos_moved(dir),
            Msg::Download(e) => self.download(e),
            Msg::Downloaded(v) => self.downloaded(v),
            Msg::DownloadGone(path, gone) => self.download_gone(&path, gone),
            Msg::DownloadFolder(dir) => self.downloads_moved(dir),
            Msg::Mail(turn, e) => self.mail(turn, e),
            Msg::MailService(address, s) => self.mail_service(address, s),
            Msg::MailTried(turn, b, r) => self.mail_tried(turn, b, r),
            Msg::Phone(turn, e) => self.phone(turn, e),
            Msg::PhoneFiles(v) => self.phone_files(v),
            Msg::Discord(turn, e) => self.discord(turn, e),
            Msg::Other(now) => self.other(now),
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Shows(v) => self.desk_shows(v),
            Msg::Least(v) => self.least(v),
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    crate::search::found(st, &v);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v, all) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
                if !all {
                    self.later(Tick::Calendars, 5 * 60_000);
                }
            }
            Msg::Github(v) => match v {
                Some(v) => {
                    st.github = v;
                    self.dirty |= topic::GITHUB;
                }
                None => self.later(Tick::Github, 5 * 60_000),
            },
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Claude(now) => self.claude(now),
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::hue::START);
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let own = sys.accent.filter(|_| cfg.look.accent == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.mix(dark, own.unwrap_or(self.st.accent));
        self.later(Tick::Pointers, 200);
    }
    /// Our own mouse pointers in these colours, or those of Windows again.
    fn pointers(&mut self) {
        // Automatic checks leave the user's pointers alone.
        if self.run.hands_off {
            return;
        }
        let sizes = || pointer::sizes(os::pointer::base(), &util::monitors().iter().map(|m| m.scale).collect::<Vec<_>>());
        let want = match self.st.ink() {
            Some(ink) => Some(os::pointer::Set::Ours(ink, sizes())),
            None => (self.st.cfg.look.pointers == Pointers::Plain).then_some(os::pointer::Set::Plain),
        };
        // Some may be left from a copy that did not end properly.
        if want != self.worn || want.is_none() && os::pointer::worn() {
            os::pointer::wear(want.clone());
            self.worn = want;
        }
    }
    /// Whether any glass is made of the wallpaper.
    fn wallpaper_glass(&self) -> bool {
        [false, true].iter().any(|top| self.st.glass_kind(*top) == Glass::Wallpaper)
    }
    pub fn restyle(&mut self) {
        for s in &mut self.screens {
            let _ = s.restyle(&self.st, self.motion, self.walls.get(&s.m.id));
        }
        self.dirty = topic::ALL;
        self.later(Tick::Rehearse, 3000);
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
                s.settle();
            }
            return;
        }
        self.start_over();
        // The screens may still be waking up.
        self.after(Tick::Display, 2000);
    }
    /// The same because of the settings. They stay open while somebody tries things out.
    fn anew(&mut self) {
        let open = [self.shown.stays.clone(), self.shown.panel.clone()];
        self.start_over();
        for p in open.into_iter().flatten() {
            self.open(p.what, Some(p.monitor), None);
        }
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.trial() {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown(None);
        }
    }
    /// Whether the taskbar and the keys are left alone: somebody only tries this out, or another program has them.
    pub fn trial(&self) -> bool {
        self.run.trial || self.st.other.is_some()
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let on = !self.trial();
        if on && self.st.cfg.general.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else {
            tray::stop();
            self.st.tray.clear();
            if on {
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.reserve();
    }
    /// Another program that takes the place of the taskbar has come, or gone.
    fn other(&mut self, now: Option<&'static str>) {
        let was = self.st.other;
        match (now, was) {
            (Some(name), _) => {
                self.st.other = Some(Other { name, gone: false });
                if was.is_none() {
                    // It has them from now on. What we have hidden before stays hidden: that one would lose it.
                    self.take_over();
                    self.anew();
                    self.beside();
                }
                self.dirty |= topic::VIEW;
            }
            (None, Some(o)) => {
                // Not ours by itself: it may only make room for a game, and be back afterwards.
                self.st.other = Some(Other { gone: true, ..o });
                self.after(Tick::Look, 0);
                self.dirty |= topic::VIEW;
            }
            (None, None) => {}
        }
    }
    fn beside(&mut self) {
        if let Some(o) = self.st.other {
            self.say(&tr("Beside {}").replace("{}", o.name), tr("It keeps the taskbar and the keys"));
        }
    }
    pub fn take_place(&mut self) {
        if self.st.other.is_some_and(|o| o.gone) {
            (self.st.other, self.run.trial) = (None, false);
            self.anew();
            self.take_over();
        }
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        let ours = c.general.replace_taskbar && !self.trial();
        let (on, crown) = (ours && c.bar.reserve_space && self.st.hide() == Hide::Never, ours && c.status.reserve_space);
        for s in &mut self.screens {
            s.reserve(&self.st, on, crown);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    /// Have the search know what can be set.
    fn know_settings(&mut self) {
        self.settings_at = Some((Instant::now(), self.st.cfg.clone()));
        let all = settings::all(&self.gfx, &self.st);
        if all != self.st.settings {
            self.st.settings = all;
            self.refresh_search();
            self.dirty |= topic::SEARCH;
        }
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        crate::search::refresh(&mut self.st, &q);
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        let news = tasks != st.tasks || list != st.wins;
        if news {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        if news {
            // Once it has come to rest.
            self.later(Tick::Desk, 2000);
            if self.shares() || self.panel() == Some(&What::Tiles) {
                // What only shows up for a moment moves nobody.
                self.after(Tick::Tiles, 100);
            }
        }
        self.recent.retain(|h| wins::exists(*h));
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        self.reached_top.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.hide() == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            let to_the_top = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.top_area(&self.st));
            if self.st.top_on(s.m.id) && self.st.cfg.status.hide == Hide::Covered && self.st.wins.iter().any(to_the_top) {
                self.reached_top.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let was_game = self.game;
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.shown.stays = None;
                self.shut(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        if let Some(m) = self.called_top {
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near_top(s));
            if near || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu() {
                self.after(Tick::Look, 400);
            } else {
                self.called_top = None;
            }
        }
        if self.covered != covered || game != was_game {
            self.after(Tick::Tiles, 200);
        }
        // Where nobody has the taskbar any more, that of Windows is wanted again, but not on top of a game.
        if self.st.other.is_some_and(|o| o.gone) && covered.is_empty() && !game && taskbar::hidden() {
            taskbar::give_back(Duration::ZERO);
        }
        self.covered = covered;
        // The settings stay open next to other windows, but not on top of a video.
        let below_it = |p: &Option<Panel>| p.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor));
        if below_it(&self.shown.panel) {
            self.shut(false);
        } else if below_it(&self.shown.stays) {
            self.shown.stays = None;
            self.dirty |= topic::VIEW;
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        self.put_message();
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            self.crown(n, full);
            let s = &self.screens[n];
            let away = full || self.st.hide() == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            // What stands by itself or hangs on the status bar does not need the bar.
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what) || p.from.hangs());
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at)) || self.shown.aim.is_some_and(|a| a.0 == id);
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id && !p.from.hangs());
            // A screenshot preview can float above the date while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the date, while it is pointed at.
            let pointed = s.side == Side::News && matches!(self.hover, Some((w, Slot::Bar(Island::Status), _)) if w == s.input);
            let alone = s.crowned() || self.st.apart.is_some_and(|a| a.0 == id);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu || self.st.numbers && id == self.st.main && !full,
                middle: alone || panel == Some(true) || self.shown.stays.as_ref().is_some_and(|p| p.monitor == id) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
        self.hold_pointer();
    }
    /// Where another screen lies beyond the edge of a bar that is away, the pointer stops at that edge for a moment. While the
    /// pointer holds the bar there it stays that way, so that it does not slip off.
    fn hold_pointer(&self) {
        if self.run.hands_off || self.game || !self.st.cfg.bar.hold {
            return rim::hold(vec![]);
        }
        let mut edges = vec![];
        for s in self.screens.iter().filter(|s| !self.covered.contains(&s.m.id)) {
            let id = s.m.id;
            if self.st.hide() != Hide::Never && (s.side != Side::Here || self.revealed == Some(id)) {
                edges.push((s, self.st.edge() == Edge::Top, s.reach()));
            }
            if self.st.top_on(id) && self.st.cfg.status.hide != Hide::Never && (!s.crowned() || self.called_top == Some(id)) {
                edges.push((s, true, [s.m.x, s.m.x + s.m.w]));
            }
        }
        if edges.is_empty() {
            return rim::hold(vec![]);
        }
        let area = |m: &util::Monitor| [m.x, m.y, m.w, m.h];
        let all: Vec<_> = util::monitors().iter().map(area).collect();
        // Beside another program the bar takes its time to come.
        let ms = if self.st.cfg.bar.hold_for == Hold::Briefly { 250 } else { 500 } + if self.st.other.is_some() { 220 } else { 0 };
        rim::hold(edges.into_iter().flat_map(|(s, top, along)| Rim::along(area(&s.m), top, along, &all, ms, (40.0 * s.scale) as i32)).collect());
    }
    /// Show the status bar on that screen, or hide it. `full`: something there is full screen.
    fn crown(&mut self, n: usize, full: bool) {
        let s = &self.screens[n];
        let id = s.m.id;
        let hangs = |p: &Option<crate::overlay::Panel>| p.as_ref().is_some_and(|p| p.monitor == id && p.from.hangs());
        let away = match self.st.cfg.status.hide {
            Hide::Never => false,
            Hide::Covered => self.reached_top.contains(&id),
            Hide::Always => true,
        };
        // It does not leave from under the pointer either.
        if away && !full && s.crowned() && self.called_top.is_none() && self.near_top(s) {
            self.called_top = Some(id);
            self.after(Tick::Look, 400);
        }
        let on = self.st.top_on(id) && !full && (!away || self.called_top == Some(id) || hangs(&self.shown.panel) || hangs(&self.shown.menu));
        if self.screens[n].crown(&self.st, on) {
            self.dirty |= topic::CLOCK;
        }
    }
    fn crowned(&self) -> bool {
        self.visible && self.screens.iter().any(|s| s.crowned())
    }
    /// Has the bar something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the bar in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        st.volume_until.is_some_and(|t| t > now) || !full && (st.shot.is_some() || code || st.message().is_some() && st.apart.is_none())
    }
    /// Where a message shows is decided once, when it comes, so that it does not jump.
    fn put_message(&mut self) {
        let there = self.st.message().is_some();
        // A screenshot takes the place of the date, and nothing covers that.
        let shot = self.st.shot.is_some();
        let cover = there && shot && self.st.apart.is_none();
        if std::mem::replace(&mut self.telling, there) == there && !cover && self.st.apart.is_none_or(|a| self.screen(a.0).is_some()) {
            return;
        }
        let old = self.st.apart;
        let full = |id: isize| self.covered.contains(&id) || self.game && self.covered.is_empty();
        let here = self.here();
        let free = |s: &&Overlay| !full(s.m.id);
        let screen = self.screens.iter().filter(free).find(|s| s.m.id == here).or(self.screens.iter().find(free));
        self.st.apart = screen.filter(|_| there).and_then(|s| {
            // A panel has taken the place of the date. In Home new notifications are at the top of the list.
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == s.m.id && grows_from(&self.st, p) == Some(Island::Status));
            let taken = shot || panel.is_some_and(|p| p.what != What::Home || self.st.phone.rings.is_some());
            Some((s.m.id, layout::perch(&self.st, s.side == Side::Here, taken)?))
        });
        if !cover || self.st.apart != old {
            self.dirty |= topic::LIVE | topic::NOTES;
        }
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.edge() == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    /// How far down that screen the pointer is, if it is there.
    fn down(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some((y - s.m.y) as f32)
    }
    pub fn at_top(&self, s: &Overlay) -> bool {
        self.down(s).is_some_and(|d| d <= (6.0 * s.scale).max(4.0))
    }
    fn near_top(&self, s: &Overlay) -> bool {
        self.down(s).is_some_and(|d| d < (self.st.cfg.status.height + 34.0) * s.scale)
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Stem>) {
        self.bring_up(what, monitor, from, None);
    }
    /// Open a panel where it was asked for.
    pub fn open_at(&mut self, what: What, at: At) {
        self.bring_up(what, Some(at.monitor), None, Some(at));
    }
    /// The island that is going to turn into a panel, and what the panel belongs to.
    pub fn stands(&self, what: &What, monitor: isize, by: Option<At>) -> (Option<Island>, Option<Stem>) {
        let open = self.shown.panel.as_ref().filter(|p| p.monitor == monitor && !self.soft && !in_the_middle(&p.what));
        let screen = self.screen(monitor);
        let (island, from) = stand(&self.st, what, by.map(|at| (at.slot, at.from)), open, |i| screen.is_some_and(|s| s.island(i).is_some()));
        let button = || {
            let island = match what {
                What::Widget(i) => *i,
                What::Start | What::Windows(_) => Island::Apps,
                w => own_island(w).unwrap_or(Island::Status),
            };
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { what };
            let button = |slot: Slot| screen.and_then(|o| o.surface(slot)).map(|s| (slot, s.page.out.spots.iter().position(|b| matches!(&b.act, Act::Toggle(w) if w == target))));
            let slots = || [Slot::Bar(island), Slot::Top, Slot::Bar(Island::Status)].into_iter().filter_map(button);
            let (slot, button) = slots().find(|s| s.1.is_some()).or_else(|| slots().next())?;
            Some(screen?.stem(slot, button.map(Place::Chrome)))
        };
        (island, from.or_else(button))
    }
    /// `by`: what was pressed for it.
    fn bring_up(&mut self, what: What, monitor: Option<isize>, from: Option<Stem>, by: Option<At>) {
        self.stop_asking();
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let (island, stood) = self.stands(&what, monitor, by);
        let from = from.or(stood).unwrap_or_default();
        if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        let fresh = self.panel() != Some(&what);
        if fresh && self.panel() == Some(&What::Memos) {
            self.settle_memo();
        }
        if fresh && self.panel() == Some(&What::Mail) {
            self.st.mail.left = Some(Instant::now());
        }
        if fresh && self.panel() == Some(&What::Phone) {
            self.st.phone.left = Some(Instant::now());
        }
        let was = std::mem::take(&mut self.soft);
        self.set_aside(&what);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from, island });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        // The page that is open can be behind what the search in the settings has found.
        let behind = matches!(what, What::Settings(_)) && !self.st.sought().is_empty();
        if fresh || was || behind {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || rim::confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// `what` is about to open. The settings stay next to it, unless it takes the middle of the screen for good.
    fn set_aside(&mut self, what: &What) {
        match what {
            What::Settings(_) | What::Welcome(_) => self.shown.stays = None,
            _ => {
                if let Some(p) = self.shown.panel.take_if(|p| matches!(p.what, What::Settings(_))) {
                    self.shown.stays = Some(p);
                }
            }
        }
    }
    /// Nothing is open that would be in the way of something else.
    pub fn idle(&self) -> bool {
        matches!(self.panel(), None | Some(What::Settings(_)))
    }
    /// The page of the settings that is to be seen.
    pub fn page(&self) -> Option<Page> {
        [&self.shown.panel, &self.shown.stays].into_iter().flatten().find_map(|p| if let What::Settings(page) = p.what { Some(page) } else { None })
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Stem) {
        let island = panel_owner(&what);
        self.set_aside(&what);
        self.shown.panel = Some(Panel { what, monitor, from, island });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        let watch = matches!(w, What::Quick(Quick::Sound));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected, self.st.start) = (vec![], 0, Shows::Pins);
                self.set_field(Some(Field::Search));
                self.look_at_memos();
                self.refresh_apps();
                if self.st.cfg.search.settings && self.settings_at.as_ref().is_none_or(|(t, c)| *c != self.st.cfg || t.elapsed() > Duration::from_secs(600)) {
                    // Once it is open.
                    self.after(Tick::Settings, 80);
                }
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Memos => self.open_memos(),
            What::Downloads => self.look_at_downloads(),
            What::Mail => self.open_mails(),
            What::Phone => self.open_phones(),
            What::Discord(_) => {
                self.st.discord.not = None;
                self.discord_faces();
            }
            What::Home => {
                self.look_at_memos();
                self.st.now = util::local_now();
            }
            What::Calendar => {
                self.st.now = util::local_now();
                (self.st.day, self.st.month) = (self.st.today(), true);
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => {
                self.after(Tick::Limits, 0);
                self.after(Tick::Claude, 0);
            }
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                let texts = [(Field::Name, c.general.name.as_str()), (Field::Font, c.look.another_font()), (Field::Github, &c.feeds.github), (Field::PhoneName, &c.phone.name), (Field::Setting, "")];
                for (f, t) in texts {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
                self.st.claude.tells = crate::install::claude_tells();
                self.st.mail.asks = None;
            }
            _ => {}
        }
    }
    /// Close what is open, because something else is wanted now. The settings stay all the same, as any window would.
    /// `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        if matches!(self.panel(), Some(What::Settings(_))) {
            self.stop_asking();
            self.clear_tray_menu();
            self.close_menu();
            self.hide_tip();
            return;
        }
        self.shut(back);
    }
    /// Close what is open, whatever it is.
    pub fn shut(&mut self, back: bool) {
        self.stop_asking();
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.shown.panel = self.shown.stays.take();
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if p.what == What::Memos {
            self.settle_memo();
        }
        if p.what == What::Mail {
            self.st.mail.left = Some(Instant::now());
        }
        if p.what == What::Phone {
            self.st.phone.left = Some(Instant::now());
        }
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 60_000);
        self.later(Tick::Rehearse, 3000);
        if back {
            self.hand_back();
        }
        self.before = 0;
        if self.game {
            if let Some(screen) = self.screen(p.monitor) {
                screen.vanish(true);
            }
        }
    }
    /// Return the keyboard to whoever had it, if it is still with us.
    fn hand_back(&mut self) {
        let mine = wins::foreground();
        if self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.retain(|f, _| !f.secret());
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    /// Close the menu when nothing comes after it that would have the keyboard.
    pub fn leave_menu(&mut self) {
        self.close_menu();
        // An open panel goes on using it. One that opened by itself never had it.
        if self.shown.panel.is_none() || self.soft {
            self.hand_back();
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, from: Stem) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from, island: None });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    if self.claude_said(&n) {
                        self.toast(n, To::Sender);
                    }
                }
                let notes = &self.st.notes;
                self.st.claude.said.retain(|s| notes.iter().any(|n| n.id == s.id));
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// If there is a login code in this, the bar has it to be copied.
    pub fn offer_code(&mut self, text: &str, from: &str) -> bool {
        let Some(d) = smooth_core::codes::find(text).filter(|_| self.st.cfg.alerts.codes) else { return false };
        self.show_code(d, from);
        true
    }
    pub fn show_code(&mut self, code: String, from: &str) {
        self.keep(StashKind::Code { code: code.clone(), from: from.into() });
        self.st.code = Some(Code { digits: code, from: from.into(), copied: false, until: Instant::now() + CODE });
        self.dirty |= topic::LIVE;
    }
    /// Let the bar say something.
    pub fn toast(&mut self, n: notify::Note, to: To) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        if self.offer_code(&format!("{}\n{}", n.title, n.body), if n.title.is_empty() { &n.app } else { &n.title }) {
            return;
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.queue(n, to, Duration::ZERO);
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        self.say_to(title, body, To::Sender, Duration::ZERO);
    }
    /// The same, with somewhere a click on it leads. It stays for so much `longer`.
    pub fn say_to(&mut self, title: &str, body: &str, to: To, longer: Duration) {
        self.say_as(smooth_core::APP, String::new(), title, body, to, longer);
    }
    /// The same in the name of an app.
    pub fn say_as(&mut self, app: &str, aumid: String, title: &str, body: &str, to: To, longer: Duration) {
        self.queue(notify::Note { id: 0, app: app.into(), aumid, title: title.into(), body: body.into(), at: util::now(), face: None, link: None }, to, longer);
        crate::uia::announce(self, &format!("{title} {body}"));
    }
    fn queue(&mut self, note: notify::Note, to: To, longer: Duration) {
        self.st.tell(Toast { note, stay: Stay::new(Duration::from_secs(self.st.cfg.alerts.seconds as u64) + longer), to });
        self.dirty |= topic::NOTES;
    }
    /// Enough has been said about that.
    pub fn told(&mut self, about: impl Fn(&Toast) -> bool) {
        if self.st.told(about) {
            self.dirty |= topic::NOTES;
        }
    }
    /// Who of those that are told for a moment is to be seen, and when that is over.
    fn take_turns(&mut self) {
        self.cancel(Tick::Turn);
        if self.st.toast.is_none() && self.st.shot.is_none() {
            return;
        }
        let now = Instant::now();
        let live = self.st.live();
        let on_date = matches!(self.hover, Some((_, Slot::Bar(Island::Status), _)));
        // A panel that somebody has opened can be in the place of the date.
        let panel = self.shown.panel.as_ref().filter(|p| grows_from(&self.st, p) == Some(Island::Status));
        let (taken, listed) = (panel.is_some(), panel.is_some_and(|p| p.what == What::Home));
        let others = !self.st.toasts.is_empty();
        let (apart, message) = (self.st.apart.is_some(), self.st.message());
        let mut ends = None;
        if let Some(t) = &mut self.st.toast {
            let busy = matches!(self.hover, Some((_, Slot::Toast, _))) || on_date && live == Live::Toast;
            // In Home it is at the top of the list, so there it is seen as well.
            t.stay.mind(busy, message == Some(Live::Toast) && (apart || listed || live == Live::Toast && !taken), LINGER, now);
            if t.stay.over(now, others) {
                self.st.toast = self.st.toasts.pop_front();
                self.dirty |= topic::LIVE | topic::NOTES;
            } else {
                ends = t.stay.ends(now, others);
            }
        }
        let looks = self.panel() == Some(&What::Shot) || self.taking.is_some() || on_date && live == Live::Shot;
        if let Some(s) = &mut self.st.shot {
            // What is written on it can be copied as soon as it has been read.
            let read = self.reading.contains(&s.id) && now.duration_since(s.at) < READING;
            s.stay.mind(looks || read || s.away, live == Live::Shot && !taken, SHOT_LINGER, now);
            if s.stay.over(now, false) {
                self.drop_shot();
            } else {
                ends = ends.into_iter().chain(s.stay.ends(now, false)).chain(read.then_some(s.at + READING)).min();
            }
        }
        if let Some(t) = ends {
            self.at(Tick::Turn, t);
        }
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None }, To::Sender);
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::LIVE;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say_as("T3 Code", app, &a.title, &body, To::Thread(a.id), Duration::ZERO);
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let (t, now): (KeptTimer, _) = (store::load(&kept), util::now());
            // One made up by a damaged file would never end.
            let left = Duration::from_millis(t.now(now).unwrap_or(0) as u64).min(Duration::from_secs(86_400));
            if !left.is_zero() || t.just_over(now) {
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
            self.timer_changed();
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say(&tr("Sheer is now version {}").replace("{}", &own), tr("Your settings are the same")),
            Some(News::Failed(v)) => self.say(&tr("Sheer {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say_to(title, body, To::Update, Duration::from_secs(6));
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link, SOURCE);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Sheer {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy, whatever ends this one.
    fn keep_timer(&self) -> bool {
        let file = file("timer.json");
        match &self.st.timer {
            Some(t) => store::save(&file, &KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus }).is_ok(),
            None => std::fs::remove_file(&file).is_ok() || !file.exists(),
        }
    }
    pub fn timer_changed(&mut self) {
        self.cancel(Tick::Second);
        self.unsaved.timer = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::TIMER;
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        self.timer_changed();
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
                if self.st.field != Some(Field::Font) {
                    self.st.drafts.insert(Field::Font, TextBox::new(now.look.another_font()));
                }
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
            self.mark_front();
        }
        if was.general.size != now.general.size || (was.bar.edge, was.bar.beside) != (now.bar.edge, now.bar.beside) || was.bar.all_screens != now.bar.all_screens {
            self.anew();
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide)
        };
        if (was.bar.hold, was.bar.hold_for) != (now.bar.hold, now.bar.hold_for) {
            self.hold_pointer();
        }
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        } else if was.keys != now.keys || was.bar.numbers != now.bar.numbers {
            self.take_keys();
        }
        let top = |c: &Config| (c.bar.status_bar, c.status.all_screens, c.status.hide, c.status.reserve_space);
        if top(&was) != top(&now) {
            self.reserve();
            self.look_around();
        }
        let glass = |c: &Config| (c.status.own_glass, c.status.glass, c.status.tint, c.status.glass_colour.clone());
        if glass(&was) != glass(&now) {
            if (was.status.own_glass, was.status.glass) != (now.status.own_glass, now.status.glass) {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.status.height != now.status.height {
            self.after(Tick::Room, 400);
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if !now.feeds.written && was.feeds.written {
            self.forget_written();
        }
        match (was.desk.remember, now.desk.remember) {
            (true, false) => self.forget_desk(),
            (false, true) => self.after(Tick::Desk, 0),
            _ => {}
        }
        if was.tiles != now.tiles || was.bar != now.bar || was.status != now.status || was.general.size != now.general.size {
            // Once the taskbar has made room, or taken it back.
            self.after(Tick::Tiles, if was.bar == now.bar && was.status == now.status { 0 } else { 600 });
        }
        if was.downloads.follow != now.downloads.follow || was.downloads.folder != now.downloads.folder {
            self.follow_downloads();
        }
        if was.mail.boxes != now.mail.boxes {
            self.follow_mail();
        }
        if was.phone != now.phone || was.downloads.folder != now.downloads.folder {
            self.follow_phones();
            self.phones_changed();
        }
        if was.discord != now.discord {
            self.follow_discord(false);
        }
        if !now.search.sums && was.search.sums {
            self.forget_sums();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
            self.after(Tick::Claude, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        let disk = now.shows(Island::Disk);
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk || was.status.signs != now.status.signs) && disk {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let mut ok = (!u.memo || self.write_memo()) & (!u.timer || self.keep_timer());
        let st = &self.st;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if u.desk {
            ok &= store::save(&file("desk.json"), &st.desks.kept).is_ok();
        }
        if u.spaces {
            ok &= store::save(&file("spaces.json"), &st.desks.spaces).is_ok();
        }
        if u.tiles {
            ok &= store::save(&file("tiles.json"), &st.tiles.kept).is_ok();
        }
        if u.sums {
            ok &= store::save(&file("sums.json"), &st.sums).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.end_tiles();
        self.screen_time();
        self.note_desk();
        self.unsaved.desk |= self.st.cfg.desk.remember;
        self.leave_memo();
        self.save();
        audio::stop_listening();
        keys::stop();
        rim::hold(vec![]);
        tray::stop();
        self.to.downloads = None;
        self.to.mail.clear();
        self.to.phones = None;
        self.to.discord = None;
        self.screens.clear();
        crate::guard::give_back(Duration::from_secs(2));
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// From here on nobody looks again without being asked to, in milliseconds.
const SELDOM: u64 = 60_000;
/// How long it takes until the next look after this one. While the pointer keeps the bar there somebody looks all the time, so
/// this is asked for again and again.
fn longer(wait: u64) -> u64 {
    (wait * 2).clamp(1000, SELDOM)
}
/// Whether Sheer should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Sheer's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// What this thread needs before there is an interface.
pub fn ready() -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    std::mem::forget(queue);
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None) }
}
/// Start the interface and stay in it until the end.
pub fn start(run: Run, early: Early) -> Result<()> {
    ready()?;
    App::new(run, early)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn looks_become_rare_and_never_stop_the_app() {
        let waits: Vec<_> = std::iter::successors(Some(0), |w| Some(longer(*w))).take(1000).collect();
        assert_eq!(waits[..8], [0, 1000, 2000, 4000, 8000, 16_000, 32_000, SELDOM]);
        assert!(waits[7..].iter().all(|w| *w == SELDOM));
    }

    #[test]
    fn a_bar_next_to_a_game_is_still_measured() {
        assert_eq!(measure_every(true, false, true, 30), Some(5000));
        assert_eq!(measure_every(true, false, false, 30), Some(2000));
        assert_eq!(measure_every(false, true, true, 30), Some(1000));
        assert_eq!(measure_every(false, false, true, 30), None);
    }
    /// Such as when Win brings the bar back over a game.
    #[test]
    fn old_numbers_are_replaced_at_once() {
        assert_eq!(measure_every(true, false, true, 0), Some(0));
        assert_eq!(measure_every(true, false, true, 1), Some(250));
        assert_eq!(measure_every(true, false, true, 2), Some(5000));
    }

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
