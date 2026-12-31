//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Pages, Place, Surface, ROOM};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::painter::Shared;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Shape, Thumbs};
use smooth_core::aim::Goal;
use smooth_core::color::Color;
use smooth_core::config::{Backing, Edge, Glass as Kind, Hide, Island, StartAt, SwitcherAt, TrayDrop};
use smooth_core::layout::Seat;
use smooth_core::{rect, Between, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::{strip_rect, Strip};
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The three buttons of a window together, in pixels at 100 % scaling.
const BUTTONS: f32 = 138.0;
/// How high they are at most.
const BUTTONS_HIGH: f32 = 48.0;

/// Pixels of an edge those buttons take on a screen. They follow its scaling, not the size chosen for the bar.
fn buttons(edge: Edge, scale: f32, whole: i32) -> i32 {
    ((if edge.upright() { BUTTONS_HIGH } else { BUTTONS } * scale).round() as i32).min(whole)
}

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    pub from: Stem,
    /// The island that turns into it. Without one it floats.
    pub island: Option<Island>,
}

/// What something open hangs on: a place on the screen, and which button of ours is there. The bar makes room, for a panel, a
/// notification or one app more, and what is open beside it goes along. So the button is found again whenever everything gets its
/// place, and nobody has to know why it has moved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stem {
    /// An island, a button, the point of a click.
    pub at: Rect,
    on: Option<Part>,
}
/// A button as it was when something opened there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    slot: Slot,
    name: u64,
    /// On its surface, and the corner of that on the screen.
    r: Rect,
    corner: (f32, f32),
}
/// Stands for the name of a button where all of the surface is meant.
const WHOLE: u64 = 0;
/// The first part of the island of the date on an upright bar, while something goes on.
pub const SIGN: Place = Place::Chrome(0);
impl From<Rect> for Stem {
    /// A place that stays where it is.
    fn from(at: Rect) -> Stem {
        Stem { at, on: None }
    }
}
impl Stem {
    /// The same, for something that opens at a point of it.
    pub fn point(self, x: f32, y: f32) -> Stem {
        Stem { at: rect(x, y, 0.0, 0.0), ..self }
    }
    /// It is on the status bar, away from the bar itself.
    pub fn hangs(&self) -> bool {
        self.on.is_some_and(|on| on.slot == Slot::Top)
    }
    /// Where that is now. `there`: a surface, if it is still there, and its buttons.
    fn now(&self, there: impl FnOnce(Slot) -> Option<(Rect, Vec<(u64, Rect)>)>) -> Rect {
        let Some((on, (whole, spots))) = self.on.and_then(|on| Some((on, there(on.slot)?))) else { return self.at };
        // When it is gone or says something else by now, what is nearest to it stands for it.
        let far = |s: &(u64, Rect)| (s.0 != on.name, (s.1.cx() - on.r.cx()).abs() + (s.1.cy() - on.r.cy()).abs());
        let best = spots.into_iter().filter(|_| on.name != WHOLE).min_by(|a, b| far(a).0.cmp(&far(b).0).then(far(a).1.total_cmp(&far(b).1)));
        let now = best.map_or(rect(0.0, 0.0, whole.w, whole.h), |s| s.1).offset(whole.x, whole.y);
        let was = on.r.offset(on.corner.0, on.corner.1);
        if self.at == was {
            now
        } else {
            self.at.offset(now.cx() - was.cx(), now.cy() - was.cy())
        }
    }
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Lands>,
}
/// Where a window comes to rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lands {
    /// Wherever it is let go of.
    There(Landing),
    /// Among others that share the screen, at the place nearest to that.
    Among(isize, Goal),
}
impl Lands {
    /// The screen, and what will be seen of it on the desktop.
    fn seen(&self) -> (isize, Rect) {
        match self {
            Lands::There(l) => (l.monitor, l.seen),
            Lands::Among(monitor, g) => (*monitor, crate::tiles::as_rect(g.place)),
        }
    }
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, p: &Panel) -> Option<Island> {
    let island = p.island.filter(|_| !floats(st, &p.what))?;
    let there = |i: &Island| st.islands_on(p.monitor).any(|k| k == *i);
    // By now it may be gone, with the last phone for instance. On a screen where there is none for it, the panel floats.
    Some(island).filter(there).or(panel_owner(&p.what)).filter(there)
}
/// Whether a panel that could grow out of an island opens beside the bar instead. Start can do so on its own.
pub fn floats(st: &State, w: &What) -> bool {
    panel_owner(w).is_some() && (st.floats() || *w == What::Start && st.cfg.search.start_at != StartAt::Pill)
}
/// Start can open in the middle of the screen too.
fn centred(st: &State, w: &What) -> bool {
    *w == What::Start && st.cfg.search.start_at == StartAt::Middle
}
/// Where a panel is going to be: the island that turns into it, if one does, and what was pressed for it, if anything was.
/// `by`: the same, with the surface it is on. `open`: the panel that makes room for this one. `there`: whether an island is
/// on the screen.
pub fn stand(st: &State, what: &What, by: Option<(Slot, Stem)>, open: Option<&Panel>, there: impl Fn(Island) -> bool) -> (Option<Island>, Option<Stem>) {
    let start = open.is_some_and(|p| p.what == What::Start);
    let (island, from) = match (by, open) {
        // Start has the apps at its foot, so it comes out of nothing else.
        (Some((Slot::Bar(Island::Apps), r)), _) if *what == What::Start => (Some(Island::Apps), Some(r)),
        _ if *what == What::Start => (Some(Island::Apps), None),
        // Whatever else is asked for there leaves the apps in reach.
        (Some((Slot::Bar(Island::Apps), r)), _) if !start => (None, Some(r)),
        (Some((Slot::Bar(i), r)), _) if i != Island::Apps => (Some(i), Some(r)),
        // What is pressed in a panel opens in its place. What was found with Start has a place of its own.
        (Some((Slot::Pop | Slot::Menu, _)), Some(p)) if !start => (grows_from(st, p), Some(p.from)),
        (Some((Slot::Menu, r)), None) => (None, Some(r)),
        // The status bar stays as it is.
        (Some((Slot::Top, r)), _) => (None, Some(r)),
        _ => {
            // With the date up there alone, what belongs to it hangs below it.
            let owner = panel_owner(what).filter(|i| *i != Island::Status || !st.date_above());
            (own_island(what).filter(|i| there(*i)).or(owner), None)
        }
    };
    (island.filter(|_| !st.floats() && panel_owner(what).is_some()), from)
}
/// The island that stands for this panel alone.
pub fn own_island(w: &What) -> Option<Island> {
    match w {
        What::Mail => Some(Island::Mail),
        What::Phone => Some(Island::Phone),
        What::Discord(_) => Some(Island::Discord),
        What::Widget(i) => Some(*i).filter(|i| *i != Island::Apps),
        _ => None,
    }
}

/// The island that turns into it when it has none of its own on the bar. Only what is about the apps, a menu, a tip and what
/// stands in the middle of the screen always float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Start => Some(Island::Apps),
        What::Quick(_) | What::Calendar | What::Weather | What::Home | What::Player | What::Code | What::Clips | What::Shot | What::Update(_) => Some(Island::Status),
        What::Desk | What::Tiles | What::Memos | What::Downloads | What::Mail | What::Phone | What::Discord(_) => Some(Island::Status),
        What::Widget(i) if *i != Island::Apps => Some(Island::Status),
        _ => None,
    }
}
/// What of `r` something that floats opens up from and goes back to: the end next to its button, and as wide as that, so that the
/// button itself is never covered. A menu has its width from the start.
fn cradle(w: &What, r: Rect, from: Rect) -> Rect {
    let menu = matches!(w, What::Menu(_));
    // On one side of it, as beside an upright bar.
    let aside = from != Rect::default() && (from.right() <= r.x || from.x >= r.right()) && from.cy() > r.y && from.cy() < r.bottom();
    if aside {
        let (wide, high) = (30.0f32.min(r.w), if menu { r.h } else { from.h.clamp(44.0, 200.0).min(r.h) });
        return rect(if r.cx() > from.cx() { r.x } else { r.right() - wide }, (from.cy() - high / 2.0).between(r.y, r.bottom() - high), wide, high);
    }
    let (wide, high) = (if menu { r.w } else { from.w.clamp(44.0, 200.0).min(r.w) }, 30.0f32.min(r.h));
    // Without a button it is the middle.
    let x = if from == Rect::default() { r.cx() } else { from.cx() } - wide / 2.0;
    rect(x.between(r.x, r.right() - wide), if r.cy() > from.cy() { r.y } else { r.bottom() - high }, wide, high)
}
/// The point of `r` that is closest to its button.
fn near(r: Rect, from: Rect) -> (f32, f32) {
    (from.cx().between(r.x, r.right()), from.cy().between(r.y, r.bottom()))
}
/// What of something on the bar still is the bar: an island is as a whole, and Start keeps the apps next to the edge.
fn row(st: &State, s: &Surface) -> Option<Rect> {
    let (r, h) = (s.rect, views::bar::H);
    match s.what {
        What::Island(_) => Some(r),
        What::Start => Some(rect(r.x, if st.edge() == Edge::Bottom { r.bottom() - h } else { r.y }, r.w, h)),
        _ => None,
    }
}
/// The settings are the only window here that stays while others come and go.
fn below(w: &What) -> bool {
    matches!(w, What::Settings(_))
}
/// It is on its way out and is wanted again. Menus open somewhere else each time.
fn recall(leaving: &mut Vec<(Surface, Option<Carrier>)>, w: &What) -> Option<Surface> {
    let i = leaving.iter().position(|(s, c)| c.is_none() && s.what == *w && !matches!(w, What::Menu(_)))?;
    Some(leaving.remove(i).0)
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// What can be taken somewhere else.
pub fn moves(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_))
}

/// Where something goes that is open and hangs on `from`. `apps`: their island, if its icons get larger under the pointer.
pub fn place_of(st: &State, sh: &Shared, ctx: Ctx, w: &What, from: Rect, apps: Option<Rect>) -> Rect {
    let s = views::size(st, sh, ctx, w);
    match w {
        w if moves(w) => layout::window(st, ctx, s, st.window),
        What::Switcher if st.cfg.switcher.place == SwitcherAt::Bar => {
            let edge = st.edge();
            let middle = Seat { at: edge.turn(ctx.free()).0 / 2.0, ..Default::default() };
            layout::above(st, ctx, ctx.place(edge, middle), s, 10.0)
        }
        w if in_the_middle(w) => layout::middle(ctx, s),
        w if centred(st, w) => views::start::middle(st, ctx, s),
        What::StartFolder(_) => from.center(s.0, s.1),
        What::Menu(_) => layout::at(st, ctx, from.x, from.y, s),
        // Magnified apps reach above the bar.
        What::Tip(_) => layout::above(st, ctx, from, s, if apps.is_some_and(|a| a.contains(from.cx(), from.cy())) { 19.0 } else { 9.0 }),
        w if panel_owner(w).is_some() => layout::popover(st, ctx, from, s),
        _ => layout::above(st, ctx, from, s, 10.0),
    }
}

/// Room around the bar for magnified apps and for the light where the pointer calls it.
const REACH: f32 = 40.0;

/// Tie what is drawn to the edge of the window that stays where it is when the window gets larger or smaller.
fn pin(desk: &ContainerVisual, edge: Edge, m: &Monitor) -> Result<()> {
    let (x, y) = match edge {
        Edge::Bottom => (0.0, 1.0),
        Edge::Right => (1.0, 0.0),
        Edge::Top | Edge::Left => (0.0, 0.0),
    };
    desk.SetRelativeOffsetAdjustment(Vector3 { X: x, Y: y, Z: 0.0 })?;
    desk.SetOffset(Vector3 { X: -x * m.w as f32, Y: -y * m.h as f32, Z: 0.0 })
}

/// A rounded box that takes clicks, in pixels: `left, top, right, bottom, radius`.
type Patch = (i32, i32, i32, i32, i32);

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the island of the date, because it has something to say.
    News,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::News,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::News => i == Island::Status,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    /// The settings, while something else is open as well. They stay until somebody closes them, to see what a change does.
    pub stays: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island that is being dragged: on which screen, and where its middle is. On the others it only changes places.
    pub held: Option<(isize, Island, f32)>,
    pub cargo: Option<Cargo>,
    /// Where a window goes that the user drags by its title bar: the screen, and the part of the desktop.
    pub aim: Option<(isize, Rect)>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    /// A message away from the bar.
    Toast,
    /// A folder of Start.
    Folder,
    Sheet,
    Pop,
    /// What an upright bar tells next to it.
    Beside,
    Bar(Island),
    /// The status bar.
    Top,
}

/// What is open on a screen besides the islands: at most one of each.
#[derive(Default)]
struct Open {
    pop: Option<Surface>,
    sheet: Option<Surface>,
    folder: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    toast: Option<Surface>,
    beside: Option<Surface>,
    top: Option<Surface>,
    /// The picture under the pointer.
    cargo: Option<Surface>,
}
impl Open {
    fn all(&self) -> impl Iterator<Item = &Surface> {
        [&self.pop, &self.sheet, &self.folder, &self.menu, &self.tip, &self.toast, &self.beside, &self.top, &self.cargo].into_iter().flatten()
    }
    fn all_mut(&mut self) -> impl Iterator<Item = &mut Surface> {
        [&mut self.pop, &mut self.sheet, &mut self.folder, &mut self.menu, &mut self.tip, &mut self.toast, &mut self.beside, &mut self.top, &mut self.cargo].into_iter().flatten()
    }
    fn get(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Toast => self.toast.as_ref(),
            Slot::Folder => self.folder.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Beside => self.beside.as_ref(),
            Slot::Top => self.top.as_ref(),
            Slot::Bar(_) => None,
        }
    }
    fn get_mut(&mut self, s: Slot) -> Option<&mut Surface> {
        match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Toast => self.toast.as_mut(),
            Slot::Folder => self.folder.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Beside => self.beside.as_mut(),
            Slot::Top => self.top.as_mut(),
            Slot::Bar(_) => None,
        }
    }
}

/// How often to ask again for the same strip. Explorer may have its reasons, and asking moves maximised windows.
const STRIP_TRIES: u8 = 5;

/// Whether to ask Explorer for the strip once more. It gets a few tries, and all of them again once the strip has held.
fn ask_again(tries: &mut u8, lost: bool) -> bool {
    *tries = if lost { tries.saturating_add(1) } else { 0 };
    lost && *tries <= STRIP_TRIES
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    /// How much of the screen `show` covers, from the edge of the bar.
    extent: i32,
    /// Another edge needs another `Overlay`.
    pub edge: Edge,
    /// How far the bar reaches from the edge, in units of the interface.
    depth: f32,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// A point of glass above the bar, see `feel`.
    feeler: SpriteVisual,
    /// One piece of glass from side to side, under the islands.
    band: Option<Glass>,
    /// A window fills this screen, up to the bar.
    pub filled: bool,
    /// The thin line where a hidden bar is, and its colour.
    line: Option<(Frame, Color)>,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    /// The settings lie below both: what is opened next to them is wanted now.
    rear: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    /// The same for the status bar.
    top_style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    strip: Option<Strip>,
    /// That for the status bar, unless it is part of the other one.
    crest: Option<Strip>,
    strip_tries: u8,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    open: Open,
    /// The outline and the shade of the place a window goes to.
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// What was open before.
    shelf: Pages,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the island of the date. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<Patch>,
    /// Where clicks are to count from now on, once the picture is out.
    clicks: Option<Vec<Patch>>,
    pub side: Side,
    /// The date is out without the others, so it takes a place of its own.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    /// The status bar is in sight.
    crown: bool,
    /// Every click on this screen ends up with us.
    covers: bool,
    /// The upper right corner is left to the buttons of a window.
    spared: bool,
    /// What a tray icon has opened, while this is to stay below it.
    guest: isize,
    hide_at: Option<Instant>,
    /// The showing window is gone from the screen.
    out: bool,
}

impl Overlay {
    /// `covered`: something is full screen there, so it starts out of sight. `game`: as after `vanish`.
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor, covered: bool, game: bool) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input, covered, game).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize, covered: bool, game: bool) -> Result<Overlay> {
        let (scale, edge) = (m.scale * st.cfg.general.size / 100.0, st.edge());
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;
        // Holds everything at its place on the screen, whatever the size of `show`.
        let desk = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&desk)?;
        pin(&desk, edge, m)?;
        let (rear, bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let touch = Touch::new(gfx, edge.turn((620.0 * scale, 150.0 * scale)), Self::glow(st))?;
        let feeler = c.CreateSpriteVisual()?;
        feeler.SetSize(Vector2 { X: 1.0, Y: 1.0 })?;
        let kids = desk.Children()?;
        kids.InsertAtTop(&feeler)?;
        kids.InsertAtTop(&touch.visual)?;
        kids.InsertAtTop(&rear)?;
        kids.InsertAtTop(&bars)?;
        kids.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale, top: st.top_on(m.id), over: 0.0 },
            m: m.clone(),
            scale,
            show,
            extent: if edge.upright() { m.w } else { m.h },
            edge,
            depth: layout::strip(st),
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            feeler,
            band: None,
            filled: false,
            line: None,
            rear,
            bars,
            panels,
            touch,
            style: GlassStyle::new(Backdrop::Solid, scale),
            top_style: GlassStyle::new(Backdrop::Solid, scale),
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            thumbs_for: vec![],
            strip: None,
            crest: None,
            strip_tries: 0,
            bar: vec![],
            carriers: vec![],
            open: Open::default(),
            target: None,
            leaving: vec![],
            shelf: Pages::new(ROOM),
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            clicks: None,
            side: if covered { Side::Gone } else { Side::Here },
            alone: false,
            unseen: false,
            kept_off: covered,
            crown: false,
            covers: false,
            spared: false,
            guest: 0,
            hide_at: None,
            out: false,
        };
        if !covered {
            win::visible(show, true);
        }
        if !game {
            win::visible(input, true);
        }
        Ok(o)
    }
    /// Where the icon of an app rests, in pixels of the desktop.
    pub fn icon(&self, id: &str) -> Option<[i16; 4]> {
        let bar = self.surface(Slot::Bar(Island::Apps)).filter(|_| self.side.shows(Island::Apps))?;
        let r = bar.page.out.sprites.iter().find(|s| s.key == id)?.r.offset(bar.rect.x, bar.rect.y);
        pixels(r, self.scale, (self.m.x, self.m.y))
    }
    fn glow(st: &State) -> Color {
        st.pal.accent.alpha(0.55)
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// The keyboard on the screen covers this part of the desktop: everything moves above it.
    pub fn make_room(&mut self, keyboard: Option<(i32, i32, i32, i32)>) {
        let m = &self.m;
        let free = keyboard.map_or(m.h, |r| smooth_core::layout::above_keyboard((m.x, m.y, m.x + m.w, m.y + m.h), r));
        self.ctx.h = free as f32 / self.scale;
    }
    fn whole_screen(&self) -> (f32, f32) {
        (self.m.w as f32, self.m.h as f32)
    }
    /// A place on this screen as the bar sees it, in units of the interface.
    pub fn seat(&self, r: Rect) -> Seat {
        self.ctx.seat(self.edge, r)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }
    /// Where along the bar a place on the desktop is.
    pub fn along(&self, (sx, sy): (i32, i32)) -> f32 {
        let (x, y) = self.desktop_point(sx, sy);
        self.seat(rect(x, y, 0.0, 0.0)).at
    }
    /// How many pixels a place on the desktop is away from the edge of the bar.
    pub fn off_edge(&self, (sx, sy): (i32, i32)) -> i32 {
        self.edge.seat(self.whole_screen(), rect((sx - self.m.x) as f32, (sy - self.m.y) as f32, 0.0, 0.0)).off as i32
    }
    /// The other way round: a point, and the rectangle it is in.
    pub fn on_desktop(&self, at: (f32, f32), r: Rect) -> (i32, i32, RECT) {
        let point = |x: f32, y: f32| (self.m.x + (x * self.scale).round() as i32, self.m.y + (y * self.scale).round() as i32);
        let ((x, y), (left, top), (right, bottom)) = (point(at.0, at.1), point(r.x, r.y), point(r.right(), r.bottom()));
        (x, y, RECT { left, top, right, bottom })
    }

    /// Make the glass anew. `wall`: a blurred picture of the wallpaper, for glass that is made of that.
    pub fn restyle(&mut self, st: &State, motion: Motion, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let motion = self.pace(motion);
        let kinds = [false, true].map(|top| st.glass_kind(top));
        let wall = match wall.filter(|_| kinds.contains(&Kind::Wallpaper)) {
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| {
                    p.image(b, p.area(), 0.0, 1.0);
                    let h = st.pal.haze();
                    p.fill(p.area(), 0.0, if st.pal.dark { Color::BLACK.alpha(1.0 - h.to) } else { Color::WHITE.alpha(h.from) });
                })?;
                l.stretch()?;
                let brush: CompositionBrush = l.brush().cast()?;
                self.wall = Some(l);
                Some(brush)
            }
            None => None,
        };
        let backdrop = |g| match (g, &wall) {
            (Kind::Solid, _) => Backdrop::Solid,
            (Kind::Clear, _) => Backdrop::Clear,
            (Kind::Wallpaper, Some(w)) => Backdrop::Wallpaper(w.clone()),
            // Until its picture is there.
            _ => Backdrop::Live,
        };
        [self.style, self.top_style] = kinds.map(|g| GlassStyle::new(backdrop(g), self.scale));
        self.feel(st)?;
        let mut done = Ok(());
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain(self.open.all_mut()) {
            // As in `refresh`, one that fails does not keep the others from it.
            done = done.and(s.redo(&cx, if s.what == What::Top { &self.top_style } else { &self.style }));
        }
        if let Some(b) = &self.band {
            b.style(&self.style, &self.band_colors(st))?;
        }
        self.target = None;
        if let Some((l, _)) = self.line.take() {
            self.bars.Children()?.Remove(&l.visual)?;
        }
        // Those have the old colours.
        self.shelf.clear();
        done.and(self.touch.tint(Self::glow(st)))
    }
    /// What the bar and the status bar have a button for, Start first.
    pub fn panels(&self) -> Vec<What> {
        let mut all = vec![What::Start];
        for s in self.bar.iter().map(|b| &b.1).chain(&self.open.top) {
            for spot in &s.page.out.spots {
                if let Act::Toggle(w) = &spot.act {
                    if !all.contains(w) {
                        all.push(w.clone());
                    }
                }
            }
        }
        all
    }
    /// Paint this panel while nobody is waiting for it, if there is still room for more. Returns whether there was anything to do.
    pub fn rehearse(&mut self, st: &State, motion: Motion, what: &What) -> Result<bool> {
        if self.shelf.has(what) || self.shelf.used() > ROOM * 2 / 3 || self.surfaces().any(|s| s.what == *what) {
            return Ok(false);
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let (w, h) = views::size(st, &self.gfx.shared, self.ctx, what);
        let s = Surface::new(&cx, &self.style, (self.m.w as f32, self.m.h as f32), what, rect(0.0, 0.0, w, h), (0.0, 0.0))?;
        s.end(&self.shelf);
        Ok(true)
    }

    /// Keep maximised windows off the bar, if it is `on`, and off the status bar.
    pub fn reserve(&mut self, st: &State, on: bool, crown: bool) {
        let [bar, over] = self.strips(st);
        if on {
            self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, self.edge, bar);
        } else {
            self.strip = None;
        }
        // One at the top is high enough for both.
        if crown && over > 0 && !(on && self.edge == Edge::Top) {
            self.crest.get_or_insert_with(|| Strip::new(self.input, win::STRIP)).set(&self.m, Edge::Top, over);
        } else {
            self.crest = None;
        }
        if self.strip.is_none() && self.crest.is_none() {
            self.strip_tries = 0;
        }
    }
    /// How high the status bar is, if there is one that never hides.
    fn standing(&self, st: &State) -> f32 {
        if st.top_on(self.m.id) && st.cfg.status.hide == Hide::Never {
            st.cfg.status.height
        } else {
            0.0
        }
    }
    /// From where to where the bar goes along its edge, with a little room beside it, in pixels of the desktop.
    pub fn reach(&self) -> [i32; 2] {
        const BESIDE: f32 = 48.0;
        let ((from, whole), k) = (if self.edge.upright() { (self.m.y, self.m.h) } else { (self.m.x, self.m.w) }, self.scale);
        let ends = |r: Rect| (self.edge.turn((r.x, r.y)).0, self.edge.turn((r.right(), r.bottom())).0);
        let (a, b) = self.bar.iter().map(|(_, s)| ends(s.rect)).fold((f32::MAX, f32::MIN), |all, r| (all.0.min(r.0), all.1.max(r.1)));
        if a > b {
            return [from, from + whole];
        }
        [a - BESIDE, b + BESIDE].map(|x| from + (x * k) as i32)
    }
    /// The part of the screen the status bar takes when it is there: `left, top, right, bottom`.
    pub fn top_area(&self, st: &State) -> (i32, i32, i32, i32) {
        let m = &self.m;
        (m.x, m.y, m.x + m.w, m.y + (st.cfg.status.height * self.scale).round() as i32)
    }
    /// How deep they are in pixels: that of the bar and that of the status bar.
    fn strips(&self, st: &State) -> [i32; 2] {
        let over = self.standing(st);
        let bar = layout::strip(st) + if self.edge == Edge::Top { over } else { 0.0 };
        [bar, over].map(|h| (h * self.scale).round() as i32)
    }
    /// Where the screen begins below the status bar.
    pub fn under(&self, st: &State) -> i32 {
        self.m.y + self.strips(st)[1]
    }
    /// Reserve the strips again if Explorer dropped one from this screen's work area. As new ones, since the old ones may still
    /// be on Explorer's list without counting.
    pub fn check_strip(&mut self, st: &State) {
        let (on, over) = (self.strip.is_some(), self.crest.is_some());
        // With several screens Explorer takes seconds for all of them. A strip it has not come to yet is not lost.
        if !on && !over || !smooth_platform::taskbar::calm(Duration::from_secs(1)) {
            return;
        }
        let Some(work) = smooth_platform::taskbar::work_area(self.m.id) else { return };
        let bare = |edge, deep| smooth_platform::taskbar::strip_uncovered(work, &self.m, edge, deep);
        let [bar, crest] = self.strips(st);
        if ask_again(&mut self.strip_tries, on && bare(self.edge, bar) || over && bare(Edge::Top, crest)) {
            (self.strip, self.crest) = (None, None);
            self.reserve(st, on, over);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let over = if self.edge == Edge::Top { self.standing(st) } else { 0.0 };
        let r = strip_rect(&self.m, self.edge, ((over + st.cfg.bar.distance + views::bar::ROW_H) * self.scale).round() as i32);
        (r.left, r.top, r.right, r.bottom)
    }
    pub fn forget_strip(&mut self) {
        (self.strip, self.crest, self.strip_tries) = (None, None, 0);
    }

    /// The bar is one piece now. What is full screen has nothing of the kind next to it.
    fn whole(&self, st: &State) -> bool {
        let wanted = match st.cfg.bar.backing {
            Backing::Off => false,
            Backing::Filled => self.filled,
            Backing::Always => !self.kept_off,
        };
        wanted && self.side == Side::Here
    }
    fn band_colors(&self, st: &State) -> smooth_core::color::Palette {
        views::palette(st, &What::Island(Island::Apps), self.m.id)
    }
    /// How much of the screen the status bar has for itself, in pixels.
    fn taken_above(&self) -> f32 {
        (self.ctx.over * self.scale).round()
    }
    /// All that is kept free for the bar, in pixels: exactly as deep as `reserve` has it, or a line of the desktop would show.
    /// `over`: so much larger on all sides but the one towards the windows.
    fn band_place(&self, st: &State, over: f32) -> Rect {
        let (all, above) = (self.whole_screen(), self.taken_above());
        let first = if self.edge == Edge::Top { above } else { 0.0 };
        let (whole, deep) = (self.edge.turn(all).0, self.strips(st)[0] as f32 - first);
        let r = self.edge.place(all, Seat { at: -over, len: whole + 2.0 * over, off: first - over, deep: deep + over });
        // An upright one begins below it too.
        if self.edge.upright() && over == 0.0 {
            rect(r.x, above, r.w, r.h - above)
        } else {
            r
        }
    }
    /// Is this point, in units of the interface, on the bar while that is one piece? There may be no island there.
    pub fn on_band(&self, st: &State, x: f32, y: f32) -> bool {
        self.whole(st) && self.band_place(st, 0.0).contains(x * self.scale, y * self.scale)
    }
    /// Live glass is blurred together with what lies around it, but only as far as there is glass in the same window. The
    /// islands would get brighter or darker whenever something opens above them, so a point of it lies there at all times.
    fn feel(&self, st: &State) -> Result<()> {
        let live = matches!(self.style.backdrop, Backdrop::Live) && self.side == Side::Here;
        if live {
            let free = self.ctx.free();
            let r = self.ctx.place(self.edge, Seat { at: self.edge.turn(free).0 / 2.0, off: layout::strip(st) + REACH - 2.0, ..Default::default() });
            self.feeler.SetOffset(Vector3 { X: (r.x * self.scale).round(), Y: (r.y * self.scale).round(), Z: 0.0 })?;
            if let (Err(_), Ok(b)) = (self.feeler.Brush(), self.gfx.compositor.CreateHostBackdropBrush()) {
                self.feeler.SetBrush(&b)?;
            }
        }
        self.feeler.SetIsVisible(live)
    }
    /// One strip of glass with everything on it, or a piece for each island.
    fn unite(&mut self, st: &State, motion: Motion, held: Option<Island>) -> Result<()> {
        let (whole, time) = (self.whole(st), motion.popover());
        if whole && self.band.is_none() {
            let size = self.whole_screen();
            let b = Glass::new(&self.gfx, size)?;
            b.style(&self.style, &self.band_colors(st))?;
            b.root.SetSize(Vector2 { X: size.0, Y: size.1 })?;
            self.bars.Children()?.InsertAtBottom(&b.root)?;
            self.band = Some(b);
        }
        if let Some(b) = &self.band {
            // Past the edges of the screen, so that its rim only shows towards the windows.
            b.move_to(Shape { rect: self.band_place(st, 4.0), radius: 0.0 }, None)?;
            // Not under the status bar, which may be glass as well.
            b.root.SetClip(&self.gfx.compositor.CreateInsetClipWithInsets(0.0, self.taken_above(), 0.0, 0.0)?)?;
            match (whole, b.visible()) {
                (true, false) => b.fade_in(time)?,
                (false, true) => b.fade_out(time)?,
                _ => {}
            }
        }
        // Islands that are leaving stay as they are.
        if self.side != Side::Gone {
            for (i, s) in &self.bar {
                // A panel, a message that reaches out of the strip and what hangs on the pointer have glass of their own.
                let flat = matches!(s.what, What::Island(_)) && self.edge.turn((s.rect.w, s.rect.h)).1 <= views::bar::ROW_H && held != Some(*i);
                s.glass.bare(whole && flat, time)?;
            }
        }
        Ok(())
    }

    /// Leave a thin line where the bar went, or take it away. The window stays with it.
    fn trace(&mut self, st: &State, motion: Motion) -> Result<()> {
        let (wanted, time) = (st.cfg.bar.line && !self.kept_off, motion.popover());
        if self.side == Side::Gone {
            if !wanted {
                self.hide_at = self.hide_at.or((!self.out).then(|| Instant::now() + time));
            } else if self.out {
                self.wake();
            } else {
                self.hide_at = None;
            }
        }
        if !wanted || self.side == Side::Here {
            return self.line.as_ref().map_or(Ok(()), |l| l.0.hide(time));
        }
        // The island that would turn amber is away, so the line does.
        let color = if st.alerts(self.m.id) { st.pal.warn } else { st.pal.accent.alpha(0.8) };
        if self.line.is_none() {
            let f = Frame::new(&self.gfx, self.whole_screen(), 0.0, color)?;
            self.bars.Children()?.InsertAtBottom(&f.visual)?;
            self.line = Some((f, color));
        }
        let Some((line, was)) = &mut self.line else { return Ok(()) };
        if std::mem::replace(was, color) != color {
            line.color(&self.gfx, color)?;
        }
        // Where the date comes out.
        const SIZE: (f32, f32) = (120.0, 3.0);
        let place = Seat { at: layout::alone(st, self.ctx, SIZE.0), len: SIZE.0, off: SIZE.1, deep: SIZE.1 };
        line.go(px(self.ctx.place(self.edge, place), self.scale), SIZE.1 * self.scale / 2.0, None, time)
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u64) -> Result<()> {
        let motion = self.pace(motion);
        let (sh, edge, here) = (self.gfx.shared.clone(), self.edge, self.m.id);
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == here);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, p)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        if !edge.upright() {
            // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
            let switches = grown.zip(panel.as_ref()).filter(|(_, p)| matches!(p.what, What::Quick(Quick::Tray | Quick::Main))).map(|((i, _), p)| (i, p.what.clone()));
            // It grows to say how loud an app is. That one stays under the pointer.
            let loud = (grown.is_none() && st.volume_of.is_some() && st.live(self.m.id) == Live::Volume).then_some((Island::Apps, What::Island(Island::Apps)));
            if let Some((i, what)) = switches.or(loud) {
                if let Some(x) = self.surface(Slot::Bar(i)).filter(|s| s.what == what).map(|s| s.rect.x) {
                    layout::hold(st, self.ctx, &mut places, i, x);
                }
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Status) {
                p.1 = self.ctx.slide(edge, p.1, layout::alone(st, self.ctx, edge.turn((p.1.w, p.1.h)).0));
            }
        }
        let held = shown.held.filter(|h| h.0 == self.m.id).map(|h| (h.1, h.2));
        if let Some((i, at)) = held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                let (len, all) = (edge.turn((p.1.w, p.1.h)).0, edge.turn(self.ctx.free()).0);
                p.1 = self.ctx.slide(edge, p.1, (at - len / 2.0).between(0.0, all - len));
            }
        }
        self.depth = layout::strip(st);
        if self.whole(st) {
            let (x, y) = edge.inward(-layout::sink(st));
            for (_, r) in places.iter_mut().filter(|p| edge.upright() || p.1.h <= views::bar::ROW_H) {
                *r = r.offset(x, y);
            }
        }
        // The point of a place that is closest to the edge.
        let grow = edge.anchor();
        let foot = |r: Rect| (r.x + r.w * grow.0, r.y + r.h * grow.1);
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        // One island that cannot be painted must not take the others with it: each one stays known, or it could never be
        // taken away again. The first thing that went wrong is told at the end.
        let mut failed = Ok(());
        let mut note = |r: Result<()>| {
            if failed.is_ok() {
                failed = r;
            }
        };
        let mut shut = false;
        let was: Vec<_> = self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| (b.0, b.1.rect)).collect();
        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    shut |= !matches!(s.what, What::Island(_)) && matches!(what, What::Island(_));
                    // What goes back keeps pace with what closes up next to it.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    let mut update = || -> Result<()> {
                        // It is raised in any case: when painting is tried again, it counts as open already.
                        let painted = s.update(&cx, &what, *r, dirty, spring);
                        if opens || held {
                            s.glass.lift((0.0, 0.0), motion.feedback())?;
                            // Panels lie above the other islands.
                            if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                                self.bars.Children()?.Remove(&c.visual)?;
                                self.bars.Children()?.InsertAtTop(&c.visual)?;
                            }
                        }
                        if *i == Island::Apps {
                            s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                        }
                        painted
                    };
                    note(update());
                    self.bar.push((*i, s));
                }
                None => {
                    // Over the edge, as when it comes alone, once the others have begun to make room.
                    let slides = *i == Island::Status && what == What::Island(*i);
                    let make = || -> Result<(Surface, Carrier)> {
                        let s = Surface::new(&cx, &self.style, size, &what, *r, grow)?;
                        let c = Carrier::new(&self.gfx, &s.glass)?;
                        self.bars.Children()?.InsertAtTop(&c.visual)?;
                        Ok((s, c))
                    };
                    let enter = |s: &Surface, c: &Carrier| -> Result<()> {
                        if first || slides || !self.side.shows(*i) {
                            c.stow()?;
                            s.glass.show()?;
                            if !first && self.side.shows(*i) {
                                c.enter(self.away(st, *r, 0.0, 0.5), motion.emerge(0.4), motion.content_out(), motion.content_out())?;
                            }
                            return Ok(());
                        }
                        s.glass.pop_in(px(*r, self.scale).center_point(), 0.6, motion.panel(), motion.popover())
                    };
                    match make() {
                        Ok((s, c)) => {
                            note(enter(&s, &c));
                            self.carriers.push((*i, c));
                            self.bar.push((*i, s));
                        }
                        Err(e) => note(Err(e)),
                    }
                }
            }
        }
        if shut {
            self.freshen();
        }
        for (i, s) in old {
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            let goes = || -> Result<()> {
                if s.what != What::Island(i) {
                    return s.glass.pop_out(0.6, motion.popover());
                }
                // Behind the others, which close the gap as fast as it closes up, but not behind the strip they lie on.
                if let Some(c) = &c {
                    let all = self.bars.Children()?;
                    all.Remove(&c.visual)?;
                    match &self.band {
                        Some(b) => all.InsertAbove(&c.visual, &b.root)?,
                        None => all.InsertAtBottom(&c.visual)?,
                    }
                }
                s.vanish(&cx, layout::vanishing(st, self.ctx, &was, &places, i))
            };
            note(goes());
            self.leaving.push((s, c));
        }

        note(self.unite(st, motion, held.map(|h| h.0)));
        note(self.trace(st, motion));
        note(self.feel(st));
        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };

        // What floats: at most one popover, one sheet, one folder, one menu, one tooltip, in this order, because each can hang on
        // those before it and on the bar, which have their places by now.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let at_bar = st.cfg.switcher.place == SwitcherAt::Bar && panel.as_ref().is_some_and(|p| p.what == What::Switcher);
        let start = panel.as_ref().filter(|p| p.what == What::Start).map(|_| grown.map_or(Slot::Pop, |(i, _)| Slot::Bar(i)));
        let folder = start.and(st.start_folder()).map(|f| Panel { what: What::StartFolder(f.id), monitor: self.m.id, from: Stem::default(), island: None });
        let sheet = floating(&panel, true).or_else(|| mine(&shown.stays));
        let middle = (0.5, 0.5);
        type Layer = fn(&mut Open) -> &mut Option<Surface>;
        let wanted: [(Layer, Option<Panel>, (f32, f32)); 5] = [
            (|o| &mut o.pop, floating(&panel, false), if start.is_some() && centred(st, &What::Start) { middle } else { grow }),
            (|o| &mut o.sheet, sheet, if at_bar { grow } else { middle }),
            (|o| &mut o.folder, folder, middle),
            // It opens to where one reads on.
            (|o| &mut o.menu, menu, (st.rtl as u8 as f32, 0.0)),
            (|o| &mut o.tip, tip, grow),
        ];
        for (layer, want, anchor) in wanted {
            // The folder of Start hangs on that, and comes out of its icon there. When it closes, only it still knows which it was.
            let id = |w: &What| if let What::StartFolder(id) = w { Some(*id) } else { None };
            let of = want.as_ref().and_then(|p| id(&p.what)).or_else(|| id(&layer(&mut self.open).as_ref()?.what));
            let (parent, icon) = match start.filter(|_| of.is_some()).and_then(|s| self.surface(s)) {
                Some(s) => (Some(s.rect), s.folder_icon(of.unwrap_or_default())),
                None => (None, None),
            };
            let want = want.map(|p| (parent.unwrap_or_else(|| self.whence(&p.from)), p)).map(|(from, p)| (place_of(st, &sh, cx.ctx, &p.what, from, apps), from, p));
            let home = |w: &What, r: Rect, from: Rect| icon.unwrap_or_else(|| cradle(w, r, from));
            let slot = layer(&mut self.open);
            match (slot.as_mut(), want) {
                (Some(s), Some((mut r, from, p))) => {
                    if matches!(p.what, What::Quick(Quick::Tray | Quick::Main)) && s.what == p.what {
                        // Its switches change the bar, and stay under the pointer all the same.
                        if edge.upright() {
                            r.y = s.rect.y.between(cx.ctx.over + 8.0, cx.ctx.h - r.h - 8.0);
                        } else {
                            r.x = s.rect.x;
                        }
                    }
                    if below(&s.what) != below(&p.what) {
                        let layer = |w| if below(w) { &self.rear } else { &self.panels };
                        note(layer(&s.what).Children().and_then(|c| c.Remove(&s.glass.root)));
                        note(layer(&p.what).Children().and_then(|c| c.InsertAtTop(&s.glass.root)));
                    }
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures. With the bar it goes as fast as that.
                    let along = s.what == p.what && (s.rect.w, s.rect.h) == (r.w, r.h);
                    let quick = !along && s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    let on = if quick { motion.hurry() } else { motion.panel() };
                    note(s.update(&cx, &p.what, r, dirty, on.filter(|_| !jump)));
                    s.home = home(&p.what, r, from);
                }
                (None, Some((r, from, p))) => {
                    if let Some(mut s) = recall(&mut self.leaving, &p.what) {
                        note(s.come_back(&cx, r, motion.panel()));
                        s.home = home(&p.what, r, from);
                        *slot = Some(s);
                        continue;
                    }
                    let make = || -> Result<Surface> {
                        let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                        if below(&p.what) { &self.rear } else { &self.panels }.Children()?.InsertAtTop(&s.glass.root)?;
                        Ok(s)
                    };
                    let mut s = match make() {
                        Ok(s) => s,
                        Err(e) => {
                            note(Err(e));
                            continue;
                        }
                    };
                    let at = |(x, y): (f32, f32)| (x * self.scale, y * self.scale);
                    note(match &p.what {
                        // Whoever goes through the windows has waited already, and is in a hurry.
                        What::Switcher => s.glass.pop_in(at(if at_bar { foot(r) } else { r.center_point() }), 0.94, motion.hurry(), motion.popover().mul_f32(0.4)),
                        w if in_the_middle(w) || centred(st, w) || matches!(w, What::StartFolder(_)) && icon.is_none() => s.glass.pop_in(at(r.center_point()), 0.86, motion.panel(), motion.popover()),
                        What::Tip(_) => s.glass.pop_in(at(near(r, from)), 0.8, motion.hurry(), motion.popover()),
                        w => {
                            s.round = icon.map(|_| views::start::FOLDER_RADIUS * views::corners(st));
                            s.unfold(&cx, home(w, r, from), if panel_owner(w).is_some() || icon.is_some() { motion.panel() } else { motion.hurry() })
                        }
                    });
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let Some(mut s) = slot.take() else { continue };
                    note(match (&s.what, icon) {
                        (What::StartFolder(_), Some(icon)) => {
                            (s.home, s.round) = (icon, Some(views::start::FOLDER_RADIUS * views::corners(st)));
                            s.fold(&cx)
                        }
                        // When Start itself is going away, the icon is no longer there.
                        (What::StartFolder(_), None) => s.glass.fade_out(motion.content_out()),
                        (w, _) if in_the_middle(w) || centred(st, w) => s.glass.pop_out(0.93, motion.popover()),
                        (What::Tip(_), _) => s.glass.pop_out(0.9, motion.popover().mul_f32(0.8)),
                        _ => s.fold(&cx),
                    });
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        note(self.edges(st, motion, dirty));
        note(self.haul(st, motion, shown.cargo.as_ref(), shown.aim, dirty));
        if self.open.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        failed
    }

    /// What stands at the edges of the screen by itself: a message away from the bar, what an upright bar tells next to it, and
    /// the status bar.
    fn edges(&mut self, st: &State, motion: Motion, dirty: u64) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let size_of = |w: &What| views::size(st, &sh, self.ctx, w);
        let toast = st.apart.filter(|a| a.0 == self.m.id && st.message().is_some()).map(|(_, at)| {
            let r = layout::message(st, self.ctx, at, size_of(&What::Toast), self.side == Side::Here);
            (What::Toast, r, layout::whence(at, r))
        });
        let beside = st.beside(self.m.id).filter(|_| self.side.shows(Island::Status)).and_then(|_| {
            // Not on top of what somebody has opened there.
            let (from, taken) = (self.sign(st).unwrap_or_else(|| self.anchor(st)), self.open.pop.as_ref().map(|s| s.rect));
            let r = layout::beside(st, self.ctx, from, size_of(&What::Beside), taken)?;
            Some((What::Beside, r, cradle(&What::Beside, r, from)))
        });
        let line = views::top::place(st, self.ctx.w);
        let top = (self.ctx.over > 0.0).then_some((What::Top, line, line.offset(0.0, -line.h)));
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let (size, mut done) = ((self.m.w as f32, self.m.h as f32), Ok(()));
        for (slot, want, on) in [(&mut self.open.toast, toast, &self.panels), (&mut self.open.beside, beside, &self.panels), (&mut self.open.top, top, &self.bars)] {
            match (slot.as_mut(), want) {
                (Some(s), Some((what, r, home))) => {
                    done = done.and(s.update(&cx, &what, r, dirty, motion.panel()));
                    s.home = home;
                }
                (None, Some((what, r, home))) => {
                    if let Some(mut s) = recall(&mut self.leaving, &what) {
                        done = done.and(s.come_back(&cx, r, motion.panel()));
                        s.home = home;
                        *slot = Some(s);
                        continue;
                    }
                    let make = || -> Result<Surface> {
                        let mut s = Surface::new(&cx, if what == What::Top { &self.top_style } else { &self.style }, size, &what, r, (0.5, 0.0))?;
                        on.Children()?.InsertAtTop(&s.glass.root)?;
                        s.unfold(&cx, home, motion.panel())?;
                        Ok(s)
                    };
                    match make() {
                        Ok(s) => *slot = Some(s),
                        Err(e) => done = done.and(Err(e)),
                    }
                }
                (Some(_), None) => {
                    if let Some(s) = slot.take() {
                        done = done.and(s.fold(&cx));
                        self.leaving.push((s, None));
                    }
                }
                (None, None) => {}
            }
        }
        done
    }

    /// The window of the settings is on the pointer: it goes along at once.
    pub fn follow_sheet(&mut self, st: &State, motion: Motion) -> Result<()> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let Some(s) = self.open.sheet.as_mut().filter(|s| moves(&s.what)) else { return Ok(()) };
        let (what, r) = (s.what.clone(), layout::window(st, self.ctx, (s.rect.w, s.rect.h), st.window));
        s.update(&cx, &what, r, 0, None)
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn carried(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.seen().0 == self.m.id) || self.carried(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, aim: Option<(isize, Rect)>, dirty: u64) -> Result<()> {
        if cargo.is_none() && self.open.cargo.is_none() && aim.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.carried(c)?)));
        match (self.open.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                let shown = s.glass.show();
                self.open.cargo = Some(s);
                shown?;
            }
            (Some(_), None) => {
                if let Some(s) = self.open.cargo.take() {
                    let gone = s.glass.pop_out(0.96, motion.popover());
                    self.leaving.push((s, None));
                    self.thumbs.clear();
                    self.thumbs_for.clear();
                    gone?;
                }
            }
            (None, None) => {}
        }
        if self.open.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * views::corners(st) * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).map(|l| l.seen()).or(aim);
        let to = to.filter(|t| t.0 == self.m.id).map(|t| t.1.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.hurry(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self) -> Option<Rect> {
        let s = self.seat(self.open.pop.as_ref()?.rect);
        let r = self.ctx.place(self.edge, Seat { off: 0.0, deep: s.far(), ..s });
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// All that is in sight, what lies on top last.
    pub fn surfaces(&self) -> impl Iterator<Item = &Surface> {
        let o = &self.open;
        o.sheet.iter().chain(self.bar.iter().map(|b| &b.1)).chain([&o.top, &o.beside, &o.pop, &o.folder, &o.toast, &o.menu].into_iter().flatten())
    }
    /// After the screen was off: nothing may be left halfway.
    pub fn settle(&self) {
        for s in self.bar.iter().map(|b| &b.1).chain(self.open.all()) {
            let _ = s.glass.settle();
            let _ = s.page.settle(self.scale);
        }
        for (_, c) in &self.carriers {
            let _ = c.settle();
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand. They
    /// cannot travel with it: they go when it sets out, and come when it is there.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        let now = Instant::now();
        let there = self.open.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.open.sheet.as_ref().is_some_and(|s| !below(&s.what)) { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    // The windows of another app, whose panel this was a moment ago.
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let (k, o) = (self.scale, &self.open);
        [&o.sheet, &o.pop, &o.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// How thick the part of a hidden bar is that waits for the pointer.
    fn strip(&self) -> i32 {
        (2.0 * self.scale).round().max(2.0) as i32
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let patch = |r: Rect, round: f32| {
            let r = px(r, k);
            (r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (round * k) as i32)
        };
        let mut v: Vec<Patch> = vec![];
        if self.covers {
            v.push((0, 0, self.m.w, self.m.h, 0));
        }
        let here = Monitor { x: 0, y: 0, ..self.m.clone() };
        let thread = |edge: Edge, free: i32| {
            let (r, spared) = (strip_rect(&here, edge, self.strip()), self.spared(edge));
            match edge {
                Edge::Right => (r.left, r.top + spared, r.right, r.bottom, 0),
                _ => (r.left + free, r.top, r.right - spared.max(free), r.bottom, 0),
            }
        };
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back. Whoever has another program for the taskbar expects nothing up there: a big
            // window keeps the corners, with its tabs and its buttons.
            v.push(thread(self.edge, if st.other.is_some() && self.edge == Edge::Top { self.m.w / 3 } else { 0 }));
        }
        if self.ctx.top && !self.crown && !self.kept_off {
            // And one the status bar.
            v.push(thread(Edge::Top, 0));
        }
        if self.whole(st) {
            let r = self.band_place(st, 0.0);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        let out = || self.bar.iter().filter(|b| self.side.shows(b.0));
        v.extend(out().filter_map(|(i, s)| Some(patch(self.to_the_edge(st, *i, row(st, s)?), 0.0))));
        let o = &self.open;
        let open = [&o.pop, &o.sheet, &o.folder, &o.menu, &o.toast, &o.beside, &o.top].into_iter().flatten();
        v.extend(out().map(|b| &b.1).chain(open).map(|s| patch(s.rect, views::radius(st, &s.what, (s.rect.w, s.rect.h)))));
        self.clicks = (v != self.region).then_some(v);
    }
    /// Clicks count where glass is now. This follows the picture, which does not wait for it: windows take their time with it.
    pub fn follow(&mut self) -> bool {
        let Some(v) = self.clicks.take() else { return false };
        let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
        if bounds != self.input_bounds {
            win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
            self.input_bounds = bounds;
        }
        win::region(self.input, (bounds.0, bounds.1), &v);
        self.region = v;
        true
    }
    pub fn behind(&self) -> bool {
        self.clicks.is_some()
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The first and the last one
    /// have all of their corner.
    fn to_the_edge(&self, st: &State, _: Island, r: Rect) -> Rect {
        let (s, whole, margin) = (self.seat(r), self.edge.turn(self.ctx.free()).0, st.cfg.bar.distance + 1.0);
        let from = if s.at < margin { 0.0 } else { s.at };
        let to = if s.end() > whole - margin { whole } else { s.end() };
        self.ctx.place(self.edge, Seat { at: from, len: to - from, off: 0.0, deep: s.off + s.deep / 2.0 })
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for slot in [Slot::Pop, Slot::Sheet, Slot::Folder, Slot::Menu, Slot::Toast, Slot::Beside, Slot::Top] {
            if self.open.get_mut(slot).is_some_and(|s| std::mem::take(&mut s.swapped)) {
                out.push(slot);
            }
        }
        for s in [&mut self.open.tip, &mut self.open.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    /// Once the window is gone nobody sees how anything gets to its place. It is there at once, also for when the bar comes back.
    fn pace(&self, motion: Motion) -> Motion {
        Motion { reduced: motion.reduced || self.out, ..motion }
    }
    /// Something painted here is on its way.
    pub fn under_way(&self) -> bool {
        !self.out && self.surfaces().any(|s| s.page.under_way())
    }
    /// The next picture of it.
    pub fn step(&mut self, st: &State, motion: Motion) -> Result<()> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        self.bar.iter_mut().map(|b| &mut b.1).chain(self.open.all_mut()).try_for_each(|s| s.step(&cx))
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
            s => self.open.get(s),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion: self.pace(motion), ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let surface = match s {
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
            s => self.open.get_mut(s),
        }?;
        Some(f(&cx, surface))
    }
    /// Where a tray icon goes that is let go at this point. `pinned`: it was taken from the bar.
    pub fn tray_drop(&self, st: &State, (x, y): (f32, f32), key: &str, pinned: bool) -> TrayDrop {
        // Open panels are not the bar, even where they lie on it.
        let o = &self.open;
        let panels = [&o.menu, &o.folder, &o.pop].into_iter().flatten().chain(self.bar.iter().map(|b| &b.1).filter(|s| !matches!(s.what, What::Island(_))));
        if let Some(s) = panels.into_iter().find(|s| s.rect.contains(x, y)) {
            let over = s.page.out.spots.iter().find(|p| p.drag.is_some() && p.r.inset(-2.0, -2.0).offset(s.rect.x, s.rect.y).contains(x, y));
            return over.and_then(|p| p.drag.clone()).map_or(TrayDrop::Keep, TrayDrop::Among);
        }
        let islands = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| b.1.rect);
        let Some(all) = islands.reduce(|a, r| rect(a.x.min(r.x), a.y.min(r.y), a.right().max(r.right()) - a.x.min(r.x), a.bottom().max(r.bottom()) - a.y.min(r.y))) else { return TrayDrop::Keep };
        if !all.inset(-12.0, -12.0).contains(x, y) {
            return if pinned { TrayDrop::Out } else { TrayDrop::Keep };
        }
        let others: Vec<&String> = st.cfg.bar.tray_pins.iter().filter(|k| *k != key && st.tray.iter().any(|t| t.available() && t.pin_key == **k)).collect();
        // Without pins there is no place of their own yet, so the whole bar takes it.
        if others.is_empty() {
            return if pinned { TrayDrop::Keep } else { TrayDrop::Pin(None) };
        }
        let Some(tray) = self.surface(Slot::Bar(Island::Tray)).filter(|s| s.rect.inset(-14.0, -14.0).contains(x, y)) else { return TrayDrop::Keep };
        // The gap for the one on the pointer does not count.
        let along = |p: (f32, f32)| self.edge.turn(p).0 * if layout::mirrored(st) { -1.0 } else { 1.0 };
        let centres = tray.page.out.spots.iter().filter_map(|p| Some((p.drag.as_ref()?, along(p.r.offset(tray.rect.x, tray.rect.y).center_point())))).filter(|p| p.0 != key);
        TrayDrop::Pin(centres.filter(|p| p.1 > along((x, y))).map(|p| p.0.clone()).next())
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let rear = self.open.sheet.as_ref().is_some_and(|s| below(&s.what));
        let mut slots = vec![Slot::Menu, Slot::Toast, Slot::Folder];
        slots.extend((!rear).then_some(Slot::Sheet));
        slots.extend([Slot::Pop, Slot::Beside]);
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.push(Slot::Top);
        slots.extend(rear.then_some(Slot::Sheet));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let (Slot::Bar(i), r) = (s, row(st, f)?) else { return None };
                if !self.to_the_edge(st, i, r).contains(x, y) {
                    return None;
                }
                // Out in the corner it is the button next to it that is meant.
                let (s, at) = (self.seat(r), self.seat(rect(x, y, 0.0, 0.0)).at);
                let inside = s.deep / 2.0;
                let at = if (s.at..s.end()).contains(&at) { at } else { at.between(s.at + inside, s.end() - inside) };
                let p = self.ctx.place(self.edge, Seat { at, off: s.off + inside, ..Default::default() });
                Some((p.x - f.rect.x, p.y - f.rect.y))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            // All there is on the status bar is one line, so the edge of the screen belongs to what is below it.
            let ly = if s == Slot::Top { f.rect.h / 2.0 } else { ly };
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    /// Whether a list can be dragged by its edge there, and how far down the mark that is.
    pub fn edge(&self, s: Slot, x: f32, y: f32) -> Option<f32> {
        let f = self.surface(s)?;
        f.page.edge(x - f.rect.x, y - f.rect.y)
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }
    /// What opens from there hangs on that button, or without one on the whole surface.
    pub fn stem(&self, s: Slot, p: Option<Place>) -> Stem {
        let Some(f) = self.surface(s) else { return Stem::default() };
        let whole = (WHOLE, rect(0.0, 0.0, f.rect.w, f.rect.h));
        let (name, r) = p.and_then(|p| Some((f.page.spot(p)?.name(), f.page.place(p)?))).unwrap_or(whole);
        Stem { at: r.offset(f.rect.x, f.rect.y), on: Some(Part { slot: s, name, r, corner: (f.rect.x, f.rect.y) }) }
    }
    /// Where that is by now.
    fn whence(&self, s: &Stem) -> Rect {
        s.now(|slot| {
            let f = self.surface(slot)?;
            Some((f.rect, f.page.order().into_iter().filter_map(|p| Some((f.page.spot(p)?.name(), f.page.place(p)?))).collect()))
        })
    }

    /// The island of the date, or its place at the edge while it is not on the bar.
    pub fn anchor(&self, st: &State) -> Rect {
        let nothing = Seat { at: layout::alone(st, self.ctx, 0.0), off: st.cfg.bar.distance, ..Default::default() };
        self.island(Island::Status).unwrap_or_else(|| self.ctx.place(self.edge, nothing))
    }

    /// The sign of what goes on, on an upright bar. All of that is told next to it, so that the pointer gets from there to the
    /// buttons.
    fn sign(&self, st: &State) -> Option<Rect> {
        let f = self.surface(Slot::Bar(Island::Status)).filter(|_| st.rests() != Live::Idle)?;
        Some(f.page.place(SIGN)?.offset(f.rect.x, f.rect.y))
    }

    /// Is this point within the row of the apps, or between that and the edge of the screen?
    pub fn on_row(&self, st: &State, x: f32, y: f32) -> bool {
        let row = self.surface(Slot::Bar(Island::Apps)).and_then(|s| row(st, s));
        row.is_some_and(|r| self.seat(rect(x, y, 0.0, 0.0)).off <= self.seat(r).far())
    }
    /// The pointer is over the apps, there on the screen in units of the interface, or no longer.
    pub fn magnify(&self, at: Option<(f32, f32)>, motion: Motion) {
        if let Some(at) = at {
            self.lens_to(at);
        }
        let _ = self.lens.strength(at.is_some() as u8 as f32, motion.popover());
    }
    pub fn lens_to(&self, (x, y): (f32, f32)) {
        let r = self.island(Island::Apps).unwrap_or_default();
        let _ = self.lens.follow(self.edge.turn((x - r.x, y - r.y)).0 * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for s in self.bar.iter().map(|b| &b.1).chain(&self.open.beside) {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave()) || self.open.beside.as_ref().is_some_and(|s| s.page.has_wave())
    }

    /// Where an island goes to be over the edge of the screen, `pull` pixels to the side.
    fn away(&self, st: &State, r: Rect, pull: f32, scale: f32) -> Away {
        // Below the status bar it has that much further to go.
        let above = if self.edge == Edge::Top { self.ctx.over } else { 0.0 };
        let far = if self.edge.upright() { r.w.max(views::bar::ROW_H) + 22.0 } else { 68.0 } + st.cfg.bar.distance + above;
        let ((x, y), (dx, dy)) = (self.edge.inward(-far * self.scale), self.edge.turn((pull, 0.0)));
        Away { x: x + dx, y: y + dy, scale }
    }
    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way. One that has nothing left to
    /// show stays where it is: it is about to go for good, see `refresh`.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let x = from.unwrap_or(self.edge.turn(self.ctx.free()).0 / 2.0);
        // The date alone comes out from below itself.
        let far = |s: Seat| if self.alone { 0.0 } else { (s.at - x).max(x - s.end()).max(0.0) };
        let over = |i: Island, s: &Surface| s.what == What::Island(i) && layout::over(st, &self.gfx.shared, self.ctx, i);
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).filter(|l| !over(l.0, l.1)).collect();
        let (first, last) = list.iter().map(|l| far(self.seat(l.1.rect))).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let place = self.seat(s.rect);
            let f = far(place);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - place.middle()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let near = (1.0 - f / 600.0).max(0.0);
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - place.at, after);
                }
                // What is close grows from less, so the place of the pointer stands out.
                c.enter(self.away(st, s.rect, pull, 0.66 - 0.36 * near), motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(self.away(st, s.rect, pull * 0.6, 0.72), motion.sink(), after, motion.sinking())
            };
        }
        longest + motion.sinking()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Status) {
            let alone = side == Side::News;
            self.unseen |= !was.shows(Island::Status) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                self.lift_up(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        self.out = false;
        win::visible(self.show, true);
        self.lift_up(self.show);
        self.lift_up(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    /// Returns whether that is news.
    pub fn keep_off(&mut self, st: &State, on: bool) -> bool {
        let news = std::mem::replace(&mut self.kept_off, on) != on;
        if news {
            self.mask(st);
        }
        news
    }
    /// Whether the status bar is in sight, as long as this screen has one.
    pub fn crowned(&self) -> bool {
        self.crown
    }
    /// Show the status bar, or hide it. `false` when that changes nothing.
    pub fn crown(&mut self, st: &State, on: bool) -> bool {
        let (top, over) = (st.top_on(self.m.id), if on { st.cfg.status.height } else { 0.0 });
        let new = (top, over) != (self.ctx.top, self.ctx.over);
        (self.crown, self.ctx.top, self.ctx.over) = (on, top, over);
        if new {
            self.mask(st);
        }
        new
    }
    /// Take the clicks of the whole screen, or only those on what is there. At once, and not with the next picture: what
    /// lies below must never be out of reach for longer than there is something to close.
    pub fn cover(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.covers, on) != on {
            if on {
                self.lift_up(self.input);
            }
            self.mask(st);
        }
    }
    /// How many pixels at the end of an edge are left to the buttons of a window.
    fn spared(&self, edge: Edge) -> i32 {
        match edge {
            Edge::Top | Edge::Right if self.spared => buttons(edge, self.m.scale, self.m.w.min(self.m.h)),
            _ => 0,
        }
    }
    /// Where a bar that hides, and a status bar that does, would lie over the buttons of a window in the upper right corner.
    pub fn corners(&self, st: &State) -> impl Iterator<Item = (i32, i32, i32, i32)> + '_ {
        let hides = [(st.hide_on(self.m.id) != Hide::Never).then_some(self.edge), (self.ctx.top && st.cfg.status.hide != Hide::Never).then_some(Edge::Top)];
        let (m, right) = (&self.m, self.m.x + self.m.w);
        hides.into_iter().flatten().filter_map(move |edge| {
            let long = buttons(edge, m.scale, m.w.min(m.h));
            match edge {
                Edge::Right => Some((right - self.strip(), m.y, right, m.y + long)),
                Edge::Top => Some((right - long, m.y, right, m.y + self.strip())),
                _ => None,
            }
        })
    }
    /// Leave that corner to the window there, so its buttons can be pointed at and clicked.
    pub fn spare(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.spared, on) != on {
            self.mask(st);
        }
    }
    /// Is this point of the desktop in a corner of that edge that was left?
    fn left_out(&self, edge: Edge, (x, y): (i32, i32)) -> bool {
        let long = self.spared(edge);
        long > 0 && if edge == Edge::Right { y < self.m.y + long } else { x >= self.m.x + self.m.w - long }
    }
    /// The same for the bar. One that is out has all of its edge.
    pub fn spares(&self, at: (i32, i32)) -> bool {
        self.side != Side::Here && self.left_out(self.edge, at)
    }
    /// And for the status bar.
    pub fn spares_top(&self, at: (i32, i32)) -> bool {
        !self.crown && self.left_out(Edge::Top, at)
    }
    /// The pointer touches the edge where the bar is hidden: answer at once. `at`: where along the edge.
    pub fn touched(&mut self, motion: Motion, at: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        // With a line there the window is up anyway, and stays.
        if self.side == Side::Gone && (self.out || self.hide_at.is_some()) {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let r = self.ctx.place(self.edge, Seat { at, ..Default::default() });
        let _ = self.touch.at(r.x * self.scale, if self.edge == Edge::Top { 0.0 } else { r.y * self.scale }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let by = if up && !motion.reduced { (3.0 * self.scale).round() } else { 0.0 };
        let _ = s.glass.lift(self.edge.inward(by), motion.feedback());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Rc<Bitmap>, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer to where the date tells about it. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        let (time, k) = (motion.flight(), self.scale);
        if st.live(self.m.id) != Live::Shot || time.is_zero() || !self.side.shows(Island::Status) {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let told = if self.edge.upright() { self.surface(Slot::Beside) } else { self.surface(Slot::Bar(Island::Status)).filter(|s| matches!(s.what, What::Island(_))) }?.rect;
        let place = views::bar::shot_place(st)?;
        let to = px(if st.rtl { place.mirror(told.w) } else { place }.offset(told.x, told.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).between(12.0 * k, all as f32 - size - 12.0 * k);
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * views::corners(st) * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        let told = self.open.beside.as_ref().filter(|_| i == Island::Status);
        if let Some(s) = told.or(self.surface(Slot::Bar(i))).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.feedback()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    fn span(&mut self, deep: i32) {
        if deep != self.extent {
            self.extent = deep;
            let r = strip_rect(&self.m, self.edge, deep);
            win::place(self.show, r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
    }
    /// Cover no more of the screen than what is drawn needs. Whoever lets you pick a window, like the Snipping Tool,
    /// takes the topmost one under the pointer, and would find nothing but ours. Returns when to look again.
    fn fit(&mut self, now: Instant) -> Option<Instant> {
        let o = &self.open;
        // The status bar has the edge along the top for itself, unless the bar is there too.
        let top = self.edge == Edge::Top;
        let open = [&o.pop, &o.sheet, &o.folder, &o.menu, &o.tip, &o.toast, &o.beside, &o.cargo].into_iter().any(|s| s.is_some())
            || o.top.is_some() && !top
            || self.bar.iter().any(|b| !matches!(b.1.what, What::Island(_)))
            || !self.leaving.is_empty()
            || !self.fading_drags.is_empty()
            || self.shot_flight.is_some()
            || self.held.is_some()
            || self.target.iter().flatten().any(|f| f.at().is_some());
        let furthest = self.bar.iter().map(|b| self.seat(b.1.rect).far()).fold(self.depth, f32::max) + if top { self.ctx.over } else { 0.0 };
        let rest = (!open).then(|| ((furthest + REACH) * self.scale).ceil() as i32);
        let full = if self.edge.upright() { self.m.w } else { self.m.h };
        let left = self.bar.iter().map(|b| &b.1).chain(&o.top).map(|s| s.glass.left(now)).max().unwrap_or_default();
        let h = |still| smooth_core::layout::show_height(self.extent, rest, full, still);
        let (to, then) = (h(left.is_zero()), h(true));
        self.span(to);
        (to != then).then(|| now + left)
    }

    /// What was open is gone, but the blur of the islands may still be the one from before.
    fn freshen(&self) {
        if matches!(self.style.backdrop, Backdrop::Live) {
            for (_, s) in &self.bar {
                let _ = s.glass.freshen();
            }
        }
    }
    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, st: &State, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain(self.open.all_mut()).chain(self.leaving.iter_mut().map(|l| &mut l.0)) {
            soon(s.tick(now, &self.shelf));
        }
        soon(self.band.as_ref().and_then(|b| b.tick(now).ok().flatten()));
        let mut gone = false;
        // A surface on its way out lives until its glass is hidden.
        for (s, c) in self.leaving.extract_if(.., |l| !l.0.glass.leaving()) {
            // Tips come and go all the time, and are too small for it.
            gone |= !matches!(s.what, What::Tip(_));
            // Wherever it hangs.
            let v: Result<Visual> = c.as_ref().map_or_else(|| s.glass.root.cast(), |c| c.visual.cast());
            let _ = v.and_then(|v| v.Parent()?.Children()?.Remove(&v));
            s.end(&self.shelf);
        }
        if gone {
            self.freshen();
        }
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * views::corners(st) * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) && !self.leaving.is_empty() {
            // The status bar is still on its way.
            self.hide_at = Some(now + Duration::from_millis(40));
        }
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            self.out = true;
            win::visible(self.show, false);
            let _ = self.step(st, self.pace(Motion::default()));
        }
        soon(self.hide_at);
        soon(self.fit(now));
        next
    }
    pub fn raise(&self) {
        if !self.out {
            self.lift_up(self.show);
        }
        if self.side != Side::Gone || !self.kept_off {
            self.lift_up(self.input);
        }
    }
    fn lift_up(&self, h: isize) {
        if self.guest != 0 && smooth_platform::wins::exists(self.guest) {
            win::below(h, self.guest);
        } else {
            win::raise(h);
        }
    }
    /// Stay below this window, or go on top again (0).
    pub fn make_way(&mut self, guest: isize) {
        if std::mem::replace(&mut self.guest, guest) != guest {
            self.raise();
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.forget_strip();
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

/// A place on a screen as pixels of the desktop, the short numbers Windows wants for it.
fn pixels(r: Rect, scale: f32, (x, y): (i32, i32)) -> Option<[i16; 4]> {
    let at = |from: i32, v: f32| i16::try_from(from + (v * scale).round() as i32).ok();
    Some([at(x, r.x)?, at(y, r.y)?, at(x, r.right())?, at(y, r.bottom())?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::release::Which;
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    /// Numbers that are never the same twice in a row, and always the same from one run to the next.
    fn numbers() -> impl FnMut(f32, f32) -> f32 {
        let mut n = 0x9e37_79b9_7f4a_7c15u64;
        move |lo, hi| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            lo + (hi - lo) * (n >> 40) as f32 / (1u64 << 24) as f32
        }
    }
    #[test]
    fn whatever_floats_opens_out_of_itself() {
        // Of a place and a width that do not go into so many digits together, the right end lies a hair before the left one.
        let menu = What::Menu(Menu::Bar);
        cradle(&menu, rect(326.231, 400.0, 214.7, 300.0), rect(326.231, 700.0, 0.0, 0.0));
        let mut n = numbers();
        for _ in 0..200_000 {
            let r = rect(n(-50.0, 4000.0), n(-50.0, 2200.0), n(0.0, 900.0), n(0.0, 900.0));
            let from = if n(0.0, 1.0) < 0.1 { Rect::default() } else { rect(n(-50.0, 4000.0), n(-50.0, 2200.0), n(0.0, 400.0), n(0.0, 80.0)) };
            for w in [&menu, &What::Start, &What::Tip(String::new())] {
                let c = cradle(w, r, from);
                assert!(c.x >= r.x - 0.01 && c.right() <= r.right() + 0.01 && c.y >= r.y - 0.01 && c.bottom() <= r.bottom() + 0.01, "{c:?} of {r:?} for {from:?}");
            }
        }
    }
    /// A bar with an island for everything.
    fn bar() -> State {
        let mut st = State::new(Default::default(), Default::default());
        st.cfg.bar.order = Island::ALL.to_vec();
        st
    }
    fn open(what: What, island: Option<Island>) -> Panel {
        Panel { what, monitor: 0, from: rect(50.0, 0.0, 9.0, 9.0).into(), island }
    }
    const HERE: Stem = Stem { at: Rect { x: 700.0, y: 0.0, w: 40.0, h: 40.0 }, on: None };

    #[test]
    fn a_panel_opens_where_it_was_asked_for() {
        let mut st = bar();
        let from_pill = [
            What::Home,
            What::Clips,
            What::Code,
            What::Update(Which::Own),
            What::Desk,
            What::Tiles,
            What::Memos,
            What::Downloads,
            What::Mail,
            What::Phone,
            What::Discord(Pane::Call),
            What::Quick(Quick::Main),
        ];
        for &island in Island::ALL {
            for what in from_pill.iter().chain([&What::Weather, &What::Widget(island)]) {
                let at = stand(&st, what, Some((Slot::Bar(island), HERE)), None, |_| true);
                // The apps are not covered, the panel stands above what was pressed there.
                assert_eq!(at, ((island != Island::Apps).then_some(island), Some(HERE)), "{what:?} from {island:?}");
            }
        }
        // Start has the apps at its foot.
        assert_eq!(stand(&st, &What::Start, Some((Slot::Bar(Island::Apps), HERE)), None, |_| true), (Some(Island::Apps), Some(HERE)));
        // Chosen from a menu, it comes to where that was called.
        assert_eq!(stand(&st, &What::Memos, Some((Slot::Menu, HERE)), None, |_| true), (None, Some(HERE)));
        st.cfg.bar.floating_panels = true;
        for &island in Island::ALL {
            assert_eq!(stand(&st, &What::Home, Some((Slot::Bar(island), HERE)), None, |_| true), (None, Some(HERE)));
        }
        assert_eq!(stand(&st, &What::Start, Some((Slot::Bar(Island::Apps), HERE)), None, |_| true), (None, Some(HERE)));
    }
    #[test]
    fn what_floats_opens_next_to_its_button() {
        let (app, r) = (rect(600.0, 1030.0, 40.0, 40.0), rect(480.0, 800.0, 280.0, 220.0));
        let windows = What::Windows("Player".into());
        assert_eq!(cradle(&windows, r, app), rect(598.0, 990.0, 44.0, 30.0));
        // Pushed aside by the edge of the screen it stays on its panel, and the bar can be at the top.
        assert_eq!(cradle(&windows, r, rect(2.0, 1030.0, 40.0, 40.0)).x, r.x);
        assert_eq!(cradle(&windows, r, rect(600.0, 10.0, 40.0, 40.0)).y, r.y);
        assert_eq!(cradle(&What::Menu(Menu::Bar), r, rect(600.0, 1030.0, 0.0, 0.0)), rect(480.0, 990.0, 280.0, 30.0));
        assert_eq!(cradle(&windows, r, Rect::default()).cx(), r.cx());
    }
    /// The button `name` at `r` on an island that lies at `x`, `y`.
    fn hung(name: u64, r: Rect, x: f32, y: f32) -> Stem {
        Stem { at: r.offset(x, y), on: Some(Part { slot: Slot::Bar(Island::Apps), name, r, corner: (x, y) }) }
    }
    #[test]
    fn whatever_is_open_goes_along_with_its_button() {
        let slots = |n: u64| (0..n).map(|i| (i, rect(5.0 + 42.0 * i as f32, 4.0, 38.0, 34.0))).collect::<Vec<_>>();
        let s = hung(3, slots(6)[3].1, 300.0, 1000.0);
        // The bar moves over.
        assert_eq!(s.now(|_| Some((rect(420.0, 1000.0, 262.0, 42.0), slots(6)))), rect(551.0, 1004.0, 38.0, 34.0));
        // One app less before it.
        let less: Vec<_> = slots(6).into_iter().filter(|x| x.0 != 1).enumerate().map(|(k, x)| (x.0, slots(6)[k].1)).collect();
        assert_eq!(s.now(|_| Some((rect(321.0, 1000.0, 220.0, 42.0), less))), rect(410.0, 1004.0, 38.0, 34.0));
        // Where a menu was called, seen from the button.
        let menu = s.point(440.0, 1030.0);
        assert_eq!(menu.now(|_| Some((rect(420.0, 1000.0, 262.0, 42.0), slots(6)))), rect(560.0, 1030.0, 0.0, 0.0));
        // Two with the same name: it is the one that was nearer.
        let twins = vec![(3, rect(5.0, 4.0, 38.0, 34.0)), (3, rect(140.0, 4.0, 38.0, 34.0))];
        assert_eq!(s.now(|_| Some((rect(300.0, 1000.0, 262.0, 42.0), twins))).x, 440.0);
        // Nothing of ours is there, or it is gone together with its island.
        assert_eq!((HERE.now(|_| panic!()), s.now(|_| None)), (HERE.at, s.at));
    }
    #[test]
    fn an_island_that_says_something_else_is_still_the_same() {
        // The date has grown for a notification, and has another name for it.
        let s = hung(7, rect(0.0, 0.0, 200.0, 50.0), 500.0, 1000.0);
        let grown = rect(430.0, 988.0, 340.0, 62.0);
        assert_eq!(s.now(|_| Some((grown, vec![(8, rect(0.0, 0.0, 340.0, 62.0))]))), grown);
        assert_eq!(s.now(|_| Some((grown, vec![]))), grown);
    }
    #[test]
    fn from_one_panel_to_the_next() {
        let sh = Gfx::fonts().unwrap();
        let mut st = bar();
        st.cfg.bar.order = vec![Island::Disk, Island::Apps, Island::Mail, Island::Ai, Island::Phone, Island::Cpu, Island::Status];
        let mut ctx = Ctx { apps: 0, monitor: 0, w: 2226.0, h: 1250.0, ..Default::default() };
        let of = |v: &[(Island, Rect)], i: Island| v.iter().find(|p| p.0 == i).unwrap().1;
        let rest = layout::islands(&st, &sh, &mut ctx, None);
        let mut far = 0.0_f32;
        for open in [Island::Disk, Island::Mail, Island::Phone, Island::Status] {
            let moved = layout::islands(&st, &sh, &mut ctx, Some((open, (900.0, 600.0))));
            for next in [Island::Ai, Island::Cpu] {
                let (was, now) = (of(&moved, next), of(&rest, next));
                far = far.max((was.cx() - now.cx()).abs());
                let whole = |r: Rect| rect(0.0, 0.0, r.w, r.h);
                let s = Stem { at: was, on: Some(Part { slot: Slot::Bar(next), name: 1, r: whole(was), corner: (was.x, was.y) }) };
                let r = layout::above(&st, ctx, s.now(|_| Some((now, vec![(1, whole(now))]))), (360.0, 300.0), 10.0);
                assert!((r.cx() - now.cx()).abs() < 0.01, "{next:?} after {open:?}: {r:?} belongs above {now:?}");
            }
        }
        assert!(far > 100.0, "a panel moves the others by {far}");
    }
    #[test]
    fn a_menu_opens_where_the_click_was() {
        let bar = rect(100.0, 500.0, 400.0, 40.0);
        let part = Part { slot: Slot::Top, name: WHOLE, r: rect(0.0, 0.0, 400.0, 40.0), corner: (100.0, 500.0) };
        let s = Stem { at: bar, on: Some(part) }.point(120.0, 510.0);
        let button = (7, rect(300.0, 0.0, 40.0, 40.0));
        assert_eq!(s.now(|_| Some((bar, vec![button]))), rect(120.0, 510.0, 0.0, 0.0), "not at the next button");
        assert_eq!(s.now(|_| Some((bar.offset(50.0, 0.0), vec![button]))), rect(170.0, 510.0, 0.0, 0.0), "it goes along");
    }
    #[test]
    fn one_panel_makes_room_for_the_next() {
        let st = bar();
        for slot in [Slot::Pop, Slot::Menu] {
            let next = |p: &Panel| stand(&st, &What::Memos, Some((slot, HERE)), Some(p), |_| true);
            assert_eq!(next(&open(What::Home, Some(Island::Status))).0, Some(Island::Status));
            // Found with Start, whose place is that of the apps.
            assert_eq!(next(&open(What::Start, Some(Island::Apps))), (Some(Island::Status), None));
        }
        // Start gives way to nothing: it goes to its own place, from there too.
        assert_eq!(stand(&st, &What::Start, Some((Slot::Pop, HERE)), Some(&open(What::Home, Some(Island::Status))), |_| true), (Some(Island::Apps), None));
        // Its apps are still on the bar, and those that have no room there open above it.
        let more = |p: Option<&Panel>| stand(&st, &What::Widget(Island::Apps), Some((Slot::Bar(Island::Apps), HERE)), p, |_| true).0;
        assert_eq!((more(None), more(Some(&open(What::Start, Some(Island::Apps))))), (None, None));
    }
    #[test]
    fn the_apps_stay_where_they_are_under_start() {
        let sh = Gfx::fonts().unwrap();
        let mut st = bar();
        for order in [vec![Island::Disk, Island::Apps, Island::Mail, Island::Status], vec![Island::Mail, Island::Cpu, Island::Apps, Island::Status]] {
            st.cfg.bar.order = order;
            let mut ctx = Ctx { apps: 0, monitor: 0, w: 2226.0, h: 1250.0, ..Default::default() };
            let of = |v: &[(Island, Rect)]| v.iter().find(|p| p.0 == Island::Apps).unwrap().1;
            let rest = of(&layout::islands(&st, &sh, &mut ctx, None));
            let size = views::size(&st, &sh, ctx, &What::Start);
            let open = of(&layout::islands(&st, &sh, &mut ctx, Some((Island::Apps, size))));
            // The row hangs on its middle.
            assert_eq!(views::hold(&st, &What::Start), Some(0.5));
            assert!((open.cx() - rest.cx()).abs() <= 1.0 && open.bottom() == rest.bottom(), "{rest:?} {open:?}");
            assert!(open.w > rest.w + 100.0 && open.h > 200.0, "{open:?}");
        }
        st.cfg.bar.floating_panels = true;
        assert_eq!(views::hold(&st, &What::Start), None);
    }
    #[test]
    fn without_a_press_each_has_its_place() {
        let mut st = bar();
        let of = |st: &State, what: &What, there: bool| stand(st, what, None, None, |_| there);
        for (what, own) in [(What::Mail, Island::Mail), (What::Phone, Island::Phone), (What::Discord(Pane::Mic), Island::Discord)] {
            assert_eq!(of(&st, &what, true), (Some(own), None));
            assert_eq!(of(&st, &what, false), (Some(Island::Status), None), "without an island of its own");
        }
        assert_eq!(of(&st, &What::Start, true), (Some(Island::Apps), None));
        for what in [What::Home, What::Quick(Quick::Sound), What::Weather] {
            assert_eq!(of(&st, &what, true), (Some(Island::Status), None));
        }
        assert_eq!([true, false].map(|there| of(&st, &What::Widget(Island::Ai), there).0), [Some(Island::Ai), Some(Island::Status)]);
        // Those in the middle of the screen belong to no island, and what is about single apps leaves them all in reach.
        for what in [What::Settings(Page::Mail), What::Switcher, What::Windows("Player".into()), What::Widget(Island::Apps)] {
            assert_eq!(of(&st, &what, true), (None, None));
        }
        // A status bar takes nothing away, unless it is told to. Then the date is up there, and the rest stays.
        st.cfg.bar.status_bar = true;
        assert_eq!([What::Home, What::Quick(Quick::Main)].map(|w| of(&st, &w, true).0), [Some(Island::Status); 2]);
        st.cfg.status.date_in_bar = false;
        assert_eq!([What::Home, What::Quick(Quick::Main), What::Phone].map(|w| of(&st, &w, true).0), [None, None, Some(Island::Phone)]);
        assert_eq!(stand(&st, &What::Home, Some((Slot::Top, HERE)), None, |_| true), (None, Some(HERE)));
        st.cfg.bar.status_bar = false;
        st.cfg.bar.floating_panels = true;
        assert_eq!(of(&st, &What::Phone, true), (None, None));
    }
    #[test]
    fn a_panel_outlives_its_island() {
        let mut st = bar();
        let phone = open(What::Phone, Some(Island::Phone));
        assert_eq!(grows_from(&st, &phone), Some(Island::Phone));
        st.cfg.bar.order.retain(|i| *i != Island::Phone);
        assert_eq!(grows_from(&st, &phone), Some(Island::Status));
        assert_eq!(grows_from(&st, &open(What::Windows("Player".into()), None)), None);
        st.cfg.bar.floating_panels = true;
        assert_eq!(grows_from(&st, &phone), None);
    }
    #[test]
    fn beside_an_upright_bar_everything_floats() {
        let mut st = bar();
        assert_eq!(grows_from(&st, &open(What::Quick(Quick::Main), Some(Island::Cpu))), Some(Island::Cpu));
        for edge in [Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            // It is too narrow to grow into a panel.
            for (what, i) in [(What::Home, Island::Status), (What::Quick(Quick::Main), Island::Status), (What::Widget(Island::Cpu), Island::Cpu), (What::Start, Island::Apps)] {
                assert_eq!(grows_from(&st, &open(what.clone(), Some(i))), None);
                assert_eq!(stand(&st, &what, Some((Slot::Bar(i), HERE)), None, |_| true), (None, Some(HERE)));
            }
        }
    }
    #[test]
    fn start_opens_where_it_is_told_to() {
        let mut st = bar();
        for (floating, edge) in [(false, Edge::Bottom), (true, Edge::Bottom), (true, Edge::Left)] {
            (st.cfg.bar.floating_panels, st.cfg.bar.edge) = (floating && !edge.upright(), edge);
            for at in [StartAt::Pill, StartAt::Middle, StartAt::Button] {
                st.cfg.search.start_at = at;
                assert_eq!(floats(&st, &What::Start), floating || at != StartAt::Pill);
                assert_eq!(floats(&st, &What::Home), floating, "the others do not care");
            }
        }
    }
    #[test]
    fn what_an_upright_bar_tells_never_lies_on_what_is_open() {
        let sh = Gfx::fonts().unwrap();
        for (edge, w, h) in [(Edge::Left, 1920.0, 1080.0), (Edge::Right, 1920.0, 1080.0), (Edge::Left, 1366.0, 768.0), (Edge::Right, 1080.0, 1920.0)] {
            let mut st = State::new(Default::default(), Default::default());
            let mut ctx = Ctx { w, h, ..Default::default() };
            st.cfg.bar.edge = edge;
            st.volume_until = Some(Instant::now() + Duration::from_secs(60));
            assert_eq!(st.beside(0), Some(Live::Volume));
            let places = layout::islands(&st, &sh, &mut ctx, None);
            let date = places.iter().find(|p| p.0 == Island::Status).unwrap().1;
            let size = views::size(&st, &sh, ctx, &What::Beside);
            let free = layout::beside(&st, ctx, date, size, None).unwrap();
            assert!(size.0 > views::bar::ROW_H && edge.seat((w, h), free).off > edge.seat((w, h), date).far(), "{free:?} is next to {date:?}");
            for what in [What::Home, What::Start, What::Quick(Quick::Main), What::Weather] {
                let r = place_of(&st, &sh, ctx, &what, date, None);
                if let Some(b) = layout::beside(&st, ctx, date, size, Some(r)) {
                    assert!(r.x >= b.right() || b.x >= r.right() || r.y >= b.bottom() || b.y >= r.bottom(), "{edge:?} {w}x{h} {what:?}: {r:?} {b:?}");
                    assert!(b.y >= 0.0 && b.bottom() <= h, "{b:?}");
                }
            }
        }
    }
    #[test]
    fn beside_its_button_a_panel_opens_from_that_side() {
        let (button, r) = (rect(10.0, 500.0, 40.0, 40.0), rect(60.0, 300.0, 400.0, 500.0));
        assert_eq!(cradle(&What::Home, r, button), rect(60.0, 498.0, 30.0, 44.0));
        assert_eq!(cradle(&What::Menu(Menu::Bar), r, button), rect(60.0, 300.0, 30.0, 500.0), "a menu has its height from the start");
        assert_eq!(near(r, button), (60.0, 520.0));
        // From the bar on the right.
        let (button, r) = (rect(1870.0, 500.0, 40.0, 40.0), rect(1400.0, 300.0, 400.0, 500.0));
        assert_eq!((cradle(&What::Home, r, button).right(), near(r, button)), (1800.0, (1800.0, 520.0)));
        // A menu at a point of the desktop is not beside anything.
        assert_eq!(cradle(&What::Menu(Menu::Bar), rect(50.0, 60.0, 200.0, 300.0), rect(50.0, 60.0, 0.0, 0.0)), rect(50.0, 60.0, 200.0, 30.0));
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::News);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::News.shows(Island::Status) && !Side::News.shows(Island::Apps));
    }
    #[test]
    fn an_icon_has_a_place_on_the_desktop() {
        let icon = rect(300.0, 20.0, 24.0, 24.0);
        assert_eq!(pixels(icon, 1.25, (-1920, 120)), Some([-1545, 145, -1515, 175]));
        assert_eq!(pixels(icon, 1.5, (0, -1080)), Some([450, -1050, 486, -1014]));
        assert_eq!(pixels(icon, 1.0, (32700, 0)), None, "never at the other end of the desktop");
    }
    #[test]
    fn a_lost_strip_is_asked_for_a_few_times_only() {
        let mut tries = 0;
        assert!(!ask_again(&mut tries, false));
        let asked = (0..600).filter(|_| ask_again(&mut tries, true)).count();
        assert_eq!(asked, STRIP_TRIES as usize);
        // It is back, so the next loss is a new one.
        assert!(!ask_again(&mut tries, false));
        assert!(ask_again(&mut tries, true));
    }
    #[test]
    fn the_buttons_of_a_window_follow_the_scaling_of_its_screen() {
        assert_eq!([1.0, 1.25, 1.5, 2.0].map(|k| buttons(Edge::Top, k, 3840)), [138, 173, 207, 276]);
        assert_eq!(buttons(Edge::Top, 2.0, 200), 200);
        assert_eq!(buttons(Edge::Right, 1.5, 2160), 72, "an upright bar only leaves their height");
    }
}
