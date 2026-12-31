//! Everything the interface can show, and everything it can ask for.
use crate::ui::Badge;
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::calc::Sums;
use smooth_core::calendars::{self, Day};
use smooth_core::claude::Job;
use smooth_core::color::{hue, Color, Contrast, Palette, COAL};
use smooth_core::config::{
    Agents, Animations, AppsOn, Border, Calendar, Config, DateShows, Edge, Glass, Hide, Island, Look, MailBox, Piece, PointerSize, Pointers, Previews, Profile, Saving, Several, Tool, TrayDrop,
};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::desk::{Desk, Kept, Resume, Space};
use smooth_core::discord::Room;
use smooth_core::downloads::Load;
use smooth_core::edit::TextBox;
use smooth_core::every::Unit;
use smooth_core::feeds::{Town, Weather};
use smooth_core::habits::Habits;
use smooth_core::i18n::{self, tr};
use smooth_core::ics::Event;
use smooth_core::jumps::Group;
use smooth_core::keys::{Does, Held};
use smooth_core::lyrics::{self, Line};
use smooth_core::mail::{Letter, Place as Folder, Service};
use smooth_core::memo::Memo;
use smooth_core::notice::{self, Stay};
use smooth_core::pad::Pad;
use smooth_core::phone::{Ask, Battery, Call, Note as PhoneNote, Signal};
use smooth_core::pointer::{self, Ink};
use smooth_core::release::{self, Release, Shown, Version, Which};
use smooth_core::signs::Sign;
use smooth_core::start::{StartPins, Tile};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::{Aside, Task};
use smooth_core::texts::{People, Thread, Threads, Way};
use smooth_core::tiles::{Place, Plan as Layout, Shared};
use smooth_core::usage::Plan;
use smooth_phone::{Moving, Near, No, Pairing};
use smooth_platform as os;
use smooth_platform::downloads::Got;
use smooth_platform::image::Pixels;
use smooth_platform::mail::{Text, Trouble};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    /// The music card of Home on its own.
    Player,
    /// The month, and what is planned.
    Calendar,
    Start,
    StartFolder(u32),
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update(Which),
    /// Windows that were open before, and sets of them.
    Desk,
    /// Windows that share a screen.
    Tiles,
    /// Notes, to read and to write.
    Memos,
    /// Files on their way from the internet, and those that have come.
    Downloads,
    /// Letters from the mailboxes of the user.
    Mail,
    /// What the phone says, and the text messages in it.
    Phone,
    /// A call in Discord.
    Discord(Pane),
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// Something that has come, or somebody who calls, away from the bar.
    Toast,
    /// What an upright bar tells, next to it.
    Beside,
    /// The status bar along the top of the screen.
    Top,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Vpn,
    Sound,
    Power,
}

/// The call itself, or what the user is heard with and hears the others from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Call,
    Mic,
    Ears,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    /// An app with an icon for each window, and this one.
    One(String, isize),
    StartApp(String),
    StartFolder(u32),
    /// The letters all apps begin with.
    Letters,
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    /// The tools of Windows, as under Win+X.
    System,
    Power,
    /// The languages to choose from.
    Language,
    /// The calendars to choose from, for the months and as the second one.
    Calendar,
    SecondCalendar,
    /// The typefaces to choose from.
    Fonts,
    /// The screens to change the settings for.
    Screens,
    /// The ways to show the date.
    Date,
    /// What can be done with something on the island of the date, and then that of the bar. None for several with one click.
    Piece(Option<Piece>),
    /// The layouts of the keyboard to choose from.
    Keyboard,
    /// What the pill can show at rest.
    AtRest,
    /// What the web is searched with.
    Engine,
    /// The drives the disk island can be about.
    Drive,
    /// The network adapters to measure.
    Adapter,
    /// The graphics cards.
    Card,
    RecycleBin,
    /// The question before a page of the settings starts over, or with About all of them.
    Reset(Page),
    /// How much of the limits is on the bar.
    Limits,
    Stash(u64),
    /// When to speak of something that is to be done, and how often.
    Todo(usize),
    Repeat(usize),
    /// The notebooks to choose from.
    Books,
    /// What can be done with a note, and where it can go.
    Memo(PathBuf),
    MemoTo(PathBuf),
    /// What can be done with a file that has come.
    Download(String),
    /// The mailboxes to choose from.
    Mailboxes,
    /// What can be done with a letter.
    Letter(LetterAt),
    /// The phones to choose from.
    Phones,
    /// What can be done with something the phone has told, and with one message.
    Talk(Talk),
    Words(String),
    /// Whoever sent a notification, or only flashed.
    Sender(String, bool),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// The virtual desktops.
    Desktops,
    /// One from the list of those that take the most, and the question before it is ended. The list may look different by then.
    Program(os::stats::Process),
    End(os::stats::Process),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Keys,
    Bar,
    /// What the islands are and show.
    Islands,
    /// What is on the one of the date, and how that looks.
    Date,
    /// Their icons on the bar, their windows and the switching between them.
    Apps,
    Top,
    Search,
    Home,
    Quick,
    Alerts,
    Kept,
    Tiles,
    Desk,
    Ai,
    Mail,
    Phone,
    Discord,
    Feeds,
    About,
}
impl Page {
    /// As they follow each other in the settings, group by group.
    pub const ALL: [Page; 21] = {
        use Page::*;
        [General, Look, Keys, Bar, Islands, Date, Apps, Top, Search, Home, Quick, Alerts, Kept, Tiles, Desk, Ai, Mail, Phone, Discord, Feeds, About]
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Memos,
    Notes,
    /// The words of the song.
    Lyrics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    FolderName,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    /// What the pill says at rest.
    Words,
    /// The address of a search engine of one's own.
    Engine,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The search in the settings.
    Find,
    /// What a set of windows is called.
    Space,
    /// The note that is open. Its text is in `State::memos`, as it has several lines.
    Memo,
    /// The search in the notes.
    Memos,
    /// What a notebook is called.
    Book,
    /// The beginning of a new note, in Home.
    Jot,
    /// A mailbox that is to be added: its address, who has it, the name to sign in with, and the password.
    MailAddress,
    MailServer,
    MailUser,
    MailKey,
    /// What this computer is called on the phone.
    PhoneName,
    /// Somebody to write to, by name or number.
    PhoneFind,
    /// What is said to them.
    PhoneSay,
    /// The number of the application that was registered for this at Discord.
    DiscordApp,
}
impl Field {
    /// Nobody is to see, hear or copy what is written in it.
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::MailKey)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    /// How much shines through the bar, and how much through the panels.
    Tint,
    Panels,
    Corners,
    IconSize,
    Growth,
    Recent,
    Distance,
    Size,
    /// How much shines through the status bar, and how high that is.
    TopTint,
    /// The same of the islands on it.
    IslesTint,
    TopHeight,
    /// How large everything on the island of the date is, and how far apart it is.
    PieceSize,
    PieceSpace,
    /// What the big window has of a shared screen.
    Big,
    /// The space between windows that share one, and that at its edges.
    Gap,
    Edge,
    /// The line around the one in front: how much there is to see of it, and how thick it is.
    Line,
    LineWidth,
    /// How loud the user is in Discord, and how loud the others are.
    Mic,
    Ears,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

/// What Start shows as long as nothing is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// What is pinned there, what was open lately, and all of them.
    Pins,
    /// All of them alone, to pin some with a click.
    Choose,
}

/// Which windows the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    /// Those of a session that is over, 0 for the latest.
    Past(usize),
    /// Those of a space.
    Space(u8),
    /// Those that are open now, to be kept as this space.
    New(u8),
}
impl Default for Shelf {
    fn default() -> Self {
        Shelf::Past(0)
    }
}
/// What can be done with them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OnDesk {
    Show(Shelf),
    /// With or without this one.
    Pick(usize),
    /// Open what is shown.
    Open,
    /// Open this space, without looking at it first.
    Go(u8),
    /// Not after this restart.
    Later,
    /// Open nothing more.
    Stop,
    /// Keep what is open now as this space.
    Keep(u8),
    /// Delete this space: ask first, then do it.
    Forget(u8),
}

/// What can be done with windows that share a screen.
#[derive(Clone, Debug, PartialEq)]
pub enum OnTile {
    Show,
    /// Another screen, by its number.
    Screen(usize),
    /// Let them share it, or stop that.
    Turn,
    /// The same for a screen by its number.
    Switch(usize),
    Plan(Layout),
    /// This one comes first, and is the big one if there is one.
    First(isize),
    /// The windows of this app stay where they are, or no longer.
    Free(String),
}

/// What can be done with the keys of a shortcut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OnKeys {
    /// Wait for new ones, or do so no longer.
    Ask(Does),
    /// Those it had from the beginning.
    Usual(Does),
}

/// New keys for a shortcut.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choosing {
    /// The one that waits for them.
    pub asks: Option<Does>,
    /// What is held so far.
    pub held: Held,
    /// Something about the keys that were pressed for it last.
    pub said: Option<(Does, String)>,
}

/// What can be done with what is to be done, besides ticking it off.
#[derive(Clone, Debug, PartialEq)]
pub enum OnTodo {
    /// The list of them.
    Show,
    /// Write this down.
    Add(String),
    /// Speak of it at this moment, in local seconds.
    Later(usize, i64),
    /// The user has seen it, or all of those it is time for.
    Seen(Option<usize>),
    /// Its text goes back into the field.
    Edit(usize),
    Every(usize, Option<Unit>),
    Hourly(usize),
    /// Never speak of it.
    Plain(usize),
}

/// What can be done with a calculation of before.
#[derive(Clone, Debug, PartialEq)]
pub enum OnSum {
    /// Put it back into the search, to go on with it.
    Use(String),
    Forget,
}

/// What can be done with notes that are written here.
#[derive(Clone, Debug, PartialEq)]
pub enum OnMemo {
    /// Go on writing in the last one.
    Show,
    Open(PathBuf),
    New,
    /// Keep this as a new one.
    Write(String),
    /// Tick a box of the one that is open, by the number of its line.
    Tick(usize),
    /// Give the selected lines boxes, or take them away.
    Boxes,
    /// It goes to the recycle bin.
    Delete(PathBuf),
    /// Copy its text.
    Copy(PathBuf),
    /// Show this notebook, or all of them.
    Book(Option<String>),
    /// Into this notebook; an empty name takes it out of the one it is in.
    Move(PathBuf, String),
    /// Ask for the name of a notebook.
    Name(Naming),
    /// Take away a notebook with nothing in it.
    DropBook(String),
    /// Show the files.
    Folder,
    /// Choose where they are.
    Choose,
}
/// Which notebook gets a name.
#[derive(Clone, Debug, PartialEq)]
pub enum Naming {
    /// A new one, and a note that goes into it.
    New(Option<PathBuf>),
    Old(String),
}

/// What can be done with files from the internet.
#[derive(Clone, Debug, PartialEq)]
pub enum OnDownload {
    /// The list of them.
    Show,
    /// The folder they come into.
    Folder,
    /// Choose another one.
    Choose,
    Open(String),
    /// Show it in its folder.
    Reveal(String),
    /// Copy the file itself.
    Copy(String),
    /// It goes to the recycle bin.
    Delete(String),
    /// Enough has been said about those that have just come.
    Seen,
}

/// A letter: the mailbox it is in, and its number there.
#[derive(Clone, Debug, PartialEq)]
pub struct LetterAt {
    pub address: String,
    pub uid: u32,
}
/// What can be done with letters.
#[derive(Clone, Debug, PartialEq)]
pub enum OnMail {
    /// The list of them.
    Show,
    /// Those of this mailbox, or of all of them.
    Only(Option<String>),
    /// Only those that have not been read, or all of them.
    Unread(bool),
    /// Ask for new ones now.
    Look,
    Open(LetterAt),
    /// This one has been read, or is to look as if it had not.
    Seen(LetterAt, bool),
    /// All of those in the list have been read.
    AllSeen,
    Move(LetterAt, Folder),
    /// Write to whoever sent it, with the program or the page the user has for that.
    Reply(LetterAt),
    /// Show it on the page of its mailbox.
    Browse(LetterAt),
    /// Copy what it says.
    Copy(LetterAt),
    /// Enough has been said about those that have just come.
    Told,
    /// Type in the password of this mailbox once more.
    Again(String),
    /// Look into this one no longer, and forget its password. Once to be asked about it, twice to have it.
    Drop(String),
    /// It stays after all.
    Stay,
}

/// What a phone has to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhoneTab {
    /// What it notifies of.
    #[default]
    Notes,
    /// The text messages in it.
    Texts,
}
/// Something on a phone that can be looked at, and often answered.
#[derive(Clone, Debug, PartialEq)]
pub enum Talk {
    /// A notification, by what the phone calls it.
    Note(String),
    /// A conversation, by its number there.
    Thread(i64),
}
/// What can be done with a phone. Without its name, the one on show is meant.
#[derive(Clone, Debug, PartialEq)]
pub enum OnPhone {
    Show,
    Tab(PhoneTab),
    /// This phone, and nothing in particular that is on it.
    Choose(String),
    Open(Talk),
    /// The same with a notification of this phone, which has just come.
    OpenAt(String, String),
    /// Write to this number.
    Write(String),
    /// What was said before the messages that are shown.
    Older,
    /// Ask for the messages once more, or for the notifications.
    Again,
    Beg,
    /// Put this notification away, on the phone as well.
    Dismiss(String, String),
    /// All of them that can be.
    DismissAll,
    /// Press this button of a notification.
    Press(String, String),
    /// Make it ring, to find it.
    Ring,
    /// Somebody calls: it is to stop ringing, or the bar is to be quiet about it.
    Silence,
    Ignore,
    /// Hand over what was copied last, something that was copied before, or files.
    Clip,
    Kept(u64),
    Files,
    Send(Vec<String>),
    /// No more of this one.
    Stop(u64),
    /// Enough has been said about what has just come.
    Told,
    /// Look for phones once more.
    Look,
    Pair(String),
    /// The codes are the same, or they are not.
    Answer(String, bool),
    /// Do without this one from now on. Once to be asked about it, twice to have it.
    Forget(String),
    /// It stays after all.
    Stay,
}

/// What can be done with a call in Discord.
#[derive(Clone, Debug, PartialEq)]
pub enum OnDiscord {
    Show,
    /// Whether the user is heard, and whether they hear the others.
    Mute,
    Deafen,
    /// To be heard with this one, and to hear them from that one.
    Mic(String),
    Ears(String),
    /// Go to the room, or to Discord if there is none.
    Go,
    HangUp,
    /// It may ask the user whether we are let in.
    Connect,
    /// Do without it from now on. Once to be asked about it, twice to have it.
    Forget,
    /// It stays after all.
    Stay,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What can be done about Claude.
#[derive(Clone, Debug, PartialEq)]
pub enum OnClaude {
    /// Where its limits come from.
    Limits(Claude),
    /// Whether Claude Code says when it wants something.
    Listen(bool),
    /// To the window of this session.
    Go(String),
    /// To the app: it has said something.
    App,
}
/// Claude at work here, and what it wants.
#[derive(Default)]
pub struct AtWork {
    /// The sessions of Claude Code, as far as they are known: the last word first.
    pub jobs: Option<Vec<Job>>,
    /// What the Claude app has said since somebody was last there, the newest first.
    pub said: Vec<os::notify::Note>,
    /// Which words of which session somebody has gone to: its id, and since when it is like that.
    pub seen: HashSet<(String, i64)>,
    /// Claude Code tells us.
    pub tells: bool,
    /// The last time the bar has said something of it.
    pub told: Option<Instant>,
}

impl Act {
    /// The app that an icon stands for.
    pub fn app(&self) -> Option<&String> {
        match self {
            Act::App(id) | Act::One(id, _) => Some(id),
            _ => None,
        }
    }
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    /// Go to that second of the song.
    Seek(f64),
    /// The window of that app with the song that plays.
    Playing(String),
    /// One window of an app that has an icon for each.
    One(String, isize),
    Windows(String),
    Launch(String),
    Admin(String),
    /// Something the app itself offers in its menu: a program and what it is given.
    Jump(String, String),
    /// A file, to be opened by the app whose menu it was in.
    Document(String, String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Start(Shows),
    StartTile(Tile),
    EditFolder(u32),
    Ungroup(u32),
    /// Put an app into a folder, or into a new one together with another.
    Group(String, Tile),
    /// Take over what is pinned in the Start menu of Windows.
    TakePins,
    /// Open or close a folder in the list of all apps.
    AppFolder(String),
    /// Go to a letter in all apps.
    Letter(char),
    MoveOut(u32, String),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    EndProgram(os::stats::Process),
    Window(isize),
    ShowDesktop,
    /// Go to that virtual desktop, or look at the windows of all of them when it is on show already.
    Desktop(usize),
    NewDesktop,
    CloseDesktop,
    TaskView,
    EmptyRecycleBin,
    /// Say nothing more about that app, or only not when it flashes; or do it again.
    Hush(String, bool),
    /// Let go of the drive with that number, so that it can be pulled out.
    Eject(u32),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Stopwatch,
    /// Go on for five more minutes with what is over.
    Snooze,
    /// Go to a video call.
    Join(String),
    Tab(Tab),
    /// Change the settings for this screen, or for all.
    Only(Option<String>),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    /// Copy what is written in the picture.
    StashText(u64),
    /// The screenshot leaves the bar.
    ShotAway,
    /// Let this picture float above everything.
    Float(String),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    /// Look at what is selected in the list with all the room there is, or go back to the list.
    Peek,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    Todo(OnTodo),
    Sum(OnSum),
    /// Show one of our own settings, by its name.
    Setting(Page, String),
    Memo(OnMemo),
    Download(OnDownload),
    Mail(OnMail),
    Phone(OnPhone),
    Discord(OnDiscord),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesDismiss(Vec<u32>),
    /// Show all notifications of a sender, or only the newest again.
    Unfold(String),
    NotesClear,
    CopyCode,
    Day(Date),
    Forecast(usize),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Airplane(bool),
    Hotspot(bool),
    /// Connect a VPN, or let it go.
    Vpn(String, bool),
    Night(bool),
    /// Windows and the apps, not our own theme.
    AllDark(bool),
    /// Connect a paired device, or let it go.
    Device(u128, bool),
    Connect(String, bool),
    /// Shows what can be done with the network in use, or hides it.
    Network(String),
    Disconnect,
    /// Shows the password that is being typed, or hides it again.
    ShowPassword,
    /// Asks whether to forget this network, or stops asking.
    AskForget(Option<String>),
    Forget(String),
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    /// Mute all microphones, or none.
    Quiet(bool),
    /// Type with this layout.
    Keyboard(isize),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    RunDialog,
    /// As administrator?
    Terminal(bool),
    Url(String),
    Reveal(String),
    /// Take a file off the list of those opened last. The file itself stays.
    Unlist(String),
    Copy(String),
    Town(Town),
    /// The weather is to be that of where the computer is.
    Here,
    Set(Change),
    Autostart(bool),
    /// Copy this program to the user's programs and go on from there.
    Install,
    /// Write the settings into a file of the user's choice, or take them from one.
    ChooseTool(Tool),
    KeepSettings,
    LoadSettings,
    Claude(OnClaude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    Desk(OnDesk),
    Tile(OnTile),
    Keys(OnKeys),
    ColorPicker,
    /// Show a message, to see where it comes and what it looks like.
    Sample,
    /// The other program that had the taskbar is gone: have it, and the keys.
    TakePlace,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

/// One of our own settings, as the search finds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub page: Page,
    pub glyph: char,
    /// Nothing for the page itself.
    pub row: bool,
    pub title: String,
    /// The page and the part of it.
    pub from: String,
    /// Both together, as somebody may type it.
    pub whole: String,
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    /// In seconds; 0 for a stopwatch.
    pub total: i64,
    /// When it ends, or for a stopwatch when it began.
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn new(secs: i64, focus: bool) -> Timer {
        Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus }
    }
    /// A stopwatch that has been going for so long.
    pub fn up(gone: Duration) -> Timer {
        let now = Instant::now();
        Timer { total: 0, ends: now.checked_sub(gone).unwrap_or(now), paused: None, focus: false }
    }
    pub fn counts_up(&self) -> bool {
        self.total == 0
    }
    /// What is left, or what has passed on a stopwatch.
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| if self.counts_up() { self.ends.elapsed() } else { self.ends.saturating_duration_since(Instant::now()) })
    }
    pub fn over(&self) -> bool {
        !self.counts_up() && self.paused.is_none() && self.left().is_zero()
    }
    /// In how many milliseconds it shows the next second, or is over.
    pub fn turns(&self) -> u64 {
        let left = self.left();
        match left.subsec_millis() as u64 {
            ms if self.counts_up() => 1002 - ms,
            _ if left.is_zero() => 1,
            ms => ms + 2,
        }
    }
    /// The time to show, and how much of the ring is full.
    pub fn shown(&self) -> (String, f32) {
        let left = self.left().as_secs_f32();
        if self.counts_up() {
            (countdown(left as i64), left % 60.0 / 60.0)
        } else {
            (countdown(left.ceil() as i64), left / self.total as f32)
        }
    }
    pub fn go_on(&mut self) {
        if let Some(t) = self.paused.take() {
            self.ends = if self.counts_up() { Timer::up(t).ends } else { Instant::now() + t };
        }
    }
}

/// Something that is said for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub stay: Stay,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// The same, but it only flashed.
    Flash,
    /// A thread of T3 Code.
    Thread(String),
    /// A session of Claude Code.
    Job(String),
    Update(Which),
    Desk,
    Tiles,
    /// What is to be done, and it is time for this one of it.
    Todo(Option<usize>),
    Memo(PathBuf),
    /// Files that have come, the last one first.
    Downloads(Vec<String>),
    /// Letters that have come, the last one first.
    Mail(Vec<LetterAt>),
    /// A phone, and which of its notifications if it is about one.
    Phone(String, Option<String>),
    /// Words or an address the phone has handed over.
    Handed(String),
    /// A timer that is over; whether it was one to focus.
    Timer(bool),
    /// Something in the calendar, with the address if it is a video call.
    Event(Option<String>),
}
impl Toast {
    /// Is it about the same thing? What several have in common is told as one.
    fn same(&self, o: &Toast) -> bool {
        match (&self.to, &o.to) {
            (To::Sender | To::Phone(..), _) => self.to == o.to && (&self.note.app, &self.note.title, &self.note.body) == (&o.note.app, &o.note.title, &o.note.body),
            (To::Thread(_) | To::Job(_) | To::Memo(_) | To::Handed(_), _) => self.to == o.to,
            (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
        }
    }
}
/// Something in the agenda that was written here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mine {
    Event(usize),
    Todo(usize),
}

/// Notes that are written here. What other programs have to say is called `notes`.
#[derive(Default)]
pub struct Memos {
    /// All of them, the last one that was changed first.
    pub all: Vec<Memo>,
    pub books: Vec<String>,
    /// The notebook on show; `None` for all of them.
    pub book: Option<String>,
    /// Which ones the list shows, by their number.
    pub list: Vec<usize>,
    /// The one in the pad, the way its file was when we last read or wrote it. `None` as long as it has no file.
    pub open: Option<Memo>,
    pub pad: Pad,
    /// Its file is called what it begins with, and goes on like that.
    pub named: bool,
    pub naming: Option<Naming>,
    /// Goes up whenever another one is in the pad.
    pub page: u32,
    /// They have been read.
    pub known: bool,
    /// What is in the pad could not be written down.
    pub stuck: bool,
    /// Goes up with every change we make to the files, so that a look at them from before can be told.
    pub turn: u32,
}
impl Memos {
    pub fn get(&self, path: &Path) -> Option<&Memo> {
        self.all.iter().find(|m| m.path == path)
    }
    pub fn is_open(&self, m: &Memo) -> bool {
        self.open.as_ref().is_some_and(|o| o.path == m.path)
    }
    /// Whether something is written that its file does not say yet.
    pub fn unsaved(&self) -> bool {
        self.pad.text != self.open.as_ref().map_or("", |o| o.text.as_str())
    }
}

/// Files that come in from the internet.
#[derive(Default)]
pub struct Downloads {
    /// Those on their way: what browsers fetch, in the order they began, and then what the phone sends.
    pub going: Vec<Load>,
    /// The first part of that.
    pub web: Vec<Load>,
    /// Those that are here, the last one first.
    pub got: Vec<Got>,
    /// Another one has begun, and up to this moment it comes before the music.
    pub fresh: Option<Instant>,
}

/// Letters from the mailboxes of the user.
#[derive(Default)]
pub struct Mail {
    pub boxes: Vec<Inbox>,
    /// The mailbox on show; `None` for all of them.
    pub only: Option<String>,
    /// Those that have been read are left out.
    pub unread: bool,
    /// Which letters the list shows, the latest first.
    pub list: Vec<LetterAt>,
    pub open: Option<Reading>,
    /// When the user turned away from it.
    pub left: Option<Instant>,
    /// Goes up whenever there is something else to read.
    pub page: u32,
    /// What the last letters say that were open.
    pub texts: VecDeque<(LetterAt, Rc<Text>)>,
    /// Letters with a login code in them, which is being fetched, and what has come together with them.
    pub codes: Vec<(LetterAt, Vec<Letter>)>,
    pub form: MailForm,
    /// Whether to do without this one is an open question.
    pub asks: Option<String>,
    /// Goes up with every mailbox that is looked into.
    pub turn: u32,
}
/// A mailbox, and what is known of it.
pub struct Inbox {
    pub of: MailBox,
    /// What it tells comes with this number.
    pub turn: u32,
    /// Whether there is a way to it. `None` before the first attempt.
    pub way: Option<Result<(), Trouble>>,
    /// The latest first.
    pub letters: Vec<Letter>,
    /// Whether it has a folder for what is thrown away, and for what is put away.
    pub bin: bool,
    pub archive: bool,
}
/// The letter that is open. It may be gone from its mailbox already.
pub struct Reading {
    pub at: LetterAt,
    pub letter: Letter,
    /// `None` as long as it is on its way.
    pub text: Option<Result<Rc<Text>, Trouble>>,
    /// It has been asked for a second time.
    pub again: bool,
}
/// A mailbox that is about to be added.
#[derive(Default)]
pub struct MailForm {
    /// Who runs it, as far as that is known.
    pub service: Option<&'static Service>,
    /// The server is one the user has written down.
    pub own: bool,
    /// Its server is being asked whether it takes the password. The number says which attempt that is.
    pub trying: bool,
    pub turn: u32,
    pub trouble: Option<Trouble>,
}
impl Mail {
    pub fn inbox(&self, address: &str) -> Option<&Inbox> {
        self.boxes.iter().find(|b| b.of.address == address)
    }
    pub fn get(&self, at: &LetterAt) -> Option<&Letter> {
        self.inbox(&at.address)?.letters.iter().find(|l| l.uid == at.uid)
    }
    pub fn is_open(&self, at: &LetterAt) -> bool {
        self.open.as_ref().is_some_and(|o| o.at == *at)
    }
    /// The same, also if it is only still open here.
    pub fn letter(&self, at: &LetterAt) -> Option<&Letter> {
        self.get(at).or(self.open.as_ref().filter(|o| o.at == *at).map(|o| &o.letter))
    }
    /// How many of the latest letters nobody has read.
    pub fn news(&self) -> usize {
        self.boxes.iter().flat_map(|b| &b.letters).filter(|l| !l.seen).count()
    }
    /// The first of the mailboxes that cannot do without the user.
    pub fn stuck(&self) -> Option<&Inbox> {
        self.boxes.iter().find(|b| matches!(&b.way, Some(Err(t)) if !matches!(t, Trouble::Away(_))))
    }
    /// What belongs in the list.
    pub fn listed(&self) -> Vec<LetterAt> {
        let mut v = vec![];
        for b in self.boxes.iter().filter(|b| self.only.as_ref().is_none_or(|o| *o == b.of.address)) {
            for l in &b.letters {
                let at = LetterAt { address: b.of.address.clone(), uid: l.uid };
                // The one that is being read stays as long as that takes.
                if !self.unread || !l.seen || self.is_open(&at) {
                    v.push((l.at, at));
                }
            }
        }
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        v.into_iter().map(|x| x.1).collect()
    }
}

/// Phones in the network, and what they have told.
#[derive(Default)]
pub struct Phones {
    /// Everybody who is around, and those who are trusted.
    pub near: Vec<Near>,
    /// Those who are trusted.
    pub all: Vec<Phone>,
    /// The one the user has chosen. Without a choice it is the first that is here.
    pub only: Option<String>,
    pub tab: PhoneTab,
    pub open: Option<Talk>,
    /// When the user turned away from it.
    pub left: Option<Instant>,
    /// Goes up whenever there is something else to read.
    pub page: u32,
    /// What was written and not sent: on which phone, to whom, and the words.
    pub unsent: Vec<(String, Talk, String)>,
    /// Somebody is calling.
    pub rings: Option<Rings>,
    /// Files on their way, and since when.
    pub moving: Vec<(Moving, Instant)>,
    /// Somebody looks for a new one, so strangers are let in.
    pub looking: bool,
    /// One that has not become a friend, and why.
    pub failed: Option<(String, No)>,
    /// Whether to do without this one is an open question.
    pub asks: Option<String>,
    /// What is told comes with this number. It goes up whenever they are switched on or off.
    pub turn: u32,
}
/// What a phone has told.
#[derive(Default)]
pub struct Phone {
    pub id: String,
    /// The kinds of questions it understands.
    pub hears: Vec<String>,
    /// There is nothing to be had of its notifications: its app does not pass them on.
    pub mute: bool,
    /// How often it was asked for them, and when the last time. Over with the first one it tells.
    pub begged: Option<(u8, Instant)>,
    pub battery: Option<Battery>,
    pub signal: Option<Signal>,
    /// The latest first.
    pub notes: Vec<PhoneNote>,
    /// What was answered to which of them, until it says something else.
    pub said: Vec<(String, String)>,
    /// Those it has not told again since it is back, and until when it may.
    pub stale: Vec<String>,
    pub stale_at: Option<Instant>,
    pub threads: Threads,
    pub people: People,
    /// Its messages were asked for at this moment, and it has not told any of them yet.
    pub asked: Option<Instant>,
    /// It has told its messages.
    pub told: bool,
    /// Messages of one conversation that are on their way.
    pub older: Option<Older>,
    /// The last message that was seen here, for each conversation.
    pub read: HashMap<i64, i64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Rings {
    pub phone: String,
    pub call: Call,
    /// It does so without a sound by now.
    pub hushed: bool,
    /// Nobody lets it ring for longer.
    pub until: Instant,
}
/// The last messages of this conversation, or the last ones before a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Older {
    pub thread: i64,
    pub before: Option<i64>,
    pub since: Instant,
}
impl Phone {
    /// Whether it can do this.
    pub fn can(&self, a: &Ask) -> bool {
        let kind = a.packet().kind;
        self.hears.contains(&kind)
    }
    /// It has been asked for its notifications often enough, and never told one. So it may not be allowed to.
    pub fn silent(&self) -> bool {
        self.begged.is_some_and(|(n, at)| n > crate::phones::BEGS || n == crate::phones::BEGS && at.elapsed() >= crate::phones::BEG)
    }
    pub fn note(&self, id: &str) -> Option<&PhoneNote> {
        self.notes.iter().find(|n| n.id == id)
    }
    /// Whether there is something in it that nobody has read.
    pub fn unread(&self, t: &Thread) -> bool {
        t.last().is_some_and(|l| l.way == Way::In && !l.seen && self.read.get(&t.id).is_none_or(|r| *r < l.at))
    }
    /// The conversations worth a line, the latest first.
    pub fn talks(&self) -> impl Iterator<Item = &Thread> {
        self.threads.0.iter().filter(|t| !t.texts.is_empty())
    }
}
impl Phones {
    pub fn get(&self, id: &str) -> Option<&Phone> {
        self.all.iter().find(|p| p.id == id)
    }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Phone> {
        self.all.iter_mut().find(|p| p.id == id)
    }
    pub fn named(&self, id: &str) -> &str {
        self.near.iter().find(|n| n.id == id).map_or("", |n| &n.name)
    }
    pub fn here(&self, id: &str) -> bool {
        self.near.iter().any(|n| n.id == id && n.here && n.pairing == Pairing::Done)
    }
    /// The one on show.
    pub fn now(&self) -> Option<&Phone> {
        let chosen = self.only.as_ref().and_then(|o| self.get(o));
        chosen.or_else(|| self.all.iter().find(|p| self.here(&p.id))).or(self.all.first())
    }
    /// The same, if it can be talked to.
    pub fn ready(&self) -> Option<&Phone> {
        self.now().filter(|p| self.here(&p.id))
    }
    /// The notification that is open.
    pub fn note(&self) -> Option<&PhoneNote> {
        match &self.open {
            Some(Talk::Note(id)) => self.now()?.note(id),
            _ => None,
        }
    }
    /// The conversation that is open.
    pub fn thread(&self) -> Option<&Thread> {
        match self.open {
            Some(Talk::Thread(id)) => self.now()?.threads.get(id),
            _ => None,
        }
    }
    /// The answer to what is open, if there can be one now.
    pub fn answer(&self, words: &str) -> Option<Ask> {
        let p = self.ready()?;
        let a = match self.open.as_ref()? {
            Talk::Note(id) => Ask::Reply(p.note(id)?.reply.clone()?, words.into()),
            Talk::Thread(id) => {
                // Whoever writes under a name instead of a number cannot be written to.
                let t = p.threads.get(*id).filter(|t| !t.who.is_empty() && !t.who.iter().any(|w| w.chars().any(char::is_alphabetic)))?;
                Ask::Text { to: t.who.clone(), words: words.into(), card: t.card() }
            }
        };
        p.can(&a).then_some(a)
    }
}

/// The program Discord on this computer, as far as it lets us in.
#[derive(Default)]
pub struct Discord {
    pub now: os::discord::Now,
    /// Since when the user has been in the room, if we have seen them come in.
    pub since: Option<Instant>,
    /// Whether to do without it is an open question.
    pub asks: bool,
    /// What it has said instead of doing something.
    pub not: Option<String>,
    /// The microphone was switched with the keyboard, and nothing has come of it yet.
    pub keyed: bool,
    /// What it tells comes with this number. It goes up with every other application.
    pub turn: u32,
}
impl Discord {
    pub fn ready(&self) -> bool {
        self.now.way == os::discord::Way::In || self.by_window() && self.room().is_some()
    }
    /// Its window is all there is to go by. That knows nothing of who is there, nor of devices.
    pub fn by_window(&self) -> bool {
        matches!(self.now.way, os::discord::Way::Window(_))
    }
    pub fn room(&self) -> Option<&Room> {
        self.now.room.as_ref()
    }
    /// The others hear the user at this moment.
    pub fn heard(&self) -> bool {
        self.room().is_some_and(|r| r.people.iter().any(|p| p.id == self.now.me && p.talks))
    }
}

/// Windows that were open before, and sets of them.
#[derive(Default)]
pub struct Desks {
    pub kept: Kept,
    /// What is open at this moment, as of the last look.
    pub now: Desk,
    pub spaces: Vec<Space>,
    pub shelf: Shelf,
    /// Which of those on show are to stay away.
    pub without: HashSet<usize>,
    /// What is being opened.
    pub run: Option<Run>,
    /// Whether to delete the space on show is an open question.
    pub asks: bool,
}
pub struct Run {
    pub resume: Resume,
    pub shelf: Shelf,
    /// Which windows of the shelf these are.
    pub of: Vec<usize>,
    pub since: Instant,
    /// The user wants no more of them.
    pub stopped: bool,
}
impl Desks {
    pub fn space(&self, slot: u8) -> Option<&Space> {
        self.spaces.iter().find(|s| s.slot == slot)
    }
    pub fn on(&self, s: Shelf) -> Option<&Desk> {
        match s {
            Shelf::Past(i) => self.kept.past.get(i),
            Shelf::Space(n) => self.space(n).map(|s| &s.desk),
            Shelf::New(_) => Some(&self.now),
        }
    }
    pub fn shown(&self) -> Option<&Desk> {
        self.on(self.shelf)
    }
    /// The last session, as long as there is something to ask about it.
    pub fn offer(&self, cfg: &Config) -> Option<&Desk> {
        self.kept.offer().filter(|_| cfg.desk.offer)
    }
    /// How many of those on show are wanted.
    pub fn wanted(&self) -> usize {
        self.shown().map_or(0, |d| (0..d.seats.len()).filter(|i| !self.without.contains(i)).count())
    }
    /// What is being opened, if it is what the panel shows.
    pub fn running(&self) -> Option<&Run> {
        self.run.as_ref().filter(|r| r.shelf == self.shelf && !r.resume.over())
    }
}

/// Windows that share a screen without lying on each other.
#[derive(Default)]
pub struct Tiles {
    /// What is remembered of each screen.
    pub kept: Vec<Shared>,
    /// Those there are now: the name each is remembered by, and its size.
    pub screens: Vec<(String, [i32; 2])>,
    /// The screen the panel shows.
    pub floor: Floor,
}
impl Tiles {
    /// How the screen of that name is shared.
    pub fn of(&self, key: &str) -> Shared {
        self.kept.iter().find(|s| s.key == key).cloned().unwrap_or_else(|| Shared { key: key.into(), ..Default::default() })
    }
    pub fn keep(&mut self, s: Shared) {
        match self.kept.iter_mut().find(|x| x.key == s.key) {
            Some(x) => *x = s,
            None => self.kept.push(s),
        }
    }
}
/// A screen, and the windows that share it or would do so.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Floor {
    pub monitor: isize,
    /// Which of the screens it is.
    pub nth: usize,
    /// All of them, and how many apps have windows there. The panel has room for each, so that nothing moves away from
    /// the pointer on the way from one to the next.
    pub all: Vec<(Place, usize)>,
    /// All of it, and the part there is to share.
    pub screen: Place,
    pub area: Place,
    pub on: bool,
    pub plan: Layout,
    pub big: f32,
    /// The windows and their places. The first one is the big one, if there is one.
    pub tiles: Vec<(isize, Place)>,
    /// The apps on it, how many windows each has there, and what these do.
    pub apps: Vec<(String, usize, Part)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// It shares the screen.
    Takes,
    /// It stays where it is, as the user wants it to.
    Free,
    /// Its size cannot be changed, or it is to stay in front of everything.
    Fixed,
    /// It runs as administrator, so it cannot be moved by others.
    Above,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn show(&self, which: Which) -> Shown<'_> {
        release::show(which, Version::own(), release::own_notes(), self.release.as_ref())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot that is on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub at: Instant,
    pub stay: Stay,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// The island of the date is pointed at on one screen while it shows music, and has keys for it. Next to an upright bar it
/// says all of what it tells then, whatever that is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub monitor: isize,
    /// How wide it was. It stays that way, or the keys would run away from the pointer with the next song.
    pub width: f32,
    /// Paused with them: the music stays, whatever else there is to show, so that it can go on.
    pub hold: bool,
}

/// Something small that has just changed: a sign, what it is, and how it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    pub glyph: char,
    pub what: String,
    pub how: &'static str,
    pub until: Instant,
}

/// How long paused music stays there, where one can go on with it.
const SILENCE: Duration = Duration::from_secs(300);

/// What the island of the date tells beside the time; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Live {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    /// Somebody calls on the phone.
    Call,
    /// The language the keyboard has changed to.
    Keyboard,
    Light,
    /// Something small that has just changed.
    Hint,
    Toast,
    Shot,
    Code,
    /// Windows are coming back: so many of so many.
    Desk(usize, usize),
    /// It is time for so many things, and nobody has answered yet.
    Todo(usize),
    Timer,
    /// Files are on their way.
    Downloads,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

type Pictures = (Ink, u32, Vec<Rc<Bitmap>>);

/// Another program that takes the place of the taskbar. This one only stands beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Other {
    pub name: &'static str,
    /// It has ended, but nobody has said yet that we may have its place.
    pub gone: bool,
}

/// Something in the agenda: start, end, title, place, what it is of our own, address of its video call.
pub type Entry = (i64, i64, String, String, Option<Mine>, Option<String>);

/// A tray icon on the pointer. The settings change when it is let go.
pub struct TrayDrag {
    pub key: String,
    /// Taken from the bar, not from a panel.
    pub pinned: bool,
    pub to: TrayDrop,
}
impl TrayDrag {
    /// The pins after letting go. From the bar into a panel is off the bar as well.
    pub fn pins(&self, bar: &mut smooth_core::config::Bar) {
        let off = self.pinned && matches!(self.to, TrayDrop::Among(_));
        bar.drop_tray(&self.key, if off { &TrayDrop::Out } else { &self.to });
    }
}

pub struct State {
    /// A sign of the status bar that is being dragged: on which screen, and where.
    pub held_sign: Option<(Sign, isize, f32)>,
    /// The one that is dragged along the island of the date, and how far its middle is from the end of that, which keeps its place.
    pub held_piece: Option<(Piece, isize, f32)>,
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub other: Option<Other>,
    /// The language is read from right to left, and so everything is laid out.
    pub rtl: bool,
    /// The day a week begins with in the region of Windows: 0 = Monday … 6 = Sunday.
    pub week: usize,
    /// While a contrast theme is on in Windows, its colours are the ones to use.
    pub contrast: Option<Contrast>,
    /// The colours of the bar, and of what opens.
    pub pal: Palette,
    pub deep: Palette,
    /// What they are mixed from: the bright colour, and that of the glass.
    dyes: (Color, Color),
    /// See `pointers`: for which colours, and in which size.
    pictures: RefCell<Option<Pictures>>,
    /// See `strays`: which page of the settings that was, and with which settings.
    strays: RefCell<Option<(Page, Config, bool)>>,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    /// The same as of the last time the minute turned.
    minute: i64,
    pub user: String,
    /// The typefaces there are, as of when the list was opened.
    pub fonts: Vec<String>,
    /// The file of the picture of the account.
    pub user_picture: Option<String>,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Those of them on other virtual desktops, if Windows is set to show them in Alt+Tab only and not on the bar.
    pub away: Vec<isize>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    /// Apps with windows that ask to be left out, and why. Those that are shown all the same are among them.
    pub left_out: Vec<(String, Aside)>,
    pub names: HashMap<String, String>,
    /// The profiles of browsers that have had a window, by the id of their button.
    pub profiles: HashMap<String, Profile>,
    pub active: isize,
    pub attention: HashSet<isize>,
    /// Apps whose icon in the notification area blinks, with that icon.
    pub blinking: HashMap<String, os::tray::Icon>,
    /// Apps that were closed, the last one first.
    pub closed: Vec<String>,
    /// The windows in the order they came.
    pub opened: Vec<isize>,
    /// What programs put on their taskbar buttons, by window.
    pub badges: HashMap<isize, Rc<Bitmap>>,
    /// How far programs are with something, by window.
    pub progress: HashMap<isize, os::tray::Progress>,
    /// The numbers of apps from the Store.
    pub numbers: os::badges::Numbers,
    pub tasks: Vec<Task>,
    /// What the app whose menu is open offers in it.
    pub jumps: Vec<Group>,
    /// It runs without a window, but with an icon in the notification area.
    pub in_tray: bool,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    /// Since when it has been silent.
    pub silent: Option<Instant>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    /// Not 0 while Windows saves energy, see `Ev::Saver`.
    pub saver: u8,
    pub can_hibernate: bool,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    /// Whether Windows and the apps are dark.
    pub all_dark: bool,
    /// Whether night light is on, if we can tell.
    pub night: Option<bool>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    /// The drives that can be pulled out, and the numbers of those that somebody wants to.
    pub drives: Vec<os::drives::Drive>,
    pub ejecting: Vec<u32>,
    /// What the keyboard types; without any layouts while nobody wants to know.
    pub keyboard: os::keyboard::Now,
    pub keyboard_until: Option<Instant>,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    /// The load of the graphics card that is shown.
    pub gpu: smooth_core::gpu::Past,
    pub traffic: VecDeque<(f32, f32)>,
    /// How much room there is on the status bar for the numbers that change all the time.
    pub rooms: crate::views::top::Rooms,
    /// Those to choose from, as they were when somebody last wanted to.
    pub adapters: Vec<os::stats::Adapter>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    /// How far the window of the settings is from the middle of its screen.
    pub window: (f32, f32),
    /// The sender whose notifications are all listed.
    pub unfolded: Option<String>,
    pub toast: Option<Toast>,
    /// What is told after that.
    pub toasts: VecDeque<Toast>,
    /// The screen that shows it away from the bar, and where on that. Nothing while the island of the date tells it.
    pub apart: Option<(isize, smooth_core::config::Perch)>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub claude: AtWork,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    /// The app whose volume that is; without one it is that of everything.
    pub volume_of: Option<os::audio::Heard>,
    /// A new song, or one that was stopped or went on, is shown until then.
    pub song_until: Option<Instant>,
    /// Until then an upright bar tells next to it what has begun, see `news`.
    pub told_until: Option<Instant>,
    /// The words of the song that plays. None of them can be known, too; `None` means nobody has said yet.
    pub lyrics: Option<Arc<[Line]>>,
    /// The brightness, 0–1, after its keys were pressed, and until when it is shown.
    pub light: Option<(f32, Instant)>,
    pub hint: Option<Hint>,
    pub reach: Option<Reach>,
    /// How bright the panel is in percent, if Windows tells.
    pub bright: Option<u8>,
    pub tray: Vec<os::tray::Icon>,
    pub tray_drag: Option<TrayDrag>,

    pub weather: Option<Weather>,
    /// The day whose hours the weather shows.
    pub forecast: usize,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    /// Which of them is in the field, to be changed.
    pub editing: Option<usize>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub habits: Habits,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub desks: Desks,
    pub tiles: Tiles,
    pub keys: Choosing,
    pub memos: Memos,
    pub downloads: Downloads,
    pub mail: Mail,
    pub phone: Phones,
    pub discord: Discord,
    /// A small picture of the desktop of each screen.
    pub desktops: HashMap<isize, Rc<Bitmap>>,
    /// The virtual desktops, known while the bar has something to do with them.
    pub virtuals: os::desks::Desks,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String, i64)>,
    /// What Start shows below the search.
    pub start: Shows,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    pub sums: Sums,
    /// All of our own settings, once somebody searches.
    pub settings: Vec<Setting>,
    pub start_folder: Option<u32>,
    /// The folders that are open in the list of all apps.
    pub open_folders: std::collections::BTreeSet<String>,
    pub pin_drag: Option<smooth_core::start::Drag>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    /// What is selected in that list has all the room.
    pub peek: bool,
    pub screen_day: i64,
    /// The network whose password is asked for.
    pub wifi_ask: Option<String>,
    /// Whether that password can be read while it is typed.
    pub wifi_show: bool,
    /// The network in use, when it was clicked.
    pub wifi_open: Option<String>,
    /// The network that is forgotten if somebody says yes.
    pub wifi_forget: Option<String>,
    pub switch: Vec<isize>,
    /// The window under the pointer in the switcher.
    pub pointed: Option<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    /// The apps show what to press with the Windows key for them.
    pub digits: bool,
    /// All screens with a bar.
    pub bars: Vec<isize>,
    /// All that are connected, the main one first, with a bar or without.
    pub displays: Vec<Display>,
    /// The one the settings are changed for, if not for all of them.
    pub only: Option<String>,
    /// Where the slider for the size is, until everything is that large.
    pub size: Option<f32>,
    /// The only screen that tells about the newest notification or code; none if all of them do.
    pub told_on: Option<isize>,
    pub claude_ready: bool,
    pub autostart: bool,
    /// This is the copy that `--install` made.
    pub installed: bool,
}

/// A screen, as the settings list it.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub monitor: isize,
    /// Stays the same when the computer or the screen starts again.
    pub key: String,
    pub name: String,
}
impl Display {
    /// Two of the same make get a number, from left to right.
    pub fn list(all: &[os::util::Monitor], names: &HashMap<String, os::util::MonitorName>) -> Vec<Display> {
        let name = |m: &os::util::Monitor| match names.get(&m.name) {
            Some(n) if !n.label.is_empty() => n.label.clone(),
            _ => tr("Screen {}").replace("{}", m.name.trim_start_matches(|c: char| !c.is_ascii_digit())),
        };
        let path = |m: &os::util::Monitor| names.get(&m.name).map(|n| &n.path);
        let display = |m: &os::util::Monitor| {
            let label = name(m);
            let same = || all.iter().filter(|o| name(o) == label);
            let before = same().filter(|o| (o.x, o.y) < (m.x, m.y)).count();
            Display {
                monitor: m.id,
                // Some virtual screens share one path. Their names in Windows are different.
                key: path(m).filter(|p| all.iter().filter(|o| path(o) == Some(*p)).count() == 1).unwrap_or(&m.name).clone(),
                name: if same().count() > 1 { format!("{label} ({})", before + 1) } else { label },
            }
        };
        all.iter().map(display).collect()
    }
}

/// A row in the list of notifications.
pub struct NoteRow {
    /// Which one it is.
    pub i: usize,
    /// The older ones of the same sender.
    pub behind: Vec<u32>,
    /// What unfolds them, on the newest one.
    pub group: Option<String>,
    /// All of that sender are listed.
    pub open: bool,
}
impl State {
    /// Mix the colours: dark or light, and `accent` where the settings name none.
    pub fn mix(&mut self, dark: bool, accent: Color) {
        let look = &self.cfg.look;
        let accent = match look.accent.as_str() {
            Look::NEUTRAL | Look::EACH => hue::SKY,
            // The file can say any colour, also one that would be lost on dark glass.
            c => Color::parse(c).map_or(accent, |c| if dark { smooth_core::color::readable(c) } else { c }),
        };
        let glass = match look.glass_colour.as_str() {
            Look::ACCENT if look.accent == Look::NEUTRAL => COAL,
            Look::ACCENT => accent,
            c => Color::parse(c).unwrap_or(COAL),
        };
        self.dyes = (accent, glass);
        (self.pal, self.deep) = (self.palette(dark, accent, glass, look.tint), self.palette(dark, accent, glass, look.deep()));
    }
    /// What our mouse pointers are made of, unless others are wanted.
    pub fn ink(&self) -> Option<Ink> {
        // However light the glass is, theirs is dark.
        let glass = |(accent, glass)| Palette::new(true, accent, glass, 1.0).tint.0;
        let ink = match self.cfg.look.pointers {
            Pointers::Windows | Pointers::Plain => return None,
            Pointers::Dark => Ink::dark(glass(self.dyes), self.dyes.0),
            Pointers::Light => Ink::light(glass(self.dyes), self.dyes.0),
            Pointers::Bright => Ink::bright(self.dyes.0),
        };
        Some(ink.sized(match self.cfg.look.pointer_size {
            PointerSize::Small => 0.7,
            PointerSize::Normal => 0.84,
            PointerSize::Large => 1.0,
        }))
    }
    /// Pictures of our mouse pointers, for the settings.
    pub fn pointers(&self, all: &[pointer::Kind], ink: Ink, size: u32) -> Vec<Rc<Bitmap>> {
        let mut kept = self.pictures.borrow_mut();
        if kept.as_ref().is_none_or(|k| (k.0, k.1) != (ink, size)) {
            let one = |k: &pointer::Kind| {
                let px = pointer::draw(*k, size, &ink, 0.12);
                let at = |x: u32, y: u32| &px[((y * size + x) * 4) as usize..][..4];
                // Only the part with something in it, so that each of them stands in the middle of its place.
                let ends = |some: &dyn Fn(u32) -> bool| (0..size).filter(|i| some(*i)).fold((size, 0), |(a, b), i| (a.min(i), b.max(i + 1)));
                let (left, right) = ends(&|x| (0..size).any(|y| at(x, y)[3] > 0));
                let (top, foot) = ends(&|y| (0..size).any(|x| at(x, y)[3] > 0));
                let mut out = vec![];
                for (x, y) in (top..foot).flat_map(|y| (left..right).map(move |x| (x, y))) {
                    let p = at(x, y);
                    out.extend([0, 1, 2].map(|i| (p[i] as u32 * p[3] as u32 / 255) as u8));
                    out.push(p[3]);
                }
                Bitmap::new(right.saturating_sub(left), foot.saturating_sub(top), out)
            };
            *kept = Some((ink, size, all.iter().map(one).collect()));
        }
        kept.as_ref().map(|k| k.2.clone()).unwrap_or_default()
    }
    /// Whether anything that starts over with this page of the settings is not as at first. That takes a while to find out, and
    /// the page asks with every picture of what moves on it.
    pub fn strays(&self, p: Page) -> bool {
        let mut kept = self.strays.borrow_mut();
        match &*kept {
            Some((page, cfg, strays)) if *page == p && *cfg == self.cfg => *strays,
            _ => {
                let strays = self.cfg.reset(&crate::views::settings::reset(p).1) != self.cfg;
                *kept = Some((p, self.cfg.clone(), strays));
                strays
            }
        }
    }
    /// The edge the bar is at. Beside a program that has the taskbar it keeps out of that one's way.
    pub fn edge(&self) -> Edge {
        if self.other.is_some() {
            self.cfg.bar.beside
        } else {
            self.cfg.bar.edge
        }
    }
    /// Whether panels open beside the bar. One that stands is too narrow to turn into them.
    pub fn floats(&self) -> bool {
        self.cfg.bar.floating_panels || self.edge().upright()
    }
    fn palette(&self, dark: bool, accent: Color, glass: Color, tint: f32) -> Palette {
        self.palette_on(dark, accent, glass, tint, self.cfg.look.glass)
    }
    fn palette_on(&self, dark: bool, accent: Color, glass: Color, tint: f32, kind: Glass) -> Palette {
        if let Some(c) = self.contrast {
            return Palette::contrast(c);
        }
        let p = Palette::new(dark, accent, glass, tint);
        let p = if self.cfg.look.accent == Look::NEUTRAL { p.plain() } else { p };
        let p = if kind == Glass::Clear { p.clear() } else { p };
        let line = match self.cfg.look.border {
            Border::Normal => return p,
            Border::Clear if dark => Color::WHITE.alpha(0.45),
            Border::Clear => Color::BLACK.alpha(0.30),
            Border::Off => Color::WHITE.alpha(0.0),
        };
        Palette { rim: (line, line.alpha(line.a * 0.6)), ..p }
    }
    /// The colours of a piece of glass that has `own` as its colour, unless one was chosen for everything. `bar`: it is one of those
    /// that are always there.
    pub fn glass(&self, own: Color, bar: bool) -> Palette {
        let look = &self.cfg.look;
        let all = if bar { self.pal } else { self.deep };
        match look.accent.as_str() {
            Look::EACH if look.glass_colour == Look::ACCENT => self.palette(all.dark, own, own, if bar { look.tint } else { look.deep() }),
            _ => self.dyed(all, own),
        }
    }
    /// Which kind of glass there is, once Windows has had its say. `top`: on the status bar, which can have its own.
    pub fn glass_kind(&self, top: bool) -> Glass {
        let s = &self.cfg.status;
        match if top && s.own_glass { s.glass } else { self.cfg.look.glass } {
            // Without transparency in Windows there is nothing to blur, and a contrast theme wants a plain background.
            _ if !self.look.transparency || self.contrast.is_some() => Glass::Solid,
            // What moves behind it costs power, and older versions of Windows have no such glass.
            Glass::Live if !os::util::live_glass() || self.saving() => Glass::Wallpaper,
            g => g,
        }
    }
    /// The colours of the status bar where it has glass of its own.
    pub fn top_glass(&self) -> Palette {
        let s = &self.cfg.status;
        let p = self.top_palette(s.tint, s.glass);
        // What is hardly there has no edge either.
        let there = (s.tint * 4.0).min(1.0);
        let faint = |c: Color| c.alpha(c.a * there);
        Palette { rim: (faint(p.rim.0), faint(p.rim.1)), ..p }
    }
    /// The colours of the islands on it, and of what is on them.
    pub fn isles_glass(&self) -> Palette {
        let tint = self.cfg.status.isles_tint;
        // One that is hardly there has no edge either.
        let there = (tint * 4.0).min(1.0);
        // It is lighter than its glass, and does not blur what is behind it. So it takes more colour to read what is on it in front of
        // a white page, and with little of that it is no help at all.
        let body = tint + (1.0 - tint) * 0.35 * there;
        let p = self.top_palette(body, if tint < 0.5 { self.glass_kind(true) } else { Glass::Live });
        // In front of something dark, dark glass alone would not be seen.
        let light = if p.dark { 0.15 } else { p.card.a };
        Palette { card: p.card.alpha(light * there), line: p.line.alpha(p.line.a * there), ..p }
    }
    fn top_palette(&self, tint: f32, kind: Glass) -> Palette {
        let s = &self.cfg.status;
        let glass = match s.glass_colour.as_str() {
            _ if !s.own_glass => self.dyes.1,
            Look::ACCENT => self.dyes.0,
            c => Color::parse(c).unwrap_or(self.dyes.1),
        };
        self.palette_on(self.pal.dark, self.dyes.0, glass, tint, kind)
    }
    /// The same for something that lies on glass with the colours `on`.
    pub fn dyed(&self, on: Palette, own: Color) -> Palette {
        match self.cfg.look.accent.as_str() {
            Look::EACH => on.with(own),
            _ => on,
        }
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = hue::START;
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, COAL, cfg.look.tint),
            deep: Palette::new(true, accent, COAL, cfg.look.deep()),
            dyes: (accent, COAL),
            pictures: Default::default(),
            strays: Default::default(),
            window: cfg.general.window.into(),
            cfg,
            look,
            other: None,
            rtl: false,
            week: 0,
            contrast: None,
            accent,
            now,
            minute: now,
            user: String::new(),
            fonts: vec![],
            user_picture: None,
            apps: vec![],
            wins: vec![],
            away: vec![],
            owner: Default::default(),
            left_out: vec![],
            names: Default::default(),
            profiles: Default::default(),
            active: 0,
            attention: Default::default(),
            blinking: Default::default(),
            closed: vec![],
            opened: vec![],
            badges: Default::default(),
            progress: Default::default(),
            numbers: Default::default(),
            agents: None,
            claude: AtWork::default(),
            tasks: vec![],
            jumps: vec![],
            in_tray: false,
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            held_sign: None,
            held_piece: None,
            track: None,
            silent: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            saver: 0,
            can_hibernate: false,
            screens: vec![],
            mode: None,
            all_dark: false,
            night: None,
            plans: vec![],
            drives: vec![],
            ejecting: vec![],
            in_use: Default::default(),
            keyboard: Default::default(),
            keyboard_until: None,
            stats: Default::default(),
            cpu: Default::default(),
            gpu: Default::default(),
            traffic: Default::default(),
            rooms: Default::default(),
            adapters: vec![],
            top: vec![],
            notes: vec![],
            notes_denied: false,
            unfolded: None,
            toast: None,
            toasts: Default::default(),
            apart: None,
            code: None,
            shot: None,
            volume_until: None,
            volume_of: None,
            song_until: None,
            told_until: None,
            lyrics: None,
            light: None,
            hint: None,
            reach: None,
            bright: None,
            tray: vec![],
            tray_drag: None,
            weather: None,
            forecast: 0,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            editing: None,
            stash: Default::default(),
            screen: Default::default(),
            habits: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            desks: Desks::default(),
            tiles: Tiles::default(),
            keys: Choosing::default(),
            memos: Memos::default(),
            downloads: Downloads::default(),
            mail: Mail::default(),
            phone: Phones::default(),
            discord: Discord::default(),
            desktops: Default::default(),
            virtuals: Default::default(),
            wallpapers: vec![],
            recent: vec![],
            start: Shows::Pins,
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            sums: Default::default(),
            settings: vec![],
            start_folder: None,
            open_folders: Default::default(),
            pin_drag: None,
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            peek: false,
            screen_day: 0,
            wifi_ask: None,
            wifi_show: false,
            wifi_open: None,
            wifi_forget: None,
            switch: vec![],
            pointed: None,
            monitor: 0,
            main: 0,
            digits: false,
            bars: vec![],
            displays: vec![],
            only: None,
            size: None,
            told_on: None,
            claude_ready: false,
            autostart: false,
            installed: false,
        }
    }
    /// Whether things move, or are where they belong at once.
    pub fn moves(&self) -> bool {
        match self.cfg.look.animations {
            Animations::Windows => self.look.animations,
            Animations::On => true,
            Animations::Off => false,
        }
    }
    /// Whether to go easy on the battery: calm, with the wallpaper as glass, and nothing that keeps moving.
    pub fn saving(&self) -> bool {
        match self.cfg.look.saving {
            Saving::Windows => self.saver != 0,
            Saving::Always => true,
            Saving::Never => false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    /// The day weeks begin with: 0 = Monday … 6 = Sunday.
    pub fn first_day(&self) -> usize {
        use smooth_core::config::Week;
        match self.cfg.general.week {
            Week::Auto => self.week,
            Week::Monday => 0,
            Week::Saturday => 5,
            Week::Sunday => 6,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    /// What somebody looks for in the settings.
    pub fn sought(&self) -> &str {
        self.draft(Field::Find).trim()
    }
    /// Whether dots stand for what is typed here.
    pub fn masked(&self, f: Field) -> bool {
        f.secret() && !(f == Field::WifiPassword && self.wifi_show)
    }
    /// The time at `secs` as the bar shows it.
    pub fn bar_clock(&self, secs: i64) -> String {
        if self.cfg.date.seconds {
            smooth_core::date::clock_seconds(secs, self.h24())
        } else {
            self.clock(smooth_core::date::minutes(secs))
        }
    }
    /// A day in the calendar that months go by. `None` for the Gregorian one, about which nobody needs to be asked.
    fn dated(&self, day: Date) -> Option<Rc<Day>> {
        let of = self.cfg.general.calendar;
        (of != Calendar::Gregorian).then(|| os::calendars::day(of, day))?
    }
    /// And in the second one, if there is one.
    pub fn second(&self, day: Date) -> Option<Rc<Day>> {
        let of = self.cfg.general.second_calendar;
        (of != self.cfg.general.calendar).then(|| os::calendars::day(of, day))?
    }
    /// `24`, `Thursday, December 24` and `December 2026`, in the calendar in use.
    pub fn day_number(&self, day: Date) -> String {
        self.dated(day).map_or_else(|| day.d.to_string(), |d| d.number.clone())
    }
    pub fn long_date(&self, day: Date) -> String {
        self.dated(day).map_or_else(|| i18n::long_date(day), |d| i18n::weekday_and_day(day.weekday(), &d.number, &d.month))
    }
    pub fn month_year(&self, day: Date) -> String {
        self.dated(day).map_or_else(|| i18n::month_year(day), |d| i18n::month_and_year(&d.title, &d.year))
    }
    /// The first day of the month a day is in, and how many days that has.
    pub fn month_of(&self, day: Date) -> (Date, i64) {
        calendars::month(day, |d| self.dated(d)?.number.parse().ok()).unwrap_or((Date::new(day.y, day.m, 1), day.month_len() as i64))
    }
    /// Today as the bar would show it.
    pub fn bar_date(&self, how: DateShows) -> String {
        let (day, d) = (self.today(), smooth_core::i18n::weekday_alone(self.today().weekday()));
        // Windows writes a date in the calendar of the region, which may be another one.
        let short = || self.dated(day).map_or_else(|| os::util::short_date(day), |d| d.digits.clone());
        match how {
            DateShows::Day => format!("{d} {}", self.day_number(day)),
            DateShows::Windows => short(),
            DateShows::Full => format!("{d} {}", short()),
            DateShows::Off => String::new(),
        }
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let key = self.profile(key).map_or(key, |p| if p.icon.is_empty() { &p.app } else { &p.icon });
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The picture for an app: the one chosen for it, or its own as long as that one is not there.
    pub fn app_icon(&self, id: &str) -> Option<Rc<Bitmap>> {
        self.cfg.bar.icons.get(id).and_then(|p| self.icon(p)).or_else(|| self.icon(id))
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        self.sender_of(&n.aumid, &n.app)
    }
    /// Is nothing to be said about it?
    pub fn mutes(&self, n: &os::notify::Note) -> bool {
        let muted = &self.cfg.alerts.muted;
        muted.contains(&n.aumid) || !muted.is_empty() && muted.contains(&self.sender(n))
    }
    pub fn sender_of(&self, id: &str, name: &str) -> String {
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).to_string()
    }
    /// The list of notifications: the newest of each sender with the others behind it. With one sender there is nothing
    /// to keep apart.
    pub fn note_rows(&self) -> Vec<NoteRow> {
        let from: Vec<_> = self.notes.iter().map(|n| format!("{}\n{}\n{}", self.sender(n), n.app, n.source.as_deref().unwrap_or(""))).collect();
        let groups = smooth_core::toast::groups(&from);
        let row = |i| NoteRow { i, behind: vec![], group: None, open: false };
        if groups.len() < 2 {
            return (0..from.len()).map(row).collect();
        }
        let mut out = vec![];
        for g in groups {
            let key = &from[g[0]];
            let open = self.unfolded.as_ref() == Some(key);
            let behind = g[1..].iter().map(|i| self.notes[*i].id).collect();
            out.push(NoteRow { behind, group: (g.len() > 1).then(|| key.clone()), open, ..row(g[0]) });
            if open {
                out.extend(g[1..].iter().map(|i| NoteRow { open, ..row(*i) }));
            }
        }
        out
    }
    /// Is `filed` what Windows made of `balloon`, a message that came with a tray icon? Another app with the same words
    /// is not meant; a sender that is no app has no name to borrow.
    pub fn same_message(&self, balloon: &os::notify::Note, filed: &os::notify::Note) -> bool {
        let from = self.sender(filed);
        (&balloon.title, &balloon.body) == (&filed.title, &filed.body) && (balloon.at - filed.at).abs() <= 5 && (from == self.sender(balloon) || self.app(&from).is_none())
    }
    /// The app a program is part of, or else the program itself.
    pub fn app_of(&self, exe: String) -> String {
        let apps: Vec<(&str, &str)> = self.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        smooth_core::tasks::match_app("", &exe, &apps).map_or(exe, |i| self.apps[i].id.clone())
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        if let Some(p) = self.profile(id) {
            return p.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// The profile of a browser that a button stands for, if it is one without a shortcut on the taskbar.
    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.get(id).or_else(|| self.cfg.bar.profiles.get(id))
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    pub fn start_pins(&self) -> StartPins {
        self.cfg.bar.start_pins.clone().unwrap_or_else(|| StartPins::from_bar(self.pins()))
    }
    pub fn start_folder(&self) -> Option<&smooth_core::start::Folder> {
        self.cfg.bar.start_pins.as_ref()?.folder(self.start_folder?)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let on = self.cfg.bar.apps_on;
        self.bars.len() > 1 && (on == AppsOn::Own || on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// Whether a window counts as being on a screen. Those on a screen without a bar are with the main one, or no bar had them.
    fn belongs(&self, w: &os::wins::Win, monitor: isize) -> bool {
        w.monitor == monitor || monitor == self.main && !self.bars.contains(&w.monitor)
    }
    /// The screens that can differ from each other. One alone follows the settings for all of them.
    pub fn choice(&self) -> &[Display] {
        if self.cfg.bar.all_screens && self.displays.len() > 1 {
            &self.displays
        } else {
            &[]
        }
    }
    pub fn only(&self) -> Option<&Display> {
        self.choice().iter().find(|d| Some(&d.key) == self.only.as_ref())
    }
    /// What the settings call a screen.
    pub fn key(&self, monitor: isize) -> &str {
        self.choice().iter().find(|d| d.monitor == monitor).map_or("", |d| &d.key)
    }
    /// When the bar leaves a screen. Beside another taskbar no space is kept for it, and it must not lie on anybody's title bar.
    pub fn hide_on(&self, monitor: isize) -> Hide {
        match self.cfg.bar.hide_on(self.key(monitor)) {
            Hide::Never if self.other.is_some() => Hide::Covered,
            h => h,
        }
    }
    /// The islands of a screen, from left to right.
    pub fn islands_on(&self, monitor: isize) -> impl Iterator<Item = Island> + '_ {
        let key = self.key(monitor);
        self.cfg.bar.islands().filter(move |i| self.cfg.bar.is_on(*i, key))
    }
    /// The keys that lead there, as long as there are any.
    pub fn keys_for(&self, d: Does) -> Option<String> {
        self.cfg.chords(d).first().map(|c| c.show(d.row(), os::keys::name))
    }
    /// Whether there is a status bar along the top. Another program that has the taskbar has the time as well.
    pub fn has_top(&self) -> bool {
        self.cfg.bar.status_bar && self.other.is_none()
    }
    /// Whether the time and the signs are only up there. The bar then has an island for them only while something goes on.
    pub fn date_above(&self) -> bool {
        self.has_top() && !self.cfg.status.date_in_bar
    }
    /// Whether that screen has one.
    pub fn top_on(&self, monitor: isize) -> bool {
        self.has_top() && (self.cfg.status.all_screens || monitor == self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let all = self.apps_on(monitor);
        if self.cfg.bar.several == Several::Apart {
            smooth_core::tasks::apart(all, &self.opened)
        } else {
            all
        }
    }
    /// The window that a button stands for, if each has its own.
    pub fn one(&self, t: &Task) -> Option<&os::wins::Win> {
        let w = t.windows.first().filter(|_| self.cfg.bar.several == Several::Apart)?;
        self.wins.iter().find(|x| x.hwnd == *w)
    }
    /// The picture on the bar that a window of an app has: that of the app, or one of its own.
    pub fn icon_of(&self, id: &str, window: isize) -> String {
        if self.cfg.bar.several == Several::Apart {
            format!("{id}#{window}")
        } else {
            id.to_string()
        }
    }
    /// The pinned tray icons, as they would be if the one on the pointer were let go now.
    pub fn tray_pins(&self) -> Vec<usize> {
        let mut bar = std::borrow::Cow::Borrowed(&self.cfg.bar);
        if let Some(d) = self.tray_drag.as_ref().filter(|d| d.to != TrayDrop::Keep) {
            d.pins(bar.to_mut());
        }
        let of = |key: &String| (0..self.tray.len()).filter(|i| self.tray[*i].available() && self.tray[*i].pin_key == *key).collect::<Vec<_>>();
        bar.tray_pins.iter().flat_map(of).collect()
    }
    /// The names of the graphics cards. Two of the same model cannot be told apart.
    pub fn cards(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self.stats.gpus.iter().map(|g| g.name.as_str()).collect();
        all.sort_unstable();
        all.dedup();
        all
    }
    /// All tray icons somebody wants to see, in their order for the panels.
    pub fn tray_icons(&self) -> Vec<usize> {
        let bar = &self.cfg.bar;
        let mut all: Vec<usize> = (0..self.tray.len()).filter(|i| self.tray[*i].available() && !bar.tray_hidden.contains(&self.tray[*i].pin_key)).collect();
        all.sort_by_key(|i| bar.tray_order.iter().position(|k| *k == self.tray[*i].pin_key).unwrap_or(usize::MAX));
        if let Some(TrayDrag { key, to: TrayDrop::Among(there), .. }) = &self.tray_drag {
            let at = |k: &String| all.iter().position(|i| self.tray[*i].pin_key == *k);
            if let (Some(from), Some(to)) = (at(key), at(there)) {
                smooth_core::layout::move_item(&mut all, from, to);
            }
        }
        all
    }
    /// The apps of one screen.
    pub fn apps_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && self.belongs(w, monitor)))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    /// Whether somebody who points at this app gets to see its windows.
    pub fn previewed(&self, id: &str, monitor: isize) -> bool {
        let n = self.windows_on(id, monitor).len();
        match self.cfg.bar.previews {
            Previews::Always => n > 0,
            Previews::Several => n > 1,
            Previews::Never => false,
        }
    }
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id) && !self.away.contains(&w.hwnd)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| self.belongs(w, monitor)).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// Of the small things that change the island of the date says only the last one.
    pub fn hush(&mut self) {
        (self.volume_until, self.light, self.hint, self.keyboard_until) = (None, None, None, None);
    }
    /// The music, if it is to be shown there.
    pub fn music(&self) -> Option<&os::media::Track> {
        self.track.as_ref().filter(|t| self.heard(t))
    }
    fn heard(&self, t: &os::media::Track) -> bool {
        self.cfg.pill.music && !self.cfg.pill.quiet.contains(&t.app)
    }
    /// The number of the line that is being sung.
    pub fn line(&self) -> Option<usize> {
        lyrics::line_at(self.lyrics.as_ref()?, self.music()?.now())
    }
    /// Is this a screen that tells about what is new?
    pub fn tells(&self, monitor: isize) -> bool {
        self.told_on.is_none_or(|m| m == monitor)
    }
    /// What the island of the date tells on that screen.
    pub fn live(&self, monitor: isize) -> Live {
        let now = Instant::now();
        if self.volume_until.is_some_and(|t| t > now) {
            Live::Volume
        } else if self.light.is_some_and(|l| l.1 > now) {
            Live::Light
        } else if self.keyboard_until.is_some_and(|t| t > now) && self.keyboard.layout().is_some() {
            Live::Keyboard
        } else if self.hint.as_ref().is_some_and(|h| h.until > now) {
            Live::Hint
        } else {
            self.live_below(monitor)
        }
    }
    /// What it tells when that moment is over.
    pub fn live_below(&self, monitor: isize) -> Live {
        let message = self.message().filter(|_| self.apart.is_none() && self.tells(monitor));
        if message == Some(Live::Call) {
            Live::Call
        } else if self.shot.is_some() {
            Live::Shot
        } else {
            message.unwrap_or_else(|| self.lasts(monitor))
        }
    }
    /// Somebody calls, or something has come. It has a piece of glass for itself, that of the date or one of its own.
    pub fn message(&self) -> Option<Live> {
        if self.phone.rings.is_some() {
            Some(Live::Call)
        } else {
            self.toast.is_some().then_some(Live::Toast)
        }
    }
    /// Whatever is new is seen at once, as whoever hears of it looks up. What it takes the place of has the rest of its time
    /// afterwards, unless it had its turn, and nothing takes the place of what somebody is busy with. News about the same
    /// thing takes the place of what was said about it.
    pub fn tell(&mut self, t: Toast) {
        self.toasts.retain(|o| !o.same(&t));
        let now = Instant::now();
        match self.toast.take().filter(|o| !o.same(&t)) {
            Some(o) if o.stay.held() => {
                self.toasts.push_front(t);
                self.toast = Some(o);
            }
            before => {
                if let Some(mut o) = before.filter(|o| !o.stay.had_turn(now)) {
                    o.stay.rest(now);
                    self.toasts.push_front(o);
                }
                self.toast = Some(t);
            }
        }
        self.toasts.truncate(notice::WAIT);
    }
    /// Enough has been said about that. Was there anything?
    pub fn told(&mut self, about: impl Fn(&Toast) -> bool) -> bool {
        self.toasts.retain(|t| !about(t));
        let gone = self.toast.take_if(|t| about(t)).is_some();
        if gone {
            self.toast = self.toasts.pop_front();
        }
        gone
    }
    /// What is being said, and what is going to be.
    pub fn telling(&self) -> impl Iterator<Item = &Toast> {
        self.toast.iter().chain(&self.toasts)
    }
    /// The same without what is told for a moment only.
    pub fn lasts(&self, monitor: isize) -> Live {
        let now = Instant::now();
        if self.tells(monitor) && self.code.as_ref().is_some_and(|c| c.until > now) {
            Live::Code
        } else if self.calling().is_empty() && self.music().is_some() && self.song_until.is_some_and(|t| t > now) {
            Live::Media
        } else {
            self.rests()
        }
    }
    /// What it tells when nothing has just happened. That can last for hours.
    pub fn rests(&self) -> Live {
        let now = Instant::now();
        if let Some(r) = self.desks.run.as_ref().filter(|r| !r.resume.over()) {
            Live::Desk(r.resume.back(), r.resume.len())
        } else if !self.calling().is_empty() {
            Live::Todo(self.calling().len())
        } else if self.timer.is_some() {
            Live::Timer
        } else if !self.downloads.going.is_empty() && self.downloads.fresh.is_some_and(|t| t > now) {
            Live::Downloads
        } else if self.music().is_some_and(|t| t.playing || self.reach.is_some_and(|k| k.hold)) {
            Live::Media
        } else if let Some((start, title)) = self.next_event() {
            Live::Next(start, title.into())
        } else if !self.downloads.going.is_empty() && !self.busy_agents().iter().any(|a| a.phase.waits()) {
            Live::Downloads
        } else if !self.busy_agents().is_empty() {
            Live::Agents
        } else if self.music().is_some() && self.gives_way().is_none_or(|t| t > now) {
            Live::Media
        } else {
            Live::Idle
        }
    }
    /// What it is time for.
    pub fn calling(&self) -> Vec<usize> {
        (0..self.todos.len()).filter(|i| self.cfg.home.todo && self.todos[*i].calls(self.now)).collect()
    }
    /// Between two songs Windows reports a pause, or nothing at all, for a moment. Whether that is worth waiting for: the
    /// bar would show something else in between. `open`: somebody is looking at the button, which must answer at once.
    pub fn between_songs(&self, next: Option<&os::media::Track>, open: bool) -> bool {
        let Some(now) = &self.track else { return false };
        let Some(next) = next else { return true };
        !open && now.playing && !next.playing && now.app == next.app && (self.next_event().is_some() || !self.busy_agents().is_empty())
    }
    /// How long to show what has become of the music, if that is news.
    pub fn song_news(&self, next: Option<&os::media::Track>) -> Option<Duration> {
        let (was, is) = (self.track.as_ref()?, next.filter(|t| self.cfg.home.new_songs && self.heard(t))?);
        if (&was.title, &was.artist, &was.app) != (&is.title, &is.artist, &is.app) {
            is.playing.then_some(Duration::from_millis(2500))
        } else {
            (was.playing != is.playing).then_some(Duration::from_millis(1500))
        }
    }
    /// When silent music makes room for what is there otherwise.
    pub fn gives_way(&self) -> Option<Instant> {
        self.silent.map(|t| t + SILENCE)
    }
    /// What an upright bar tells in full once, and then in short. `None`: nothing, or something that says so itself.
    pub fn news(&self) -> Option<String> {
        match self.rests() {
            Live::Desk(..) => Some("desk".into()),
            Live::Todo(_) => Some(format!("todo{:?}", self.calling())),
            Live::Timer => self.timer.as_ref().map(|t| format!("timer{}{}", t.focus, t.total)),
            Live::Downloads => self.downloads.going.first().map(|l| format!("file{}", l.name)),
            Live::Agents => self.busy_agents().first().map(|a| format!("{}{}", a.id, a.phase.waits())),
            Live::Next(start, title) => Some(format!("{start}{title}")),
            Live::Media => Some("music".into()),
            _ => None,
        }
    }
    /// What an upright bar tells next to it, as it has no room for words. What goes on for longer has been told when it was
    /// new, and is again while its sign on the bar is pointed at.
    pub fn beside(&self, monitor: isize) -> Option<Live> {
        let (what, now) = (self.live(monitor), Instant::now());
        let news = [self.told_until, self.song_until.filter(|_| what == Live::Media)].into_iter().flatten().any(|t| t > now);
        let more = what != self.rests() || news || self.reach.is_some_and(|k| k.monitor == monitor);
        (self.edge().upright() && what != Live::Idle && more).then_some(what)
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.app_by(Maker::T3)
    }
    /// The app agents of this kind belong to. One that is a command in a terminal has none.
    pub fn app_by(&self, by: Maker) -> Option<&os::apps::App> {
        by.apps().iter().find_map(|n| self.apps.iter().find(|a| a.name.starts_with(n)))
    }
    /// The window an agent works in, if it is known which processes run it: an app of its own, or the terminal.
    pub fn window(&self, a: &Agent) -> Option<&os::wins::Win> {
        a.within.iter().find_map(|p| self.wins.iter().find(|w| w.pid == *p))
    }
    /// The app that stands for an agent.
    pub fn program(&self, a: &Agent) -> Option<&os::apps::App> {
        self.app_by(a.by).or_else(|| self.app(self.owner.get(&self.window(a)?.hwnd)?))
    }
    /// The Claude app, if it is installed.
    pub fn claude_app(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.eq_ignore_ascii_case("Claude"))
    }
    pub fn claude_sent(&self, n: &os::notify::Note) -> bool {
        self.claude_app().map_or(n.app.eq_ignore_ascii_case("Claude"), |a| a.id == self.sender(n))
    }
    /// Sessions that want something, or have come to an end, and nobody has gone there yet.
    pub fn claude_calls(&self) -> Vec<&Job> {
        let new = |t: &&Job| t.phase.wanted(self.cfg.ai.tell) && !self.claude.seen.contains(&(t.id.clone(), t.since));
        self.claude.jobs.iter().flatten().filter(new).collect()
    }
    /// What there is to click on at Claude: how much of it waits for an answer, and how much is only news. The app does not say
    /// which of the two it is.
    pub fn claude_wants(&self) -> (usize, usize) {
        if self.cfg.ai.tell == Agents::Off {
            return (0, 0);
        }
        let calls = self.claude_calls();
        let waits = calls.iter().filter(|t| t.phase.waits()).count();
        let blinks = || self.claude_app().is_some_and(|a| self.attention.iter().any(|h| self.owner.get(h) == Some(&a.id)));
        let said = if self.claude.said.is_empty() { usize::from(blinks()) } else { self.claude.said.len() };
        (waits, calls.len() - waits + said)
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() {
            all().filter(|a| a.phase == Phase::Working && self.cfg.alerts.of(a.by) == Agents::All).collect()
        } else {
            waiting
        }
    }
    /// What an app wears on its icon: the picture of its first window that has one, or else its number.
    pub fn badge(&self, t: &Task) -> Option<Badge> {
        if !self.cfg.bar.badges {
            return None;
        }
        let number = |id: &str| self.numbers.get(&id.to_lowercase()).cloned();
        let of_window = || self.wins.iter().filter(|w| t.windows.contains(&w.hwnd)).find_map(|w| number(&w.aumid));
        let picture = t.windows.iter().find_map(|w| self.badges.get(w)).cloned();
        picture.map(Badge::Picture).or_else(|| number(&t.id).or_else(of_window).map(Badge::Number))
    }
    /// How far an app is with something; of several windows the one that will take longest.
    pub fn progress(&self, t: &Task) -> Option<os::tray::Progress> {
        t.windows.iter().filter_map(|w| self.progress.get(w)).filter(|_| self.cfg.bar.badges).min_by_key(|p| p.percent).copied()
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        let here = |a: &Agent| match a.within[..] {
            [] => !t.windows.is_empty() && self.app_by(a.by).is_some_and(|p| p.id == t.id),
            _ => self.window(a).is_some_and(|w| t.windows.contains(&w.hwnd)),
        };
        self.blinking.contains_key(&t.id) || t.windows.iter().any(|w| self.attention.contains(w)) || self.agents.iter().flatten().any(|a| a.phase.waits() && here(a))
    }
    /// Does any of those on the bar there, or one that only has an icon in the notification area?
    pub fn alerts(&self, monitor: isize) -> bool {
        !self.blinking.is_empty() || self.tasks_on(monitor).iter().any(|t| self.alert(t))
    }
    /// The minute turns. Returns when it did that last, so that whatever comes at a certain time is found once and only once. `now` says
    /// nothing about that: whatever shows a time sets it.
    pub fn next_minute(&mut self, now: i64) -> i64 {
        self.now = now;
        std::mem::replace(&mut self.minute, now)
    }
    /// What begins so soon that it is told now, for whoever wants that: when, what and where, and the address of a video call. `last`:
    /// when that was asked before.
    pub fn to_remind(&self, last: i64) -> Vec<(i64, &str, &str, Option<&String>)> {
        let before = self.cfg.home.remind_minutes * 60;
        if before == 0 {
            return vec![];
        }
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str(), e.place.as_str(), e.link.as_ref()));
        // Without a time they are kept at midnight. Those that come again are on other days too.
        let days = Date::of((last + before).max(self.now - 300)).days()..=Date::of(self.now + before).days();
        let own = self.own.iter().filter(|e| minutes(e.start) != 0);
        let own = own.flat_map(|e| days.clone().filter_map(|d| Some((e.on(Date::from_days(d))?, e.title.as_str(), "", None))));
        let mut all: Vec<_> = events.chain(own).filter(|e| smooth_core::date::soon(e.0, before, last, self.now)).collect();
        all.sort_by_key(|e| e.0);
        all
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight. Those that come again are on other days too.
        let days = [self.now - 300, self.now + 3600].map(Date::of);
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).flat_map(|e| days.into_iter().filter_map(|d| e.on(d)).map(|start| (start, e.title.as_str())));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// The address of the video call that starts then, once it is time to go there.
    pub fn call(&self, start: i64) -> Option<&String> {
        self.events.iter().filter(|e| e.start == start && start - self.now <= 600).find_map(|e| e.link.as_ref())
    }
    /// What there is on one day: events of the calendars, and what is written here: when that is, what it is called, and what it is.
    fn planned(&self, day: Date) -> (impl Iterator<Item = &Event>, impl Iterator<Item = (i64, &str, Mine)>) {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let events = self.events.iter().filter(move |e| e.start < b && e.end.max(e.start + 1) > a);
        let own = self.own.iter().enumerate().filter_map(move |(i, e)| Some((e.on(day)?, e.title.as_str(), Mine::Event(i))));
        let todo = self.cfg.home.todo;
        let due = move |t: &Todo| t.at().filter(|at| todo && Date::of(*at) == day).map(|at| if t.timed() { at } else { a });
        let todos = self.todos.iter().enumerate().filter_map(move |(i, t)| Some((due(t)?, t.text.as_str(), Mine::Todo(i))));
        (events, own.chain(todos))
    }
    /// What each of them is, for the dots under a day. There are no more than `most`.
    pub fn dots(&self, day: Date, most: usize) -> Vec<Option<Mine>> {
        let (events, own) = self.planned(day);
        events.map(|_| None).chain(own.map(|o| Some(o.2))).take(most).collect()
    }
    /// Events of one day, own ones and what is to be done included, in order.
    pub fn agenda(&self, day: Date) -> Vec<Entry> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let (events, own) = self.planned(day);
        let mut v: Vec<_> = events.map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None, e.link.clone())).collect();
        v.extend(own.map(|(at, title, of)| (at, at, title.to_string(), String::new(), Some(of), None)));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    /// The day so many leaves of the calendar further: months when a `whole` one is open, otherwise weeks.
    pub fn leaf(&self, n: i64, whole: bool) -> Date {
        if whole {
            calendars::further(self.day, n, |d| self.dated(d)?.number.parse().ok()).unwrap_or_else(|| self.day.add_months(n as i32))
        } else {
            self.day.add(n * 7)
        }
    }
    /// The one on show first: it may know about a tray icon.
    pub fn note(&self, id: u32) -> Option<&os::notify::Note> {
        self.toast.iter().map(|t| &t.note).chain(&self.notes).find(|n| n.id == id)
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use smooth_core::every::Every;
    use smooth_core::store::Bell;
    fn with(apps: Vec<os::apps::App>) -> State {
        let mut st = State::new(Config::default(), Default::default());
        st.apps = apps;
        st
    }
    #[test]
    fn movement_and_saving_follow_windows_unless_told_otherwise() {
        let mut st = with(vec![]);
        for windows in [true, false] {
            (st.look.animations, st.saver) = (windows, if windows { 2 } else { 0 });
            let mut now = |a, s| {
                (st.cfg.look.animations, st.cfg.look.saving) = (a, s);
                (st.moves(), st.saving())
            };
            assert_eq!(now(Animations::Windows, Saving::Windows), (windows, windows));
            assert_eq!(now(Animations::On, Saving::Always), (true, true));
            assert_eq!(now(Animations::Off, Saving::Never), (false, false));
        }
    }
    #[test]
    fn an_app_keeps_its_own_icon_until_the_chosen_one_is_there() {
        let mut st = with(vec![]);
        st.cfg.bar.icons.insert("app".into(), "chosen.png".into());
        let (own, chosen) = (Bitmap::new(1, 1, vec![0; 4]), Bitmap::new(1, 1, vec![255; 4]));
        st.icons.borrow_mut().insert("app".into(), Some(own.clone()));
        assert!(Rc::ptr_eq(&st.app_icon("app").unwrap(), &own));
        assert!(st.wanted.borrow().contains("chosen.png"));
        for (file, seen) in [(None, &own), (Some(chosen.clone()), &chosen)] {
            st.icons.borrow_mut().insert("chosen.png".into(), file);
            assert!(Rc::ptr_eq(&st.app_icon("app").unwrap(), seen));
        }
    }
    #[test]
    fn a_program_is_not_taken_for_an_app_without_one() {
        let app = |id: &str, target: &str| os::apps::App { id: id.into(), target: target.into(), ..Default::default() };
        let st = with(vec![app("Store!App", ""), app("Maker.Game", r"C:\Game\GameLauncher.exe")]);
        for (exe, id) in [("", ""), (r"C:\Game\Bin\Game.exe", "Maker.Game"), (r"C:\Other\o.exe", r"C:\Other\o.exe")] {
            assert_eq!(st.app_of(exe.into()), id);
        }
    }
    #[test]
    fn a_message_is_known_again_by_its_words_and_its_sender() {
        let mut st = with(["Mail", "Chat"].map(|id| os::apps::App { id: id.into(), name: id.into(), ..Default::default() }).into());
        let note = |id, aumid: &str, body: &str, at| os::notify::Note {
            id,
            app: String::new(),
            aumid: aumid.into(),
            title: "Hi".into(),
            body: body.into(),
            at,
            face: None,
            click: None,
            source: None,
            asks: false,
            tray: None,
        };
        let balloon = note(0, "Mail", "there", 100);
        let filed = [note(1, "Mail", "there", 101), note(2, "Some.Program", "there", 100), note(3, "Chat", "there", 100), note(4, "Mail", "you", 100), note(5, "Mail", "there", 90)];
        assert_eq!(filed.map(|n| st.same_message(&balloon, &n)), [true, true, false, false, false]);
        // An app is quiet with all of its senders, and one that is in no list goes by its own name.
        st.cfg.alerts.muted = vec!["Mail".into(), "Some.Program".into()];
        assert_eq!(["Mail", "Mail.Work", "Some.Program", "Chat"].map(|a| st.mutes(&note(1, a, "", 0))), [true, true, true, false]);
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), Default::default());
        (st.main, st.bars) = (1, vec![1, 2]);
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // Nor may a window on a screen without a bar go missing.
        st.wins.push(os::wins::Win { hwnd: 13, title: "x".into(), aumid: "c".into(), exe: String::new(), pid: 1, minimized: false, monitor: 3 });
        st.owner.insert(13, "c".into());
        st.tasks.push(task("c", &[13], false));
        assert_eq!((shown(&st, 1), shown(&st, 2), windows(&st, "c", 1)), ("pin0 a1 b1 c1".into(), "a1".into(), vec![13]));
        // With a single bar nothing is left out.
        st.bars = vec![1];
        assert_eq!(shown(&st, 1), "pin0 a2 b1 c1");
        st.cfg.bar.several = Several::Apart;
        st.opened = vec![11, 10];
        assert_eq!(shown(&st, 1), "pin0 a1 a1 b1 c1");
        assert_eq!(st.tasks_on(1).iter().filter_map(|t| st.one(t)).map(|w| w.hwnd).collect::<Vec<_>>(), [11, 10, 12, 13]);
    }
    #[test]
    fn screens_are_told_apart() {
        let m = |id, n: u8, x| os::util::Monitor { id, name: format!(r"\\.\DISPLAY{n}"), x, y: 0, w: 1920, h: 1080, scale: 1.0, primary: id == 1 };
        let all = [m(1, 1, 0), m(2, 2, -1920), m(3, 3, 1920), m(4, 4, 3840), m(5, 5, 5760)];
        let name = |n: u8, path: &str, label: &str| (format!(r"\\.\DISPLAY{n}"), os::util::MonitorName { path: path.into(), label: label.into() });
        let names = HashMap::from([name(1, "p1", "Desk"), name(2, "p2", "Desk"), name(3, "p3", ""), name(4, "twin", "Glasses"), name(5, "twin", "Remote")]);
        let v = Display::list(&all, &names);
        assert_eq!(v.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Desk (2)", "Desk (1)", "Screen 3", "Glasses", "Remote"]);
        assert_eq!(v.iter().map(|d| d.key.as_str()).collect::<Vec<_>>(), ["p1", "p2", "p3", r"\\.\DISPLAY4", r"\\.\DISPLAY5"]);
    }
    #[test]
    fn what_is_said_of_one_screen_counts_beside_others() {
        let mut st = State::new(Config::default(), Default::default());
        let display = |monitor, key: &str| Display { monitor, key: key.into(), name: key.into() };
        st.displays = vec![display(1, "desk"), display(2, "tv")];
        st.cfg.bar.on_screen("tv", |s| (s.hide, s.without) = (Some(Hide::Always), vec![Island::Status]));
        st.only = Some("tv".into());
        assert_eq!((st.hide_on(1), st.hide_on(2), st.only().map(|d| d.monitor)), (Hide::Never, Hide::Always, Some(2)));
        assert_eq!((st.islands_on(1).count(), st.islands_on(2).count()), (7, 6));
        // Alone, a screen without a clock would be the only one there is.
        st.displays.remove(0);
        assert_eq!((st.hide_on(2), st.islands_on(2).count(), st.only()), (Hide::Never, 7, None));
    }
    #[test]
    fn the_calendar_turns_by_what_it_shows() {
        let mut st = State::new(Config::default(), Default::default());
        st.day = Date::new(2026, 1, 31);
        assert_eq!(st.leaf(-1, false), Date::new(2026, 1, 24));
        assert_eq!([st.leaf(1, true), st.leaf(-2, true)], [Date::new(2026, 2, 28), Date::new(2025, 11, 30)]);
        assert_eq!(st.month_of(st.day), (Date::new(2026, 1, 1), 31));
        // The months of Iran begin between ours: this is 31 Ordibehesht, and Mehr has only 30 days.
        st.cfg.general.calendar = Calendar::Persian;
        st.day = Date::new(2026, 5, 21);
        assert_eq!((st.month_of(st.day), st.day_number(st.day).as_str()), ((Date::new(2026, 4, 21), 31), "31"));
        assert_eq!([st.leaf(1, true), st.leaf(5, true), st.leaf(1, false)], [Date::new(2026, 6, 21), Date::new(2026, 10, 22), Date::new(2026, 5, 28)]);
        // The same one twice says nothing.
        st.cfg.general.second_calendar = Calendar::Persian;
        assert_eq!(st.second(st.day), None);
    }
    #[test]
    fn a_stale_notification_click_cannot_open_a_different_toast() {
        let mut st = State::new(Config::default(), Default::default());
        let note =
            |id| os::notify::Note { id, app: String::new(), aumid: String::new(), title: String::new(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        st.notes.push(note(1));
        st.toast = Some(Toast { note: note(2), ..said("", To::Sender) });
        assert_eq!(st.note(1), Some(&note(1)));
        assert_eq!(st.note(2), Some(&note(2)));
        st.notes.clear();
        assert_eq!(st.note(1), None);
    }
    #[test]
    fn news_is_told_on_one_screen_or_on_all() {
        let mut st = State::new(Config::default(), Default::default());
        let until = Instant::now() + Duration::from_secs(60);
        st.code = Some(Code { digits: "482913".into(), from: "Bank".into(), copied: false, until });
        assert_eq!([st.live(1), st.live(2)], [Live::Code, Live::Code]);
        st.told_on = Some(2);
        assert_eq!([st.live(1), st.live(2)], [Live::Idle, Live::Code]);
        // The volume belongs to whoever turns it, wherever they look.
        st.volume_until = Some(until);
        assert_eq!([st.live(1), st.live(2)], [Live::Volume, Live::Volume]);
    }
    /// Once a second, and neither before nor long after it says something else.
    #[test]
    fn a_timer_is_looked_at_when_it_shows_another_second() {
        for (total, ms) in [0, 90].into_iter().flat_map(|t| (3..5000).step_by(7).map(move |ms| (t, ms))).filter(|t| t.1 % 1000 != 0) {
            let at = |ms: u64| Timer { paused: Some(Duration::from_millis(ms)), total, ..Timer::new(90, false) };
            let after = |wait: u64| at(if total == 0 { ms + wait } else { ms.saturating_sub(wait) }).shown().0;
            let turns = at(ms).turns();
            assert_eq!(after(0), after(turns.saturating_sub(3)), "{total}: {ms} ms, looked at after {turns}");
            assert_ne!(after(0), after(turns), "{total}: {ms} ms, looked at after {turns}");
        }
    }
    #[test]
    fn a_stopwatch_counts_up_and_never_ends() {
        let mut t = Timer::up(Duration::from_secs(75));
        assert_eq!((t.shown().0.as_str(), t.over()), ("1:15", false));
        t.paused = Some(Duration::from_secs(90));
        t.go_on();
        assert_eq!((t.shown().0.as_str(), t.paused), ("1:30", None));
        assert!(Timer { ends: Instant::now(), ..Timer::new(60, false) }.over());
    }
    pub fn track(app: &str, playing: bool) -> os::media::Track {
        let (title, artist) = ("Northern Lights".into(), "The Quiet Hours".into());
        os::media::Track {
            app: app.into(),
            title,
            artist,
            cover: None,
            playing,
            position: 0.0,
            duration: 200.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            source: Some(0),
            sources: 1,
        }
    }
    #[test]
    fn an_upright_bar_tells_beside_it_what_is_new() {
        let mut st = State::new(Config::default(), Default::default());
        st.track = Some(track("player", true));
        let soon = Some(Instant::now() + Duration::from_secs(60));
        st.volume_until = soon;
        assert_eq!(st.beside(1), None, "the others have room for it");
        for edge in [Edge::Left, Edge::Right] {
            (st.cfg.bar.edge, st.volume_until) = (edge, soon);
            assert_eq!([st.beside(1), st.beside(2)], [Some(Live::Volume), Some(Live::Volume)]);
            st.volume_until = None;
            assert_eq!(st.beside(1), None, "music can go on for hours");
            st.told_until = soon;
            assert_eq!(st.beside(1), Some(Live::Media));
            (st.told_until, st.reach) = (None, Some(Reach { monitor: 2, width: 200.0, hold: false }));
            assert_eq!([st.beside(1), st.beside(2)], [None, Some(Live::Media)], "where it is pointed at");
            st.reach = None;
        }
        let playing = st.news();
        assert!(playing.is_some());
        st.track = None;
        assert_eq!((st.news(), st.beside(1)), (None, None));
        assert_ne!(playing, st.news());
    }
    #[test]
    fn the_song_stays_until_the_next_one() {
        let mut st = State::new(Config::default(), Default::default());
        assert!(!st.between_songs(None, false));
        st.track = Some(track("a", true));
        let (paused, other) = (track("a", false), track("b", false));
        assert!(st.between_songs(None, false) && !st.between_songs(Some(&track("a", true)), false));
        assert!(!st.between_songs(Some(&paused), false), "the song stays there anyway");
        st.now = Date::new(2026, 12, 24).at(14 * 60 + 30);
        st.own = vec![OwnEvent { title: "Dentist".into(), start: st.now + 600, every: None }];
        assert!(st.between_songs(Some(&paused), false));
        assert!(!st.between_songs(Some(&paused), true) && !st.between_songs(Some(&other), false));
    }
    #[test]
    fn a_new_song_is_shown_for_a_moment_if_that_is_wanted() {
        let mut st = State::new(Config::default(), Default::default());
        let song = |title: &str, playing| os::media::Track { title: title.into(), ..track("a", playing) };
        let (a, b) = (song("One", true), song("Two", true));
        assert!(st.song_news(Some(&a)).is_none(), "it was already playing when we began");
        st.track = Some(a.clone());
        assert!(st.song_news(Some(&b)).is_none(), "nobody asked for it");
        st.cfg.home.new_songs = true;
        assert!(st.song_news(Some(&b)).is_some() && st.song_news(Some(&song("One", false))).is_some());
        assert!(st.song_news(Some(&a)).is_none() && st.song_news(None).is_none());
        st.cfg.pill.quiet = vec!["a".into()];
        assert!(st.song_news(Some(&b)).is_none(), "this player is left out");
        st.cfg.pill.quiet.clear();
        st.timer = Some(Timer { ends: Instant::now(), total: 60, paused: None, focus: false });
        assert!(st.live(0) == Live::Timer);
        st.song_until = Some(Instant::now() + Duration::from_secs(9));
        assert!(st.live(0) == Live::Media);
    }
    #[test]
    fn music_that_is_left_out_is_not_told() {
        let mut st = State::new(Config::default(), Default::default());
        st.track = Some(track("video", true));
        assert_eq!(st.live(0), Live::Media);
        st.cfg.pill.quiet = vec!["video".into()];
        assert_eq!(st.live(0), Live::Idle);
        st.track = Some(track("songs", false));
        assert_eq!(st.live(0), Live::Media);
        st.cfg.pill.music = false;
        assert_eq!(st.live(0), Live::Idle);
    }
    #[test]
    fn music_that_was_paused_on_the_bar_stays_there() {
        let mut st = State::new(Config::default(), Default::default());
        st.track = Some(track("player", false));
        st.events = vec![Event { title: "Dentist".into(), place: String::new(), start: st.now + 600, end: st.now + 1200, all_day: false, link: None }];
        assert!(matches!(st.live(0), Live::Next(..)));
        st.reach = Some(Reach { monitor: 1, width: 200.0, hold: true });
        assert_eq!(st.live(0), Live::Media);
        st.track = None;
        assert!(matches!(st.live(0), Live::Next(..)));
    }
    #[test]
    fn silent_music_gives_way() {
        let mut st = State::new(Config::default(), Default::default());
        st.track = Some(track("player", false));
        let ago = |s| Instant::now().checked_sub(Duration::from_secs(s));
        st.silent = ago(20);
        assert_eq!(st.live(0), Live::Media);
        st.silent = ago(400);
        assert_eq!(st.live(0), Live::Idle);
        st.reach = Some(Reach { monitor: 0, width: 200.0, hold: true });
        assert_eq!(st.live(0), Live::Media, "it was paused there, so it can go on there");
    }
    #[test]
    fn previews_can_be_kept_for_apps_with_several_windows() {
        let mut st = with(vec![]);
        for (hwnd, app) in [(1, "one"), (2, "two"), (3, "two")] {
            st.owner.insert(hwnd, app.into());
            st.wins.push(os::wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 1 });
        }
        let mut shown = |p| {
            st.cfg.bar.previews = p;
            ["none", "one", "two"].map(|id| st.previewed(id, 1))
        };
        assert_eq!(shown(Previews::Always), [false, true, true]);
        assert_eq!(shown(Previews::Several), [false, false, true]);
        assert_eq!(shown(Previews::Never), [false; 3]);
    }
    #[test]
    fn an_app_wears_the_badge_of_one_of_its_windows() {
        let mut st = with(vec![]);
        let task = |id: &str, windows: &[isize]| Task { id: id.into(), windows: windows.to_vec(), pinned: true };
        let b = Bitmap::new(1, 1, vec![255; 4]);
        st.badges.insert(11, b.clone());
        assert!(st.badge(&task("a", &[10, 11])) == Some(Badge::Picture(b)));
        assert!(st.badge(&task("a", &[10])).is_none() && st.badge(&task("a", &[])).is_none());
        // An app from the Store has a number instead, also without a window.
        st.numbers.insert("shop.chat_x!app".into(), "3".into());
        assert!(st.badge(&task("Shop.Chat_x!App", &[])) == Some(Badge::Number("3".into())));
        st.cfg.bar.badges = false;
        assert!(st.badge(&task("Shop.Chat_x!App", &[])).is_none() && st.badge(&task("a", &[11])).is_none(), "switched off");
    }
    #[test]
    fn an_app_shows_the_work_that_will_take_longest() {
        let mut st = with(vec![]);
        let at = |percent| os::tray::Progress { percent, pace: os::tray::Pace::Going };
        st.progress = [(2, at(98)), (3, at(12)), (9, at(5))].into();
        let mut of = |windows: &[isize], on| {
            st.cfg.bar.badges = on;
            st.progress(&Task { id: "a".into(), windows: windows.to_vec(), pinned: false }).map(|p| p.percent)
        };
        assert_eq!((of(&[1, 2, 3], true), of(&[1, 2], true), of(&[1], true), of(&[2], false)), (Some(12), Some(98), None, None));
    }
    #[test]
    fn a_pinned_profile_is_known_without_a_window() {
        let mut st = State::new(Config::default(), Default::default());
        let p = |name: &str, icon: &str| Profile { app: "B".into(), name: name.into(), icon: icon.into(), command: "b.exe".into() };
        st.cfg.bar.profiles.insert("B.2".into(), p("Work", r"C:\2.ico"));
        assert_eq!(st.app_name("B.2"), "Work");
        assert!(st.icon("B.2").is_none() && st.wanted.borrow().contains(r"C:\2.ico"), "its own picture is asked for");
        // An open window knows better.
        st.profiles.insert("B.2".into(), p("Renamed", ""));
        assert_eq!(st.app_name("B.2"), "Renamed");
        assert!(st.icon("B.2").is_none() && st.wanted.borrow().contains("B"));
    }
    fn said(title: &str, to: To) -> Toast {
        let note = os::notify::Note { id: 0, app: "x".into(), aumid: String::new(), title: title.into(), body: String::new(), at: 0, ..Default::default() };
        Toast { note, stay: Stay::new(Duration::from_secs(6)), to }
    }
    #[test]
    fn nothing_that_is_said_covers_something_else() {
        let mut st = State::new(Config::default(), Default::default());
        let all = |st: &State| st.telling().map(|t| t.note.title.clone()).collect::<Vec<_>>().join(" ");
        st.tell(said("a", To::Sender));
        st.tell(said("b", To::Phone("p".into(), Some("1".into()))));
        st.tell(said("c", To::Phone("p".into(), Some("2".into()))));
        st.tell(said("d", To::Thread("1".into())));
        st.tell(said("e", To::Thread("2".into())));
        assert_eq!((all(&st).as_str(), st.toast.as_ref().unwrap().note.title.as_str()), ("e d c b a", "e"));
        // What is said again is not said twice, and two files that have come are one message.
        st.tell(said("a", To::Sender));
        st.tell(said("d2", To::Thread("1".into())));
        assert_eq!(all(&st), "d2 a e c b");
        let mut st = State::new(Config::default(), Default::default());
        st.tell(said("one", To::Downloads(vec!["1".into()])));
        st.tell(said("x", To::Sender));
        st.tell(said("two", To::Downloads(vec!["2".into(), "1".into()])));
        assert_eq!(all(&st), "two x");
        // Whatever has been seen elsewhere leaves, waiting or not, and the next one is up.
        st.tell(said("y", To::Desk));
        assert!(!st.told(|t| matches!(t.to, To::Downloads(_))) && st.told(|t| t.to == To::Desk));
        assert_eq!((all(&st).as_str(), st.message()), ("x", Some(Live::Toast)));
        assert!(st.told(|_| true) && st.message().is_none());
        // So much is new that nobody would wait for all of it.
        for i in 0..20 {
            st.tell(said(&i.to_string(), To::Sender));
        }
        assert_eq!(all(&st), "19 18 17 16 15 14");
    }
    #[test]
    fn what_is_new_is_seen_at_once() {
        let mut st = State::new(Config::default(), Default::default());
        let up = |st: &State| st.toast.as_ref().map(|t| t.note.title.clone()).unwrap_or_default();
        let ago = |s| Instant::now() - Duration::from_secs(s);
        let mut a = said("a", To::Sender);
        a.stay.mind(false, true, Duration::ZERO, ago(1));
        st.tell(a);
        st.tell(said("b", To::Sender));
        assert_eq!((up(&st).as_str(), st.toasts.len()), ("b", 1), "nobody waits for the turn of another");
        // It had one second, and the other five are still there.
        let left = st.toasts[0].stay.left(Instant::now() + Duration::from_secs(60), false).as_secs_f32();
        assert!((4.8..5.1).contains(&left), "{left}");
        // Whatever has been there for a while does not come back.
        st.toast.as_mut().unwrap().stay.mind(false, true, Duration::ZERO, ago(5));
        st.tell(said("c", To::Sender));
        assert_eq!((up(&st).as_str(), st.toasts.len()), ("c", 1));
        // The pointer is on it: it stays, and the new one is next.
        st.toast.as_mut().unwrap().stay.mind(true, true, Duration::ZERO, Instant::now());
        st.tell(said("d", To::Sender));
        assert_eq!((up(&st).as_str(), st.toasts[0].note.title.as_str()), ("c", "d"));
    }
    #[test]
    fn a_screenshot_is_not_covered_by_a_message() {
        let mut st = State::new(Config::default(), Default::default());
        st.shot = Some(Shot { id: 1, at: Instant::now(), stay: Stay::new(Duration::from_secs(12)), away: false });
        for to in [To::Sender, To::Desk, To::Mail(vec![])] {
            st.tell(said("x", to));
            assert_eq!(st.live(0), Live::Shot);
        }
        st.shot = None;
        assert_eq!(st.live(0), Live::Toast);
    }
    #[test]
    fn the_status_bar_can_have_any_glass() {
        let mut st = State::new(Config::default(), Default::default());
        st.look.transparency = true;
        st.mix(true, hue::ROSE);
        st.cfg.look.glass = Glass::Clear;
        st.cfg.status.glass = Glass::Solid;
        assert_eq!((st.glass_kind(false), st.glass_kind(true)), (Glass::Clear, Glass::Clear), "that of the bar, unless it is to have its own");
        st.cfg.status.own_glass = true;
        assert_eq!((st.glass_kind(false), st.glass_kind(true)), (Glass::Clear, Glass::Solid));
        // Nothing at all but the signs, which are still to be read.
        (st.cfg.status.glass, st.cfg.status.tint) = (Glass::Clear, 0.0);
        let p = st.top_glass();
        assert!(p.tint.0.a == 0.0 && p.tint.1.a == 0.0 && p.rim.0.a == 0.0 && p.halo.a > 0.5);
        (st.cfg.status.glass, st.cfg.status.tint, st.cfg.status.glass_colour) = (Glass::Live, 1.0, "#2c1d4a".into());
        let p = st.top_glass();
        assert!(p.tint.0.a == 1.0 && p.tint.0.b > p.tint.0.g * 1.2 && p.halo.a == 0.0 && p.rim.0.a > 0.1);
        st.look.transparency = false;
        assert_eq!((st.glass_kind(false), st.glass_kind(true)), (Glass::Solid, Glass::Solid));
    }
    /// However much is to shine through: in front of any page there is a panel, and what is on it can be read without a shadow.
    #[test]
    fn a_see_through_panel_is_always_there() {
        let mut st = State::new(Config::default(), Default::default());
        st.cfg.look.glass = Glass::Clear;
        let glasses = ["", "#142a49", "#2c1d4a", "#0c3130", "#46182c", "#38270f", Look::ACCENT];
        for (dark, colour, panels) in [true, false].into_iter().flat_map(|d| glasses.map(|g| (d, g))).flat_map(|(d, g)| [0.0, 0.05, 0.5, 0.8].map(|p| (d, g, p))) {
            (st.cfg.look.panels, st.cfg.look.glass_colour) = (panels, colour.into());
            st.mix(dark, hue::ROSE);
            let p = st.glass(hue::SKY, false);
            assert_eq!(p.halo.a, 0.0);
            let on = |below: Color, c: Color| below.mix(c.alpha(1.0), c.a);
            for page in [Color::WHITE, Color::WHITE.mix(hue::SUN, 0.55), Color::BLACK] {
                for bare in [p.tint.0, p.tint.1].map(|t| on(page, t)) {
                    let card = on(bare, p.card);
                    for (name, ink, least) in [("text", p.text, 4.5), ("dim", p.dim, 4.0), ("faint", p.faint, 3.5), ("a switch", p.accent, 3.0)] {
                        let c = on(card, ink).contrast(card);
                        assert!(c >= least, "{name}: {c}, dark: {dark}, glass {colour}, {panels}, in front of {}", page.hex());
                    }
                }
            }
        }
        // The same choice is still there for glass that blurs.
        st.cfg.look.panels = 0.05;
        assert_eq!((st.cfg.look.deep(), Look { glass: Glass::Live, ..st.cfg.look.clone() }.deep()), (Look::CLEAR_LEAST, 0.05));
    }
    /// In front of a white page and of a black one, on dark islands and on light ones.
    #[test]
    fn what_is_on_an_island_can_be_read() {
        let mut st = State::new(Config::default(), Default::default());
        for (dark, isles) in [true, false].into_iter().flat_map(|d| [0.6, 0.8, 1.0].map(|t| (d, t))) {
            st.mix(dark, hue::ROSE);
            st.cfg.status.isles_tint = isles;
            let p = st.isles_glass();
            for page in [Color::WHITE, Color::BLACK] {
                let on = |below: Color, c: Color| below.mix(c.alpha(1.0), c.a);
                let isle = on(on(page, p.tint.0), p.card);
                let light = |c: Color| 0.2126 * c.r.powf(2.2) + 0.7152 * c.g.powf(2.2) + 0.0722 * c.b.powf(2.2);
                let (a, b) = (light(isle), light(on(isle, p.text)));
                let apart = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(apart > 4.5, "{apart} at {isles}, dark: {dark}, in front of {page:?}");
            }
        }
        st.cfg.status.isles_tint = 0.0;
        let p = st.isles_glass();
        assert_eq!((p.tint.0.a, p.card.a, p.line.a), (0.0, 0.0, 0.0), "nothing is nothing");
    }
    #[test]
    fn beside_another_program_the_bar_keeps_out_of_the_way() {
        let mut st = State::new(Config::default(), Default::default());
        assert_eq!((st.edge(), st.hide_on(0)), (Edge::Bottom, Hide::Never));
        st.other = Some(Other { name: "Refract", gone: false });
        assert_eq!((st.edge(), st.hide_on(0)), (Edge::Top, Hide::Covered));
        (st.cfg.bar.beside, st.cfg.bar.hide) = (Edge::Bottom, Hide::Always);
        assert_eq!((st.edge(), st.hide_on(0)), (Edge::Bottom, Hide::Always), "what was chosen counts");
    }
    #[test]
    fn pointers_follow_the_colours() {
        let mut st = State::new(Config::default(), Default::default());
        st.mix(true, hue::ROSE);
        assert_eq!(st.ink(), None, "nobody has asked for them");
        st.cfg.look.pointers = Pointers::Bright;
        assert_eq!(st.ink(), Some(Ink::bright(hue::SKY).sized(0.84)), "without one for everything");
        st.cfg.look.accent.clear();
        st.mix(true, hue::ROSE);
        assert_eq!(st.ink(), Some(Ink::bright(hue::ROSE).sized(0.84)));
        // Glass in a bright colour still makes dark pointers, and the same ones in a light theme.
        (st.cfg.look.pointers, st.cfg.look.glass_colour) = (Pointers::Dark, Look::ACCENT.into());
        st.mix(true, hue::SUN);
        let dark = st.ink().unwrap();
        assert!(dark.top.contrast(Color::WHITE) > 7.0 && dark.top.a == 1.0, "{dark:?}");
        st.mix(false, hue::SUN);
        assert_eq!(st.ink(), Some(dark));
        let size = |s| {
            st.cfg.look.pointer_size = s;
            st.ink().unwrap().size
        };
        assert!([PointerSize::Small, PointerSize::Normal, PointerSize::Large].map(size).is_sorted_by(|a, b| a < b));
        st.cfg.look.pointers = Pointers::Plain;
        assert_eq!(st.ink(), None, "Windows draws its own");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), Default::default());
        let d = Date::new(2026, 12, 24);
        assert!(st.dots(d, 3).is_empty());
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true, link: None }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
        st.own = (0..5).map(|h| OwnEvent { title: "x".into(), start: d.at(h * 60), every: None }).collect();
        assert_eq!([(d, 3), (d, 9), (d.add(1), 3), (d.add(2), 3)].map(|(d, most)| st.dots(d, most).len()), [3, 6, 1, 0]);
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), Default::default());
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start, every: None };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.live(0), Live::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false, link: None }];
        assert_eq!(st.live(0), Live::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
        // What is on every day is on this one, and at half past eleven the one after midnight is next.
        let daily = |start| OwnEvent { every: Some(Every::new(1, Unit::Day, 0, d.add(-20))), ..own("Walk", start) };
        st.own = vec![daily(d.add(-20).at(23 * 60 + 40))];
        assert_eq!(st.next_event(), Some((d.at(23 * 60 + 40), "Walk")));
        st.own = vec![daily(d.add(-20).at(15))];
        assert_eq!(st.next_event(), Some((d.add(1).at(15), "Walk")));
    }
    /// Whatever else sets the time in between, when several begin at once, when one comes every week, and when the computer slept for a
    /// while: each event is told about once, at the minute for which somebody wants that.
    #[test]
    fn everything_that_begins_is_told_about_once() {
        let mut dice = 5u32;
        let mut roll = |n: i64| {
            dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (dice >> 16) as i64 % n
        };
        let (mut all, mut at_once) = (0, 0);
        for _ in 0..150 {
            let mut st = State::new(Config::default(), Default::default());
            let d = Date::new(2026, 10, 20).add(roll(60));
            st.cfg.home.remind_minutes = [0, 5, 10, 60, 1440][roll(5) as usize];
            let before = st.cfg.home.remind_minutes * 60;
            let times = [d.at(1 + roll(1439)), d.add(1).at(1 + roll(1439)), d.add(1).at(30), d.add(2).at(9 * 60)];
            st.events = (0..roll(6)).map(|n| Event { title: format!("e{n}"), place: String::new(), start: times[roll(4) as usize], end: 0, all_day: roll(6) == 0, link: None }).collect();
            for n in 0..roll(6) {
                let first = times[roll(4) as usize] - roll(3) * 7 * smooth_core::date::DAY;
                let every = (roll(2) == 0).then(|| Every::new(1 + roll(2) as u16, [Unit::Day, Unit::Week][roll(2) as usize], 0, Date::of(first)));
                // Without a time it is kept at midnight, and nobody is told.
                let start = if roll(6) == 0 { Date::of(first).at(0) } else { first };
                st.own.push(OwnEvent { title: format!("o{n}"), start, every });
            }
            let begin = d.at(roll(1440));
            st.next_minute(begin);
            let (mut now, mut turns, mut told) = (begin, vec![], vec![]);
            while now < begin + 2 * smooth_core::date::DAY {
                now += if roll(200) == 0 { 60 * (1 + roll(600)) } else { 60 };
                match roll(3) {
                    // A clock with seconds, right before the minute turns, or a panel that opens some time.
                    0 => st.now = now,
                    1 => st.now = now - roll(60),
                    _ => {}
                }
                let last = st.next_minute(now);
                turns.push(now);
                let due = st.to_remind(last);
                assert!(due.is_sorted_by_key(|e| e.0));
                at_once += (due.len() > 1) as u32;
                told.extend(due.into_iter().map(|e| (now, e.0, e.1.to_string())));
            }
            let days = || (-1..5).map(|n| d.add(n));
            let own = st.own.iter().filter(|e| minutes(e.start) != 0).flat_map(|e| days().filter_map(|d| Some((e.on(d)?, e.title.clone()))));
            let starts = st.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.clone())).chain(own);
            let due = |start: i64| turns.iter().copied().find(|t| *t >= start - before).filter(|t| before > 0 && start - before > begin && start > *t - 300);
            let mut wanted: Vec<_> = starts.filter_map(|(start, title)| Some((due(start)?, start, title))).collect();
            wanted.sort();
            told.sort();
            assert_eq!(told, wanted, "{} minutes before, from {begin}", before / 60);
            all += told.len();
        }
        assert!(all > 200 && at_once > 20, "{all} in all, {at_once} times several at once");
    }
    #[test]
    fn files_on_their_way_make_room_for_the_music() {
        let mut st = State::new(Config::default(), Default::default());
        let song = |playing| Some(os::media::Track { title: "Slow Water".into(), ..track("player", playing) });
        st.track = song(true);
        st.downloads.fresh = Some(Instant::now() + Duration::from_secs(60));
        assert_eq!(st.live(0), Live::Media, "there are none yet");
        st.downloads.going = vec![Load { name: "film.mp4".into(), ..Default::default() }];
        assert_eq!(st.live(0), Live::Downloads);
        // After its first seconds it is a small ring next to what is playing.
        st.downloads.fresh = None;
        assert_eq!(st.live(0), Live::Media);
        st.track = song(false);
        assert_eq!(st.live(0), Live::Downloads);
        let agent = |phase| Agent { id: "a".into(), title: "a".into(), project: String::new(), run: String::new(), phase, by: Maker::T3, within: vec![] };
        st.agents = Some(vec![agent(Phase::Working)]);
        assert_eq!(st.live(0), Live::Downloads);
        st.agents = Some(vec![agent(Phase::Question)]);
        assert_eq!(st.live(0), Live::Agents, "somebody waits for an answer");
        st.downloads.going.clear();
        st.agents = None;
        assert_eq!(st.live(0), Live::Media);
    }
    #[test]
    fn the_pill_stays_with_what_nobody_has_answered() {
        let mut st = State::new(Config::default(), Default::default());
        let d = Date::new(2026, 12, 24);
        let todo = |text: &str, day, minutes| Todo { text: text.into(), done: false, day, bell: Some(Bell { minutes, ..Default::default() }) };
        st.todos = vec![todo("Rent", d, Some(540)), todo("Bins", d, Some(541)), todo("Taxes", d.add(1), None), Todo { bell: None, ..todo("Milk", d, None) }];
        st.now = d.at(539);
        assert_eq!((st.live(0), st.calling()), (Live::Idle, vec![]));
        st.now = d.at(541);
        assert_eq!((st.live(0), st.calling()), (Live::Todo(2), vec![0, 1]));
        st.todos[0].done = true;
        st.todos[1].put_off(d.at(551));
        assert_eq!(st.live(0), Live::Idle);
        st.now = d.at(551);
        assert_eq!(st.calling(), [1]);
        // They are in the agenda of their day.
        let on = |st: &State, d| st.agenda(d).into_iter().map(|e| (e.0, e.4)).collect::<Vec<_>>();
        assert_eq!((on(&st, d), on(&st, d.add(1))), (vec![(d.at(540), Some(Mine::Todo(0))), (d.at(551), Some(Mine::Todo(1)))], vec![(d.add(1).at(0), Some(Mine::Todo(2)))]));
        st.cfg.home.todo = false;
        assert!(st.calling().is_empty() && st.agenda(d).is_empty(), "without the list nothing speaks of it");
    }
}
