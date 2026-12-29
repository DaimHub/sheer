//! A small vocabulary for drawing interface: rounded boxes, text, icons, rings, charts.
//! All coordinates are device-independent pixels.
use crate::early::Letters;
use crate::gfx::Gfx;
use crate::scene::{Clip, Draw, Piece};
use smooth_shapes::color::Color;
use smooth_shapes::damage::{Mark, Px};
use smooth_shapes::{rect, Between, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::Vector2;

pub(crate) const ICONS: &str = "Segoe Fluent Icons";
const ICONS_FALLBACK: &str = "Segoe MDL2 Assets";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub align: Align,
    pub color: Color,
    /// Break into lines instead of ending with an ellipsis.
    pub wrap: bool,
}

type Key = (u32, u16, Align, bool, bool);
/// What a typeface is called, first for text and then for what is large and bold.
type Family = (HSTRING, HSTRING);

/// Fonts; the same for every device.
pub struct Shared {
    dwrite: IDWriteFactory,
    formats: RefCell<HashMap<Key, IDWriteTextFormat>>,
    family: RefCell<Family>,
    /// Typefaces that came with the program.
    brought: RefCell<Option<(IDWriteFontCollection1, Family)>>,
    /// They were read ahead.
    ready: RefCell<Option<IDWriteFontCollection1>>,
    /// The language of the texts. It decides which typeface stands in for signs that the chosen one does not have.
    locale: RefCell<HSTRING>,
    pub(crate) round: ID2D1StrokeStyle,
    /// Figures of equal width, so clocks and percentages do not wobble.
    tabular: IDWriteTypography,
    widths: RefCell<Widths>,
    paras: RefCell<Paras>,
    /// Texts that did not fit where they were drawn, once somebody asked for them.
    cut: RefCell<Option<std::collections::BTreeSet<String>>>,
    /// How often what letters look like has changed.
    age: Cell<u64>,
}

pub(crate) fn system() -> Family {
    ("Segoe UI Variable Text".into(), "Segoe UI Variable Display".into())
}

/// The size of a line of text, by its text, size and weight.
type Widths = HashMap<(String, u32, u16), (f32, f32)>;
/// Paragraphs by their text, size, weight and width.
type Paras = HashMap<(String, u32, u16, u32), Rc<Para>>;

/// A paragraph the way it is broken into rows, to draw it and to find places in it. Positions count characters.
pub struct Para {
    /// No other has the same.
    pub(crate) id: u64,
    pub(crate) layout: IDWriteTextLayout,
    /// Where each character begins in UTF-16, and where the last one ends.
    pub(crate) units: Vec<u32>,
    /// The left edge of each character in its row, and the end of the last one. A paragraph with text that runs from
    /// right to left has none: there it takes Windows to say what stands where.
    edges: Vec<f32>,
    pub rows: Vec<Row>,
    /// How wide it may get, or is with a word that does not fit.
    pub(crate) w: f32,
    pub h: f32,
}
/// A number that has not been used before.
fn number() -> u64 {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub from: usize,
    /// The last place for a caret in it: before the space where it was broken.
    pub to: usize,
    pub y: f32,
    pub h: f32,
}
/// The lines a text was broken into.
fn lines(layout: &IDWriteTextLayout) -> Result<Vec<DWRITE_LINE_METRICS>> {
    let (mut n, mut all) = (0, vec![]);
    unsafe {
        // The first question is how many there are.
        let _ = layout.GetLineMetrics(None, &mut n);
        all.resize(n as usize, DWRITE_LINE_METRICS::default());
        layout.GetLineMetrics(Some(&mut all), &mut n)?;
    }
    Ok(all)
}
impl Para {
    fn new(layout: IDWriteTextLayout, text: &str) -> Result<Para> {
        let mut units = vec![0];
        units.extend(text.chars().scan(0, |n, c| {
            *n += c.len_utf16() as u32;
            Some(*n)
        }));
        let place = |u: u32| units.partition_point(|x| *x < u);
        let (lines, mut parts, mut n) = (lines(&layout)?, vec![], 0);
        unsafe {
            let _ = layout.GetClusterMetrics(None, &mut n);
            parts.resize(n as usize, DWRITE_CLUSTER_METRICS::default());
            layout.GetClusterMetrics(Some(&mut parts), &mut n)?;
        }
        let (mut u, mut y, mut rows) = (0, 0.0, vec![]);
        for (i, l) in lines.iter().enumerate() {
            let end = u + l.length;
            // A word that is longer than a row leaves no space to stand before.
            let to = if i + 1 == lines.len() { place(end) } else { place(end - l.trailingWhitespaceLength.max(1)) };
            rows.push(Row { from: place(u), to: to.max(place(u)), y, h: l.height });
            y += l.height;
            u = end;
        }
        if rows.is_empty() {
            return Err(Error::empty());
        }
        const RIGHT_TO_LEFT: u16 = 1 << 4;
        let mut edges = vec![];
        if !parts.iter().any(|p| p._bitfield & RIGHT_TO_LEFT != 0) {
            let (mut u, mut x, mut row) = (0, 0.0, 0);
            for p in &parts {
                while rows.get(row + 1).is_some_and(|r: &Row| units[r.from] <= u) {
                    (row, x) = (row + 1, 0.0);
                }
                let n = p.length as u32;
                // Several characters in one sign share its width.
                edges.extend(units[place(u)..place(u + n)].iter().map(|c| x + p.width * (c - u) as f32 / n as f32));
                x += p.width;
                u += n;
            }
            edges.push(x);
        }
        let w = edges.iter().copied().fold(unsafe { layout.GetMaxWidth() }, f32::max);
        Ok(Para { id: number(), layout, units, edges, rows, w, h: y })
    }
    /// Which row a place is in.
    pub fn row(&self, at: usize) -> usize {
        self.rows.iter().rposition(|r| r.from <= at).unwrap_or(0)
    }
    /// The left edge of a character.
    pub fn x(&self, at: usize) -> f32 {
        let at = at.min(self.units.len() - 1);
        self.edges.get(at).copied().unwrap_or_else(|| {
            let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
            let _ = unsafe { self.layout.HitTestTextPosition(self.units[at], false, &mut x, &mut y, &mut m) };
            x
        })
    }
    /// The place in a row that is nearest to `x`.
    pub fn at(&self, row: usize, x: f32) -> usize {
        let Some(r) = self.rows.get(row) else { return 0 };
        if !self.edges.is_empty() {
            return (r.from..=r.to).min_by(|a, b| (self.x(*a) - x).abs().total_cmp(&(self.x(*b) - x).abs())).unwrap_or(r.from);
        }
        let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        if unsafe { self.layout.HitTestPoint(x, r.y + r.h / 2.0, &mut trail, &mut inside, &mut m) }.is_err() {
            return r.from;
        }
        let u = m.textPosition + if trail.as_bool() { m.length } else { 0 };
        self.units.partition_point(|x| *x < u).between(r.from, r.to)
    }
    /// What the characters from `a` to `b` cover, row by row.
    pub fn covers(&self, a: usize, b: usize) -> Vec<Rect> {
        let rows = self.rows.iter().filter(|r| a <= r.to && b > r.from);
        rows.map(|r| {
            let (l, e) = (self.x(a.max(r.from)), self.x(b.min(r.to)));
            rect(l.min(e), r.y, (e - l).abs(), r.h)
        })
        .collect()
    }
}

/// Typefaces out of files that are part of the program.
pub(crate) fn collection(dwrite: &IDWriteFactory, files: &[&[u8]]) -> Result<IDWriteFontCollection1> {
    unsafe {
        let factory: IDWriteFactory5 = dwrite.cast()?;
        let loader = factory.CreateInMemoryFontFileLoader()?;
        factory.RegisterFontFileLoader(&loader)?;
        let set = factory.CreateFontSetBuilder()?;
        for f in files {
            // Without an owner the loader keeps a copy of it.
            set.AddFontFile(&loader.CreateInMemoryFontFileReference(&factory, f.as_ptr() as _, f.len() as u32, None)?)?;
        }
        factory.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)
    }
}

impl Shared {
    pub(crate) fn new(factory: &ID2D1Factory1, letters: Letters) -> Result<Self> {
        unsafe {
            let cap = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() };
            let Letters { dwrite, brought } = letters;
            let tabular = dwrite.CreateTypography()?;
            tabular.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
            Ok(Self {
                dwrite,
                tabular,
                widths: Default::default(),
                paras: Default::default(),
                cut: Default::default(),
                age: Default::default(),
                formats: Default::default(),
                family: RefCell::new(system()),
                brought: Default::default(),
                ready: RefCell::new(brought),
                locale: Default::default(),
                round: factory.cast::<ID2D1Factory>()?.CreateStrokeStyle(&cap, None)?,
            })
        }
    }
    /// A typeface that comes with the program, in files: how it is called for text, and for what is large and bold.
    pub fn bring(&self, files: &[&[u8]], text: &str, large: &str) -> Result<()> {
        let ready = self.ready.take();
        let all = ready.map_or_else(|| collection(&self.dwrite, files), Ok)?;
        *self.brought.borrow_mut() = Some((all, (text.into(), large.into())));
        Ok(())
    }
    /// The typeface of everything that is written. Empty name: the one that came with the program, or else the system's own, as
    /// for one that is not there.
    pub fn set_family(&self, name: &str) {
        let ours = self.brought.borrow().as_ref().map(|b| b.1.clone()).filter(|_| name.is_empty());
        *self.family.borrow_mut() = ours.unwrap_or_else(|| if self.has_family(name) { (name.into(), name.into()) } else { system() });
        self.forget();
    }
    fn forget(&self) {
        self.age.set(self.age.get() + 1);
        self.formats.borrow_mut().clear();
        self.widths.borrow_mut().clear();
        self.paras.borrow_mut().clear();
    }
    /// Texts that were drawn since the last call and had to be cut. Nothing is collected before the first one.
    pub fn cut(&self) -> Vec<String> {
        self.cut.replace(Some(Default::default())).into_iter().flatten().collect()
    }
    /// A tag such as `ja-JP`.
    pub fn set_locale(&self, tag: &str) {
        if *self.locale.borrow() != tag {
            *self.locale.borrow_mut() = tag.into();
            self.forget();
        }
    }
    pub fn has_family(&self, name: &str) -> bool {
        unsafe {
            let mut c = None;
            let (mut i, mut ok) = (0, BOOL(0));
            self.dwrite.GetSystemFontCollection(&mut c, false).is_ok() && c.is_some_and(|c: IDWriteFontCollection| c.FindFamilyName(&HSTRING::from(name), &mut i, &mut ok).is_ok()) && ok.as_bool()
        }
    }
    fn format(&self, size: f32, weight: u16, align: Align, wrap: bool, icon: bool) -> Result<IDWriteTextFormat> {
        let key = ((size * 100.0) as u32, weight, align, wrap, icon);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        unsafe {
            let (fam, brought) = (self.family.borrow(), self.brought.borrow());
            let name = if icon {
                HSTRING::from(if self.has_family(ICONS) { ICONS } else { ICONS_FALLBACK })
            } else if size >= 18.0 && weight >= 600 {
                fam.1.clone()
            } else {
                fam.0.clone()
            };
            let from = brought.as_ref().filter(|b| !icon && b.1 == *fam).and_then(|b| b.0.cast::<IDWriteFontCollection>().ok());
            let f = self.dwrite.CreateTextFormat(&name, from.as_ref(), DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &*self.locale.borrow())?;
            f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(if wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER })?;
            f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            if !icon {
                let dots = self.dwrite.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            }
            self.formats.borrow_mut().insert(key, f.clone());
            Ok(f)
        }
    }
    /// The format of signs from the system's icon font.
    pub(crate) fn sign(&self, size: f32) -> Result<IDWriteTextFormat> {
        self.format(size, 400, Align::Center, false, true)
    }
    /// A text in a box, as it is drawn.
    pub(crate) fn line(&self, s: &str, w: f32, h: f32, t: &TextStyle) -> Result<IDWriteTextLayout> {
        unsafe {
            let f = self.format(t.size, t.weight, t.align, t.wrap, false)?;
            let of = |utf: &[u16]| {
                let l = self.dwrite.CreateTextLayout(utf, &f, w, h)?;
                l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: utf.len() as u32 })?;
                Ok::<_, Error>(l)
            };
            let mut utf: Vec<u16> = s.encode_utf16().collect();
            let mut l = of(&utf)?;
            if !t.wrap {
                return Ok(l);
            }
            // A paragraph with more lines than there is room for ends with the last one that is whole.
            let all = lines(&l)?;
            let fit = all.iter().scan(0.0, |y, l| Some((*y += l.height, *y).1)).take_while(|y| *y <= h + 0.5).count().max(1);
            if fit < all.len() {
                let last = &all[fit - 1];
                utf.truncate((all[..fit].iter().map(|l| l.length).sum::<u32>() - last.trailingWhitespaceLength) as usize);
                loop {
                    let from = utf.len();
                    utf.push('…' as u16);
                    l = of(&utf)?;
                    utf.truncate(from);
                    let now = lines(&l)?;
                    // Signs from another typeface can make a line higher than it was.
                    if from == 0 || now.len() == 1 || now.iter().map(|l| l.height).sum::<f32>() <= h + 0.5 {
                        break;
                    }
                    utf.pop();
                    // Not half a sign, and no space before the dots.
                    while utf.last().is_some_and(|u| (0xd800..0xdc00).contains(u) || *u == ' ' as u16) {
                        utf.pop();
                    }
                }
            }
            Ok(l)
        }
    }
    fn layout(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> Result<IDWriteTextLayout> {
        unsafe {
            let f = self.format(size, weight, Align::Left, wrap.is_some(), false)?;
            let l = self.dwrite.CreateTextLayout(&text.encode_utf16().collect::<Vec<_>>(), &f, wrap.unwrap_or(1e5), 1e5)?;
            l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX })?;
            Ok(l)
        }
    }
    /// Width and height of one line, or of a wrapped paragraph.
    pub fn measure(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> (f32, f32) {
        let key = (text.to_string(), (size * 100.0) as u32, weight);
        if let Some(m) = self.widths.borrow().get(&key).filter(|_| wrap.is_none()) {
            return *m;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        let Ok(()) = self.layout(text, size, weight, wrap).and_then(|l| unsafe { l.GetMetrics(&mut m) }) else { return (0.0, 0.0) };
        let out = (m.widthIncludingTrailingWhitespace, m.height);
        if wrap.is_none() {
            let mut w = self.widths.borrow_mut();
            if w.len() > 2000 {
                w.clear();
            }
            w.insert(key, out);
        }
        out
    }
    /// A paragraph of this width. While somebody writes, only the one that changes is laid out again.
    pub fn para(&self, text: &str, size: f32, weight: u16, w: f32) -> Option<Rc<Para>> {
        let key = (text.to_string(), (size * 100.0) as u32, weight, (w * 100.0) as u32);
        if let Some(p) = self.paras.borrow().get(&key) {
            return Some(p.clone());
        }
        let p = Rc::new(self.layout(text, size, weight, Some(w)).and_then(|l| Para::new(l, text)).ok()?);
        let mut all = self.paras.borrow_mut();
        if all.len() > 3000 {
            all.clear();
        }
        all.insert(key, p.clone());
        Some(p)
    }
    /// Which character is at `x`.
    pub fn char_at(&self, text: &str, size: f32, weight: u16, x: f32) -> usize {
        unsafe {
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            let Ok(l) = self.layout(text, size, weight, None) else { return 0 };
            if l.HitTestPoint(x, 1.0, &mut trail, &mut inside, &mut m).is_err() {
                return 0;
            }
            let u16s = m.textPosition as usize + if trail.as_bool() { m.length as usize } else { 0 };
            let mut n = 0;
            text.chars()
                .take_while(|c| {
                    n += c.len_utf16();
                    n <= u16s
                })
                .count()
        }
    }
}

/// An image in main memory; uploaded once per device.
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    /// Premultiplied BGRA.
    pub bgra: Vec<u8>,
    /// No other has the same. Where it lies in memory would not do: the next one may come to lie there.
    pub(crate) id: u64,
    gpu: RefCell<Option<(u64, ID2D1Bitmap1)>>,
}

impl Bitmap {
    pub fn new(w: u32, h: u32, bgra: Vec<u8>) -> Rc<Bitmap> {
        assert_eq!(bgra.len(), (w * h * 4) as usize);
        Rc::new(Bitmap { w, h, bgra, id: number(), gpu: RefCell::new(None) })
    }
    /// The one on the device that is painted with.
    pub(crate) fn on(&self, gfx: &Gfx, dc: &ID2D1DeviceContext) -> Option<ID2D1Bitmap1> {
        let gen = gfx.generation();
        if let Some((_, x)) = self.gpu.borrow().as_ref().filter(|g| g.0 == gen) {
            return Some(x.clone());
        }
        let format = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
        let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: format, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        let made = unsafe { dc.CreateBitmap(D2D_SIZE_U { width: self.w, height: self.h }, Some(self.bgra.as_ptr() as _), self.w * 4, &props) }.ok()?;
        *self.gpu.borrow_mut() = Some((gen, made.clone()));
        Some(made)
    }
}

/// Takes down what a view says there is, to be drawn when it is known what of it is new.
pub struct Painter<'a> {
    pieces: &'a RefCell<Vec<Piece>>,
    shared: &'a Shared,
    /// Where its area begins, in pixels.
    base: (f32, f32),
    pub scale: f32,
    pub size: (f32, f32),
    /// The thin shadow around text and signs, for glass that one can see through. None at first.
    pub halo: Color,
    /// How much of what is painted from here on shows: 1 is all of it.
    pub shows: f32,
    /// What can be seen of the area; anything outside is not worth drawing.
    seen: Rect,
    clips: Vec<Rect>,
    clip: Option<Rc<Clip>>,
}

pub(crate) fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl<'a> Painter<'a> {
    pub(crate) fn new(pieces: &'a RefCell<Vec<Piece>>, shared: &'a Shared, scale: f32, size: (f32, f32), seen: Rect) -> Self {
        Self { pieces, shared, base: (0.0, 0.0), scale, size, halo: Color::BLACK.alpha(0.0), shows: 1.0, seen, clips: vec![], clip: None }
    }
    pub fn shared(&self) -> &'a Shared {
        self.shared
    }
    pub fn area(&self) -> Rect {
        rect(0.0, 0.0, self.size.0, self.size.1)
    }
    /// Whether any of `a` shows.
    pub fn sees(&self, a: Rect) -> bool {
        a.x < self.seen.right() && a.right() > self.seen.x && a.y < self.seen.bottom() && a.bottom() > self.seen.y
    }
    fn px(&self, a: Rect) -> Px {
        let (k, (x, y)) = (self.scale, self.base);
        Px::new((a.x * k + x).floor() as i32, (a.y * k + y).floor() as i32, (a.right() * k + x).ceil() as i32, (a.bottom() * k + y).ceil() as i32)
    }
    fn put(&self, draw: Draw) {
        let at = self.px(draw.reach()).both(&self.px(self.seen));
        if !at.none() {
            let sum = draw.sum(self.base, self.clip.as_ref(), self.shared.age.get());
            self.pieces.borrow_mut().push(Piece { draw, base: self.base, clip: self.clip.clone(), mark: Mark { sum, at } });
        }
    }
    fn dim(&self, col: Color) -> Color {
        col.alpha(col.a * self.shows)
    }
    pub fn fill(&self, a: Rect, radius: f32, col: Color) {
        if col.a > 0.0 && a.w > 0.0 && a.h > 0.0 && self.sees(a) {
            self.put(Draw::Fill { a, radius, col: self.dim(col) });
        }
    }
    pub fn fill_gradient(&self, a: Rect, radius: f32, stops: &[(f32, Color)], horizontal: bool) {
        self.put(Draw::Gradient { a, radius, stops: stops.iter().map(|s| (s.0, self.dim(s.1))).collect(), horizontal });
    }
    /// The colours of a piece of glass, the way the compositor lays them over it.
    pub fn fill_glass(&self, a: Rect, radius: f32, tint: &[Color; 4]) {
        self.put(Draw::Glass { a, radius, tint: tint.map(|c| self.dim(c)) });
    }
    pub fn stroke(&self, a: Rect, radius: f32, width: f32, col: Color) {
        self.put(Draw::Stroke { a, radius, width, col: self.dim(col) });
    }
    pub fn circle(&self, x: f32, y: f32, radius: f32, col: Color) {
        self.put(Draw::Circle { x, y, radius, col: self.dim(col) });
    }
    /// An arc from twelve o'clock, clockwise; `from` and `to` in 0..=1.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&self, x: f32, y: f32, radius: f32, width: f32, from: f32, to: f32, col: Color) {
        if to - from > 0.002 {
            self.put(Draw::Arc { x, y, radius, width, from, to, col: self.dim(col) });
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&self, x: f32, y: f32, radius: f32, width: f32, value: f32, col: Color, track: Color) {
        self.arc(x, y, radius, width, 0.0, 1.0, track);
        self.arc(x, y, radius, width, 0.0, value.clamp(0.0, 1.0), col);
    }
    /// A smooth line through `values` (0..=1, left to right), optionally with a soft fill below.
    pub fn chart(&self, a: Rect, values: &[f32], width: f32, col: Color, fill: bool) {
        if values.len() > 1 {
            self.put(Draw::Chart { a, values: values.to_vec(), width, col: self.dim(col), fill });
        }
    }
    /// One line, vertically centred in `a`, ending with an ellipsis when it does not fit.
    pub fn text(&self, s: &str, a: Rect, t: TextStyle) {
        if let Some(cut) = self.shared.cut.borrow_mut().as_mut() {
            let (w, h) = self.shared.measure(s, t.size, t.weight, t.wrap.then_some(a.w));
            if a.w > 0.0 && if t.wrap { h > a.h + 0.5 } else { w > a.w + 0.5 } {
                cut.insert(s.to_string());
            }
        }
        if !s.is_empty() && a.w > 0.0 && self.sees(a) {
            self.put(Draw::Text { s: s.to_string(), a, t: TextStyle { color: self.dim(t.color), ..t }, halo: self.halo });
        }
    }
    /// A paragraph with its upper left corner at this point.
    pub fn para(&self, para: &Rc<Para>, x: f32, y: f32, col: Color) {
        self.para_with(para, x, y, col, &[]);
    }
    /// The same with other colours for some of its characters.
    pub fn para_with(&self, para: &Rc<Para>, x: f32, y: f32, col: Color, parts: &[(usize, usize, Color)]) {
        let parts = parts.iter().map(|p| (p.0, p.1, self.dim(p.2))).collect();
        self.put(Draw::Para { para: para.clone(), x, y, col: self.dim(col), halo: self.halo, parts });
    }
    pub fn measure(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.shared.measure(s, size, weight, None).0
    }
    /// How high the text gets when it is broken into lines of this width.
    pub fn height(&self, s: &str, size: f32, weight: u16, w: f32) -> f32 {
        self.shared.measure(s, size, weight, Some(w)).1
    }
    /// A glyph from the system icon font, centred in `a`.
    pub fn icon(&self, glyph: char, a: Rect, size: f32, col: Color) {
        if self.sees(a) {
            self.put(Draw::Icon { glyph, a, size, col: self.dim(col), halo: self.halo });
        }
    }
    /// The image covering `a` (cropped, never stretched), with rounded corners.
    pub fn image(&self, b: &Rc<Bitmap>, a: Rect, radius: f32, opacity: f32) {
        if self.sees(a) {
            self.put(Draw::Image { b: b.clone(), a, radius, opacity: opacity * self.shows });
        }
    }
    /// The whole image inside `a`, keeping its shape.
    pub fn image_fit(&self, b: &Rc<Bitmap>, a: Rect, opacity: f32) {
        if self.sees(a) {
            self.put(Draw::Fit { b: b.clone(), a, opacity: opacity * self.shows });
        }
    }
    /// Draw inside `r` as if it were a painter of its own.
    pub fn inner(&mut self, r: Rect, draw: impl FnOnce(&mut Painter)) {
        let base = (self.base.0 + r.x * self.scale, self.base.1 + r.y * self.scale);
        // Things may stick out of `r`, so only the outer limits count.
        let seen = self.seen.offset(-r.x, -r.y);
        draw(&mut Painter { base, size: (r.w, r.h), seen, clips: vec![], clip: self.clip.clone(), ..*self });
    }
    pub fn clip(&mut self, a: Rect) {
        self.clips.push(self.seen);
        let s = self.seen;
        let (x, y) = (s.x.max(a.x), s.y.max(a.y));
        self.seen = rect(x, y, (s.right().min(a.right()) - x).max(0.0), (s.bottom().min(a.bottom()) - y).max(0.0));
        self.clip = Some(Rc::new(Clip { a, base: self.base, under: self.clip.take() }));
    }
    pub fn unclip(&mut self) {
        if let Some(s) = self.clips.pop() {
            self.seen = s;
            self.clip = self.clip.take().and_then(|c| c.under.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn places_in_a_paragraph() {
        let sh = shared();
        let text = "Le café 🙂 du matin, puis du pain et du beurre pour tout le monde";
        let p = sh.para(text, 14.0, 400, 120.0).unwrap();
        let n = text.chars().count();
        assert!(p.rows.len() > 2, "{:?}", p.rows);
        assert_eq!((p.rows[0].from, p.rows.last().unwrap().to), (0, n));
        let c: Vec<char> = text.chars().collect();
        for (i, r) in p.rows.iter().enumerate() {
            assert!(r.from < r.to && r.h > 10.0);
            if let Some(next) = p.rows.get(i + 1) {
                // Broken at a space, and the caret stands before it.
                assert_eq!((next.from, c[r.to]), (r.to + 1, ' '), "{:?}", p.rows);
                assert!((next.y - r.y - r.h).abs() < 0.1);
            }
            assert_eq!((p.at(i, -50.0), p.at(i, 9999.0)), (r.from, r.to));
            assert!(p.x(r.from).abs() < 1.0 && p.x(r.to) <= 121.0);
            for at in r.from..r.to {
                assert_eq!((p.row(at), p.at(i, p.x(at) + 0.5)), (i, at), "{at} in {:?}", p.rows);
            }
        }
        assert!((p.h - sh.measure(text, 14.0, 400, Some(120.0)).1).abs() < 0.5);
        let all = p.covers(2, n);
        assert_eq!(all.len(), p.rows.len());
        assert!((all[0].x - p.x(2)).abs() < 0.1 && all[1].x.abs() < 1.0);
        assert!(p.covers(3, 3).iter().all(|r| r.w == 0.0));
        assert!(Rc::ptr_eq(&p, &sh.para(text, 14.0, 400, 120.0).unwrap()));
    }
    #[test]
    fn a_text_stays_in_its_box() {
        let sh = shared();
        let words = ["a", "of", "tide", "harbour", "🙂", "Donaudampfschifffahrtsgesellschaftskapitänsmützenabzeichen", "\n", "\n\n", "  ", "日本語", "l'été"];
        let mut seed = 7u32;
        let mut roll = |n: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as usize % n
        };
        for _ in 0..300 {
            let s: Vec<&str> = (0..roll(40)).map(|_| words[roll(words.len())]).collect();
            let s = s.join(" ");
            let (size, w, h) = (10.0 + roll(12) as f32, 20.0 + roll(300) as f32, roll(120) as f32);
            let t = TextStyle { size, weight: 400, align: Align::Left, color: Color::BLACK, wrap: true };
            let all = lines(&sh.line(&s, w, h, &t).unwrap()).unwrap();
            let high: f32 = all.iter().map(|l| l.height).sum();
            assert!(high <= h + 0.5 || all.len() == 1, "{} lines, {high} of {h}: {s:?}", all.len());
            // What fits stays as it is.
            let whole = lines(&sh.line(&s, w, 1e5, &t).unwrap()).unwrap();
            if whole.iter().map(|l| l.height).sum::<f32>() <= h {
                assert_eq!(all.len(), whole.len());
            }
        }
    }
    #[test]
    fn an_empty_paragraph_has_a_row() {
        let sh = shared();
        let (p, a) = (sh.para("", 14.0, 400, 100.0).unwrap(), sh.para("a", 14.0, 400, 100.0).unwrap());
        assert_eq!((p.rows.len(), p.rows[0].to, p.at(0, 50.0), p.x(0)), (1, 0, 0, 0.0));
        assert_eq!(p.h, a.h);
    }
}
