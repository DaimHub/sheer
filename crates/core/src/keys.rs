//! Shortcuts: what they are for, the keys they have from the beginning, and how those of the user's own are written down.
use crate::config::{Config, WinKey};
use crate::i18n::tr;
use std::ops::RangeInclusive;

/// Keys that are held while another one is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Held {
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// The keys of a shortcut, the last one by its number in Windows. The Windows key on its own goes without.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub held: Held,
    pub key: u16,
}

/// What a shortcut leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Does {
    Start,
    Search,
    Quick,
    Notifications,
    Tray,
    /// The tools of the system, as Windows has them behind the right button of its own start button.
    System,
    Clips,
    Sound,
    /// An app on the bar, by its number.
    App,
    NewWindow,
    /// The windows of a space, by its number, or with 0 those of the last session.
    Space,
    Sums,
    Todo,
    Mail,
    Downloads,
    Memos,
    Phone,
    Call,
    /// The microphone, during a call.
    Mute,
    /// Let the windows share the screen, or stop that.
    Tile,
    /// In another way.
    TileWay,
    /// The keyboard goes to the arranged window an arrow points at.
    Focus,
    /// The window in front changes places with the one an arrow points at.
    Swap,
    /// The big window takes more of the screen, or less.
    Size,
}

/// Some shortcuts are a whole row of keys, which has to stay together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    One,
    /// The digits from this one to 9.
    Digits(u16),
    Arrows,
}

/// Why keys cannot be had.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    /// Without Ctrl, Alt or the Windows key they could no longer be typed.
    Bare,
    /// Every program has a use for them, or Windows does not let go of them.
    Theirs,
    /// Something else here has them.
    Taken(Does),
    /// Nothing was pressed that belongs to the row.
    Row(Row),
}

pub const BACKSPACE: u16 = 0x08;
pub const TAB: u16 = 0x09;
pub const ESCAPE: u16 = 0x1B;
pub const DELETE: u16 = 0x2E;
const LEFT: u16 = 0x25;
const DOWN: u16 = 0x28;
const ZERO: u16 = 0x30;
const F1: u16 = 0x70;
/// How keys are called in the settings file, besides letters, digits and F1 to F24.
const NAMES: [(u16, &str); 25] = [
    (BACKSPACE, "backspace"),
    (TAB, "tab"),
    (0x0D, "enter"),
    (0x13, "pause"),
    (0x14, "caps-lock"),
    (ESCAPE, "esc"),
    (0x20, "space"),
    (0x21, "page-up"),
    (0x22, "page-down"),
    (0x23, "end"),
    (0x24, "home"),
    (LEFT, "left"),
    (0x26, "up"),
    (0x27, "right"),
    (DOWN, "down"),
    (0x2C, "print"),
    (0x2D, "insert"),
    (DELETE, "delete"),
    (0x5D, "menu"),
    (0x6A, "num-times"),
    (0x6B, "num-plus"),
    (0x6D, "num-minus"),
    (0x6E, "num-point"),
    (0x6F, "num-divide"),
    (0x91, "scroll-lock"),
];

const fn held(win: bool, ctrl: bool, alt: bool, shift: bool) -> Held {
    Held { win, ctrl, alt, shift }
}
const NONE: Held = held(false, false, false, false);
const WIN: Held = held(true, false, false, false);
const WIN_ALT: Held = held(true, false, true, false);
const CTRL_ALT: Held = held(false, true, true, false);

impl Chord {
    /// The Windows key on its own.
    pub const WIN: Chord = Chord { held: WIN, key: 0 };

    pub fn parse(text: &str) -> Option<Chord> {
        let mut c = Chord { held: NONE, key: 0 };
        for word in text.split('+') {
            let word = word.trim().to_lowercase();
            let on = match word.as_str() {
                "win" => &mut c.held.win,
                "ctrl" => &mut c.held.ctrl,
                "alt" => &mut c.held.alt,
                "shift" => &mut c.held.shift,
                // Only one of them is pressed last.
                _ if c.key != 0 => return None,
                _ => {
                    c.key = number(&word)?;
                    continue;
                }
            };
            if c.key != 0 {
                return None;
            }
            *on = true;
        }
        (c.key != 0 || c == Chord::WIN).then_some(c)
    }
    pub fn write(&self) -> String {
        let key = match self.key {
            0 => None,
            0x30..=0x39 | 0x41..=0x5A => Some((self.key as u8 as char).to_lowercase().to_string()),
            F1..=0x87 => Some(format!("f{}", self.key - F1 + 1)),
            0x60..=0x69 => Some(format!("num{}", self.key - 0x60)),
            k => Some(NAMES.iter().find(|n| n.0 == k).map_or(format!("key-{k}"), |n| n.1.to_string())),
        };
        self.held.words(["win", "ctrl", "alt", "shift"]).into_iter().map(String::from).chain(key).collect::<Vec<_>>().join("+")
    }
    /// The same for people. `name` knows what is printed on a key that depends on the keyboard.
    pub fn show(&self, row: Row, name: impl Fn(u16) -> Option<String>) -> String {
        let key = match (row, self.key) {
            (_, 0) => None,
            (Row::Digits(from), _) => Some(format!("{}…9", (from as u8) as char)),
            (Row::Arrows, _) => Some("←↑→↓".to_string()),
            (_, k @ (0x30..=0x39 | 0x41..=0x5A)) => Some((k as u8 as char).to_string()),
            (_, k @ F1..=0x87) => Some(format!("F{}", k - F1 + 1)),
            (_, k) => Some(
                match k {
                    BACKSPACE => tr("Backspace"),
                    TAB => "Tab",
                    0x0D => tr("Enter"),
                    ESCAPE => "Esc",
                    0x20 => tr("Space"),
                    LEFT => "←",
                    0x26 => "↑",
                    0x27 => "→",
                    DOWN => "↓",
                    _ => "",
                }
                .to_string(),
            )
            .filter(|s| !s.is_empty())
            .or_else(|| name(k))
            .or_else(|| NAMES.iter().find(|n| n.0 == k).map(|n| n.1.to_string()))
            .or_else(|| Some(k.to_string())),
        };
        self.held.words(["Win", "Ctrl", "Alt", "Shift"]).into_iter().map(String::from).chain(key).collect::<Vec<_>>().join(" + ")
    }
}
impl Held {
    fn words(self, names: [&str; 4]) -> Vec<&str> {
        [self.win, self.ctrl, self.alt, self.shift].into_iter().zip(names).filter(|x| x.0).map(|x| x.1).collect()
    }
    /// What is held so far, for people.
    pub fn show(self) -> String {
        self.words(["Win", "Ctrl", "Alt", "Shift"]).iter().map(|w| format!("{w} + ")).collect()
    }
}
/// The key that is called like that.
fn number(name: &str) -> Option<u16> {
    if let [b @ (b'0'..=b'9' | b'a'..=b'z')] = name.as_bytes() {
        return Some(b.to_ascii_uppercase() as u16);
    }
    let nth = |of: &str| name.strip_prefix(of).and_then(|n| n.parse::<u16>().ok());
    if let Some(n) = nth("f").filter(|n| (1..=24).contains(n)) {
        return Some(F1 + n - 1);
    }
    if let Some(n) = nth("num").filter(|n| *n <= 9) {
        return Some(0x60 + n);
    }
    NAMES.iter().find(|n| n.1 == name).map(|n| n.0).or_else(|| nth("key-").filter(|n| (1..255).contains(n)))
}

impl Does {
    pub const ALL: [Does; 24] = [
        Does::Start,
        Does::Search,
        Does::Quick,
        Does::Notifications,
        Does::Tray,
        Does::System,
        Does::Clips,
        Does::Sound,
        Does::App,
        Does::NewWindow,
        Does::Space,
        Does::Sums,
        Does::Todo,
        Does::Mail,
        Does::Downloads,
        Does::Memos,
        Does::Phone,
        Does::Call,
        Does::Mute,
        Does::Tile,
        Does::TileWay,
        Does::Focus,
        Does::Swap,
        Does::Size,
    ];
    /// How it is called in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Does::Start => "start",
            Does::Search => "search",
            Does::Quick => "quick",
            Does::Notifications => "notifications",
            Does::Tray => "tray",
            Does::System => "system",
            Does::Clips => "clips",
            Does::Sound => "sound",
            Does::App => "app",
            Does::NewWindow => "new-window",
            Does::Space => "space",
            Does::Sums => "sums",
            Does::Todo => "todo",
            Does::Mail => "mail",
            Does::Downloads => "downloads",
            Does::Memos => "memos",
            Does::Phone => "phone",
            Does::Call => "call",
            Does::Mute => "mute",
            Does::Tile => "tile",
            Does::TileWay => "tile-way",
            Does::Focus => "focus",
            Does::Swap => "swap",
            Does::Size => "size",
        }
    }
    pub fn row(self) -> Row {
        match self {
            Does::App | Does::NewWindow => Row::Digits(ZERO + 1),
            Does::Space => Row::Digits(ZERO),
            Does::Focus | Does::Swap | Does::Size => Row::Arrows,
            _ => Row::One,
        }
    }
    /// The keys it has from the beginning. Those that come after the first are not shown.
    pub fn usual(self) -> Vec<Chord> {
        let letter = |held: Held, l: u8| vec![Chord { held, key: l as u16 }];
        match self {
            Does::Start => vec![Chord::WIN],
            Does::Search => [letter(WIN, b'S'), letter(WIN, b'Q')].concat(),
            Does::Quick => letter(WIN, b'A'),
            Does::Notifications => letter(WIN, b'N'),
            Does::Tray => letter(WIN, b'B'),
            Does::System => letter(WIN, b'X'),
            Does::Clips => letter(WIN, b'V'),
            Does::Sound => letter(held(true, true, false, false), b'V'),
            Does::App => letter(WIN, b'1'),
            Does::NewWindow => letter(held(true, false, false, true), b'1'),
            Does::Space => letter(WIN_ALT, b'0'),
            Does::Sums => letter(WIN_ALT, b'C'),
            Does::Todo => letter(WIN_ALT, b'D'),
            Does::Mail => letter(WIN_ALT, b'E'),
            Does::Downloads => letter(WIN_ALT, b'J'),
            Does::Memos => letter(WIN_ALT, b'N'),
            Does::Phone => letter(WIN_ALT, b'P'),
            Does::Call => letter(WIN_ALT, b'V'),
            Does::Mute => letter(WIN_ALT, b'K'),
            Does::Tile => letter(CTRL_ALT, b'G'),
            Does::TileWay => letter(held(false, true, true, true), b'G'),
            Does::Focus => vec![Chord { held: WIN, key: LEFT }],
            Does::Swap => vec![Chord { held: WIN_ALT, key: LEFT }],
            Does::Size => vec![Chord { held: held(true, false, true, true), key: LEFT }],
        }
    }
    /// Every key that belongs to it when it has this one.
    pub fn keys(self, c: Chord) -> RangeInclusive<u16> {
        match self.row() {
            Row::One => c.key..=c.key,
            Row::Digits(from) => from..=ZERO + 9,
            Row::Arrows => LEFT..=DOWN,
        }
    }
    /// Is it meant by these keys, if `own` is what it has? For a row also which one: the digit, or for arrows 0 to 3, beginning
    /// on the left and going round with the clock.
    pub fn meant(self, own: Chord, held: Held, key: u16) -> Option<u8> {
        if own.held != held || own.key == 0 || !self.keys(own).contains(&key) {
            return None;
        }
        Some(match self.row() {
            Row::One => 0,
            Row::Digits(_) => (key - ZERO) as u8,
            Row::Arrows => (key - LEFT) as u8,
        })
    }
}

impl Config {
    /// The keys that lead there. A shortcut of the user's own always counts, the usual ones as long as they are switched on.
    pub fn chords(&self, d: Does) -> Vec<Chord> {
        if let Some(own) = self.own_chord(d) {
            return own.into_iter().collect();
        }
        let on = match d {
            Does::Start | Does::Search | Does::Quick | Does::Tray | Does::System | Does::Sound | Does::App | Does::NewWindow => self.general.win_key,
            Does::Notifications => self.general.win_key && self.home.notifications,
            // The list of Windows does the job when ours has nothing to show.
            Does::Clips => self.feeds.clipboard,
            _ => true,
        };
        if on {
            d.usual()
        } else {
            vec![]
        }
    }
    /// What the user has chosen for it, which can be no keys at all. `None` for the usual ones.
    pub fn own_chord(&self, d: Does) -> Option<Option<Chord>> {
        self.keys.own.get(d.key()).map(|t| Chord::parse(t))
    }
    pub fn choose_chord(&mut self, d: Does, to: Option<Chord>) {
        let text = to.map_or(String::new(), |c| c.write());
        if to.is_some_and(|c| d.usual().first() == Some(&c)) && !self.usual_off(d) {
            self.keys.own.remove(d.key());
        } else {
            self.keys.own.insert(d.key().into(), text);
        }
    }
    /// The usual keys of this one are switched off, so they have to be written down if they are wanted all the same.
    fn usual_off(&self, d: Does) -> bool {
        let mut c = self.clone();
        c.keys.own.clear();
        c.chords(d).is_empty()
    }
    /// What the Windows key does on its own.
    pub fn win_alone(&self) -> WinKey {
        match self.own_chord(Does::Start) {
            None if self.general.win_key => WinKey::Start,
            None => WinKey::Windows,
            Some(Some(Chord::WIN)) => WinKey::Start,
            Some(_) => self.keys.win,
        }
    }
    /// The keys that were pressed, as a shortcut for this one, or what is in the way.
    pub fn may_have(&self, d: Does, c: Chord) -> Result<Chord, No> {
        let first = match (d.row(), c.key) {
            (Row::One, _) => c.key,
            (r @ Row::Digits(from), k) => (ZERO..=ZERO + 9).contains(&k).then_some(from).ok_or(No::Row(r))?,
            (r @ Row::Arrows, k) => (LEFT..=DOWN).contains(&k).then_some(LEFT).ok_or(No::Row(r))?,
        };
        let c = Chord { key: first, ..c };
        if c == Chord::WIN && d != Does::Start || c.key == 0 && c != Chord::WIN {
            return Err(No::Bare);
        }
        if c == Chord::WIN {
            return Ok(c);
        }
        let Held { win, ctrl, alt, shift } = c.held;
        if !win && !ctrl && !alt && !(F1..=0x87).contains(&c.key) {
            return Err(No::Bare);
        }
        let l = |all: &[u8]| all.iter().any(|b| *b as u16 == c.key);
        // Copying and the like, Alt+F4, Alt+Tab in every form, and locking the screen, which Windows does whatever we say.
        let common = ctrl && !win && !alt && !shift && l(b"ACVXZYSFNOPT")
            || !ctrl && !win && alt && c.key == F1 + 3
            || alt && !win && (c.key == TAB || c.key == ESCAPE)
            || win && l(b"L") && !ctrl && !alt && !shift;
        if common {
            return Err(No::Theirs);
        }
        let meets = |o: Does| {
            let (a, mine) = (o != d, d.keys(c));
            a && self.chords(o).iter().any(|x| x.held == c.held && x.key != 0 && !(o.keys(*x).end() < mine.start() || mine.end() < o.keys(*x).start()))
        };
        match Does::ALL.into_iter().find(|o| meets(*o)) {
            Some(o) => Err(No::Taken(o)),
            None => Ok(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chord(t: &str) -> Chord {
        Chord::parse(t).unwrap_or_else(|| panic!("{t}"))
    }
    fn shown(c: Chord, d: Does) -> String {
        c.show(d.row(), |k| (k == 0xBA).then(|| "$".into()))
    }

    #[test]
    fn written_and_read_again() {
        for t in ["win", "alt+space", "win+alt+c", "ctrl+alt+shift+g", "win+shift+1", "win+alt+left", "f13", "ctrl+num7", "alt+num-plus", "win+key-186", "ctrl+f24"] {
            assert_eq!(chord(t).write(), t);
        }
        assert_eq!(chord(" Alt + SPACE "), chord("alt+space"));
        for t in ["", "+", "alt", "ctrl+alt", "win+shift", "a+b", "a+alt", "alt+", "f25", "f0", "num10", "key-0", "key-300", "alt+é", "hyper+a"] {
            assert_eq!(Chord::parse(t), None, "{t:?}");
        }
    }
    #[test]
    fn shown_to_people() {
        for (t, d, s) in [
            ("win", Does::Start, "Win"),
            ("alt+space", Does::Start, "Alt + Space"),
            ("win+ctrl+v", Does::Sound, "Win + Ctrl + V"),
            ("win+1", Does::App, "Win + 1…9"),
            ("win+alt+0", Does::Space, "Win + Alt + 0…9"),
            ("win+alt+left", Does::Swap, "Win + Alt + ←↑→↓"),
            ("win+left", Does::Focus, "Win + ←↑→↓"),
            ("ctrl+key-186", Does::Mail, "Ctrl + $"),
            ("ctrl+key-223", Does::Mail, "Ctrl + 223"),
            ("ctrl+page-up", Does::Mail, "Ctrl + page-up"),
            ("f13", Does::Mail, "F13"),
        ] {
            assert_eq!(shown(chord(t), d), s);
        }
        assert_eq!(held(true, false, true, false).show(), "Win + Alt + ");
    }
    #[test]
    fn a_shortcut_of_ones_own() {
        let mut c = Config::default();
        assert_eq!((c.chords(Does::Start), c.win_alone()), (vec![Chord::WIN], WinKey::Start));
        assert_eq!(c.chords(Does::Search).len(), 2);
        c.choose_chord(Does::Start, Some(chord("alt+space")));
        assert_eq!((c.chords(Does::Start), c.win_alone()), (vec![chord("alt+space")], WinKey::Windows));
        for w in [WinKey::Start, WinKey::Nothing] {
            c.keys.win = w;
            assert_eq!(c.win_alone(), w);
        }
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // Its own keys again are the same as never having changed them.
        c.choose_chord(Does::Start, Some(Chord::WIN));
        assert!(c.keys.own.is_empty() && c.win_alone() == WinKey::Start);
        // It can go without, and what is chosen counts although the usual ones are switched off.
        c.choose_chord(Does::Quick, None);
        assert!(c.chords(Does::Quick).is_empty());
        c.general.win_key = false;
        assert!(c.chords(Does::Tray).is_empty() && !c.chords(Does::Memos).is_empty() && c.win_alone() == WinKey::Windows);
        c.choose_chord(Does::Tray, Some(chord("ctrl+alt+b")));
        c.choose_chord(Does::Start, Some(Chord::WIN));
        assert_eq!((c.chords(Does::Tray), c.win_alone()), (vec![chord("ctrl+alt+b")], WinKey::Start));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // What was switched off together once stays off, one by one, but not what had keys of its own.
        let c = Config::parse("[general]\nown_keys = false\nclips_key = false\n[tiles]\nkeys = false\n[desk]\nkeys = true\n[keys.own]\nmail = \"f9\"\n");
        let none = [Does::Clips, Does::Memos, Does::Mute, Does::Tile, Does::Size];
        assert!(none.iter().all(|d| c.chords(*d).is_empty()) && !c.chords(Does::Space).is_empty());
        assert_eq!((c.chords(Does::Mail), Config::parse(&toml::to_string_pretty(&c).unwrap())), (vec![chord("f9")], c.clone()));
        // Nonsense is as good as none.
        let c = Config::parse("[keys]\nwin = \"nothing\"\n[keys.own]\nstart = \"alt+é\"\nfly = \"win+f\"\n");
        assert_eq!((c.chords(Does::Start), c.win_alone(), c.keys.own.len()), (vec![Chord::WIN], WinKey::Start, 1));
    }
    #[test]
    fn keys_that_cannot_be_had() {
        let c = Config::default();
        let no = |d: Does, t: &str| c.may_have(d, chord(t)).unwrap_err();
        assert_eq!(c.may_have(Does::Start, chord("alt+space")), Ok(chord("alt+space")));
        assert_eq!(c.may_have(Does::Start, Chord::WIN), Ok(Chord::WIN));
        assert_eq!(c.may_have(Does::Mail, chord("f9")), Ok(chord("f9")));
        for t in ["a", "shift+a", "space", "enter", "num5"] {
            assert_eq!(no(Does::Mail, t), No::Bare, "{t}");
        }
        assert_eq!(no(Does::Mail, "win"), No::Bare);
        for t in ["ctrl+c", "ctrl+v", "alt+f4", "alt+tab", "alt+shift+tab", "win+l"] {
            assert_eq!(no(Does::Mail, t), No::Theirs, "{t}");
        }
        assert_eq!(no(Does::Mail, "win+a"), No::Taken(Does::Quick));
        assert_eq!(no(Does::Mail, "win+q"), No::Taken(Does::Search));
        assert_eq!(no(Does::Mail, "win+5"), No::Taken(Does::App));
        assert_eq!(c.may_have(Does::Quick, chord("win+a")), Ok(chord("win+a")), "it has them already");
        // A whole row moves, whichever of its keys was pressed.
        assert_eq!(c.may_have(Does::App, chord("ctrl+alt+7")), Ok(chord("ctrl+alt+1")));
        assert_eq!(c.may_have(Does::Swap, chord("ctrl+alt+down")), Ok(chord("ctrl+alt+left")));
        assert_eq!(no(Does::App, "win+alt+5"), No::Taken(Does::Space));
        assert_eq!(no(Does::App, "ctrl+alt+a"), No::Row(Row::Digits(0x31)));
        assert_eq!(no(Does::Size, "win+alt+up"), No::Taken(Does::Swap));
        // What nobody uses any more is free.
        let mut c = c;
        c.choose_chord(Does::Quick, Some(chord("ctrl+alt+q")));
        assert_eq!(c.may_have(Does::Mail, chord("win+a")), Ok(chord("win+a")));
    }
    #[test]
    fn which_of_the_row() {
        let digits = |t: &str, key: u16| Does::Space.meant(chord(t), WIN_ALT, key);
        assert_eq!((digits("win+alt+0", 0x30), digits("win+alt+0", 0x37), digits("ctrl+alt+0", 0x37), digits("win+alt+0", 0x41)), (Some(0), Some(7), None, None));
        assert_eq!(Does::App.meant(chord("win+1"), WIN, 0x30), None);
        let arrows: Vec<_> = (0x25..=0x28).map(|k| Does::Swap.meant(chord("win+alt+left"), WIN_ALT, k)).collect();
        assert_eq!(arrows, [Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(Does::Start.meant(Chord::WIN, WIN, 0), None, "that one is not pressed, but let go");
        // Nobody has the keys of somebody else from the beginning.
        let c = Config::default();
        for d in Does::ALL {
            for k in d.usual() {
                assert_eq!(c.may_have(d, k), Ok(k), "{d:?}");
            }
            assert_eq!(Does::ALL.iter().filter(|x| x.key() == d.key()).count(), 1);
        }
    }
}
