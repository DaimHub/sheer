//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Act, Field, State, What};
use crate::ui::{draw_sprite, Ctx, Drawn, Moves, Out, Spot, Sprite, Ui};
use crate::views::{self, topic};
use smooth_compose::glass::{fade, fade_late, go, put, scale, zoom};
use smooth_compose::light::Look;
use smooth_compose::parts::{glide, push, soft_edges, Caret, Frame, Lens, Marquee, Verse, Wave};
use smooth_compose::play;
use smooth_compose::reading::reads_rtl;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Light, Shape};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Edge;
use smooth_core::shelf::Shelf;
use smooth_core::start::{Target, Tile, Zone};
use smooth_core::{rect, Between, Rect};
use smooth_motion::{Motion, Spring};
use std::cell::Cell;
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
        let _ = take_out(&self.host, &self.layer.visual);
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

/// Take a part out of what it is in. Windows takes a container apart once nobody holds it any more, with all that is in it, however deep. What is
/// free by that does not have to be taken out.
fn take_out(host: &ContainerVisual, part: &impl Interface) -> Result<()> {
    let part = part.cast::<Visual>()?;
    match part.Parent() {
        Ok(_) => host.Children()?.Remove(&part),
        Err(_) => Ok(()),
    }
}

/// A scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    draw: fn(&mut Ui, &What),
    clip: ContainerVisual,
    scroller: ContainerVisual,
    strips: BTreeMap<i32, Layer>,
    /// Only during a drag. The tile and its label travel together in the scroller.
    pins: HashMap<Tile, (Layer, Rect, bool)>,
    light: Light,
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

impl Drop for Body {
    /// What fades at the ends of a list goes by how far that has scrolled, so each strip holds on to what holds it. Nobody else would ever
    /// part them, and all that is painted there would stay in memory. Whatever else is on it stays until its own time is over, such as the
    /// light where somebody has just clicked.
    fn drop(&mut self) {
        for l in self.strips.values() {
            let _ = take_out(&self.scroller, &l.visual);
        }
    }
}

/// What shows where the pointer is: a light in the colour that can be seen there, or a frame in a contrast theme.
fn look(cx: &Cx, light: Color) -> Look {
    match cx.st.pal.edge {
        Some(_) => ((2.0 * cx.scale).round(), light.alpha(1.0)),
        None => (0.0, light),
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
        let light = Light::new(cx.gfx, (a.w, total * k))?;
        scroller.Children()?.InsertAtTop(&light.visual)?;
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
            light,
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
        self.light.leave(None, Duration::ZERO, Instant::now())?;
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
        // What only comes into view shows the same moment as what is there already.
        if again {
            self.moves.begin(Instant::now(), cx.motion.follow());
        }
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
                    self.soften(cx, l, top)?;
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
    /// The strip that begins `top` pixels down fades where the list goes on beyond what is to be seen of it.
    fn soften(&self, cx: &Cx, l: &Layer, top: f32) -> Result<()> {
        let k = cx.scale;
        if self.limit() > 0.0 {
            soft_edges(cx.gfx, l, &self.scroller.cast()?, top, self.area.h * k, self.total * k, 26.0 * k)
        } else {
            l.visual.SetBrush(l.brush())
        }
    }
    /// It is longer now, or shorter, and what is seen stays where it is.
    fn stretch(&mut self, cx: &Cx, total: f32) -> Result<()> {
        let k = cx.scale;
        self.total = total;
        let all = (self.area.w * k, total * k);
        self.light.spread(all, (0.0, 0.0), Instant::now())?;
        for f in [&self.ring, &self.focus].into_iter().flatten() {
            f.spread(all)?;
        }
        // What is painted stays. Only what fades at the end is somewhere else now.
        for (i, l) in &self.strips {
            self.soften(cx, l, (strip(*i, total, k).0 * k).round())?;
        }
        let to = self.scroll.min(self.limit());
        if to != self.scroll {
            self.scroll = to;
            glide(&self.scroller, 0.0, -(to * k).round(), cx.motion.glide())?;
        }
        self.mark(k, None)
    }
    /// All of it from some row on is `by` further down now than it was with the list at `was`, and what is seen of that stays where it is.
    /// So does the light on it.
    fn lift(&mut self, cx: &Cx, w: &What, was: f32, by: f32) -> Result<()> {
        let to = (was + by).between(0.0, self.limit());
        let k = cx.scale;
        self.light.spread((self.area.w * k, self.total * k), (0.0, (to * k).round() - (was * k).round()), Instant::now())?;
        self.scroll = to;
        self.paint(cx, w, false)?;
        self.settle(k)
    }
    /// Put it once more where it has scrolled to, and what glides on it where that belongs.
    fn settle(&self, k: f32) -> Result<()> {
        glide(&self.scroller, 0.0, -(self.scroll * k).round(), None)?;
        self.mark(k, None)?;
        self.light.settle(Instant::now())?;
        [&self.ring, &self.focus].into_iter().flatten().try_for_each(Frame::settle)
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
    /// Where the picture was sent, and whether it was put there at once.
    sent: Cell<Option<((f32, f32), bool)>>,
    dot: Option<Frame>,
    /// On the picture, and a part of it, so it grows and hops along. Painted apart, for it reaches over the edge.
    badge: Option<Layer>,
}
impl Live {
    /// Move the picture to a place, on a spring or at once. If it is there already, or on its way, it does not set out again: a page
    /// is painted for many reasons, and few of them have to do with where things are.
    fn send(&self, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
        let Some((holder, _)) = &self.pic else { return Ok(()) };
        if self.sent.get().is_some_and(|(to, put)| to == (x, y) && (put || on.is_some())) {
            return Ok(());
        }
        self.sent.set(None);
        glide(holder, x, y, on)?;
        self.sent.set(Some(((x, y), on.is_none())));
        Ok(())
    }
    /// Put it where it belongs once more, wherever it has got to.
    fn settle(&self) -> Result<()> {
        self.dot.as_ref().map_or(Ok(()), Frame::settle)?;
        self.sent.take().map_or(Ok(()), |((x, y), _)| self.send(x, y, None))
    }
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
/// The light glides over a gap as wide as that, however small the buttons are.
const NEAR: f32 = 64.0;

/// Which of the scrolled parts shows something else now.
#[derive(Clone, Copy, Default)]
struct Swap {
    body: bool,
    side: bool,
}

/// On its way out: from where to take it, and when. A list stays whole until then.
struct Gone {
    host: ContainerVisual,
    part: Visual,
    at: Instant,
    _list: Option<Body>,
}
impl Gone {
    fn new(host: &ContainerVisual, part: Visual, time: Duration) -> Gone {
        Gone { host: host.clone(), part, at: Instant::now() + time, _list: None }
    }
    fn remove(&self) -> Result<()> {
        take_out(&self.host, &self.part)
    }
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
    light: Light,
    /// What the pointer is on, what that is called, and where it is among the others.
    on: Option<(Place, String, Rect)>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    verse: Option<(Rect, String, Verse)>,
    sprites: HashMap<String, Live>,
    gone: Vec<Gone>,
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
        let light = Light::new(cx.gfx, (0.0, 0.0))?;
        root.Children()?.InsertAtTop(&light.visual)?;
        let page = Page {
            root,
            above,
            chrome,
            size: Rect::default(),
            body: None,
            side: None,
            light,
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
        self.gone.drain(..).try_for_each(|g| g.remove())?;
        self.light.leave(None, Duration::ZERO, Instant::now())?;
        let kids = self.root.Children()?;
        for f in [self.ring.take(), self.focus.take()].into_iter().flatten() {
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

    /// The page gets another size but hangs on the same point of the glass. So that the pictures and the light stay where they are to
    /// be seen, they get another place on it.
    fn resize(&mut self, cx: &Cx, glass: &Glass, to: Rect, w: &What) -> Result<()> {
        let ((ax, ay), k) = (glass.anchor(), cx.scale);
        let side = views::hold(cx.st, w).unwrap_or(ax);
        let (dx, dy) = ((to.w - self.size.w) * side / k, (to.h - self.size.h) * ay / k);
        for l in self.sprites.values_mut() {
            l.sprite.r = l.sprite.r.offset(dx, dy);
            let r = px(l.sprite.r, k);
            l.send(r.x, r.y, None)?;
        }
        self.light.spread((to.w, to.h), (dx * k, dy * k), Instant::now())?;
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
        let gone = Gone::new(&self.root, old.clip.cast()?, out);
        self.gone.push(Gone { _list: Some(old), ..gone });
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
                } else if let Some(mut old) = was {
                    self.drop_part(&old.clip);
                    b.moves = std::mem::take(&mut old.moves);
                    b.light.take_over(&old.light)?;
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
            for f in [self.ring.take(), self.focus.take()].into_iter().flatten() {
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
        let scroll = body.as_ref().filter(|_| !swap.body && matches!(w, What::Settings(_))).map(|b| b.scroll);
        self.body = self.scrolled(cx, w, self.out.body, body, views::body, swap.body, self.out.tail, first)?;
        self.side = self.scrolled(cx, w, self.out.side, side, views::side, swap.side, false, second)?;
        if let Some(scroll) = scroll {
            self.keep_place(cx, w, scroll)?;
        }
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
        self.gone.push(Gone::new(&self.root, v, time.mul_f32(1.5)));
        Ok(())
    }

    /// What the pointer is on may just have moved, or got another number. The light stays on it.
    fn stay_on(&mut self, cx: &Cx) -> Result<()> {
        let Some((p, name, r)) = &self.on else { return Ok(()) };
        self.hover(cx, self.by_now(*p, name, *r))
    }
    /// Which one that is by now: it is still called the same, whatever has come or gone around it. Of two with one name it is the one that
    /// has only gone up or down. If that does not tell them apart either, nobody can say which it was.
    pub fn by_now(&self, p: Place, name: &str, was: Rect) -> Option<Place> {
        let same = |p: &Place| self.spot(*p).filter(|s| s.label == name);
        if same(&p).is_some() {
            return Some(p);
        }
        let spots = |b: &Option<Body>| b.as_ref().map_or(0, |b| b.out.spots.len());
        let (n, of) = match p {
            Place::Chrome(_) => (self.out.spots.len(), Place::Chrome as fn(usize) -> Place),
            Place::Body(_) => (spots(&self.body), Place::Body as _),
            Place::Side(_) => (spots(&self.side), Place::Side as _),
        };
        let mut all: Vec<Place> = (0..n).map(of).filter(|p| same(p).is_some()).collect();
        if all.len() > 1 {
            all.retain(|p| same(p).is_some_and(|s| (s.r.x, s.r.w, s.r.h) == (was.x, was.w, was.h)));
        }
        Some(all).filter(|a| a.len() == 1).map(|a| a[0])
    }
    /// In the settings a click may bring a row, or take one away, above what was clicked. That stays under the pointer all the same, so
    /// that whoever clicks on one after the other does not have to look for each of them again. `scroll`: how far down the list was.
    fn keep_place(&mut self, cx: &Cx, w: &What, scroll: f32) -> Result<()> {
        let Some((p @ Place::Body(_), name, was)) = &self.on else { return Ok(()) };
        let by = self.by_now(*p, name, *was).and_then(|p| self.spot(p)).map_or(0.0, |s| s.r.y - was.y);
        match &mut self.body {
            Some(b) if by != 0.0 => b.lift(cx, w, scroll, by),
            _ => Ok(()),
        }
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
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, sent: Cell::new(None), dot: None, badge: None });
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
                    let changed = live.sprite.draw != s.draw || (live.sprite.r.w, live.sprite.r.h) != (s.r.w, s.r.h);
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
                    if fresh || changed {
                        // It stands on the edge of the screen; the mark turns around its middle. One can take the place of the other.
                        let at = |ground: (f32, f32)| Vector3 { X: r.w * ground.0, Y: r.h * ground.1, Z: 0.0 };
                        l.visual.SetCenterPoint(at(if s.draw.turns() { (0.5, 0.5) } else { edge.anchor() }))?;
                        if s.magnify {
                            holder.SetCenterPoint(at(edge.anchor()))?;
                        }
                        if s.draw.turns() || live.sprite.draw.turns() {
                            put(&l.visual, h!("RotationAngleInDegrees"), if s.draw.turns() && self.turned { 90.0 } else { 0.0 })?;
                        }
                    }
                    if fresh && s.magnify && cx.st.cfg.bar.magnify && !cx.motion.reduced {
                        cx.lens.attach(&holder.cast()?, 92.0 * k, cx.st.cfg.bar.grows(), edge.upright())?;
                    }
                    if self.held.as_deref() != Some(&s.key) {
                        live.send(r.x, r.y, cx.motion.follow().filter(|_| !fresh && !self.back))?;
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
            self.gone.push(Gone::new(&self.above, v, out));
        }
        self.out.sprites = list;
        // New ones came in on top.
        self.raise_held()
    }
    /// After the screen was off: what got stuck on its way is put where it belongs. A list that a finger has pushed goes on.
    pub fn settle(&self, k: f32) -> Result<()> {
        self.sprites.values().filter(|l| self.held.as_deref() != Some(&l.sprite.key)).try_for_each(Live::settle)?;
        self.light.settle(Instant::now())?;
        [&self.ring, &self.focus].into_iter().flatten().try_for_each(Frame::settle)?;
        let rests = |b: &&Body| b.pushed.is_none_or(|p| p.0.elapsed().as_secs() > 2);
        [&self.body, &self.side].into_iter().flatten().filter(rests).try_for_each(|b| b.settle(k))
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
        let Some(l) = self.sprites.get(key) else { return Ok(()) };
        let r = edge.slide(l.sprite.r, at - edge.turn((l.sprite.r.w, l.sprite.r.h)).0 / 2.0);
        l.send((r.x * k).round(), (r.y * k).round(), None)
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
        let by = if at.is_some() { 2.0 * k } else { 0.0 };
        self.part(p).map_or(&self.light, |b| &b.light).squeeze(by, cx.motion.feedback(), Instant::now())?;
        let time = cx.motion.bloom();
        let Some(((x, y), (r, q, c))) = at.zip(self.spot(p).and_then(|s| Some((s.r, s.glow?, s.light)))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match self.part(p) {
            Some(b) => (b.scroller.clone(), b.light.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            None => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push(Gone::new(&host, v.cast()?, time));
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
    /// Whether that is on the music of the bar: on the part that leads to the player, or on whatever lies there. Pointing at it brings
    /// its keys, so all of them count, also the one that has nothing to do just now because no song follows. Otherwise they would go from
    /// under the pointer that has brought them, and come back, for as long as it stays.
    pub fn on_music(&self, p: Place) -> bool {
        let Some((x, y)) = self.spot(p).map(|s| s.r.center_point()) else { return false };
        matches!(p, Place::Chrome(i) if self.out.spots[..=i].iter().any(|s| matches!(s.act, Act::Toggle(What::Player)) && s.r.contains(x, y)))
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

    /// The light on what lies around, and on each of the parts that scroll.
    fn lights(&self) -> [Option<&Light>; 3] {
        [Some(&self.light), self.body.as_ref().map(|b| &b.light), self.side.as_ref().map(|b| &b.light)]
    }
    /// The pointer is on this now. There is one light for all that can be pointed at, and only here it is sent somewhere.
    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        self.hover_at(cx, p, Instant::now())
    }
    fn hover_at(&mut self, cx: &Cx, p: Option<Place>, now: Instant) -> Result<()> {
        self.on = p.and_then(|p| self.spot(p).map(|s| (p, s.label.clone(), s.r)));
        let (k, on) = (cx.scale, cx.motion.feedback());
        let part = |p: Place| match p {
            Place::Chrome(_) => 0,
            Place::Body(_) => 1,
            Place::Side(_) => 2,
        };
        let lit = p.and_then(|p| self.spot(p).and_then(|s| Some((part(p), px(s.r, k), s.glow? * k, look(cx, s.light)))));
        // Over nothing it may only be on its way to the next one.
        let wait = if lit.is_some() { Duration::ZERO } else { cx.motion.linger() };
        for (i, light) in self.lights().into_iter().enumerate() {
            match (light, lit) {
                (Some(l), Some((at, r, q, look))) if at == i => l.go(cx.gfx, r, q, look, NEAR * k, on, now)?,
                (Some(l), _) => l.leave(on, wait, now)?,
                (None, _) => {}
            }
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
        for g in self.gone.extract_if(.., |g| now >= g.at) {
            let _ = g.remove();
        }
        self.gone.iter().map(|g| g.at).min()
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
    /// Close up along the bar until nothing is left, at the point `at` of its length. Only the glass moves: what is on it stands still
    /// while the ends close over it, and has faded before the glass is narrow.
    pub fn vanish(&self, cx: &Cx, at: f32) -> Result<()> {
        let (g, p, edge) = (&self.glass, &self.page, cx.st.edge());
        let (r, (_, across)) = (g.target().rect, edge.turn(g.anchor()));
        let (ax, ay) = edge.turn((at, across));
        g.set_anchor(ax, ay)?;
        [&p.root, &p.above].into_iter().try_for_each(|v| g.pin(v, p.size.w, p.size.h, ax, false))?;
        fade_late(&p.root, 0.0, cx.motion.popover(), Duration::ZERO)?;
        // The glass does not cover this.
        fade(&p.above, None, 0.0, cx.motion.content_out(), Duration::ZERO)?;
        g.vanish(edge.turn((0.0, edge.turn((r.w, r.h)).1)), cx.motion.retreat(), cx.motion.vanishing())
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
                    b.light.take_over(&old.light)?;
                }
            }
            next.light.take_over(&self.page.light)?;
            next.on = self.page.on.take();
            next.stay_on(cx)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{lots, paint, screen, state};
    #[test]
    fn a_conversation_keeps_its_place() {
        // At the end a new message pushes the others up.
        assert_eq!((from_end(400.0, 400.0, 460.0), from_end(380.0, 400.0, 460.0)), (0.0, 20.0));
        // Older ones come in above what is seen, new ones below it.
        assert_eq!((from_end(30.0, 400.0, 900.0), from_end(200.0, 400.0, 460.0)), (370.0, 260.0));
        // There is less of it now.
        assert_eq!((from_end(30.0, 400.0, 100.0), from_end(0.0, 0.0, 0.0)), (100.0, 0.0));
    }
    /// A screen with room for some apps on its bar.
    fn around() -> Ctx {
        Ctx { apps: 10, monitor: 1, ..screen(1080.0) }
    }
    /// Where the light can be seen at that moment, how round it is there, and how much of it shows.
    fn lit(p: &Page, now: Instant) -> Vec<(Rect, f32, f32)> {
        p.lights().into_iter().flatten().flat_map(|l| l.seen(now)).filter(|l| l.2 > 0.02).collect()
    }
    fn alike(a: (Rect, f32, f32), b: (Rect, f32, f32)) -> bool {
        let all = |(r, q, o): (Rect, f32, f32)| [r.x, r.y, r.w, r.h, q, o * 100.0];
        all(a).into_iter().zip(all(b)).all(|(a, b)| (a - b).abs() < 0.1)
    }
    /// Somebody moves the pointer about on everything there is, slowly and in haste. In the very moment when it gets somewhere else nothing
    /// that can be seen of the light changes: it does not come up at once, nor goes out, nor is it in another place. After a while
    /// it is on what is pointed at, as large and as round as that, and nowhere else.
    #[test]
    fn the_light_never_jumps() {
        paint(|easel| {
            use crate::state::{Page as Topic, Quick};
            use smooth_core::config::Island;
            let mut below = lots();
            let (gfx, st) = (easel.gfx(), crate::render::full(Default::default()));
            let (lens, shelf, style) = (Lens::new(gfx).unwrap(), Pages::new(ROOM), GlassStyle::new(smooth_compose::glass::Backdrop::Solid, 1.0));
            let islands = [Island::Apps, Island::Status, Island::Tray, Island::Cpu].map(What::Island);
            let panels = [
                What::Top,
                What::Start,
                What::Home,
                What::Clips,
                What::Mail,
                What::Memos,
                What::Calendar,
                What::Player,
                What::Quick(Quick::Main),
                What::Settings(Topic::Look),
                What::Settings(Topic::Bar),
            ];
            let (mut moved, mut dark) = (0, 0);
            for (what, scale) in islands.into_iter().chain(panels).flat_map(|w| [(w.clone(), 1.0), (w, 1.5)]) {
                easel.breathe();
                let cx = Cx { gfx, st: &st, motion: Motion::default(), ctx: around(), scale, lens: &lens, shelf: &shelf };
                let (w, h) = views::size(&st, &gfx.shared, cx.ctx, &what);
                let mut s = Surface::new(&cx, &style, (1920.0, 1080.0), &what, rect(0.0, 0.0, w, h), (0.5, 1.0)).unwrap();
                let (places, mut now, mut i) = (s.page.order(), Instant::now(), 0);
                if places.is_empty() {
                    continue;
                }
                for step in 0..200 {
                    now += Duration::from_millis([2, 7, 16, 40, 90, 400][below(6)]);
                    i = match below(4) {
                        0 => below(places.len()),
                        1 => i,
                        _ => (i + 1) % places.len(),
                    };
                    let p = (below(6) > 0).then_some(places[i]);
                    let was = lit(&s.page, now);
                    s.page.hover_at(&cx, p, now).unwrap();
                    let is = lit(&s.page, now);
                    assert!(was.len() == is.len() && was.iter().all(|a| is.iter().any(|b| alike(*a, *b))), "{what:?} at {scale}, step {step}: {was:?} becomes {is:?}");
                    let to = p.and_then(|p| s.page.spot(p)).and_then(|s| Some((px(s.r, scale), s.glow? * scale)));
                    let there = lit(&s.page, now + Duration::from_millis(500));
                    match to {
                        Some((r, q)) => {
                            assert!(there.len() == 1 && alike(there[0], (r, q.min(r.w / 2.0).min(r.h / 2.0), 1.0)), "{what:?} at {scale}, step {step}: {there:?} instead of {r:?} {q}");
                            moved += 1;
                        }
                        None => {
                            assert!(there.is_empty(), "{what:?} at {scale}, step {step}: nothing is pointed at, and there is light on {there:?}");
                            dark += 1;
                        }
                    }
                }
            }
            assert!(moved > 2000 && dark > 500, "{moved} {dark}");
        });
    }
    /// From each sign of the status bar to the next one, whatever they are and however they stand together: the same light glides there,
    /// and is never less than whole.
    #[test]
    fn the_light_glides_along_the_status_bar() {
        paint(|easel| {
            use smooth_core::config::Isles;
            use smooth_core::signs::Sign;
            let (gfx, mut st) = (easel.gfx(), crate::render::full(Default::default()));
            let (lens, shelf, style) = (Lens::new(gfx).unwrap(), Pages::new(ROOM), GlassStyle::new(smooth_compose::glass::Backdrop::Solid, 1.0));
            st.cfg.bar.status_bar = true;
            let mut pairs = 0;
            for (isles, scale) in Isles::ALL.iter().flat_map(|i| [(*i, 1.0), (*i, 1.5)]) {
                easel.breathe();
                st.cfg.status.isles = isles;
                for signs in [[Sign::ALL[..6].to_vec(), vec![], Sign::ALL[6..].to_vec()], [vec![], Sign::ALL.to_vec(), vec![]]] {
                    st.cfg.status.signs = signs;
                    let cx = Cx { gfx, st: &st, motion: Motion::default(), ctx: around(), scale, lens: &lens, shelf: &shelf };
                    let r = views::top::place(&st, 1920.0);
                    let mut s = Surface::new(&cx, &style, (1920.0, 1080.0), &What::Top, r, (0.5, 0.0)).unwrap();
                    let mut all: Vec<_> = s.page.order().into_iter().filter_map(|p| s.page.spot(p).filter(|s| s.glow.is_some()).map(|s| (p, s.r))).collect();
                    all.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
                    assert!(all.len() > 8, "{} at {isles:?}", all.len());
                    let mut now = Instant::now();
                    for (a, b) in all.iter().zip(&all[1..]).filter(|(a, b)| b.1.x - a.1.right() < 40.0) {
                        assert!(b.1.x >= a.1.right() - 0.01, "at {isles:?} the light of one reaches over the next: {:?} {:?}", a.1, b.1);
                        for (from, to) in [(a, b), (b, a)] {
                            now += Duration::from_secs(1);
                            s.page.hover_at(&cx, Some(from.0), now).unwrap();
                            now += Duration::from_secs(1);
                            s.page.hover_at(&cx, Some(to.0), now).unwrap();
                            for ms in (0..400).step_by(20) {
                                let seen = lit(&s.page, now + Duration::from_millis(ms));
                                assert!(seen.len() == 1 && seen[0].2 > 0.99, "from {:?} to {:?} at {isles:?}, after {ms} ms: {seen:?}", from.1, to.1);
                            }
                            pairs += 1;
                        }
                    }
                }
            }
            assert!(pairs > 100, "{pairs}");
        });
    }
    /// Buttons are put on the island of the date one after the other, and taken off it again. Each brings a row above all of them, and all
    /// the same the one that was clicked stays under the pointer, with the light on it.
    #[test]
    fn what_was_clicked_in_the_settings_stays_under_the_pointer() {
        paint(|easel| {
            use crate::state::Page as Topic;
            use smooth_core::config::Piece;
            let (gfx, mut st) = (easel.gfx(), crate::render::full(Default::default()));
            let (lens, shelf, style) = (Lens::new(gfx).unwrap(), Pages::new(ROOM), GlassStyle::new(smooth_compose::glass::Backdrop::Solid, 1.0));
            for scale in [1.0, 1.5] {
                let what = What::Settings(Topic::Date);
                let mut s = None::<Surface>;
                st.cfg.date = Default::default();
                let mut lifted = 0;
                for (n, (p, on)) in Piece::buttons().take(4).flat_map(|p| [(p, true), (p, false), (p, true)]).enumerate() {
                    let cx = Cx { gfx, st: &st, motion: Motion::default(), ctx: around(), scale, lens: &lens, shelf: &shelf };
                    let r = rect(400.0, 100.0, 940.0, 620.0);
                    let s = s.get_or_insert_with(|| Surface::new(&cx, &style, (1920.0, 1080.0), &what, r, (0.5, 1.0)).unwrap());
                    // The one among the buttons, not the row it gets.
                    let name = views::pieces::name(p);
                    let at = |s: &Surface| s.page.order().into_iter().rev().find(|q| s.page.spot(*q).is_some_and(|s| s.label == name)).unwrap();
                    let chip = at(s);
                    let place = s.page.spot(chip).unwrap().r;
                    s.page.body.as_mut().unwrap().show(&cx, &what, place).unwrap();
                    s.page.hover_at(&cx, Some(chip), Instant::now() - Duration::from_secs(2)).unwrap();
                    let scroll = |s: &Surface| s.page.body.as_ref().unwrap().scroll;
                    let (was, from) = (s.page.place(chip).unwrap(), scroll(s));
                    let lamp = |s: &Surface| lit(&s.page, Instant::now())[0].0.y - (scroll(s) * scale).round();
                    let shone = lamp(s);
                    st.cfg.date.bring(p, on);
                    let cx = Cx { gfx, st: &st, motion: Motion::default(), ctx: around(), scale, lens: &lens, shelf: &shelf };
                    s.update(&cx, &what, r, topic::ALL, None).unwrap();
                    // The rows are on their way for a while, and somebody may click again before they are there.
                    let until = Instant::now() + Duration::from_millis(if n % 3 == 1 { 40 } else { 600 });
                    loop {
                        easel.breathe();
                        let now = s.page.place(at(s)).unwrap();
                        assert!((now.y - was.y).abs() < 0.01 && now.x == was.x, "{p:?} {on} at {scale}: {was:?} becomes {now:?}");
                        assert!((lamp(s) - shone).abs() < 1.51, "{p:?} {on} at {scale}: the light is {} away", lamp(s) - shone);
                        assert_eq!(s.page.on.as_ref().map(|o| o.0), Some(at(s)));
                        if !s.page.under_way() || Instant::now() > until {
                            break;
                        }
                        s.step(&cx).unwrap();
                    }
                    lifted += (n % 3 == 0 && scroll(s) != from) as usize;
                }
                assert_eq!(lifted, 4, "at {scale}");
            }
        });
    }
    /// The bar grows, a list gets shorter, the colours change, all of that under the pointer: what is lit stays lit wherever it gets to,
    /// and the light goes along. Where it has gone, the light goes out.
    #[test]
    fn the_light_stays_on_what_is_pointed_at() {
        paint(|easel| {
            use crate::state::Page as Topic;
            use smooth_core::config::Island;
            let mut below = lots();
            let (gfx, mut st) = (easel.gfx(), crate::render::full(Default::default()));
            let (lens, shelf, style) = (Lens::new(gfx).unwrap(), Pages::new(ROOM), GlassStyle::new(smooth_compose::glass::Backdrop::Solid, 1.0));
            let (tasks, clips) = (st.tasks.clone(), st.clips.clone());
            let (mut kept, mut gone) = (0, 0);
            for (what, scale) in [What::Island(Island::Apps), What::Clips, What::Settings(Topic::Look), What::Home].into_iter().flat_map(|w| [(w.clone(), 1.0), (w, 1.5)]) {
                let mut s = None::<Surface>;
                for step in 0..30 {
                    easel.breathe();
                    let on = |s: &Page, below: &mut dyn FnMut(usize) -> usize| {
                        let all: Vec<_> = s.order().into_iter().filter(|p| s.spot(*p).is_some_and(|s| s.glow.is_some())).collect();
                        all[below(all.len())]
                    };
                    // Somebody has been pointing at it for a while.
                    let at = s.as_ref().map(|s: &Surface| on(&s.page, &mut below));
                    let seen = at.map(|p| {
                        let cx = Cx { gfx, st: &st, motion: Motion { reduced: true, ..Default::default() }, ctx: around(), scale, lens: &lens, shelf: &shelf };
                        let page = &mut s.as_mut().unwrap().page;
                        page.hover(&cx, Some(p)).unwrap();
                        page.spot(p).unwrap().label.clone()
                    });
                    // Some of the others go, or all of them are back.
                    match below(4) {
                        0 => st.tasks = tasks.iter().filter(|_| st.tasks.len() < tasks.len() || below(3) == 0).cloned().collect(),
                        1 => st.clips = clips.iter().filter(|_| st.clips.len() < clips.len() || below(3) == 0).cloned().collect(),
                        2 => st.mix(!st.pal.dark, st.accent),
                        _ => {}
                    }
                    let cx = Cx { gfx, st: &st, motion: Motion::default(), ctx: around(), scale, lens: &lens, shelf: &shelf };
                    let (w, h) = views::size(&st, &gfx.shared, cx.ctx, &what);
                    let r = rect(960.0 - w / 2.0, 100.0, w, h - 30.0 * below(3) as f32);
                    let (Some(s), Some(name)) = (&mut s, seen) else {
                        s = Some(Surface::new(&cx, &style, (1920.0, 1080.0), &what, r, (0.5, 1.0)).unwrap());
                        continue;
                    };
                    if below(3) == 0 {
                        s.redo(&cx, &style).unwrap();
                    }
                    s.update(&cx, &what, r, topic::ALL, cx.motion.panel()).unwrap();
                    let now = Instant::now();
                    let (is, there) = (lit(&s.page, now), lit(&s.page, now + Duration::from_millis(500)));
                    match &s.page.on {
                        Some((p, now, _)) => {
                            assert_eq!(*now, name, "{what:?}, step {step}");
                            assert!(is.iter().any(|l| l.2 > 0.5), "{what:?}, step {step}: it has gone dark on {name}: {is:?}");
                            assert!(there.len() == 1 && there[0].0 == px(s.page.spot(*p).unwrap().r, scale), "{what:?}, step {step}: {there:?} instead of {name}");
                            kept += 1;
                        }
                        None => {
                            assert!(there.is_empty(), "{what:?}, step {step}: {name} has gone, and its light has not");
                            gone += 1;
                        }
                    }
                }
            }
            assert!(kept > 150 && gone > 3, "{kept} {gone}");
        });
    }
    /// The pointer rests somewhere on the island of the date while a song plays, whatever its player can do. If the keys come because
    /// that is on the music, it still is when they are there, or they would go at once and come back for as long as it rests.
    #[test]
    fn the_keys_of_the_music_stay_under_the_pointer_that_brought_them() {
        paint(|easel| {
            use crate::state::{Live, Reach};
            use smooth_core::config::Island;
            let (gfx, mut st, what) = (easel.gfx(), state(), What::Island(Island::Status));
            let (lens, shelf, style) = (Lens::new(gfx).unwrap(), Pages::new(ROOM), GlassStyle::new(smooth_compose::glass::Backdrop::Solid, 1.0));
            let going = crate::render::full(Default::default()).downloads.going;
            assert!(!going.is_empty());
            for n in 0..64 {
                easel.breathe();
                let [prev, next, playing, long, ring, rtl] = std::array::from_fn(|i| n >> i & 1 == 1);
                if ring && !playing {
                    // Then the files are what it tells.
                    continue;
                }
                let mut t = crate::state::tests::track("player", playing);
                (t.can_prev, t.can_next) = (prev, next);
                if long {
                    t.title = "A song with a name that takes a good deal more room".into();
                }
                st.track = Some(t);
                st.downloads.going = if ring { going.clone() } else { vec![] };
                st.rtl = rtl;
                let show = |st: &State| {
                    let cx = Cx { gfx, st, motion: Motion::default(), ctx: around(), scale: 1.0, lens: &lens, shelf: &shelf };
                    let (w, h) = views::size(st, &gfx.shared, cx.ctx, &what);
                    Surface::new(&cx, &style, (1920.0, 1080.0), &what, rect(0.0, 0.0, w, h), (0.5, 1.0)).unwrap()
                };
                st.reach = None;
                let without = show(&st);
                let r = without.rect;
                st.reach = Some(Reach { monitor: around().monitor, width: r.w, hold: !playing });
                let with = show(&st);
                assert_eq!((st.live(around().monitor), with.page.order().len()), (Live::Media, without.page.order().len() + 3));
                let mut rested = 0;
                // A pixel is less than a unit where everything is shown larger.
                for (x, y) in (0..4 * r.w as i32).flat_map(|x| (0..r.h as i32).map(move |y| (x as f32 / 4.0, y as f32 + 0.5))) {
                    let on = |s: &Surface| s.page.hit(x, y).is_some_and(|p| s.page.on_music(p));
                    if on(&without) {
                        rested += 1;
                        assert!(on(&with), "at {x} {y} of {r:?}, previous {prev}, next {next}, playing {playing}, long {long}, a ring {ring}, from the right {rtl}");
                    }
                }
                assert!(rested > 16_000, "{rested}");
            }
        });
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

    /// Somebody looks at a list that gets longer and shorter, says something else here and there, and is scrolled in between.
    /// What is painted is always what a list would show that has only just come, and rows that were there are not painted again.
    #[test]
    fn a_list_of_another_length_is_painted_only_where_it_differs() {
        paint(|easel| {
            use std::cell::RefCell;
            const ROW: f32 = 37.0;
            thread_local! {
                static ROWS: RefCell<Vec<usize>> = const { RefCell::new(vec![]) };
            }
            fn rows(ui: &mut Ui, _: &What) {
                ROWS.with_borrow(|all| {
                    for (i, n) in all.iter().enumerate() {
                        let r = rect(0.0, i as f32 * ROW, 260.0, ROW);
                        ui.p.fill(r.inset(2.0, 2.0), 6.0, ui.c.text.alpha((n % 7) as f32 / 9.0));
                        ui.text(&format!("Row {n}"), r, 13.0, 400, ui.c.text);
                    }
                })
            }
            let mut below = lots();
            let (gfx, st) = (easel.gfx(), state());
            let (lens, shelf, what) = (Lens::new(gfx).unwrap(), Pages::new(ROOM), What::Home);
            smooth_compose::tally::count(true);
            for scale in [1.0, 1.25, 1.5, 2.2] {
                let cx = Cx { gfx, st: &st, motion: Motion::default(), ctx: screen(1080.0), scale, lens: &lens, shelf: &shelf };
                let host = gfx.compositor.CreateContainerVisual().unwrap();
                let area = rect(0.0, 0.0, 260.0, 400.0);
                let total = || ROWS.with_borrow(|all| (all.len() as f32 * ROW).max(1.0));
                let new = |scroll: f32| {
                    let mut b = Body::new(&cx, &host, rows, area, total()).unwrap();
                    b.begin(&cx, scroll).unwrap();
                    b.paint(&cx, &what, true).unwrap();
                    b
                };
                ROWS.set((0..30).collect());
                let mut b = new(0.0);
                for step in 0..60 {
                    easel.breathe();
                    let was = ROWS.with_borrow(Vec::clone);
                    let strips: Vec<(i32, f32)> = b.strips.keys().map(|i| (*i, strip(*i, b.total, scale).1)).collect();
                    match below(6) {
                        // At its end or somewhere in the middle there are some more, or some less.
                        0..4 => ROWS.with_borrow_mut(|all| {
                            let at = if below(3) > 0 { all.len() } else { below(all.len() + 1) };
                            if below(2) == 0 {
                                all.splice(at..at, (0..below(20)).map(|i| 1000 * (step + 1) + i));
                            } else {
                                all.drain(at.saturating_sub(below(20))..at);
                            }
                        }),
                        4 => ROWS.with_borrow_mut(|all| all.iter_mut().skip(below(9)).step_by(11).for_each(|n| *n += 1)),
                        _ => b.go(&cx, &what, below(1500) as f32, None).unwrap(),
                    }
                    smooth_compose::tally::take();
                    if total() != b.total {
                        b.stretch(&cx, total()).unwrap();
                    }
                    b.paint(&cx, &what, true).unwrap();
                    let painted = smooth_compose::tally::take().pixels as f32 / (scale * scale);
                    let f = new(b.scroll);
                    assert!(b.strips.keys().eq(f.strips.keys()), "step {step} at {scale}: {:?} instead of {:?}", b.strips.keys(), f.strips.keys());
                    for (i, l) in &b.strips {
                        assert!(l.same(&f.strips[i]), "step {step} at {scale}: strip {i} is not what a new one is");
                        let soft = |l: &Layer| l.visual.Brush().unwrap().cast::<windows::UI::Composition::CompositionMaskBrush>().is_ok();
                        assert_eq!(soft(l), soft(&f.strips[i]), "step {step} at {scale}: strip {i} fades where nothing goes on, or does not");
                    }
                    // What may be painted: strips that were not there or have grown, and rows that differ, with some room for what is painted
                    // together because it lies close to each other, and for the edge where the list ended.
                    let now = ROWS.with_borrow(Vec::clone);
                    let differ = (0..now.len().max(was.len())).filter(|i| now.get(*i) != was.get(*i)).count() as f32 * ROW * area.w;
                    let high = |i: &i32| strip(*i, b.total, scale).1;
                    let fresh = b.strips.keys().filter(|i| strips.iter().all(|s| s.0 != **i || s.1 + 1.0 < high(i))).map(|i| high(i) * area.w).sum::<f32>();
                    assert!(painted <= (differ * 2.0 + fresh) * 1.02 + 4.0 * area.w, "step {step} at {scale}: {painted} painted for {differ} and {fresh}");
                }
            }
            smooth_compose::tally::count(false);
        });
    }

    /// The bar is painted again for many reasons, and few of them have to do with where its icons are. Whatever has happened: each
    /// of them was sent to its own place, apart from the one that somebody holds. It grows from the edge of the screen, and the sign
    /// of Start turns around its middle, also where a picture was before.
    #[test]
    fn every_icon_is_sent_to_its_place() {
        paint(|easel| {
            use smooth_core::config::{Bar, Island};
            let mut below = lots();
            let (gfx, mut st) = (easel.gfx(), crate::render::full(Default::default()));
            let (all, what) = (st.tasks.clone(), What::Island(Island::Apps));
            assert!(all.len() > 4);
            st.icons.borrow_mut().insert("picture".into(), Some(smooth_compose::Bitmap::new(1, 1, vec![255; 4])));
            let (lens, shelf, style) = (Lens::new(gfx).unwrap(), Pages::new(ROOM), GlassStyle::new(smooth_compose::glass::Backdrop::Solid, 1.0));
            for scale in [1.0, 1.5] {
                let (ctx, mut x, mut s, mut sent) = (screen(1080.0), 700.0, None::<Surface>, 0);
                for step in 0..120 {
                    easel.breathe();
                    match below(10) {
                        0 => st.tasks = all.iter().filter(|_| below(4) > 0).cloned().collect(),
                        1 if !st.tasks.is_empty() => st.tasks.rotate_left(1),
                        2 => x = 600.0 + below(200) as f32,
                        3 => st.wins.rotate_left(1),
                        4 => st.cfg.bar.icon_size = [20.0, 26.0, 34.0][below(3)],
                        5 => {
                            if st.cfg.bar.icons.remove(Bar::START).is_none() {
                                st.cfg.bar.icons.insert(Bar::START.into(), "picture".into());
                            }
                        }
                        _ => {}
                    }
                    let cx = Cx { gfx, st: &st, motion: Motion::default(), ctx, scale, lens: &lens, shelf: &shelf };
                    let (w, h) = views::bar::size(&st, &gfx.shared, ctx, Island::Apps);
                    let r = rect(x, 1030.0, w, h);
                    let s = match &mut s {
                        Some(s) => {
                            let before: HashMap<_, _> = s.page.sprites.values().map(|l| (l.sprite.key.clone(), l.sent.get())).collect();
                            s.update(&cx, &what, r, topic::ALL, cx.motion.panel()).unwrap();
                            sent += s.page.sprites.values().filter(|l| before.get(&l.sprite.key) != Some(&l.sent.get())).count();
                            s
                        }
                        None => s.insert(Surface::new(&cx, &style, (1920.0, 1080.0), &what, r, (0.5, 1.0)).unwrap()),
                    };
                    for l in s.page.sprites.values().filter(|l| l.pic.is_some() && s.page.held.as_ref() != Some(&l.sprite.key)) {
                        let to = px(l.sprite.r, scale);
                        assert_eq!(l.sent.get().map(|a| a.0), Some((to.x, to.y)), "step {step} at {scale}: {}", l.sprite.key);
                        let (holder, pic) = l.pic.as_ref().unwrap();
                        let [turns, grows] = [pic.visual.CenterPoint(), holder.CenterPoint()].map(|c| c.map(|c| (c.X, c.Y)).unwrap());
                        let (middle, foot) = ((to.w / 2.0, to.h / 2.0), (to.w / 2.0, to.h));
                        assert_eq!((turns, grows), (if l.sprite.draw.turns() { middle } else { foot }, foot), "step {step} at {scale}: {}", l.sprite.key);
                    }
                    if below(6) == 0 {
                        s.page.turn(&cx, below(2) == 0).unwrap();
                    }
                    // Somebody takes one along, and lets go of it.
                    match (below(3), &s.page.held) {
                        (0, None) => {
                            let keys: Vec<_> = s.page.sprites.values().filter(|l| l.pic.is_some()).map(|l| l.sprite.key.clone()).collect();
                            if !keys.is_empty() {
                                s.page.carry(Edge::Bottom, &keys[below(keys.len())], below(400) as f32, scale).unwrap();
                            }
                        }
                        (0, Some(_)) => s.page.held = None,
                        _ => {}
                    }
                    if below(9) == 0 {
                        s.page.settle(scale).unwrap();
                    }
                }
                // Most of the time nothing is somewhere else.
                assert!(sent > 0 && sent < 120 * all.len() / 2, "{sent} were sent");
            }
        });
    }

    /// Lists come and go with every panel, with every word that somebody looks for, and whenever the screens change. However one of them goes,
    /// it is whole until nobody can see it any more, and keeps nothing of what was painted after that. Whatever went on there then does not
    /// keep the page from its rest.
    #[test]
    fn a_list_that_has_gone_keeps_nothing() {
        paint(|easel| {
            use crate::state::Page as Topic;
            let mut below = lots();
            let (gfx, mut st) = (easel.gfx(), crate::render::full(Default::default()));
            let (lens, style) = (Lens::new(gfx).unwrap(), GlassStyle::new(smooth_compose::glass::Backdrop::Solid, 1.0));
            // Room for a few of them only, so that others have to make way.
            let shelf = Pages::new(ROOM / 3);
            let panels = [What::Start, What::Start, What::Home, What::Clips, What::Mail, What::Memos, What::Phone, What::Desk]
                .into_iter()
                .chain([Topic::Look, Topic::Bar, Topic::Keys, Topic::Quick, Topic::About].map(What::Settings))
                .collect::<Vec<_>>();
            let (mut seen, mut s, mut gone, mut fading, mut late) = (Vec::<SpriteVisual>::new(), None::<Surface>, 0, 0, 0);
            let mut what = What::Start;
            for step in 0..400 {
                easel.breathe();
                match below(10) {
                    0..3 => what = panels[below(panels.len())].clone(),
                    3..5 => {
                        let word = ["", "notes", "pa", "harbour 1", "zzz"][below(5)];
                        st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new(word));
                        st.results = crate::search::results(&st, word);
                    }
                    5 => st.clips.truncate(below(60)),
                    6 => st.sort = smooth_core::stash::Sort::ALL[below(4)],
                    7 => {
                        if let Some(mut s) = s.take() {
                            s.old.iter_mut().map(|o| &mut o.1).chain([&mut s.page]).try_for_each(Page::rest).unwrap();
                            s.end(&shelf);
                        }
                    }
                    _ => {}
                }
                let cx = Cx { gfx, st: &st, motion: Motion::default(), ctx: screen(1080.0), scale: 1.5, lens: &lens, shelf: &shelf };
                let (w, h) = views::size(&st, &gfx.shared, cx.ctx, &what);
                // A panel grows and shrinks with what is on it.
                let r = rect(200.0, 100.0, w, h - 40.0 * below(3) as f32);
                let s = match &mut s {
                    Some(s) => {
                        if below(12) == 0 {
                            s.redo(&cx, &style).unwrap();
                        }
                        s.update(&cx, &what, r, topic::ALL, cx.motion.panel()).unwrap();
                        s
                    }
                    None => s.insert(Surface::new(&cx, &style, (1920.0, 1080.0), &what, r, (0.5, 1.0)).unwrap()),
                };
                // Somebody points at something, or gets there with the keyboard, and light spreads where they click.
                let places = s.page.order();
                if let Some(p) = places.get(below(2 * places.len().max(1))) {
                    let r = s.page.place(*p).unwrap();
                    s.page.hover(&cx, Some(*p)).unwrap();
                    s.page.press(&cx, *p, Some((r.cx(), r.cy()))).unwrap();
                    if below(2) == 0 {
                        s.page.focus(&cx, &what, Some(*p)).unwrap();
                    }
                }
                let later = below(5) == 0;
                if later {
                    s.tick(Instant::now() + Duration::from_secs(9), &shelf);
                    assert!(s.old.is_empty() && s.page.gone.is_empty(), "step {step}");
                }
                let count = |v: &ContainerVisual| v.Children().unwrap().Count().unwrap();
                let pages = || s.old.iter().map(|o| &o.1).chain([&s.page]);
                for b in pages().flat_map(|p| p.gone.iter().filter_map(|g| g._list.as_ref())) {
                    // The light under the pointer is on it as well.
                    let (painted, there) = (b.strips.len(), count(&b.scroller) as usize);
                    assert!(painted > 0 && there > painted, "step {step}: {what:?} was taken to pieces too early");
                    fading += 1;
                }
                // What is on its way out is still where it will be taken from. Only a light that has not spread to its end goes with its list.
                let holds = |p: &Page, v: &ContainerVisual| [&p.root, &p.above].contains(&v) || [&p.body, &p.side].into_iter().flatten().any(|b| b.scroller == *v);
                assert!(pages().all(|p| p.gone.iter().all(|g| g.part.Parent().is_ok() || !holds(p, &g.host))), "step {step}: something has gone before its time");
                late += pages().map(|p| p.gone.iter().filter(|g| !holds(p, &g.host)).count()).sum::<usize>();
                let there: Vec<_> = pages().flat_map(|p| [&p.body, &p.side]).flatten().flat_map(|b| b.strips.values().map(|l| l.visual.clone())).collect();
                seen.extend(there.iter().filter(|v| !seen.contains(v)).cloned().collect::<Vec<_>>());
                if later && below(2) == 0 {
                    shelf.clear();
                    seen.retain(|v| {
                        let here = there.contains(v);
                        assert!(here || v.Parent().is_err(), "step {step}: a piece of a list is left");
                        gone += !here as u32;
                        here
                    });
                }
            }
            // The screens change, and everything begins anew.
            drop(s);
            shelf.clear();
            assert!(seen.iter().all(|v| v.Parent().is_err()));
            assert!(gone > 200 && fading > 10 && late > 10, "only {gone} have gone, {fading} were seen to fade, and {late} had a light on them");
        });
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
