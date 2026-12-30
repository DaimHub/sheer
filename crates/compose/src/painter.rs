//! A small vocabulary for drawing interface: rounded boxes, text, icons, rings, charts.
//! All coordinates are device-independent pixels.
use crate::early::Letters;
use crate::gfx::Gfx;
use crate::reading::{reads_rtl, shown};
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
/// What Windows 10 has instead. Its glyphs do not sit in the middle of their box, and two are missing.
const OLD_ICONS: &str = "Segoe MDL2 Assets";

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

type Key = (u32, u16, Align, bool, bool, bool);
/// What a typeface is called, first for text and then for what is large and bold.
type Family = (HSTRING, HSTRING);

/// The sign that points the other way, for those that mean "back" and "further".
fn turned(glyph: char) -> char {
    match glyph {
        '\u{e76b}' => '\u{e76c}',
        '\u{e76c}' => '\u{e76b}',
        '\u{e72b}' => '\u{e72a}',
        g => g,
    }
}

/// Fonts; the same for every device.
pub struct Shared {
    dwrite: IDWriteFactory,
    old_icons: bool,
    formats: RefCell<HashMap<Key, IDWriteTextFormat>>,
    family: RefCell<Family>,
    /// Typefaces that came with the program.
    brought: RefCell<Option<(IDWriteFontCollection1, Family)>>,
    /// They were read ahead.
    ready: RefCell<Option<IDWriteFontCollection1>>,
    /// The language of the texts. It decides which typeface stands in for signs that the chosen one does not have.
    locale: RefCell<HSTRING>,
    /// The first of the ten digits that numbers are shown with.
    zero: Cell<char>,
    pub(crate) round: ID2D1StrokeStyle,
    /// Figures of equal width, so clocks and percentages do not wobble.
    tabular: IDWriteTypography,
    widths: RefCell<Widths>,
    paras: RefCell<Paras>,
    /// Texts that did not fit where they were drawn, once somebody asked for them.
    cut: RefCell<Option<std::collections::BTreeSet<String>>>,
    /// How often what letters look like has changed.
    age: Cell<u64>,
    /// How round corners are: 1 is as they were designed, 0 is square.
    corners: Cell<f32>,
}

pub(crate) fn system() -> Family {
    ("Segoe UI Variable Text".into(), "Segoe UI Variable Display".into())
}

/// The size of a line of text and how far below its middle the letters stand, by its text, size, weight and digits.
type Widths = HashMap<(String, u32, u16, char), (f32, f32, f32)>;
/// Paragraphs by their text, size, weight and width.
type Paras = HashMap<(String, u32, u16, u32, bool), Rc<Para>>;

/// A paragraph the way it is broken into rows, to draw it and to find places in it. Positions count characters.
pub struct Para {
    /// No other has the same.
    pub(crate) id: u64,
    pub(crate) layout: IDWriteTextLayout,
    /// Where each character begins in UTF-16, and where the last one ends.
    pub(crate) units: Vec<u32>,
    /// How far each character is from where its row begins, and the end of the last one.
    edges: Vec<f32>,
    /// Some of it runs the other way than the rest. There it takes Windows to say what stands where.
    mixed: bool,
    /// Read from right to left, and so its rows begin at the right edge.
    pub rtl: bool,
    pub rows: Vec<Row>,
    /// How wide it may get, or is with a word that does not fit.
    pub w: f32,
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
    /// How wide what stands in it is.
    pub w: f32,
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
    fn new(layout: IDWriteTextLayout, text: &str, rtl: bool) -> Result<Para> {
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
        let (mut u, mut y, mut rows, mut stops) = (0, 0.0, vec![], vec![]);
        for (i, l) in lines.iter().enumerate() {
            let end = u + l.length;
            // A word that is longer than a row leaves no space to stand before.
            let to = if i + 1 == lines.len() { place(end) } else { place(end - l.trailingWhitespaceLength.max(1)) };
            rows.push(Row { from: place(u), to: to.max(place(u)), y, h: l.height, w: 0.0 });
            // The spaces at its end do not count for its width.
            stops.push(end - l.trailingWhitespaceLength);
            y += l.height;
            u = end;
        }
        if rows.is_empty() {
            return Err(Error::empty());
        }
        const RIGHT_TO_LEFT: u16 = 1 << 4;
        let mixed = parts.iter().any(|p| (p._bitfield & RIGHT_TO_LEFT != 0) != rtl);
        let mut edges = vec![];
        let (mut u, mut x, mut row) = (0, 0.0, 0);
        for p in &parts {
            while rows.get(row + 1).is_some_and(|r: &Row| units[r.from] <= u) {
                (row, x) = (row + 1, 0.0);
            }
            let n = p.length as u32;
            // Several characters in one sign share its width.
            edges.extend(units[place(u)..place(u + n)].iter().map(|c| x + p.width * (c - u) as f32 / n as f32));
            x += p.width;
            if u < stops[row] {
                rows[row].w = x;
            }
            u += n;
        }
        edges.push(x);
        // What is too long goes over the edge at the end of the row, and only one of the two is the right one.
        let w = edges.iter().copied().filter(|_| !rtl).fold(unsafe { layout.GetMaxWidth() }, f32::max);
        Ok(Para { id: number(), layout, units, edges, mixed, rtl, rows, w, h: y })
    }
    /// How wide the text in it is, which is less than it may get.
    pub fn wide(&self) -> f32 {
        self.rows.iter().map(|r| r.w).fold(0.0, f32::max)
    }
    /// Which row a place is in.
    pub fn row(&self, at: usize) -> usize {
        self.rows.iter().rposition(|r| r.from <= at).unwrap_or(0)
    }
    /// Where the caret stands in front of a character. This and all that follows counts from the left edge, whichever way
    /// the text is read.
    pub fn x(&self, at: usize) -> f32 {
        let at = at.min(self.units.len() - 1);
        let far = self.edges.get(at).copied().unwrap_or(0.0);
        let r = self.rows[self.row(at)];
        // The ends are at the edges, also when the first or the last word runs the other way.
        if self.mixed && at > r.from && at < r.to {
            // Behind the character before it, as that is where the next one goes.
            let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
            if unsafe { self.layout.HitTestTextPosition(self.units[at - 1], true, &mut x, &mut y, &mut m) }.is_ok() {
                return x;
            }
        }
        if self.rtl {
            self.w - far
        } else {
            far
        }
    }
    /// The place in a row that is nearest to `x`.
    pub fn at(&self, row: usize, x: f32) -> usize {
        let Some(r) = self.rows.get(row) else { return 0 };
        let far = if self.rtl { self.w - x } else { x };
        if self.mixed && far > 0.0 && far < r.w {
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            if unsafe { self.layout.HitTestPoint(x, r.y + r.h / 2.0, &mut trail, &mut inside, &mut m) }.is_ok() {
                let u = m.textPosition + if trail.as_bool() { m.length } else { 0 };
                return self.units.partition_point(|x| *x < u).between(r.from, r.to);
            }
        }
        let away = |at: usize| (self.edges.get(at).copied().unwrap_or(0.0) - far).abs();
        (r.from..=r.to).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(r.from)
    }
    /// What the characters from `a` to `b` cover, row by row. There are several pieces where words run in both directions.
    pub fn covers(&self, a: usize, b: usize) -> Vec<Rect> {
        let rows = self.rows.iter().filter(|r| a <= r.to && b > r.from);
        rows.flat_map(|r| {
            let (a, b) = (a.max(r.from), b.min(r.to));
            let mut all = if self.mixed { stretches(&self.layout, self.units[a], self.units[b]) } else { vec![] };
            if all.is_empty() {
                let (l, e) = (self.x(a), self.x(b));
                all.push((l.min(e), l.max(e)));
            }
            all.into_iter().map(|(l, e)| rect(l, r.y, e - l, r.h))
        })
        .collect()
    }
}
/// Where a part of one row is, in as many pieces as there are changes of direction: their left and right edges.
fn stretches(l: &IDWriteTextLayout, from: u32, to: u32) -> Vec<(f32, f32)> {
    if from >= to {
        return vec![];
    }
    // Never more pieces than characters.
    let mut found = vec![DWRITE_HIT_TEST_METRICS::default(); (to - from) as usize];
    let mut n = 0;
    if unsafe { l.HitTestTextRange(from, to - from, 0.0, 0.0, Some(&mut found), &mut n) }.is_err() {
        return vec![];
    }
    let mut all: Vec<(f32, f32)> = vec![];
    for m in found.iter().take(n as usize) {
        let (mut left, mut right) = (m.left, m.left + m.width);
        // Pieces that touch are one.
        all.retain(|p| {
            let touch = p.0 <= right + 0.5 && left <= p.1 + 0.5;
            if touch {
                (left, right) = (left.min(p.0), right.max(p.1));
            }
            !touch
        });
        all.push((left, right));
    }
    all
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
            let mut s = Self {
                dwrite,
                old_icons: false,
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
                zero: Cell::new('0'),
                corners: Cell::new(1.0),
                round: factory.cast::<ID2D1Factory>()?.CreateStrokeStyle(&cap, None)?,
            };
            s.old_icons = !s.has_family(ICONS);
            Ok(s)
        }
    }
    /// A typeface that comes with the program, in files: how it is called for text, and for what is large and bold.
    pub fn bring(&self, files: &[&[u8]], text: &str, large: &str) -> Result<()> {
        let ready = self.ready.take();
        let all = ready.map_or_else(|| collection(&self.dwrite, files), Ok)?;
        *self.brought.borrow_mut() = Some((all, (text.into(), large.into())));
        Ok(())
    }
    /// From now on every corner has this part of the roundness it was designed with.
    pub fn set_corners(&self, part: f32) {
        self.corners.set(part);
    }
    /// The typeface of everything that is written: one that came with the program, or one of the system. Without a name it is
    /// the system's own, as for one that is not there.
    pub fn set_family(&self, name: &str) {
        let ours = self.brought.borrow().as_ref().map(|b| b.1.clone()).filter(|b| b.0 == name);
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
    /// A tag such as `ja-JP`, and the first of its digits. Returns whether that is news.
    pub fn set_locale(&self, tag: &str, zero: char) -> bool {
        let news = self.zero.replace(zero) != zero || *self.locale.borrow() != tag;
        if news {
            *self.locale.borrow_mut() = tag.into();
            self.forget();
        }
        news
    }
    /// The typefaces there are, by the names they have in the language of the texts. Those made of signs are left out, since
    /// nobody could read anything in them.
    pub fn families(&self) -> Vec<String> {
        let name = |c: &IDWriteFontCollection, i: u32| -> Result<Option<String>> {
            unsafe {
                let f = c.GetFontFamily(i)?;
                if f.GetFont(0)?.IsSymbolFont().as_bool() {
                    return Ok(None);
                }
                let names = f.GetFamilyNames()?;
                let (mut at, mut ok) = (0, BOOL(0));
                for l in [&*self.locale.borrow(), h!("en-us")] {
                    if !ok.as_bool() {
                        names.FindLocaleName(l, &mut at, &mut ok)?;
                    }
                }
                let at = if ok.as_bool() { at } else { 0 };
                let mut text = vec![0; names.GetStringLength(at)? as usize + 1];
                names.GetString(at, &mut text)?;
                Ok(Some(String::from_utf16_lossy(&text[..text.len() - 1])))
            }
        };
        let mut c = None;
        let count = unsafe { self.dwrite.GetSystemFontCollection(&mut c, true).ok().and(c.as_ref()).map_or(0, |c| c.GetFontFamilyCount()) };
        let mut all: Vec<String> = c.iter().flat_map(|c| (0..count).filter_map(|i| name(c, i).ok().flatten())).collect();
        all.sort_by_cached_key(|n| n.to_lowercase());
        all.dedup();
        all
    }
    pub fn has_family(&self, name: &str) -> bool {
        unsafe {
            let mut c = None;
            let (mut i, mut ok) = (0, BOOL(0));
            self.dwrite.GetSystemFontCollection(&mut c, false).is_ok() && c.is_some_and(|c: IDWriteFontCollection| c.FindFamilyName(&HSTRING::from(name), &mut i, &mut ok).is_ok()) && ok.as_bool()
        }
    }
    fn format(&self, size: f32, weight: u16, align: Align, wrap: bool, icon: bool, rtl: bool) -> Result<IDWriteTextFormat> {
        let key = ((size * 100.0) as u32, weight, align, wrap, icon, rtl);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        unsafe {
            let (fam, brought) = (self.family.borrow(), self.brought.borrow());
            let name = if icon {
                HSTRING::from(if self.old_icons { OLD_ICONS } else { ICONS })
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
            if rtl {
                f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
            }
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
        self.format(size, 400, Align::Center, false, true, false)
    }
    /// A sign the way the icon font of this Windows has it, and how far it has to be moved to sit in the middle of a box.
    pub(crate) fn sign_at(&self, glyph: char, f: &IDWriteTextFormat, (w, h): (f32, f32)) -> (char, (f32, f32)) {
        if !self.old_icons {
            return (glyph, (0.0, 0.0));
        }
        let glyph = match glyph {
            '\u{eea0}' => '\u{e7f1}',
            '\u{ed1a}' => '\u{e7b3}',
            g => g,
        };
        let over = unsafe { self.dwrite.CreateTextLayout(glyph.encode_utf16(&mut [0u16; 2]), f, w, h).and_then(|l| l.GetOverhangMetrics()) };
        (glyph, over.map_or((0.0, 0.0), |o| ((o.left - o.right) / 2.0, (o.top - o.bottom) / 2.0)))
    }
    /// A text in a box, as it is drawn. `rtl`: it is read from right to left.
    pub(crate) fn boxed(&self, s: &str, w: f32, h: f32, t: &TextStyle, rtl: bool) -> Result<IDWriteTextLayout> {
        unsafe {
            let f = self.format(t.size, t.weight, t.align, t.wrap, false, rtl)?;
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
    fn layout(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>, rtl: bool) -> Result<IDWriteTextLayout> {
        unsafe {
            let f = self.format(size, weight, Align::Left, wrap.is_some(), false, rtl)?;
            let l = self.dwrite.CreateTextLayout(&text.encode_utf16().collect::<Vec<_>>(), &f, wrap.unwrap_or(1e5), 1e5)?;
            l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX })?;
            Ok(l)
        }
    }
    /// Width and height of one line, or of a wrapped paragraph.
    pub fn measure(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> (f32, f32) {
        let (w, h, _) = self.measured(text, size, weight, wrap, self.zero.get());
        (w, h)
    }
    /// How far below the middle of the line its letters stand.
    pub fn baseline(&self, text: &str, size: f32, weight: u16) -> f32 {
        self.measured(text, size, weight, None, self.zero.get()).2
    }
    fn measured(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>, zero: char) -> (f32, f32, f32) {
        let key = (text.to_string(), (size * 100.0) as u32, weight, zero);
        if let Some(m) = self.widths.borrow().get(&key).filter(|_| wrap.is_none()) {
            return *m;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        let Ok(l) = self.layout(&shown(text, zero, false), size, weight, wrap, false).and_then(|l| unsafe { l.GetMetrics(&mut m) }.map(|()| l)) else { return (0.0, 0.0, 0.0) };
        let (w, h) = (m.widthIncludingTrailingWhitespace, m.height);
        if wrap.is_some() {
            return (w, h, 0.0);
        }
        // Both are asked for again with every picture, so it is worth it to find them out together.
        let (mut line, mut n) = ([DWRITE_LINE_METRICS::default()], 0);
        let ok = unsafe { l.GetLineMetrics(Some(&mut line), &mut n) };
        let out = (w, h, if ok.is_ok() { line[0].baseline - line[0].height / 2.0 } else { 0.0 });
        let mut all = self.widths.borrow_mut();
        if all.len() > 2000 {
            all.clear();
        }
        all.insert(key, out);
        out
    }
    /// A paragraph of this width. While somebody writes, only the one that changes is laid out again. `rtl`: how it is read.
    pub fn para(&self, text: &str, size: f32, weight: u16, w: f32, rtl: bool) -> Option<Rc<Para>> {
        let key = (text.to_string(), (size * 100.0) as u32, weight, (w * 100.0) as u32, rtl);
        if let Some(p) = self.paras.borrow().get(&key) {
            return Some(p.clone());
        }
        let p = Rc::new(self.layout(text, size, weight, Some(w), rtl).and_then(|l| Para::new(l, text, rtl)).ok()?);
        let mut all = self.paras.borrow_mut();
        if all.len() > 3000 {
            all.clear();
        }
        all.insert(key, p.clone());
        Some(p)
    }
    /// One line of what somebody types, with its own digits. It is exactly as wide as the text, so that places in it count
    /// from its left edge. `rtl`: how it is read.
    pub(crate) fn line(&self, text: &str, size: f32, weight: u16, rtl: bool) -> Result<(IDWriteTextLayout, f32)> {
        unsafe {
            let f = self.format(size, weight, Align::Left, false, false, rtl)?;
            let l = self.dwrite.CreateTextLayout(&text.encode_utf16().collect::<Vec<_>>(), &f, 1e5, 1e5)?;
            // It fits, so a rounding must not end it with an ellipsis.
            l.SetTrimming(&DWRITE_TRIMMING::default(), None)?;
            l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX })?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            l.SetMaxWidth(m.widthIncludingTrailingWhitespace)?;
            Ok((l, m.widthIncludingTrailingWhitespace))
        }
    }
    /// How wide a typed line is.
    pub fn typed(&self, text: &str, size: f32, weight: u16, rtl: bool) -> f32 {
        self.line(text, size, weight, rtl).map_or(0.0, |l| l.1)
    }
    /// How far from the left edge of a typed line the caret stands behind so many characters.
    pub fn caret_at(&self, text: &str, size: f32, weight: u16, at: usize, rtl: bool) -> f32 {
        let Ok((l, w)) = self.line(text, size, weight, rtl) else { return 0.0 };
        // The ends are at the edges, also when the first or the last word runs the other way.
        if at == 0 || at >= text.chars().count() {
            return if (at == 0) == rtl { w } else { 0.0 };
        }
        // Behind the character before it, as that is where the next one goes.
        let units = |n: usize| text.chars().take(n).map(char::len_utf16).sum::<usize>() as u32;
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        match unsafe { l.HitTestTextPosition(units(at - 1), true, &mut x, &mut y, &mut m) } {
            Ok(()) => x,
            Err(_) => 0.0,
        }
    }
    /// Where the characters from `from` to `to` are: left and right edges, counted from the left edge of a typed line. There
    /// are several pieces where words run in both directions.
    pub fn pieces(&self, text: &str, size: f32, weight: u16, (from, to): (usize, usize), rtl: bool) -> Vec<(f32, f32)> {
        let units = |n: usize| text.chars().take(n).map(char::len_utf16).sum::<usize>() as u32;
        self.line(text, size, weight, rtl).map_or(vec![], |(l, _)| stretches(&l, units(from), units(to)))
    }
    /// Which character of a typed line is at `x`, counted from its left edge.
    pub fn char_at(&self, text: &str, size: f32, weight: u16, x: f32, rtl: bool) -> usize {
        unsafe {
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            let Ok((l, w)) = self.line(text, size, weight, rtl) else { return 0 };
            if rtl && (x <= 0.0 || x >= w) {
                return if x <= 0.0 { text.chars().count() } else { 0 };
            }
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

/// What a view has said so far.
#[derive(Default)]
pub(crate) struct Said {
    pub pieces: Vec<Piece>,
    /// The plain shapes that hide what lies behind them, also where nobody looks. In pixels.
    plain: Vec<(Rect, Color)>,
}
/// Takes down what a view says there is, to be drawn when it is known what of it is new.
pub struct Painter<'a> {
    said: &'a RefCell<Said>,
    shared: &'a Shared,
    /// Where its area begins, in pixels.
    base: (f32, f32),
    pub scale: f32,
    pub size: (f32, f32),
    /// The thin shadow around text and signs, for glass that one can see through. None at first.
    pub halo: Color,
    /// How much of what is painted from here on shows: 1 is all of it.
    pub shows: f32,
    /// What can really be seen of the area; anything outside is not worth drawing.
    seen: Rect,
    clips: Vec<Rect>,
    clip: Option<Rc<Clip>>,
    mirrored: bool,
    /// Texts keep the digits they have.
    verbatim: Cell<bool>,
    /// Corners are as round as they are named.
    exact: Cell<bool>,
}
/// Up to twice this thickness, what is as round as can be is a line or a dot.
const LINE: f32 = 6.0;

pub(crate) fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl<'a> Painter<'a> {
    pub(crate) fn new(said: &'a RefCell<Said>, shared: &'a Shared, scale: f32, size: (f32, f32), seen: Rect) -> Self {
        let halo = Color::BLACK.alpha(0.0);
        Self { said, shared, base: (0.0, 0.0), scale, size, halo, shows: 1.0, seen, clips: vec![], clip: None, mirrored: false, verbatim: Cell::new(false), exact: Cell::new(false) }
    }
    /// Lay everything out from right to left. Who draws goes on counting from the left; only here it is turned around.
    /// Pictures, rings and the letters themselves stay as they are.
    pub fn mirror(&mut self, on: bool) {
        self.mirrored = on;
    }
    pub fn mirrored(&self) -> bool {
        self.mirrored
    }
    /// Draws what somebody has copied: with the digits it has, whatever the language.
    pub fn verbatim(&self, draw: impl FnOnce()) {
        let before = self.verbatim.replace(true);
        draw();
        self.verbatim.set(before);
    }
    /// Draws with just the corners that are named, whatever the user wants: faces and small numbers are always round.
    pub fn exactly(&self, draw: impl FnOnce()) {
        let before = self.exact.replace(true);
        draw();
        self.exact.set(before);
    }
    /// How round the corners of `a` are if they were designed with this radius. Lines keep their round ends, and dots stay dots.
    pub fn corner(&self, a: Rect, radius: f32) -> f32 {
        let (part, half) = (self.shared.corners.get(), a.w.min(a.h) / 2.0);
        if part == 1.0 || self.exact.get() || half <= LINE && radius > half - 0.01 {
            radius
        } else {
            (radius * part).min(half)
        }
    }
    fn zero(&self) -> char {
        if self.verbatim.get() {
            '0'
        } else {
            self.shared.zero.get()
        }
    }
    /// Where something really goes.
    fn at(&self, a: Rect) -> Rect {
        if self.mirrored {
            a.mirror(self.size.0)
        } else {
            a
        }
    }
    fn at_x(&self, x: f32) -> f32 {
        if self.mirrored {
            self.size.0 - x
        } else {
            x
        }
    }
    pub fn shared(&self) -> &'a Shared {
        self.shared
    }
    pub fn area(&self) -> Rect {
        rect(0.0, 0.0, self.size.0, self.size.1)
    }
    /// Whether any of `a` shows.
    pub fn sees(&self, a: Rect) -> bool {
        let a = self.at(a);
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
            self.said.borrow_mut().pieces.push(Piece { draw, base: self.base, clip: self.clip.clone(), mark: Mark { sum, at } });
        }
    }
    fn dim(&self, col: Color) -> Color {
        col.alpha(col.a * self.shows)
    }
    /// What colour `a` lies on, unless that is the glass.
    pub fn under(&self, a: Rect) -> Option<Color> {
        let a = self.real(a);
        let covers = |b: &Rect| (a.right().min(b.right()) - a.x.max(b.x)).max(0.0) * (a.bottom().min(b.bottom()) - a.y.max(b.y)).max(0.0) > 0.6 * a.w * a.h;
        self.said.borrow().plain.iter().rfind(|p| covers(&p.0)).map(|p| p.1)
    }
    /// Where it is on the whole picture, in pixels.
    fn real(&self, a: Rect) -> Rect {
        let (a, k) = (self.at(a), self.scale);
        rect(a.x * k + self.base.0, a.y * k + self.base.1, a.w * k, a.h * k)
    }
    fn hides(&self, a: Rect, col: Color) {
        if col.a * self.shows >= 0.5 {
            self.said.borrow_mut().plain.push((self.real(a), col));
        }
    }
    pub fn fill(&self, a: Rect, radius: f32, col: Color) {
        self.hides(a, col);
        if col.a > 0.0 && a.w > 0.0 && a.h > 0.0 && self.sees(a) {
            self.put(Draw::Fill { a: self.at(a), radius: self.corner(a, radius), col: self.dim(col) });
        }
    }
    pub fn fill_gradient(&self, a: Rect, radius: f32, stops: &[(f32, Color)], horizontal: bool) {
        let mut stops: Vec<_> = stops.iter().map(|s| (s.0, self.dim(s.1))).collect();
        if self.mirrored && horizontal {
            stops.reverse();
            stops.iter_mut().for_each(|s| s.0 = 1.0 - s.0);
        }
        self.put(Draw::Gradient { a: self.at(a), radius: self.corner(a, radius), stops, horizontal });
    }
    pub fn stroke(&self, a: Rect, radius: f32, width: f32, col: Color) {
        self.put(Draw::Stroke { a: self.at(a), radius: self.corner(a, radius), width, col: self.dim(col) });
    }
    pub fn circle(&self, x: f32, y: f32, radius: f32, col: Color) {
        self.hides(rect(x, y, 0.0, 0.0).inset(-radius, -radius), col);
        self.put(Draw::Circle { x: self.at_x(x), y, radius, col: self.dim(col) });
    }
    /// An arc from twelve o'clock, clockwise; `from` and `to` in 0..=1.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&self, x: f32, y: f32, radius: f32, width: f32, from: f32, to: f32, col: Color) {
        if to - from > 0.002 {
            // It begins at the top and runs like a clock in every language.
            self.put(Draw::Arc { x: self.at_x(x), y, radius, width, from, to, col: self.dim(col) });
        }
    }
    /// Closed outlines filled with a colour, counted from the corner of `a`. One inside of another is a hole.
    pub fn contours(&self, all: &[Vec<(f32, f32)>], a: Rect, col: Color) {
        self.put(Draw::Contours { all: all.to_vec(), a: self.at(a), col: self.dim(col) });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&self, x: f32, y: f32, radius: f32, width: f32, value: f32, col: Color, track: Color) {
        self.arc(x, y, radius, width, 0.0, 1.0, track);
        self.arc(x, y, radius, width, 0.0, value.clamp(0.0, 1.0), col);
    }
    /// A smooth line through `values` (0..=1, in the order one reads), optionally with a soft fill below.
    pub fn chart(&self, a: Rect, values: &[f32], width: f32, col: Color, fill: bool) {
        if values.len() > 1 {
            let mut values = values.to_vec();
            if self.mirrored {
                values.reverse();
            }
            self.put(Draw::Chart { a: self.at(a), values, width, col: self.dim(col), fill });
        }
    }
    /// One line, vertically centred in `a`, ending with an ellipsis when it does not fit.
    pub fn text(&self, s: &str, a: Rect, t: TextStyle) {
        if let Some(cut) = self.shared.cut.borrow_mut().as_mut() {
            let (w, h, _) = self.shared.measured(s, t.size, t.weight, t.wrap.then_some(a.w), self.zero());
            if a.w > 0.0 && if t.wrap { h > a.h + 0.5 } else { w > a.w + 0.05 } {
                cut.insert(s.to_string());
            }
        }
        if !s.is_empty() && a.w > 0.0 && self.sees(a) {
            // The sides of a text that is read from right to left are named the other way round.
            let rtl = self.mirrored && reads_rtl(s);
            let align = match t.align {
                Align::Left if self.mirrored != rtl => Align::Right,
                Align::Right if self.mirrored != rtl => Align::Left,
                a => a,
            };
            let s = shown(s, self.zero(), rtl).into_owned();
            self.put(Draw::Text { s, a: self.at(a), t: TextStyle { color: self.dim(t.color), align, ..t }, halo: self.halo, rtl });
        }
    }
    /// What somebody has typed or copied: whole, with the digits it has, and from the side where the layout begins. It is laid
    /// out just as `caret_at` and `pieces` see it, so a space at the end counts too.
    pub fn typed(&self, s: &str, a: Rect, size: f32, weight: u16, col: Color, rtl: bool) {
        if !s.is_empty() {
            let at = self.at(rect(a.x, a.y, self.shared.typed(s, size, weight, rtl), a.h));
            self.put(Draw::Typed { s: s.to_string(), a: at, size, weight, col: self.dim(col), halo: self.halo, rtl });
        }
    }
    /// What belongs to a text that begins at the edge: where this is when it stands there with another one, that is read as
    /// told and may begin at the other edge than the layout.
    pub fn beside(&self, rtl: bool, r: Rect) -> Rect {
        if rtl == self.mirrored {
            r
        } else {
            r.mirror(self.size.0)
        }
    }
    /// A part of a paragraph, as that counts it, when the paragraph is at this point.
    pub fn within(&self, para: &Para, x: f32, y: f32, r: Rect) -> Rect {
        rect(if self.mirrored { x + para.w - r.right() } else { x + r.x }, y + r.y, r.w, r.h)
    }
    /// A paragraph with its upper corner at this point.
    pub fn para(&self, para: &Rc<Para>, x: f32, y: f32, col: Color) {
        self.para_with(para, x, y, col, &[]);
    }
    /// The same with other colours for some of its characters.
    pub fn para_with(&self, para: &Rc<Para>, x: f32, y: f32, col: Color, parts: &[(usize, usize, Color)]) {
        let parts = parts.iter().map(|p| (p.0, p.1, self.dim(p.2))).collect();
        let x = self.at(rect(x, y, para.w, para.h)).x;
        self.put(Draw::Para { para: para.clone(), x, y, col: self.dim(col), halo: self.halo, parts });
    }
    pub fn measure(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.shared.measured(s, size, weight, None, self.zero()).0
    }
    /// How high the text gets when it is broken into lines of this width.
    pub fn height(&self, s: &str, size: f32, weight: u16, w: f32) -> f32 {
        self.shared.measured(s, size, weight, Some(w), self.zero()).1
    }
    /// A glyph from the system icon font, centred in `a`.
    pub fn icon(&self, glyph: char, a: Rect, size: f32, col: Color) {
        if self.sees(a) {
            let glyph = if self.mirrored { turned(glyph) } else { glyph };
            self.put(Draw::Icon { glyph, a: self.at(a), size, col: self.dim(col), halo: self.halo });
        }
    }
    /// The image covering `a` (cropped, never stretched), with rounded corners.
    pub fn image(&self, b: &Rc<Bitmap>, a: Rect, radius: f32, opacity: f32) {
        if self.sees(a) {
            self.put(Draw::Image { b: b.clone(), a: self.at(a), radius: self.corner(a, radius), opacity: opacity * self.shows });
        }
    }
    /// The whole image inside `a`, keeping its shape.
    pub fn image_fit(&self, b: &Rc<Bitmap>, a: Rect, opacity: f32) {
        if self.sees(a) {
            self.put(Draw::Fit { b: b.clone(), a: self.at(a), opacity: opacity * self.shows });
        }
    }
    /// Draw inside `r` as if it were a painter of its own.
    pub fn inner(&mut self, r: Rect, draw: impl FnOnce(&mut Painter)) {
        let r = self.at(r);
        let base = (self.base.0 + r.x * self.scale, self.base.1 + r.y * self.scale);
        // Things may stick out of `r`, so only the outer limits count.
        let seen = self.seen.offset(-r.x, -r.y);
        draw(&mut Painter { base, size: (r.w, r.h), seen, clips: vec![], clip: self.clip.clone(), verbatim: self.verbatim.clone(), exact: self.exact.clone(), ..*self });
    }
    pub fn clip(&mut self, a: Rect) {
        let a = self.at(a);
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
    fn one_number_rounds_every_corner() {
        let (sh, said) = (shared(), RefCell::default());
        let p = Painter::new(&said, &sh, 1.0, (400.0, 400.0), rect(0.0, 0.0, 400.0, 400.0));
        let (card, line, dot, face) = (rect(0.0, 0.0, 200.0, 40.0), rect(0.0, 0.0, 200.0, 4.0), rect(0.0, 0.0, 3.4, 5.0), rect(0.0, 0.0, 34.0, 34.0));
        let round = |part: f32| {
            sh.set_corners(part);
            [p.corner(card, 16.0), p.corner(card, 20.0), p.corner(face, 17.0), p.corner(line, 2.0), p.corner(dot, 2.0)]
        };
        assert_eq!(round(1.0), [16.0, 20.0, 17.0, 2.0, 2.0], "as they were designed");
        assert_eq!(round(0.5), [8.0, 10.0, 8.5, 2.0, 2.0], "a line and a dot stay what they are");
        assert_eq!(round(0.0), [0.0, 0.0, 0.0, 2.0, 2.0]);
        assert_eq!(round(1.5), [20.0, 20.0, 17.0, 2.0, 2.0], "never rounder than round");
        // What names its corners has just those, also in a part of the page.
        sh.set_corners(0.0);
        p.exactly(|| assert_eq!(p.corner(face, 17.0), 17.0));
        assert_eq!(p.corner(face, 17.0), 0.0);
    }
    #[test]
    fn places_in_a_paragraph() {
        let sh = shared();
        let text = "Le café 🙂 du matin, puis du pain et du beurre pour tout le monde";
        let p = sh.para(text, 14.0, 400, 120.0, false).unwrap();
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
        assert!(Rc::ptr_eq(&p, &sh.para(text, 14.0, 400, 120.0, false).unwrap()));
    }
    #[test]
    fn a_paragraph_from_right_to_left() {
        let sh = shared();
        let text = "اشتر الخبز والجبن من السوق قبل أن يغلق هذا المساء";
        let p = sh.para(text, 14.0, 400, 120.0, true).unwrap();
        assert!(p.rows.len() > 1 && p.rows.iter().all(|r| r.w > 20.0 && r.w <= 120.0), "{:?}", p.rows);
        for (i, r) in p.rows.iter().enumerate() {
            // It begins at the right edge, and what follows is further to the left.
            assert!((p.x(r.from) - 120.0).abs() < 0.1 && (p.x(r.to) - 120.0 + r.w).abs() < 0.1, "{} and {} in {r:?}", p.x(r.from), p.x(r.to));
            assert!((r.from..r.to).all(|at| p.x(at + 1) < p.x(at)));
            assert_eq!((p.at(i, 999.0), p.at(i, -50.0)), (r.from, r.to));
            assert!((r.from..=r.to).all(|at| p.at(i, p.x(at)) == at));
        }
        let all = p.covers(2, text.chars().count());
        assert_eq!(all.len(), p.rows.len());
        assert!((all[0].right() - p.x(2)).abs() < 0.1 && (all[1].right() - 120.0).abs() < 0.1);
        assert!((p.wide() - p.rows.iter().map(|r| r.w).fold(0.0, f32::max)).abs() < 0.1);
        // A name in Latin letters is one piece, right behind the word before it.
        let p = sh.para("هذا Smooth هنا", 14.0, 400, 300.0, true).unwrap();
        let (all, before) = (p.covers(4, 10), p.covers(0, 4));
        assert_eq!((all.len(), before.len()), (1, 1));
        assert!((all[0].w - sh.measure("Smooth", 14.0, 400, None).0).abs() < 1.0 && (all[0].right() - before[0].x).abs() < 1.0, "{all:?} behind {before:?}");
        // Read the other way it is another paragraph.
        assert_eq!(sh.para("هذا Smooth هنا", 14.0, 400, 300.0, false).unwrap().x(0), 0.0);
    }
    #[test]
    fn what_belongs_to_a_text_stands_where_it_begins() {
        let (sh, said) = (shared(), RefCell::default());
        let mut p = Painter::new(&said, &sh, 1.0, (400.0, 400.0), rect(0.0, 0.0, 400.0, 400.0));
        let near = |a: Rect, b: Rect| assert!((a.x - b.x).abs() < 0.01 && (a.y, a.w, a.h) == (b.y, b.w, b.h), "{a:?} is not {b:?}");
        let sign = rect(10.0, 5.0, 18.0, 18.0);
        let para = sh.para("two words", 14.0, 400, 200.0, false).unwrap();
        let words = para.covers(4, 9)[0];
        for mirrored in [false, true] {
            p.mirror(mirrored);
            near(p.at(p.beside(false, sign)), sign);
            near(p.at(p.beside(true, sign)), rect(372.0, 5.0, 18.0, 18.0));
            // The letters are drawn from the left in both, so what lies on them has to be there as well.
            let at = p.beside(false, rect(38.0, 5.0, para.w, para.h));
            near(p.at(at), rect(38.0, 5.0, para.w, para.h));
            near(p.at(p.within(&para, at.x, at.y, words)), words.offset(38.0, 5.0));
        }
    }
    /// How large a text is and where its letters stand is found out once and asked for with every picture. It is always that of
    /// this text, as it is written now, whatever was asked for first.
    #[test]
    fn a_text_is_as_large_as_it_is_written() {
        let sh = shared();
        let words = ["", "0", "12:45", "Tide", "日本語", "🙂", "Ärger", "100 %", "two\nlines"];
        let mut seed = 11u32;
        let mut roll = |n: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as usize % n
        };
        for _ in 0..600 {
            match roll(40) {
                0 => drop(sh.set_locale("ar-EG", '٠')),
                1 => drop(sh.set_locale("en-US", '0')),
                2 => sh.set_family(["", "Arial", "Tahoma"][roll(3)]),
                _ => {}
            }
            let (s, size, weight) = (format!("{}{}", words[roll(words.len())], words[roll(words.len())]), 9.0 + roll(20) as f32 / 2.0, [400, 600][roll(2)]);
            let (mut m, fresh) = (DWRITE_TEXT_METRICS::default(), sh.layout(&shown(&s, sh.zero.get(), false), size, weight, None, false).unwrap());
            unsafe { fresh.GetMetrics(&mut m).unwrap() };
            let all = lines(&fresh).unwrap();
            let line = if all.len() == 1 { all[0].baseline - all[0].height / 2.0 } else { 0.0 };
            if roll(2) == 0 {
                assert_eq!(sh.baseline(&s, size, weight), line, "{s:?} at {size}");
            }
            assert_eq!(sh.measure(&s, size, weight, None), (m.widthIncludingTrailingWhitespace, m.height), "{s:?} at {size}");
            assert_eq!(sh.baseline(&s, size, weight), line, "{s:?} at {size}");
        }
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
            let all = lines(&sh.boxed(&s, w, h, &t, false).unwrap()).unwrap();
            let high: f32 = all.iter().map(|l| l.height).sum();
            assert!(high <= h + 0.5 || all.len() == 1, "{} lines, {high} of {h}: {s:?}", all.len());
            // What fits stays as it is.
            let whole = lines(&sh.boxed(&s, w, 1e5, &t, false).unwrap()).unwrap();
            if whole.iter().map(|l| l.height).sum::<f32>() <= h {
                assert_eq!(all.len(), whole.len());
            }
        }
    }
    #[test]
    fn an_empty_paragraph_has_a_row() {
        let sh = shared();
        let (p, a) = (sh.para("", 14.0, 400, 100.0, false).unwrap(), sh.para("a", 14.0, 400, 100.0, false).unwrap());
        assert_eq!((p.rows.len(), p.rows[0].to, p.at(0, 50.0), p.x(0)), (1, 0, 0, 0.0));
        assert_eq!(p.h, a.h);
    }
}
