//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use crate::keys::Does;
use crate::signs::{Sides, Sign, LEFT, RIGHT};
use crate::Between;
use serde::{Deserialize, Serialize};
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

choice!(Edge { Bottom, Top });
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
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// How long the pointer is held at an edge with another screen beyond it.
    Hold { Briefly, Longer }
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
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code are told: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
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
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Apps,
    Memory,
    Cpu,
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
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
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
        Island::ShowDesktop,
    ];
    /// The apps and the date are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub status: StatusBar,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub alt_tab_shows: AltTab,
    pub media_keys: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// How far from the middle of the screen the window of the settings is, to the right and down.
    pub window: [f32; 2],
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
    /// `#rrggbb`, `windows` or `each`: a colour of its own for each panel. Empty follows the wallpaper.
    pub accent: String,
    pub pointers: Pointers,
    pub pointer_size: PointerSize,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    /// Where it goes while another program has the taskbar, out of that one's way.
    pub beside: Edge,
    pub order: Vec<Island>,
    /// A thin status bar along the top of the screen, with the app in front and the time. The island of the date then only
    /// says what goes on.
    pub status_bar: bool,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Where another screen goes on beyond the edge that a bar hides at, the pointer stops there for a moment, so that it can
    /// call the bar. For the status bar as well.
    pub hold: bool,
    pub hold_for: Hold,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    /// On the Start button, here and on the status bar, and its colour: `""` for that of the sign itself, or `Look::NEUTRAL`
    /// for that of the text. A picture of one's own is among the `icons`, as `Bar::START`.
    pub start_sign: StartSign,
    pub start_colour: String,
    pub magnify: bool,
    pub middle_click_closes: bool,
    /// The mouse wheel over an app turns it up or down.
    pub wheel_on_apps: bool,
    /// The apps show their numbers while the Windows key is held.
    pub numbers: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub const START: &str = "start:";
    /// Put this island before the clock, unless it has a place already.
    pub fn bring(&mut self, i: Island) {
        if !self.order.contains(&i) {
            let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
            self.order.insert(at, i);
        }
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            self.bring(Island::Tray);
        }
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

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub memos: bool,
    pub notifications: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Keep the calculations that were done.
    pub sums: bool,
    /// Answer `5 mi in km`.
    pub units: bool,
    /// Find our own settings by what they are called.
    pub settings: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    /// New ones are told. The name is from when an island of its own did that.
    pub in_pill: bool,
    /// Where, while the bar is in sight, and where while it is not.
    pub place: Perch,
    pub place_hidden: Perch,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait on the island of the date for a moment, to be dragged somewhere.
    pub shots: bool,
    /// For how long, 0 until somebody puts it away.
    pub shot_seconds: u32,
    pub muted: Vec<String>,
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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// Which news of Claude there is a word about, and a light on its island until somebody has looked.
    pub tell: Agents,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            alt_tab_shows: AltTab::Pictures,
            media_keys: true,
            clock: Clock::Auto,
            week_starts_monday: true,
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
    /// The typeface of Windows. Without a name it is the one that comes along.
    pub const WINDOWS_FONT: &str = "Segoe UI Variable";
    /// What it says for glass in the colour of the accent.
    pub const ACCENT: &str = "accent";
    /// The typeface, if it is neither ours nor that of Windows.
    pub fn another_font(&self) -> &str {
        if self.font == Self::WINDOWS_FONT {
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
            accent: Look::NEUTRAL.into(),

            pointers: Pointers::Windows,
            pointer_size: PointerSize::Normal,
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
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
            status_bar: false,
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            hold: true,
            hold_for: Hold::Briefly,
            reserve_space: true,
            icon_size: 26.0,
            start_sign: StartSign::Mark,
            start_colour: String::new(),
            magnify: true,
            middle_click_closes: false,
            wheel_on_apps: true,
            numbers: true,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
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
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, memos: true, notifications: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, sums: true, units: true, settings: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, place: Perch::Bar, place_hidden: Perch::Bar, codes: true, seconds: 6, agents: Agents::Off, shots: true, shot_seconds: 12, muted: vec![] }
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
        Self { github: String::new(), calendars: vec![], clipboard: true, written: true, float: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, tell: Agents::Needed, accounts: BTreeMap::new() }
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
/// A name that no island has any more would cost the whole order of the bar, so those are left out.
fn known_islands(mut t: toml::Table) -> toml::Table {
    fn list<'t>(t: &'t mut toml::Table, part: &str, name: &str) -> Option<&'t mut Vec<toml::Value>> {
        t.get_mut(part)?.get_mut(name)?.as_array_mut()
    }
    if let Some(order) = list(&mut t, "bar", "order") {
        order.retain(|i| i.clone().try_into::<Island>().is_ok());
    }
    for side in list(&mut t, "status", "signs").into_iter().flatten().filter_map(|s| s.as_array_mut()) {
        side.retain(|i| i.clone().try_into::<Sign>().is_ok());
    }
    t
}

impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        let t = known_islands(t);
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            status: section(&t, "status"),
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
        c.repair();
        c
    }
    /// Whether that is on the bar, or as a sign on the status bar.
    pub fn shows(&self, i: Island) -> bool {
        self.bar.order.contains(&i) || self.bar.status_bar && self.status.signs.iter().flatten().any(|s| s.island() == Some(i))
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
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Apps, 0), (Island::Status, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.status.repair();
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
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.bar.start_colour.as_str(), "" | Look::NEUTRAL) && Color::parse(&self.bar.start_colour).is_none() {
            self.bar.start_colour.clear();
        }
        if !matches!(self.tiles.outline.as_str(), "" | TilesCfg::NO_LINE) && Color::parse(&self.tiles.outline).is_none() {
            self.tiles.outline.clear();
        }
        if !matches!(self.look.accent.as_str(), "" | "windows" | Look::NEUTRAL | Look::EACH) && Color::parse(&self.look.accent).is_none() {
            self.look.accent = Look::NEUTRAL.into();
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
            self.bar.order.retain(|i| *i != Island::Mail);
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
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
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
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!((Config::parse("[bar]\nedge = \"top\"").bar.beside, Config::parse("[look]\nglass_colour = \"\"").look.pointers), (Edge::Top, Pointers::Windows));
        (c.bar.beside, c.bar.status_bar, c.look.pointers, c.look.pointer_size) = (Edge::Bottom, true, Pointers::Bright, PointerSize::Small);
        (c.bar.start_sign, c.bar.start_colour) = (StartSign::Magnifier, "#ff8800".into());
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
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
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, Look::TINT, "Ola", Size::Normal));
        for must in [Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
        // Up to version 7 the greeting had an island of its own.
        let c = Config::parse("[bar]\norder = [\"cpu\", \"status\", \"pill\", \"memory\", 7, \"apps\"]\n[discord]\nwindow = true\n");
        assert_eq!(c.bar.order, [Island::Cpu, Island::Status, Island::Memory, Island::Apps]);
        assert_eq!(Config::parse("[bar]\norder = [\"pill\"]\n[discord]\nwindow = true\n").bar.order, [Island::Apps, Island::Status]);
    }
    #[test]
    fn messages_have_a_place_with_and_without_the_bar() {
        assert_eq!((Config::default().alerts.place, Config::default().alerts.place_hidden), (Perch::Bar, Perch::Bar));
        let c = Config::parse("[alerts]\nplace = \"top_right\"\nplace_hidden = \"moon\"\nseconds = 9\n");
        assert_eq!((c.alerts.place, c.alerts.place_hidden, c.alerts.seconds), (Perch::TopRight, Perch::Bar, 9));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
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
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\npanels = nan\naccent = \"red\"\nglass_colour = \"blue\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.panels, c.look.accent.as_str(), c.look.glass_colour.as_str(), c.alerts.seconds), (1.0, Look::PANELS, Look::NEUTRAL, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"each\"\nglass_colour = \"\"\n").look.accent, Look::NEUTRAL, "what version 6 wrote by itself");
        for accent in ["", "windows", "#ff8ab8", Look::NEUTRAL, Look::EACH] {
            assert_eq!(Config::parse(&format!("[look]\naccent = \"{accent}\"\nglass_colour = \"accent\"\n")).look.accent, accent);
        }
    }
    #[test]
    fn a_look_from_before_becomes_the_new_one_once() {
        let mut c = Config::parse("[look]\ntheme = \"light\"\nglass = \"solid\"\ntint = 0.62\naccent = \"\"\nmarquee = false\n");
        assert_eq!(c.look, Look { marquee: false, ..Look::default() }, "only what belongs to the glass and the colours");
        (c.look.theme, c.look.glass, c.look.tint) = (Theme::Light, Glass::Clear, 0.4);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).look, c.look, "what is chosen from then on stays");
    }
}
