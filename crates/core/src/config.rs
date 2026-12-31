//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::agents::Maker;
use crate::color::Color;
use crate::feeds::Town;
use crate::keys::Does;
use crate::signs::{Sides, Sign, LEFT, RIGHT};
use crate::stash::Stash;
use crate::Between;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(
    /// Where on the screen the bar is. At the left and the right it stands upright.
    Edge { Bottom, Top, Left, Right }
);
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// How Alt+Tab shows the windows. `List`: their names, next to a large picture of the chosen one.
    AltTab { Pictures, Icons, List }
);
choice!(
    /// An app with several windows: a click goes to the next one, shows all to choose from, or each has its own icon.
    Several { Next, Show, Apart }
);
choice!(
    /// Which apps show their windows while somebody points at them.
    Previews { Always, Several, Never }
);
choice!(
    /// What is under the icon of an open app. Without marks there is still one when the app wants attention.
    Marks { Dots, Lines, None }
);
choice!(
    /// What the wheel does over an app of the bar: nothing, go through its windows, or change how loud it is.
    Wheel { Nothing, Windows, Volume }
);
choice!(
    /// Where on the bar an island is: in the row in the middle of the screen, or in one of those at its ends.
    Zone { Middle, Left, Right }
);
choice!(
    /// Ready-made places for the islands: all in the middle, or Start and the apps on the left and the clock on the right.
    Layout { Middle, Windows }
);
choice!(
    /// Whether the bar lies on one strip of glass from side to side: never, while a window fills the screen, or always.
    Backing { Off, Filled, Always }
);
choice!(
    /// Where Alt+Tab opens.
    SwitcherAt { Middle, Bar }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// How long the pointer is held at an edge with another screen beyond it.
    Hold { Briefly, Longer }
);
choice!(
    /// Which screens tell about something new: all with a bar, the main one, or the one that is worked on.
    TellOn { All, Main, Used }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other or side by side, or also numbers, with symbols or names.
    Detail { Rings, Apart, Numbers, Marks, Names }
);
choice!(
    /// Which news of the agents in a program are told: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Showing { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// What the island of the graphics card tells.
    GpuShows { Load, Memory, Temperature }
);
choice!(
    /// How much the meters say: all, a ring with one number, or only the number.
    Meters { Full, Compact, Number }
);
choice!(
    /// What the island of the date says before all the rest while nothing is going on.
    AtRest { Nothing, Greeting, Words }
);
choice!(
    /// How the virtual desktops look on their island.
    Desks { Dots, Numbers }
);
choice!(
    /// What the wheel does over the bar: change the volume, over the island of the date, or go to another virtual desktop.
    Scrolling { Volume, Desktops }
);
choice!(
    /// When the status island names the language of the keyboard. `Auto`: when there is something to choose from.
    Shows { Auto, Always, Never }
);
choice!(
    /// What the status island shows, unless it is hidden. The microphone and the camera only while they are in use.
    Symbol { Clock, Weather, Network, Sound, Battery, Microphone, Camera, Home }
);
choice!(
    /// What a click on a sign of that island opens: the quick settings, whichever it is, or what the sign itself is about.
    Opens { Quick, Own }
);
choice!(
    /// When the battery has its percentage next to it.
    Percentage { Always, Low, Never }
);
choice!(
    /// The date on the bar: `Thu 14`, the short one of Windows, or that one with the day of the week in front.
    DateShows { Day, Windows, Full, Off }
);
choice!(
    /// The thin line around the glass.
    Border { Normal, Clear, Off }
);
choice!(
    /// What is seen through a panel. `Live`: what lies behind, blurred; `Clear`: the same, sharp.
    Glass { Live, Clear, Wallpaper, Solid }
);
choice!(
    /// What lies behind the signs on the status bar: nothing of their own, an island for those that belong together, one for
    /// each of its sides, or one for each sign.
    Isles { None, Parts, Sides, Signs }
);
choice!(
    /// The sign of the Start button. The first one is the mark of the app, in its colours. The second one was that of Smooth.
    StartSign { Mark, Drops, Dots, Grid, Dot, Ring, Square, Lines, Arrow, Plus, Magnifier }
);
choice!(
    /// Whose mouse pointers there are: those somebody has chosen in Windows, which may be of another program, those that
    /// Windows brings along, or ours in dark glass, in white or in the bright colour.
    Pointers { Windows, Plain, Dark, Light, Bright }
);
choice!(
    /// How large ours are, within the size that is set in Windows.
    PointerSize { Normal, Small, Large }
);
choice!(
    /// What the Windows key does on its own while something else opens Start.
    WinKey { Windows, Start, Nothing }
);
choice!(Theme { Dark, Light, Auto });
choice!(
    /// Whether things move: as Windows is told to, in any case, or not at all.
    Animations { Windows, On, Off }
);
choice!(MotionStyle { Springy, Calm });
choice!(
    /// Whether to go easy on the battery: while Windows does, in any case, or never.
    Saving { Windows, Always, Never }
);
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(
    /// The day a week begins with. `Auto`: the one Windows has for the region.
    Week { Auto, Monday, Saturday, Sunday }
);
choice!(
    /// The calendars a day can be shown in. `Off` is only for the second one.
    Calendar { Off, Gregorian, Persian, Islamic, Hebrew, Chinese, Vietnamese, Korean }
);
impl Calendar {
    /// Those whose months can be the ones on show.
    pub const MAIN: [Self; 4] = [Self::Gregorian, Self::Persian, Self::Islamic, Self::Hebrew];
}
choice!(Units { Celsius, Fahrenheit });
choice!(
    /// How Start shows all apps: as tiles, or as a list under letters.
    AppsAs { Grid, List }
);
choice!(
    /// Where Start opens: out of the pill, in the middle of the screen, or at its button.
    StartAt { Pill, Middle, Button }
);
choice!(StartSize { Small, Normal, Large });
choice!(Engine { Google, DuckDuckGo, Bing, Brave, Qwant, Startpage, Ecosia, Kagi, Own });

impl Engine {
    /// Those with an address of their own.
    pub const KNOWN: [(Engine, &str, &str); 8] = [
        (Engine::Google, "Google", "https://www.google.com/search?q=%s"),
        (Engine::DuckDuckGo, "DuckDuckGo", "https://duckduckgo.com/?q=%s"),
        (Engine::Bing, "Bing", "https://www.bing.com/search?q=%s"),
        (Engine::Brave, "Brave", "https://search.brave.com/search?q=%s"),
        (Engine::Qwant, "Qwant", "https://www.qwant.com/?q=%s"),
        (Engine::Startpage, "Startpage", "https://www.startpage.com/do/search?q=%s"),
        (Engine::Ecosia, "Ecosia", "https://www.ecosia.org/search?q=%s"),
        (Engine::Kagi, "Kagi", "https://kagi.com/search?q=%s"),
    ];
}

/// The site of an address to search with, which has `%s` where the words go.
pub fn site(address: &str) -> Option<&str> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    let (host, path) = rest.split_at(rest.find(['/', '?', '#'])?);
    let plain = |s: &str| !s.contains(|c: char| c.is_whitespace() || c.is_control());
    (!host.is_empty() && !host.contains(['%', '@']) && path.contains("%s") && plain(rest)).then(|| host.strip_prefix("www.").unwrap_or(host))
}

impl SearchCfg {
    /// What searches the web, and its address for `q`. Without a usable address of one's own it is the first of the known ones.
    pub fn web(&self, q: &str) -> (&str, String) {
        let known = Engine::KNOWN.iter().find(|k| k.0 == self.engine).map(|k| (k.1, k.2));
        let own = || site(&self.own).map(|name| (name, self.own.as_str()));
        let (name, address) = known.or_else(own).unwrap_or((Engine::KNOWN[0].1, Engine::KNOWN[0].2));
        (name, address.replace("%s", &crate::search::encode(q)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Apps,
    Memory,
    Cpu,
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Mail,
    Phone,
    Discord,
    Tray,
    Desktops,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Mail,
        Island::Phone,
        Island::Discord,
        Island::Tray,
        Island::Desktops,
        Island::ShowDesktop,
    ];
    /// Those that measure the computer.
    pub fn meter(self) -> bool {
        matches!(self, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network)
    }
    /// The apps and the date are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Apps | Island::Status)
    }
}

/// A tile of quick settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tile {
    Network,
    Bluetooth,
    Sound,
    Power,
    Vpn,
    Quiet,
    Focus,
    Theme,
    Screenshot,
    ColourPicker,
    NightLight,
    DarkMode,
    Airplane,
    Hotspot,
    BatterySaver,
    Microphones,
    Cast,
    Project,
    Accessibility,
}

impl Tile {
    pub const ALL: &'static [Tile] = &[
        Tile::Network,
        Tile::Bluetooth,
        Tile::Sound,
        Tile::Power,
        Tile::Vpn,
        Tile::Quiet,
        Tile::Focus,
        Tile::Theme,
        Tile::Screenshot,
        Tile::ColourPicker,
        Tile::NightLight,
        Tile::DarkMode,
        Tile::Airplane,
        Tile::Hotspot,
        Tile::BatterySaver,
        Tile::Microphones,
        Tile::Cast,
        Tile::Project,
        Tile::Accessibility,
    ];
    /// The wide ones come first, and also say how things stand.
    pub fn wide(self) -> bool {
        matches!(self, Tile::Network | Tile::Bluetooth | Tile::Sound | Tile::Power | Tile::Vpn)
    }
}

/// What can stand on the island of the date: what it tells by itself, and buttons that somebody has put there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Piece {
    /// The way to Home. It also says that there are notifications.
    Home,
    Weather,
    /// The language of the keyboard.
    Keyboard,
    /// The batteries of what is connected over Bluetooth.
    Devices,
    Microphone,
    Camera,
    Network,
    Sound,
    Battery,
    /// The time and the date.
    Clock,
    Clips,
    Memos,
    Settings,
    Lock,
    /// The menu to sign out, restart or shut down.
    Off,
    /// What can also be a tile of the quick settings.
    #[serde(untagged)]
    Tile(Tile),
}

impl Piece {
    /// What the island tells by itself, as it is in order at first.
    pub const OWN: [Piece; 10] = {
        use Piece::*;
        [Home, Weather, Keyboard, Devices, Microphone, Camera, Network, Sound, Battery, Clock]
    };
    /// The buttons there can be besides. The network and the sound have signs, which say more.
    pub fn buttons() -> impl Iterator<Item = Piece> {
        let tiles = Tile::ALL.iter().filter(|t| !matches!(t, Tile::Network | Tile::Sound)).map(|t| Piece::Tile(*t));
        tiles.chain([Piece::Clips, Piece::Memos, Piece::Settings, Piece::Lock, Piece::Off])
    }
    /// Whether it is only there when somebody has put it there.
    pub fn button(self) -> bool {
        !Self::OWN.contains(&self)
    }
    fn symbol(self) -> Option<Symbol> {
        Some(match self {
            Piece::Home => Symbol::Home,
            Piece::Weather => Symbol::Weather,
            Piece::Microphone => Symbol::Microphone,
            Piece::Camera => Symbol::Camera,
            Piece::Network => Symbol::Network,
            Piece::Sound => Symbol::Sound,
            Piece::Battery => Symbol::Battery,
            Piece::Clock => Symbol::Clock,
            _ => return None,
        })
    }
}

/// A list without the names that this version does not know. They come from a newer one, or are typos.
fn known<'a, D: Deserializer<'a>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<toml::Value>::deserialize(d)?.into_iter().filter_map(|v| v.try_into().ok()).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub switcher: Switcher,
    pub quick: QuickCfg,
    pub status: StatusBar,
    pub date: Status,
    pub pill: PillCfg,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub desk: DeskCfg,
    pub tiles: TilesCfg,
    pub memos: MemosCfg,
    pub downloads: DownloadsCfg,
    pub mail: MailCfg,
    pub phone: PhoneCfg,
    pub discord: DiscordCfg,
    pub keys: KeysCfg,
    pub tools: Tools,
}

/// Shortcuts of the user's own, in place of the usual ones; see `keys`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeysCfg {
    pub win: WinKey,
    /// What they are for, and the keys. Without any, nothing leads there.
    pub own: BTreeMap<String, String>,
}

/// Calls in the program Discord on this computer. What it lets us in with is in the vault of Windows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordCfg {
    /// Press the buttons in its window, as long as there is no application.
    pub window: bool,
    /// The number of the application the user has registered there; empty for not talking to it at all.
    pub app: String,
}
impl Default for DiscordCfg {
    fn default() -> Self {
        DiscordCfg { window: true, app: String::new() }
    }
}

/// Phones with the app KDE Connect. Which ones are trusted is not a setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneCfg {
    /// Look for them in the network, and let them in.
    pub on: bool,
    /// What this computer is called on them; empty for the name it has.
    pub name: String,
    /// The pill says what they say, and who is calling.
    pub tell: bool,
}

/// Letters from the mailboxes of the user.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MailCfg {
    /// The pill says so when one has come.
    pub tell: bool,
    pub boxes: Vec<MailBox>,
}
/// Where to look. The password for it is in the vault of Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MailBox {
    pub address: String,
    /// `imap.example.org`, with a colon and the number of its port if that is not the usual one.
    pub server: String,
    /// The name to sign in with, if it is not the address.
    pub user: String,
}

/// Files that come in from the internet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadsCfg {
    /// Show how far they are, going by what the browsers write down about them.
    pub follow: bool,
    /// The pill says so when one of them is complete.
    pub tell: bool,
    /// The folder they come into; empty for the one Windows has for that.
    pub folder: String,
}

/// Notes that are written here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemosCfg {
    /// Where their files are; empty for a folder of our own.
    pub folder: String,
}

/// Something of Windows another program can stand in for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    TaskManager,
    Files,
    Settings,
}
/// Those programs. Empty is the one of Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub task_manager: String,
    pub file_manager: String,
    /// Gets the address of the page, such as `ms-settings:display`.
    pub settings: String,
}
impl Tools {
    pub fn slot(&mut self, t: Tool) -> &mut String {
        match t {
            Tool::TaskManager => &mut self.task_manager,
            Tool::Files => &mut self.file_manager,
            Tool::Settings => &mut self.settings,
        }
    }
    /// The path of the program that was chosen. "Copy as path" puts quotes around it.
    pub fn chosen(&self, t: Tool) -> Option<&str> {
        let p = match t {
            Tool::TaskManager => &self.task_manager,
            Tool::Files => &self.file_manager,
            Tool::Settings => &self.settings,
        };
        Some(p.trim().trim_matches('"').trim()).filter(|p| !p.is_empty())
    }
}
impl Tool {
    /// Whose work it is to open this, and the words the program gets for it.
    pub fn of(target: &str, folder: bool) -> Option<(Tool, String)> {
        let low = target.to_lowercase();
        if low.starts_with("ms-settings:") {
            return Some((Tool::Settings, target.to_owned()));
        }
        match low.rsplit('\\').next() {
            Some("taskmgr.exe") => Some((Tool::TaskManager, String::new())),
            Some("explorer.exe") => Some((Tool::Files, String::new())),
            // After a single backslash the quote would belong to the path, as in "D:\".
            _ if folder => Some((Tool::Files, format!("\"{target}{}\"", if target.ends_with('\\') { "\\" } else { "" }))),
            _ => None,
        }
    }
}

/// Up to 0.6 there were four sizes, and they had names.
fn percent<'a, D: serde::Deserializer<'a>>(d: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Size {
        Number(f32),
        Name(String),
    }
    Ok(match Size::deserialize(d)? {
        Size::Number(n) => n,
        Size::Name(n) if n == "small" => 88.0,
        Size::Name(n) if n == "large" => 114.0,
        Size::Name(n) if n == "larger" => 130.0,
        Size::Name(_) => 100.0,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    /// Of everything Sheer shows, in per cent.
    #[serde(deserialize_with = "percent")]
    pub size: f32,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub alt_tab_shows: AltTab,
    pub media_keys: bool,
    pub clock: Clock,
    pub week: Week,
    /// What months, days and years are counted by.
    pub calendar: Calendar,
    /// Another one, whose days stand below those of the month.
    pub second_calendar: Calendar,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// How far from the middle of the screen the window of the settings is, to the right and down.
    pub window: [f32; 2],
}

/// Alt+Tab, unless it is left to Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Switcher {
    pub place: SwitcherAt,
    /// Pointing at a window does not choose it.
    pub by_click: bool,
    /// Leave out the windows on other screens.
    pub this_screen: bool,
    /// Alt and the key above Tab goes through the windows of the app in front.
    pub same_app: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// How much of its own colour the glass of the bar has: 0.05 (next to none) – 1 (nothing shines through).
    pub tint: f32,
    /// The same for whatever opens. There is more to read on that, over anything that may lie behind it.
    pub panels: f32,
    /// The colour of the glass: `#rrggbb`, or `accent`; empty is nearly black.
    pub glass_colour: String,
    /// How round the corners of the bars, the panels and all that is on them are, in per cent of what they were designed with.
    /// At 0 they are square.
    pub corners: f32,
    pub border: Border,
    /// `#rrggbb`, `windows` or `each`: a colour of its own for each panel. Empty follows the wallpaper.
    pub accent: String,
    pub pointers: Pointers,
    pub pointer_size: PointerSize,
    pub font: String,
    pub animations: Animations,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub saving: Saving,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    /// Where it goes while another program has the taskbar, out of that one's way.
    pub beside: Edge,
    /// The islands in the middle, and those at the two ends of the screen, each from left to right. None is there twice.
    pub order: Vec<Island>,
    pub left: Vec<Island>,
    pub right: Vec<Island>,
    /// Neither islands nor apps can be dragged to another place.
    pub locked: bool,
    /// A thin status bar along the top of the screen, with the app in front and the time. The island of the date then only
    /// says what goes on.
    pub status_bar: bool,
    pub all_screens: bool,
    /// What is different on single screens, by a name that stays the same when the computer starts again.
    pub screens: BTreeMap<String, OnScreen>,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Where another screen goes on beyond the edge that a bar hides at, the pointer stops there for a moment, so that it can
    /// call the bar. For the status bar as well.
    pub hold: bool,
    pub hold_for: Hold,
    /// The edge lights up under the pointer that calls the bar.
    pub edge_glow: bool,
    /// A thin line stays at the edge while the bar is hidden.
    pub line: bool,
    /// It comes out while a program wants the user.
    pub on_alert: bool,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// How far the bar is from the edge of the screen, in units of the interface.
    pub distance: f32,
    pub backing: Backing,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    /// On the Start button, here and on the status bar, and its colour: `""` for that of the sign itself, or `Look::NEUTRAL`
    /// for that of the text. A picture of one's own is among the `icons`, as `Bar::START`.
    pub start_sign: StartSign,
    pub start_colour: String,
    pub magnify: bool,
    /// How many times its size an icon has under the pointer.
    pub growth: f32,
    /// Icons hop on a click, while an app starts and when it wants attention.
    pub hop: bool,
    /// Icons that are full squares, such as those of many games, get round corners.
    pub round_icons: bool,
    /// Behind the apps.
    pub recycle_bin: bool,
    pub middle_click_closes: bool,
    /// The apps show their numbers while the Windows key is held.
    pub numbers: bool,
    pub several: Several,
    pub wheel: Wheel,
    pub marks: Marks,
    /// So many apps that were used lately stay at the end.
    pub recent: u8,
    /// Their titles next to the icons, when each window has its own.
    pub titles: bool,
    pub labels: bool,
    /// The menu of an app has what the app offers there: recent folders, things to do.
    pub jumps: bool,
    /// The numbers and small pictures programs put on their icons, such as unread messages.
    pub badges: bool,
    pub previews: Previews,
    /// Show a window whole while pointing at its preview.
    pub peek: bool,
    pub meters: Meters,
    pub disk: DiskShows,
    /// Which drive the disk island is about, by its letter. Empty is the first one, `all` all of them together.
    pub drive: String,
    /// The id of the network adapter to measure. Empty is the one that leads to the internet.
    pub adapter: String,
    /// Speeds as those who sell connections tell them, in bits.
    pub bits: bool,
    pub desktops: Desks,
    pub scrolling: Scrolling,
    pub gpu: GpuShows,
    /// The name of the graphics card to measure. Empty is the busiest one.
    pub card: String,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    /// Apps whose windows are shown even if they ask to be left out.
    pub always_show: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// The profiles of browsers among the pins and `hidden_apps`, for when they have no window to ask.
    pub profiles: BTreeMap<String, Profile>,
    /// There is a button for Start among the apps.
    pub start_button: bool,
    /// Start follows the bar until its first edit.
    pub start_pins: Option<crate::start::StartPins>,
    /// Persistent notification icon identities, in the order they were pinned: `guid:…`, or what `tray_key` says.
    pub tray_pins: Vec<String>,
    /// The others the way somebody has put them. New ones come last.
    pub tray_order: Vec<String>,
    /// Apps that are brought back by their icon in the notification area while they have no window. Starting them again would
    /// give a second one.
    pub by_tray: Vec<String>,
    /// Those that nobody wants to see.
    pub tray_hidden: Vec<String>,
    /// An arrow next to the pinned ones opens the others, instead of the quick settings.
    pub tray_arrow: bool,
}

/// Where a screen differs from the others. What is not said here follows the settings for all of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnScreen {
    /// There is no bar on it.
    pub off: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide: Option<Hide>,
    /// Islands that are left out there.
    pub without: Vec<Island>,
}

impl Bar {
    pub const START: &str = "start:";
    pub const ALL_DRIVES: &'static str = "all";
    /// The drives the disk island is about. One that is not there may come back; until then it is the first.
    pub fn drives<'a, T>(&self, all: &'a [T], letter: impl Fn(&T) -> char) -> &'a [T] {
        let one = |d: &T| self.drive.len() == 1 && self.drive.starts_with(letter(d));
        match all.iter().find(|d| one(d)) {
            Some(d) => std::slice::from_ref(d),
            None if self.drive == Self::ALL_DRIVES => all,
            None => &all[..all.len().min(1)],
        }
    }
    /// Which of the screens have a bar, by their place in the list; the main one comes first in it. There is always a
    /// bar, for without any nobody could get to the settings, and which screens are connected changes.
    pub fn bars(&self, all: &[&str]) -> Vec<usize> {
        let on = |k: &str| self.all_screens && self.screens.get(k).is_none_or(|s| !s.off);
        let v: Vec<usize> = (0..all.len()).filter(|n| on(all[*n])).collect();
        if v.is_empty() {
            (0..all.len().min(1)).collect()
        } else {
            v
        }
    }
    /// Give a screen a bar or take it away. The last one stays.
    pub fn toggle_screen(&mut self, screen: &str, all: &[&str]) {
        let on = self.bars(all);
        // One that only stood in for the others has a bar of its own from here on.
        for n in &on {
            self.on_screen(all[*n], |s| s.off = false);
        }
        let has = on.iter().any(|n| all[*n] == screen);
        self.on_screen(screen, |s| s.off = has && on.len() > 1);
    }
    /// Change what is different on one screen. Nothing is kept of a screen that is like all the others.
    pub fn on_screen(&mut self, screen: &str, f: impl FnOnce(&mut OnScreen)) {
        let mut s = self.screens.remove(screen).unwrap_or_default();
        f(&mut s);
        if s != OnScreen::default() {
            self.screens.insert(screen.to_owned(), s);
        }
    }
    pub fn hide_on(&self, screen: &str) -> Hide {
        self.screens.get(screen).and_then(|s| s.hide).unwrap_or(self.hide)
    }
    /// Whether an island that is on the bar is on that of this screen too.
    pub fn is_on(&self, i: Island, screen: &str) -> bool {
        self.screens.get(screen).is_none_or(|s| !s.without.contains(&i))
    }
    /// The rows of the bar, in the order in which they are on the screen.
    pub const ZONES: [Zone; 3] = [Zone::Left, Zone::Middle, Zone::Right];
    pub fn row(&self, z: Zone) -> &Vec<Island> {
        match z {
            Zone::Left => &self.left,
            Zone::Middle => &self.order,
            Zone::Right => &self.right,
        }
    }
    fn row_mut(&mut self, z: Zone) -> &mut Vec<Island> {
        match z {
            Zone::Left => &mut self.left,
            Zone::Middle => &mut self.order,
            Zone::Right => &mut self.right,
        }
    }
    /// Every island that is switched on, from left to right.
    pub fn islands(&self) -> impl Iterator<Item = Island> + '_ {
        Self::ZONES.into_iter().flat_map(|z| self.row(z).iter().copied())
    }
    /// Which row an island is in, if it is on the bar at all.
    pub fn zone(&self, i: Island) -> Option<Zone> {
        Self::ZONES.into_iter().find(|z| self.row(*z).contains(&i))
    }
    /// Show an island in that row, or take it off the bar. A new one joins on the side of the middle, so that
    /// whatever is in the corner stays there. Only the button for the desktop belongs into the corner itself.
    pub fn put(&mut self, i: Island, to: Option<Zone>) {
        if self.zone(i) == to {
            return;
        }
        for z in Self::ZONES {
            self.row_mut(z).retain(|x| *x != i);
        }
        let Some(z) = to else { return };
        let row = self.row_mut(z);
        row.insert(if z == Zone::Right && i != Island::ShowDesktop { 0 } else { row.len() }, i);
    }
    /// Move an island into a row, behind another one there, or to its beginning.
    pub fn move_to(&mut self, i: Island, to: Zone, after: Option<Island>) {
        for z in Self::ZONES {
            self.row_mut(z).retain(|x| *x != i);
        }
        let row = self.row_mut(to);
        let at = after.and_then(|a| row.iter().position(|x| *x == a)).map_or(0, |n| n + 1);
        row.insert(at, i);
    }
    /// Which of the ready-made layouts this is, in whatever order the islands are.
    pub fn layout(&self) -> Option<Layout> {
        if self.left.is_empty() && self.right.iter().all(|i| *i == Island::ShowDesktop) {
            return Some(Layout::Middle);
        }
        let at = [Island::Apps, Island::Status].map(|i| self.zone(i));
        (at == [Some(Zone::Left), Some(Zone::Right)]).then_some(Layout::Windows)
    }
    /// Put the islands that are there into the places of a ready-made layout. Nothing changes if it is this one already.
    pub fn arrange(&mut self, to: Layout) {
        if self.layout() == Some(to) {
            return;
        }
        use Island::*;
        let is = |i: &Island| self.zone(*i).is_some();
        let widgets = || self.islands().filter(|i| !i.fixed() && !matches!(i, Tray | ShowDesktop));
        let status = [Tray, Status].into_iter().filter(is);
        (self.left, self.order, self.right) = match to {
            Layout::Middle => {
                // As at the beginning: what measures the computer comes before the apps, all the others between them and the date.
                let row = widgets().filter(|i| i.meter()).chain([Apps]).chain(widgets().filter(|i| !i.meter())).chain(status);
                (vec![], row.collect(), [ShowDesktop].into_iter().filter(is).collect())
            }
            Layout::Windows => (vec![Apps], vec![], widgets().chain(status).chain([ShowDesktop]).collect()),
        };
    }
    /// The islands of the beginning in their places. What was pinned to the bar stays pinned.
    pub fn reset_layout(&mut self) {
        let new = Bar::default();
        (self.left, self.order, self.right) = (new.left, new.order, new.right);
        self.place_tray();
        for s in self.screens.values_mut() {
            s.without.clear();
        }
    }
    /// Whether there is something for the island of the tray.
    pub fn has_tray(&self) -> bool {
        self.tray_arrow || !self.tray_pins.is_empty()
    }
    /// Put this island before the clock, wherever that is, unless it has a place already.
    pub fn bring(&mut self, i: Island) {
        if self.zone(i).is_none() {
            let row = self.row_mut(self.zone(Island::Status).unwrap_or_default());
            let at = row.iter().position(|i| *i == Island::Status).unwrap_or(0);
            row.insert(at, i);
        }
    }
    /// What is pinned needs an island. It starts next to the clock.
    pub fn place_tray(&mut self) {
        if self.has_tray() {
            self.bring(Island::Tray);
        }
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.drop_tray(key, &TrayDrop::Pin(None));
        }
    }
    pub fn toggle_tray_hidden(&mut self, key: &str) {
        if self.tray_hidden.iter().any(|k| k == key) {
            self.tray_hidden.retain(|k| k != key);
        } else {
            self.tray_pins.retain(|k| k != key);
            self.tray_hidden.push(key.to_owned());
        }
    }
    /// What letting go of a dragged tray icon does to the pins. The order in the panels is up to `tray_order`.
    pub fn drop_tray(&mut self, key: &str, to: &TrayDrop) {
        match to {
            TrayDrop::Keep | TrayDrop::Among(_) => return,
            TrayDrop::Pin(Some(before)) if before == key => return,
            _ => self.tray_pins.retain(|k| k != key),
        }
        if let TrayDrop::Pin(before) = to {
            let at = before.as_ref().and_then(|b| self.tray_pins.iter().position(|k| k == b)).unwrap_or(self.tray_pins.len());
            self.tray_pins.insert(at, key.to_owned());
            self.tray_hidden.retain(|k| k != key);
            self.place_tray();
        }
    }
    fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        // Who puts an island at one end by hand need not take it out of the middle.
        for z in [Zone::Left, Zone::Right, Zone::Middle] {
            self.row_mut(z).retain(|i| seen.insert(*i));
        }
        for (must, at) in [(Island::Apps, 0), (Island::Status, usize::MAX)] {
            if !seen.contains(&must) {
                self.order.insert(at.min(self.order.len()), must);
            }
        }
        for s in self.screens.values_mut() {
            // The island of the date is what comes out when the rest of the bar is hidden.
            s.without.retain(|i| *i != Island::Status);
        }
        self.screens.retain(|_, s| *s != OnScreen::default());
        let (pins, hidden, start) = (&self.pins, &self.hidden_apps, &self.start_pins);
        self.profiles.retain(|id, _| pins.iter().flatten().chain(hidden).any(|p| p == id) || start.as_ref().is_some_and(|s| s.contains(id)));
        for keys in [&mut self.tray_pins, &mut self.tray_order, &mut self.tray_hidden] {
            let mut seen = std::collections::HashSet::new();
            *keys = keys.iter().map(|k| lasting(k)).filter(|k| seen.insert(k.clone())).collect();
        }
        self.tray_hidden.retain(|k| !self.tray_pins.contains(k));
        self.distance = if self.distance.is_finite() { self.distance.clamp(0.0, Bar::DISTANCE_MAX).round() } else { 8.0 };
        self.growth = if self.growth.is_finite() { self.growth.clamp(Bar::GROWTH_MIN, Bar::GROWTH_MAX) } else { 1.4 };
        self.recent = self.recent.min(Bar::RECENT_MAX);
        self.icon_size = if self.icon_size.is_finite() { self.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
    }
}

/// How a tray icon without a GUID is remembered: by its owner, such as `app:chat`, and the number it has there. Some programs take
/// the handle of a window or an address in memory for that number, and have another one after every start. Nobody counts that
/// far, so a large number is left out.
pub fn tray_key(owner: &str, number: u32) -> String {
    if number > 0xFFFF {
        format!("{owner}:any")
    } else {
        format!("{owner}:{number}")
    }
}
/// The same for one that was written down with such a number.
fn lasting(key: &str) -> String {
    let named = !key.starts_with("guid:");
    key.rsplit_once(':').filter(|_| named).and_then(|(owner, n)| Some(tray_key(owner, n.parse().ok()?))).unwrap_or_else(|| key.into())
}

/// Where a tray icon on the pointer would go.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TrayDrop {
    /// Letting go changes nothing.
    #[default]
    Keep,
    /// Onto the bar, before that pin or last.
    Pin(Option<String>),
    /// Off the bar.
    Out,
    /// In a panel, to the place of that one.
    Among(String),
}

/// A browser as one of its profiles, in the words of the windows of that profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// The browser.
    pub app: String,
    pub name: String,
    /// The file of its icon, if it has one.
    pub icon: String,
    /// The command line that opens a window of this profile.
    pub command: String,
}

impl Profile {
    /// The program that opens it, and what to tell it.
    pub fn start(&self) -> (String, String) {
        crate::removal::split(&self.command, |p| Path::new(p).is_file())
    }
}

impl Bar {
    pub const DISTANCE_MAX: f32 = 24.0;
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const GROWTH_MIN: f32 = 1.1;
    pub const GROWTH_MAX: f32 = 1.8;
    pub const RECENT_MAX: u8 = 5;

    /// Whether panels open beside the bar and leave the islands where they are. Next to an upright one they always do: most
    /// are so high that hardly an island would keep its place.
    pub fn floats(&self) -> bool {
        self.floating_panels || self.edge.upright()
    }
    /// How far an icon really grows: big ones have less room before they lie on their neighbours.
    pub fn grows(&self) -> f32 {
        self.growth.min(47.0 / self.icon_size)
    }
}

/// How the status bar along the top looks and what is on it. Whether there is one is up to `Bar::status_bar`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusBar {
    /// The signs at its left end, in the middle and at its right end.
    pub signs: Sides<Sign>,
    /// In device-independent pixels. What is on it grows along.
    pub height: f32,
    /// Its glass is not like that of the bar, but as said here.
    pub own_glass: bool,
    pub glass: Glass,
    /// The colour of that glass: `#rrggbb`, or `accent`; empty is the same as everywhere.
    pub glass_colour: String,
    pub tint: f32,
    /// What lies behind the signs, and how much colour that has.
    pub isles: Isles,
    pub isles_tint: f32,
    /// Only with a bar on every screen.
    pub all_screens: bool,
    pub hide: Hide,
    /// Only while it never hides.
    pub reserve_space: bool,
    /// The date, the signs and the way to Home stay in the bar as well. Without that only what goes on is told there.
    pub date_in_bar: bool,
}
impl StatusBar {
    pub const HEIGHT: f32 = 28.0;
    pub const HEIGHT_MIN: f32 = 24.0;
    pub const HEIGHT_MAX: f32 = 40.0;
    /// At which of its ends that is, if it is there.
    pub fn side(&self, s: Sign) -> Option<usize> {
        self.signs.iter().position(|v| v.contains(&s))
    }
    /// Put it there, after those that are there already, or take it away. At the right end it comes before them, so that the time
    /// stays the last.
    pub fn bring(&mut self, s: Sign, side: Option<usize>) {
        if self.side(s) == side {
            return;
        }
        self.signs.iter_mut().for_each(|v| v.retain(|x| *x != s));
        if let Some(v) = side.and_then(|i| self.signs.get_mut(i)) {
            v.insert(if side == Some(RIGHT) { 0 } else { v.len() }, s);
        }
    }
    fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.signs.iter_mut().for_each(|v| v.retain(|s| seen.insert(*s)));
        self.height = if self.height.is_finite() { self.height.between(Self::HEIGHT_MIN, Self::HEIGHT_MAX).round() } else { Self::HEIGHT };
        for (v, usual) in [(&mut self.tint, Look::TINT), (&mut self.isles_tint, 0.6)] {
            *v = if v.is_finite() { v.clamp(Look::TINT_MIN, 1.0) } else { usual };
        }
    }
}

/// What the island with the clock shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub seconds: bool,
    pub date: DateShows,
    /// The date goes below the time.
    pub two_lines: bool,
    /// A click on the clock opens the calendar, and not all of Home.
    pub calendar: bool,
    pub hidden: Vec<Symbol>,
    pub battery_percent: Percentage,
    /// A ring for the battery of each Bluetooth device that is connected.
    pub devices: bool,
    pub keyboard: Shows,
    /// The pill names the new language when it changes.
    pub keyboard_pill: bool,
    /// All that has a place there, one after the other. What the island tells by itself keeps its place while it is hidden; a
    /// button is there as long as it is in this list.
    #[serde(deserialize_with = "known")]
    pub order: Vec<Piece>,
    pub click: Opens,
    /// How large all of that is, and how much space lies between, in per cent.
    pub size: f32,
    pub space: f32,
    /// The colour of its signs: empty is that of the text, `panels` that of the panel each of them leads to, and then there are
    /// `accent` and `#rrggbb`.
    pub colour: String,
    /// Each of them lies on something round of its own.
    pub plates: bool,
    /// Next to the speaker, how loud it is, and next to the sign of the network, what that is called.
    pub volume_percent: bool,
    pub network_name: bool,
}
impl Status {
    /// With so much left a battery is low.
    pub const LOW: u8 = 20;
    pub const SIZE: (f32, f32) = (80.0, 140.0);
    pub const SPACE: (f32, f32) = (50.0, 200.0);
    /// Both for a place on their sliders. They move in steps, so that a whole number is easy to hit.
    pub fn size_at(v: f32) -> f32 {
        ((Self::SIZE.0 + (Self::SIZE.1 - Self::SIZE.0) * v) / 5.0).round() * 5.0
    }
    pub fn space_at(v: f32) -> f32 {
        ((Self::SPACE.0 + (Self::SPACE.1 - Self::SPACE.0) * v) / 10.0).round() * 10.0
    }
    pub fn shows(&self, s: Symbol) -> bool {
        !self.hidden.contains(&s)
    }
    pub fn show(&mut self, s: Symbol, on: bool) {
        self.hidden.retain(|x| *x != s);
        if !on {
            self.hidden.push(s);
        }
    }
    /// Whether that is on the island as soon as it has something to tell.
    pub fn wants(&self, p: Piece) -> bool {
        match p {
            Piece::Keyboard => self.keyboard != Shows::Never,
            Piece::Devices => self.devices,
            // They stand together, and one of them is enough.
            Piece::Clock => self.shows(Symbol::Clock) || self.date != DateShows::Off,
            p => p.symbol().map_or_else(|| self.order.contains(&p), |s| self.shows(s)),
        }
    }
    /// Put it there, or take it away. A new button is the last one, before the time if that stands at the end.
    pub fn bring(&mut self, p: Piece, on: bool) {
        if self.wants(p) == on {
            return;
        }
        match p {
            Piece::Keyboard => self.keyboard = if on { Shows::Auto } else { Shows::Never },
            Piece::Devices => self.devices = on,
            Piece::Clock if !on => {
                self.show(Symbol::Clock, false);
                self.date = DateShows::Off;
            }
            p => match p.symbol() {
                Some(s) => self.show(s, on),
                None if on => self.order.insert(self.order.len() - (self.order.last() == Some(&Piece::Clock)) as usize, p),
                None => self.order.retain(|x| *x != p),
            },
        }
    }
    /// These two change places.
    pub fn swap(&mut self, a: Piece, b: Piece) {
        let at = |p: Piece| self.order.iter().position(|x| *x == p);
        if let (Some(a), Some(b)) = (at(a), at(b)) {
            self.order.swap(a, b);
        }
    }
    /// Move it, so that it stands right before that one, or after that one.
    pub fn move_to(&mut self, p: Piece, beside: Piece, after: bool) {
        if p == beside || !self.order.contains(&p) {
            return;
        }
        let mut order = self.order.clone();
        order.retain(|x| *x != p);
        if let Some(at) = order.iter().position(|x| *x == beside) {
            order.insert(at + after as usize, p);
            self.order = order;
        }
    }
    fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.order.retain(|p| !matches!(p, Piece::Tile(Tile::Network | Tile::Sound)) && seen.insert(*p));
        // What is not in the list has the place it had at first: right after what came before it there.
        let mut before = None;
        for p in Piece::OWN {
            if !self.order.contains(&p) {
                let at = before.and_then(|b| self.order.iter().position(|x| *x == b)).map_or(0, |i| i + 1);
                self.order.insert(at, p);
            }
            before = Some(p);
        }
        for (v, (least, most)) in [(&mut self.size, Self::SIZE), (&mut self.space, Self::SPACE)] {
            *v = if v.is_finite() { (*v).between(least, most).round() } else { 100.0 };
        }
        if !matches!(self.colour.as_str(), "" | Look::ACCENT | Look::EACH) && Color::parse(&self.colour).is_none() {
            self.colour.clear();
        }
    }
    /// Is the language of the keyboard worth a place, with these layouts to choose from? One that writes in two ways is
    /// enough.
    pub fn names_keyboard(&self, layouts: &[isize]) -> bool {
        match self.keyboard {
            Shows::Auto => layouts.len() > 1 || layouts.iter().any(|l| crate::keyboard::writes_two_ways(*l)),
            Shows::Always => true,
            Shows::Never => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PillCfg {
    pub at_rest: AtRest,
    /// For `AtRest::Words`. Empty: the greeting.
    pub words: String,
    /// Show the brightness, and not the bubble of Windows.
    pub brightness: bool,
    /// Caps Lock, Num Lock and another sound output show for a moment.
    pub changes: bool,
    pub music: bool,
    /// Players whose music it leaves out, by the names Windows has for them.
    pub quiet: Vec<String>,
    /// Keys for the music while it is pointed at.
    pub keys: bool,
    /// A line that shows how far the song is.
    pub progress: bool,
    /// A click on the music opens the player alone, not all of Home.
    pub player: bool,
    /// The words of the song, line by line. They come from the internet.
    pub lyrics: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickCfg {
    /// Those that are shown, in their order.
    #[serde(deserialize_with = "known")]
    pub tiles: Vec<Tile>,
    /// Write on the sliders how far they are.
    pub percent: bool,
    /// The brightness slider sets every screen, and not only the one it is on.
    pub all_screens: bool,
    /// Play the sound of Windows when the volume slider is let go.
    pub chime: bool,
    /// What can be pulled out, while there is something.
    pub drives: bool,
}

impl QuickCfg {
    pub fn toggle(&mut self, t: Tile) {
        if self.tiles.contains(&t) {
            self.tiles.retain(|x| *x != t);
        } else {
            self.tiles.push(t);
        }
    }
    /// Change places with the one before or after it. Wide ones and small ones stand apart.
    pub fn step(&mut self, t: Tile, back: bool) {
        let alike: Vec<usize> = (0..self.tiles.len()).filter(|i| self.tiles[*i].wide() == t.wide()).collect();
        let Some(n) = alike.iter().position(|i| self.tiles[*i] == t) else { return };
        if let Some(to) = if back { n.checked_sub(1) } else { Some(n + 1) }.and_then(|m| alike.get(m)) {
            self.tiles.swap(alike[n], *to);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    /// The pill shows a new song for a moment, whatever else it has to say.
    pub new_songs: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub memos: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// The break that starts by itself afterwards; 0 for none.
    pub break_minutes: i64,
    /// Minutes on the two buttons for a timer.
    pub timers: [i64; 2],
    /// So many minutes before an event the pill tells; 0 for never.
    pub remind_minutes: i64,
    /// Ring when a timer ends, instead of a short sound.
    pub ring: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
    /// How clean the air is, too.
    pub air: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    /// The address of a search of one's own, with `%s` in it.
    pub own: String,
    pub files: bool,
    /// Ask the program Everything for them while it is running.
    pub everything: bool,
    /// The Windows key and the button open the Start menu of Windows.
    pub windows_start: bool,
    pub start_at: StartAt,
    pub start_size: StartSize,
    pub pinned: bool,
    pub recent: bool,
    /// Keep the calculations that were done.
    pub sums: bool,
    /// Answer `5 mi in km`.
    pub units: bool,
    /// Find our own settings by what they are called.
    pub settings: bool,
    /// Buttons for the user's own folders at the bottom of Start.
    pub places: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    pub apps_as: AppsAs,
    /// The list has the folders of the Start menu of Windows.
    pub folders: bool,
    /// App ids that are not among them; the search still finds those.
    pub hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    /// Quiet while others can see the screen.
    pub quiet_shared: bool,
    /// New ones are told. The name is from when an island of its own did that.
    pub in_pill: bool,
    /// Where, while the bar is in sight, and where while it is not.
    pub place: Perch,
    pub place_hidden: Perch,
    /// Keep the banners of Windows off the screen meanwhile.
    pub only_ours: bool,
    /// Tell about a window that flashes, too.
    pub flashing: bool,
    /// Which screens, while the bar is on every one.
    pub screen: TellOn,
    pub codes: bool,
    /// Also over a video or a game.
    pub over_full: bool,
    pub seconds: u32,
    /// Those of T3 Code.
    pub agents: Agents,
    /// The sessions of GitHub Copilot, and those of OpenCode.
    pub copilot: Agents,
    pub opencode: Agents,
    /// Screenshots wait on the island of the date for a moment, to be dragged somewhere.
    pub shots: bool,
    /// For how long, 0 until somebody puts it away.
    pub shot_seconds: u32,
    pub muted: Vec<String>,
    /// Apps whose flashing means nothing. Their notifications still count.
    pub no_flash: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

/// Where a message shows, on the screen with the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Perch {
    /// On the bar, in the island of the date. A bar out of sight comes out for it.
    #[default]
    Bar,
    TopLeft,
    Top,
    TopRight,
    BottomLeft,
    Bottom,
    BottomRight,
}
impl Perch {
    pub const ALL: [Perch; 7] = [Perch::Bar, Perch::TopLeft, Perch::Top, Perch::TopRight, Perch::BottomLeft, Perch::Bottom, Perch::BottomRight];
    pub fn top(self) -> bool {
        matches!(self, Perch::TopLeft | Perch::Top | Perch::TopRight)
    }
    /// How far along the edge: 0 at the left, 1 at the right.
    pub fn along(self) -> f32 {
        match self {
            Perch::TopLeft | Perch::BottomLeft => 0.0,
            Perch::Bar | Perch::Top | Perch::Bottom => 0.5,
            Perch::TopRight | Perch::BottomRight => 1.0,
        }
    }
}

/// The windows that come back; see `desk`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeskCfg {
    /// Write down what is open and where.
    pub remember: bool,
    /// Ask after a restart whether to open it again.
    pub offer: bool,
}

/// Windows that share a screen; see `tiles`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TilesCfg {
    /// Between two windows, in device-independent pixels.
    pub gap: u32,
    /// Between them and the edges of the screen. As long as nobody has said that, it is the same.
    pub edge: Option<u32>,
    /// Ids of apps whose windows stay where they are.
    pub free: Vec<String>,
    /// They glide to their places.
    pub glide: bool,
    /// The colour of the line around the one in front: `""` for that of everything active, or `TilesCfg::NO_LINE`.
    pub outline: String,
    /// How much of that line there is to see, from `LINE_LEAST` to 1, and how thick it is.
    pub outline_part: f32,
    pub outline_width: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    /// Read what is written in copied pictures.
    pub written: bool,
    /// Offer to let a copied picture float above everything.
    pub float: bool,
    /// Leave out what looks like a key, a token or a private key.
    pub skip_secrets: bool,
    /// Days after which it is forgotten, except for what is kept; 0 for never.
    pub forget_days: u32,
    /// How many texts and files are remembered; pictures are fewer, see `Stash::pictures`.
    pub remember: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Ask Claude Code itself, which starts it for a moment. The same for Codex.
    pub ask_claude: bool,
    pub ask_codex: bool,
    /// Read what Orca writes down.
    pub orca: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    /// The session and the week next to each other, whatever `number` says.
    pub both: bool,
    pub count: Count,
    pub detail: Detail,
    /// In the panel one card for each service, with its accounts in short lines.
    pub grouped: bool,
    pub warn: bool,
    /// Which news of Claude there is a word about, and a light on its island until somebody has looked.
    pub tell: Agents,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Showing>,
}

impl General {
    pub const SIZE_MIN: f32 = 70.0;
    pub const SIZE_MAX: f32 = 150.0;
    /// The size for a place on the slider. It moves in steps, so that a whole number is easy to hit.
    pub fn size_at(v: f32) -> f32 {
        ((Self::SIZE_MIN + (Self::SIZE_MAX - Self::SIZE_MIN) * v) / 5.0).round() * 5.0
    }
}
impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: 100.0,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            alt_tab_shows: AltTab::Pictures,
            media_keys: true,
            clock: Clock::Auto,
            week: Week::Auto,
            calendar: Calendar::Gregorian,
            second_calendar: Calendar::Off,
            welcomed: false,
            updates: true,
            window: [0.0; 2],
        }
    }
}
impl Look {
    pub const TINT: f32 = 0.78;
    pub const PANELS: f32 = 0.94;
    pub const TINT_MIN: f32 = 0.0;
    pub const CORNERS_MAX: f32 = 150.0;
    /// See-through glass neither blurs what lies behind nor holds back its light. So a panel of it has at least as much colour as it
    /// takes to read what is on it in front of a white page, without a shadow.
    pub const CLEAR_LEAST: f32 = 0.75;
    pub fn panels_least(&self) -> f32 {
        if self.glass == Glass::Clear {
            Self::CLEAR_LEAST
        } else {
            Self::TINT_MIN
        }
    }
    /// How much colour there is in the glass of the panels. What was chosen for another kind of glass is kept for that one.
    pub fn deep(&self) -> f32 {
        self.panels.max(self.panels_least())
    }
    /// What it says for no colour but in small things.
    pub const NEUTRAL: &str = "neutral";
    /// And for a colour of its own for each panel. Up to version 6 this was "each" and nobody had to choose it, so that word is
    /// no choice.
    pub const EACH: &str = "panels";
    /// The typeface that comes along. Without a name it is that of Windows.
    pub const INTER: &str = "Inter";
    /// What it says for glass in the colour of the accent.
    pub const ACCENT: &str = "accent";
    /// The typeface, if it is neither ours nor that of Windows.
    pub fn another_font(&self) -> &str {
        if self.font == Self::INTER {
            ""
        } else {
            &self.font
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            glass: Glass::Live,
            tint: Look::TINT,
            panels: Look::PANELS,
            glass_colour: String::new(),
            corners: 100.0,
            border: Border::Normal,
            accent: Look::NEUTRAL.into(),

            pointers: Pointers::Windows,
            pointer_size: PointerSize::Normal,
            font: String::new(),
            animations: Animations::Windows,
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            saving: Saving::Windows,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            beside: Edge::Top,
            order: vec![Disk, Memory, Cpu, Apps, Ai, Discord, Status],
            left: vec![],
            right: vec![],
            locked: false,
            status_bar: false,
            all_screens: true,
            screens: BTreeMap::new(),
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            hold: true,
            hold_for: Hold::Briefly,
            edge_glow: true,
            line: false,
            on_alert: false,
            reserve_space: true,
            distance: 8.0,
            backing: Backing::Off,
            icon_size: 26.0,
            start_sign: StartSign::Mark,
            start_colour: String::new(),
            magnify: true,
            growth: 1.4,
            hop: true,
            round_icons: false,
            recycle_bin: false,
            middle_click_closes: false,
            numbers: true,
            several: Several::Next,
            wheel: Wheel::Volume,
            marks: Marks::Dots,
            recent: 0,
            titles: false,
            labels: true,
            jumps: true,
            badges: true,
            previews: Previews::Always,
            peek: false,
            meters: Meters::Full,
            disk: DiskShows::Free,
            drive: String::new(),
            adapter: String::new(),
            bits: false,
            desktops: Desks::Dots,
            scrolling: Scrolling::Volume,
            gpu: GpuShows::Load,
            card: String::new(),
            pins: None,
            hidden_apps: vec![],
            always_show: vec![],
            icons: BTreeMap::new(),
            start_button: true,
            profiles: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            tray_order: vec![],
            by_tray: vec![],
            tray_hidden: vec![],
            tray_arrow: false,
        }
    }
}
impl Default for StatusBar {
    fn default() -> Self {
        use Sign::*;
        let mut signs = Sides::default();
        (signs[LEFT], signs[RIGHT]) = (vec![Mark, App, Title], vec![Home, Weather, Quick, Clock]);
        Self {
            signs,
            height: Self::HEIGHT,
            own_glass: false,
            glass: Glass::Live,
            glass_colour: String::new(),
            tint: Look::TINT,
            isles: Isles::None,
            isles_tint: 0.6,
            all_screens: true,
            hide: Hide::Never,
            reserve_space: true,
            date_in_bar: true,
        }
    }
}
impl Default for QuickCfg {
    fn default() -> Self {
        use Tile::*;
        Self {
            tiles: vec![Network, Bluetooth, Sound, Power, Quiet, Focus, Theme, Screenshot, ColourPicker, NightLight, Cast, Accessibility],
            percent: false,
            all_screens: false,
            chime: false,
            drives: true,
        }
    }
}
impl Default for Status {
    fn default() -> Self {
        Self {
            seconds: false,
            date: DateShows::Day,
            two_lines: false,
            // The way to Home is right next to it.
            calendar: true,
            hidden: vec![],
            battery_percent: Percentage::Always,
            devices: false,
            keyboard: Shows::Auto,
            keyboard_pill: true,
            order: Piece::OWN.into(),
            click: Opens::Quick,
            size: 100.0,
            space: 100.0,
            colour: String::new(),
            plates: false,
            volume_percent: false,
            network_name: false,
        }
    }
}
impl Default for PillCfg {
    fn default() -> Self {
        Self { at_rest: AtRest::Nothing, words: String::new(), brightness: true, changes: false, music: true, quiet: vec![], keys: true, progress: false, player: false, lyrics: false }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            media: true,
            new_songs: false,
            timer: true,
            stash: true,
            todo: true,
            memos: true,
            notifications: true,
            calendar: true,
            focus_minutes: 25,
            break_minutes: 0,
            timers: [5, 15],
            remind_minutes: 0,
            ring: false,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius, air: false }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self {
            engine: Engine::Google,
            own: String::new(),
            files: true,
            sums: true,
            units: true,
            settings: true,
            everything: false,
            windows_start: false,
            start_at: StartAt::Pill,
            start_size: StartSize::Normal,
            pinned: true,
            recent: true,
            places: false,
            all_apps: true,
            apps_as: AppsAs::Grid,
            folders: false,
            hidden: vec![],
        }
    }
}
impl Alerts {
    pub fn of(&self, by: Maker) -> Agents {
        match by {
            Maker::T3 => self.agents,
            Maker::Copilot => self.copilot,
            Maker::OpenCode => self.opencode,
        }
    }
    pub fn any_agents(&self) -> bool {
        Maker::ALL.iter().any(|m| self.of(*m) != Agents::Off)
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            quiet_shared: true,
            in_pill: true,
            place: Perch::Bar,
            place_hidden: Perch::Bar,
            only_ours: false,
            flashing: false,
            screen: TellOn::All,
            codes: true,
            over_full: false,
            seconds: 6,
            agents: Agents::Off,
            copilot: Agents::Off,
            opencode: Agents::Off,
            shots: true,
            shot_seconds: 12,
            muted: vec![],
            no_flash: vec![],
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for DownloadsCfg {
    fn default() -> Self {
        DownloadsCfg { follow: true, tell: true, folder: String::new() }
    }
}
impl Default for MailCfg {
    fn default() -> Self {
        MailCfg { tell: true, boxes: vec![] }
    }
}
impl Default for PhoneCfg {
    fn default() -> Self {
        PhoneCfg { on: false, name: String::new(), tell: true }
    }
}
impl Default for DeskCfg {
    fn default() -> Self {
        DeskCfg { remember: true, offer: true }
    }
}
impl TilesCfg {
    pub const GAP_MAX: u32 = 64;
    pub const NO_LINE: &str = "none";
    pub const LINE_LEAST: f32 = 0.05;
    pub const LINE_MAX: f32 = 8.0;
    pub fn at_edges(&self) -> u32 {
        self.edge.unwrap_or(self.gap)
    }
    /// The space at the edges of the screen stays what it is.
    pub fn set_gap(&mut self, gap: u32) {
        (self.edge, self.gap) = (Some(self.at_edges()), gap);
    }
    /// The line that Windows draws is one pixel wide, and nothing shines through it. What there is to see of the line, and
    /// how thick it is, if that is not enough.
    pub fn own_line(&self) -> Option<(f32, f32)> {
        (self.outline != Self::NO_LINE && (self.outline_part < 1.0 || self.outline_width > 1.0)).then_some((self.outline_part, self.outline_width))
    }
}
impl Default for TilesCfg {
    fn default() -> Self {
        TilesCfg { gap: 8, edge: None, free: vec![], glide: true, outline: String::new(), outline_part: 1.0, outline_width: 1.0 }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, written: true, float: true, skip_secrets: true, forget_days: 0, remember: Stash::OTHERS }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            t3: true,
            claude: true,
            codex: true,
            ask_claude: false,
            ask_codex: false,
            orca: false,
            sources: vec![],
            number: Number::Fullest,
            both: false,
            count: Count::Left,
            detail: Detail::Rings,
            grouped: false,
            warn: true,
            tell: Agents::Needed,
            accounts: BTreeMap::new(),
        }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
/// The signs of the status bar are lists in a list, which would be lost as a whole for one name that no sign has any more.
fn known_signs(mut t: toml::Table) -> toml::Table {
    let signs = t.get_mut("status").and_then(|s| s.get_mut("signs")).and_then(|s| s.as_array_mut());
    for side in signs.into_iter().flatten().filter_map(|s| s.as_array_mut()) {
        side.retain(|i| i.clone().try_into::<Sign>().is_ok());
    }
    t
}

impl Config {
    /// Settings as Smooth writes them, in the words of this program: what is `status` there is the island of the date, and here
    /// the bar along the top.
    pub fn adopt(text: &str) -> String {
        let Ok(mut t) = text.parse::<toml::Table>() else { return text.into() };
        if let Some(date) = t.remove("status") {
            t.insert("date".into(), date);
        }
        t.to_string()
    }
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        let t = known_signs(t);
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest. A list only loses the entries that do not.
            let one = |k: &str, v: &toml::Value| toml::Value::Table(toml::Table::from_iter([(k.to_string(), v.clone())]));
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let fits = |v: &toml::Value| one(key, v).try_into::<T>().is_ok();
                let mut val = val.clone();
                if !fits(&val) {
                    match &mut val {
                        toml::Value::Array(a) => a.retain(|x| fits(&toml::Value::Array(vec![x.clone()]))),
                        toml::Value::Table(t) => t.retain(|k, x| fits(&one(k, x))),
                        _ => continue,
                    }
                    // With nothing left it says nothing.
                    if val.as_array().is_some_and(|a| a.is_empty()) || !fits(&val) {
                        continue;
                    }
                }
                good.insert(key.clone(), val);
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            switcher: section(&t, "switcher"),
            quick: section(&t, "quick"),
            status: section(&t, "status"),
            date: section(&t, "date"),
            pill: section(&t, "pill"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            desk: section(&t, "desk"),
            tiles: section(&t, "tiles"),
            memos: section(&t, "memos"),
            downloads: section(&t, "downloads"),
            mail: section(&t, "mail"),
            phone: section(&t, "phone"),
            discord: section(&t, "discord"),
            keys: section(&t, "keys"),
            tools: section(&t, "tools"),
        };
        if t.get("status").is_some_and(|s| s.get("glass").is_none()) {
            // From when only its transparency was its own.
            c.status.glass = c.look.glass;
        }
        if t.get("look").is_some_and(|l| l.get("glass_colour").is_none()) {
            // Written before the glass had a colour, or by Smooth. Its values were chosen for another look.
            let Look { theme, glass, tint, accent, .. } = Look::default();
            c.look = Look { theme, glass, tint, accent, ..c.look };
        }
        if t.get("discord").is_none_or(|d| d.get("window").is_none()) {
            // Written before calls did without an application. Their island is only to be seen during one.
            c.bar.bring(Island::Discord);
        }
        // Groups of shortcuts could once be switched off together. Each can go without keys by itself, so that is what is left of it.
        for (part, name, all) in [
            ("general", "clips_key", &[Does::Clips][..]),
            ("general", "own_keys", &[Does::Sums, Does::Todo, Does::Mail, Does::Downloads, Does::Memos, Does::Phone, Does::Call, Does::Mute]),
            ("desk", "keys", &[Does::Space]),
            ("tiles", "keys", &[Does::Tile, Does::TileWay, Does::Focus, Does::Swap, Does::Size]),
        ] {
            if t.get(part).and_then(|p| p.get(name)).and_then(|v| v.as_bool()) == Some(false) {
                for d in all {
                    c.keys.own.entry(d.key().into()).or_default();
                }
            }
        }
        // Up to 0.6 there was one row, and at its end the button for the desktop went to the corner by itself.
        if t.get("bar").is_some_and(|b| b.get("right").is_none()) && c.bar.order.last() == Some(&Island::ShowDesktop) {
            c.bar.put(Island::ShowDesktop, Some(Zone::Right));
        }
        // Up to 0.6 a week began on Monday or on Sunday, whatever Windows said.
        if let Some(monday) = t.get("general").filter(|g| g.get("week").is_none()).and_then(|g| g.get("week_starts_monday")?.as_bool()) {
            c.general.week = if monday { Week::Monday } else { Week::Sunday };
        }
        // Up to 1.1 the wheel over an app was a switch for its volume.
        if t.get("bar").and_then(|b| b.get("wheel_on_apps")).and_then(|v| v.as_bool()) == Some(false) {
            c.bar.wheel = Wheel::Nothing;
        }
        c.repair();
        c
    }
    /// Whether that is on the bar, or as a sign on the status bar.
    pub fn shows(&self, i: Island) -> bool {
        self.bar.zone(i).is_some() || self.bar.status_bar && self.status.signs.iter().flatten().any(|s| s.island() == Some(i))
    }
    /// Without ours, those of Windows are all there is.
    pub fn hides_banners(&self) -> bool {
        self.alerts.in_pill && self.alerts.only_ours
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes || self.ai.tell != Agents::Off && self.shows(Island::Ai)
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        if !Calendar::MAIN.contains(&self.general.calendar) {
            self.general.calendar = Calendar::Gregorian;
        }
        let size = &mut self.general.size;
        *size = if size.is_finite() { size.clamp(General::SIZE_MIN, General::SIZE_MAX).round() } else { 100.0 };
        self.bar.repair();
        let mut seen = std::collections::HashSet::new();
        self.quick.tiles.retain(|t| seen.insert(*t));
        if let Some(pins) = &mut self.bar.start_pins {
            pins.repair();
        }
        self.status.repair();
        self.date.repair();
        let mut seen = std::collections::HashSet::new();
        self.mail.boxes.retain(|b| !b.server.trim().is_empty() && crate::mail::domain(&b.address).is_some() && seen.insert(b.address.trim().to_lowercase()));
        self.discord.app = crate::discord::app_id(&self.discord.app).unwrap_or_default();
        self.tiles.gap = self.tiles.gap.min(TilesCfg::GAP_MAX);
        self.tiles.edge = self.tiles.edge.map(|e| e.min(TilesCfg::GAP_MAX));
        for (v, least, most) in [(&mut self.tiles.outline_part, TilesCfg::LINE_LEAST, 1.0), (&mut self.tiles.outline_width, 1.0, TilesCfg::LINE_MAX)] {
            *v = if v.is_finite() { v.max(least).min(most) } else { 1.0 };
        }
        self.keys.own.retain(|_, keys| keys.is_empty() || crate::keys::Chord::parse(keys).is_some());
        for (v, usual) in [(&mut self.look.tint, Look::TINT), (&mut self.look.panels, Look::PANELS)] {
            *v = if v.is_finite() { v.clamp(Look::TINT_MIN, 1.0) } else { usual };
        }
        self.look.corners = if self.look.corners.is_finite() { self.look.corners.clamp(0.0, Look::CORNERS_MAX).round() } else { 100.0 };
        if !matches!(self.bar.start_colour.as_str(), "" | Look::NEUTRAL) && Color::parse(&self.bar.start_colour).is_none() {
            self.bar.start_colour.clear();
        }
        if !matches!(self.tiles.outline.as_str(), "" | TilesCfg::NO_LINE) && Color::parse(&self.tiles.outline).is_none() {
            self.tiles.outline.clear();
        }
        if !matches!(self.look.accent.as_str(), "" | "windows" | Look::NEUTRAL | Look::EACH) && Color::parse(&self.look.accent).is_none() {
            self.look.accent = Look::NEUTRAL.into();
        }
        // What versions up to 1.1 wrote for that of Windows.
        if self.look.font == "Segoe UI Variable" {
            self.look.font.clear();
        }
        if self.look.glass_colour != Look::ACCENT && Color::parse(&self.look.glass_colour).is_none() {
            self.look.glass_colour.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        for v in &mut self.general.window {
            *v = if v.is_finite() { v.clamp(-10_000.0, 10_000.0).round() } else { 0.0 };
        }
        self.alerts.shot_seconds = self.alerts.shot_seconds.min(600);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.home.break_minutes = self.home.break_minutes.clamp(0, 60);
        self.home.remind_minutes = self.home.remind_minutes.clamp(0, 24 * 60);
        self.home.timers = self.home.timers.map(|m| m.clamp(1, 180));
        self.feeds.remember = self.feeds.remember.clamp(10, 1000);
    }
    /// The settings after somebody else changed the file. `None` while it is not whole: an editor may be halfway through, and a slip
    /// must not throw away what is in use.
    pub fn changed(text: &str) -> Option<Config> {
        let t = text.trim_start_matches('\u{feff}');
        (!t.trim().is_empty() && t.parse::<toml::Table>().is_ok()).then(|| Config::parse(t))
    }
    /// Settings from a file that the user picked. `None` if there are none in it, so that a wrong file does not reset everything.
    pub fn given(text: &str) -> Option<Config> {
        let t: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
        let ours = toml::Table::try_from(Config::default()).ok()?;
        t.iter().any(|(k, v)| v.is_table() && ours.contains_key(k)).then(|| Config::parse(text.trim_start_matches('\u{feff}')))
    }
    /// The same with one thing changed, written like `status.date="full"`.
    pub fn with(&self, change: &str) -> Option<Config> {
        let mut t = toml::Table::try_from(self).ok()?;
        let new = change.parse::<toml::Table>().ok()?;
        for (section, keys) in new {
            t.get_mut(&section)?.as_table_mut()?.extend(keys.try_into::<toml::Table>().ok()?);
        }
        Some(Config::parse(&t.to_string()))
    }
    /// The same with these keys as they are at first. They are written like `bar.hide`.
    pub fn reset(&self, keys: &[&str]) -> Config {
        let (Ok(mut t), Ok(first)) = (toml::Table::try_from(self), toml::Table::try_from(Config::default())) else { return self.clone() };
        for (section, key) in keys.iter().filter_map(|k| k.split_once('.')) {
            let Some(part) = t.get_mut(section).and_then(|s| s.as_table_mut()) else { continue };
            match first.get(section).and_then(|s| s.get(key)) {
                Some(v) => part.insert(key.into(), v.clone()),
                None => part.remove(key),
            };
        }
        let mut c = Config::parse(&t.to_string());
        if keys.contains(&"bar.order") {
            c.keep_islands();
        }
        c
    }
    /// The islands of the beginning in their places, and those of what has been set up since.
    pub fn reset_layout(&mut self) {
        self.bar.reset_layout();
        self.keep_islands();
    }
    /// What is pinned stays, as do the mailboxes and the phone, and all of that has to be somewhere.
    fn keep_islands(&mut self) {
        self.bar.place_tray();
        let set_up = [(Island::Mail, !self.mail.boxes.is_empty()), (Island::Phone, self.phone.on)];
        set_up.into_iter().filter(|i| i.1).for_each(|i| self.bar.bring(i.0));
    }
    /// Look into this mailbox, in place of what was known about the same address. The first one brings its island along.
    pub fn add_mailbox(&mut self, b: MailBox) {
        let same = |x: &MailBox| x.address.eq_ignore_ascii_case(&b.address);
        match self.mail.boxes.iter().position(same) {
            Some(i) => self.mail.boxes[i] = b,
            None => {
                if self.mail.boxes.is_empty() {
                    self.bar.bring(Island::Mail);
                }
                self.mail.boxes.push(b);
            }
        }
    }
    pub fn drop_mailbox(&mut self, address: &str) {
        self.mail.boxes.retain(|b| !b.address.eq_ignore_ascii_case(address));
        if self.mail.boxes.is_empty() {
            self.bar.put(Island::Mail, None);
        }
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    /// What the settings file says.
    pub fn text(&self) -> std::io::Result<String> {
        toml::to_string_pretty(self).map_err(std::io::Error::other)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::store::write_atomic(path, self.text()?.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_that_are_gone_do_no_harm() {
        let c = Config::parse("[look]\nshadows = \"panels\"\nglass_colour = \"\"\nglass = \"clear\"\n[status]\nshadow = false\nown_glass = true\ntint = 0.4\n");
        assert_eq!((c.look.glass, c.status.own_glass, c.status.tint), (Glass::Clear, true, 0.4));
        assert_eq!(c.status.glass, Glass::Clear, "the status bar looks as it did");
    }
    #[test]
    fn a_reset_touches_only_what_it_names() {
        let mut c = Config::default();
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.tray_pins = vec!["vpn".into()];
        (c.bar.hide, c.bar.icon_size, c.look.tint) = (Hide::Always, 30.0, 0.9);
        let new = c.reset(&["bar.hide", "look.tint"]);
        assert_eq!(new, Config { look: Look { tint: Look::default().tint, ..c.look.clone() }, bar: Bar { hide: Bar::default().hide, ..c.bar.clone() }, ..c.clone() });
        assert_eq!(c.reset(&["bar.pins", "bar.none", "none.at_all"]).bar.pins, None);
        assert_eq!((c.bar.zone(Island::Tray), c.reset(&["bar.order"]).bar.zone(Island::Tray)), (None, Some(Zone::Middle)));
    }
    #[test]
    fn timers_of_ones_own_stay_sensible() {
        let c = Config::parse("[home]\nbreak_minutes = 999\ntimers = [0, 45]\n");
        assert_eq!((c.home.break_minutes, c.home.timers, c.home.focus_minutes), (60, [1, 45], 25));
    }
    #[test]
    fn tiles_from_another_version_do_not_take_the_others_along() {
        use Tile::*;
        let c = Config::parse("[quick]\ntiles = [\"sound\", \"teleport\", \"night-light\", 7, \"sound\"]");
        assert_eq!(c.quick.tiles, [Sound, NightLight]);
        assert_eq!(Config::parse("[quick]\ntiles = []").quick.tiles, []);
        assert_eq!(Config::parse("[quick]\ntiles = 3").quick, QuickCfg::default());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn a_tile_changes_places_only_with_its_like() {
        use Tile::*;
        let mut q = QuickCfg { tiles: vec![Network, Quiet, Sound, Focus], ..Default::default() };
        q.step(Sound, true);
        assert_eq!(q.tiles, [Sound, Quiet, Network, Focus]);
        q.step(Quiet, false);
        assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        // The first and the last have nobody there, and one that is not shown has no place.
        for (t, back) in [(Sound, true), (Network, false), (Quiet, false), (Cast, true)] {
            q.step(t, back);
            assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        }
        q.toggle(Focus);
        q.toggle(Cast);
        assert_eq!(q.tiles, [Sound, Network, Quiet, Cast]);
    }
    #[test]
    fn a_drive_that_is_gone_can_come_back() {
        let shown = |bar: &str, all: &'static str| {
            let bar = Config::parse(&format!("[bar]\ndrive = '{bar}'")).bar;
            bar.drives(&all.chars().collect::<Vec<_>>(), |d| *d).iter().collect::<String>()
        };
        assert_eq!([shown("", "ACD"), shown("D", "ACD"), shown("all", "ACD")], ["A", "D", "ACD"]);
        assert_eq!([shown("X", "ACD"), shown("Data", "CD"), shown("D", ""), shown("", "")], ["A", "C", "", ""]);
    }
    #[test]
    fn a_program_stands_in_for_one_of_windows() {
        let all = [Tool::TaskManager, Tool::Files, Tool::Settings];
        assert!(all.iter().all(|t| Config::default().tools.chosen(*t).is_none()));
        let mut c = Config::parse("[tools]\ntask_manager = ' \"C:\\Tools\\Tasks.exe\" '\nfile_manager = '\"\"'\nsettings = 5");
        assert_eq!(all.map(|t| c.tools.chosen(t)), [Some(r"C:\Tools\Tasks.exe"), None, None]);
        *c.tools.slot(Tool::Settings) = r"D:\Set.exe".into();
        assert_eq!(c.tools.chosen(Tool::Settings), Some(r"D:\Set.exe"));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn knows_what_a_program_can_stand_in_for() {
        let of = |t, folder| Tool::of(t, folder).unzip();
        assert_eq!(of("ms-settings:display", false), (Some(Tool::Settings), Some("ms-settings:display".into())));
        assert_eq!(of(r"C:\Windows\System32\Taskmgr.exe", false), (Some(Tool::TaskManager), Some(String::new())));
        assert_eq!(of(r"C:\Windows\explorer.exe", false), (Some(Tool::Files), Some(String::new())));
        assert_eq!(of(r"C:\My things", true).1.as_deref(), Some(r#""C:\My things""#));
        assert_eq!(of(r"D:\", true).1.as_deref(), Some(r#""D:\\""#));
        for other in ["https://example.org/explorer.exe?", "ms-settings-connectabledevices:devicediscovery", r"C:\a.txt", "ms-gamebar:"] {
            assert_eq!(Tool::of(other, false), None, "{other}");
        }
    }
    #[test]
    fn one_thing_is_changed_and_the_rest_stays() {
        let c = Config::default().with("date.date = \"full\"").unwrap();
        assert_eq!(c.date, Status { date: DateShows::Full, ..Default::default() });
        assert_eq!((c.bar, c.general), Default::default());
        assert!(Config::default().with("nothing.date = 1").is_none() && Config::default().with("full").is_none());
    }
    #[test]
    fn symbols_stay_until_they_are_hidden() {
        let mut c = Config::parse("[date]\nseconds = true");
        assert!(Symbol::ALL.iter().all(|s| c.date.shows(*s)));
        c.date.show(Symbol::Sound, false);
        c.date.show(Symbol::Clock, false);
        c.date.show(Symbol::Clock, true);
        let c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((c.date.hidden, c.date.seconds), (vec![Symbol::Sound], true));
        assert_eq!(Config::parse("[date]\nhidden = [\"toaster\"]\nseconds = true").date, Status { seconds: true, ..Default::default() });
    }
    #[test]
    fn what_is_on_the_island_of_the_date_can_be_arranged() {
        use Piece::*;
        let again = |c: &Config| Config::parse(&toml::to_string_pretty(c).unwrap());
        // Written before it could: all of it is there, as it always was.
        let mut c = Config::parse("[date]\nseconds = true");
        assert_eq!(c.date.order, Piece::OWN);
        assert!(Piece::OWN.iter().all(|p| c.date.wants(*p) == (*p != Devices)) && Piece::buttons().all(|p| !c.date.wants(p)));
        // A new button comes before the time, which is the last. What is hidden only leaves for a while.
        let quiet = Tile(super::Tile::Quiet);
        c.date.bring(quiet, true);
        c.date.bring(Lock, true);
        c.date.bring(Lock, true);
        c.date.bring(Home, false);
        assert_eq!((c.date.order.len(), c.date.wants(Home), &c.date.hidden), (12, false, &vec![Symbol::Home]));
        assert_eq!(c.date.order[8..], [Battery, quiet, Lock, Clock]);
        assert_eq!(again(&c), c);
        c.date.bring(Home, true);
        c.date.bring(quiet, false);
        assert!(c.date.hidden.is_empty() && c.date.order[0] == Home && !c.date.wants(quiet) && !c.date.order.contains(&quiet));
        // With the time somewhere else it goes to the end.
        c.date.swap(Clock, Home);
        c.date.bring(quiet, true);
        assert_eq!((c.date.order[0], c.date.order.last()), (Clock, Some(&quiet)));
        c.date.swap(Clock, Tile(super::Tile::Vpn));
        assert_eq!(c.date.order[0], Clock);
        c.date.move_to(Sound, Clock, false);
        c.date.move_to(Weather, Sound, true);
        c.date.move_to(Memos, Sound, true);
        c.date.move_to(Sound, Sound, true);
        assert_eq!(c.date.order[..3], [Sound, Weather, Clock]);
        // The time and the date are one piece, and the language and the devices have settings of their own.
        for p in Piece::OWN.into_iter().chain(Piece::buttons()) {
            for on in [false, true, true, false, false, true] {
                c.date.bring(p, on);
                assert_eq!(c.date.wants(p), on, "{p:?}");
            }
        }
        assert_eq!((c.date.date, c.date.keyboard, c.date.devices), (DateShows::Off, Shows::Auto, true));
        assert_eq!(again(&c), c);
    }
    #[test]
    fn a_list_of_pieces_is_put_right() {
        use Piece::*;
        let order = |list: &str| Config::parse(&format!("[date]\norder = {list}")).date.order;
        assert_eq!(order("[]"), Piece::OWN);
        // Twice, unknown, or a tile of what has a sign already.
        let some = order(r#"["clock", "night-light", "clock", "teapot", 3, "night-light", "sound", "home"]"#);
        assert_eq!(some, [Clock, Tile(super::Tile::NightLight), Sound, Battery, Home, Weather, Keyboard, Devices, Microphone, Camera, Network]);
        let c = Config::parse("[date]\nsize = 1000.0\nspace = nan\ncolour = \"mud\"\nclick = \"own\"");
        assert_eq!((c.date.size, c.date.space, c.date.colour.as_str(), c.date.click), (140.0, 100.0, "", Opens::Own));
        assert_eq!(Config::parse("[date]\ncolour = \"#8bd5ca\"").date.colour, "#8bd5ca");
        assert_eq!([0.0, 0.32, 1.0].map(Status::size_at), [80.0, 100.0, 140.0]);
        assert_eq!([0.0, 0.35, 1.0].map(Status::space_at), [50.0, 100.0, 200.0]);
        // Every one of them has a name of its own in the file, and is found again by it.
        for p in Piece::OWN.into_iter().chain(Piece::buttons()) {
            let name = toml::Value::try_from(p).unwrap();
            assert_eq!(name.clone().try_into::<Piece>().unwrap(), p, "{name}");
        }
        assert!(Piece::buttons().all(|p| p.button()) && !Piece::OWN.iter().any(|p| p.button()));
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn a_file_that_is_not_whole_changes_nothing() {
        for t in ["", " \n", "[bar", "[bar]\nhide = "] {
            assert_eq!(Config::changed(t), None, "{t:?}");
        }
        assert_eq!(Config::changed("\u{feff}[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
        let c = Config::default();
        assert_eq!(Config::changed(&toml::to_string_pretty(&c).unwrap()), Some(c));
    }

    #[test]
    fn a_week_begins_as_before() {
        let week = |t: &str| Config::parse(t).general.week;
        assert_eq!([week(""), week("[general]\nweek_starts_monday = true"), week("[general]\nweek_starts_monday = false")], [Week::Auto, Week::Monday, Week::Sunday]);
        assert_eq!(week("[general]\nweek_starts_monday = true\nweek = \"saturday\""), Week::Saturday, "what was chosen since counts");
    }
    #[test]
    fn not_every_calendar_can_be_the_main_one() {
        let of = |main: &str| Config::parse(&format!("[general]\ncalendar = \"{main}\"\nsecond_calendar = \"chinese\"")).general;
        let read = ["persian", "chinese", "off", "maya"].map(|c| (of(c).calendar, of(c).second_calendar));
        assert_eq!(read, [Calendar::Persian, Calendar::Gregorian, Calendar::Gregorian, Calendar::Gregorian].map(|c| (c, Calendar::Chinese)));
    }
    #[test]
    fn a_file_of_another_program_holds_no_settings() {
        for t in ["", "[package]\nname = \"smooth\"", "bar = 3", "[bar"] {
            assert_eq!(Config::given(t), None, "{t:?}");
        }
        assert_eq!(Config::given("[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.always_show.push("chat".into());
        c.bar.profiles.insert("a".into(), Profile { name: "Work".into(), command: "\"C:\\b.exe\" --profile=2".into(), ..Default::default() });
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!((Config::parse("[bar]\nedge = \"top\"").bar.beside, Config::parse("[look]\nglass_colour = \"\"").look.pointers), (Edge::Top, Pointers::Windows));
        (c.bar.beside, c.bar.status_bar, c.look.pointers, c.look.pointer_size) = (Edge::Bottom, true, Pointers::Bright, PointerSize::Small);
        (c.bar.start_sign, c.bar.start_colour) = (StartSign::Magnifier, "#ff8800".into());
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.pins = Some(vec![]);
        assert!(Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.profiles.is_empty(), "nobody needs it any more");
    }

    #[test]
    fn a_status_bar_of_ones_own() {
        let of = |t: &str| Config::parse(t).status;
        assert_eq!(of("[bar]\nstatus_bar = true\n"), StatusBar::default(), "that of version 8");
        let mut c = Config::default();
        c.status.bring(Sign::Cpu, Some(RIGHT));
        c.status.bring(Sign::Cpu, Some(RIGHT));
        c.status.bring(Sign::Music, Some(crate::signs::MIDDLE));
        c.status.bring(Sign::Title, None);
        c.status.bring(Sign::Mark, Some(crate::signs::MIDDLE));
        assert_eq!(c.status.signs, [vec![Sign::App], vec![Sign::Music, Sign::Mark], vec![Sign::Cpu, Sign::Home, Sign::Weather, Sign::Quick, Sign::Clock]]);
        (c.status.height, c.status.own_glass, c.status.tint, c.status.hide) = (34.0, true, 0.4, Hide::Covered);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // A sign of a newer version, one that is there twice and numbers out of all reason.
        let s = of("[status]\nsigns = [[\"app\", \"moon\", \"app\"], [], [\"clock\", \"app\"]]\nheight = 900\ntint = nan\n");
        assert_eq!((s.signs, s.height, s.tint), ([vec![Sign::App], vec![], vec![Sign::Clock]], StatusBar::HEIGHT_MAX, Look::TINT));
        assert_eq!(of("[status]\nsigns = [[\"app\"]]\nheight = 30\n"), StatusBar { height: 30.0, ..Default::default() }, "that is not how it is written");
        assert_eq!(of("[status]\nsigns = [[], [], []]\n").signs, Sides::<Sign>::default(), "nothing at all may be on it");
    }
    #[test]
    fn space_and_outline_of_windows_to_the_pixel() {
        let of = |t: &str| Config::parse(t).tiles;
        // Before there were two of them, the space was the same everywhere, and Windows drew the line.
        let mut t = of("[tiles]\ngap = 4\noutline = \"#ffffff\"\n");
        assert_eq!((t.gap, t.at_edges(), t.own_line()), (4, 4, None));
        t.set_gap(11);
        assert_eq!((t.gap, t.at_edges()), (11, 4), "one does not take the other along");
        (t.edge, t.outline_part) = (Some(0), 0.35);
        assert_eq!(t.own_line(), Some((0.35, 1.0)));
        (t.outline_part, t.outline_width) = (1.0, 3.0);
        assert_eq!(t.own_line(), Some((1.0, 3.0)));
        let c = Config { tiles: t.clone(), ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        t.outline = TilesCfg::NO_LINE.into();
        assert_eq!(t.own_line(), None);
        let t = of("[tiles]\ngap = 900\nedge = 900\noutline_part = nan\noutline_width = -3\n");
        assert_eq!((t.gap, t.at_edges(), t.outline_part, t.outline_width), (64, 64, 1.0, 1.0));
    }
    #[test]
    fn it_greets_only_when_told_to() {
        assert_eq!(Config::parse("[pill]\nat_rest = \"fireworks\"").pill.at_rest, AtRest::Nothing);
        let mut c = Config::default();
        (c.pill.at_rest, c.pill.words) = (AtRest::Words, "Back at two".into());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn tray_icons_stay_where_they_are_dropped() {
        let mut b = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]").bar;
        let before = |k: &str| TrayDrop::Pin(Some(k.into()));
        b.drop_tray("a", &TrayDrop::Pin(None));
        assert!(b.tray_pins == ["a"] && b.zone(Island::Tray).is_some());
        b.drop_tray("b", &before("a"));
        b.drop_tray("c", &before("a"));
        b.drop_tray("a", &before("b"));
        assert_eq!(b.tray_pins, ["a", "b", "c"], "a pin moves");
        for nothing in [TrayDrop::Keep, before("c"), TrayDrop::Among("a".into())] {
            b.drop_tray("c", &nothing);
        }
        b.drop_tray("x", &TrayDrop::Out);
        assert_eq!(b.tray_pins, ["a", "b", "c"]);
        b.drop_tray("a", &TrayDrop::Out);
        assert_eq!(b.tray_pins, ["b", "c"]);
    }
    #[test]
    fn a_tray_icon_is_pinned_or_hidden() {
        let mut b = Config::default().bar;
        b.toggle_tray_pin("a");
        b.toggle_tray_pin("b");
        b.toggle_tray_hidden("a");
        assert!(b.tray_pins == ["b"] && b.tray_hidden == ["a"]);
        b.toggle_tray_pin("a");
        assert!(b.tray_pins == ["b", "a"] && b.tray_hidden.is_empty(), "whoever pins it wants to see it");
    }
    #[test]
    fn a_tray_icon_is_known_again_after_a_restart() {
        assert_eq!(tray_key("app:chat", 1), "app:chat:1");
        assert_eq!(tray_key("app:chat", 0xFFFF), "app:chat:65535");
        assert_eq!(tray_key("app:synth", 0x000A_04D2), tray_key("app:synth", 0x0021_0B3C), "the handle of a window");
        // What earlier versions have written down, with a number for every start.
        let c = Config::parse(
            r#"[bar]
            tray_pins = ["app:synth:656594", "app:chat:1", "guid:00000000000000000000000000656594", "app:synth:2165564"]
            tray_order = ["app:chat:2", "class:Some:Window:7340038"]
            tray_hidden = ["app:synth:99999", "app:chat:2", "app:old:88888"]"#,
        );
        assert_eq!(c.bar.tray_pins, ["app:synth:any", "app:chat:1", "guid:00000000000000000000000000656594"]);
        assert_eq!(c.bar.tray_order, ["app:chat:2", "class:Some:Window:any"]);
        assert_eq!(c.bar.tray_hidden, ["app:chat:2", "app:old:any"], "what is pinned is not hidden");
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]\n[discord]\nwindow = true");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn mailboxes_bring_their_island() {
        let of = |address: &str, server: &str| MailBox { address: address.into(), server: server.into(), user: String::new() };
        let mut c = Config::default();
        assert!(c.mail.tell && !c.bar.order.contains(&Island::Mail));
        c.add_mailbox(of("ada@example.org", "imap.example.org"));
        c.add_mailbox(of("bob@example.org", "imap.example.org:1993"));
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Mail, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // Without its island it stays that way when another one comes.
        c.bar.order.retain(|i| *i != Island::Mail);
        c.add_mailbox(of("Ada@example.org", "mail.example.org"));
        assert_eq!((c.mail.boxes.len(), c.mail.boxes[0].server.as_str(), c.bar.order.contains(&Island::Mail)), (2, "mail.example.org", false));
        c.drop_mailbox("bob@example.org");
        c.bar.order.push(Island::Mail);
        c.drop_mailbox("ada@example.org");
        assert!(c.mail.boxes.is_empty() && !c.bar.order.contains(&Island::Mail));
        // A phone has to be asked for, and brings its own.
        assert!(!c.phone.on && c.phone.tell && !c.bar.order.contains(&Island::Phone));
        (c.phone.on, c.phone.name) = (true, "Ada".into());
        c.bar.bring(Island::Phone);
        c.bar.bring(Island::Phone);
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Phone).count(), 1);
        c.discord.app = "990000000000000001".into();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // What is of no use is not kept.
        let c = Config::parse("[[mail.boxes]]\naddress = \"nobody\"\nserver = \"a.test\"\n[[mail.boxes]]\naddress = \"ada@a.test\"\n[[mail.boxes]]\naddress = \"ada@b.test\"\nserver = \"b.test\"\n");
        assert_eq!(c.mail.boxes, [of("ada@b.test", "b.test")]);
        assert_eq!(Config::parse("[discord]\napp = \"my application\"\n").discord.app, "");
        // The island for calls comes by itself, and only once.
        let order = |t: &str| Config::parse(&format!("[bar]\norder = [\"cpu\", \"status\", \"pill\", \"apps\"]\n{t}")).bar.order;
        let with = [Island::Cpu, Island::Discord, Island::Status, Island::Apps];
        for t in ["", "[discord]\napp = \"\"\n"] {
            assert_eq!(order(t), with);
        }
        assert_eq!(order("[discord]\nwindow = true\n"), [Island::Cpu, Island::Status, Island::Apps]);
    }
    #[test]
    fn an_island_is_in_one_row_only() {
        use Island::*;
        let mut c = Config::parse("[bar]\nleft = ['disk', 'disk', 'tray', 'pill']\nright = ['tray', 'status']\norder = ['disk', 'pill', 'status', 'apps', 'cpu']\n[discord]\nwindow = true").bar;
        assert_eq!((&c.left[..], &c.order[..], &c.right[..]), (&[Disk, Tray][..], &[Apps, Cpu][..], &[Status][..]));
        assert_eq!(c.islands().collect::<Vec<_>>(), [Disk, Tray, Apps, Cpu, Status]);
        c.put(Github, Some(Zone::Right));
        c.put(ShowDesktop, Some(Zone::Right));
        c.put(Memory, Some(Zone::Right));
        assert_eq!(c.right, [Memory, Github, Status, ShowDesktop], "the corner keeps what is in it");
        c.put(Disk, Some(Zone::Middle));
        c.put(Disk, Some(Zone::Middle));
        c.put(Cpu, None);
        assert_eq!((&c.left[..], &c.order[..], c.zone(Cpu)), (&[Tray][..], &[Apps, Disk][..], None));
        c.move_to(Disk, Zone::Left, None);
        c.move_to(Apps, Zone::Left, Some(Tray));
        assert_eq!((&c.left[..], &c.order[..]), (&[Disk, Tray, Apps][..], &[][..]));
        // What the bar cannot do without comes back into the middle.
        c.left.clear();
        c.right.clear();
        c.order.push(Disk);
        c.repair();
        assert_eq!(c.order, [Apps, Disk, Status]);
        let all = Config { bar: c, ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string_pretty(&all).unwrap()), all);
    }
    #[test]
    fn the_button_for_the_desktop_keeps_its_corner() {
        use Island::*;
        let old = Config::parse("[bar]\norder = ['apps', 'status', 'show-desktop']\n[discord]\nwindow = true").bar;
        assert_eq!((&old.order[..], &old.right[..]), (&[Apps, Status][..], &[ShowDesktop][..]));
        // Elsewhere it was one of the row, and so it is wherever somebody has put it since.
        let old = Config::parse("[bar]\norder = ['show-desktop', 'apps', 'status']").bar;
        assert_eq!((old.order[0], old.right.len()), (ShowDesktop, 0));
        assert_eq!(Config::parse("[bar]\nright = []\norder = ['apps', 'status', 'show-desktop']\n[discord]\nwindow = true").bar.order[2], ShowDesktop);
    }
    #[test]
    fn a_ready_made_layout_moves_what_is_there() {
        use Island::*;
        let mut b = Bar::default();
        assert_eq!(b.layout(), Some(Layout::Middle));
        b.put(Github, Some(Zone::Middle));
        b.toggle_tray_pin("app:chat:1");
        b.arrange(Layout::Windows);
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[Apps][..], &[][..], &[Disk, Memory, Cpu, Ai, Discord, Github, Tray, Status, ShowDesktop][..]));
        // Choosing it again leaves alone what was moved since.
        b.right.swap(0, 1);
        b.arrange(Layout::Windows);
        assert_eq!((b.layout(), b.right[0]), (Some(Layout::Windows), Memory));
        b.arrange(Layout::Middle);
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Memory, Disk, Cpu, Apps, Ai, Discord, Github, Tray, Status][..], &[ShowDesktop][..]));
        b.put(Status, Some(Zone::Right));
        assert_eq!(b.layout(), None);
        b.reset_layout();
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Disk, Memory, Cpu, Apps, Ai, Discord, Tray, Status][..], &[][..]));
    }
    #[test]
    fn what_has_to_be_there_comes_next_to_the_date() {
        use Island::*;
        let mut b = Config::parse("[bar]\nleft = ['cpu', 'status']\n[discord]\nwindow = true").bar;
        b.bring(Mail);
        b.bring(Mail);
        assert_eq!(b.left, [Cpu, Mail, Status]);
        b.move_to(Mail, Zone::Right, None);
        b.bring(Mail);
        assert_eq!((&b.left[..], &b.right[..]), (&[Cpu, Status][..], &[Mail][..]), "moved away later, it stays there");
    }
    #[test]
    fn a_bar_on_some_screens() {
        let all = ["main", "left", "strip"];
        let mut b = Config::parse("[bar]\nmagnify = false").bar;
        assert_eq!(b.bars(&all), [0, 1, 2], "as before there was a choice");
        b.toggle_screen("strip", &all);
        assert_eq!((b.bars(&all), b.bars(&["main", "strip", "new"])), (vec![0, 1], vec![0, 2]));
        b.toggle_screen("main", &all);
        b.toggle_screen("left", &all);
        assert_eq!(b.bars(&all), [1], "the last one stays");
        // The only one with a bar is unplugged, so the main one stands in, until another is chosen beside it.
        assert_eq!(b.bars(&["main", "strip"]), [0]);
        b.toggle_screen("strip", &["main", "strip"]);
        assert_eq!((b.bars(&["main", "strip"]), b.screens.len()), (vec![0, 1], 0));
        b.all_screens = false;
        assert_eq!(b.bars(&all), [0]);
        assert!(b.bars(&[]).is_empty());
    }
    #[test]
    fn a_screen_differs_only_where_it_was_told_to() {
        let mut c = Config::parse("[bar]\nhide = 'covered'");
        c.bar.on_screen("tv", |s| s.hide = Some(Hide::Always));
        c.bar.on_screen("desk", |s| s.without = vec![Island::Disk, Island::Status]);
        c.repair();
        let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        c.bar.hide = Hide::Never;
        assert_eq!((c.bar.hide_on("tv"), c.bar.hide_on("desk"), c.bar.hide_on("new")), (Hide::Always, Hide::Never, Hide::Never));
        assert_eq!((c.bar.is_on(Island::Disk, "desk"), c.bar.is_on(Island::Status, "desk"), c.bar.is_on(Island::Disk, "tv")), (false, true, true));
        c.bar.on_screen("tv", |s| s.hide = None);
        assert!(!c.bar.screens.contains_key("tv"));
        c.bar.reset_layout();
        c.repair();
        assert!(c.bar.screens.is_empty());
        // One value of a newer version does not lose the others.
        assert!(Config::parse("[bar]\nedge = 'top'\n[bar.screens.tv]\nhide = 'later'").bar.edge == Edge::Top);
    }
    #[test]
    fn a_size_with_a_name_is_understood() {
        for (raw, is) in
            [("'small'", 88.0), ("'normal'", 100.0), ("'large'", 114.0), ("'larger'", 130.0), ("'huge'", 100.0), ("85", 85.0), ("92.4", 92.0), ("7", 70.0), ("900", 150.0), ("true", 100.0)]
        {
            assert_eq!(Config::parse(&format!("[general]\nsize = {raw}")).general.size, is, "size = {raw}");
        }
        assert_eq!([0.0, 0.374, 0.38, 1.0].map(General::size_at), [70.0, 100.0, 100.0, 150.0]);
    }
    #[test]
    fn the_distance_stays_sane() {
        for (raw, is) in [("20", 20.0), ("-4.0", 0.0), ("90.0", 24.0), ("7.6", 8.0), ("nan", 8.0), ("'lots'", 8.0)] {
            assert_eq!(Config::parse(&format!("[bar]\ndistance = {raw}")).bar.distance, is, "distance = {raw}");
        }
    }
    #[test]
    fn the_tray_starts_next_to_the_clock() {
        use Island::*;
        let mut b = Config::parse("[bar]\nright = ['cpu', 'status', 'show-desktop']").bar;
        b.toggle_tray_pin("app:chat:1");
        assert_eq!(b.right, [Cpu, Tray, Status, ShowDesktop]);
        b.put(Tray, Some(Zone::Left));
        b.toggle_tray_pin("app:mail:1");
        assert_eq!(b.zone(Tray), Some(Zone::Left), "moved away later, it stays there");
    }
    #[test]
    fn the_language_of_the_keyboard_is_named_when_there_is_a_choice() {
        let status = |s: &str| Config::parse(s).date;
        let (pl, en, zh) = (0x0415_0415, 0x0409_0409, 0x0804_0804);
        let auto = status("");
        assert_eq!([auto.names_keyboard(&[pl]), auto.names_keyboard(&[pl, en]), auto.names_keyboard(&[zh])], [false, true, true]);
        assert!(status("[date]\nkeyboard = \"always\"").names_keyboard(&[pl]));
        let never = status("[date]\nkeyboard = \"never\"\nkeyboard_pill = 7");
        assert!(!never.names_keyboard(&[pl, en]) && never.keyboard_pill);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\nglass_colour = \"\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, Look::TINT, "Ola", 100.0));
        for must in [Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
        // Up to version 7 the greeting had an island of its own.
        let c = Config::parse("[bar]\norder = [\"cpu\", \"status\", \"pill\", \"memory\", 7, \"apps\"]\n[discord]\nwindow = true\n");
        assert_eq!(c.bar.order, [Island::Cpu, Island::Status, Island::Memory, Island::Apps]);
        assert_eq!(Config::parse("[bar]\norder = [\"pill\"]\n[discord]\nwindow = true\n").bar.order, Bar::default().order);
    }
    #[test]
    fn messages_have_a_place_with_and_without_the_bar() {
        assert_eq!((Config::default().alerts.place, Config::default().alerts.place_hidden), (Perch::Bar, Perch::Bar));
        let c = Config::parse("[alerts]\nplace = \"top_right\"\nplace_hidden = \"moon\"\nseconds = 9\n");
        assert_eq!((c.alerts.place, c.alerts.place_hidden, c.alerts.seconds), (Perch::TopRight, Perch::Bar, 9));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn one_unknown_entry_does_not_cost_the_list() {
        // An island of a newer version, after going back to this one.
        let c = Config::parse("[bar]\norder = [\"tray\", \"status\", \"from-tomorrow\", \"apps\"]\npins = [\"a\", 7, \"b\"]\n[discord]\nwindow = true\n");
        assert_eq!(c.bar.order, [Island::Tray, Island::Status, Island::Apps]);
        assert_eq!(c.bar.pins, Some(vec!["a".into(), "b".into()]));
        let c = Config::parse("[ai.accounts]\nclaude = \"hidden\"\ncodex = \"somewhere\"\n");
        assert_eq!(c.ai.accounts, BTreeMap::from([("claude".into(), Showing::Hidden)]));
        // Nothing in it makes sense, or it is only whole with all its parts.
        assert_eq!(Config::parse("[bar]\norder = [\"x\", 1]\n").bar.order, Bar::default().order);
        assert_eq!(Config::parse("[weather.town]\nname = \"Rome\"\nregion = \"\"\nlat = \"x\"\nlon = 1.0\n").weather.town, None);
    }
    #[test]
    fn no_program_is_asked_unless_somebody_wants_it() {
        let ai = |s: &str| Config::parse(s).ai;
        assert!(!ai("[ai]\ncodex = false\n").ask_claude && !ai("").ask_codex && !ai("").orca && ai("[ai]\nask_codex = true\n").ask_codex);
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn the_web_is_searched_with_what_was_chosen() {
        assert_eq!(SearchCfg::default().web("a b"), ("Google", "https://www.google.com/search?q=a%20b".into()));
        let own = |address: &str| SearchCfg { engine: Engine::Own, own: address.into(), ..Default::default() };
        assert_eq!(own("https://www.find.example/s?q=%s&l=en").web("50%s"), ("find.example", "https://www.find.example/s?q=50%25s&l=en".into()));
        for wrong in ["", "find.example/?q=%s", "https://find.example/", "https://%s/", "javascript:alert('%s')", "file:///c:/%s", "https://find.example/? %s", "https://me@find.example/?%s"] {
            assert_eq!(own(wrong).web("x").0, "Google", "{wrong}");
        }
        assert!(Engine::KNOWN.iter().all(|k| site(k.2).is_some()));
        assert_eq!(Engine::KNOWN.len() + 1, Engine::ALL.len());
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\npanels = nan\naccent = \"red\"\nglass_colour = \"blue\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.panels, c.look.accent.as_str(), c.look.glass_colour.as_str(), c.alerts.seconds), (1.0, Look::PANELS, Look::NEUTRAL, "", 2));
        let corners = |v: &str| Config::parse(&format!("[look]\nglass_colour = \"\"\ncorners = {v}")).look.corners;
        assert_eq!(["0", "35.4", "-3", "1000.0", "nan", "\"dark\""].map(corners), [0.0, 35.0, 0.0, 150.0, 100.0, 100.0]);
        assert_eq!(Config::parse("[look]\naccent = \"each\"\nglass_colour = \"\"\n").look.accent, Look::NEUTRAL, "what version 6 wrote by itself");
        for accent in ["", "windows", "#ff8ab8", Look::NEUTRAL, Look::EACH] {
            assert_eq!(Config::parse(&format!("[look]\naccent = \"{accent}\"\nglass_colour = \"accent\"\n")).look.accent, accent);
        }
    }
    #[test]
    fn the_date_of_smooth_is_not_the_status_bar() {
        let c = Config::parse(&Config::adopt("[status]\nseconds = true\nkeyboard = \"always\"\n[bar]\nhide = \"always\"\n"));
        assert!(c.date.seconds && c.date.keyboard == Shows::Always && c.bar.hide == Hide::Always);
        assert_eq!(c.status, StatusBar::default());
        assert_eq!(Config::adopt("no settings"), "no settings");
    }
    #[test]
    fn a_look_from_before_becomes_the_new_one_once() {
        let mut c = Config::parse("[look]\ntheme = \"light\"\nglass = \"solid\"\ntint = 0.62\naccent = \"\"\nmarquee = false\n");
        assert_eq!(c.look, Look { marquee: false, ..Look::default() }, "only what belongs to the glass and the colours");
        (c.look.theme, c.look.glass, c.look.tint) = (Theme::Light, Glass::Clear, 0.4);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).look, c.look, "what is chosen from then on stays");
    }
}
