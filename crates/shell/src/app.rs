//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::acts::At;
use crate::ask::Audience;
use crate::icons::{DISCORD, FACE, PHONE};
use crate::jobs::{self, Link, Loader, Msg};
use crate::layout;
use crate::overlay::{grows_from, in_the_middle, own_island, panel_owner, stand, Overlay, Panel, Scene, Shown, Side, Slot, Stem};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::ui::g;
use crate::update::Answer;
use crate::views::{self, settings, topic};
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Early, Gfx};
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::blink::{Blinks, REST};
use smooth_core::config::{
    Agents, AppsAs, AppsOn, Backing, Config, DiskShows, Edge, Glass, GpuShows, Hide, Hold, Island, MotionSpeed, MotionStyle, Piece, Pointers, Scrolling, Showing, Symbol, TellOn, Theme, Tile,
};
use smooth_core::edit::TextBox;
use smooth_core::i18n::{comma, pair, tr};
use smooth_core::jumps::{has_recent, Group};
use smooth_core::lyrics::{self, Song};
use smooth_core::notice::Stay;
use smooth_core::pointer;
use smooth_core::release::{own_notes, Memory, News, Version, Which, SOURCE};
use smooth_core::rim::Rim;
use smooth_core::signs::Sign;
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::Rect;
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, badges, keyboard, keys, media, net, notify, power, rim, seal, stats, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};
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
    /// The next second on the clock of the bar.
    Clock,
    Stats,
    /// Paint what may be opened next.
    Rehearse,
    /// Something that is only told for a while has run out.
    Live,
    /// The time of a message or a screenshot is up. Who is next is found out in every round.
    Turn,
    /// The pause was more than the gap between two songs.
    Song,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    /// The room for windows has changed.
    Rooms,
    /// The pointer has rested on the preview of a window.
    Peek,
    Tip,
    /// The pointer has rested on the music in the bar, whose keys are to be had there.
    Reach,
    /// The next line of the song.
    Line,
    /// Ask for the words of what has been playing for a moment.
    Lyrics,
    /// A shortcut has rested over another shortcut.
    StartGroup,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Has a game come in front of the window that was chosen?
    Front,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the bar.
    Land,
    /// Does a banner that was put away have to come back?
    Banner,
    /// What is being dragged hangs straight again.
    Level,
    /// Make the mouse pointers that go with the colours and the screens.
    Pointers,
    /// A list has stopped, so readers of the screen can be told where everything is now.
    Rested,
    /// Icons that blinked may have stopped.
    Blinks,
    /// What was plugged in has had time to get its letter.
    Drives,
    Reveal,
    /// The space kept free at the edges is another one.
    Room,
    /// A finger has rested long enough to mean the right button.
    Hold,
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
    /// Switch night light, once the clicks have stopped.
    Night,
    /// Read the batteries of the devices with a ring.
    Devices,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// How is Claude getting on?
    Claude,
    /// Has somebody else changed the settings file?
    Reread,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    /// Write down which windows are open.
    Desk,
    /// Ask whether to open those of the last session.
    Offer,
    /// By now everything should be there that starts with Windows.
    Ready,
    /// Windows are coming back.
    Reopen,
    /// Are the windows where they belong, or is one of them away because its screen was gone?
    Homes,
    /// Do they lie on each other as they were told to?
    Pile,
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
    /// The sliders for the place and the size of the bar are at rest.
    Settled,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// The Start menu of Windows is there although the key is ours.
    Start,
    /// Has a program done something about the click on its message?
    Answer,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// How often painting is tried again after it failed, with twice the time in between each time: a minute in all. After
/// that it waits for something that has everything painted.
const PAINT_AGAIN: u32 = 8;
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
/// How long an upright bar tells in full what has just begun.
const TOLD: Duration = Duration::from_millis(3500);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

const CONFIG: &str = "config.toml";
const TODOS: &str = "todos.json";
const OWN: &str = "events.json";
const STASH: &str = "stash.json";
const SCREEN: &str = "screen.json";
const HABITS: &str = "habits.json";
const SUMS: &str = "sums.json";
pub const DESK: &str = "desk.json";
pub const SPACES: &str = "spaces.json";
pub const TILES: &str = "tiles.json";

/// Where the agents of a program come from.
#[derive(Default)]
struct AgentsOf {
    /// When these were last written.
    at: Vec<Option<(u64, SystemTime)>>,
    /// The files that tell about the sessions of GitHub Copilot.
    files: Vec<PathBuf>,
    looked: Option<Instant>,
    /// They could be read before, so what is different is news.
    known: bool,
}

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
    pub habits: bool,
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

/// Replace the pictures of the screens. Returns whether any of them changed.
fn replace_pictures(have: &mut HashMap<isize, Rc<Bitmap>>, new: Vec<(isize, os::image::Pixels)>) -> bool {
    let same = new.len() == have.len() && new.iter().all(|(id, p)| have.get(id).is_some_and(|b| (b.w, b.h) == (p.w, p.h) && b.bgra == p.bgra));
    if !same {
        *have = new.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
    }
    !same
}

/// About the batteries of Bluetooth devices.
struct Devices {
    /// Whether Windows tells about those that come and go.
    watched: bool,
    /// One has come since they were read.
    fresh: bool,
    /// When to read them again.
    next: Instant,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    /// The same for the numbers on the icons.
    pub badges: Option<Sender<notify::Cmd>>,
    pub keyboard: Option<Sender<keyboard::Ask>>,
    pub desks: Option<os::desks::Watch>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<Option<stats::Ask>>,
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
    /// See `alone`.
    alone: bool,
}
impl Services {
    /// From now on nobody hears of what is to be changed on this computer. What there is to say about it is still said.
    pub fn alone(&mut self) {
        fn cut<T: 'static>(to: &mut Sender<T>) {
            // Who loses the last one stops.
            std::mem::forget(std::mem::replace(to, std::sync::mpsc::channel().0));
        }
        cut(&mut self.audio);
        cut(&mut self.media);
        cut(&mut self.net);
        cut(&mut self.light);
        cut(&mut self.power);
        self.alone = true;
    }
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = self.notes.as_ref().filter(|_| !self.alone) {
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
    /// By Windows, when it came to this program in its list of what starts by itself.
    pub listed: bool,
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
    pub dirty: u64,
    /// How many times something of the network was switched on or off.
    pub switched: u32,
    /// Whether the audio thread keeps an eye on the microphones.
    microphones: bool,
    /// What the network thread keeps an eye on.
    watched: net::Watch,
    /// Whether night light tells of its changes.
    nights: bool,
    timers: Vec<(Tick, Instant)>,
    /// What to show if no other song follows.
    next_track: Option<media::Track>,
    pub unsaved: Unsaved,
    writer: store::Writer,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// The files with limits of one's own.
    sources: Vec<(String, Option<os::files::Watch>)>,
    agents: [AgentsOf; Maker::ALL.len()],
    /// The app whose message was clicked, and the window that was in front then.
    pub unanswered: Option<(String, isize)>,
    blinks: Blinks<(isize, u32)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// There is a message, and where it shows is settled.
    telling: bool,
    /// The input window under which the apps grow with the pointer.
    pub lens: Option<isize>,
    /// Another program's file or text hangs on it, over our windows.
    pub dropping: bool,
    /// The list whose edge it is at.
    pub edge: Option<(isize, Slot)>,
    /// The window that is shown whole while pointing at its preview, or 0 for the desktop.
    pub peeked: Option<isize>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// What the wheel has made louder last; see `input`.
    pub louder: Option<crate::input::Turned>,
    /// Where and when a click opened the panel.
    pub opened: Option<((i32, i32), Instant)>,
    /// The screen the windows to choose from were gathered for.
    pub switch_on: isize,
    /// The finger on a touch screen.
    pub finger: Option<crate::input::Touching>,
    /// Where it was last, and when. The pointer stays behind while a finger is used.
    pub touched: Option<((i32, i32), Instant)>,
    /// The window for which the keyboard on the screen was called.
    pub keyboard: Option<isize>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    /// The wheel where a whole swipe is one step.
    pub steps: smooth_core::wheel::Steps,
    /// The window the wheel went to last, and when.
    pub flipped: Option<(isize, Instant)>,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called, and where it is among the others.
    pub focus_name: String,
    pub focus_at: Rect,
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
    /// Windows is in Xbox mode, which has no place for a taskbar.
    xbox: bool,
    /// The taskbar of Explorer that knows of us.
    explorer: isize,
    rooms: taskbar::Rooms,
    visible: bool,
    /// The user has locked the screen.
    pub locked: bool,
    /// How often the computer was measured since the numbers came into view.
    looks: u32,
    /// What the last look was asked for, see `asks`.
    asked: [bool; 3],
    /// The player whose sound moves the bars.
    listening: Option<String>,
    /// Whether the volume of single programs can be seen.
    mixing: bool,
    /// Songs whose words were asked for, `None` until there is an answer.
    songs: HashMap<String, Option<Vec<Song>>>,
    /// The song to ask for next.
    wish: String,
    /// Whether somebody can see the words.
    sings: bool,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// Up to when it was said what it is time for; see `todos`.
    pub told: i64,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    /// How often in a row not everything could be painted.
    unpainted: u32,
    /// What an upright bar has told in full last, see `State::news`.
    newest: Option<String>,
    pub tray_click: Option<(usize, Instant)>,
    pub tray_hover: tray::Hover,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The switcher has taken the keyboard before there was anything to see of it, see `free_from_game`.
    pub switch_took: bool,
    /// The window that was gone to last, while something else had its screen.
    chosen: Option<wins::Chosen>,
    /// The windows by when they were used, the last one first. Also those that are in no list right now, because they
    /// are on another virtual desktop.
    pub recent: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// The Start menu of Windows; see `start`.
    pub theirs: crate::start::Theirs,
    /// What Windows shows the volume in, and whether the bar does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// Where the sound went when it was last heard of.
    output: String,
    banner: smooth_core::banner::Banner,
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
    /// One of our own events that was just written down, to scroll to.
    pub written: Option<usize>,
    apps_at: Option<Instant>,
    /// When it was found out what can be set, and with which settings.
    settings_at: Option<(Instant, Config)>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// What is noted about open windows; see `desk`.
    pub notes: crate::desk::Notes,
    /// Who shares a screen; see `tiles`.
    pub tiling: crate::tiles::Tiling,
    /// Where windows belong while a screen is gone; see `homes`.
    pub homing: crate::homes::Homing,
    pub pile: Option<crate::desk::Pile>,
    /// When the settings file was written that we know.
    config_at: Option<SystemTime>,
    devices: Devices,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    /// Our mouse pointers, if they are there: what they are made of, and in which sizes.
    worn: Option<os::pointer::Set>,
    pub begun: Instant,
    /// When to paint the next step of what moves within a picture.
    beat: os::beat::Beat,
    /// Who wants it to end.
    quit: Option<&'static str>,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}
/// What a song is remembered by.
fn song_key(t: &media::Track) -> String {
    format!("{}\n{}", t.title, t.artist)
}

/// The names of the apps that share a program with others, for `tasks::match_window`.
fn shared(apps: &[os::apps::App]) -> Vec<&str> {
    apps.iter().map(|a| if a.shared { a.name.as_str() } else { "" }).collect()
}

impl App {
    pub fn new(run: Run, early: Early) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        crate::install::inherit();
        if !run.trial && !run.hands_off {
            crate::install::stay();
        }
        let config_at = written(&file(CONFIG));
        let cfg = Config::load(&file(CONFIG));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        crate::measure::stamp("windows");
        let (link, rx) = Link::new(host);
        let beat = os::beat::Beat::new(link.post(|()| Msg::Beat));
        let mut st = State::new(cfg, look);
        st.other = run.other.map(|name| Other { name, gone: false });
        st.user = util::user_name();
        st.todos = store::load(&file(TODOS));
        st.sums = store::load(&file(SUMS));
        st.own = store::load(&file(OWN));
        st.stash = store::load_with(&file(STASH), seal::unseal);
        st.stash.most = Some(st.cfg.feeds.remember);
        st.screen = store::load(&file(SCREEN));
        st.habits = store::load(&file(HABITS));
        st.contrast = util::contrast();
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.claude.tells = crate::install::claude_tells();
        st.autostart = crate::install::autostart();
        st.installed = crate::install::installed();
        media::quiet(&st.cfg.pill.quiet);
        crate::measure::stamp("state");
        let to = Services {
            audio: audio::start(link.post(Msg::Sound), link.post(Msg::Heard)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net), link.post(|()| Msg::Device)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            badges: st.cfg.bar.badges.then(|| badges::start(link.post(Msg::Numbers))),
            keyboard: None,
            desks: None,
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
            downloads: None,
            mail: vec![],
            phones: None,
            discord: None,
            alone: false,
        };
        crate::measure::stamp("services");
        // What has worked here before will do so again. A version that is here for the first time may never, and then the one before
        // it takes its place again.
        let memory: Memory = store::load(&crate::update::memory_file());
        let known = memory.knows(Version::own());
        // As late as possible: until here other threads were at it.
        let mut early = Some(early);
        let mut graphics = || Gfx::after(early.take().unwrap_or_else(crate::ui::early));
        let gfx = if known {
            patiently(graphics, |time| {
                if !win::rest(time) {
                    // Nothing has begun yet, so there is nothing to put back.
                    util::end(0);
                }
            })?
        } else {
            graphics()?
        };
        crate::measure::stamp("graphics");
        crate::ui::typeface(&gfx.shared, &st.cfg.look.font);
        crate::measure::stamp("typeface");
        let writer = {
            let link = link.clone();
            store::Writer::new(move |p| link.send(Msg::NotSaved(p.to_path_buf())))
        };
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
            switched: 0,
            microphones: false,
            watched: Default::default(),
            nights: false,
            timers: vec![],
            next_track: None,
            unsaved: Unsaved::default(),
            writer,
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            sources: vec![],
            agents: Default::default(),
            unanswered: None,
            blinks: Default::default(),
            hover: None,
            telling: false,
            lens: None,
            edge: None,
            dropping: false,
            peeked: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            opened: None,
            switch_on: 0,
            finger: None,
            touched: None,
            keyboard: None,
            key_used: false,
            louder: None,
            turned: 0,
            steps: Default::default(),
            flipped: None,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            focus_at: Rect::default(),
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
            xbox: false,
            explorer: taskbar::main_bar(),
            rooms: taskbar::Rooms::now(),
            visible: true,
            locked: false,
            looks: 0,
            asked: Default::default(),
            listening: None,
            mixing: false,
            songs: HashMap::new(),
            wish: String::new(),
            sings: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            told: 0,
            failed: 0,
            unpainted: 0,
            newest: None,
            tray_click: None,
            tray_hover: Default::default(),
            starting: vec![],
            switch_all: vec![],
            switch_took: false,
            chosen: None,
            recent: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            theirs: Default::default(),
            bubble: Default::default(),
            output: String::new(),
            banner: Default::default(),
            sketch: None,
            reading: vec![],
            clicks: None,
            taps: None,
            taking: None,
            reveal: false,
            written: None,
            apps_at: None,
            settings_at: None,
            apps_again: vec![],
            notes: Default::default(),
            tiling: Default::default(),
            homing: Default::default(),
            pile: None,
            config_at,
            devices: Devices { watched: false, fresh: false, next: Instant::now() },
            memory,
            pins_were: vec![],
            worn: None,
            begun: Instant::now(),
            beat,
            quit: None,
        };
        a.tidy();
        if a.st.stash.forget_secrets(a.st.cfg.feeds.skip_secrets) {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        crate::clips::sweep(&a.st.stash);
        a.look();
        a.windows();
        crate::measure::stamp("seen");
        match a.build() {
            Ok(()) => {
                crate::measure::stamp("built");
                // take_over reserves space after asking Explorer to hide its bar. Reserving it
                // in build would queue a strip helper per screen ahead of that request.
                a.take_over();
            }
            Err(e) if !known => return Err(e),
            Err(_) => {
                // Windows still has its own bar, as after so many failures later on, and keeps it until this one stands.
                a.failed = GIVE_BACK;
                a.after(Tick::Display, 1000);
            }
        }
        crate::measure::stamp("taken");
        // Everything else arrives while the bar is already there.
        a.banners();
        wins::watch(a.link.post(Msg::Windows));
        wins::watch_xbox(a.link.post(Msg::Xbox));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        let link = a.link.clone();
        // To the very end.
        std::mem::forget(os::files::watch(&util::data_dir(), move || link.send(Msg::DataChanged)));
        a.watch_sources();
        a.refresh_apps();
        os::wallpaper::watch(a.link.post(|()| Msg::DesktopChanged));
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Claude, Tick::Look] {
            a.at(t, now);
        }
        a.look_at_keyboard();
        a.look_for_drives();
        a.watch(None);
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
        a.welcome();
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
        let left = smooth_core::date::turn(util::millis(), 60_000);
        self.after(t, if left < 5000 { left + 60_000 } else { left });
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

    /// Until somebody calls `quit`. There is also a message of Windows for that, but nobody here sends it: it would come from a program
    /// that has mistaken this thread for one of its own, and then the taskbar would be gone without a reason.
    pub fn main_loop(&mut self) {
        let why = loop {
            if let Some(why) = self.quit {
                break why;
            }
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    let _ = GetMessageW(&mut m, None, 0, 0);
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            crate::measure::woke();
            self.turn();
        };
        crate::guard::note(why);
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
        // Something is also painted in between, such as the place under the pointer, and nobody asks how that went.
        if self.gfx.failed() {
            self.dirty = topic::ALL;
        }
        if self.dirty != 0 {
            if self.dirty & topic::TRAY != 0 {
                self.check_tray();
            }
            self.tell_news();
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
            self.go_on();
            if self.renew_tip() {
                self.refresh(topic::VIEW);
            }
        }
        if self.peeked.is_some_and(|h| !self.looks_at(h)) {
            self.end_peek();
        }
        let now = Instant::now();
        // Not at once: the picture goes out while this thread waits.
        let mut next = self.screens.iter().any(Overlay::behind).then(|| now + Duration::from_millis(1));
        for s in &mut self.screens {
            if let Some(t) = s.tick(&self.st, now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        // Scrolling paints on its own, without a refresh.
        self.fetch();
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    /// An upright bar says in full what has just begun, before it goes on in short.
    fn tell_news(&mut self) {
        let news = self.st.edge().upright().then(|| self.st.news()).flatten();
        if news != self.newest {
            self.st.told_until = news.is_some().then(|| Instant::now() + TOLD);
            self.newest = news;
        }
    }

    /// `false`: something could not be painted, be it something small that nobody asks about.
    fn paint(&mut self, dirty: u64) -> bool {
        let mut all = true;
        for s in &mut self.screens {
            all &= s.refresh(&self.st, self.motion, &self.shown, dirty).is_ok();
        }
        !self.gfx.failed() && all
    }
    fn refresh(&mut self, dirty: u64) {
        let (mut failed, mut whole) = (!self.paint(dirty), dirty == topic::ALL);
        // The pointer is still over the same app, while the page around that may have grown.
        if let Some((w, x, y)) = self.pointer.filter(|p| self.lens == Some(p.0)) {
            if let Some(n) = self.index(w) {
                self.screens[n].lens_to((x, y));
            }
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep. Not each one that no longer paints
        // says so, but a new one is not the answer to everything either.
        if failed && (self.gfx.recover() || self.unpainted < PAINT_AGAIN && self.gfx.renew()) {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            (failed, whole) = (!self.paint(topic::ALL), true);
        }
        if !failed {
            // Others may have been painted while the one that failed was not asked.
            if whole {
                self.unpainted = 0;
            }
        } else if self.unpainted < PAINT_AGAIN {
            // What has changed is forgotten by now, and a page may be half done, so everything starts over.
            self.after(Tick::Restyle, 250 << self.unpainted);
            self.unpainted += 1;
        }
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if let Some(i) = self.written.take().and_then(|k| self.st.agenda(self.st.day).iter().position(|e| e.4 == Some(Mine::Event(k)))) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal_event(cx, &what, i)
                });
            }
        }
        self.check_focus();
        self.demand();
        self.aim();
        crate::uia::publish(self);
    }

    /// Load the pictures that were missing while painting.
    fn fetch(&mut self) {
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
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
    /// Can one of these islands be seen on some screen? One that found no room there cannot. Next to a game it can, on
    /// another screen.
    fn shows(&self, which: impl Fn(Island) -> bool) -> bool {
        self.visible && self.screens.iter().any(|s| s.side == Side::Here && s.bar.iter().any(|b| which(b.0)))
    }
    /// Does the status bar say something of one of these, where it can be seen?
    fn signs(&self, which: impl Fn(Island) -> bool) -> bool {
        self.crowned() && self.st.cfg.status.signs.iter().flatten().filter_map(|s| s.island()).any(which)
    }
    /// The meter whose panel is open where somebody can see it.
    fn meter(&self) -> Option<Island> {
        match self.panel() {
            Some(What::Widget(i)) if self.visible && i.meter() => Some(*i),
            _ => None,
        }
    }
    /// How long until the computer is measured again, if anybody can see what comes of it.
    pub fn measures(&self) -> Option<u64> {
        measure_every(self.shows(Island::meter) || self.signs(Island::meter), self.meter().is_some(), self.game, self.looks)
    }
    /// What has to be measured for some only: the disks, how busy they are, and the graphics card.
    fn asks(&self) -> [bool; 3] {
        let on_bar = |i: Island| self.shows(|x| x == i) || self.signs(|x| x == i);
        let (panel, disk) = (self.meter() == Some(Island::Disk), on_bar(Island::Disk));
        [panel || disk, panel || disk && self.st.cfg.bar.disk == DiskShows::Activity, self.meter() == Some(Island::Gpu) || on_bar(Island::Gpu)]
    }
    /// Plan the next look at how busy the computer is, or stop looking. Every answer does so as well: one that says the same as before
    /// is not painted.
    fn measure(&mut self) {
        // What has just come into view shows an old number until then, or none. For some of them it takes two looks as well.
        if self.looks > 1 && self.asks().iter().zip(self.asked).any(|(now, was)| *now && !was) {
            self.looks = 0;
        }
        match self.measures() {
            Some(ms) if self.looks == 0 || !self.waiting(Tick::Stats) => self.after(Tick::Stats, ms),
            Some(_) => {}
            None => {
                self.cancel(Tick::Stats);
                if std::mem::take(&mut self.looks) > 0 {
                    let _ = self.to.stats.send(None);
                }
            }
        }
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        self.media_keys();
        self.measure();
        let ticks = self.st.cfg.date.shows(Symbol::Clock) && self.shows(|i| i == Island::Status) || self.crowned() && self.st.cfg.status.side(Sign::Clock).is_some();
        if !(self.st.cfg.date.seconds && ticks) {
            self.cancel(Tick::Clock);
        } else if !self.waiting(Tick::Clock) {
            self.after(Tick::Clock, 0);
        }
        self.look_at_devices();
        let mixing = match self.panel() {
            Some(What::Quick(Quick::Sound)) => true,
            Some(What::Quick(Quick::Main)) => self.st.mixer,
            Some(What::Home) => self.st.cfg.home.media && self.st.track.is_some(),
            Some(What::Player) => true,
            _ => false,
        };
        if mixing != std::mem::replace(&mut self.mixing, mixing) {
            let _ = self.to.audio.send(audio::Cmd::Watch(mixing));
        }
        let sings = self.sings();
        if sings && !self.sings {
            self.later(Tick::Line, 0);
        } else if let Some(ms) = self.next_line().filter(|_| sings) {
            self.later(Tick::Line, ms);
        } else {
            self.cancel(Tick::Line);
        }
        self.sings = sings;
        if self.st.cfg.bar.zone(Island::Desktops).is_none() && self.st.cfg.bar.scrolling != Scrolling::Desktops {
            self.to.desks = None;
        } else if self.to.desks.is_none() {
            self.to.desks = os::desks::watch(self.link.post(Msg::Desks));
        }
        // The second hand: a running timer, or a song that is being looked at.
        let card = self.music_card();
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        if let Some(t) = self.st.timer.as_ref().filter(|t| t.paused.is_none()) {
            self.after(Tick::Second, t.turns());
        } else if (card || self.progress()) && playing {
            self.after(Tick::Second, 1000);
        }
        self.seek_phones();
        let light = self.tells_brightness();
        os::indicator::replace(light, || self.link.post(Msg::Brightness));
        // When does what the bar tells run out? Messages and screenshots take turns, see there.
        let now = Instant::now();
        let st = &self.st;
        let ends = [
            st.volume_until,
            st.keyboard_until,
            st.song_until,
            st.told_until,
            st.light.map(|l| l.1),
            st.hint.as_ref().map(|h| h.until),
            st.code.as_ref().map(|c| c.until),
            st.downloads.fresh,
            st.phone.rings.as_ref().map(|r| r.until),
            st.gives_way(),
        ];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Live);
            self.at(Tick::Live, t);
        }
        // Also during a game: a screen that it covers shows no wave, and the others are still looked at. While the keys of
        // the music are there, the wave is only away for a moment.
        let wave = self.st.reach.is_some() || self.screens.iter().any(|s| s.has_wave());
        let dance = self.visible && playing && !self.motion.reduced && !self.st.saving() && wave;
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
            Tick::StartGroup => self.arm_start_group(),
            Tick::Minute => {
                let was = self.st.next_minute(util::local_now());
                let was_day = was.div_euclid(86_400);
                self.remind_events(was);
                self.dirty |= topic::CLOCK | topic::AGENDA;
                if self.st.weather.as_mut().is_some_and(|w| w.turn(util::now())) {
                    self.st.weather.take_if(|w| w.hours.is_empty());
                    self.dirty |= topic::WEATHER;
                }
                if self.st.now.div_euclid(86_400) != was_day {
                    self.dirty |= topic::GITHUB;
                    if !self.st.cfg.feeds.github.is_empty() {
                        self.later(Tick::Github, 0);
                    }
                }
                self.power();
                self.look_at_keyboard();
                self.screen_time();
                self.remind(was);
                self.look_around();
                self.after(Tick::Desk, 0);
                self.after(Tick::Homes, 0);
                self.expire_clips();
                self.after(Tick::Minute, smooth_core::date::turn(util::millis(), 60_000));
            }
            Tick::Clock => {
                self.st.now = util::local_now();
                self.dirty |= topic::SECOND;
                // Right when the second changes, or the clock would now and then skip one.
                self.after(Tick::Clock, smooth_core::date::turn(util::millis(), 1000));
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.over()) {
                    self.timer_done();
                }
                let song = self.progress() || self.music_card();
                self.dirty |= topic::TIMER | if song { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                self.looks = self.looks.saturating_add(1);
                self.asked = self.asks();
                let (panel, [disks, disk_activity, gpu]) = (self.meter(), self.asked);
                let ask = stats::Ask {
                    disks,
                    disk_activity,
                    adapter: self.st.cfg.bar.adapter.clone(),
                    gpu,
                    card: self.st.cfg.bar.card.clone(),
                    celsius: gpu && (panel == Some(Island::Gpu) || self.st.cfg.bar.gpu == GpuShows::Temperature),
                    top: match panel {
                        Some(Island::Memory) => Some(stats::By::Memory),
                        Some(Island::Cpu) => Some(stats::By::Cpu),
                        Some(Island::Gpu) => Some(stats::By::Gpu),
                        _ => None,
                    }
                    .map(|by| (by, self.st.wins.iter().map(|w| w.pid).collect())),
                };
                let _ = self.to.stats.send(Some(ask));
            }
            Tick::Song => {
                let t = self.next_track.take();
                self.track(t);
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
            Tick::Ready => {
                self.ask_anew();
                self.wallpaper();
                self.apps_at = None;
                self.after(Tick::Apps, 0);
            }
            Tick::Reopen => self.reopen_step(),
            Tick::Homes => self.look_homes(),
            Tick::Pile => self.stack_again(),
            Tick::Tiles => self.tile(),
            Tick::Settle => self.settle_tiles(),
            Tick::Ring => self.ring_rests(),
            Tick::Drag => self.tile_dragged(),
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Banner => {
                if self.banner.missed() {
                    wins::let_banner();
                }
            }
            Tick::Level => self.level(),
            Tick::Rested => crate::uia::publish(self),
            Tick::Windows => {
                self.windows();
                self.browses();
                self.look_around();
                self.stir(1000);
                self.mark_front();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.ours(p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Front => match self.chosen.as_ref().and_then(wins::Chosen::look) {
                Some(ms) => self.after(Tick::Front, ms),
                None => self.chosen = None,
            },
            Tick::Haul => self.haul(),
            Tick::Look => {
                // Win+Shift+Arrow moves a window to another screen without a word.
                let own = self.screens.len() > 1 && self.st.cfg.bar.apps_on != AppsOn::Everywhere;
                if own && self.st.wins.iter().any(|w| wins::monitor_of(w.hwnd) != w.monitor) {
                    self.windows();
                }
                self.look_around();
                // Windows are heard of when they change. What nobody tells, such as a game that takes a screen for itself, comes
                // soon after such a change.
                self.wait = longer(self.wait);
                if self.to.keyboard.is_some() {
                    // Over a program that runs as administrator no keys are heard.
                    self.look_at_keyboard();
                    self.wait = self.wait.min(self.pause());
                }
                // Explorer does not always say so when a strip is gone.
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                if self.wait < SELDOM {
                    self.after(Tick::Look, self.wait);
                }
            }
            Tick::Room => self.reserve(),
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Peek => self.peek_now(),
            Tick::Line => self.dirty |= topic::MEDIA,
            Tick::Lyrics => self.ask_lyrics(),
            // Nothing may change between press and release.
            Tick::Reach if !matches!(self.grab, crate::input::Grab::None) => self.after(Tick::Reach, 140),
            Tick::Reach => {
                let reach = self.over_music().map(|(monitor, width)| Reach { monitor, width, hold: false });
                if reach.is_some() || self.st.reach.is_some() {
                    self.st.reach = reach;
                    self.dirty |= topic::LIVE;
                }
            }
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                // A window may have come into the corner by now.
                self.look_around();
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
                if let Some(s) = self.screens.iter().find(|s| self.st.top_on(s.m.id) && !s.crowned() && !self.covered.contains(&s.m.id) && self.at_top(s)) {
                    self.called_top = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hold => self.finger_held(),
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
                    jobs::files(&self.link, q, self.st.cfg.search.everything);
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
            Tick::Night => {
                if let Some(on) = self.st.night {
                    os::night::switch(on);
                }
                self.st.night = os::night::get();
                self.dirty |= topic::POWER;
            }
            Tick::Devices => {
                let _ = self.to.net.send(net::Cmd::Devices);
                // A headset only tells its battery some time after it has connected.
                let secs = if std::mem::take(&mut self.devices.fresh) { 15 } else { 600 };
                self.devices.next = Instant::now() + Duration::from_secs(secs);
                self.look_at_devices();
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t, self.st.cfg.weather.air);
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
                    // On the bar it is looked at all the time.
                    let minutes = if self.st.cfg.bar.zone(Island::Github).is_some() { 15 } else { 60 };
                    self.after(Tick::Github, minutes * 60_000);
                }
            }
            Tick::Limits => {
                let by = match self.panel() {
                    Some(What::Widget(Island::Ai)) => Audience::Panel,
                    _ if self.page() == Some(Page::Ai) => Audience::Panel,
                    _ if self.shows(|i| i == Island::Ai) || self.signs(|i| i == Island::Ai) => Audience::Bar,
                    _ => Audience::Nobody,
                };
                jobs::limits(&self.link, &self.st.cfg.ai, by);
                if self.st.cfg.shows(Island::Ai) {
                    self.with_the_minute(Tick::Limits);
                } else {
                    self.after(Tick::Limits, 600_000);
                }
            }
            Tick::Agents => {
                Maker::ALL.into_iter().for_each(|by| self.look_at_agents(by));
                if self.st.cfg.alerts.any_agents() {
                    self.after(Tick::Agents, self.pause());
                }
            }
            Tick::Claude => self.look_at_claude(),
            Tick::Update => {
                if self.st.cfg.general.updates {
                    if !self.st.update.busy() {
                        self.ask_for_update();
                    }
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Reread => self.reread(),
            Tick::Restyle => self.restyle(),
            // Everything is built anew for another size, which would pull a slider from under the pointer.
            Tick::Settled if matches!(self.grab, crate::input::Grab::Slide(..)) => self.after(Tick::Settled, 300),
            Tick::Settled => {
                if let Some(size) = self.st.size.take() {
                    self.set(|c| c.general.size = size);
                }
                self.reserve();
                self.look_around();
            }
            // Not while Explorer still has a screen to go.
            Tick::Rooms if !taskbar::calm(Duration::from_millis(100)) => self.after(Tick::Rooms, 100),
            Tick::Rooms => self.rooms.follow(),
            Tick::Drives => self.look_for_drives(),
            Tick::Display => {
                self.after(Tick::Homes, 0);
                self.rebuild();
                // What comes back may have waited for this screen, and is on it before anybody shares it out.
                self.after(Tick::Reopen, 0);
                self.after(Tick::Tiles, 400);
                self.later(Tick::Pointers, 200);
            }
            Tick::Pointers => self.pointers(),
            Tick::Rehearse => self.rehearse(),
            Tick::Trim => self.trim(),
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_) | What::Widget(Island::Tray))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Start => self.replace_start(),
            Tick::Answer => {
                if let Some((id, _)) = self.unanswered.take().filter(|u| u.1 == wins::foreground()) {
                    self.bring_any(&id);
                }
            }
            Tick::Blinks => {
                if self.blinks.rest(Instant::now()) {
                    self.after(Tick::Blinks, REST.as_millis() as u64);
                }
                let blinks = &self.blinks;
                self.st.blinking.retain(|_, i| blinks.on(&(i.hwnd, i.uid)));
                self.dirty |= topic::APPS;
            }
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
                // SPI_SETWORKAREA
                if what == 0x2F && !self.trial() {
                    self.later(Tick::Rooms, 200);
                }
                let dark = util::all_dark();
                if std::mem::replace(&mut self.st.all_dark, dark) != dark {
                    self.dirty |= topic::POWER;
                }
                let (look, contrast) = (util::system_look(), util::contrast());
                if (look, contrast) != (self.st.look, self.st.contrast) {
                    (self.st.look, self.st.contrast) = (look, contrast);
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.region();
                self.look_at_keyboard();
                self.after(Tick::Display, 400);
            }
            Ev::Display => {
                // Before anybody else does anything with the windows.
                self.later(Tick::Homes, 0);
                self.after(Tick::Display, 400);
            }
            Ev::Plugged => self.after(Tick::Drives, 500),
            Ev::Time => {
                // The clock was set, or the time zone. The next turn was worked out with the old time.
                for t in [Tick::Minute, Tick::Clock] {
                    if self.waiting(t) {
                        self.later(t, 0);
                    }
                }
                // Events are kept in local time.
                if self.waiting(Tick::Calendars) {
                    self.later(Tick::Calendars, 2000);
                }
            }
            Ev::Resumed => {
                self.later(Tick::Homes, 0);
                keys::renew();
                rim::renew();
                self.after(Tick::Display, 800);
                self.ask_anew();
            }
            Ev::Sleeps => self.homes_before_dark(),
            Ev::Locked(on) => {
                if on {
                    self.homes_before_dark();
                }
                self.locked = on;
            }
            Ev::Visible(on) => {
                self.screen_time();
                if on {
                    self.homes_in_the_light();
                } else {
                    self.homes_before_dark();
                }
                self.visible = on;
                self.later(Tick::Homes, 0);
                self.look_at_keyboard();
                self.dirty |= topic::CLOCK;
                if on {
                    keys::renew();
                    rim::renew();
                    self.after(Tick::Display, 1500);
                    self.after(Tick::Look, 0);
                    if self.st.cfg.alerts.any_agents() {
                        self.after(Tick::Agents, 0);
                    }
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Saver(bit, on) => {
                let was = self.st.saving();
                self.st.saver = self.st.saver & !bit | if on { bit } else { 0 };
                if self.st.saving() != was {
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
            }
            Ev::Plan => {
                let _ = self.to.power.send(power::Pick::Refresh);
            }
            Ev::Brightness(v) => {
                let was = self.st.bright.replace(v);
                os::indicator::told(v, was.is_some_and(|b| b != v));
                // The slider in the panel follows.
                if matches!(self.panel(), Some(What::Quick(_))) && !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    let _ = self.to.light.send(power::Cmd::Refresh);
                }
                if was.is_none() {
                    self.dirty |= topic::VIEW;
                }
            }
            Ev::Explorer => {
                // Each of our windows hears this, and also when the tray asks programs for their icons. Every strip that is
                // given back and asked for again moves maximised windows and the icons of the desktop.
                let now = taskbar::main_bar();
                if now != 0 && std::mem::replace(&mut self.explorer, now) != now {
                    os::indicator::wake();
                    // A new taskbar knows nothing about the old one, nor about our strips.
                    if !self.trial() {
                        taskbar::cover_again();
                    }
                    for s in &mut self.screens {
                        s.forget_strip();
                    }
                    self.reserve();
                }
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
                self.save_now();
            }
            Ev::Call(Call::Quit) => self.quit("asked to by another copy or an installer"),
            Ev::Call(Call::Claude) => jobs::claude(&self.link),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Call(Call::Listed) => self.listed(),
            Ev::Drop(h, load, at, files, pictures, text) => self.dropped(h, load, at, files, pictures, text),
            Ev::Drag(h, load, at) => self.dragged(h, load, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        /// The title or the icon of a window is another one.
        const REDRAW: u32 = 6;
        const FLASH: u32 = 0x8006;
        const LANGUAGE: u32 = 8;
        if code == LANGUAGE {
            return self.look_at_keyboard();
        }
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                // One that is not on the bar has nothing there to mark, and some of those flash all day long.
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.dirty |= topic::APPS;
                    self.poke(&self.st.icon_of(&id, h), Poke::Hop(LEAP));
                    self.flashes(&id);
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            // Nothing of ours goes above what has just taken the whole screen: a game may lose it again over that.
            let full = wins::hides(wins::foreground());
            for s in self.screens.iter().filter(|s| full != Some(s.m.id)) {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        // Some programs count in their title, many times a second. A window that is not known yet cannot wait: it may have
        // had no title until now.
        let only_words = code == REDRAW && self.st.owner.contains_key(&h);
        self.after(Tick::Windows, if only_words { 500 } else { 40 });
    }
    /// How long until the next look at something that does not say when it changes. While nobody can see the screen that
    /// is seldom, but not never.
    fn pause(&self) -> u64 {
        if self.visible {
            2000
        } else {
            30_000
        }
    }
    /// Everything that Windows and others only tell once, or that cannot be had without a network: some of it may have been lost.
    fn ask_anew(&mut self) {
        self.after(Tick::Minute, 0);
        for t in [Tick::Weather, Tick::Calendars, Tick::Github, Tick::Mail] {
            self.later(t, 8000);
        }
        self.later(Tick::Phones, 4000);
        let _ = self.to.net.send(net::Cmd::Anew);
        let _ = self.to.audio.send(audio::Cmd::Refresh);
        let _ = self.to.media.send(media::Cmd::Sessions);
        self.device_came(3000);
        self.power();
        self.refresh_power();
    }
    /// One has connected or left, or may have. See to it after `ms`.
    fn device_came(&mut self, ms: u64) {
        (self.devices.next, self.devices.fresh) = (Instant::now() + Duration::from_millis(ms), true);
        self.cancel(Tick::Devices);
        self.look_at_devices();
    }
    /// The rings for batteries hear at once who comes and goes. What is left in them is read now and then, while they are seen.
    fn look_at_devices(&mut self) {
        // The button for Bluetooth names the one that is connected.
        let on = (self.st.cfg.date.devices || self.st.cfg.date.wants(Piece::Tile(Tile::Bluetooth))) && self.visible;
        if on != self.devices.watched {
            (self.devices.watched, self.devices.next) = (on, Instant::now());
            let _ = self.to.net.send(net::Cmd::WatchDevices(on));
        }
        if on && self.shows(|i| i == Island::Status) && !self.game {
            self.at(Tick::Devices, self.devices.next);
        } else {
            self.cancel(Tick::Devices);
        }
    }
    /// See what is plugged in, if anybody wants to know.
    fn look_for_drives(&self) {
        if self.st.cfg.quick.drives {
            jobs::drives(&self.link);
        }
    }
    /// See what the window in front is typed into with, if anybody can see the answer.
    pub fn look_at_keyboard(&mut self) {
        let on = self.st.cfg.date.keyboard != smooth_core::config::Shows::Never && self.st.cfg.date.names_keyboard(&keyboard::ids());
        let seen = on && self.visible && !self.game;
        let two_ways = self.st.keyboard.layouts.iter().any(|l| smooth_core::keyboard::writes_two_ways(l.id));
        keys::LANGUAGE.store(seen as u8 + (seen && two_ways) as u8, Relaxed);
        if !on {
            if self.to.keyboard.take().is_some() {
                self.st.keyboard = Default::default();
                self.dirty |= topic::KEYBOARD;
            }
            return;
        }
        if seen {
            // Our menu has the keyboard only for a moment, and is about the window behind it.
            let window = if self.shown.menu.is_some() && self.before != 0 { self.before } else { wins::foreground() };
            self.ask_keyboard(keyboard::Ask::Look(window));
        }
    }
    fn ask_keyboard(&mut self, a: keyboard::Ask) {
        let to = self.to.keyboard.get_or_insert_with(|| keyboard::start(self.link.post(Msg::Keyboard)));
        let _ = to.send(a);
    }
    /// Let a window type with another layout.
    pub fn type_with(&mut self, window: isize, id: isize) {
        self.ask_keyboard(keyboard::Ask::Choose(window, id));
    }
    /// The next one for the window in front, or the one before.
    pub fn next_layout(&mut self, by: i32) {
        self.ask_keyboard(keyboard::Ask::Next(wins::foreground(), by));
    }
    fn typed_with(&mut self, now: keyboard::Now) {
        let was = std::mem::replace(&mut self.st.keyboard, now);
        let now = &self.st.keyboard;
        // Another window may well have another language. That is no news, only a change is.
        if self.st.cfg.date.keyboard_pill && was.id != 0 && was.id != now.id && was.window == now.window {
            let name = now.layout().map_or(String::new(), |l| l.name.clone());
            self.st.hush();
            self.st.keyboard_until = Some(Instant::now() + Duration::from_millis(1500));
            crate::uia::announce(self, &name);
        }
        if self.st.keyboard.refused {
            self.say(tr("Keyboard language"), tr("That did not work"));
        }
        self.dirty |= topic::KEYBOARD;
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.ours(holder);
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
            self.forward(h);
        }
        still
    }
    /// Tell Windows where the icons of the windows are, so that they go there when they are minimised.
    fn aim(&self) {
        let ours = self.st.cfg.general.replace_taskbar && !self.trial() && self.visible && !self.game;
        let at = |w: &wins::Win| {
            let monitor = if self.st.cfg.bar.all_screens { w.monitor } else { self.st.main };
            let icon = self.screens.iter().find(|s| s.m.id == monitor)?.icon(self.st.owner.get(&w.hwnd)?)?;
            Some((w.hwnd, icon))
        };
        win::aim(self.st.wins.iter().filter(|_| ours).filter_map(at).collect());
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        // It was pressed, so at least it has to come back.
        let p = if self.st.cfg.bar.hop { p } else { Poke::Up };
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
            if let Some(id) = self.st.owner.get(&h) {
                self.st.blinking.remove(id);
            }
            self.dirty |= topic::APPS;
        }
        // The time goes to the browser, not to a profile that may be gone tomorrow.
        self.used.0 = self.st.owner.get(&h).map(|id| self.st.profile(id).map_or(id, |p| &p.app).clone()).unwrap_or_default();
        self.browses();
        self.been_at_claude();
    }

    fn track(&mut self, t: Option<media::Track>) {
        let st = &mut self.st;
        match t.as_ref().and_then(|t| t.cover.as_ref()) {
            Some(p) if st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, p)) => {}
            Some(p) => {
                let tint = smooth_core::color::accent(&p.rgba());
                st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
            }
            None => st.cover = None,
        }
        // Whoever points at the music sees the song, and it is not to jump under the pointer.
        if let Some(d) = st.song_news(t.as_ref()).filter(|_| st.reach.is_none()) {
            st.song_until = Some(Instant::now() + d);
            for s in &self.screens {
                s.land(Island::Status, self.motion);
            }
        }
        st.silent = t.as_ref().filter(|t| !t.playing).map(|_| st.silent.unwrap_or_else(Instant::now));
        st.track = t;
        self.dirty |= topic::MEDIA;
        self.lyrics();
        if self.st.track.is_none() && self.panel() == Some(&What::Player) {
            self.close(false);
        }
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
                if st.between_songs(t.as_ref(), self.shown.panel.is_some() || st.reach.is_some()) {
                    self.next_track = t;
                    self.after(Tick::Song, 350);
                } else {
                    self.cancel(Tick::Song);
                    self.track(t);
                }
            }
            Msg::Songs(key, found) => {
                if found.is_some() {
                    self.songs.insert(key, found);
                } else {
                    self.songs.remove(&key);
                    if self.st.music().is_some_and(|t| song_key(t) == key) {
                        // Not at once, or a server in trouble would hear from us all the time.
                        self.wish = key;
                        self.later(Tick::Lyrics, 60_000);
                    }
                }
                self.lyrics();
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
                    os::indicator::volume_ends(s.volume <= 0.0 || s.volume >= 1.0);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    // The first news only says how things are.
                    let there = std::mem::replace(&mut self.output, self.st.sound.device.clone());
                    if let Some(d) = self.st.sound.devices.iter().find(|d| !there.is_empty() && d.id != there && d.id == self.st.sound.device) {
                        let (glyph, name) = (if d.headphones { g::HEADPHONES } else { g::SPEAKER }, d.name.clone());
                        self.hint(glyph, &name, "");
                    }
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Heard(h) => self.volume_shown(Some(h)),
            // One connection is reported many times.
            Msg::Device => self.device_came(1500),
            Msg::Brightness(v) => {
                if self.tells_brightness() {
                    self.brightness_shown(v);
                }
            }
            Msg::Net(mut n) => {
                if n.switched != self.switched {
                    n.keep_switches(&st.net);
                }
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
            Msg::Night => self.look_at_night(),
            Msg::Xbox(on) => {
                if self.xbox != on {
                    self.xbox = on;
                    self.reserve();
                    self.look_around();
                }
            }
            // It may still be on its way when nobody wants to know any more.
            Msg::Keyboard(now) if self.to.keyboard.is_some() => self.typed_with(now),
            Msg::Keyboard(_) => {}
            Msg::Desks(d) => {
                self.st.virtuals = d;
                self.dirty |= topic::APPS;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Numbers(n) => {
                st.numbers = n;
                self.dirty |= topic::APPS;
            }
            Msg::NotSaved(p) => self.not_saved(&p),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.stir(60);
                self.tray_foreground(false);
                self.mark_front();
                self.replace_start();
                self.look_at_keyboard();
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Grabbed(h)) => {
                self.grabbed(h);
                self.tile_grabbed(h);
            }
            Msg::Windows(wins::Change::Dropped(h)) => {
                self.home_dropped(h);
                self.tile_dropped(h);
                self.after(Tick::Windows, 40);
            }
            Msg::Windows(wins::Change::Moved(by_keys)) => {
                self.stir(60);
                self.after(Tick::Homes, 500);
                if self.shares() {
                    self.after(Tick::Settle, 300);
                }
                if let Some(h) = by_keys {
                    self.by_keys(h);
                }
            }
            Msg::Windows(wins::Change::Followed) => self.ring_follows(),
            Msg::Windows(wins::Change::Banner) => {
                self.to.notes(notify::Cmd::Look);
                if self.banner.shown(Instant::now()) {
                    wins::let_banner();
                }
                self.later(Tick::Banner, 2500);
            }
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
            Msg::Stats(s, top, ask) => {
                let was = views::bar::meters(st);
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                if ask.gpu {
                    st.gpu.next(s.gpus.iter().map(|g| (g.id, g.load)), 60);
                }
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats.follow(s, &ask);
                st.rooms.say(&st.cfg.bar, &st.stats);
                if let Some(t) = top {
                    st.top = t;
                }
                // A curve always moves on, and a panel shows more than the bar.
                self.dirty |= if matches!(self.shown.panel.as_ref().map(|p| &p.what), Some(What::Widget(_))) {
                    topic::STATS
                } else {
                    views::bar::meters(st).iter().zip(&was).filter(|(now, was)| now != was).fold(views::bar::curves(st), |all, (m, _)| all | m.0)
                };
                self.measure();
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Written(id, text) => self.written(id, text),
            Msg::Brought(all, text) => self.brought(all, text),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Unheard(id) => {
                self.unanswered = None;
                self.show(&id);
            }
            Msg::NotOpened(name) => self.say(tr("That did not work"), &name),
            Msg::Dropped(all, after) => self.pin_dropped(&all, after.as_deref()),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| brought(k));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::StartPins(v) => {
                let v = v.unwrap_or_default();
                if v.is_empty() {
                    return self.say(tr("That did not work"), tr("Windows does not tell what is pinned there"));
                }
                let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
                let shared = shared(&st.apps);
                let ids: Vec<String> = v.iter().map(|p| smooth_core::tasks::mend_pin(&p.id, &v, &apps, &shared)).collect();
                // The pins of the bar, which Start shows until it has its own, are on the bar anyway.
                self.set(|c| {
                    let pins = c.bar.start_pins.get_or_insert_default();
                    ids.iter().for_each(|id| pins.set_pin(id, true));
                });
                self.say(tr("The pins are in Start now"), "");
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone = st.apps.iter().filter(|a| !v.iter().any(|b| b.id == a.id));
                // Before Windows knew a new app there was at best the icon of its window to be had. The first list
                // is no news, though: only what could not be found comes again.
                let first = st.apps.is_empty();
                let new = v.iter().filter(|a| !st.apps.iter().any(|b| b.id == a.id));
                let new = new.filter(|a| !first || matches!(st.icons.borrow().get(&a.id), Some(None)));
                let other: Vec<String> = gone.chain(new).map(|a| a.id.clone()).collect();
                if !other.is_empty() {
                    st.icons.borrow_mut().retain(|k, _| !other.contains(k));
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            // Whoever writes may not be done yet.
            Msg::DataChanged => self.after(Tick::Reread, 300),
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&pair(tr("That did not work"), name), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let bar = st.pins().contains(&id).then(|| st.pins().to_vec());
                if st.cfg.bar.start_pins.as_ref().is_some_and(|v| v.contains(&id)) || bar.is_some() {
                    self.set(|c| {
                        if let Some(start) = &mut c.bar.start_pins {
                            start.set_pin(&id, false);
                        }
                        if let Some(mut pins) = bar {
                            pins.retain(|p| *p != id);
                            c.bar.pins = Some(pins);
                        }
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
            Msg::MemoGone(path, gone) => self.recycled(path, gone),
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
            Msg::Documents(turn, files) => {
                if jobs::DOCUMENTS.counts(turn) && self.shown.menu.is_some() && !files.is_empty() {
                    st.jumps.insert(0, Group { title: tr("Recent").into(), jumps: smooth_core::jumps::documents(files) });
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    crate::search::found(st, &v);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(turn, _) if !jobs::WEATHER.counts(turn) => {}
            Msg::Towns(turn, _) | Msg::Here(turn, _) if !jobs::TOWNS.counts(turn) => {}
            Msg::Events(turn, ..) if !jobs::CALENDARS.counts(turn) => {}
            Msg::Github(turn, _) if !jobs::GITHUB.counts(turn) => {}
            Msg::Weather(_, w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Here(_, Some((lat, lon))) => {
                let town = smooth_core::feeds::Town { name: tr("Where I am").into(), region: String::new(), lat, lon };
                self.set(|c| c.weather.town = Some(town));
            }
            Msg::Here(..) => self.say(tr("Windows does not tell where you are"), tr("Allow location access for desktop apps")),
            Msg::Towns(_, v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(_, v, all) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
                if !all {
                    self.later(Tick::Calendars, 5 * 60_000);
                }
            }
            Msg::Github(_, v) => match v {
                Some(v) if st.github != v => {
                    st.github = v;
                    self.dirty |= topic::GITHUB;
                }
                Some(_) => {}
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
            // Not at once, as many write in pieces.
            Msg::MoreLimits => self.after(Tick::Limits, 1000),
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
                self.quit("made way for its new version");
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update(Which::Newest)) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(by, now, files) => {
                if st.cfg.alerts.of(by) != Agents::Off {
                    self.agents[by as usize].files = files;
                    self.agents(by, now);
                }
            }
            Msg::Claude(now) => self.claude(now),
            Msg::Wallpaper(small, accent, blurred) => {
                let other = replace_pictures(&mut st.desktops, small);
                let glass = replace_pictures(&mut self.walls, blurred);
                let accent = accent.unwrap_or(smooth_core::color::hue::START);
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                if other {
                    self.dirty |= topic::WALL;
                }
            }
            Msg::DesktopChanged => self.wallpaper(),
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id, path);
            }),
            Msg::ChosenTool(t, path) => self.set(move |c| *c.tools.slot(t) = path.clone()),
            Msg::Kept(Ok(())) => self.say(tr("The settings are saved"), ""),
            Msg::Kept(Err(e)) => self.say(tr("That did not work"), &e),
            Msg::Loaded(None) => self.say(tr("That did not work"), tr("This file does not hold settings of Sheer")),
            Msg::Loaded(Some(new)) => {
                // Which programs start, who gets the password of a mailbox and which phones are ours is not for a file to say that
                // may come from somebody else.
                self.set(|c| {
                    let general = smooth_core::config::General { welcomed: c.general.welcomed, ..new.general.clone() };
                    let own = std::mem::take(c);
                    *c = Config { general, tools: own.tools, mail: own.mail, phone: own.phone, discord: own.discord, ..*new };
                });
                self.say(tr("The settings are loaded"), "");
            }
            Msg::Picked(p) => self.picked(p),
            Msg::Drives(d) => {
                if self.st.drives != d {
                    self.st.drives = d;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Ejected(d, done) => {
                self.st.ejecting.retain(|n| *n != d.number);
                self.dirty |= topic::POWER;
                if done {
                    self.st.drives.retain(|x| x.number != d.number);
                    self.say(tr("Safe to remove"), &d.name());
                } else {
                    self.say(tr("Could not be ejected"), &tr("Something on {} may still be open").replace("{}", &d.name()));
                }
                self.after(Tick::Drives, 500);
            }
            Msg::Recycled(what) => self.say(tr("Moved to the Recycle Bin"), &what),
        }
    }

    // The desktop around.

    /// What goes by the region of Windows: the digits that belong to the language there, and the day a week begins with.
    fn region(&mut self) {
        let zero = util::zero_digit(smooth_core::i18n::language_code()).unwrap_or(smooth_core::i18n::zero());
        let week = std::mem::replace(&mut self.st.week, util::first_day());
        if self.gfx.shared.set_locale(smooth_core::i18n::tag(), zero) || week != self.st.week {
            self.dirty |= topic::ALL;
        }
    }
    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let sys = self.st.look;
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&self.st.cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.region();
        self.st.rtl = smooth_core::i18n::rtl();
        let cfg = &self.st.cfg;
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let own = sys.accent.filter(|_| cfg.look.accent == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm || self.st.saving() { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !self.st.moves(),
        };
        let round = cfg.bar.round_icons;
        self.st.mix(dark, own.unwrap_or(self.st.accent));
        self.later(Tick::Pointers, 200);
        let dark = self.st.pal.dark;
        if (crate::icons::LIGHT.swap(!dark, Relaxed) == dark) | (crate::icons::ROUND.swap(round, Relaxed) != round) {
            self.st.icons.borrow_mut().retain(|k, _| brought(k));
        }
        self.tray_pictures();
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
        let glass = self.wallpaper_glass();
        // The accent colour needs the main screen only.
        let n = if glass || self.st.cfg.bar.zone(Island::Wallpaper).is_some() { self.screens.len() } else { 1 };
        let v = self.screens.iter().take(n).map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect();
        jobs::wallpaper(&self.link, v, glass);
    }

    /// The screens that get a bar. Notes on the way which ones there are to choose from.
    fn monitors(&mut self) -> Vec<util::Monitor> {
        let all = util::monitors();
        let displays = Display::list(&all, &util::monitor_names());
        if self.st.displays != displays {
            self.st.displays = displays;
            self.dirty = topic::ALL;
        }
        match self.run.screens {
            0 => self.with_bar(&self.st.cfg).into_iter().map(|n| all[n].clone()).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn with_bar(&self, c: &Config) -> Vec<usize> {
        c.bar.bars(&self.st.displays.iter().map(|d| d.key.as_str()).collect::<Vec<_>>())
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        // A game that changes the resolution brings us here while it has the screen.
        let full = wins::hides(wins::foreground());
        for m in self.monitors() {
            let game = self.game && taken(full.as_slice(), m.id);
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m, full == Some(m.id), game)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        self.st.bars = self.screens.iter().map(|s| s.m.id).collect();
        // The one that told may be gone.
        self.st.told_on = None;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| brought(k));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Until somebody has seen it.
    fn welcome(&mut self) {
        if !self.st.cfg.general.welcomed && !self.run.hands_off && !self.screens.is_empty() {
            self.open(What::Welcome(0), None, None);
        }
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
        self.end_peek();
        (self.shown, self.hover, self.edge, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None, None);
        self.st.reach = None;
        self.grab = crate::input::Grab::None;
        self.st.pin_drag = None;
        self.st.start_folder = None;
        self.cancel(Tick::StartGroup);
        self.st.tray_drag = None;
        self.gfx.recover();
        let none = self.screens.is_empty();
        if self.build().is_ok() {
            let gone = std::mem::take(&mut self.failed) >= GIVE_BACK;
            if gone {
                self.take_over();
            } else {
                self.reserve();
            }
            if none || gone {
                self.welcome();
            }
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

    /// The words that go with what is playing, as far as they are known. Who skips through a list wants none of them, so
    /// nobody is asked before a song has played for a moment.
    fn lyrics(&mut self) {
        let song = self.st.music().filter(|t| self.st.cfg.pill.lyrics && t.duration > 0.0);
        let found = song.and_then(|t| Some((self.songs.get(&song_key(t))?, t.duration)));
        let lines = found.and_then(|(all, length)| Some(lyrics::pick(all.as_ref()?, length).map_or_else(|| [].into(), |s| s.lines.clone())));
        let wish = song.filter(|t| found.is_none() && t.playing && !self.run.hands_off).map(song_key).unwrap_or_default();
        if wish != self.wish {
            self.cancel(Tick::Lyrics);
            if !wish.is_empty() {
                self.after(Tick::Lyrics, 1200);
            }
            self.wish = wish;
        }
        if lines != self.st.lyrics {
            self.st.lyrics = lines;
            self.dirty |= topic::MEDIA;
        }
    }
    /// Once for each song.
    fn ask_lyrics(&mut self) {
        let key = std::mem::take(&mut self.wish);
        let Some(t) = self.st.music().filter(|t| song_key(t) == key) else { return };
        let url = lyrics::address(&t.title, &t.artist, t.duration);
        if self.songs.len() > 200 {
            self.songs.clear();
        }
        self.songs.insert(key.clone(), if url.is_some() { None } else { Some(vec![]) });
        if let Some(url) = url {
            jobs::songs(&self.link, key, url);
        }
        self.lyrics();
    }
    /// Whether a panel with the music card is open.
    pub fn music_card(&self) -> bool {
        matches!(self.panel(), Some(What::Home | What::Player))
    }
    fn sings(&self) -> bool {
        let read = self.music_card() && self.st.tab == Tab::Lyrics;
        let shown = self.sees_music() && crate::views::singing(&self.st);
        (read || shown) && self.st.music().is_some_and(|t| t.playing)
    }
    fn next_line(&self) -> Option<u64> {
        let now = self.st.music()?.now();
        let next = self.st.lyrics.as_ref()?.iter().find(|l| l.at > now)?;
        Some(((next.at - now) * 1000.0) as u64 + 5)
    }
    /// Can the music be seen with the date on some screen? Next to a game it can, on another one.
    fn sees_music(&self) -> bool {
        self.visible && self.screens.iter().any(|s| s.side.shows(Island::Status) && self.st.live(s.m.id) == Live::Media)
    }
    /// Whether somebody can see there how far the song is.
    fn progress(&self) -> bool {
        self.st.cfg.pill.progress && self.sees_music()
    }
    /// The screen where the pointer is on the music next to the date, and how wide the island is. On an upright bar there is more
    /// to say than there is room for, whatever it is about. The rest of the island is about other things in both cases.
    fn over_music(&self) -> Option<(isize, f32)> {
        let (win, slot @ (Slot::Bar(Island::Status) | Slot::Beside), place) = self.hover? else { return None };
        let s = self.screens.iter().find(|s| s.input == win)?;
        let (f, what) = (s.surface(slot)?, self.st.live(s.m.id));
        if s.edge.upright() {
            let on = slot == Slot::Beside || place == Some(crate::overlay::SIGN);
            return (on && what != Live::Idle && what == self.st.rests()).then(|| (s.m.id, views::bar::beside_size(&self.st, &self.gfx.shared, s.ctx).0));
        }
        (self.st.cfg.pill.keys && what == Live::Media && f.page.on_music(place?)).then_some((s.m.id, f.rect.w))
    }
    /// Its keys come when the pointer rests there, not when it passes by, and go with it. Next to an upright bar they are on glass
    /// of their own, so the pointer has a moment to get there.
    pub fn media_keys(&mut self) {
        match (self.over_music(), self.st.reach) {
            (Some(o), Some(k)) if o.0 == k.monitor => self.cancel(Tick::Reach),
            (None, None) => self.cancel(Tick::Reach),
            (None, Some(_)) if self.st.edge().upright() => {
                if !self.waiting(Tick::Reach) {
                    self.after(Tick::Reach, 260);
                }
            }
            (_, Some(_)) => {
                self.st.reach = None;
                self.dirty |= topic::LIVE;
            }
            (Some(_), None) if !self.waiting(Tick::Reach) => self.after(Tick::Reach, 140),
            _ => {}
        }
    }
    /// Show for a moment that something small has changed.
    pub fn hint(&mut self, glyph: char, what: &str, how: &'static str) {
        if self.st.cfg.pill.changes {
            self.st.hush();
            self.st.hint = Some(Hint { glyph, what: what.into(), how, until: Instant::now() + Duration::from_millis(1800) });
            self.dirty |= topic::LIVE;
        }
    }
    /// Whether the bar shows the brightness, and not Windows. That needs a bar that can be seen: on the lock screen there is none.
    fn tells_brightness(&self) -> bool {
        self.st.cfg.pill.brightness && self.st.bright.is_some() && self.visible && !self.game && !self.trial() && !self.screens.is_empty()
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
            self.tray_hover.end();
            self.st.tray.clear();
            self.st.badges.clear();
            self.st.progress.clear();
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
            util::set_trial(false);
            self.anew();
            self.take_over();
        }
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        let ours = c.general.replace_taskbar && !self.trial() && !self.xbox;
        let (on, crown) = (ours && c.bar.reserve_space, ours && c.status.reserve_space);
        for s in &mut self.screens {
            s.reserve(&self.st, on && self.st.hide_on(s.m.id) == Hide::Never, crown);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            let search = &self.st.cfg.search;
            jobs::apps(&self.link, search.folders && search.apps_as == AppsAs::List);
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
        let shared = shared(&st.apps);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps, &shared);
        let bar = st.cfg.bar.pins.as_deref().map(mend);
        let mut start = st.cfg.bar.start_pins.clone();
        if let Some(pins) = &mut start {
            pins.mend(|id| smooth_core::tasks::mend_pin(id, &st.shortcuts, &apps, &shared));
        }
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Pin what was dropped between the apps to that place.
    fn pin_dropped(&mut self, all: &[smooth_core::tasks::Shortcut], after: Option<&str>) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mut ids: Vec<String> = vec![];
        for id in all.iter().map(|s| smooth_core::tasks::stands_for(s, &apps, &shared)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        smooth_core::tasks::put(&mut st.order, &ids, after);
        let pins = st.order.iter().filter(|o| ids.contains(o) || st.pins().contains(o)).cloned().collect();
        self.set(|c| {
            c.bar.pins = Some(pins);
            c.bar.hidden_apps.retain(|h| !ids.contains(h));
        });
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let (on_bar, in_switcher) = wins::all_desktops();
        let all = self.lister.list(on_bar || in_switcher);
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let pins = st.pins().to_vec();
        let mut owner = HashMap::new();
        for (w, _) in &all {
            let was = st.owner.get(&w.hwnd).map_or("", |o| o);
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            // The profiles of a browser stay apart, as soon as they say what they are.
            let mut profile = |app: &str| {
                if smooth_core::tasks::is_profile(&w.aumid, app) && !st.profiles.contains_key(&w.aumid) {
                    st.profiles.extend(wins::profile(w.hwnd, app).map(|p| (w.aumid.clone(), p)));
                }
                st.profiles.contains_key(&w.aumid)
            };
            let id = own.unwrap_or_else(|| {
                let app = match smooth_core::tasks::match_window(&w.aumid, &w.exe, &w.title, was, &apps, &shared) {
                    Some(i) if profile(apps[i].0) => &w.aumid,
                    Some(i) => apps[i].0,
                    // A pinned program that is not in the app list goes by its path.
                    None if !w.exe.is_empty() => &w.exe,
                    None => &w.aumid,
                };
                smooth_core::tasks::pinned_as(app, &pins, &st.shortcuts).to_string()
            });
            owner.insert(w.hwnd, id);
        }
        let left_out = smooth_core::tasks::left_out(all.iter().map(|(w, aside)| (owner[&w.hwnd].as_str(), *aside)));
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        let list: Vec<wins::Win> = all.into_iter().filter(|(w, aside)| smooth_core::tasks::shown(&owner[&w.hwnd], *aside, &st.cfg.bar.always_show)).map(|w| w.0).collect();
        // From here on the others do not exist.
        owner.retain(|h, _| list.iter().any(|w| w.hwnd == *h));
        st.away = list.iter().map(|w| w.hwnd).filter(|h| !on_bar && wins::elsewhere(*h)).collect();
        let pairs: Vec<(isize, String)> = list.iter().filter(|w| !st.away.contains(&w.hwnd)).map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let mut tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        if st.cfg.bar.recent > 0 {
            for t in smooth_core::tasks::opened(&tasks, &st.tasks) {
                st.closed.retain(|c| *c != t.id);
                st.closed.insert(0, t.id.clone());
            }
            let known = |id: &&str| st.apps.iter().any(|a| a.id == **id) && !st.cfg.bar.hidden_apps.iter().any(|h| h == *id);
            let lately = st.closed.iter().map(String::as_str).chain(st.screen.lately()).filter(known);
            tasks.extend(smooth_core::tasks::recent(&tasks, lately, st.cfg.bar.recent.into()));
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        let news = tasks != st.tasks || list != st.wins;
        if news {
            self.dirty |= topic::APPS;
        }
        if left_out != st.left_out {
            // The settings list them.
            st.left_out = left_out;
            self.dirty |= topic::VIEW;
        }
        st.attention.retain(|h| owner.contains_key(h));
        st.opened.retain(|h| owner.contains_key(h));
        // Older windows are at the back.
        let new: Vec<isize> = list.iter().rev().map(|w| w.hwnd).filter(|h| !st.opened.contains(h)).collect();
        st.opened.extend(new);
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        if news {
            // Once it has come to rest.
            self.later(Tick::Desk, 2000);
            self.after(Tick::Homes, 500);
            if self.st.desks.run.is_some() {
                // One of those that come back goes to its screen before anybody arranges it on this one.
                self.after(Tick::Reopen, 0);
            }
            if self.shares() || self.panel() == Some(&What::Tiles) {
                // What only shows up for a moment moves nobody.
                self.after(Tick::Tiles, 100);
            }
        }
        self.recent.retain(|h| wins::exists(*h));
        for h in self.switch_all.clone() {
            if !self.st.wins.iter().any(|w| w.hwnd == h) {
                self.unlist(h);
            }
        }
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        // Nor is there anything left when all apps have room on the bar again.
        if self.panel() == Some(&What::Widget(Island::Apps)) {
            let sh = &self.gfx.shared;
            if self.screens.iter().any(|s| s.m.id == self.st.monitor && !crate::layout::more_apps(&self.st, sh, s.ctx)) {
                self.close(!self.soft);
            }
        }
        if let Some(p) = &self.passing {
            // The question of Windows about an administrator belongs to what was started, and may wait minimized.
            let asks = |w: &&wins::Win| if w.minimized { wins::is_consent(w.hwnd) } else { !p.known.contains(&w.hwnd) };
            let h = self.st.wins.iter().find(asks).map(|w| w.hwnd);
            if let Some(h) = h {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start and the switcher take focus from the game. Keep checking the window it will return to.
        let open = self.panel().is_some() || self.switching();
        let front = if self.game && open && self.before != 0 && self.ours(foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        let behind = wins::behind_desktop();
        let scaled = wins::scaled();
        self.reached.clear();
        self.reached_top.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.hide_on(s.m.id) == Hide::Covered && in_sight(&self.st.wins, &behind).any(reaches) {
                self.reached.push(s.m.id);
            }
            let to_the_top = |w: &wins::Win| wins::reaches(w.hwnd, s.m.id, s.top_area(&self.st));
            if self.st.top_on(s.m.id) && self.st.cfg.status.hide == Hide::Covered && in_sight(&self.st.wins, &behind).any(to_the_top) {
                self.reached_top.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = in_sight(&self.st.wins, &behind).find(|w| w.monitor == s.m.id).map(|w| w.hwnd);
            if self.xbox || scaled.contains(&s.m.id) || [Some(front).filter(|h| !behind.contains(h)), top].into_iter().flatten().any(|h| wins::hides(h) == Some(s.m.id) && !wins::lies_over(h, s.input))
            {
                covered.push(s.m.id);
            }
        }
        for s in &mut self.screens {
            // What is full screen has no bar next to it.
            let filled = self.st.cfg.bar.backing == Backing::Filled && !covered.contains(&s.m.id) && self.st.wins.iter().any(|w| !w.minimized && wins::fills(w.hwnd, s.m.id));
            if std::mem::replace(&mut s.filled, filled) != filled {
                self.dirty |= topic::VIEW;
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            let large = || wins::hides(front).is_some() || scaled.contains(&wins::monitor_of(front));
            self.xbox || known && large() || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let was_game = self.game;
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        let changed = game != self.game;
        if changed {
            self.game = game;
            if game {
                self.shown.stays = None;
                self.shut(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            self.dirty |= topic::CLOCK;
        }
        for s in &mut self.screens {
            let on = s.corners(&self.st).any(|c| self.st.wins.iter().any(|w| !w.minimized && wins::reaches(w.hwnd, s.m.id, c)));
            s.spare(&self.st, on);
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
        let moved = std::mem::replace(&mut self.covered, covered) != self.covered;
        if moved || game != was_game {
            self.after(Tick::Tiles, 200);
        }
        // Where nobody has the taskbar any more, that of Windows is wanted again, but not on top of a game.
        if self.st.other.is_some_and(|o| o.gone) && self.covered.is_empty() && !game && taskbar::hidden() {
            taskbar::give_back(Duration::ZERO);
        }
        if self.game || changed || moved {
            self.leave_to_game();
        }
        // The settings stay open next to other windows, but not on top of a video.
        let below_it = |p: &Option<Panel>| p.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && self.covered.contains(&p.monitor) && wins::hides(front) == Some(p.monitor));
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
            let full = self.full(id);
            if self.screens[n].keep_off(&self.st, full) {
                self.dirty |= topic::CLOCK;
            }
            self.crown(n, full);
            let s = &self.screens[n];
            let away = full || self.st.hide_on(id) == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            // As the taskbar of Windows does, until somebody has looked.
            let called = away && !full && self.st.cfg.bar.on_alert && self.st.alerts(id) && !self.quiet();
            let s = &self.screens[n];
            // What stands by itself or hangs on the status bar does not need the bar.
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what) || p.from.hangs());
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at)) || self.shown.aim.is_some_and(|a| a.0 == id);
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id && !p.from.hangs());
            // A screenshot preview can float above the date while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the date, while it is pointed at.
            let pointed = s.side == Side::News && matches!(self.hover, Some((w, Slot::Bar(Island::Status) | Slot::Beside, _)) if w == s.input);
            let alone = s.crowned() || self.st.apart.is_some_and(|a| a.0 == id);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: called || panel == Some(false) && !shot || panel.is_none() && menu || self.st.digits && id == self.st.main && !full,
                middle: alone || panel == Some(true) || self.shown.stays.as_ref().is_some_and(|p| p.monitor == id) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(id, full),
            });
            if s.side != side {
                // A song that is over, and is only kept for the next one, does not come out with the bar.
                if side.shows(Island::Status) && !s.side.shows(Island::Status) && self.waiting(Tick::Song) {
                    self.cancel(Tick::Song);
                    self.tick(Tick::Song);
                }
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
    /// Is that screen taken by something that fills it, or by the game?
    fn full(&self, id: isize) -> bool {
        if self.game {
            taken(&self.covered, id)
        } else {
            self.covered.contains(&id)
        }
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
            if self.st.hide_on(id) != Hide::Never && (s.side != Side::Here || self.revealed == Some(id)) {
                edges.push((s, s.edge, s.reach()));
            }
            if self.st.top_on(id) && self.st.cfg.status.hide != Hide::Never && (!s.crowned() || self.called_top == Some(id)) {
                edges.push((s, Edge::Top, [s.m.x, s.m.x + s.m.w]));
            }
        }
        if edges.is_empty() {
            return rim::hold(vec![]);
        }
        let area = |m: &util::Monitor| [m.x, m.y, m.w, m.h];
        let all: Vec<_> = util::monitors().iter().map(area).collect();
        // Beside another program the bar takes its time to come.
        let ms = if self.st.cfg.bar.hold_for == Hold::Briefly { 250 } else { 500 } + if self.st.other.is_some() { 220 } else { 0 };
        rim::hold(edges.into_iter().flat_map(|(s, edge, along)| Rim::along(area(&s.m), edge, along, &all, ms, (40.0 * s.scale) as i32)).collect());
    }
    /// Show the status bar on that screen, or hide it. `full`: something there is full screen.
    fn crown(&mut self, n: usize, full: bool) {
        let s = &self.screens[n];
        let id = s.m.id;
        let hangs = |p: &Option<Panel>| p.as_ref().is_some_and(|p| p.monitor == id && p.from.hangs());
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
    /// Has the bar something to say that is worth coming out for? Over a video only the volume and the brightness are,
    /// unless notifications are wanted there too.
    fn news(&self, monitor: isize, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the bar in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let level = [st.volume_until, st.light.map(|l| l.1)].into_iter().flatten().any(|t| t > now);
        let told = st.tells(monitor) && (code || st.message().is_some() && st.apart.is_none());
        let song = st.music().is_some() && st.song_until.is_some_and(|t| t > now);
        let small = [st.hint.as_ref().map(|h| h.until), st.keyboard_until].into_iter().flatten().any(|t| t > now);
        level || (!full || st.cfg.alerts.over_full) && told || !full && (st.shot.is_some() || song || small)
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
        // The settings may name a screen. Otherwise it is where the user is, or where there is room.
        let here = self.st.told_on.unwrap_or_else(|| self.here());
        let free = |s: &&Overlay| self.st.tells(s.m.id) && (self.st.cfg.alerts.over_full || !self.full(s.m.id));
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
    /// Where the pointer is on the desktop, or where a finger was a moment ago. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        match self.touched {
            _ if self.run.hands_off => self.last,
            Some((at, when)) if when.elapsed() < crate::input::RESTS => at,
            _ => util::cursor(),
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.off_edge((x, y)))
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.along((x, y)))
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0)) && !s.spares(self.pointer())
    }
    /// How far down that screen the pointer is, if it is there.
    fn down(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some((y - s.m.y) as f32)
    }
    pub fn at_top(&self, s: &Overlay) -> bool {
        self.down(s).is_some_and(|d| d <= (6.0 * s.scale).max(4.0)) && !s.spares_top(self.pointer())
    }
    fn near_top(&self, s: &Overlay) -> bool {
        self.down(s).is_some_and(|d| d < (self.st.cfg.status.height + 34.0) * s.scale)
    }
    fn near(&self, s: &Overlay) -> bool {
        // What an upright bar tells next to it can be much deeper than the islands.
        let on_it = s.edge.upright() && matches!(self.hover, Some((w, Slot::Bar(_) | Slot::Beside, _)) if w == s.input);
        on_it || self.depth(s).is_some_and(|d| (d as f32) < (72.0 + self.st.cfg.bar.distance) * s.scale)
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
        if matches!(self.grab, crate::input::Grab::Start { .. }) {
            win::capture(None);
            self.let_go();
        }
        if what != What::Start {
            self.st.start_folder = None;
        }
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let (island, stood) = self.stands(&what, monitor, by);
        let from = from.or(stood).or_else(|| Some(self.screen(monitor)?.anchor(&self.st).into())).unwrap_or_default();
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
        self.cover();
        // Before the keyboard: a hidden window cannot have it.
        self.leave_to_game();
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.show_focus(None);
        self.set_field(None);
        if fresh {
            if what == What::Start {
                self.theirs.opened();
            }
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        // The page that is open can be behind what the search in the settings has found.
        let behind = matches!(what, What::Settings(_)) && !self.st.sought().is_empty();
        if fresh || was || behind {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        if what == What::Switcher {
            self.free_from_game(monitor);
        } else {
            self.take_keyboard(monitor);
        }
    }
    /// Is this one of the windows that take the keyboard for us?
    fn ours(&self, h: isize) -> bool {
        self.screens.iter().any(|s| s.input == h)
    }
    /// Take the keyboard, and remember whose it was.
    fn take_keyboard(&mut self, monitor: isize) {
        let Some(h) = self.screen(monitor).map(|s| s.input).filter(|_| !self.run.hands_off) else { return };
        let front = wins::foreground();
        if front != h {
            if !self.ours(front) {
                self.before = front;
            }
            win::focus(h);
        } else if self.before == 0 {
            // The click that opened it brought us forward already.
            self.before = self.st.active;
        }
    }
    /// The switcher hears the keys without having the keyboard. But whatever has the whole screen has to lose it, and as soon as somebody
    /// wants to leave: a game can hold on to the pointer until then, and some only let go of the front when they notice, see
    /// `wins::Chosen`. Returns whether it has lost it now.
    pub fn free_from_game(&mut self, monitor: isize) -> bool {
        let front = wins::foreground();
        if self.run.hands_off || !(self.game || wins::hides(front).is_some() || rim::confined()) {
            return false;
        }
        // A hidden window cannot have it.
        self.leave_to_game();
        self.take_keyboard(monitor);
        let has = self.ours(wins::foreground());
        if has {
            win::release_cursor();
            self.switch_cursor = Some(self.pointer());
        }
        has && !self.ours(front)
    }
    /// Is somebody choosing a window with Alt+Tab?
    fn switching(&self) -> bool {
        !self.switch_all.is_empty()
    }
    /// Give the keyboard to a window that somebody wants to see.
    pub fn forward(&mut self, h: isize) {
        let over = self.covered.contains(&wins::monitor_of(h));
        wins::activate(h);
        self.chosen = over.then(|| wins::Chosen::new(h));
        if over {
            self.later(Tick::Front, 60);
        }
    }
    /// Go to a window, and only then close what is open. With ours gone first a game would have the keyboard back in between.
    pub fn go_to(&mut self, h: isize) {
        self.end_peek();
        self.forward(h);
        self.close(false);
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
    /// Say which of the tiles are being looked at. Nobody reads anything for the others. Those on the island of the date always are.
    fn watch(&mut self, panel: Option<&What>) {
        let main = matches!(panel, Some(What::Quick(Quick::Main)));
        let has = |t| main && self.st.cfg.quick.tiles.contains(&t) || self.st.cfg.date.wants(Piece::Tile(t));
        let microphones = has(Tile::Microphones);
        let net = net::Watch { hotspot: has(Tile::Hotspot), vpn: has(Tile::Vpn) || matches!(panel, Some(What::Quick(Quick::Vpn))) };
        if std::mem::replace(&mut self.microphones, microphones) != microphones {
            let _ = self.to.audio.send(audio::Cmd::WatchMicrophones(microphones));
        }
        if std::mem::replace(&mut self.watched, net) != net {
            let _ = self.to.net.send(net::Cmd::Watch(net));
        }
        if self.st.cfg.date.wants(Piece::Tile(Tile::NightLight)) {
            self.look_at_night();
            self.nights = self.nights || os::night::watch(self.link.post(|()| Msg::Night));
        }
    }
    fn look_at_night(&mut self) {
        // Until it is written down, our own change is the newer one.
        if !self.waiting(Tick::Night) {
            let now = os::night::get();
            if std::mem::replace(&mut self.st.night, now) != now {
                self.dirty |= topic::POWER;
            }
        }
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.watch(Some(w));
        self.st.mixer = false;
        if matches!(w, What::Quick(Quick::Main | Quick::Tray) | What::Widget(Island::Tray)) {
            tray::ask_again();
        }
        match w {
            What::Start => {
                self.st.start_folder = None;
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected, self.st.start) = (vec![], 0, Shows::Pins);
                self.st.can_hibernate = util::session::can_hibernate();
                self.st.open_folders.clear();
                self.st.user_picture = util::account_picture();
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
            What::Home | What::Calendar => {
                // Without the music card there would be no button to leave them.
                if !self.st.cfg.home.media && self.st.tab == Tab::Lyrics {
                    self.st.tab = Tab::Stash;
                }
                self.look_at_memos();
                self.st.day = self.st.today();
                self.st.unfolded = None;
                self.st.now = util::local_now();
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
                        self.look_for_drives();
                        self.st.all_dark = util::all_dark();
                        self.look_at_night();
                        let _ = self.to.net.send(net::Cmd::Refresh);
                        // The tile names the one that is connected.
                        let _ = self.to.net.send(net::Cmd::Devices);
                    }
                    _ => {}
                }
            }
            // What it has brought itself it knows without GitHub.
            What::Update(Which::Own) if !self.st.cfg.general.updates => {}
            What::Update(_) if self.st.update.release.is_none() => self.look_for_update(),
            What::Weather => self.st.forecast = 0,
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => {
                self.after(Tick::Limits, 0);
                self.after(Tick::Claude, 0);
            }
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(i) if i.meter() => {
                self.st.top.clear();
                // How hard each program works also takes two looks.
                self.looks = 0;
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                let texts = [
                    (Field::Name, c.general.name.as_str()),
                    (Field::Words, &c.pill.words),
                    (Field::Engine, &c.search.own),
                    (Field::Github, &c.feeds.github),
                    (Field::PhoneName, &c.phone.name),
                    (Field::Find, ""),
                ];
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
        self.end_peek();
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
        self.end_peek();
        if matches!(self.grab, crate::input::Grab::Start { .. }) {
            win::capture(None);
            self.let_go();
        }
        self.stop_asking();
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.shown.panel = self.shown.stays.take();
        self.cover();
        match p.what {
            What::Switcher => self.clear_switch(),
            What::Start => self.theirs.closed(),
            _ => {}
        }
        self.commit_field();
        self.set_field(None);
        self.st.start_folder = None;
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
        if matches!(p.what, What::Settings(_)) {
            self.st.only = None;
        }
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.watch(None);
        self.show_focus(None);
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 60_000);
        self.later(Tick::Rehearse, 3000);
        self.let_keyboard_go(back);
    }
    /// `back`: return it to whoever had it.
    pub fn let_keyboard_go(&mut self, back: bool) {
        if back {
            self.hand_back();
        }
        self.before = 0;
        self.leave_to_game();
    }
    /// While the switcher is open a click anywhere is about it, on every screen. It has no focus to lose that would tell of
    /// a click beside it.
    fn cover(&mut self) {
        let on = self.panel() == Some(&What::Switcher);
        for s in &mut self.screens {
            s.cover(&self.st, on);
        }
    }
    /// On the screen of a game nothing of ours takes clicks, unless it was called there. The bar on another screen
    /// still does: a click that went through it would hit whatever is behind, and take the game's screen for nothing.
    fn leave_to_game(&self) {
        for s in &self.screens {
            let called = !self.soft && self.shown.panel.as_ref().is_some_and(|p| p.monitor == s.m.id) || self.switching() && self.switch_on == s.m.id;
            s.vanish(self.game && !called && taken(&self.covered, s.m.id));
        }
    }
    /// Return the keyboard to whoever had it, if it is still with us.
    fn hand_back(&mut self) {
        if self.before != 0 && self.ours(wins::foreground()) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd) && !wins::elsewhere(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        (self.st.wifi_ask, self.st.wifi_open, self.st.wifi_forget) = (None, None, None);
        self.st.wifi_show = false;
        self.st.drafts.retain(|f, _| !f.secret());
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.show_focus(None);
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
        // What was asked for another menu does not belong into this one.
        jobs::DOCUMENTS.next();
        if let What::Menu(Menu::App(id) | Menu::One(id, _)) = &what {
            self.st.jumps = if self.st.cfg.bar.jumps { smooth_platform::jumps::read(id) } else { vec![] };
            if self.st.cfg.bar.jumps && !has_recent(&self.st.jumps) && self.st.app(id).is_some() && smooth_platform::apps::opens_files(id) {
                jobs::documents(&self.link, id.clone());
            }
        }
        if let What::Menu(Menu::App(id) | Menu::One(id, _)) = &what {
            self.st.in_tray = self.windows_behind(id).is_empty() && self.icon_behind(id).is_some();
        }
        if what == What::Menu(Menu::Fonts) {
            self.st.fonts = self.gfx.shared.families();
        }
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.show_focus(None);
        match what {
            What::Menu(Menu::Power) => self.st.can_hibernate = util::session::can_hibernate(),
            What::Menu(Menu::Adapter) => self.st.adapters = stats::adapters(),
            _ => {}
        }
        self.shown.menu = Some(Panel { what, monitor, from, island: None });
        self.dirty |= topic::VIEW;
        self.take_keyboard(monitor);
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
                if !new.is_empty() {
                    self.banner.told(Instant::now());
                }
                // Even from an app that is muted. The banner may be a moment behind.
                if self.st.notes.iter().any(|n| n.asks && new.contains(&n.id)) && !wins::let_banner() {
                    self.banner.asked(Instant::now());
                }
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.mutes(n)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    if self.claude_said(&n) {
                        self.toast(n, To::Sender);
                    }
                }
                let notes = &self.st.notes;
                self.st.claude.said.retain(|s| notes.iter().any(|n| n.id == s.id));
            }
        }
        self.banners();
        self.dirty |= topic::NOTES;
    }
    /// What we show needs no banner of Windows. While we may not read it, there is only the banner.
    fn banners(&self) {
        let off = self.st.cfg.hides_banners() && !self.st.notes_denied && !self.trial() && !self.run.hands_off;
        if wins::NO_BANNERS.swap(off, Relaxed) && !off {
            wins::let_banner();
        }
    }
    /// Do others see the screen? Asked when there is something to tell, so nobody has to watch for it.
    fn shared(&self) -> bool {
        self.st.cfg.alerts.quiet_shared && os::privacy::shared()
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none()) || self.shared()
    }
    /// If there is a login code in this, the bar has it to be copied.
    pub fn offer_code(&mut self, text: &str, from: &str) -> bool {
        let Some(d) = smooth_core::codes::find(text).filter(|_| self.st.cfg.alerts.codes) else { return false };
        self.show_code(d, from);
        true
    }
    pub fn show_code(&mut self, code: String, from: &str) {
        self.keep(StashKind::Code { code: code.clone(), from: from.into() });
        if self.shared() {
            return;
        }
        self.st.code = Some(Code { digits: code, from: from.into(), copied: false, until: Instant::now() + CODE });
        self.st.told_on = self.teller();
        self.dirty |= topic::LIVE;
    }
    /// Let the bar say something.
    pub fn toast(&mut self, n: notify::Note, to: To) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        if again && n.tray.is_some() && self.st.toast.as_ref().is_some_and(|t| self.st.same_message(&n, &t.note)) {
            // Windows was faster, but only the program itself says who wants to know about a click.
            self.st.toast.as_mut().unwrap().note.tray = n.tray.clone();
        }
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // Agents are told about by `agents`, which knows the thread. OpenCode has more to say than it writes down.
        if [Maker::T3, Maker::Copilot].iter().any(|m| self.st.cfg.alerts.of(*m) != Agents::Off && self.st.app_by(*m).is_some_and(|a| a.id == self.st.sender(&n))) {
            return;
        }
        if self.offer_code(&format!("{}\n{}", n.title, n.body), if n.title.is_empty() { &n.app } else { &n.title }) {
            return;
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.queue(n, to, Duration::ZERO);
        }
    }
    /// Whoever only flashes says nothing, but can be named.
    fn flashes(&mut self, id: &str) {
        let told = self.st.toast.as_ref().is_some_and(|t| self.st.sender(&t.note) == id);
        let alerts = &self.st.cfg.alerts;
        if alerts.flashing && !told && !alerts.muted.iter().chain(&alerts.no_flash).any(|m| m == id) {
            let app = self.st.app_name(id);
            let body = tr("Wants your attention").into();
            self.toast(notify::Note { id: 0, app: app.clone(), aumid: id.into(), title: app, body, at: util::now(), face: None, click: None, source: None, tray: None, asks: false }, To::Flash);
        }
    }
    /// An icon in the notification area went blank. Some messengers let it blink when somebody writes.
    fn blank(&mut self, i: tray::Icon) {
        self.after(Tick::Blinks, REST.as_millis() as u64);
        if !self.blinks.blank((i.hwnd, i.uid), Instant::now()) {
            return;
        }
        let id = self.app_behind(&i);
        if id.is_empty() || self.st.owner.get(&self.st.active) == Some(&id) {
            return;
        }
        self.poke(&id, Poke::Hop(LEAP));
        self.flashes(&id);
        self.st.blinking.insert(id, i);
        self.dirty |= topic::APPS;
    }
    fn app_behind(&self, i: &tray::Icon) -> String {
        self.st.app_of(util::process_path(tray::owner_pid(i)).unwrap_or_default())
    }
    /// The icon an app has in the notification area, unless it has several.
    pub fn icon_behind(&self, id: &str) -> Option<tray::Icon> {
        let mut all = self.st.tray.iter().filter(|i| i.available() && self.app_behind(i) == id);
        all.next().filter(|_| all.next().is_none()).cloned()
    }
    /// The screen that tells about what has just come; none if all of them do.
    pub fn teller(&self) -> Option<isize> {
        let on = match self.st.cfg.alerts.screen {
            TellOn::All => return None,
            TellOn::Main => self.st.main,
            TellOn::Used => {
                // What is in front may be the desktop, which is on all of them.
                let front = wins::foreground();
                let window = self.st.wins.iter().any(|w| w.hwnd == front) || self.screens.iter().any(|s| s.input == front);
                let at = self.pointer();
                if window {
                    wins::monitor_of(front)
                } else {
                    util::monitor_at(at.0, at.1)
                }
            }
        };
        self.screens.iter().any(|s| s.m.id == on).then_some(on)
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
        let n = notify::Note { id: 0, app: app.into(), aumid, title: title.into(), body: body.into(), at: util::now(), face: None, click: None, source: None, tray: None, asks: false };
        self.queue(n, to, longer);
        crate::uia::announce(self, &format!("{title} {body}"));
    }
    fn queue(&mut self, note: notify::Note, to: To, longer: Duration) {
        // What somebody has in hand stays where it is, and this comes after it.
        let held = self.st.toast.as_ref().is_some_and(|t| t.stay.held());
        self.st.tell(Toast { note, stay: Stay::new(Duration::from_secs(self.st.cfg.alerts.seconds as u64) + longer), to });
        if !held {
            self.st.told_on = self.teller();
        }
        self.dirty |= topic::NOTES;
    }
    /// Enough has been said about that.
    pub fn told(&mut self, about: impl Fn(&Toast) -> bool) {
        if self.st.told(about) {
            self.st.told_on = self.teller();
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
        let live = self.st.live(self.st.told_on.unwrap_or(self.st.main));
        let tells = |w: isize| self.screens.iter().any(|s| s.input == w && self.st.tells(s.m.id));
        let on_date = matches!(self.hover, Some((w, Slot::Bar(Island::Status) | Slot::Beside, _)) if tells(w));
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
                self.st.told_on = self.teller();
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
        matches!(self.panel(), Some(What::Quick(Quick::Main) | What::Widget(Island::Tray)))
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
        self.make_way(0);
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
        self.make_way(0);
    }
    /// What a tray icon opens may lie where the bar is, and not all of it stays on top by itself. The bar goes below it, but
    /// not below a window that is there to stay.
    fn make_way(&mut self, front: isize) {
        let menu = self.tray_menu.as_ref().filter(|m| m.focus == MenuFocus::App && !wins::stays(front));
        for s in &mut self.screens {
            s.make_way(if menu.is_some_and(|m| m.input == s.input) { front } else { 0 });
        }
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
                self.make_way(front);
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

    /// Programs draw them for the taskbar of Windows, sometimes only in black or only in white.
    fn tray_pictures(&self) {
        let mut icons = self.st.icons.borrow_mut();
        icons.retain(|k, _| !k.starts_with("tray:"));
        for (i, t) in self.st.tray.iter().enumerate() {
            let b = t.image.as_ref().map(|p| {
                let lit = if self.st.pal.dark { os::image::for_dark(p) } else { os::image::for_light(p) };
                Bitmap::new(p.w, p.h, lit.map_or_else(|| p.bgra.clone(), |l| l.bgra))
            });
            icons.insert(format!("tray:{i}"), b);
        }
    }
    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(mut v) => {
                // Without words of its own, an icon goes by the name of its program.
                for i in v.iter_mut().filter(|i| i.available() && i.tip.trim().is_empty()) {
                    i.tip = self.st.app_name(&self.app_behind(i));
                }
                let blank = |i: &tray::Icon| i.image.as_ref().is_some_and(|p| p.bgra.iter().all(|b| *b == 0));
                let seen = |i: &tray::Icon| self.st.tray.iter().any(|o| (o.hwnd, o.uid) == (i.hwnd, i.uid) && !blank(o));
                let gone: Vec<_> = v.iter().filter(|i| i.available() && blank(i) && seen(i)).cloned().collect();
                self.st.tray = v;
                gone.into_iter().for_each(|i| self.blank(i));
                self.tray_pictures();
                self.dirty |= topic::TRAY;
            }
            tray::Event::Badges(all) => {
                self.st.badges = all.into_iter().map(|(w, p)| (w, Bitmap::new(p.w, p.h, p.bgra.clone()))).collect();
                self.dirty |= topic::APPS;
            }
            tray::Event::Progress(all) => {
                self.st.progress = all;
                self.dirty |= topic::APPS;
            }
            tray::Event::Balloon { hwnd, title, body, icon } => {
                // Its icon may be one from before we started, which nobody told us about.
                let id = self.st.app_of(util::process_path(tray::window_pid(hwnd)).unwrap_or_default());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, click: None, source: None, tray: icon, asks: false }, To::Sender);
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
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Showing::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = views::widgets::window_name(&w);
                let limit = |used| views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&pair(name, tr("limit nearly used up")), &pair(&what, limit(w.used) + comma() + &tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))))
                    }
                    Turn::NearlyOut => self.say(&pair(name, tr("limit nearly used up")), &pair(&what, limit(w.used))),
                    Turn::Fresh => self.say(&pair(name, tr("limit is back")), &what),
                }
            }
        }
    }
    /// Asks for the agents of a program when it has written something, or forgets them when nobody wants to know.
    fn look_at_agents(&mut self, by: Maker) {
        /// How often to look without a sign. A session of GitHub Copilot may be new, and one of any program may have died without a word.
        const AGAIN: Duration = Duration::from_secs(15);
        let of = &mut self.agents[by as usize];
        if self.st.cfg.alerts.of(by) == Agents::Off {
            if of.looked.is_some() {
                *of = Default::default();
                self.agents(by, None);
            }
            return;
        }
        let at = match by {
            Maker::T3 => vec![os::agents::root().and_then(|r| os::agents::stamp(&r))],
            Maker::Copilot => os::copilot::stamp(&of.files),
            Maker::OpenCode => vec![os::opencode::database().and_then(|f| os::opencode::stamp(&f))],
        };
        if at != of.at || of.looked.is_none_or(|t| by != Maker::T3 && t.elapsed() > AGAIN) {
            (of.at, of.looked) = (at, Some(Instant::now()));
            jobs::agents(&self.link, by);
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at it anyway.
    fn agents(&mut self, by: Maker, now: Option<Vec<Agent>>) {
        let known = std::mem::replace(&mut self.agents[by as usize].known, now.is_some());
        let now = now.unwrap_or_default();
        let all = self.st.agents.get_or_insert_default();
        let was: Vec<Agent> = all.extract_if(.., |a| a.by == by).collect();
        all.extend(now.iter().cloned());
        all.sort_by_key(|a| a.by as u8);
        if was == now {
            return;
        }
        self.dirty |= topic::APPS | topic::LIVE;
        // What was there at the first look is no news.
        if !known {
            return;
        }
        let mut news = smooth_core::agents::news(&was, &now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.of(by)));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.program(&a).map_or(String::new(), |a| a.id.clone());
        let looking = match a.within[..] {
            [] => !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app),
            _ => self.st.window(&a).is_some_and(|w| w.hwnd == self.st.active),
        };
        if looking || self.quiet() {
            return;
        }
        let body = [views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say_as(by.name(), app, &a.title, &body, To::Thread(a.id), Duration::ZERO);
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let (t, now): (KeptTimer, _) = (store::load(&kept), util::now());
            // One that has run out in the meantime still says so.
            if t.now(now).is_some() || t.just_over(now) {
                let left = Duration::from_millis(t.now(now).unwrap_or(0) as u64);
                // One made up by a damaged file would never end. A stopwatch may have been going for days.
                let left = if t.total > 0 { left.min(Duration::from_secs(86_400)) } else { left };
                let mut timer = Timer { total: t.total, ends: Instant::now(), paused: Some(left), focus: t.focus };
                if !t.paused {
                    timer.go_on();
                }
                self.st.timer = Some(timer);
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
        // There is no hurry, and maybe no network yet.
        self.after(Tick::Update, 40_000);
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => {
                let more = if own_notes().is_empty() { "" } else { tr("Click to see what is new") };
                self.say_update(&tr("Sheer is now {}").replace("{}", &own), more, Which::Own);
            }
            Some(News::Failed(v)) => self.say_update(&tr("Sheer {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own), Which::Newest),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more about that one.
    fn say_update(&mut self, title: &str, body: &str, which: Which) {
        self.say_to(title, body, To::Update(which), Duration::from_secs(6));
    }
    fn ask_for_update(&self) {
        if !self.run.tame {
            crate::update::look(&self.link, SOURCE);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            self.ask_for_update();
        }
        if self.st.cfg.general.updates {
            // The only start there is when this was switched on after the program had started.
            self.later(Tick::Update, LOOK);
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
        let looking = asked || matches!(self.panel(), Some(What::Update(_)));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Sheer {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"), Which::Newest);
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

    /// Tell about what will begin, for whoever wants that.
    fn remind_events(&mut self, last: i64) {
        let st = &self.st;
        let when = |start: i64, place: &str| [&st.clock(smooth_core::date::minutes(start)), place].join("  ").trim_end().to_string();
        let due: Vec<_> = st.to_remind(last).into_iter().map(|(start, title, place, link)| (title.to_string(), when(start, place), link.cloned())).collect();
        if due.is_empty() || self.shared() {
            return;
        }
        let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
        // What is said last is seen first, and the others after it.
        for (title, when, link) in due.into_iter().rev() {
            self.say_long(&title, &when, To::Event(link));
        }
    }
    /// Say something that somebody who has just left the desk should still find.
    fn say_long(&mut self, title: &str, body: &str, to: To) {
        self.say_to(title, body, to, Duration::from_secs(20).saturating_sub(Duration::from_secs(self.st.cfg.alerts.seconds as u64)));
    }
    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        if self.st.cfg.home.ring {
            audio::ring(true);
        } else {
            let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
        }
        let rest = if t.focus { self.st.cfg.home.break_minutes * 60 } else { 0 };
        let mut body = smooth_core::i18n::exact(t.total);
        if rest > 0 {
            self.st.timer = Some(Timer::new(rest, false));
            body = pair(tr("Break"), smooth_core::i18n::exact(rest));
        }
        // Nothing was said of them while they came.
        let since = util::now() - t.total;
        let missed = self.st.notes.iter().filter(|n| t.focus && n.at >= since && !self.st.mutes(n));
        let missed = smooth_core::toast::callers(&missed.map(|n| n.app.as_str()).collect::<Vec<_>>());
        if !missed.is_empty() {
            body = tr("Meanwhile: {}").replace("{}", &missed);
            self.st.tab = Tab::Notes;
        }
        self.say_long(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &body, To::Timer(t.focus));
        self.timer_changed();
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.changed(was);
    }
    /// Apart from `set`, or the program would hold a copy of all this for every one of its callers.
    fn changed(&mut self, was: Config) {
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language || was.bar.round_icons != now.bar.round_icons {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if (was.look.glass, was.look.saving) != (now.look.glass, now.look.saving) {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
            self.mark_front();
        }
        if was.general.size != now.general.size || (was.bar.edge, was.bar.beside) != (now.bar.edge, now.bar.beside) || self.with_bar(&was) != self.with_bar(&now) {
            self.anew();
        }
        let g = |c: &Config| {
            let g = &c.general;
            let hides: Vec<Hide> = self.st.displays.iter().map(|d| c.bar.hide_on(&d.key)).collect();
            let keys = (g.win_key, c.search.windows_start, g.alt_tab, g.media_keys, c.feeds.clipboard);
            (hides, g.replace_taskbar, keys, c.home.notifications, c.bar.reserve_space, c.bar.hide, c.bar.backing)
        };
        if (was.bar.hold, was.bar.hold_for) != (now.bar.hold, now.bar.hold_for) {
            self.hold_pointer();
        }
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        } else if was.keys != now.keys || was.bar.numbers != now.bar.numbers || was.pill.changes != now.pill.changes || was.switcher.same_app != now.switcher.same_app {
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
        if was.date.order != now.date.order {
            let panel = self.panel().cloned();
            self.watch(panel.as_ref());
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
        if was.pill.quiet != now.pill.quiet {
            media::quiet(&now.pill.quiet);
            let _ = self.to.media.send(media::Cmd::Sessions);
        }
        if was.pill != now.pill {
            self.lyrics();
        }
        self.st.stash.most = Some(now.feeds.remember);
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            // What is still on its way is about the town before.
            jobs::WEATHER.next();
            jobs::TOWNS.next();
            self.later(Tick::Weather, 0);
        }
        if was.weather.air != now.weather.air {
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            jobs::CALENDARS.next();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        self.banners();
        if was.bar.badges != now.bar.badges {
            if let Some(old) = self.to.badges.take() {
                let _ = old.send(notify::Cmd::Stop);
            }
            self.to.badges = now.bar.badges.then(|| badges::start(self.link.post(Msg::Numbers)));
            self.st.numbers.clear();
        }
        if was.date.keyboard != now.date.keyboard {
            self.look_at_keyboard();
        }
        if (was.search.folders, was.search.apps_as) != (now.search.folders, now.search.apps_as) {
            self.apps_at = None;
            self.refresh_apps();
        }
        if Maker::ALL.iter().any(|m| was.alerts.of(*m) != now.alerts.of(*m)) {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.watch_sources();
            self.after(Tick::Limits, 0);
            self.after(Tick::Claude, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            jobs::GITHUB.next();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps || was.bar.always_show != now.bar.always_show || was.bar.recent != now.bar.recent {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.adapter != now.bar.adapter {
            self.st.traffic.clear();
            self.later(Tick::Stats, 0);
        }
        let shows = |c: &Config, i| c.shows(i).then(|| (c.bar.disk, c.bar.gpu, c.bar.card.clone()));
        if [Island::Disk, Island::Gpu].into_iter().any(|i| shows(&now, i).is_some() && shows(&now, i) != shows(&was, i)) {
            self.looks = 0;
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.growth != now.bar.growth || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        if now.bar.zone(Island::Wallpaper).is_some() && was.bar.zone(Island::Wallpaper).is_none() {
            self.wallpaper();
        }
        self.dirty = topic::ALL;
    }

    fn watch_sources(&mut self) {
        let files: Vec<&String> = self.st.cfg.ai.sources.iter().filter(|s| !s.starts_with("https://")).collect();
        self.sources.retain(|w| files.contains(&&w.0));
        for f in files {
            if !self.sources.iter().any(|w| w.0 == *f) {
                self.sources.push((f.clone(), jobs::watch_source(&self.link, f)));
            }
        }
    }
    /// Take over what somebody else wrote into the settings file, and leave the file as it is. What was changed in the program
    /// and is not written yet comes first.
    fn reread(&mut self) {
        let path = file(CONFIG);
        if self.unsaved.config || written(&path) == self.config_at {
            return;
        }
        // Not what is about to be replaced by our own newer one.
        self.writer.finish();
        let at = written(&path);
        if at.is_none() {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { return self.after(Tick::Reread, 1000) };
        self.config_at = at;
        if let Some(c) = Config::changed(&text) {
            self.set(|now| *now = c);
            self.unsaved.config = false;
        }
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let mut ok = (!u.memo || self.write_memo()) & (!u.timer || self.keep_timer());
        let (st, to) = (&self.st, &self.writer);
        if u.config {
            ok &= st.cfg.text().and_then(|t| to.write(file(CONFIG), t.into_bytes(), |b| b)).is_ok();
        }
        if u.todos {
            ok &= to.save(file(TODOS), &st.todos).is_ok();
        }
        if u.own {
            ok &= to.save(file(OWN), &st.own).is_ok();
        }
        if u.stash {
            ok &= serde_json::to_vec(&st.stash).is_ok_and(|b| to.write(file(STASH), b, seal::seal).is_ok());
        }
        if u.screen {
            ok &= to.save(file(SCREEN), &st.screen).is_ok();
        }
        if u.habits {
            ok &= to.save(file(HABITS), &st.habits).is_ok();
        }
        if u.desk {
            ok &= to.save(file(DESK), &st.desks.kept).is_ok();
        }
        if u.spaces {
            ok &= to.save(file(SPACES), &st.desks.spaces).is_ok();
        }
        if u.tiles {
            ok &= to.save(file(TILES), &st.tiles.kept).is_ok();
        }
        if u.sums {
            ok &= to.save(file(SUMS), &st.sums).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }
    /// The same for a file that could not be written on the other thread.
    fn not_saved(&mut self, path: &Path) {
        let u = &mut self.unsaved;
        match path.file_name().and_then(|n| n.to_str()) {
            Some(CONFIG) => u.config = true,
            Some(TODOS) => u.todos = true,
            Some(OWN) => u.own = true,
            Some(STASH) => u.stash = true,
            Some(SCREEN) => u.screen = true,
            Some(HABITS) => u.habits = true,
            Some(DESK) => u.desk = true,
            Some(SPACES) => u.spaces = true,
            Some(TILES) => u.tiles = true,
            Some(SUMS) => u.sums = true,
            _ => return,
        }
        self.after(Tick::Save, 30_000);
    }
    /// Save, and wait for the disk: the program or the computer may be gone in a moment.
    pub fn save_now(&mut self) {
        self.save();
        self.writer.finish();
    }

    pub fn quit(&mut self, why: &'static str) {
        self.quit = Some(why);
    }
    fn leave(&mut self) {
        self.end_tiles();
        self.end_peek();
        wins::let_banner();
        // From now on nobody is told that this copy is running, so another one can take its place.
        win::destroy(self.host);
        self.screen_time();
        self.note_desk();
        self.unsaved.desk |= self.st.cfg.desk.remember;
        self.leave_memo();
        self.save_now();
        audio::stop_listening();
        keys::stop();
        rim::hold(vec![]);
        tray::stop();
        os::indicator::stop();
        self.tray_hover.end();
        self.to.downloads = None;
        self.to.mail.clear();
        self.to.phones = None;
        self.to.discord = None;
        self.screens.clear();
        crate::guard::give_back(Duration::from_secs(2));
        if !self.trial() {
            self.rooms.clone().follow_soon();
        }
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
/// How long to wait each time something does not work that the program cannot do without, in milliseconds: a minute in all.
fn pauses() -> impl Iterator<Item = u64> {
    [250, 250, 500, 1000].into_iter().chain(std::iter::repeat_n(2000, 29))
}
/// Do this until it works, and `rest` in between. While Windows is still getting ready after a logon there may be nothing to paint
/// with, and who gives up then is gone until somebody starts the program by hand.
fn patiently<T>(mut make: impl FnMut() -> Result<T>, mut rest: impl FnMut(Duration)) -> Result<T> {
    for ms in pauses() {
        let made = make();
        if made.is_ok() {
            return made;
        }
        rest(Duration::from_millis(ms));
    }
    make()
}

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

/// Does a game have this screen? One that is not seen on any may have them all.
fn taken(covered: &[isize], screen: isize) -> bool {
    covered.is_empty() || covered.contains(&screen)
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

/// Is this a picture that somebody else has brought, and that cannot be fetched again?
fn brought(key: &str) -> bool {
    ["tray:", PHONE, DISCORD].iter().any(|k| key.starts_with(k))
}

/// The windows that can cover something. `behind`: those the desktop was raised over.
fn in_sight<'a>(wins: &'a [wins::Win], behind: &'a [isize]) -> impl Iterator<Item = &'a wins::Win> {
    wins.iter().filter(|w| !w.minimized && !behind.contains(&w.hwnd) && !wins::elsewhere(w.hwnd))
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// After a logon it may only be a matter of time. But who waits for good never tells anybody what is wrong.
    #[test]
    fn what_does_not_work_yet_is_tried_for_a_minute() {
        let most = pauses().count() + 1;
        for fails in 0..most + 9 {
            let (mut tries, mut waited) = (0, Duration::ZERO);
            let begin = || {
                tries += 1;
                (tries > fails).then_some(fails).ok_or(windows::Win32::Foundation::E_FAIL.into())
            };
            let begun = patiently(begin, |time| waited += time);
            assert_eq!((begun.ok(), tries), ((fails < most).then_some(fails), most.min(fails + 1)), "after {fails} failures");
            assert!(waited <= Duration::from_secs(60) && (fails < most || waited > Duration::from_secs(55)), "{waited:?} after {fails} failures");
            // Whoever is ready soon is there soon.
            assert!(fails > 3 || waited <= Duration::from_secs(1), "{waited:?} after {fails} failures");
        }
    }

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
    fn every_screen_has_its_own_wallpaper() {
        let picture = |c: u8| os::image::Pixels { w: 1, h: 1, bgra: vec![c, c, c, 255] };
        let mut have = HashMap::new();
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 20));
        assert!(!replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]), "nothing to draw again");
        // A slideshow changes one of them, then a screen is unplugged.
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(30))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 30));
        assert!(replace_pictures(&mut have, vec![(1, picture(10))]) && !have.contains_key(&2));
    }

    #[test]
    fn a_game_behind_the_desktop_covers_nothing() {
        let win = |hwnd, minimized| wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 1 };
        let all = [win(1, true), win(2, false), win(3, false)];
        let seen = |behind: &[isize]| in_sight(&all, behind).map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((seen(&[]), seen(&[2])), (vec![2, 3], vec![3]));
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
    fn a_game_has_only_the_screens_it_covers() {
        assert!(taken(&[1], 1) && !taken(&[1], 2));
        assert!(taken(&[], 1) && taken(&[], 2));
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
