//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Act, Field, State, What};
use crate::ui::{draw_sprite, Ctx, Drawn, Moves, Out, Spot, Sprite, Ui};
use crate::views::{self, topic};
use smooth_compose::glass::{fade, go, scale, zoom};
use smooth_compose::parts::{glide, push, soft_edges, Caret, Frame, Lens, Marquee, Verse, Wave};
use smooth_compose::play;
use smooth_compose::reading::reads_rtl;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Edge;
use smooth_core::shelf::Shelf;
use smooth_core::start::{Target, Tile, Zone};
use smooth_core::{rect, Between, Rect};
use smooth_motion::{Motion, Spring};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// What painting needs to know.
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
    pub shelf: &'a Pages,
}

/// Pages that are not shown now. What is painted on them is still there when the same thing opens again.
pub type Pages = Shelf<What, Page>;
/// So many pixels, which is 24 MB: Start, the Quick settings, Home and what else is opened every day.
pub const ROOM: u64 = 6_000_000;

const TILE: f32 = 480.0;
/// Where strip `i` begins and how high it is. It ends on a whole pixel, or two strips would share one,
/// and what is translucent would show a line there.
fn strip(i: i32, total: f32, k: f32) -> (f32, f32) {
    let tile = tile(k);
    let y = i as f32 * tile;
    // A hair less than whole pixels, as layers round up.
    (y, (tile - 0.01 / k).min(total - y).max(1.0))
}
fn tile(k: f32) -> f32 {
    (TILE * k).round() / k
}
/// How long a list goes on after a finger has pushed it, in seconds: by then it has lost two thirds of its speed.
const PUSHED: f32 = 0.3;
/// How wide the edge is that a list can be dragged by.
const GRIP: f32 = 8.0;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
    /// In the second scrolled part, next to the first or below it.
    Side(usize),
}

/// Four units around the icon, for what reaches over it.
const DRAG_SIZE: f32 = views::start::ICON_SIZE + 8.0;

/// One small layer follows the pointer without repainting the grid. Losing capture drops it too.
pub struct DragIcon {
    host: ContainerVisual,
    layer: Layer,
}

impl DragIcon {
    pub fn grouping(&self, on: bool, motion: Motion) {
        let _ = fade(&self.layer.visual, None, if on { 0.0 } else { 0.85 }, motion.content_in(), Duration::ZERO);
    }

    pub fn move_to(&self, x: f32, y: f32, scale: f32) {
        let half = DRAG_SIZE / 2.0;
        let _ = self.layer.visual.SetOffset(Vector3 { X: ((x - half) * scale).round(), Y: ((y - half - 10.0) * scale).round(), Z: 0.0 });
    }
}

impl Drop for DragIcon {
    fn drop(&mut self) {
        let _ = self.host.Children().and_then(|c| c.Remove(&self.layer.visual));
    }
}

/// How far from its end a conversation is shown after it has become longer. Whoever is at the end stays there. Older
/// messages come in at the top, and only when that is on show, so then what is seen keeps its place; otherwise new ones
/// have come in below.
fn from_end(scroll: f32, was: f32, now: f32) -> f32 {
    let left = was - scroll;
    let d = if left < 40.0 || scroll < 100.0 { left } else { now - scroll };
    d.between(0.0, now)
}

/// What marks the one that is chosen. It is there as long as something is, and glides from one to the next.
fn mark(slot: &mut Option<Frame>, at: Option<(Rect, f32)>, cx: &Cx, spring: Option<Spring>, on: &ContainerVisual, new: impl FnOnce() -> Result<Frame>) -> Result<()> {
    let Some((r, q)) = at else {
        return match slot.take() {
            Some(f) => on.Children()?.Remove(&f.visual),
            None => Ok(()),
        };
    };
    if slot.is_none() {
        let f = new()?;
        on.Children()?.InsertAtTop(&f.visual)?;
        *slot = Some(f);
    }
    slot.as_ref().unwrap().go(px(r, cx.scale), q * cx.scale, spring, Duration::ZERO)
}

/// A scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    draw: fn(&mut Ui, &What),
    clip: ContainerVisual,
    scroller: ContainerVisual,
    strips: BTreeMap<i32, Layer>,
    /// Only during a drag. The tile and its label travel together in the scroller.
    pins: HashMap<Tile, (Layer, Rect, bool)>,
    hover: Frame,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    /// The mark that shows how far down the list is.
    thumb: SpriteVisual,
    /// The pointer is at it, so it stays in sight and can be dragged.
    held: bool,
    area: Rect,
    total: f32,
    scroll: f32,
    /// What was brought into the middle last.
    centre: Option<Rect>,
    /// A finger has pushed it: when, from where, how fast, and how it comes to rest.
    pushed: Option<(Instant, f32, f32, Spring)>,
    /// Read from right to left, so its mark is on the left.
    rtl: bool,
    out: Out,
    moves: Moves,
}

/// What shows where the pointer is: a light, or a frame in a contrast theme.
fn hover(cx: &Cx, area: (f32, f32)) -> Result<Frame> {
    let pal = &cx.st.pal;
    match pal.edge {
        Some(_) => Frame::new(cx.gfx, area, (2.0 * cx.scale).round(), pal.accent),
        None => Frame::new(cx.gfx, area, 0.0, pal.glow),
    }
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, draw: fn(&mut Ui, &What), area: Rect, total: f32) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = hover(cx, (a.w, total * k))?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.st.deep.faint))?)?;
        thumb.SetOpacity(0.0)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        Ok(Body {
            draw,
            clip,
            scroller,
            strips: BTreeMap::new(),
            pins: HashMap::new(),
            hover,
            ring: None,
            focus: None,
            caret: None,
            thumb,
            held: false,
            area,
            total,
            scroll: 0.0,
            centre: None,
            pushed: None,
            rtl: cx.st.rtl,
            out: Out::default(),
            moves: Moves::default(),
        })
    }
    /// Out of sight. What was pointed at or chosen is over, what is painted stays.
    fn rest(&mut self) -> Result<()> {
        self.hover.hide(Duration::ZERO)?;
        self.thumb.StopAnimation(h!("Opacity"))?;
        self.thumb.SetOpacity(0.0)?;
        let kids = self.scroller.Children()?;
        for f in [self.ring.take(), self.focus.take()].into_iter().flatten() {
            kids.Remove(&f.visual)?;
        }
        if let Some(c) = self.caret.take() {
            kids.Remove(&c.visual)?;
        }
        for (l, ..) in std::mem::take(&mut self.pins).into_values() {
            kids.Remove(&l.visual)?;
        }
        (self.held, self.centre, self.pushed) = (false, None, None);
        (self.moves, self.out) = (Moves::default(), Out::default());
        Ok(())
    }
    /// Begin at this place, without a way there.
    fn begin(&mut self, cx: &Cx, at: f32) -> Result<()> {
        self.scroll = at.between(0.0, self.limit());
        glide(&self.scroller, 0.0, -(self.scroll * cx.scale).round(), None)?;
        self.mark(cx.scale, None)
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool) -> Result<()> {
        let k = cx.scale;
        let tile = tile(k);
        let last = ((self.total / tile).ceil() as i32 - 1).max(0);
        // All that comes past on the way.
        let (top, end) = self.pushed.filter(|p| p.0.elapsed().as_secs() < 2).map_or((self.scroll, self.scroll), |p| (p.1.min(self.scroll), p.1.max(self.scroll)));
        let from = (((top - tile * 0.5) / tile).floor() as i32).between(0, last);
        let to = (((end + self.area.h + tile * 0.5) / tile).floor() as i32).between(0, last);
        let kids = self.scroller.Children()?;
        self.strips.retain(|i, l| {
            let keep = (from - !again as i32..=to + !again as i32).contains(i);
            if !keep {
                let _ = kids.Remove(&l.visual);
            }
            keep
        });
        self.moves.begin(Instant::now(), cx.motion.follow());
        // The view says once what there is, for all strips that ask.
        let wanted: Vec<i32> = (from..=to).filter(|i| again || !self.strips.contains_key(i)).collect();
        if let (Some(first), Some(last)) = (wanted.first(), wanted.last()) {
            let (y, (end, h)) = (strip(*first, self.total, k).0, strip(*last, self.total, k));
            let (out, draw, moves) = (&mut self.out, self.draw, &self.moves);
            let scene = cx.gfx.scene((self.area.w, self.total), k, rect(0.0, y, self.area.w, end + h - y), |p| {
                let mut ui = Ui::moving(p, cx.st, cx.ctx, w, moves);
                draw(&mut ui, w);
                *out = ui.done();
            });
            for i in wanted {
                let (y, h) = strip(i, self.total, k);
                let (top, fresh) = ((y * k).round(), !self.strips.contains_key(&i));
                if fresh {
                    self.strips.insert(i, cx.gfx.layer()?);
                }
                let l = &self.strips[&i];
                l.show(&scene, top as i32, self.area.w, h)?;
                if fresh {
                    l.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
                    if self.limit() > 0.0 {
                        soft_edges(cx.gfx, l, &self.scroller.cast()?, top, self.area.h * k, self.total * k, 26.0 * k)?;
                    }
                    kids.InsertAtBottom(&l.visual)?;
                }
            }
        }
        if again {
            self.moves.end();
        }
        if !self.pins.is_empty() || !self.out.pin_cells.is_empty() && cx.st.pin_drag.is_some() {
            self.moving_pins(cx, w)?;
        }
        let (all, pal) = ((self.area.w * k, self.total * k), views::palette(cx.st, w, cx.ctx.monitor));
        mark(&mut self.ring, self.out.ring, cx, cx.motion.follow(), &self.scroller, || Frame::new(cx.gfx, all, (2.0 * k).round(), pal.accent))?;
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    /// It is longer now, or shorter, and what is seen stays where it is.
    fn stretch(&mut self, cx: &Cx, total: f32) -> Result<()> {
        let k = cx.scale;
        self.total = total;
        let all = (self.area.w * k, total * k);
        for f in [Some(&self.hover), self.ring.as_ref(), self.focus.as_ref()].into_iter().flatten() {
            f.spread(all)?;
        }
        // They know where the end is, and what fades there.
        for (_, l) in std::mem::take(&mut self.strips) {
            self.scroller.Children()?.Remove(&l.visual)?;
        }
        let to = self.scroll.min(self.limit());
        if to != self.scroll {
            self.scroll = to;
            glide(&self.scroller, 0.0, -(to * k).round(), cx.motion.glide())?;
        }
        self.mark(k, None)
    }
    /// Keep in the middle what belongs there. A list that has only just come begins with it.
    fn middle(&mut self, cx: &Cx, w: &What) -> Result<()> {
        let before = std::mem::replace(&mut self.centre, self.out.centre);
        let Some(r) = self.centre.filter(|_| before != self.centre) else { return Ok(()) };
        let to = (r.cy() - self.area.h / 2.0).between(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.scroll = to;
        self.paint(cx, w, false)?;
        let spring = cx.motion.follow().filter(|_| before.is_some()).map(|s| Spring::new(s.omega * 0.6, 1.0));
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        self.mark(cx.scale, spring)
    }
    fn moving_pins(&mut self, cx: &Cx, w: &What) -> Result<()> {
        let kids = self.scroller.Children()?;
        let mut old = std::mem::take(&mut self.pins);
        if let Some(d) = cx.st.pin_drag.as_ref().filter(|d| d.folder.is_some() == matches!(w, What::StartFolder(_))) {
            for (i, tile) in d.tiles.iter().enumerate() {
                if i == d.from {
                    continue;
                }
                let Some(&cell) = self.out.pin_cells.get(d.position(i)) else { continue };
                if cell.bottom() < self.scroll - cell.h || cell.y > self.scroll + self.area.h + cell.h {
                    continue;
                }
                let r = px(cell, cx.scale);
                let group = d.target == Target::Group(i);
                let previous = old.remove(tile);
                let fresh = previous.is_none();
                let (layer, prev, was_group) = match previous {
                    Some(l) => l,
                    None => {
                        let l = cx.gfx.layer()?;
                        kids.InsertAtTop(&l.visual)?;
                        let start = px(self.out.pin_cells.get(i).copied().unwrap_or(cell), cx.scale);
                        glide(&l.visual, start.x, start.y, None)?;
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: r.h / 2.0, Z: 0.0 })?;
                        (l, start, false)
                    }
                };
                if fresh || was_group != group || layer.stale() || prev.w != r.w || prev.h != r.h {
                    layer.paint(cell.w, cell.h, cx.scale, |p| {
                        let ui = Ui::new(p, cx.st, cx.ctx, w);
                        views::start::paint_tile(&ui, ui.p.area(), tile, d.preview(i));
                    })?;
                }
                if prev != r {
                    glide(&layer.visual, r.x, r.y, cx.motion.follow())?;
                }
                if group && !was_group {
                    scale(&layer.visual, Some(0.62), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                    fade(&layer.visual, Some(0.45), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                }
                self.pins.insert(tile.clone(), (layer, r, group));
            }
        }
        for (layer, ..) in old.into_values() {
            kids.Remove(&layer.visual)?;
        }
        Ok(())
    }

    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    /// Put the mark on the edge where lines end, as far down as the scrolling has got to.
    fn mark(&self, k: f32, spring: Option<Spring>) -> Result<()> {
        let (y, h) = self.marked();
        let w = if self.held { 6.0 } else { 3.0 };
        self.thumb.SetSize(Vector2 { X: (w * k).round(), Y: h * k })?;
        let x = if self.rtl { 1.0 } else { self.area.w - w - 1.0 };
        glide(&self.thumb, (x * k).round(), y * k, spring)
    }
    /// Where the mark is, and how long.
    fn marked(&self) -> (f32, f32) {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        ((self.area.h - h) * self.scroll / self.limit().max(1.0), h)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.between(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        (self.scroll, self.pushed) = (to, None);
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        self.mark(cx.scale, spring)?;
        self.glimpse(cx)
    }
    /// Go on as fast as a finger has pushed it, slower and slower, and no further than there is.
    fn push(&mut self, cx: &Cx, w: &What, speed: f32) -> Result<()> {
        let (was, to) = (self.scroll, (self.scroll + speed * PUSHED).between(0.0, self.limit()));
        if (to - was).abs() < 1.0 || cx.motion.reduced {
            return Ok(());
        }
        // With this one it neither jerks when the finger lifts nor runs over the end.
        let spring = Spring::new(speed / (to - was), 1.0);
        (self.scroll, self.pushed) = (to, Some((Instant::now(), was, speed, spring)));
        self.paint(cx, w, false)?;
        push(&self.scroller, -(to * cx.scale).round(), -speed * cx.scale, spring)?;
        self.mark(cx.scale, Some(spring))?;
        self.glimpse(cx)
    }
    /// A finger has come down on it. If it is still on its way, it stays where it is.
    fn stop(&mut self, cx: &Cx, w: &What) -> Result<bool> {
        let Some((since, from, speed, spring)) = self.pushed else { return Ok(false) };
        let at = spring.sample(from, speed, self.scroll, since.elapsed().as_secs_f32()).0;
        let far = (at - self.scroll).abs() > 2.0;
        if far {
            self.go(cx, w, at, None)?;
        }
        self.pushed = None;
        Ok(far)
    }
    /// Show for a moment where we are.
    fn glimpse(&self, cx: &Cx) -> Result<()> {
        if self.held {
            return Ok(());
        }
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
    /// Begin where the page before this one had got to.
    fn resume(&mut self, cx: &Cx, w: &What, at: f32) -> Result<()> {
        self.scroll = at.between(0.0, self.limit());
        self.paint(cx, w, false)?;
        self.begin(cx, at)
    }
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
    /// On the picture, and a part of it, so it grows and hops along. Painted apart, for it reaches over the edge.
    badge: Option<Layer>,
}
impl Live {
    fn wear(&mut self, cx: &Cx, s: &Sprite) -> Result<()> {
        let Some((_, l)) = &self.pic else { return Ok(()) };
        let Some(b) = &s.badge else {
            return self.badge.take().map_or(Ok(()), |old| l.visual.Children()?.Remove(&old.visual));
        };
        let new = self.badge.is_none();
        if new {
            let v = cx.gfx.layer()?;
            l.visual.Children()?.InsertAtTop(&v.visual)?;
            self.badge = Some(v);
        }
        let Some(v) = &self.badge else { return Ok(()) };
        if new || self.sprite.badge != s.badge || self.sprite.r.w != s.r.w || v.stale() {
            let (k, at) = (cx.scale, b.place(s.r));
            v.paint(at.w, at.h, k * 2.0, |p| b.draw(p, p.area()))?;
            v.stretch()?;
            v.visual.SetSize(Vector2 { X: at.w * k, Y: at.h * k })?;
            v.visual.SetOffset(Vector3 { X: ((at.x - s.r.x) * k).round(), Y: ((at.y - s.r.y) * k).round(), Z: 0.0 })?;
        }
        Ok(())
    }
}

/// What a finger does to a list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pull {
    /// It has come down.
    Stop,
    By(f32),
    /// Lifted while it was moving this fast.
    Push(f32),
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// Which of the scrolled parts shows something else now.
#[derive(Clone, Copy, Default)]
struct Swap {
    body: bool,
    side: bool,
}

/// One content of the glass. Another panel is a new page fading in; another list under the
/// same chrome keeps this page and cross-fades only the list.
pub struct Page {
    root: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    size: Rect,
    body: Option<Body>,
    /// Another scrolled part next to it.
    side: Option<Body>,
    hover: Option<Frame>,
    /// What the pointer is on: its place, where that was and what it is called.
    on: Option<(Place, Rect, String)>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    verse: Option<(Rect, String, Verse)>,
    sprites: HashMap<String, Live>,
    /// On their way out: from where to take them, and when.
    gone: Vec<(ContainerVisual, Visual, Instant)>,
    turned: bool,
    moves: Moves,
    /// What is on its way in the two scrolled parts, until these are there.
    kept: [Option<Moves>; 2],
    /// It was put away and is painted for the first time since.
    back: bool,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    pub out: Out,
}

/// Live window pictures are drawn above our visuals, so a gliding ring would pass behind them.
fn ring_spring(follow: Option<Spring>, has_thumbs: bool) -> Option<Spring> {
    follow.filter(|_| !has_thumbs)
}

impl Page {
    fn new(cx: &Cx, glass: &Glass) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        let page = Page {
            root,
            above,
            chrome,
            size: Rect::default(),
            body: None,
            side: None,
            hover: None,
            on: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            marquee: None,
            verse: None,
            sprites: HashMap::new(),
            gone: vec![],
            turned: false,
            moves: Moves::default(),
            kept: [None, None],
            back: false,
            held: None,
            out: Out::default(),
        };
        page.enter(glass)?;
        Ok(page)
    }
    /// The page for something that opens: as it was left the last time, or an empty one.
    fn open(cx: &Cx, glass: &Glass, what: &What) -> Result<Page> {
        match cx.shelf.take(what) {
            Some(p) => {
                p.enter(glass)?;
                for v in [&p.root, &p.above] {
                    fade(v, None, 1.0, Duration::ZERO, Duration::ZERO)?;
                    scale(v, None, 1.0, None, Duration::ZERO)?;
                }
                p.hang(cx, glass, what)?;
                Ok(p)
            }
            None => Page::new(cx, glass),
        }
    }
    fn enter(&self, glass: &Glass) -> Result<()> {
        glass.content.Children()?.InsertAtTop(&self.root)?;
        glass.above.Children()?.InsertAtTop(&self.above)
    }
    /// It has gone and rests until it is wanted again. What belongs to the moment goes, what is painted stays.
    fn rest(&mut self) -> Result<()> {
        for (host, v, _) in self.gone.drain(..) {
            host.Children()?.Remove(&v)?;
        }
        let kids = self.root.Children()?;
        for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
            kids.Remove(&f.visual)?;
        }
        if let Some(c) = self.caret.take() {
            kids.Remove(&c.visual)?;
        }
        if let Some(w) = self.wave.take() {
            kids.Remove(&w.2.visual)?;
        }
        if let Some(m) = self.marquee.take() {
            kids.Remove(&m.2.visual)?;
        }
        (self.on, self.held, self.kept, self.back) = (None, None, [None, None], true);
        (self.moves, self.out) = (Moves::default(), Out::default());
        [&mut self.body, &mut self.side].into_iter().flatten().try_for_each(Body::rest)
    }
    /// How many pixels are painted for it.
    fn area(&self) -> u64 {
        let strips = [&self.body, &self.side].into_iter().flatten().flat_map(|b| b.strips.values());
        strips.chain([&self.chrome]).chain(self.sprites.values().filter_map(|l| l.pic.as_ref()).map(|p| &p.1)).map(Layer::area).sum()
    }
    /// It is no longer to be seen.
    fn put_away(mut self, glass: &Glass, what: What, shelf: &Pages) {
        self.remove(glass);
        if self.rest().is_ok() {
            let size = self.area();
            shelf.put(what, self, size);
        }
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The page gets another size but hangs on the same point of the glass. So that the pictures stay where they are to be seen,
    /// they get another place on it.
    fn resize(&mut self, cx: &Cx, glass: &Glass, to: Rect, w: &What) -> Result<()> {
        let ((ax, ay), k) = (glass.anchor(), cx.scale);
        let side = views::hold(cx.st, w).unwrap_or(ax);
        let (dx, dy) = ((to.w - self.size.w) * side / k, (to.h - self.size.h) * ay / k);
        for l in self.sprites.values_mut() {
            l.sprite.r = l.sprite.r.offset(dx, dy);
            if let Some((holder, _)) = &l.pic {
                let r = px(l.sprite.r, k);
                glide(holder, r.x, r.y, None)?;
            }
        }
        self.size = to;
        self.hang(cx, glass, w)
    }
    /// Keep its place on the glass while that grows.
    fn hang(&self, cx: &Cx, glass: &Glass, w: &What) -> Result<()> {
        let hold = views::hold(cx.st, w);
        // What belongs on the bar is there from the start.
        let (side, top) = (hold.unwrap_or(glass.anchor().0), hold.is_none() && !matches!(w, What::Island(_)));
        [&self.root, &self.above].into_iter().try_for_each(|v| glass.pin(v, self.size.w, self.size.h, side, top))
    }
    /// Take over the pictures of the page before, as they are. They are on this one as well.
    fn adopt(&mut self, from: &mut Page) -> Result<()> {
        let (old, new) = (from.above.Children()?, self.above.Children()?);
        // Those it had the last time are older.
        new.RemoveAll()?;
        for l in from.sprites.values() {
            // The dots lie below the icons.
            if let Some(d) = &l.dot {
                old.Remove(&d.visual)?;
                new.InsertAtBottom(&d.visual)?;
            }
            if let Some((holder, _)) = &l.pic {
                old.Remove(holder)?;
                new.InsertAtTop(holder)?;
            }
        }
        self.sprites = std::mem::take(&mut from.sprites);
        (self.size, self.turned) = (from.size, from.turned);
        Ok(())
    }
    /// Fade in while the glass opens up. `above`: with what moves on it. `seen`: it had not gone yet, and goes on from there.
    fn arrive(&self, cx: &Cx, glass: &Glass, side: Option<f32>, above: bool, seen: bool) -> Result<()> {
        let (out, into) = (cx.motion.content_out(), cx.motion.content_in());
        if into.is_zero() {
            return Ok(());
        }
        let (ax, ay) = glass.anchor();
        for v in [&self.root, &self.above].into_iter().take(1 + above as usize) {
            if seen {
                fade(v, None, 1.0, into, Duration::ZERO)?;
                zoom(v, None, 1.0, into)?;
                continue;
            }
            fade(v, Some(0.0), 1.0, into, out.mul_f32(0.5))?;
            // It opens up together with the glass.
            v.SetCenterPoint(Vector3 { X: self.size.w * side.unwrap_or(ax), Y: self.size.h * ay, Z: 0.0 })?;
            zoom(v, Some(0.95), 1.0, into * 3)?;
        }
        Ok(())
    }

    /// The list that was there fades out under the new one, then goes.
    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = cx.motion.content_out();
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    /// A scrolled part as the view declares it now, made of what was there. `tail`: it is read from its end.
    #[allow(clippy::too_many_arguments)]
    fn scrolled(&mut self, cx: &Cx, w: &What, now: Option<(Rect, f32)>, was: Option<Body>, draw: fn(&mut Ui, &What), swap: bool, tail: bool, kept: Option<Moves>) -> Result<Option<Body>> {
        let Some((area, total)) = now else {
            if let Some(b) = was {
                if swap {
                    self.retire(cx, b)?;
                } else {
                    self.drop_part(&b.clip);
                }
            }
            return Ok(None);
        };
        // The one from the last time is of use only when it has kept its size.
        let was = match was {
            Some(b) if self.back && (b.area, b.total) != (area, total) => {
                self.drop_part(&b.clip);
                None
            }
            was => was,
        };
        let mut b = match was {
            Some(mut b) if !swap && b.area == area && b.total == total => {
                if self.back {
                    b.hover.color(cx.gfx, cx.st.pal.glow)?;
                    b.thumb.SetBrush(&cx.gfx.compositor.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.st.deep.faint))?)?;
                    b.begin(cx, if tail { b.limit() } else { 0.0 })?;
                }
                b
            }
            Some(mut b) if !swap && b.area == area && !tail => {
                b.stretch(cx, total)?;
                b
            }
            was => {
                let mut b = Body::new(cx, &self.root, draw, area, total)?;
                b.moves = kept.unwrap_or_default();
                if tail {
                    b.scroll = b.limit() - was.as_ref().filter(|_| !swap).map_or(0.0, |old| from_end(old.scroll, old.limit(), b.limit()));
                    glide(&b.scroller, 0.0, -(b.scroll * cx.scale).round(), None)?;
                }
                if swap {
                    fade(&b.clip, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                    // It comes up into its place.
                    let y = (area.y * cx.scale).round();
                    let on = cx.motion.glide();
                    go(&b.clip, h!("Offset.Y"), on.map(|_| y + 14.0 * cx.scale), y, on, Duration::ZERO)?;
                    if let Some(old) = was {
                        self.retire(cx, old)?;
                    }
                } else if let Some(old) = was {
                    self.drop_part(&old.clip);
                    b.moves = old.moves;
                    if !tail {
                        b.scroll = old.scroll.between(0.0, b.limit());
                        glide(&b.scroller, 0.0, -(b.scroll * cx.scale).round(), None)?;
                    }
                }
                // It must be in its place before it is seen for the first time.
                b.mark(cx.scale, None)?;
                b
            }
        };
        b.paint(cx, w, true)?;
        b.middle(cx, w)?;
        Ok(Some(b))
    }

    /// `at`: the glass' target in units of the interface. `swap`: another list under the same
    /// chrome, so the list cross-fades and starts at its top, however alike the two lists are.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: Swap) -> Result<()> {
        let k = cx.scale;
        let p = px(at, k);
        if (p.w, p.h) != (self.size.w, self.size.h) {
            self.resize(cx, glass, p, w)?;
            // These are as large as the page.
            for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        // An island a little different: the new picture is there before the old one goes, so what is in both does not move.
        let soft = swap.body && matches!(w, What::Island(_)) && !cx.motion.content_in().is_zero();
        if soft {
            let new = cx.gfx.layer()?;
            self.root.Children()?.InsertAbove(&new.visual, &self.chrome.visual)?;
            let old = std::mem::replace(&mut self.chrome, new);
            fade(&self.chrome.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
            self.part_out(cx, old.visual.cast()?, true)?;
        }
        let mut out = Out::default();
        self.moves.begin(Instant::now(), cx.motion.follow());
        self.chrome.paint(at.w, at.h, k, |p| {
            let mut ui = Ui::moving(p, cx.st, cx.ctx, w, &self.moves);
            views::draw(&mut ui, w);
            out = ui.done();
        })?;
        self.moves.end();
        // What the compositor moves by itself only has to be told something new.
        let same = self.out.sprites == out.sprites;
        self.out = out;
        let pal = views::palette(cx.st, w, cx.ctx.monitor);
        self.parts(cx, &pal, soft)?;
        if !same || !self.moves.under_way() {
            self.sprites(cx, &pal)?;
        }
        let (body, side, [first, second]) = (self.body.take(), self.side.take(), std::mem::take(&mut self.kept));
        self.body = self.scrolled(cx, w, self.out.body, body, views::body, swap.body, self.out.tail, first)?;
        self.side = self.scrolled(cx, w, self.out.side, side, views::side, swap.side, false, second)?;
        if swap.body || swap.side {
            // Places have new numbers: no frame may stay on the place it had.
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        } else {
            self.stay_on(cx)?;
        }
        self.back = false;
        Ok(())
    }

    /// Take a part away. `soft`: while another one comes in its place.
    fn part_out(&mut self, cx: &Cx, v: Visual, soft: bool) -> Result<()> {
        if !soft {
            self.drop_part(&v);
            return Ok(());
        }
        let time = cx.motion.content_in();
        fade(&v, None, 0.0, time, time.mul_f32(0.5))?;
        self.gone.push((self.root.clone(), v, Instant::now() + time.mul_f32(1.5)));
        Ok(())
    }

    /// What the pointer is on may just have moved, or got another number. The light stays on it.
    fn stay_on(&mut self, cx: &Cx) -> Result<()> {
        let Some((p, was, name)) = &self.on else { return Ok(()) };
        let same = |p: Place| self.spot(p).filter(|s| s.label == *name);
        if same(*p).is_some_and(|s| s.r == *was) {
            return Ok(());
        }
        let all = |n: usize, of: fn(usize) -> Place| (0..n).map(of).filter(|p| same(*p).is_some()).collect::<Vec<_>>();
        let spots = |b: &Option<Body>| b.as_ref().map_or(0, |b| b.out.spots.len());
        let found = match p {
            _ if same(*p).is_some() => vec![*p],
            Place::Chrome(_) => all(self.out.spots.len(), Place::Chrome),
            Place::Body(_) => all(spots(&self.body), Place::Body),
            Place::Side(_) => all(spots(&self.side), Place::Side),
        };
        // Two with one name: nobody can tell which it was.
        self.hover(cx, Some(found).filter(|f| f.len() == 1).map(|f| f[0]))
    }

    fn parts(&mut self, cx: &Cx, pal: &Palette, soft: bool) -> Result<()> {
        let (k, kids) = (cx.scale, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        mark(&mut self.ring, self.out.ring, cx, ring_spring(cx.motion.follow(), !self.out.thumbs.is_empty()), &self.root, || Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent))?;
        match self.out.wave {
            Some((r, c)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.part_out(cx, w.2.visual.cast()?, soft)?;
                        }
                        let w = Wave::new(cx.gfx, r, c)?;
                        if soft {
                            fade(&w.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        }
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some(w) = self.wave.take() {
                    self.part_out(cx, w.2.visual.cast()?, soft)?;
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.part_out(cx, m.2.visual.cast()?, soft)?;
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s, pal.halo, cx.st.rtl && reads_rtl(&t))?;
                    if soft {
                        fade(&m.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                    }
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.part_out(cx, m.2.visual.cast()?, soft)?;
                }
            }
        }
        match self.out.verse.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.verse.as_ref().is_none_or(|v| v.0 != r) {
                    if let Some(v) = self.verse.take() {
                        self.part_out(cx, v.2.visual.cast()?, soft)?;
                    }
                    let v = Verse::new(cx.gfx, r)?;
                    if soft {
                        fade(&v.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                    }
                    kids.InsertAtTop(&v.visual)?;
                    self.verse = Some((r, String::new(), v));
                }
                // Another theme writes the same words anew.
                let now = format!("{t}\n{:?}", s.color);
                if let Some(v) = self.verse.as_mut().filter(|v| v.1 != now) {
                    let (on, time) = cx.motion.verse();
                    v.2.show(cx.gfx, k, &t, s, cx.st.rtl, on, time)?;
                    v.1 = now;
                }
            }
            None => {
                if let Some(v) = self.verse.take() {
                    self.part_out(cx, v.2.visual.cast()?, soft)?;
                }
            }
        }
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove.
    fn sprites(&mut self, cx: &Cx, pal: &Palette) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let edge = cx.st.edge();
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.back || self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, dot: None, badge: None });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    // What it is drawn on only reaches around its row.
                    let top = if edge.upright() { 0.0 } else { ((s.r.y - views::bar::H).max(0.0) * k).round() };
                    let r = r.offset(0.0, -top);
                    if live.dot.is_none() {
                        let around = if edge.upright() { (self.size.w * 2.0, self.size.h * 4.0) } else { (self.size.w * 4.0, views::bar::H * 2.0 * k) };
                        let f = Frame::new(cx.gfx, around, 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    d.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow().filter(|_| !self.back), cx.motion.content_in())?;
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow.
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if fresh {
                        // It stands on the edge of the screen; the mark turns around its middle.
                        let ground = if s.draw.turns() { (0.5, 0.5) } else { edge.anchor() };
                        l.visual.SetCenterPoint(Vector3 { X: r.w * ground.0, Y: r.h * ground.1, Z: 0.0 })?;
                    }
                    if fresh && s.magnify {
                        let ground = edge.anchor();
                        holder.SetCenterPoint(Vector3 { X: r.w * ground.0, Y: r.h * ground.1, Z: 0.0 })?;
                        if cx.st.cfg.bar.magnify && !cx.motion.reduced {
                            cx.lens.attach(&holder.cast()?, 92.0 * k, cx.st.cfg.bar.grows(), edge.upright())?;
                        }
                    }
                    if self.held.as_deref() != Some(&s.key) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh && !self.back))?;
                    }
                    if fresh && !first {
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        scale(&l.visual, Some(0.35), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                    }
                }
            }
            live.wear(cx, s)?;
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let out = cx.motion.popover();
        for (_, l) in old {
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, l)), _) => {
                    zoom(&l.visual, None, 0.4, out)?;
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        // New ones came in on top.
        self.raise_held()
    }
    fn raise_held(&self) -> Result<()> {
        if let Some((holder, _)) = self.held.as_ref().and_then(|k| self.sprites.get(k)?.pic.as_ref()) {
            let kids = self.above.Children()?;
            kids.Remove(holder)?;
            kids.InsertAtTop(holder)?;
        }
        Ok(())
    }
    /// Hold a sprite under the pointer, in front of the others. `at`: where along the bar its middle is.
    pub fn carry(&mut self, edge: Edge, key: &str, at: f32, k: f32) -> Result<()> {
        if self.held.as_deref() != Some(key) {
            self.held = Some(key.into());
            self.raise_held()?;
        }
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            let r = edge.slide(s.r, at - edge.turn((s.r.w, s.r.h)).0 / 2.0);
            glide(&l.0, (r.x * k).round(), (r.y * k).round(), None)?;
        }
        Ok(())
    }

    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        let Some((_, l)) = self.sprites.get(key).and_then(|l| l.pic.as_ref()) else { return Ok(()) };
        let up = |by: f32| cx.st.edge().inward(by * cx.scale);
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, up(high), cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, up(-7.0), cx.motion.bounce()),
        }
    }
    /// The pictures come out one after another, starting at the pointer. `at` is where along the page that is.
    pub fn emerge(&self, cx: &Cx, at: f32, after: Duration) -> Result<()> {
        let edge = cx.st.edge();
        let (x, y) = edge.inward(-30.0 * cx.scale);
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let Some((_, p)) = &l.pic else { continue };
            let far = (edge.turn(l.sprite.r.center_point()).0 - at).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            let (offset, from) = if edge.upright() { (h!("Offset.X"), x) } else { (h!("Offset.Y"), y) };
            go(&p.visual, offset, on.map(|_| from), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    /// The mark lies on its side while Start is open.
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        match self.sprites.values().find(|l| l.sprite.draw.turns()).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO),
            None => Ok(()),
        }
    }

    /// A place gives way under the finger and lights up from there; `None` when it is let go.
    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            _ => self.part(p).map(|b| &b.hover),
        };
        if let Some(f) = frame {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        let Some(((x, y), (r, q))) = at.zip(self.spot(p).and_then(|s| Some((s.r, s.glow?)))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = cx.st.pal.glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match self.part(p) {
            Some(b) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            None => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    /// Something painted on it is on its way.
    pub fn under_way(&self) -> bool {
        self.moves.under_way() || [&self.body, &self.side].into_iter().flatten().any(|b| b.moves.under_way())
    }
    pub fn drag_icon(&self, cx: &Cx, tile: &smooth_core::start::Tile) -> Result<DragIcon> {
        let layer = cx.gfx.layer()?;
        layer.paint(DRAG_SIZE, DRAG_SIZE, cx.scale, |p| views::start::drag_icon(&Ui::new(p, cx.st, cx.ctx, &What::Start), tile))?;
        layer.visual.SetOpacity(0.85)?;
        self.above.Children()?.InsertAtTop(&layer.visual)?;
        Ok(DragIcon { host: self.above.clone(), layer })
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// The scrolled part a place is in.
    fn part(&self, p: Place) -> Option<&Body> {
        match p {
            Place::Chrome(_) => None,
            Place::Body(_) => self.body.as_ref(),
            Place::Side(_) => self.side.as_ref(),
        }
    }
    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        for (b, place) in [(&self.body, Place::Body as fn(usize) -> Place), (&self.side, Place::Side)] {
            if let Some(b) = b.as_ref().filter(|b| b.area.contains(x, y)) {
                let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
                return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(place);
            }
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    /// Grid position including the gutters, in the same coordinates as the painted cells.
    pub fn pin_cell(&self, x: f32, y: f32) -> Option<Zone> {
        let b = self.body.as_ref().filter(|b| b.area.contains(x, y))?;
        let (x, y) = (x - b.area.x, y - b.area.y + b.scroll);
        let (i, r) = b.out.pin_cells.iter().enumerate().find(|(_, r)| r.contains(x, y))?;
        let along = (x - r.x) / r.w;
        Some(Zone::at(i, if b.rtl { 1.0 - along } else { along }, (y - r.y) / r.h))
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) | Place::Side(i) => self.part(p)?.out.spots.get(i),
        }
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(self.part(p).map_or(r, |b| r.offset(b.area.x, b.area.y - b.scroll)))
    }
    /// Whether a place can be seen, or has been scrolled away. `r` is where it is on the page.
    pub fn in_view(&self, p: Place, r: Rect) -> bool {
        self.part(p).is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above a scrolled part, the part itself, the rest.
    pub fn order(&self) -> Vec<Place> {
        let mut chrome: Vec<usize> = (0..self.out.spots.len()).collect();
        let mut all = vec![];
        // Of two parts next to each other the one comes first where a line begins, else the upper one.
        let first = |a: &Body, b: &Body| match a.area.y < b.area.bottom() && b.area.y < a.area.bottom() {
            true => (a.area.x < b.area.x) != a.rtl,
            false => a.area.y < b.area.y,
        };
        let mut parts = [(&self.body, Place::Body as fn(usize) -> Place), (&self.side, Place::Side)];
        if matches!((&self.body, &self.side), (Some(b), Some(s)) if first(s, b)) {
            parts.reverse();
        }
        for (b, place) in parts {
            let Some(b) = b else { continue };
            let (top, bottom) = chrome.into_iter().partition(|i| self.out.spots[*i].r.y < b.area.y);
            chrome = bottom;
            all.extend(Vec::into_iter(top).map(Place::Chrome).chain((0..b.out.spots.len()).map(place)));
        }
        all.extend(chrome.into_iter().map(Place::Chrome));
        all
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }
    /// How much of the scrolled part shows at once.
    pub fn view(&self) -> f32 {
        self.body.as_ref().map_or(0.0, |b| b.area.h)
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        self.on = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.label.clone())));
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.r, s.glow?))));
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback());
        // Within a list the highlight slides, across the page it does not.
        let near = |f: &Frame, r: Rect| spring.filter(|_| f.seen().is_some_and(|a| hover_neighbors(a, r)));
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = hover(cx, (self.size.w, self.size.h))?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.chrome.visual)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                let r = px(r, k);
                f.go(r, q * k, near(f, r), time)?;
            }
            Some((p, r, q)) => {
                if let Some(b) = self.part(p) {
                    let r = px(r, k);
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                }
            }
            None => {}
        }
        let on = glow.map(|g| g.0);
        // Over nothing it may only be on its way to the next one.
        let wait = if on.is_some() { Duration::ZERO } else { time.mul_f32(0.5) };
        if let Some(f) = self.hover.as_ref().filter(|_| !matches!(on, Some(Place::Chrome(_)))) {
            f.hide_after(time, wait)?;
        }
        if let Some(b) = self.body.as_ref().filter(|_| !matches!(on, Some(Place::Body(_)))) {
            b.hover.hide_after(time, wait)?;
        }
        if let Some(b) = self.side.as_ref().filter(|_| !matches!(on, Some(Place::Side(_)))) {
            b.hover.hide_after(time, wait)?;
        }
        Ok(())
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        for f in [&self.body, &self.side].into_iter().flatten().filter_map(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.glow.unwrap_or(10.0 * views::corners(cx.st))))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.st.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) | Place::Side(_) => {
                let Some(b) = (if matches!(p, Place::Side(_)) { &mut self.side } else { &mut self.body }) else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled parts into view, or where somebody writes.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        for b in [&mut self.body, &mut self.side].into_iter().flatten() {
            if let Some(r) = b.out.ring.map(|r| r.0).or(b.out.caret) {
                b.show(cx, w, r)?;
            }
        }
        Ok(())
    }
    /// Scroll to a height in the list. Returns the first app from there on.
    pub fn jump(&mut self, cx: &Cx, w: &What, y: f32) -> Result<Option<Place>> {
        let Some(b) = &mut self.body else { return Ok(None) };
        b.go(cx, w, y, cx.motion.follow().map(|s| Spring::new(s.omega, 1.0)))?;
        Ok(b.out.spots.iter().position(|s| s.r.y >= y && matches!(s.act, Act::Launch(_) | Act::AppFolder(_))).map(Place::Body))
    }
    /// Bring row `i` of the list of the day into view.
    pub fn reveal_event(&mut self, cx: &Cx, w: &What, i: usize) -> Result<()> {
        match &mut self.side {
            Some(b) => b.show(cx, w, views::day_row(b.area.w, i)),
            None => Ok(()),
        }
    }
    /// Returns whether there was anything to scroll. The list of the day scrolls when the pointer is on it,
    /// the other one from anywhere on the page.
    pub fn scroll(&mut self, cx: &Cx, w: &What, at: Option<(f32, f32)>, turn: crate::win::Wheel) -> Result<bool> {
        // A touchpad brings its own momentum. With a spring on top the list would trail behind the fingers.
        let spring = cx.motion.follow().filter(|_| !turn.fine).map(|s| Spring::new(s.omega, 1.0));
        match self.list(at) {
            Some(b) => b.go(cx, w, b.scroll + turn.distance(crate::win::wheel_lines(), b.area.h), spring).map(|_| true),
            None => Ok(false),
        }
    }
    /// So far down the list of the page, or up again, as the keys for a screenful do it.
    pub fn leaf(&mut self, cx: &Cx, w: &What, by: f32) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        match self.list(None) {
            Some(b) => b.go(cx, w, b.scroll + by, spring),
            None => Ok(()),
        }
    }
    fn list(&mut self, at: Option<(f32, f32)>) -> Option<&mut Body> {
        let side = self.side.as_mut().filter(|b| b.limit() > 0.0 && at.is_some_and(|(x, y)| b.area.contains(x, y)));
        side.or(self.body.as_mut()).filter(|b| b.limit() > 0.0)
    }
    /// The same with a finger that came down at `at`.
    pub fn finger(&mut self, cx: &Cx, w: &What, at: Option<(f32, f32)>, does: Pull) -> Result<bool> {
        match (self.list(at), does) {
            (None, _) => Ok(false),
            (Some(b), Pull::Stop) => b.stop(cx, w),
            (Some(b), Pull::By(d)) => b.go(cx, w, b.scroll + d, None).map(|_| true),
            (Some(b), Pull::Push(speed)) => b.push(cx, w, speed).map(|_| true),
        }
    }
    /// The edge a list is dragged by, if that is where the point is: how far down the mark it is held.
    pub fn edge(&self, x: f32, y: f32) -> Option<f32> {
        let b = self.body.as_ref().filter(|b| b.limit() > 0.0)?;
        let ((top, h), down) = (b.marked(), y - b.area.y);
        let on = rect(if b.rtl { b.area.x } else { b.area.right() - GRIP }, b.area.y, GRIP, b.area.h).contains(x, y);
        on.then(|| if (top..=top + h).contains(&down) { down - top } else { h / 2.0 })
    }
    /// The pointer has come to that edge, or left it.
    pub fn hold(&mut self, cx: &Cx, on: bool) -> Result<()> {
        let Some(b) = &mut self.body else { return Ok(()) };
        b.held = on;
        b.mark(cx.scale, None)?;
        fade(&b.thumb, None, on as u8 as f32, cx.motion.content_in(), Duration::ZERO)
    }
    /// Scroll until the mark is at `top`.
    pub fn drag(&mut self, cx: &Cx, w: &What, top: f32) -> Result<()> {
        let Some(b) = &mut self.body else { return Ok(()) };
        let room = (b.area.h - b.marked().1).max(1.0);
        b.go(cx, w, (top - b.area.y) / room * b.limit(), None)
    }

    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self, glass: &Glass) {
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        self.gone.iter().map(|g| g.2).min()
    }
}

pub struct Surface {
    pub what: What,
    key: views::Key,
    /// The list under the chrome changed since anyone asked: places have new numbers.
    pub swapped: bool,
    pub glass: Glass,
    pub page: Page,
    /// Pages that are fading out, and when they are gone.
    old: Vec<(What, Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
    /// Where it has come from and goes back to, if it floats.
    pub home: Rect,
    /// How round it is there, if not as round as it is itself.
    pub round: Option<f32>,
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows.
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32)) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_) | What::StartFolder(_)) {
            glass.over()?;
        }
        glass.style(style, &views::palette(cx.st, what, cx.ctx.monitor))?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let mut s =
            Surface { what: what.clone(), key: views::key(cx.st, what, cx.ctx.monitor), swapped: false, page: Page::open(cx, &glass, what)?, glass, old: vec![], rect: r, home: r, round: None };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.page.paint(cx, &s.glass, what, r, Swap::default())?;
        Ok(s)
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: views::radius(cx.st, &self.what, (r.w, r.h)) * cx.scale }
    }
    /// What it is like at `home`.
    fn small(&self, cx: &Cx) -> Shape {
        let (r, s) = (self.home, self.shape(cx, self.home));
        self.round.map_or(s, |round| Shape { rect: px(r, cx.scale), radius: round * cx.scale })
    }
    /// Where the icon of a folder of Start is on the overlay, if it can be seen.
    pub fn folder_icon(&self, id: u32) -> Option<Rect> {
        let body = self.page.body.as_ref()?;
        let index = body.out.spots.iter().position(|s| matches!(s.act, Act::StartTile(Tile::Folder(f)) if f == id))?;
        let at = Place::Body(index);
        let icon = views::start::tile_icon(self.page.place(at)?);
        self.page.in_view(at, icon).then(|| icon.offset(self.rect.x, self.rect.y))
    }
    /// Open up out of `home`.
    pub fn unfold(&mut self, cx: &Cx, home: Rect, on: Option<Spring>) -> Result<()> {
        self.home = home;
        self.glass.unfold(self.small(cx), on, cx.motion.content_out())?;
        self.page.arrive(cx, &self.glass, None, true, false)
    }
    /// It was on its way out and is wanted again. It turns round where it is.
    pub fn come_back(&mut self, cx: &Cx, r: Rect, on: Option<Spring>) -> Result<()> {
        let what = self.what.clone();
        self.glass.come_back(self.shape(cx, r), on, cx.motion.content_out())?;
        self.page.arrive(cx, &self.glass, None, true, true)?;
        self.update(cx, &what, r, topic::ALL, on)
    }
    /// Go back in there.
    pub fn fold(&self, cx: &Cx) -> Result<()> {
        self.page.leave(cx.motion.content_out())?;
        self.glass.fold(self.small(cx), cx.motion.retreat(), cx.motion.fold())
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u64, spring: Option<Spring>) -> Result<()> {
        let key = views::key(cx.st, what, cx.ctx.monitor);
        let mut change = views::change(&self.key, &key);
        let was = std::mem::replace(&mut self.what, what.clone());
        let other = was != *what;
        // The apps are on both, in the same place.
        let (side, both) = (views::hold(cx.st, what), [&was, what].iter().all(|w| views::hold(cx.st, w).is_some()));
        // The words of a bubble that stays where it is simply change.
        let stays = matches!(what, What::Tip(_)) && (self.rect.cx() - r.cx()).abs() < 1.0 && self.rect.y == r.y;
        if change == views::Change::InPlace && other && !stays && !views::flows(&was, what) {
            change = views::Change::Page;
        }
        // A panel has its colour from the start, and keeps it until it is nearly back in its island.
        let into = cx.motion.content_in();
        let (time, after) = if matches!(what, What::Island(_)) { (into, into) } else { (into / 2, Duration::ZERO) };
        self.glass.dye(&views::palette(cx.st, what, cx.ctx.monitor), time, after)?;
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        if change == views::Change::Content {
            // The chrome is painted again where it stands; only the list cross-fades.
            let (body, side) = views::lists(&self.key, &key);
            self.key = key;
            self.swapped = true;
            self.page.paint(cx, &self.glass, what, r, Swap { body, side })?;
        } else if change == views::Change::Page {
            self.key = key;
            let ring = self.page.ring.as_ref().and_then(|f| f.at());
            // It may not even have gone yet.
            let still = self.old.iter().position(|o| o.0 == *what).map(|i| self.old.remove(i).1);
            let seen = still.is_some();
            let mut next = match still {
                Some(mut p) => {
                    p.remove(&self.glass);
                    p.rest()?;
                    p.enter(&self.glass)?;
                    p
                }
                None => Page::open(cx, &self.glass, what)?,
            };
            let to = px(r, cx.scale);
            let mut fill = || -> Result<()> {
                if both {
                    next.adopt(&mut self.page)?;
                    next.resize(cx, &self.glass, to, what)?;
                }
                // The selection frame crosses over from the old page.
                if let Some(at) = ring {
                    let f = Frame::new(cx.gfx, (to.w, to.h), (2.0 * cx.scale).round(), views::palette(cx.st, what, cx.ctx.monitor).accent)?;
                    f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
                    next.root.Children()?.InsertAtTop(&f.visual)?;
                    next.resize(cx, &self.glass, to, what)?;
                    next.ring = Some(f);
                }
                next.paint(cx, &self.glass, what, r, Swap::default())
            };
            // Half a page must not stay behind.
            fill().inspect_err(|_| next.remove(&self.glass))?;
            let out = cx.motion.content_out();
            // The pages change places even if they do not move: one of them would stay for good.
            let entered = next.arrive(cx, &self.glass, side, !both, seen);
            let page = std::mem::replace(&mut self.page, next);
            let left = page.leave(out);
            self.old.push((was, page, Instant::now() + out));
            entered.and(left)?;
        } else if sized || other || dirty & views::topics(cx.st, what) != 0 {
            self.page.paint(cx, &self.glass, what, r, Swap::default())?;
        }
        self.rect = r;
        self.glass.move_to(self.shape(cx, r), spring)
    }
    /// The next picture of what is on its way.
    pub fn step(&mut self, cx: &Cx) -> Result<()> {
        if !self.page.under_way() {
            return Ok(());
        }
        self.repaint(cx)
    }
    /// Painted again where it is, for something nobody else shows.
    pub fn repaint(&mut self, cx: &Cx) -> Result<()> {
        let (what, r) = (self.what.clone(), self.rect);
        self.page.paint(cx, &self.glass, &what, r, Swap::default())
    }
    /// Colours or sizes changed: start over, without a transition.
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, &views::palette(cx.st, &self.what, cx.ctx.monitor))?;
        for (_, p, _) in self.old.drain(..) {
            p.remove(&self.glass);
        }
        let mut next = Page::new(cx, &self.glass)?;
        // What has changed the colours may still be on its way.
        next.moves = std::mem::take(&mut self.page.moves);
        next.kept = [&mut self.page.body, &mut self.page.side].map(|b| b.as_mut().map(|b| std::mem::take(&mut b.moves)));
        let mut fill = || -> Result<()> {
            next.paint(cx, &self.glass, &self.what, self.rect, Swap::default())?;
            for (b, old) in [(&mut next.body, &self.page.body), (&mut next.side, &self.page.side)] {
                if let (Some(b), Some(old)) = (b, old) {
                    b.resume(cx, &self.what, old.scroll)?;
                }
            }
            Ok(())
        };
        // Half a page must not stay behind.
        fill().inspect_err(|_| next.remove(&self.glass))?;
        std::mem::replace(&mut self.page, next).remove(&self.glass);
        Ok(())
    }
    /// It is gone, but what is painted may be of use again.
    pub fn end(self, shelf: &Pages) {
        self.page.put_away(&self.glass, self.what, shelf);
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    pub fn tick(&mut self, now: Instant, shelf: &Pages) -> Option<Instant> {
        for (w, p, _) in self.old.extract_if(.., |o| now >= o.2) {
            p.put_away(&self.glass, w, shelf);
        }
        let a = self.glass.tick(now).ok().flatten();
        let b = self.page.tick(now);
        self.old.iter().map(|o| o.2).chain(a).chain(b).min()
    }
}

fn hover_neighbors(a: Rect, r: Rect) -> bool {
    // Rounding both edges in px can give equal logical slots widths one pixel apart.
    let dx = (a.cx() - r.cx()).abs();
    let dy = (a.cy() - r.cy()).abs();
    (a.w - r.w).abs() <= 1.0 && dx.min(dy) < 1.0 && dx.hypot(dy) < r.w.max(r.h) * 1.6
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_conversation_keeps_its_place() {
        // At the end a new message pushes the others up.
        assert_eq!((from_end(400.0, 400.0, 460.0), from_end(380.0, 400.0, 460.0)), (0.0, 20.0));
        // Older ones come in above what is seen, new ones below it.
        assert_eq!((from_end(30.0, 400.0, 900.0), from_end(200.0, 400.0, 460.0)), (370.0, 260.0));
        // There is less of it now.
        assert_eq!((from_end(30.0, 400.0, 100.0), from_end(0.0, 0.0, 0.0)), (100.0, 0.0));
    }
    #[test]
    fn tray_hover_slides_in_both_directions_at_110_dpi() {
        let [a, b, c] = [5.0, 37.0, 69.0].map(|x| px(rect(x, 0.0, 32.0, 32.0), 110.0 / 96.0));
        for (from, to) in [(a, b), (b, a), (b, c), (c, b)] {
            assert!(hover_neighbors(from, to));
        }
        assert!(!hover_neighbors(a, c));
        assert!(!hover_neighbors(a, b.offset(0.0, 2.0)));
        assert!(!hover_neighbors(a, rect(b.x, b.y, a.w + 2.0, b.h)));
    }
    #[test]
    fn strips_meet_without_sharing_a_pixel() {
        for screen in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            for size in [0.88, 1.0, 1.14, 1.3] {
                let k: f32 = screen * size;
                for i in 0..20 {
                    let (y, h) = strip(i, 1e5, k);
                    let next = strip(i + 1, 1e5, k).0;
                    assert_eq!((y * k).round() + (h * k).ceil(), (next * k).round(), "strip {i} at {k}");
                    assert!(((y * k) - (y * k).round()).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn ring_skips_glide_when_live_thumbnails_are_present() {
        let s = Some(Spring::new(18.0, 0.9));
        assert_eq!(ring_spring(s, false), s);
        assert_eq!(ring_spring(s, true), None);
        assert_eq!(ring_spring(None, false), None);
        assert_eq!(ring_spring(None, true), None);
    }
}
