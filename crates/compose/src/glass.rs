//! A piece of glass: backdrop, tint, rim and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// What is behind the window, as it is.
    Clear,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    /// How far what lies under other glass is blurred.
    frost: f32,
}

impl GlassStyle {
    pub fn new(backdrop: Backdrop, scale: f32) -> GlassStyle {
        GlassStyle { backdrop, frost: (20.0 * scale).round() }
    }
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    /// Its colour, twice, so that one can go over into another, and which of them is to be seen.
    tints: [SpriteVisual; 2],
    front: Cell<usize>,
    /// Hardly a trace of white, and only while the glass is drawn anew.
    veil: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    /// Where on it the point is that it shrinks and grows around, in parts of its width and its height.
    pivot: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    bare: Cell<bool>,
    lifted: Cell<(f32, f32)>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    solid: Cell<bool>,
    dyed: Cell<Option<Palette>>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay"), h!("mx"), h!("my")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, Min(g.w, g.h) / 2), Min(g.r, Min(g.w, g.h) / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        root.StartAnimation(h!("CenterPoint"), &expr(h!("Vector3(g.px + g.mx, g.py + g.my, 0)"))?)?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tints, veil) = (c.CreateSpriteVisual()?, [c.CreateSpriteVisual()?, c.CreateSpriteVisual()?], c.CreateSpriteVisual()?);
        tints[1].SetOpacity(0.0)?;
        veil.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 1, R: 255, G: 255, B: 255 })?)?;
        veil.SetOpacity(0.0)?;
        for v in [&backdrop, &tints[0], &tints[1], &veil] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Max(Min(g.r, Min(g.w, g.h) / 2) - 0.5, 0), Max(Min(g.r, Min(g.w, g.h) / 2) - 0.5, 0))"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tints,
            front: Cell::new(0),
            veil,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            pivot: Cell::new((0.5, 0.5)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            bare: Cell::new(false),
            lifted: Cell::new((0.0, 0.0)),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            solid: Cell::new(false),
            dyed: Cell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; put some life back.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let lively = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                    let haze = p.haze();
                    // Glass that is less refined is better than none.
                    let plainer = || lively.cast::<IGraphicsEffectSource>().map(|l| Effect::exposure(l, haze.to.max(0.01).log2()));
                    let brush = c.CreateEffectFactory(&Effect::haze(lively.cast::<IGraphicsEffectSource>()?, haze)).and_then(|f| f.CreateBrush());
                    let brush = brush.or_else(|_| c.CreateEffectFactory(&plainer()?)?.CreateBrush()).or_else(|_| c.CreateEffectFactory(&lively)?.CreateBrush())?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Clear => self.backdrop.SetBrush(None::<&CompositionBrush>)?,
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            // It gets its colour below.
            Backdrop::Solid => {}
        }
        self.solid.set(matches!(s.backdrop, Backdrop::Solid));
        if let Some(f) = &*self.frost.borrow() {
            let through = matches!(s.backdrop, Backdrop::Live | Backdrop::Clear);
            if through {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.frost))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(through)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        self.dyed.set(None);
        self.dye(p, Duration::ZERO, Duration::ZERO)
    }
    /// The colours of the glass itself, which may differ from panel to panel. It takes on others within `time`, `after` a while.
    pub fn dye(&self, p: &Palette, time: Duration, after: Duration) -> Result<()> {
        if self.dyed.get().is_some_and(|was| (was.tint, was.solid, was.rim, was.edge) == (p.tint, p.solid, p.rim, p.edge)) {
            return Ok(());
        }
        let c = &self.gfx.compositor;
        if self.solid.get() {
            self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;
        let was = self.front.get();
        let now = if time.is_zero() || self.bare.get() { was } else { 1 - was };
        self.tints[now].SetBrush(&tint)?;
        if now != self.front.replace(now) {
            fade(&self.tints[now], None, 1.0, time, after)?;
            fade(&self.tints[was], None, 0.0, time, after)?;
        }

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim.0))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.1))?)?;
        let line = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        line.SetStrokeBrush(&rim)?;
        line.SetStrokeThickness(if p.edge.is_some() { 2.0 } else { 1.0 })?;
        self.dyed.set(Some(*p));
        Ok(())
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered. Sideways it hangs on the point `side` of the glass as it is at
    /// any moment: 0 is its left edge, 1 the right one. `top`: while the glass is still higher than the content, that hangs from
    /// its upper edge and comes down with it.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32, side: f32, top: bool) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let high = if top { format!("Max({h}, g.h)") } else { h.to_string() };
        let x = format!("Vector3(g.px + g.w * ({side} - g.ax) - {}, g.py - {high} * g.ay, 0)", w * side);
        v.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(x))?)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    /// Put what has arrived where it belongs once more. A spring that runs while the screen is off can get
    /// stuck on its way, and nothing tells.
    pub fn settle(&self) -> Result<()> {
        let now = Instant::now();
        for (a, name) in self.values.borrow_mut().iter_mut().zip(NAMES) {
            if a.settled(now) {
                let to = a.target();
                drive(&self.props, name, a, to, None, now)?;
            }
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Have all of it drawn again for a moment. Windows keeps the blur it has until something in front of
    /// it changes, even one that was made while other glass was open.
    pub fn freshen(&self) -> Result<()> {
        fade(&self.veil, Some(1.0), 0.0, Duration::from_millis(1500), Duration::ZERO)
    }
    /// Only what is in it can be seen, because it lies on glass that is there for several.
    pub fn bare(&self, on: bool, time: Duration) -> Result<()> {
        if self.bare.replace(on) == on {
            return Ok(());
        }
        let parts: [Visual; 3] = [self.backdrop.cast()?, self.tints[self.front.get()].cast()?, self.rim.cast()?];
        parts.iter().try_for_each(|v| fade(v, None, if on { 0.0 } else { 1.0 }, time, Duration::ZERO))
    }
    /// Whatever makes all of it smaller begins with this. The point it shrinks around is counted from the resting point, so that it
    /// goes wherever the glass goes. Without it that would be a corner of the screen, and the glass would fly there.
    fn hold(&self) -> Result<()> {
        let (r, (ax, ay), (x, y)) = (self.target().rect, self.anchor.get(), self.pivot.get());
        self.props.InsertScalar(h!("mx"), r.w * (x - ax))?;
        self.props.InsertScalar(h!("my"), r.h * (y - ay))
    }
    /// Give way a little under the finger. Let go, it comes back around the same point, even if it has begun to grow.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        if down {
            self.hold()?;
        }
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by so many pixels; none to lie down again.
    pub fn lift(&self, by: (f32, f32), on: Option<Spring>) -> Result<()> {
        let was = self.lifted.replace(by);
        if was.0 != by.0 {
            go(&self.root, h!("Offset.X"), None, by.0, on, Duration::ZERO)?;
        }
        if was.1 != by.1 {
            go(&self.root, h!("Offset.Y"), None, by.1, on, Duration::ZERO)?;
        }
        Ok(())
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade in and come up from `small` of its size, around a point.
    pub fn pop_in(&self, at: (f32, f32), small: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        let r = self.target().rect;
        self.pivot.set(((at.0 - r.x) / r.w.max(1.0), (at.1 - r.y) / r.h.max(1.0)));
        self.hold()?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        scale(&self.root, Some(small), 1.0, on, Duration::ZERO)
    }
    /// Fade out and shrink to `small` of its size, around the point it came from, or else its middle.
    pub fn pop_out(&self, small: f32, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.hold()?;
        self.fade_out(time)?;
        zoom(&self.root, None, small, time)
    }
    /// Close up to `w`×`h`, one of which is nothing, around the resting point. Its ends stay round on the way. Only the narrow rest
    /// of it fades, and it is gone when `time` is over.
    pub fn vanish(&self, (w, h): (f32, f32), on: Option<Spring>, time: Duration) -> Result<()> {
        if on.is_none() || time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        let (s, (ax, ay)) = (self.target(), self.anchor.get());
        let r = s.rect;
        self.move_to(Shape { rect: rect(r.x + (r.w - w) * ax, r.y + (r.h - h) * ay, w, h), ..s }, on)?;
        fade_late(&self.root, 0.0, time.mul_f32(0.45), time.mul_f32(0.55))
    }
    /// Appear in place. On its way out it turns around where it is.
    pub fn fade_in(&self, time: Duration) -> Result<()> {
        let from = (!self.leaving()).then_some(0.0);
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, from, 1.0, time, Duration::ZERO)
    }
    pub fn fade_out(&self, time: Duration) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)
    }
    /// Open up out of another place, from its size and its corners.
    pub fn unfold(&self, from: Shape, on: Option<Spring>, time: Duration) -> Result<()> {
        self.show()?;
        if on.is_none() {
            return Ok(());
        }
        let to = self.target();
        self.move_to(from, None)?;
        self.move_to(to, on)?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)
    }
    /// Close up again and go back in there, all within `time`.
    pub fn fold(&self, to: Shape, on: Option<Spring>, time: Duration) -> Result<()> {
        if on.is_none() || time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        self.move_to(to, on)?;
        fade(&self.root, Some(1.0), 0.0, time.mul_f32(0.55), time.mul_f32(0.45))
    }
    /// It was on its way out and is wanted again: from where it has got to, as fast as it is going.
    pub fn come_back(&self, to: Shape, on: Option<Spring>, time: Duration) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, time, Duration::ZERO)?;
        scale(&self.root, None, 1.0, on, Duration::ZERO)?;
        self.move_to(to, on)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    drive_after(props, name, a, target, spring, Duration::ZERO, now)
}
/// The same `after` a while. Until then it stands still where it is.
pub fn drive_after(props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, after: Duration, now: Instant) -> Result<()> {
    let (from, start) = (a.value(now), now + after);
    if !after.is_zero() {
        a.set(from);
    }
    let v = a.go(start, target, spring);
    match spring {
        Some(s) if !a.settled(start) => {
            let x = props.Compositor()?.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            if !after.is_zero() {
                x.SetDelayTime(span(after))?;
                x.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
            }
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_by(ease, v, from, to, time, delay)
}
/// Stays in sight for most of the time, for what should be seen leaving.
pub fn fade_late(v: &impl Interface, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_by(|c| c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.85, Y: 1.0 }), v, None, to, time, delay)
}
fn fade_by(ease: impl Fn(&Compositor) -> Result<CubicBezierEasingFunction>, v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    go_at(o, name, from, to, on, after, None)
}
/// The same with a speed of its own to set out with.
pub fn go_at(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration, speed: Option<f32>) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if let Some(v) = speed {
        a.SetInitialVelocity(v)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_shapes::rect;
    use windows::Win32::System::Com::CoIncrementMTAUsage;
    use windows::Win32::System::WinRT::*;

    /// What is made smaller stays where it is, however it has come and wherever it has been since.
    #[test]
    fn it_shrinks_where_it_is() {
        // Windows would unload the compositor under other tests that still draw.
        let _ = unsafe { CoIncrementMTAUsage() };
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let gfx = Gfx::new().unwrap();
        let shape = |x, y, w, h| Shape { rect: rect(x, y, w, h), radius: 20.0 };
        let (time, spring) = (Duration::from_millis(140), Some(Spring::new(15.0, 0.78)));
        // The point around which it shrinks, as the compositor has it.
        let around = |g: &Glass| {
            let far = |name: &HSTRING| {
                let mut v = f32::NAN;
                g.props.TryGetScalar(name, &mut v).unwrap();
                v
            };
            let v = g.values.borrow();
            (v[0].target() + far(h!("mx")), v[1].target() + far(h!("my")))
        };
        for (ax, ay) in [(0.5, 1.0), (0.5, 0.0), (0.0, 0.5), (1.0, 0.5), (0.5, 0.5), (0.0, 0.0)] {
            let glass = || {
                let g = Glass::new(&gfx, (1920.0, 1080.0)).unwrap();
                g.set_anchor(ax, ay).unwrap();
                g.move_to(shape(1062.0, 1028.0, 160.0, 40.0), None).unwrap();
                g
            };
            // It was simply there, and others have made room since.
            let g = glass();
            g.show().unwrap();
            g.move_to(shape(1000.0, 1028.0, 200.0, 40.0), spring).unwrap();
            g.pop_out(0.6, time).unwrap();
            assert_eq!(around(&g), (1100.0, 1048.0), "{ax} {ay}");
            // An island closes up in one direction only. Its height stays, and so does the point it closes up around.
            let g = glass();
            g.show().unwrap();
            g.move_to(shape(1000.0, 1028.0, 200.0, 40.0), None).unwrap();
            let start = Instant::now();
            g.vanish((0.0, 40.0), Some(Spring::new(19.0, 1.0)), time).unwrap();
            let mut was = 200.5;
            for ms in [0, 30, 80, 150, 400, 3000] {
                let r = g.shape(start + Duration::from_millis(ms)).rect;
                assert!((r.y, r.h) == (1028.0, 40.0) && (r.x + r.w * ax - 1000.0 - 200.0 * ax).abs() < 0.01, "{ax} {ay}: {r:?}");
                assert!(r.w >= 0.0 && r.w < was, "{ax} {ay}: {r:?} after {was}");
                was = r.w;
            }
            assert!(was < 0.1 && g.leaving(), "{was}");
            // It has been a panel, and somebody pressed it as such.
            let g = glass();
            g.show().unwrap();
            g.move_to(shape(900.0, 668.0, 400.0, 400.0), spring).unwrap();
            g.press(true, spring).unwrap();
            assert_eq!(around(&g), (1100.0, 868.0), "{ax} {ay}");
            g.press(false, spring).unwrap();
            g.move_to(shape(1062.0, 1028.0, 160.0, 40.0), spring).unwrap();
            g.pop_out(0.6, time).unwrap();
            assert_eq!(around(&g), (1142.0, 1048.0), "{ax} {ay}");
            // A tip goes back into its button, even if that is another one by now.
            let g = glass();
            g.pop_in((1142.0, 1068.0), 0.8, spring, time).unwrap();
            assert_eq!(around(&g), (1142.0, 1068.0), "{ax} {ay}");
            g.move_to(shape(400.0, 1028.0, 80.0, 40.0), spring).unwrap();
            g.pop_out(0.9, time).unwrap();
            assert_eq!(around(&g), (440.0, 1068.0), "{ax} {ay}");
        }
    }
}
