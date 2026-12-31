//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::painter::Shared;
use smooth_compose::reading::starts_rtl;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette, BADGE};
use smooth_core::config::{Edge, StartSign};
use smooth_core::feeds::Sky;
use smooth_core::keys::Does;
use smooth_core::layout::Seat;
use smooth_core::{rect, Rect};
use smooth_motion::{Animated, Spring};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub mod g {
    //! Glyphs of Segoe Fluent Icons. One that this font does not have shows as an empty box, so a test looks for them in its list.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const HIBERNATE: char = '\u{E917}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{EC54}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const USB: char = '\u{E88E}';
    pub const NETWORK: char = '\u{E968}';
    pub const HOTSPOT: char = '\u{E88A}';
    pub const VPN: char = '\u{E705}';
    pub const AIRPLANE: char = '\u{E709}';
    pub const CONTRAST: char = '\u{E793}';
    pub const SLIDERS: char = '\u{E9E9}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const MOUSE: char = '\u{E962}';
    pub const GAMEPAD: char = '\u{E7FC}';
    pub const PHONE: char = '\u{E8EA}';
    /// The same while it has news. The bell is for what Windows has to say.
    pub const PHONE_NEWS: char = '\u{E877}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const TASK_VIEW: char = '\u{E7C4}';
    pub const BAR: char = '\u{E90E}';
    pub const ISLANDS: char = '\u{F246}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const SEE: char = '\u{E7B3}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const EDIT: char = '\u{E70F}';
    pub const QR: char = '\u{ED14}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const HISTORY: char = '\u{E81C}';
    /// Windows of several sizes, side by side.
    pub const TILES: char = '\u{ECA5}';
    pub const REPEAT: char = '\u{E8EE}';
    pub const NO_BELL: char = '\u{E7ED}';
    /// A sheet that is written on, and an open book.
    pub const MEMO: char = '\u{E70B}';
    pub const BOOK: char = '\u{E82D}';
    /// A closed letter, an open one, and one that is answered.
    pub const MAIL: char = '\u{E715}';
    pub const READ: char = '\u{E8C3}';
    pub const REPLY: char = '\u{E97A}';
    pub const ARCHIVE: char = '\u{E7B8}';
    pub const CALL: char = '\u{E717}';
    pub const SEND: char = '\u{E724}';
    pub const CHAT: char = '\u{E8BD}';
    pub const HANG_UP: char = '\u{E778}';
    pub const UNDO: char = '\u{E7A7}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const SAVER: [char; 11] = ['\u{E863}', '\u{E864}', '\u{E865}', '\u{E866}', '\u{E867}', '\u{E868}', '\u{E869}', '\u{E86A}', '\u{E86B}', '\u{EA94}', '\u{EA95}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    /// Work that goes on by itself.
    Progress,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// The colour of that. It depends on what is painted there, so nobody has to say it.
    pub light: Color,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// What can be dragged from here into other programs.
    pub take: Option<Take>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

impl Spot {
    /// What stays the same about it when it is drawn again somewhere else. An app also says how many windows it has.
    pub fn name(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.drag.as_ref().unwrap_or(&self.label).hash(&mut h);
        h.finish()
    }
}

/// Something that can go into another program.
#[derive(Clone, Debug, PartialEq)]
pub enum Take {
    /// From the stash.
    Clip(u64),
    File(String),
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone, PartialEq)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// On its upper right corner.
    pub badge: Option<Badge>,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
/// What an app wants to say on its icon.
#[derive(Clone)]
pub enum Badge {
    /// Painted by the program.
    Picture(Rc<Bitmap>),
    /// To be painted by us; empty for a plain dot.
    Number(String),
}
impl PartialEq for Badge {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Badge::Picture(a), Badge::Picture(b)) => Rc::ptr_eq(a, b),
            (Badge::Number(a), Badge::Number(b)) => a == b,
            _ => false,
        }
    }
}
impl Badge {
    /// Where it goes on an icon: over the upper right corner and a little beyond, large enough to read a number, small
    /// enough to leave the icon recognisable.
    pub fn place(&self, icon: Rect) -> Rect {
        let n = (icon.w * 0.62).round();
        let (w, h) = match self {
            Badge::Number(t) if t.is_empty() => (n * 0.65, n * 0.65),
            Badge::Number(t) => (n * [1.0, 1.0, 1.25, 1.6][t.len().min(3)], n),
            Badge::Picture(_) => (n, n),
        };
        rect((icon.right() + icon.w * 0.2 - w).round(), (icon.y - icon.w * 0.16).round(), w.round(), h.round())
    }
    pub fn draw(&self, p: &Painter, r: Rect) {
        match self {
            Badge::Picture(b) => p.image_fit(b, r, 1.0),
            Badge::Number(t) => {
                p.exactly(|| p.fill(r, r.h / 2.0, BADGE));
                p.text(t, r, Ui::style(r.h * 0.68, 700, Color::WHITE, Align::Center));
            }
        }
    }
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// The sign of Start, in a colour unless it has its own.
    Mark(StartSign, Option<Color>),
    /// What to press for it.
    Number(usize),
}
impl Drawn {
    /// Whether it is the sign of Start, which turns while that is open.
    pub fn turns(&self) -> bool {
        matches!(self, Drawn::Mark(..))
    }
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Mark(a, x), Drawn::Mark(b, y)) => a == b && x == y,
            (Drawn::Number(a), Drawn::Number(b)) => a == b,
            _ => false,
        }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Full cells, including the spaces between shortcuts and the end of the last row.
    pub pin_cells: Vec<Rect>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    /// The same for a second one next to it.
    pub side: Option<(Rect, f32)>,
    /// The first one is read from its end, the way a conversation is.
    pub tail: bool,
    /// Where the wheel turns the leaves of the calendar.
    pub leaves: Option<Rect>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub wave: Option<(Rect, Color)>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// A line that changes now and then, as the words of a song do: each gives way to the next.
    pub verse: Option<(Rect, String, TextStyle)>,
    /// What belongs in the middle of the scrolled part.
    pub centre: Option<Rect>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}
impl Out {
    /// The same on a page of width `w` that is laid out from right to left.
    fn mirror(&mut self, w: f32) {
        let flip = |r: &mut Rect| *r = r.mirror(w);
        self.spots.iter_mut().for_each(|s| flip(&mut s.r));
        self.sprites.iter_mut().for_each(|s| flip(&mut s.r));
        self.thumbs.iter_mut().for_each(|t| flip(&mut t.1));
        self.edits.iter_mut().for_each(|e| flip(&mut e.1));
        self.pin_cells.iter_mut().chain(&mut self.leaves).chain(&mut self.caret).chain(&mut self.centre).for_each(flip);
        self.body.iter_mut().chain(&mut self.side).chain(&mut self.ring).for_each(|b| flip(&mut b.0));
        self.wave.iter_mut().for_each(|w| flip(&mut w.0));
        self.marquee.iter_mut().chain(&mut self.verse).for_each(|t| flip(&mut t.0));
    }
}

/// Corners of a card, and of a row in a list.
pub const CORNER: f32 = 16.0;
pub const ROW_CORNER: f32 = 12.0;
/// How round buttons and fields are at most.
pub const SOFT: f32 = 14.0;

/// The typeface that comes along: parts of Inter, whose licence lies beside them.
const INTER: [&[u8]; 5] = [
    include_bytes!("../res/inter/Inter-Regular.otf"),
    include_bytes!("../res/inter/Inter-SemiBold.otf"),
    include_bytes!("../res/inter/Inter-Bold.otf"),
    include_bytes!("../res/inter/InterDisplay-SemiBold.otf"),
    include_bytes!("../res/inter/InterDisplay-Bold.otf"),
];
/// Graphics and typefaces, made while the rest of the start goes on.
pub fn early() -> smooth_compose::Early {
    smooth_compose::Early::begin(&INTER)
}
/// Write with this one, or with that of Windows where none is named.
pub fn typeface(sh: &Shared, name: &str) {
    let _ = sh.bring(&INTER, "Inter", "Inter Display");
    sh.set_family(name);
}

/// Numbers on their way, for what moves within a picture. A view says where each of them should be, under a name that stays the
/// same, and paints what comes back. As long as one is not there yet, the page is painted again with every picture on the screen.
pub struct Moves {
    /// The value, and the last time anybody asked for it.
    all: RefCell<HashMap<u64, (Animated, u32)>>,
    time: Cell<u32>,
    /// Its own clock, and when it was last looked at.
    now: Cell<Instant>,
    seen: Cell<Instant>,
    on: Cell<Option<Spring>>,
}
/// The longest step between two pictures of something on its way. New colours take a moment to make, and it is not to be there
/// already when they are done.
const STEP: Duration = Duration::from_millis(40);
impl Default for Moves {
    fn default() -> Moves {
        let now = Cell::new(Instant::now());
        Moves { all: Default::default(), time: Cell::new(0), seen: now.clone(), now, on: Cell::new(None) }
    }
}
impl Moves {
    /// The page is painted once more. Everything on it is seen at the same moment. Without `on` nothing moves, and what was on its way
    /// is there.
    pub fn begin(&self, now: Instant, on: Option<Spring>) {
        self.time.set(self.time.get() + 1);
        if on.is_none() {
            self.all.borrow_mut().values_mut().for_each(|v| v.0.set(v.0.target()));
        }
        let gone = now.saturating_duration_since(self.seen.replace(now));
        self.now.set(self.now.get() + if self.under_way() { gone.min(STEP) } else { gone });
        self.on.set(on);
    }
    /// All of it is painted. What is no longer on it is new when it comes back.
    pub fn end(&self) {
        let time = self.time.get();
        self.all.borrow_mut().retain(|_, v| v.1 == time);
    }
    /// Does it have to be painted again?
    pub fn under_way(&self) -> bool {
        let now = self.now.get();
        self.all.borrow().values().any(|v| !v.0.settled(now))
    }
    /// Where the number `name` is on its way to `to`. On a page that is new it is there, and later it sets out at `from`.
    fn value(&self, name: u64, from: f32, to: f32, jumps: bool) -> f32 {
        let (now, time) = (self.now.get(), self.time.get());
        let mut all = self.all.borrow_mut();
        let v = all.entry(name).or_insert_with(|| (Animated::new(if time <= 1 { to } else { from }), time));
        v.1 = time;
        if v.0.target() != to {
            v.0.go(now, to, self.on.get().filter(|_| !jumps || !v.0.settled(now)));
        }
        v.0.value(now)
    }
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
    moves: Option<&'a Moves>,
    /// The row that is painted, for the names of what moves in it.
    row: u64,
    /// How often each name has been used, as two of them may be called the same.
    names: HashMap<u64, u32>,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
    /// The screen has a status bar, and how much of its height that takes now.
    pub top: bool,
    pub over: f32,
}
impl Ctx {
    /// How large the part below the status bar is, which is the screen as the bar knows it.
    pub fn free(self) -> (f32, f32) {
        (self.w, self.h - self.over)
    }
    /// A place on the screen as a bar at that edge sees it, and the other way round.
    pub fn seat(self, edge: Edge, r: Rect) -> Seat {
        edge.seat(self.free(), r.offset(0.0, -self.over))
    }
    pub fn place(self, edge: Edge, s: Seat) -> Rect {
        edge.place(self.free(), s).offset(0.0, self.over)
    }
    /// The same place, but it begins there along the bar.
    pub fn slide(self, edge: Edge, r: Rect, at: f32) -> Rect {
        edge.slide(r, at).offset(0.0, if edge.upright() { self.over } else { 0.0 })
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
    /// Something is over with it.
    End,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx, w: &What) -> Self {
        let c = crate::views::palette(st, w, ctx.monitor);
        p.halo = c.halo;
        p.shared().set_corners(crate::views::corners(st));
        p.mirror(st.rtl);
        Ui { p, st, c, out: Out::default(), ctx, moves: None, row: 0, names: HashMap::new() }
    }
    /// The same for a page that is painted again and again, where things move.
    pub fn moving(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx, w: &What, moves: &'a Moves) -> Self {
        Ui { moves: Some(moves), ..Self::new(p, st, ctx, w) }
    }
    /// What follows belongs to the row with this name. Nothing for what is outside of any.
    pub fn within(&mut self, row: impl Hash) {
        let mut h = DefaultHasher::new();
        row.hash(&mut h);
        self.row = h.finish();
    }
    fn name(&mut self, name: impl Hash) -> u64 {
        let mut h = DefaultHasher::new();
        (self.row, name).hash(&mut h);
        let n = self.names.entry(h.finish()).or_default();
        *n += 1;
        n.hash(&mut h);
        h.finish()
    }
    /// Where a number is on its way to `to`.
    pub fn ease(&mut self, name: impl Hash, to: f32) -> f32 {
        self.ease_from(name, to, to)
    }
    /// The same for what may come onto a page that is there already: then it sets out at `from`.
    pub fn ease_from(&mut self, name: impl Hash, from: f32, to: f32) -> f32 {
        let name = self.name(name);
        self.moves.map_or(to, |m| m.value(name, from, to, false))
    }
    /// The same between no and yes.
    pub fn turns(&mut self, name: impl Hash, on: bool) -> f32 {
        self.ease(name, on as u8 as f32).clamp(0.0, 1.0)
    }
    /// What the pointer holds follows it at once. A longer way than a hand makes it glides.
    fn follows(&mut self, name: impl Hash, to: f32) -> f32 {
        let name = self.name(name);
        let Some(m) = self.moves else { return to };
        let near = m.all.borrow().get(&name).is_some_and(|v| (v.0.target() - to).abs() < 0.05);
        m.value(name, to, to, near)
    }
    /// What is held stays where the hand is. Let go, it sets out from there.
    pub fn holds(&mut self, name: impl Hash, at: f32) {
        let name = self.name(name);
        if let Some(m) = self.moves {
            m.value(name, at, at, true);
        }
    }
    /// How long a list is. One that gets shorter keeps its length until everything in it has come up.
    pub fn length(&mut self, name: impl Hash, h: f32) -> f32 {
        let name = self.name(name);
        let Some(m) = self.moves else { return h };
        let v = m.value(name, h, h, false);
        let from = m.all.borrow().get(&name).map_or(h, |v| v.0.from());
        if v > h + 0.5 {
            from.max(h)
        } else {
            h
        }
    }
    /// Where a row is that may have to make room for another one, and how much of it shows if it is new.
    pub fn settles(&mut self, name: impl Hash + Copy, r: Rect) -> (Rect, f32) {
        let y = self.ease((name, "at"), r.y);
        (rect(r.x, y, r.w, r.h), self.ease_from((name, "new"), 0.0, 1.0).clamp(0.0, 1.0))
    }
    /// A part with a colour of its own, unless one was chosen for everything.
    pub fn dyed(&mut self, own: Color, f: impl FnOnce(&mut Self)) {
        let was = self.c;
        self.c = self.st.dyed(was, own);
        f(self);
        self.c = was;
    }
    /// What the view declared, where it really is on the page. Until then all places count from the side where one begins to
    /// read; whoever paints afterwards means the real ones too.
    pub fn done(self) -> Out {
        let mut out = self.out;
        // What lights up is as round as what it lies on.
        for s in &mut out.spots {
            s.glow = s.glow.map(|q| self.p.corner(s.r, q));
            s.light = self.p.under(s.r).map_or(self.c.glow, |c| self.c.glow_on(c));
        }
        if let Some((r, q)) = &mut out.ring {
            *q = self.p.corner(*r, *q);
        }
        if self.p.mirrored() {
            out.mirror(self.p.size.0);
            self.p.mirror(false);
        }
        out
    }
    /// A place inside of `all` that is the same in every language: the digits of a code, the keys of a player.
    pub fn fixed(&self, r: Rect, all: Rect) -> Rect {
        if self.p.mirrored() {
            rect(all.x + all.right() - r.right(), r.y, r.w, r.h)
        } else {
            r
        }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    /// How much higher than one line this gets where it has to be broken.
    pub fn more(&self, s: &str, w: f32, size: f32) -> f32 {
        let (wide, one) = self.p.shared().measure(s, size, 400, None);
        if wide > w {
            (self.p.shared().measure(s, size, 400, Some(w)).1 - one).ceil()
        } else {
            0.0
        }
    }
    /// Text in the middle of its height, and in as many lines as it needs.
    pub fn lines(&self, s: &str, r: Rect, size: f32, color: Color) {
        if self.p.measure(s, size, 400) <= r.w {
            return self.text(s, r, size, 400, color);
        }
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.para(s, rect(r.x, r.y + (r.h - h) / 2.0, r.w, h), size, color);
    }
    pub fn card(&self, r: Rect) {
        self.plate(r, CORNER, self.c.card);
    }
    /// A shape with a faint fill: a card, a field, a key.
    pub fn plate(&self, r: Rect, radius: f32, col: Color) {
        plate(self.p, &self.c, r, radius, col);
    }
    /// The same for the one that is on.
    pub fn chosen(&self, r: Rect, radius: f32, strength: f32) {
        match self.c.edge {
            Some(_) => self.p.stroke(r.inset(1.0, 1.0), radius - 1.0, 2.0, self.c.accent),
            None => self.p.fill(r, radius, self.c.accent.alpha(strength)),
        }
    }
    /// The same in the colour of a song, fading towards the end of the line.
    pub fn wash(&self, r: Rect, radius: f32, tint: Color, to: f32) {
        match self.c.edge {
            Some(_) => self.plate(r, radius, self.c.card),
            None => self.p.fill_gradient(r, radius, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(to))], true),
        }
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            light: self.c.glow,
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        let s = self.spot(r, label, r.h / 2.0, act);
        // Without words on it, it says them when pointed at.
        s.tip = Some(label.into());
        s
    }
    /// The box in front of something that can be done.
    pub fn tick(&mut self, name: impl Hash, r: Rect, on: bool) {
        let v = self.turns(("tick", name), on);
        let b = r.center(18.0, 18.0);
        if v < 1.0 {
            self.p.stroke(b, 6.0, 1.5, self.c.faint.alpha(self.c.faint.a * (1.0 - v)));
        }
        if v > 0.0 {
            // It fills from its middle.
            self.p.fill(b.center(18.0 * v, 18.0 * v), 6.0 * v, self.c.accent);
            self.p.icon(g::CHECK, b, 11.0, self.c.on_accent.alpha(self.c.on_accent.a * v * v));
        }
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
            Kind::End => (self.c.bad.alpha(0.2), self.c.bad),
        };
        let q = (r.h / 2.0).min(SOFT);
        if kind == Kind::Normal {
            self.plate(r, q, bg);
        } else {
            self.p.fill(r, q, bg);
        }
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The keys that open a panel, on the left of its last row.
    pub fn keys_at(&mut self, foot: &mut Rect, d: Does) {
        if let Some(k) = self.st.keys_for(d) {
            let r = foot.cut_left(self.p.measure(&k, 12.0, 600) + 20.0);
            let r = r.center(r.w, 26.0);
            self.plate(r, 8.0, self.c.track);
            self.center(&k, r, 12.0, 600, self.c.dim);
        }
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        let (c, v) = (self.c, self.turns(("switch", label), on));
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        if c.edge.is_some() && v < 1.0 {
            // Its outline shows where it is until it is on.
            self.plate(t, 12.0, c.track);
            self.p.fill(t, 12.0, c.accent.alpha(c.accent.a * v));
        } else {
            self.p.fill(t, 12.0, c.track.mix(c.accent, v));
        }
        // On its way the knob is a little longer.
        let w = 17.0 + 20.0 * v * (1.0 - v);
        // Halfway it would have the colour of what it lies on, so it changes quickly.
        let ink = c.dim.mix(c.on_accent, ((v - 0.5) * 5.0 + 0.5).clamp(0.0, 1.0));
        self.p.fill(rect(t.x + 3.5 + (t.w - 7.0 - w) * v, t.cy() - 8.5, w, 17.0), 8.5, ink);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) -> &mut Spot {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.plate(r, q, self.c.track);
        let at = self.follows(("slider", label), v).clamp(0.0, 1.0);
        self.p.fill(rect(r.x, r.y, (r.h + (r.w - r.h) * at).max(r.h), r.h), q, self.c.accent);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
        s
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.plate(r, 12.0, self.c.well);
        let needs: Vec<f32> = items.iter().map(|i| self.p.measure(&i.0, 12.5, 600).ceil() + 10.0).collect();
        let cells = shares(r.inset(3.0, 3.0), &needs, 3.0);
        // The plate glides from one to the next, and what it lies under changes its colour with it.
        let name = items.iter().find(|i| !i.0.is_empty()).map_or("", |i| &i.0);
        let plate = items.iter().position(|i| i.1).map(|i| {
            let (x, w) = (self.ease(("plate", name), cells[i].x - r.x), self.ease(("wide", name), cells[i].w));
            rect(r.x + x, cells[i].y, w, cells[i].h)
        });
        let (back, ink) = if self.c.edge.is_some() { (self.c.accent, self.c.on_accent) } else { (self.c.raised, self.c.text) };
        if let Some(p) = plate {
            self.p.fill(p, 9.5, back);
        }
        for ((label, on, act), cell) in items.iter().zip(cells) {
            let under = plate.map_or(0.0, |p| ((p.right().min(cell.right()) - p.x.max(cell.x)) / cell.w).clamp(0.0, 1.0));
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, self.c.dim.mix(ink, under));
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        self.field_said(r, f, placeholder, glyph, size, "");
    }
    /// The same, with a word at its end about what is written in it.
    pub fn field_said(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32, said: &str) {
        let on = self.st.field == Some(f);
        let q = (r.h / 2.0).min(SOFT);
        self.plate(r, q, if on { self.c.raised } else { self.c.well });
        if on && self.c.edge.is_some() {
            self.chosen(r, q, 0.0);
        }
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, q, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        s.detail = said.into();
        // A plus adds what was typed, like Enter. An input method has to finish its word first.
        if glyph == Some(g::ADD) && self.st.drafts.get(&f).is_some_and(|t| !t.text.trim().is_empty() && !t.composing()) {
            let side = r.h - 8.0;
            self.spot(rect(r.x + 23.0, r.cy(), 0.0, 0.0).center(side, side), placeholder, side / 2.0, Act::Submit(f));
        }
        if !said.is_empty() {
            let w = (self.p.measure(said, 11.5, 400).ceil() + 2.0).min(a.w * 0.6);
            self.right(said, a.cut_right(w), 11.5, 400, self.c.accent);
            a.cut_right(10.0);
        }
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection, inline IME composition and caret.
    pub fn edit(&mut self, mut a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = self.st.masked(f);
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.display_text() } else { t.text.clone() });
        // Keep the folder title centred during edits, including selection and IME text.
        let (sh, rtl) = (self.p.shared(), starts_rtl(&shown));
        let wide = sh.typed(&shown, size, 400, rtl);
        if f == Field::FolderName {
            let pad = ((a.w - if shown.is_empty() { self.p.measure(placeholder, size, 400) } else { wide }) / 2.0).max(0.0);
            a.cut_left(pad);
        }
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        // From where the text begins in the field, which is its right edge in a mirrored layout.
        let mirrored = self.p.mirrored();
        let left = sh.caret_at(&shown, size, 400, if on { t.display_caret() } else { t.caret }, rtl);
        let caret = if mirrored { wide - left } else { left };
        let pieces = |range| {
            let all = sh.pieces(&shown, size, 400, range, rtl).into_iter();
            all.map(|(l, r)| if mirrored { (wide - r, wide - l) } else { (l, r) }).collect::<Vec<_>>()
        };
        let preedit = on.then(|| t.preedit_range()).flatten();
        let marked = if on && preedit.is_none() { pieces(t.selection()) } else { vec![] };
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        for (l, r) in marked {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.p.typed(&shown, rect(a.x - shift, a.y, wide, a.h), size, 400, self.c.text, rtl);
        }
        for (l, r) in preedit.map(pieces).unwrap_or_default() {
            let y = a.cy() + size * 0.65;
            self.p.fill(rect(a.x + l - shift, y, (r - l).max(2.0), 1.5), 0.75, self.c.accent.alpha(0.85));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        let (k, b) = match i {
            IconRef::Glyph(gl) => return self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) => (k, self.st.app_icon(k)),
            IconRef::File(k) => (k, self.st.icon(k)),
        };
        match b {
            Some(b) => self.p.image_fit(&b, r, 1.0),
            None => letter(self.p, &self.c, &self.st.app_name(k), r),
        }
    }
    /// The title of a notification, and the website it comes from. A website writes the title itself, but not its address, so
    /// a long title never pushes that out.
    pub fn headline(&self, title: &str, site: Option<&str>, r: Rect, size: f32) {
        let Some(site) = site else { return self.text(title, r, size, 600, self.c.text) };
        let wide = |s: &str| self.p.measure(s, 11.5, 400).ceil() + 2.0;
        let w = wide(site).min(r.w * 0.5);
        let mut site = site.to_string();
        // The end of an address tells whose it is.
        while wide(&site) > w && !site.contains(' ') && site.chars().count() > 2 {
            site = format!("…{}", site.chars().skip(2).collect::<String>());
        }
        let t = (self.p.measure(title, size, 600).ceil() + 2.0).min(r.w - w - 8.0);
        self.text(title, rect(r.x, r.y, t, r.h), size, 600, self.c.text);
        self.text(&site, rect(r.x + t + 8.0, r.y + 1.0, w, r.h), 11.5, 400, self.c.dim);
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                if round {
                    portrait(self.p, &b, r);
                } else {
                    self.p.image(&b, r, r.h * 0.26, 1.0);
                }
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    /// What the keys do, along the foot of a panel: only those that would do something now, and as many as there is room for.
    pub fn keys(&self, mut foot: Rect, keys: &[(bool, &str, &str)]) {
        for (_, key, what) in keys.iter().filter(|k| k.0) {
            let (k, w) = (self.p.measure(key, 11.0, 600) + 12.0, self.p.measure(what, 11.5, 400) + 18.0);
            if foot.w < k + 7.0 + w {
                break;
            }
            let k = foot.cut_left(k);
            self.plate(k, 6.0, self.c.track);
            self.center(key, k, 11.0, 600, self.c.dim);
            foot.cut_left(7.0);
            self.text(what, foot.cut_left(w), 11.5, 400, self.c.faint);
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

/// Places for words next to each other. All are the same, unless a long word needs the room that a short one leaves.
fn shares(r: Rect, needs: &[f32], gap: f32) -> Vec<Rect> {
    let even = r.columns(needs.len(), gap);
    let spare = r.w - gap * (needs.len() as f32 - 1.0) - needs.iter().sum::<f32>();
    if spare < 0.0 || even.iter().zip(needs).all(|(e, n)| *n <= e.w) {
        return even;
    }
    let mut left = r;
    needs
        .iter()
        .map(|n| {
            let cell = left.cut_left(n + spare / needs.len() as f32);
            left.cut_left(gap);
            cell
        })
        .collect()
}

/// In a contrast theme the outline shows the shape, and the fill is the background text is meant for.
fn plate(p: &Painter, c: &Palette, r: Rect, radius: f32, col: Color) {
    match c.edge {
        Some(e) => {
            p.fill(r, radius, c.solid);
            p.stroke(r, radius, 1.0, e);
        }
        None => p.fill(r, radius, col),
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    plate(p, c, r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

/// Somebody of whom there is no picture: round, where the letter of an app has corners.
pub fn face(p: &Painter, c: &Palette, name: &str, r: Rect, opacity: f32) {
    let faded = |col: Color| col.alpha(col.a * opacity);
    p.exactly(|| p.fill(r, r.h / 2.0, faded(c.track)));
    let l: String = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.46, 600, faded(c.dim), Align::Center));
}

/// Their picture. A face is round however the corners are.
pub fn portrait(p: &Painter, b: &Rc<Bitmap>, r: Rect) {
    p.exactly(|| p.image(b, r, r.h / 2.0, 1.0));
}

/// Below words in `r` that lead somewhere: without an accent their colour is that of all the others.
pub fn underline(ui: &Ui, r: Rect, c: Color) {
    ui.p.fill(rect(r.x, (r.y + r.h * 0.89).round(), r.w, 1.0), 0.0, c.alpha(c.a * 0.55));
}

pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Number(n) => {
            p.exactly(|| p.fill(r, r.h / 2.0, c.accent));
            p.text(&n.to_string(), r, Ui::style(r.h * 0.66, 700, c.on_accent, Align::Center));
        }
        Drawn::Mark(s, col) => start_sign(p, c, *s, *col, r),
    }
}
/// A square picture that is painted here, by `paint` for this many pixels, once for each size and `kind` it is shown in.
fn painted(p: &Painter, kind: [u32; 3], r: Rect, paint: impl Fn(u32) -> Vec<u8>) {
    type Kept = Vec<((u32, [u32; 3]), Rc<Bitmap>)>;
    thread_local!(static KEPT: RefCell<Kept> = const { RefCell::new(vec![]) });
    let size = (r.h.min(r.w) * p.scale).round().max(1.0) as u32;
    let key = (size, kind);
    let b = KEPT.with_borrow_mut(|kept| match kept.iter().find(|k| k.0 == key) {
        Some((_, b)) => b.clone(),
        None => {
            // While one of them grows it has a new size with every picture.
            kept.truncate(40);
            let b = Bitmap::new(size, size, paint(size));
            kept.insert(0, (key, b.clone()));
            b
        }
    });
    let s = size as f32 / p.scale;
    // On whole pixels, so that its edges stay sharp.
    let on = |v: f32| (v * p.scale).round() / p.scale;
    p.image_fit(&b, rect(on(r.cx() - s / 2.0), on(r.cy() - s / 2.0), s, s), 1.0);
}
/// The mark of the app, with a light of this colour or in its own.
pub fn mark(p: &Painter, c: &Palette, light: Option<Color>, r: Rect) {
    let number = |c: Color| c.bytes().iter().fold(1, |n, b| n << 8 | *b as u32);
    painted(p, [number(c.text), light.map_or(0, number), 0], r, |size| smooth_core::mark::sign(size, light, c.text.alpha(1.0)));
}
/// The weather.
pub fn weather(p: &Painter, c: &Palette, sky: Sky, day: bool, r: Rect) {
    painted(p, [c.dark as u32, day as u32, 2 + sky as u32], r, |size| smooth_core::skies::sign(size, sky, day, c.dark));
}
/// What is on the Start button. All of them fill a good half of the place, so that none looks larger than the others.
pub fn start_sign(p: &Painter, c: &Palette, s: StartSign, own: Option<Color>, r: Rect) {
    let (x, y, u, col) = (r.cx(), r.cy(), r.h, own.unwrap_or(c.text));
    let line = u * 0.08;
    let bar = |dx: f32, dy: f32, w: f32, h: f32| p.fill(rect(x + dx - w / 2.0, y + dy - h / 2.0, w, h), w.min(h) / 2.0, col);
    let around = |w: f32, q: f32| p.stroke(rect(x - w / 2.0, y - w / 2.0, w, w), q, line, col);
    const FOUR: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    match s {
        StartSign::Mark => mark(p, c, own, r.center(u * 0.64, u * 0.64)),
        // Four drops around a point, two of them lighter, the same in every language.
        StartSign::Drops => {
            let (col, light) = own.map_or((c.accent, c.accent.mix(c.text, 0.55)), |c| (c, c.alpha(0.6)));
            for (dx, dy) in FOUR {
                let s = u * 0.285;
                let q = rect(x + if dx < 0.0 { -s - 1.0 } else { 1.0 }, y + if dy < 0.0 { -s - 1.0 } else { 1.0 }, s, s);
                p.fill(q, s * 0.38, if (dx * dy > 0.0) != p.mirrored() { col } else { light });
            }
        }
        StartSign::Dots => FOUR.into_iter().for_each(|(i, k)| bar(i * u * 0.15, k * u * 0.15, u * 0.17, u * 0.17)),
        StartSign::Grid => (0..9).map(|n| ((n % 3 - 1) as f32, (n / 3 - 1) as f32)).for_each(|(i, k)| bar(i * u * 0.21, k * u * 0.21, u * 0.12, u * 0.12)),
        StartSign::Dot => bar(0.0, 0.0, u * 0.36, u * 0.36),
        StartSign::Ring => around(u * 0.52, u * 0.26),
        StartSign::Square => around(u * 0.48, u * 0.14),
        StartSign::Lines => {
            bar(0.0, -u * 0.11, u * 0.56, line);
            bar(-u * 0.11, u * 0.11, u * 0.34, line);
        }
        StartSign::Plus => {
            bar(0.0, 0.0, u * 0.54, line);
            bar(0.0, 0.0, line, u * 0.54);
        }
        StartSign::Arrow => p.icon(g::UP, r, u * 0.58, col),
        StartSign::Magnifier => p.icon(g::SEARCH, r, u * 0.6, col),
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { tenths(v) };
    format!("{s} {}", smooth_core::i18n::tr(u))
}
/// With a digit after the point, unless that is a zero: `1.5`, but `80`.
pub fn tenths(v: f64) -> String {
    let s = format!("{v:.1}");
    match s.strip_suffix(".0") {
        Some(whole) => whole.into(),
        None if smooth_core::i18n::decimal_comma() => s.replace('.', ","),
        None => s,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use smooth_compose::stage;
    use smooth_core::edit::{Preedit, TextBox};

    /// Draws views out of sight, to see what they record.
    pub struct Easel(Rc<smooth_compose::Gfx>);
    /// A test that paints. All of them do that on the same thread, as the program does.
    pub fn paint(act: impl FnOnce(&Easel) + Send + 'static) {
        stage::play(|gfx| act(&Easel(gfx.clone())))
    }
    impl Easel {
        pub fn gfx(&self) -> &Rc<smooth_compose::Gfx> {
            &self.0
        }
        /// What the program does between two events.
        pub fn breathe(&self) {
            stage::breathe()
        }
        /// How far a long test has come, for whoever waits for it in vain.
        pub fn at(&self, what: &str) {
            stage::does(&format!("is in the test, at {what}"))
        }
        pub fn draw(&self, st: &State, ctx: Ctx, (w, h): (f32, f32), view: impl FnOnce(&mut Ui)) -> Out {
            let mut out = Out::default();
            let paint = |p: &mut Painter| {
                p.inner(rect(0.0, 0.0, w, h), |p| {
                    let mut ui = Ui::new(p, st, ctx, &What::Home);
                    view(&mut ui);
                    out = ui.done();
                })
            };
            self.0.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, paint).unwrap();
            out
        }
    }
    pub fn state() -> State {
        State::new(Default::default(), Default::default())
    }
    /// Numbers drawn by lot below what is asked for, the same ones every time.
    pub fn lots() -> impl FnMut(usize) -> usize {
        let mut now = 0x9E37_79B9_7F4A_7C15_u64;
        move |below| {
            now ^= now << 13;
            now ^= now >> 7;
            now ^= now << 17;
            (now >> 11) as usize % below
        }
    }
    pub fn screen(h: f32) -> Ctx {
        Ctx { w: 1920.0, h, ..Default::default() }
    }

    #[test]
    fn the_plus_adds_what_was_typed() {
        paint(|easel| {
            let mut st = state();
            // Whether a click on the sign adds, and one on the text beside it.
            let adds = |st: &State, glyph| {
                let out = easel.draw(st, screen(1080.0), (300.0, 40.0), |ui| ui.field(rect(0.0, 0.0, 300.0, 40.0), Field::Agenda, "Add", Some(glyph), 13.0));
                [23.0, 60.0].map(|x| out.spots.iter().rfind(|s| s.r.contains(x, 20.0)).is_some_and(|s| matches!(s.act, Act::Submit(Field::Agenda))))
            };
            assert_eq!(adds(&st, g::ADD), [false, false], "nothing to add yet");
            st.drafts.insert(Field::Agenda, TextBox::new("  "));
            assert_eq!(adds(&st, g::ADD), [false, false]);
            st.drafts.insert(Field::Agenda, TextBox::new("lunch 13:00"));
            assert_eq!(adds(&st, g::ADD), [true, false]);
            assert_eq!(adds(&st, g::SEARCH), [false, false], "only a plus adds");
            // An input method is not done with the word.
            st.drafts.get_mut(&Field::Agenda).unwrap().preedit = Some(Preedit { text: "に".into(), cursor: 1 });
            assert_eq!(adds(&st, g::ADD), [false, false]);
        });
    }
    #[test]
    fn from_right_to_left_all_is_where_it_is_seen() {
        paint(|easel| {
            let mut st = state();
            let all = rect(0.0, 0.0, 300.0, 40.0);
            let view = |ui: &mut Ui| {
                let mut a = all;
                ui.spot(a.cut_left(50.0), "first", 8.0, Act::Focus);
                let song = a.cut_right(100.0);
                ui.spot(ui.fixed(rect(song.x, 0.0, 10.0, 40.0), song), "begins", 0.0, Act::Focus);
                ui.out.body = Some((a, 80.0));
            };
            let places = |st: &State| {
                let out = easel.draw(st, screen(1080.0), (300.0, 40.0), view);
                (out.spots[0].r.x, out.spots[1].r.x, out.body.unwrap().0.x)
            };
            assert_eq!(places(&st), (0.0, 200.0, 50.0));
            st.rtl = true;
            assert_eq!(places(&st), (250.0, 0.0, 100.0), "a song still begins on the left of its place");
        });
    }
    #[test]
    fn the_caret_goes_the_way_the_text_is_read() {
        paint(|easel| {
            let mut st = state();
            st.field = Some(Field::Agenda);
            let mut caret = |rtl: bool, text: &str, at: usize| {
                let mut t = TextBox::new(text);
                t.place(at, false);
                st.rtl = rtl;
                st.drafts.insert(Field::Agenda, t);
                easel.draw(&st, screen(1080.0), (300.0, 40.0), |ui| ui.edit(rect(0.0, 0.0, 300.0, 40.0), Field::Agenda, "", 13.0)).caret.unwrap()
            };
            let sh = smooth_compose::Gfx::fonts().unwrap();
            let near = |a: f32, b: f32| assert!((a - b).abs() < 0.1, "{a} is not {b}");
            for (text, rtl) in [("lunch 13:00", false), ("غداء 13:00", true)] {
                let (n, wide) = (text.chars().count(), sh.typed(text, 13.0, 400, rtl));
                // The first letter is on one side, the end on the other.
                let ends = if rtl { [wide, 0.0] } else { [0.0, wide] };
                near(caret(false, text, 0).x, ends[0]);
                near(caret(false, text, n).x, ends[1]);
                // In a mirrored layout the text stands at the right edge, but is itself what it was.
                near(caret(true, text, 0).right(), 300.0 - wide + ends[0]);
                near(caret(true, text, n).right(), 300.0 - wide + ends[1]);
            }
            // A click puts it back where it stood.
            for (text, rtl) in [("lunch 13:00", false), ("سلام بر همه", true), ("مرحبا", true)] {
                for i in 0..=text.chars().count() {
                    assert_eq!(sh.char_at(text, 13.0, 400, sh.caret_at(text, 13.0, 400, i, rtl), rtl), i, "{text}");
                }
                assert_eq!(sh.pieces(text, 13.0, 400, (0, 3), rtl).len(), 1);
            }
            // A name in Latin letters is marked in a piece of its own.
            assert!(sh.pieces("هذا Smooth هنا", 13.0, 400, (2, 6), true).len() > 1);
            assert_eq!(sh.pieces("Smooth", 13.0, 400, (2, 2), false), []);
        });
    }
    #[test]
    fn what_lights_up_is_as_round_as_what_it_lies_on() {
        paint(|easel| {
            let mut st = state();
            let mut round = |corners: f32| {
                st.cfg.look.corners = corners;
                let out = easel.draw(&st, screen(1080.0), (200.0, 80.0), |ui| {
                    let r = rect(0.0, 0.0, 120.0, 36.0);
                    ui.button(r, None, "OK", Kind::Primary, Act::Close);
                    ui.out.ring = Some((r, 12.0));
                });
                (out.spots[0].glow, out.ring.map(|r| r.1), crate::views::radius(&st, &What::Home, (456.0, 700.0)))
            };
            assert_eq!(round(100.0), (Some(SOFT), Some(12.0), 28.0));
            assert_eq!(round(50.0), (Some(SOFT / 2.0), Some(6.0), 14.0));
            assert_eq!(round(0.0), (Some(0.0), Some(0.0), 0.0));
            assert_eq!(round(150.0), (Some(18.0), Some(18.0), 42.0));
        });
    }
    #[test]
    fn a_long_word_gets_the_room_of_a_short_one() {
        let r = rect(10.0, 0.0, 206.0, 28.0);
        let widths = |needs: &[f32]| shares(r, needs, 3.0).iter().map(|c| c.w.round() as i32).collect::<Vec<_>>();
        assert_eq!(widths(&[60.0, 66.0, 20.0]), [67, 67, 67], "all fit as they are");
        assert_eq!(widths(&[110.0, 40.0, 38.0]), [114, 44, 42]);
        assert_eq!(widths(&[150.0, 90.0, 40.0]), [67, 67, 67], "nothing to give");
        let all = shares(r, &[110.0, 40.0, 38.0], 3.0);
        assert!((all[2].right() - r.right()).abs() < 0.01 && (all[1].x - all[0].right() - 3.0).abs() < 0.01);
        assert!(shares(r, &[], 3.0).is_empty());
    }
    #[test]
    fn a_slow_picture_does_not_cut_a_way_short() {
        let (m, start, on) = (Moves::default(), Instant::now(), Some(Spring::new(22.0, 0.82)));
        let at = |ms: u64, to: f32| {
            m.begin(start + Duration::from_millis(ms), on);
            let v = m.value(1, to, to, false);
            m.end();
            v
        };
        assert_eq!([at(0, 0.0), at(5000, 1.0)], [0.0, 0.0], "it sets out");
        let v = at(5400, 1.0);
        assert!(v > 0.05 && v < 0.6, "{v} after a picture that took long");
        let mut ms = 5400;
        while m.under_way() && ms < 7000 {
            ms += 16;
            at(ms, 1.0);
        }
        assert!(ms < 6400 && at(ms + 16, 1.0) == 1.0, "there after {} ms", ms - 5400);
        // What rests has no clock of its own.
        assert_eq!([at(60000, 0.0), at(60000, 0.0)], [1.0, 1.0]);
    }
    /// Numbers come, go and get another place at any time. On a picture without movement each of them is where it belongs, also those that
    /// were on their way there before.
    #[test]
    fn without_movement_everything_is_there() {
        let (m, mut below, mut now, on) = (Moves::default(), tests::lots(), Instant::now(), Some(Spring::new(22.0, 0.82)));
        let (mut to, mut stopped) = (vec![], 0);
        for name in 0..4000 {
            let n = to.len();
            match below(4) {
                0 if n < 12 => to.push((name, below(400) as f32)),
                1 if n > 0 => drop(to.remove(below(n))),
                2 if n > 0 => to[below(n)].1 = below(400) as f32,
                _ => {}
            }
            now += Duration::from_millis([2, 16, 300, 60_000][below(4)]);
            let (moves, was) = (below(5) > 0, m.under_way());
            m.begin(now, on.filter(|_| moves));
            let at: Vec<f32> = to.iter().map(|t| m.value(t.0, 0.0, t.1, false)).collect();
            m.end();
            if !moves {
                assert!(!m.under_way() && to.iter().zip(&at).all(|(t, at)| t.1 == *at), "{at:?} instead of {to:?}");
                stopped += was as usize;
            }
        }
        assert!(stopped > 300, "{stopped}");
    }
}
