//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Pages, Place, Surface, ROOM};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Thumbs};
use smooth_core::color::Color;
use smooth_core::config::{Edge, Glass, Hide, Island};
use smooth_core::{rect, Between, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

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
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, p: &Panel) -> Option<Island> {
    let island = p.island.filter(|_| !st.cfg.bar.floating_panels)?;
    // By now it may be gone, with the last phone for instance.
    Some(island).filter(|i| st.cfg.bar.order.contains(i)).or(panel_owner(&p.what))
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
    (island.filter(|_| !st.cfg.bar.floating_panels && panel_owner(what).is_some()), from)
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
        What::Quick(_) | What::Calendar | What::Weather | What::Home | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Status),
        What::Desk | What::Tiles | What::Memos | What::Downloads | What::Mail | What::Phone | What::Discord(_) => Some(Island::Status),
        What::Widget(i) if *i != Island::Apps => Some(Island::Status),
        _ => None,
    }
}
/// What of `r` something that floats opens up from and goes back to: the end next to its button, and as wide as that, so that the
/// button itself is never covered. A menu has its width from the start.
fn cradle(w: &What, r: Rect, from: Rect) -> Rect {
    let (wide, high) = (if matches!(w, What::Menu(_)) { r.w } else { from.w.clamp(44.0, 200.0).min(r.w) }, 30.0f32.min(r.h));
    // Without a button it is the middle.
    let x = if from == Rect::default() { r.cx() } else { from.cx() } - wide / 2.0;
    rect(x.between(r.x, r.right() - wide), if r.cy() > from.cy() { r.y } else { r.bottom() - high }, wide, high)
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
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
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
    Sheet,
    Pop,
    Bar(Island),
    /// The status bar.
    Top,
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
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
    strip_at: Option<Instant>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    toast: Option<Surface>,
    top: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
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
    /// The date is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    /// The status bar is in sight.
    crown: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (rear, bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&rear)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale, top: st.top_on(m.id), over: 0.0 },
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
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
            strip_at: None,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            toast: None,
            top: None,
            cargo: None,
            target: None,
            leaving: vec![],
            shelf: Pages::new(ROOM),
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            clicks: None,
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            crown: false,
            hide_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Make the glass anew. `wall`: a blurred picture of the wallpaper, for glass that is made of that.
    pub fn restyle(&mut self, st: &State, motion: Motion, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let kinds = [false, true].map(|top| st.glass_kind(top));
        let wall = match wall.filter(|_| kinds.contains(&Glass::Wallpaper)) {
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| {
                    p.image(b, p.area(), 0.0, 1.0);
                    let h = st.pal.haze();
                    p.fill(p.area(), 0.0, if st.pal.dark { Color::BLACK.alpha(1.0 - h.to) } else { Color::WHITE.alpha(h.from) });
                })?;
                l.stretch()?;
                let brush: windows::UI::Composition::CompositionBrush = l.brush().cast()?;
                self.wall = Some(l);
                Some(brush)
            }
            None => None,
        };
        let backdrop = |g| match (g, &wall) {
            (Glass::Solid, _) => Backdrop::Solid,
            (Glass::Clear, _) => Backdrop::Clear,
            (Glass::Wallpaper, Some(w)) => Backdrop::Wallpaper(w.clone()),
            // Until its picture is there.
            _ => Backdrop::Live,
        };
        [self.style, self.top_style] = kinds.map(|g| GlassStyle::new(backdrop(g), self.scale));
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.toast, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        if let Some(s) = &mut self.top {
            s.redo(&cx, &self.top_style)?;
        }
        self.target = None;
        // Those have the old colours.
        self.shelf.clear();
        Ok(())
    }
    /// What the bar and the status bar have a button for, Start first.
    pub fn panels(&self) -> Vec<What> {
        let mut all = vec![What::Start];
        for s in self.bar.iter().map(|b| &b.1).chain(&self.top) {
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
            self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.edge() == Edge::Top, bar);
        } else {
            self.strip = None;
        }
        // One at the top is high enough for both.
        if crown && over > 0 && !(on && st.edge() == Edge::Top) {
            self.crest.get_or_insert_with(|| Strip::new(self.input, win::STRIP)).set(&self.m, true, over);
        } else {
            self.crest = None;
        }
        self.strip_at = (self.strip.is_some() || self.crest.is_some()).then(Instant::now);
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
        let all = || self.bar.iter().map(|(_, s)| s.rect);
        let (l, r) = (all().map(|r| r.x).fold(f32::MAX, f32::min), all().map(|r| r.right()).fold(f32::MIN, f32::max));
        if l > r {
            return [self.m.x, self.m.x + self.m.w];
        }
        [l - BESIDE, r + BESIDE].map(|x| self.m.x + (x * self.scale) as i32)
    }
    /// The part of the screen the status bar takes when it is there: `left, top, right, bottom`.
    pub fn top_area(&self, st: &State) -> (i32, i32, i32, i32) {
        let m = &self.m;
        (m.x, m.y, m.x + m.w, m.y + (st.cfg.status.height * self.scale).round() as i32)
    }
    /// How high they are in pixels: that of the bar and that of the status bar.
    fn strips(&self, st: &State) -> [i32; 2] {
        let over = self.standing(st);
        let bar = layout::STRIP + if st.edge() == Edge::Top { over } else { 0.0 };
        [bar, over].map(|h| (h * self.scale).round() as i32)
    }
    /// Where the screen begins below the status bar.
    pub fn under(&self, st: &State) -> i32 {
        self.m.y + self.strips(st)[1]
    }
    /// Re-apply the reserved strip if Explorer dropped it from this screen's work area.
    pub fn check_strip(&mut self, st: &State) {
        let (on, over) = (self.strip.is_some(), self.crest.is_some());
        if !on && !over || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let Some(area) = smooth_platform::taskbar::work_area(self.m.id) else { return };
        let bare = |top, height| smooth_platform::taskbar::strip_uncovered(area, &self.m, top, height);
        let [bar, crest] = self.strips(st);
        if on && bare(st.edge() == Edge::Top, bar) || over && bare(true, crest) {
            self.reserve(st, on, over);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let over = if st.edge() == Edge::Top { self.standing(st) } else { 0.0 };
        let (m, h) = (&self.m, ((over + layout::STRIP + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        match st.edge() {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.crest = None;
        self.strip_at = None;
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, p)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let Some(old) = old.map(|s| s.rect.x) {
                layout::hold(&mut places, Island::Status, old, self.ctx.w);
            }
        }
        // The bar grows to say how loud an app is. That one stays under the pointer.
        if grown.is_none() && st.volume_of.is_some() && st.live() == Live::Volume {
            if let Some(old) = self.surface(Slot::Bar(Island::Apps)).map(|s| s.rect.x) {
                layout::hold(&mut places, Island::Apps, old, self.ctx.w);
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Status) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        let bottom = st.edge() == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), 0.6, motion.panel(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(0.6, motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };

        // What floats: at most one popover, one sheet, one menu, one tooltip, in this order, because each can hang on those before
        // it and on the bar, which have their places by now.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let place = |p: &Panel, from: Rect| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                w if moves(w) => layout::window(st, cx.ctx, s, st.window),
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, from.x, from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, from, s, if apps.is_some_and(|a| a.contains(from.cx(), from.cy())) { 19.0 } else { 9.0 }),
                w if panel_owner(w).is_some() => layout::popover(st, cx.ctx, from, s),
                _ => layout::above(st, cx.ctx, from, s, 10.0),
            }
        };
        let sheet = floating(&panel, true).or_else(|| mine(&shown.stays));
        let wanted = [(floating(&panel, false), edge), (sheet, (0.5, 0.5)), (menu, (0.0, 0.0)), (tip, edge)];
        for (i, (want, anchor)) in wanted.into_iter().enumerate() {
            let want = want.map(|p| (self.whence(&p.from), p)).map(|(from, p)| (place(&p, from), from, p));
            let slot = match i {
                0 => &mut self.pop,
                1 => &mut self.sheet,
                2 => &mut self.menu,
                _ => &mut self.tip,
            };
            match (slot.as_mut(), want) {
                (Some(s), Some((mut r, from, p))) => {
                    if p.what == What::Quick(Quick::Tray) && s.what == p.what {
                        // Its switches change the bar, and stay under the pointer all the same.
                        r.x = s.rect.x;
                    }
                    if below(&s.what) != below(&p.what) {
                        let layer = |w| if below(w) { &self.rear } else { &self.panels };
                        layer(&s.what).Children()?.Remove(&s.glass.root)?;
                        layer(&p.what).Children()?.InsertAtTop(&s.glass.root)?;
                    }
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures. With the bar it goes as fast as that.
                    let along = s.what == p.what && (s.rect.w, s.rect.h) == (r.w, r.h);
                    let quick = !along && s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                    s.home = cradle(&p.what, r, from);
                }
                (None, Some((r, from, p))) => {
                    if let Some(mut s) = recall(&mut self.leaving, &p.what) {
                        s.come_back(&cx, r, motion.panel())?;
                        s.home = cradle(&p.what, r, from);
                        *slot = Some(s);
                        continue;
                    }
                    let mut s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    if below(&p.what) { &self.rear } else { &self.panels }.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = |x: f32, y: f32| (x * self.scale, y * self.scale);
                    match &p.what {
                        // Whoever goes through the windows is in a hurry.
                        What::Switcher => s.glass.pop_in(at(r.cx(), r.cy()), 0.94, motion.follow(), motion.popover().mul_f32(0.6))?,
                        w if in_the_middle(w) => s.glass.pop_in(at(r.cx(), r.cy()), 0.86, motion.panel(), motion.popover())?,
                        What::Tip(_) => s.glass.pop_in(at(from.cx(), if bottom { r.bottom() } else { r.y }), 0.8, motion.follow(), motion.popover())?,
                        w => s.unfold(&cx, cradle(w, r, from), if panel_owner(w).is_some() { motion.panel() } else { motion.follow() })?,
                    }
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    match &s.what {
                        w if in_the_middle(w) => s.glass.pop_out(0.93, motion.popover())?,
                        What::Tip(_) => s.glass.pop_out(0.9, motion.popover().mul_f32(0.8))?,
                        _ => s.fold(&cx)?,
                    }
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        self.edges(st, motion, dirty)?;
        self.haul(st, motion, shown.cargo.as_ref(), shown.aim, dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// What stands at the edges of the screen by itself: a message away from the bar, and the status bar.
    fn edges(&mut self, st: &State, motion: Motion, dirty: u32) -> Result<()> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let size = (self.m.w as f32, self.m.h as f32);
        let toast = st.apart.filter(|a| a.0 == self.m.id && st.message().is_some()).map(|(_, at)| {
            let r = layout::message(st, self.ctx, at, views::size(st, &self.gfx.shared, self.ctx, &What::Toast), self.side == Side::Here);
            (What::Toast, r, layout::whence(at, r))
        });
        let line = views::top::place(st, self.ctx.w);
        let top = (self.ctx.over > 0.0).then_some((What::Top, line, line.offset(0.0, -line.h)));
        for (slot, want, on) in [(&mut self.toast, toast, &self.panels), (&mut self.top, top, &self.bars)] {
            match (slot.as_mut(), want) {
                (Some(s), Some((what, r, home))) => {
                    s.update(&cx, &what, r, dirty, motion.panel())?;
                    s.home = home;
                }
                (None, Some((what, r, home))) => {
                    if let Some(mut s) = recall(&mut self.leaving, &what) {
                        s.come_back(&cx, r, motion.panel())?;
                        s.home = home;
                        *slot = Some(s);
                        continue;
                    }
                    let mut s = Surface::new(&cx, if what == What::Top { &self.top_style } else { &self.style }, size, &what, r, (0.5, 0.0))?;
                    on.Children()?.InsertAtTop(&s.glass.root)?;
                    s.unfold(&cx, home, motion.panel())?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.fold(&cx)?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        Ok(())
    }

    /// The window of the settings is on the pointer: it goes along at once.
    pub fn follow_sheet(&mut self, st: &State, motion: Motion) -> Result<()> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let Some(s) = self.sheet.as_mut().filter(|s| moves(&s.what)) else { return Ok(()) };
        let (what, r) = (s.what.clone(), layout::window(st, self.ctx, (s.rect.w, s.rect.h), st.window));
        s.update(&cx, &what, r, 0, None)
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, aim: Option<(isize, Rect)>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && aim.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(0.96, motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).map(|l| (l.monitor, l.seen)).or(aim);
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
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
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
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if st.edge() == Edge::Bottom { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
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
    /// After the screen was off: nothing may be left halfway.
    /// All that is in sight, what lies on top last.
    pub fn surfaces(&self) -> impl Iterator<Item = &Surface> {
        self.sheet.iter().chain(self.bar.iter().map(|b| &b.1)).chain([&self.top, &self.pop, &self.toast, &self.menu].into_iter().flatten())
    }
    pub fn settle(&self) {
        for s in self.bar.iter().map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.tip, &self.cargo].into_iter().flatten()) {
            let _ = s.glass.settle();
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
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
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
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.edge() == Edge::Bottom { self.m.h - strip } else { 0 };
            // Whoever has another program for the taskbar expects nothing up there: a big window keeps the corners, with its
            // tabs and its buttons.
            let free = if st.other.is_some() && st.edge() == Edge::Top { self.m.w / 3 } else { 0 };
            v.push((free, y, self.m.w - free, y + strip, 0));
        }
        if self.ctx.top && !self.crown && !self.kept_off {
            // And one the status bar.
            v.push((0, 0, self.m.w, (2.0 * k).round().max(2.0) as i32, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0)).filter_map(|(i, s)| Some(self.to_the_edge(st, *i, row(st, s)?))).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.toast, &self.top].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(&s.what, s.rect.h) * k) as i32));
        }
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
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The button for the
    /// desktop has all of its corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let corner = i == Island::ShowDesktop && r.right() > self.ctx.w - layout::MARGIN - 1.0;
        let r = if corner { rect(r.x, r.y, self.ctx.w - r.x, r.h) } else { r };
        match st.edge() {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu), (Slot::Toast, &mut self.toast), (Slot::Top, &mut self.top)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    /// Something painted here is on its way.
    pub fn under_way(&self) -> bool {
        self.side != Side::Gone && self.surfaces().any(|s| s.page.under_way())
    }
    /// The next picture of it.
    pub fn step(&mut self, st: &State, motion: Motion) -> Result<()> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.toast, &mut self.top].into_iter().flatten()).try_for_each(|s| s.step(&cx))
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Toast => self.toast.as_ref(),
            Slot::Top => self.top.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Toast => self.toast.as_mut(),
            Slot::Top => self.top.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let rear = self.sheet.as_ref().is_some_and(|s| below(&s.what));
        let mut slots = if rear { vec![Slot::Menu, Slot::Toast, Slot::Pop] } else { vec![Slot::Menu, Slot::Toast, Slot::Sheet, Slot::Pop] };
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.push(Slot::Top);
        slots.extend(rear.then_some(Slot::Sheet));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let (Slot::Bar(i), r) = (s, row(st, f)?) else { return None };
                self.to_the_edge(st, i, r).contains(x, y).then(|| ((x - f.rect.x).min(f.rect.w - 1.0), r.cy() - f.rect.y))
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

    /// Is this height within the row of the apps, or between that and the edge of the screen?
    pub fn on_row(&self, st: &State, y: f32) -> bool {
        self.surface(Slot::Bar(Island::Apps)).and_then(|s| row(st, s)).is_some_and(|r| if st.edge() == Edge::Bottom { y >= r.y } else { y <= r.bottom() })
    }
    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, shelf: &self.shelf };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.edge() == Edge::Bottom { 76.0 } else { -76.0 } * self.scale;
        // The date alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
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
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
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
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.edge() == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if st.edge() == Edge::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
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
    /// The picture of a screenshot flies from the pointer to the date. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.live() != Live::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let date = self.surface(Slot::Bar(Island::Status)).filter(|s| !time.is_zero() && self.side.shows(Island::Status) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(date.x, date.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).between(12.0 * k, all as f32 - size - 12.0 * k);
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.toast, &mut self.top, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now, &self.shelf));
        }
        for (s, _) in &mut self.leaving {
            soon(s.tick(now, &self.shelf));
        }
        // A surface on its way out lives until its glass is hidden.
        for (s, c) in self.leaving.extract_if(.., |l| !l.0.glass.leaving()) {
            // Wherever it hangs.
            let v: Result<Visual> = c.as_ref().map_or_else(|| s.glass.root.cast(), |c| c.visual.cast());
            let _ = v.and_then(|v| v.Parent()?.Children()?.Remove(&v));
            s.end(&self.shelf);
        }
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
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
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        (self.strip, self.crest) = (None, None);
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

#[cfg(test)]
mod tests {
    use super::*;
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
        let from_pill =
            [What::Home, What::Clips, What::Code, What::Update, What::Desk, What::Tiles, What::Memos, What::Downloads, What::Mail, What::Phone, What::Discord(Pane::Call), What::Quick(Quick::Main)];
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
}
