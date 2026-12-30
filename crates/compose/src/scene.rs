//! What a picture is made of. A view does not draw: it says what there is, and a scene holds that until it is known which part
//! of it is not on screen yet. Only that is drawn, and mostly it is nothing.
use crate::gfx::Gfx;
use crate::painter::{v2, Bitmap, Para, TextStyle};
use smooth_shapes::color::Color;
use smooth_shapes::damage::{damage, Mark, Px};
use smooth_shapes::{rect, Rect};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::Matrix3x2;

/// One thing to draw. How much of it shows is already in its colours.
#[derive(Clone)]
pub(crate) enum Draw {
    Fill {
        a: Rect,
        radius: f32,
        col: Color,
    },
    Gradient {
        a: Rect,
        radius: f32,
        stops: Vec<(f32, Color)>,
        horizontal: bool,
    },
    Stroke {
        a: Rect,
        radius: f32,
        width: f32,
        col: Color,
    },
    Circle {
        x: f32,
        y: f32,
        radius: f32,
        col: Color,
    },
    Arc {
        x: f32,
        y: f32,
        radius: f32,
        width: f32,
        from: f32,
        to: f32,
        col: Color,
    },
    /// Closed outlines, counted from the corner of `a`.
    Contours {
        all: Vec<Vec<(f32, f32)>>,
        a: Rect,
        col: Color,
    },
    Chart {
        a: Rect,
        values: Vec<f32>,
        width: f32,
        col: Color,
        fill: bool,
    },
    /// `rtl`: read from right to left.
    Text {
        s: String,
        a: Rect,
        t: TextStyle,
        halo: Color,
        rtl: bool,
    },
    /// What somebody has typed: all of it, in a box that is as wide.
    Typed {
        s: String,
        a: Rect,
        size: f32,
        weight: u16,
        col: Color,
        halo: Color,
        rtl: bool,
    },
    Para {
        para: Rc<Para>,
        x: f32,
        y: f32,
        col: Color,
        halo: Color,
        parts: Vec<(usize, usize, Color)>,
    },
    Icon {
        glyph: char,
        a: Rect,
        size: f32,
        col: Color,
        halo: Color,
    },
    /// Covers `a`.
    Image {
        b: Rc<Bitmap>,
        a: Rect,
        radius: f32,
        opacity: f32,
    },
    /// Fits into `a`.
    Fit {
        b: Rc<Bitmap>,
        a: Rect,
        opacity: f32,
    },
}

/// What cuts off a thing, and what cuts off that.
pub(crate) struct Clip {
    pub a: Rect,
    pub base: (f32, f32),
    pub under: Option<Rc<Clip>>,
}

#[derive(Clone)]
pub(crate) struct Piece {
    pub draw: Draw,
    /// Where the area that its numbers count from begins, in pixels.
    pub base: (f32, f32),
    pub clip: Option<Rc<Clip>>,
    pub mark: Mark,
}

/// All of a picture, or of the part that was asked for.
pub struct Scene {
    pub(crate) pieces: Vec<Piece>,
    pub(crate) scale: f32,
}

struct Sum(DefaultHasher);
impl Sum {
    fn n(&mut self, v: &[f32]) -> &mut Self {
        v.iter().for_each(|v| self.0.write_u32(v.to_bits()));
        self
    }
    fn a(&mut self, a: Rect) -> &mut Self {
        self.n(&[a.x, a.y, a.w, a.h])
    }
    fn c(&mut self, c: Color) -> &mut Self {
        self.n(&[c.r, c.g, c.b, c.a])
    }
    fn i(&mut self, v: u64) -> &mut Self {
        self.0.write_u64(v);
        self
    }
}

impl Draw {
    /// A number for how it looks and where. `rest`: what else counts.
    pub fn sum(&self, base: (f32, f32), clip: Option<&Rc<Clip>>, rest: u64) -> u64 {
        let mut h = Sum(DefaultHasher::new());
        std::mem::discriminant(self).hash(&mut h.0);
        h.i(rest).n(&[base.0, base.1]);
        for c in std::iter::successors(clip, |c| c.under.as_ref()) {
            h.n(&[c.base.0, c.base.1]).a(c.a);
        }
        match self {
            Draw::Fill { a, radius, col } => h.a(*a).n(&[*radius]).c(*col),
            Draw::Gradient { a, radius, stops, horizontal } => {
                for s in stops {
                    h.n(&[s.0]).c(s.1);
                }
                h.a(*a).n(&[*radius]).i(*horizontal as u64)
            }
            Draw::Stroke { a, radius, width, col } => h.a(*a).n(&[*radius, *width]).c(*col),
            Draw::Circle { x, y, radius, col } => h.n(&[*x, *y, *radius]).c(*col),
            Draw::Arc { x, y, radius, width, from, to, col } => h.n(&[*x, *y, *radius, *width, *from, *to]).c(*col),
            Draw::Chart { a, values, width, col, fill } => h.a(*a).n(values).n(&[*width]).c(*col).i(*fill as u64),
            Draw::Contours { all, a, col } => {
                for o in all {
                    h.i(o.len() as u64);
                    for p in o {
                        h.n(&[p.0, p.1]);
                    }
                }
                h.a(*a).c(*col)
            }
            Draw::Text { s, a, t, halo, rtl } => {
                s.hash(&mut h.0);
                h.a(*a).n(&[t.size]).c(t.color).c(*halo).i((t.weight as u64) << 8 | (t.align as u64) << 2 | (*rtl as u64) << 1 | t.wrap as u64)
            }
            Draw::Typed { s, a, size, weight, col, halo, rtl } => {
                s.hash(&mut h.0);
                h.a(*a).n(&[*size]).c(*col).c(*halo).i((*weight as u64) << 1 | *rtl as u64)
            }
            Draw::Para { para, x, y, col, halo, parts } => {
                for p in parts {
                    h.i(p.0 as u64).i(p.1 as u64).c(p.2);
                }
                h.i(para.id).n(&[*x, *y]).c(*col).c(*halo)
            }
            Draw::Icon { glyph, a, size, col, halo } => h.i(*glyph as u64).a(*a).n(&[*size]).c(*col).c(*halo),
            Draw::Image { b, a, radius, opacity } => h.i(b.id).a(*a).n(&[*radius, *opacity]),
            Draw::Fit { b, a, opacity } => h.i(b.id).a(*a).n(&[*opacity]),
        };
        h.0.finish()
    }
    /// All that it may touch, rather too much than too little.
    pub fn reach(&self) -> Rect {
        // Soft edges, and for writing its shadow.
        let (soft, dark) = (1.0, 3.0);
        match self {
            Draw::Fill { a, .. } | Draw::Gradient { a, .. } | Draw::Stroke { a, .. } | Draw::Image { a, .. } | Draw::Fit { a, .. } => a.inset(-soft, -soft),
            Draw::Circle { x, y, radius, .. } => rect(*x, *y, 0.0, 0.0).inset(-radius - soft, -radius - soft),
            Draw::Arc { x, y, radius, width, .. } => {
                let q = radius + width + soft;
                rect(*x, *y, 0.0, 0.0).inset(-q, -q)
            }
            Draw::Chart { a, width, .. } => a.inset(-width - soft, -width - soft),
            Draw::Contours { all, a, .. } => {
                let mut points = all.iter().flatten();
                let Some(first) = points.next() else { return rect(a.x, a.y, 0.0, 0.0) };
                let (l, t, r, b) = points.fold((first.0, first.1, first.0, first.1), |m, p| (m.0.min(p.0), m.1.min(p.1), m.2.max(p.0), m.3.max(p.1)));
                rect(a.x + l, a.y + t, r - l, b - t).inset(-soft, -soft)
            }
            // The marks above and below Arabic letters may stick out of a line.
            Draw::Text { a, t, rtl: true, .. } if !t.wrap => a.inset(-dark, -dark - t.size),
            // It is cut off where its box ends.
            Draw::Text { a, .. } => a.inset(-dark, -dark),
            Draw::Typed { a, size, .. } => a.inset(-dark - size, -dark - size),
            // Letters may lean out of theirs.
            Draw::Para { para, x, y, .. } => rect(*x, *y, para.w, para.h).inset(-16.0, -8.0),
            Draw::Icon { a, size, .. } => rect(a.cx(), a.cy(), 0.0, 0.0).inset(-size - dark, -size - dark),
        }
    }

    fn play(&self, gfx: &Gfx, dc: &ID2D1DeviceContext) {
        let q = |a: &Rect, radius: f32| radius.min(a.w / 2.0).min(a.h / 2.0);
        let round = |a: Rect, q: f32| D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q };
        unsafe {
            match self {
                Draw::Fill { a, radius, col } => {
                    if let Some(b) = brush(dc, *col) {
                        dc.FillRoundedRectangle(&round(*a, q(a, *radius)), &b)
                    }
                }
                Draw::Gradient { a, radius, stops, horizontal } => {
                    let end = if *horizontal { (a.right(), a.y) } else { (a.x, a.bottom()) };
                    if let Some(b) = gradient(dc, stops, (a.x, a.y), end) {
                        dc.FillRoundedRectangle(&round(*a, q(a, *radius)), &b)
                    }
                }
                Draw::Stroke { a, radius, width, col } => {
                    let a = a.inset(width / 2.0, width / 2.0);
                    if let Some(b) = brush(dc, *col) {
                        dc.DrawRoundedRectangle(&round(a, q(&a, (radius - width / 2.0).max(0.0))), &b, *width, None)
                    }
                }
                Draw::Circle { x, y, radius, col } => {
                    if let Some(b) = brush(dc, *col) {
                        dc.FillEllipse(&D2D1_ELLIPSE { point: v2(*x, *y), radiusX: *radius, radiusY: *radius }, &b)
                    }
                }
                Draw::Arc { x, y, radius, width, from, to, col } => arc(gfx, dc, (*x, *y), *radius, *width, *from, *to, *col),
                Draw::Chart { a, values, width, col, fill } => chart(gfx, dc, *a, values, *width, *col, *fill),
                Draw::Contours { all, a, col } => {
                    let g = path(gfx, |s| {
                        for o in all {
                            let Some((first, rest)) = o.split_first() else { continue };
                            s.BeginFigure(v2(a.x + first.0, a.y + first.1), D2D1_FIGURE_BEGIN_FILLED);
                            rest.iter().for_each(|p| s.AddLine(v2(a.x + p.0, a.y + p.1)));
                            s.EndFigure(D2D1_FIGURE_END_CLOSED);
                        }
                    });
                    if let (Some(g), Some(b)) = (g, brush(dc, *col)) {
                        dc.FillGeometry(&g, &b, None)
                    }
                }
                Draw::Text { s, a, t, halo, rtl } => {
                    let (Some(b), Ok(l)) = (brush(dc, t.color), gfx.shared.boxed(s, a.w, a.h, t, *rtl)) else { return };
                    // Its sides are kept by the ellipsis.
                    let clip = if *rtl && !t.wrap { D2D1_DRAW_TEXT_OPTIONS_NONE } else { D2D1_DRAW_TEXT_OPTIONS_CLIP };
                    around(dc, *halo, t.color, |x, y, b| dc.DrawTextLayout(v2(a.x + x, a.y + y), &l, b, clip));
                    dc.DrawTextLayout(v2(a.x, a.y), &l, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | clip);
                }
                Draw::Typed { s, a, size, weight, col, halo, rtl } => {
                    let (Some(b), Ok((l, w))) = (brush(dc, *col), gfx.shared.line(s, *size, *weight, *rtl)) else { return };
                    let _ = l.SetMaxHeight(a.h);
                    // As in a text, what sticks out on the left is cut off, and nothing on the right.
                    let clip = if *rtl || l.SetMaxWidth(w + 1000.0).is_err() { D2D1_DRAW_TEXT_OPTIONS_NONE } else { D2D1_DRAW_TEXT_OPTIONS_CLIP };
                    around(dc, *halo, *col, |x, y, b| dc.DrawTextLayout(v2(a.x + x, a.y + y), &l, b, clip));
                    dc.DrawTextLayout(v2(a.x, a.y), &l, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | clip);
                }
                Draw::Para { para, x, y, col, halo, parts } => {
                    around(dc, *halo, *col, |dx, dy, b| dc.DrawTextLayout(v2(x + dx, y + dy), &para.layout, b, D2D1_DRAW_TEXT_OPTIONS_NONE));
                    let unit = |i: usize| para.units[i.min(para.units.len() - 1)];
                    let set = |a: usize, b: usize, brush: Option<IUnknown>| {
                        let _ = para.layout.SetDrawingEffect(brush.as_ref(), DWRITE_TEXT_RANGE { startPosition: unit(a), length: unit(b) - unit(a) });
                    };
                    for (a, b, c) in parts {
                        set(*a, *b, brush(dc, *c).and_then(|b| b.cast().ok()));
                    }
                    if let Some(b) = brush(dc, *col) {
                        dc.DrawTextLayout(v2(*x, *y), &para.layout, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT)
                    }
                    // The layout is kept for the next time, which may be on another device.
                    for (a, b, _) in parts {
                        set(*a, *b, None);
                    }
                }
                Draw::Icon { glyph, a, size, col, halo } => {
                    let (Some(b), Ok(f)) = (brush(dc, *col), gfx.shared.sign(*size)) else { return };
                    let (mut buf, grow) = ([0u16; 2], a.inset(-size, -size));
                    let (glyph, by) = gfx.shared.sign_at(*glyph, &f, (grow.w, grow.h));
                    let (sign, grow) = (glyph.encode_utf16(&mut buf), grow.offset(by.0, by.1));
                    let draw = |x: f32, y: f32, b: &ID2D1SolidColorBrush| dc.DrawText(sign, &f, &r(grow.offset(x, y)), b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                    around(dc, *halo, *col, draw);
                    draw(0.0, 0.0, &b);
                }
                Draw::Image { b, a, radius, opacity } => {
                    let Some(img) = b.on(gfx, dc) else { return };
                    let k = (a.w / b.w as f32).max(a.h / b.h as f32);
                    let (w, h) = (b.w as f32 * k, b.h as f32 * k);
                    let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: a.cx() - w / 2.0, M32: a.cy() - h / 2.0 };
                    let props =
                        D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
                    if let Ok(br) = dc.CreateBitmapBrush(&img, Some(&props), Some(&D2D1_BRUSH_PROPERTIES { opacity: *opacity, transform: m })) {
                        dc.FillRoundedRectangle(&round(*a, *radius), &br);
                    }
                }
                Draw::Fit { b, a, opacity } => {
                    let Some(img) = b.on(gfx, dc) else { return };
                    let k = (a.w / b.w as f32).min(a.h / b.h as f32);
                    dc.DrawBitmap(&img, Some(&r(a.center(b.w as f32 * k, b.h as f32 * k))), *opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None)
                }
            }
        }
    }
}

impl Scene {
    /// What is in this part of it, counted from there.
    pub(crate) fn marks(&self, part: &Px) -> Vec<Mark> {
        self.pieces.iter().filter(|p| p.mark.at.meets(part)).map(|p| Mark { sum: p.mark.sum, at: p.mark.at.both(part).offset(-part.l, -part.t) }).collect()
    }
    /// Draw what is in `part` with its first pixel at `at`. Nothing outside of it is touched.
    pub(crate) fn play(&self, gfx: &Gfx, dc: &ID2D1DeviceContext, part: &Px, at: (i32, i32)) {
        let (dx, dy) = ((at.0 - part.l) as f32, (at.1 - part.t) as f32);
        let to = |base: (f32, f32)| Matrix3x2 { M11: self.scale, M12: 0.0, M21: 0.0, M22: self.scale, M31: base.0 + dx, M32: base.1 + dy };
        unsafe {
            dc.SetDpi(96.0, 96.0);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            dc.SetTransform(&Matrix3x2::identity());
            let edge = D2D_RECT_F { left: at.0 as f32, top: at.1 as f32, right: (at.0 + part.r - part.l) as f32, bottom: (at.1 + part.b - part.t) as f32 };
            dc.PushAxisAlignedClip(&edge, D2D1_ANTIALIAS_MODE_ALIASED);
            dc.Clear(None);
            // The cuts that hold now, the outermost first.
            let mut held: Vec<Rc<Clip>> = vec![];
            for p in self.pieces.iter().filter(|p| p.mark.at.meets(part)) {
                let mut want: Vec<_> = std::iter::successors(p.clip.as_ref(), |c| c.under.as_ref()).collect();
                want.reverse();
                let same = held.iter().zip(&want).take_while(|(a, b)| Rc::ptr_eq(a, b)).count();
                for _ in held.drain(same..) {
                    dc.PopAxisAlignedClip();
                }
                for c in &want[same..] {
                    dc.SetTransform(&to(c.base));
                    dc.PushAxisAlignedClip(&r(c.a), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    held.push((*c).clone());
                }
                dc.SetTransform(&to(p.base));
                p.draw.play(gfx, dc);
            }
            for _ in 0..held.len() + 1 {
                dc.PopAxisAlignedClip();
            }
        }
    }
    pub fn pieces(&self) -> usize {
        self.pieces.len()
    }
    /// How many pixels are painted to get from this one to another of the same size. For checks.
    pub fn apart(&self, new: &Scene, (w, h): (i32, i32)) -> i64 {
        let all = Px::new(0, 0, w, h);
        damage(&self.marks(&all), &new.marks(&all), &[]).iter().map(Px::area).sum()
    }
    /// The same without some of its pieces.
    pub fn some(&self, mut keep: impl FnMut() -> bool) -> Scene {
        Scene { pieces: self.pieces.iter().filter(|_| keep()).cloned().collect(), scale: self.scale }
    }
}

fn c(v: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: v.r, g: v.g, b: v.b, a: v.a }
}
fn r(v: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: v.x, top: v.y, right: v.right(), bottom: v.bottom() }
}
fn brush(dc: &ID2D1DeviceContext, col: Color) -> Option<ID2D1SolidColorBrush> {
    unsafe { dc.CreateSolidColorBrush(&c(col), None).ok() }
}
fn gradient(dc: &ID2D1DeviceContext, stops: &[(f32, Color)], a: (f32, f32), b: (f32, f32)) -> Option<ID2D1LinearGradientBrush> {
    unsafe {
        let s: Vec<_> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: c(s.1) }).collect();
        let col = dc.cast::<ID2D1RenderTarget>().ok()?.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
        dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(a.0, a.1), endPoint: v2(b.0, b.1) }, None, &col).ok()
    }
}
/// The shadow around something written in this colour: `draw` puts it down moved by so much.
fn around(dc: &ID2D1DeviceContext, halo: Color, col: Color, draw: impl Fn(f32, f32, &ID2D1SolidColorBrush)) {
    // Dark writing on something bright stands out without one.
    if halo.a <= 0.0 || halo.contrast(col) < 4.0 {
        return;
    }
    if let Some(b) = brush(dc, halo.alpha(halo.a * col.a)) {
        for (x, y) in [(-0.9, 0.0), (0.9, 0.0), (0.0, -0.9), (0.0, 0.9), (0.0, 1.8)] {
            draw(x, y, &b);
        }
    }
}
fn path(gfx: &Gfx, build: impl FnOnce(&ID2D1GeometrySink)) -> Option<ID2D1PathGeometry1> {
    unsafe {
        let g = gfx.factory.CreatePathGeometry().ok()?;
        let s = g.Open().ok()?;
        build(&s);
        s.Close().ok()?;
        Some(g)
    }
}
#[allow(clippy::too_many_arguments)]
fn arc(gfx: &Gfx, dc: &ID2D1DeviceContext, (x, y): (f32, f32), radius: f32, width: f32, from: f32, to: f32, col: Color) {
    let len = (to - from).clamp(0.0, 1.0);
    if len >= 0.999 {
        if let Some(b) = brush(dc, col) {
            unsafe { dc.DrawEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: radius, radiusY: radius }, &b, width, None) }
        }
        return;
    }
    let at = |t: f32| {
        let (s, c) = (t * std::f32::consts::TAU).sin_cos();
        v2(x + radius * s, y - radius * c)
    };
    let g = path(gfx, |s| unsafe {
        s.BeginFigure(at(from), D2D1_FIGURE_BEGIN_HOLLOW);
        s.AddArc(&D2D1_ARC_SEGMENT {
            point: at(from + len),
            size: D2D_SIZE_F { width: radius, height: radius },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: if len > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
        });
        s.EndFigure(D2D1_FIGURE_END_OPEN);
    });
    if let (Some(g), Some(b)) = (g, brush(dc, col)) {
        unsafe { dc.DrawGeometry(&g, &b, width, &gfx.shared.round) }
    }
}
fn chart(gfx: &Gfx, dc: &ID2D1DeviceContext, a: Rect, values: &[f32], width: f32, col: Color, fill: bool) {
    let step = a.w / (values.len() - 1) as f32;
    let p = |i: usize| (a.x + i as f32 * step, a.bottom() - values[i].clamp(0.0, 1.0) * a.h);
    let curve = |s: &ID2D1GeometrySink| unsafe {
        for i in 1..values.len() {
            let (p0, p1) = (p(i - 1), p(i));
            let mx = (p0.0 + p1.0) / 2.0;
            s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(mx, p0.1), point2: v2(mx, p1.1), point3: v2(p1.0, p1.1) });
        }
    };
    if fill {
        let g = path(gfx, |s| unsafe {
            s.BeginFigure(v2(a.x, a.bottom()), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(v2(p(0).0, p(0).1));
            curve(s);
            s.AddLine(v2(a.right(), a.bottom()));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        });
        if let (Some(g), Some(b)) = (g, gradient(dc, &[(0.0, col.alpha(col.a * 0.35)), (1.0, col.alpha(0.0))], (a.x, a.y), (a.x, a.bottom()))) {
            unsafe { dc.FillGeometry(&g, &b, None) }
        }
    }
    let g = path(gfx, |s| unsafe {
        s.BeginFigure(v2(p(0).0, p(0).1), D2D1_FIGURE_BEGIN_HOLLOW);
        curve(s);
        s.EndFigure(D2D1_FIGURE_END_OPEN);
    });
    if let (Some(g), Some(b)) = (g, brush(dc, col)) {
        unsafe { dc.DrawGeometry(&g, &b, width, &gfx.shared.round) }
    }
}
