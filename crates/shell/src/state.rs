//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::calc::Sums;
use smooth_core::claude::Job;
use smooth_core::color::{hue, Color, Palette, COAL};
use smooth_core::config::{Agents, AppsOn, Config, Edge, Glass, Hide, Island, Look, MailBox, PointerSize, Pointers};
use smooth_core::date::{minutes, Date};
use smooth_core::desk::{Desk, Kept, Resume, Space};
use smooth_core::discord::Room;
use smooth_core::downloads::Load;
use smooth_core::edit::TextBox;
use smooth_core::every::Unit;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::keys::{Does, Held};
use smooth_core::mail::{Letter, Place as Folder, Service};
use smooth_core::memo::Memo;
use smooth_core::notice::{self, Stay};
use smooth_core::pad::Pad;
use smooth_core::phone::{Ask, Battery, Call, Note as PhoneNote, Signal};
use smooth_core::pointer::{self, Ink};
use smooth_core::release::{Release, Version};
use smooth_core::signs::Sign;
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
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
    /// The month, and what is planned.
    Calendar,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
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
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The rest of it, where Lock and Sleep have buttons of their own.
    Off,
    /// The languages to choose from.
    Language,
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
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Keys,
    Bar,
    Islands,
    Top,
    Search,
    Home,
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
    pub const ALL: [Page; 18] = {
        use Page::*;
        [General, Look, Keys, Bar, Islands, Top, Search, Home, Alerts, Kept, Tiles, Desk, Ai, Mail, Phone, Discord, Feeds, About]
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Memos,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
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
    Font,
    /// The search in the settings.
    Setting,
    Filter,
    /// The search in what was copied.
    Clips,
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
    IconSize,
    /// How much shines through the status bar, and how high that is.
    TopTint,
    /// The same of the islands on it.
    IslesTint,
    TopHeight,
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
    SignOut,
    Restart,
    ShutDown,
}

/// What Start shows as long as nothing is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// What is pinned there, and what was open lately.
    Pins,
    All,
    /// All of them as well, to pin some with a click.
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

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Start(Shows),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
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
    NotesClear,
    CopyCode,
    Day(Date),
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
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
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
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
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
    /// A thread of T3 Code.
    Thread(String),
    /// A session of Claude Code.
    Job(String),
    Update,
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
    /// Where it all was.
    pub desk: Desk,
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

/// What the island of the date tells beside the time; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Live {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    /// Somebody calls on the phone.
    Call,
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

pub struct State {
    /// A sign of the status bar that is being dragged: on which screen, and where.
    pub held_sign: Option<(Sign, isize, f32)>,
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub other: Option<Other>,
    /// The colours of the bar, and of what opens.
    pub pal: Palette,
    pub deep: Palette,
    /// What they are mixed from: the bright colour, and that of the glass.
    dyes: (Color, Color),
    /// See `pointers`: for which colours, and in which size.
    pictures: RefCell<Option<Pictures>>,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    /// How much room there is on the status bar for the numbers that change all the time.
    pub rooms: crate::views::top::Rooms,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    /// How far the window of the settings is from the middle of its screen.
    pub window: (f32, f32),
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
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    /// Which of them is in the field, to be changed.
    pub editing: Option<usize>,
    pub stash: Stash,
    pub screen: ScreenTime,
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
    pub wallpaper: Option<Rc<Bitmap>>,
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
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    /// The apps show what to press with the Windows key for them.
    pub numbers: bool,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    /// Mix the colours: dark or light, and `accent` where the settings name none.
    pub fn mix(&mut self, dark: bool, accent: Color) {
        let look = &self.cfg.look;
        let accent = match look.accent.as_str() {
            Look::NEUTRAL | Look::EACH => hue::SKY,
            c => Color::parse(c).unwrap_or(accent),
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
        let glass = |(accent, glass)| Palette::new(true, accent, glass, 1.0).tint[1];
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
    /// The edge the bar is at. Beside a program that has the taskbar it keeps out of that one's way.
    pub fn edge(&self) -> Edge {
        if self.other.is_some() {
            self.cfg.bar.beside
        } else {
            self.cfg.bar.edge
        }
    }
    /// When the bar leaves. Beside such a program no space is kept for it, and it must not lie on anybody's title bar.
    pub fn hide(&self) -> Hide {
        match self.cfg.bar.hide {
            Hide::Never if self.other.is_some() => Hide::Covered,
            h => h,
        }
    }
    fn palette(&self, dark: bool, accent: Color, glass: Color, tint: f32) -> Palette {
        self.palette_on(dark, accent, glass, tint, self.cfg.look.glass)
    }
    fn palette_on(&self, dark: bool, accent: Color, glass: Color, tint: f32, kind: Glass) -> Palette {
        let p = Palette::new(dark, accent, glass, tint);
        let p = if self.cfg.look.accent == Look::NEUTRAL { p.plain() } else { p };
        if kind == Glass::Clear {
            p.clear()
        } else {
            p
        }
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
            // Without transparency in Windows there is nothing to blur.
            _ if !self.look.transparency => Glass::Solid,
            Glass::Live if !os::util::win11() => Glass::Wallpaper,
            g => g,
        }
    }
    /// The colours of the status bar where it has glass of its own.
    pub fn top_glass(&self) -> Palette {
        let s = &self.cfg.status;
        let p = self.top_palette(s.tint, s.glass);
        // What is hardly there has no edge either.
        Palette { rim: p.rim.alpha(p.rim.a * (s.tint * 4.0).min(1.0)), ..p }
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
            Look::NEUTRAL => on.lit(hue::signal(own)),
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
            window: cfg.general.window.into(),
            cfg,
            look,
            other: None,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            claude: AtWork::default(),
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            held_sign: None,
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            rooms: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            toasts: Default::default(),
            apart: None,
            code: None,
            shot: None,
            volume_until: None,
            volume_of: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            editing: None,
            stash: Default::default(),
            screen: Default::default(),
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
            wallpaper: None,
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
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            numbers: false,
            claude_ready: false,
            autostart: false,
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
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    /// What somebody looks for in the settings.
    pub fn sought(&self) -> &str {
        self.draft(Field::Setting).trim()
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
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The colour of an app, as its icon shows it.
    pub fn tone(&self, id: &str) -> Option<Color> {
        let icon = self.icon(id)?;
        // A few hundred of its pixels say as much as all of them.
        let step = (icon.bgra.len() / 4 / 600).max(1);
        let some: Vec<u8> = icon.bgra.as_chunks::<4>().0.iter().step_by(step).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        smooth_core::color::accent(&some)
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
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
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn live(&self) -> Live {
        let now = Instant::now();
        let message = self.message().filter(|_| self.apart.is_none());
        if self.volume_until.is_some_and(|t| t > now) {
            Live::Volume
        } else if message == Some(Live::Call) {
            Live::Call
        } else if self.shot.is_some() {
            Live::Shot
        } else {
            message.unwrap_or_else(|| self.lasts())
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
    pub fn lasts(&self) -> Live {
        let now = Instant::now();
        if self.code.as_ref().is_some_and(|c| c.until > now) {
            Live::Code
        } else if let Some(r) = self.desks.run.as_ref().filter(|r| !r.resume.over()) {
            Live::Desk(r.resume.back(), r.resume.len())
        } else if !self.calling().is_empty() {
            Live::Todo(self.calling().len())
        } else if self.timer.is_some() {
            Live::Timer
        } else if !self.downloads.going.is_empty() && self.downloads.fresh.is_some_and(|t| t > now) {
            Live::Downloads
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Live::Media
        } else if let Some((start, title)) = self.next_event() {
            Live::Next(start, title.into())
        } else if !self.downloads.going.is_empty() && !self.busy_agents().iter().any(|a| a.phase.waits()) {
            Live::Downloads
        } else if !self.busy_agents().is_empty() {
            Live::Agents
        } else if self.track.is_some() {
            Live::Media
        } else {
            Live::Idle
        }
    }
    /// What it is time for.
    pub fn calling(&self) -> Vec<usize> {
        (0..self.todos.len()).filter(|i| self.cfg.home.todo && self.todos[*i].calls(self.now)).collect()
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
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
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight. Those that come again are on other days too.
        let days = [self.now - 300, self.now + 3600].map(Date::of);
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).flat_map(|e| days.into_iter().filter_map(|d| e.on(d)).map(|start| (start, e.title.as_str())));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones and what is to be done included, in order: start, end, title, place, and what it is of our own.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<Mine>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter_map(|(i, e)| e.on(day).map(|start| (start, start, e.title.clone(), String::new(), Some(Mine::Event(i))))));
        let due = |t: &Todo| t.at().filter(|at| self.cfg.home.todo && Date::of(*at) == day).map(|at| if t.timed() { at } else { a });
        v.extend(self.todos.iter().enumerate().filter_map(|(i, t)| due(t).map(|at| (at, at, t.text.clone(), String::new(), Some(Mine::Todo(i))))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::every::Every;
    use smooth_core::store::Bell;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), Default::default());
        st.main = 1;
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
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    fn said(title: &str, to: To) -> Toast {
        let note = os::notify::Note { id: 0, app: "x".into(), aumid: String::new(), title: title.into(), body: String::new(), at: 0, face: None, link: None };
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
            assert_eq!(st.live(), Live::Shot);
        }
        st.shot = None;
        assert_eq!(st.live(), Live::Toast);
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
        assert!(p.tint.iter().all(|c| c.a == 0.0) && p.rim.a == 0.0 && p.halo.a > 0.5);
        (st.cfg.status.glass, st.cfg.status.tint, st.cfg.status.glass_colour) = (Glass::Live, 1.0, "#2c1d4a".into());
        let p = st.top_glass();
        assert!(p.tint[1].a == 1.0 && p.tint[1].b > p.tint[1].g * 1.2 && p.halo.a == 0.0 && p.rim.a > 0.1);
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
            for page in [Color::WHITE, smooth_core::color::rgb(0xffe9a0), Color::BLACK] {
                for bare in p.tint.map(|t| on(page, t)) {
                    let card = on(bare, p.card);
                    for (name, ink, least) in [("text", p.text, 4.5), ("dim", p.dim, 4.0), ("faint", p.faint, 3.5), ("a switch", p.fill, 3.0)] {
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
                let isle = on(on(page, p.tint[0]), p.card);
                let light = |c: Color| 0.2126 * c.r.powf(2.2) + 0.7152 * c.g.powf(2.2) + 0.0722 * c.b.powf(2.2);
                let (a, b) = (light(isle), light(on(isle, p.text)));
                let apart = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(apart > 4.5, "{apart} at {isles}, dark: {dark}, in front of {page:?}");
            }
        }
        st.cfg.status.isles_tint = 0.0;
        let p = st.isles_glass();
        assert_eq!((p.tint[0].a, p.card.a, p.line.a), (0.0, 0.0, 0.0), "nothing is nothing");
    }
    #[test]
    fn beside_another_program_the_bar_keeps_out_of_the_way() {
        let mut st = State::new(Config::default(), Default::default());
        assert_eq!((st.edge(), st.hide()), (Edge::Bottom, Hide::Never));
        st.other = Some(Other { name: "Refract", gone: false });
        assert_eq!((st.edge(), st.hide()), (Edge::Top, Hide::Covered));
        (st.cfg.bar.beside, st.cfg.bar.hide) = (Edge::Bottom, Hide::Always);
        assert_eq!((st.edge(), st.hide()), (Edge::Bottom, Hide::Always), "what was chosen counts");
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
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), Default::default());
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start, every: None };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.live(), Live::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.live(), Live::Next(d.at(14 * 60 + 45), "Call".into()));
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
    #[test]
    fn files_on_their_way_make_room_for_the_music() {
        let mut st = State::new(Config::default(), Default::default());
        let track = |playing| {
            let (app, title, artist) = ("player".into(), "Slow Water".into(), String::new());
            Some(os::media::Track { app, title, artist, cover: None, playing, position: 0.0, duration: 200.0, at: Instant::now(), can_next: true, can_prev: true, can_seek: true, sources: 1 })
        };
        st.track = track(true);
        st.downloads.fresh = Some(Instant::now() + Duration::from_secs(60));
        assert_eq!(st.live(), Live::Media, "there are none yet");
        st.downloads.going = vec![Load { name: "film.mp4".into(), ..Default::default() }];
        assert_eq!(st.live(), Live::Downloads);
        // After its first seconds it is a small ring next to what is playing.
        st.downloads.fresh = None;
        assert_eq!(st.live(), Live::Media);
        st.track = track(false);
        assert_eq!(st.live(), Live::Downloads);
        let agent = |phase| Agent { id: "a".into(), title: "a".into(), project: String::new(), run: String::new(), phase };
        st.agents = Some(vec![agent(Phase::Working)]);
        assert_eq!(st.live(), Live::Downloads);
        st.agents = Some(vec![agent(Phase::Question)]);
        assert_eq!(st.live(), Live::Agents, "somebody waits for an answer");
        st.downloads.going.clear();
        st.agents = None;
        assert_eq!(st.live(), Live::Media);
    }
    #[test]
    fn the_pill_stays_with_what_nobody_has_answered() {
        let mut st = State::new(Config::default(), Default::default());
        let d = Date::new(2026, 12, 24);
        let todo = |text: &str, day, minutes| Todo { text: text.into(), done: false, day, bell: Some(Bell { minutes, ..Default::default() }) };
        st.todos = vec![todo("Rent", d, Some(540)), todo("Bins", d, Some(541)), todo("Taxes", d.add(1), None), Todo { bell: None, ..todo("Milk", d, None) }];
        st.now = d.at(539);
        assert_eq!((st.live(), st.calling()), (Live::Idle, vec![]));
        st.now = d.at(541);
        assert_eq!((st.live(), st.calling()), (Live::Todo(2), vec![0, 1]));
        st.todos[0].done = true;
        st.todos[1].put_off(d.at(551));
        assert_eq!(st.live(), Live::Idle);
        st.now = d.at(551);
        assert_eq!(st.calling(), [1]);
        // They are in the agenda of their day.
        let on = |st: &State, d| st.agenda(d).into_iter().map(|e| (e.0, e.4)).collect::<Vec<_>>();
        assert_eq!((on(&st, d), on(&st, d.add(1))), (vec![(d.at(540), Some(Mine::Todo(0))), (d.at(551), Some(Mine::Todo(1)))], vec![(d.add(1).at(0), Some(Mine::Todo(2)))]));
        st.cfg.home.todo = false;
        assert!(st.calling().is_empty() && st.agenda(d).is_empty(), "without the list nothing speaks of it");
    }
}
