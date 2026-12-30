//! Colours: the accent taken from the wallpaper and the palettes built from it.
use crate::Between;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: ((hex >> 16) & 255) as f32 / 255.0, g: ((hex >> 8) & 255) as f32 / 255.0, b: (hex & 255) as f32 / 255.0, a: 1.0 }
}

impl Color {
    pub const WHITE: Color = rgb(0xffffff);
    pub const BLACK: Color = rgb(0);
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
    pub fn luminance(self) -> f32 {
        let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn hsl(self) -> (f32, f32, f32) {
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        let (l, d) = ((mx + mn) / 2.0, mx - mn);
        if d < 1e-5 {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let h = if mx == self.r {
            ((self.g - self.b) / d).rem_euclid(6.0)
        } else if mx == self.g {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };
        (h * 60.0, s.min(1.0), l)
    }
    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r, g, b) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        Color { r: r + m, g: g + m, b: b + m, a: 1.0 }
    }
    /// Red, green and blue as Windows wants them.
    pub fn bytes(self) -> [u8; 3] {
        [self.r, self.g, self.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
    pub fn hex(self) -> String {
        let [r, g, b] = self.bytes();
        format!("#{r:02x}{g:02x}{b:02x}")
    }
    /// As style sheets write it: `rgb(47, 124, 246)`.
    pub fn css_rgb(self) -> String {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("rgb({}, {}, {})", q(self.r), q(self.g), q(self.b))
    }
    /// As style sheets write it: `hsl(217, 92%, 57%)`.
    pub fn css_hsl(self) -> String {
        let (h, s, l) = self.hsl();
        // A hue of 359.6 is a red again.
        format!("hsl({}, {}%, {}%)", h.round() as u32 % 360, (s * 100.0).round() as u32, (l * 100.0).round() as u32)
    }
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.trim().trim_start_matches('#');
        (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(rgb)
    }
}

/// The hue covering the most of an image, weighted towards colours that read as colours.
/// `None` for a grey image.
pub fn accent(rgba: &[u8]) -> Option<Color> {
    let mut w = [0f32; 36];
    let mut sum = [(0f32, 0f32, 0f32); 36];
    let mut n = 0f32;
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
        let c = Color { r: p[0] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[2] as f32 / 255.0, a: 1.0 };
        let (h, s, l) = c.hsl();
        n += 1.0;
        let k = s * (1.0 - (2.0 * l - 1.0).abs()).powf(0.7);
        if k < 0.06 {
            continue;
        }
        let i = (h / 10.0) as usize % 36;
        w[i] += k;
        sum[i].0 += c.r * k;
        sum[i].1 += c.g * k;
        sum[i].2 += c.b * k;
    }
    let smooth = |i: usize| w[i] + 0.6 * (w[(i + 1) % 36] + w[(i + 35) % 36]);
    let i = (0..36).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b)))?;
    if w[i] < n * 0.004 || w[i] == 0.0 {
        return None;
    }
    let c = Color { r: sum[i].0 / w[i], g: sum[i].1 / w[i], b: sum[i].2 / w[i], a: 1.0 };
    Some(vivid(c))
}

/// Same hue, in the range where it works as an accent on dark and light glass.
pub fn vivid(c: Color) -> Color {
    let (h, s, l) = c.hsl();
    readable(Color::from_hsl(h, s.clamp(0.55, 0.85), l.clamp(0.58, 0.68)))
}
/// Same colour, only lighter where it would be lost on dark glass. A grey one stays grey.
pub fn readable(mut out: Color) -> Color {
    // Blues and violets look darker than their lightness says.
    for _ in 0..16 {
        if out.contrast(rgb(0x131318)) >= 5.0 {
            break;
        }
        out = out.mix(Color::WHITE, 0.08);
    }
    out
}

/// Colours that go with each other and stand out on dark glass. Each panel has one of them.
pub mod hue {
    use super::{rgb, Color};
    pub const SKY: Color = rgb(0x5eb8ff);
    pub const IRIS: Color = rgb(0xa08fff);
    pub const ROSE: Color = rgb(0xff8ab8);
    pub const CORAL: Color = rgb(0xff8069);
    pub const AMBER: Color = rgb(0xffb04a);
    pub const SUN: Color = rgb(0xffd84f);
    pub const LEAF: Color = rgb(0x84dd6e);
    pub const MINT: Color = rgb(0x4bdcb4);
    /// Fired clay. Unlike coral it cannot be taken for a warning.
    pub const CLAY: Color = rgb(0xe39a78);
    /// Hardly a colour, for what is about everything at once.
    pub const STEEL: Color = rgb(0xc3cad6);
    /// The one of the wallpaper as long as nobody has looked at that.
    pub const START: Color = rgb(0x7aa2f7);
    /// Those to choose from in the settings.
    pub const ALL: [&str; 8] = ["#5eb8ff", "#a08fff", "#ff8ab8", "#ff8069", "#ffb04a", "#ffd84f", "#84dd6e", "#4bdcb4"];
}
/// What the glass is coloured with, if nobody asks for something else: hardly anything.
pub const COAL: Color = rgb(0x19191c);
/// What is dragged out of the program lies on this, as nothing shines through there: dark and light.
pub const SHEET: Color = rgb(0x26262b);
pub const PAPER: Color = rgb(0xf6f6f8);
/// The red that programs use for their numbers, dark enough for white letters.
pub const BADGE: Color = rgb(0xd92d3a);

/// The colours of a contrast theme of Windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contrast {
    pub window: Color,
    pub text: Color,
    pub highlight: Color,
    pub highlight_text: Color,
    pub link: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub text: Color,
    /// What is written on something as bright as the text.
    pub on_text: Color,
    pub dim: Color,
    pub faint: Color,
    /// The thin shadow around what is written on glass that one can see through.
    pub halo: Color,
    pub card: Color,
    /// Buttons and the empty part of sliders, rings and switches.
    pub track: Color,
    /// What fields and pickers sit in, and what lies on top there: the chosen item.
    pub well: Color,
    pub raised: Color,
    /// The light under the pointer, and the one for what is so bright itself, or so dark, that this one would be lost on it.
    pub glow: Color,
    pub dusk: Color,
    pub line: Color,
    /// What stands out, in words, signs and surfaces alike, and what is written on it.
    pub accent: Color,
    pub on_accent: Color,
    /// Glass tint, top and bottom.
    pub tint: (Color, Color),
    /// The opaque fallback when Windows' transparency effects are off.
    pub solid: Color,
    /// The border of the glass, top and bottom.
    pub rim: (Color, Color),
    /// Set in a contrast theme: shapes get this outline, because a faint fill does not show them there.
    pub edge: Option<Color>,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
}

/// The light that comes through blurred glass: black becomes `from` and white becomes `to`. With a `bend` below 1 the darker
/// half loses less than the brighter one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haze {
    pub from: f32,
    pub to: f32,
    pub bend: f32,
}
impl Haze {
    /// So bright a white page may be behind dark glass, and so dark a black one behind light glass.
    const BRIGHT: f32 = 0.2;
    const PALE: f32 = 0.8;
    pub fn of(&self, v: f32) -> f32 {
        self.from + (self.to - self.from) * v.clamp(0.0, 1.0).powf(self.bend)
    }
}

impl Palette {
    /// `glass` is what the glass is coloured with; `strength` says how much of it there is, from 0 (nothing at all) to 1 (nothing
    /// shines through).
    pub fn new(dark: bool, accent: Color, glass: Color, strength: f32) -> Self {
        let strength = strength.clamp(0.0, 1.0);
        let body = |more: f32| (strength + more * strength).min(1.0);
        // The more shines through, the less of the quieter text may be lost in it.
        let through = 1.0 - strength;
        let new = if dark {
            let glass = shade(glass);
            let base = glass.mix(Color::BLACK, 0.2);
            let deep = glass.mix(Color::BLACK, 0.45);
            Self {
                dark,
                text: PAPER,
                on_text: rgb(0x111114),
                dim: Color::WHITE.alpha(0.72 + 0.14 * through),
                faint: Color::WHITE.alpha(0.56 + 0.13 * through),
                halo: Color::BLACK.alpha(0.0),
                card: Color::WHITE.alpha(0.08),
                track: Color::WHITE.alpha(0.13),
                well: Color::WHITE.alpha(0.08),
                raised: Color::WHITE.alpha(0.19),
                glow: Color::WHITE.alpha(0.07),
                dusk: Color::BLACK.alpha(0.09),
                line: Color::WHITE.alpha(0.09),
                accent,
                on_accent: ink(accent),
                tint: (base.alpha(body(0.0)), deep.alpha(body(0.08))),
                solid: base,
                rim: (Color::WHITE.alpha(0.17), Color::WHITE.alpha(0.051)),
                edge: None,
                good: rgb(0x4ade80),
                warn: rgb(0xfbbf24),
                bad: rgb(0xf87171),
            }
        } else {
            // White glass needs more body than black, or a dark wallpaper makes it look dirty. Where none is wanted there is none.
            let least = 0.38 * (strength / 0.05).min(1.0);
            let body = |more: f32| 1.0 - (1.0 - body(more)) * (1.0 - least);
            let (h, s, _) = glass.hsl();
            let base = Color::from_hsl(h, 0.30 * s.min(0.6) / 0.6, 0.97);
            let deep = base.mix(Color::from_hsl(h, 0.35 * s.min(0.6) / 0.6, 0.9), 0.6);
            Self {
                dark,
                text: rgb(0x16161a),
                on_text: Color::WHITE,
                dim: Color::BLACK.alpha(0.70 + 0.12 * through),
                faint: Color::BLACK.alpha(0.58 + 0.12 * through),
                halo: Color::WHITE.alpha(0.0),
                card: Color::WHITE.alpha(0.46),
                track: Color::BLACK.alpha(0.08),
                well: Color::BLACK.alpha(0.055),
                raised: Color::WHITE.alpha(0.88),
                glow: Color::BLACK.alpha(0.045),
                dusk: Color::WHITE.alpha(0.07),
                line: Color::BLACK.alpha(0.08),
                accent,
                on_accent: Color::WHITE,
                tint: (base.alpha(body(0.0)), deep.alpha(body(0.06))),
                solid: base.mix(deep, 0.5),
                rim: (Color::WHITE.alpha(0.7), Color::WHITE.alpha(0.21)),
                edge: None,
                good: deepen(rgb(0x16a34a), Self::DEEP),
                warn: deepen(rgb(0xb45309), Self::DEEP),
                bad: deepen(rgb(0xdc2626), Self::DEEP),
            }
        };
        Self { good: new.written(new.good), warn: new.written(new.warn), bad: new.written(new.bad), ..new }.with(accent)
    }
    /// How much words in a colour stand out from white, on light glass.
    const DEEP: f32 = 6.0;
    /// A colour for words. On dark glass with a white page behind it takes a lighter one than on black.
    fn written(&self, mut c: Color) -> Color {
        if self.dark {
            let page = Color::BLACK.mix(Color::WHITE, self.haze().to);
            let bare = page.mix(self.tint.0.alpha(1.0), self.tint.0.a);
            let card = bare.mix(self.card.alpha(1.0), self.card.a);
            while c.contrast(card) < 4.6 && c.luminance() < 0.95 {
                c = c.mix(Color::WHITE, 0.04);
            }
        }
        c
    }
    /// Only the colours of the theme, and nothing that lets the desktop shine through.
    pub fn contrast(c: Contrast) -> Self {
        // People can put together themes of their own, also ones where the highlight is lost on the background.
        let (accent, on_accent) = if c.highlight.contrast(c.window) >= 3.0 { (c.highlight, c.highlight_text) } else { (c.text, c.window) };
        let warn = if c.link.contrast(c.window) >= 4.5 { c.link } else { c.text };
        Self {
            dark: c.window.luminance() < c.text.luminance(),
            text: c.text,
            on_text: c.window,
            halo: c.window.alpha(0.0),
            dim: c.text,
            faint: c.text,
            card: c.window,
            track: c.window.mix(c.text, 0.25),
            well: c.window,
            raised: c.window,
            glow: accent.alpha(0.3),
            dusk: on_accent.alpha(0.3),
            line: c.text,
            accent,
            on_accent,
            tint: (c.window, c.window),
            solid: c.window,
            rim: (c.text, c.text),
            edge: Some(c.text),
            good: c.text,
            warn,
            bad: warn,
        }
    }
    /// The light under the pointer on something in this colour.
    pub fn glow_on(&self, c: Color) -> Color {
        let (a, b) = (self.glow.contrast(c), self.dusk.contrast(c));
        if a < 2.5 && a < b {
            self.dusk
        } else {
            self.glow
        }
    }
    /// For glass that shows what lies behind as it is. The less colour there is in it, the closer the quieter text comes to the rest,
    /// and with too little its text needs a shadow.
    pub fn clear(self) -> Self {
        let body = self.tint.0.a;
        let louder = |c: Color| c.alpha(c.a + (0.92 - c.a) * (1.0 - body).sqrt());
        let lost = (1.0 - body / Self::ENOUGH).max(0.0);
        Self { halo: self.halo.alpha(0.66 * lost.sqrt()), dim: louder(self.dim), faint: louder(self.faint), ..self }
    }
    /// So much colour in see-through glass is enough to read what is on it.
    const ENOUGH: f32 = 0.7;
    /// What the glass does to the light it blurs. A white page behind dark glass must not outshine what is written on it, and a
    /// black one behind light glass must not swallow it. So the less colour there is in the glass, the more it holds back there,
    /// while what is neither bright nor dark stays the same.
    pub fn haze(&self) -> Haze {
        let (body, tint) = (self.tint.0.a, self.tint.0);
        // What may be left of the brightest or the darkest page, before the glass adds its own colour.
        let limit = |most: f32, own: f32| if body < 1.0 { (most - own * body) / (1.0 - body) } else { most };
        if self.dark {
            let light = (body - 1.5).exp2();
            let most = limit(Haze::BRIGHT, tint.r.max(tint.g).max(tint.b).min(Haze::BRIGHT)).min(light);
            // At a quarter of full brightness it makes no difference.
            Haze { from: 0.0, to: most, bend: 1.0 - (light / most).log2() / 2.0 }
        } else {
            Haze { from: limit(Haze::PALE, tint.r.min(tint.g).min(tint.b)).between(0.0, 1.0), to: 1.0, bend: 1.0 }
        }
    }
    /// The same, with another colour for what stands out. A contrast theme has none but its own.
    pub fn with(self, accent: Color) -> Self {
        if self.edge.is_some() {
            return self;
        }
        let accent = if self.dark { self.written(accent) } else { deepen(accent, Self::DEEP) };
        Self { accent, on_accent: ink(accent), ..self }
    }
    /// The same without any colour: what stands out is as bright as the text.
    pub fn plain(self) -> Self {
        if self.edge.is_some() {
            return self;
        }
        Self { accent: self.text, on_accent: self.on_text, ..self }
    }
}
/// Dark enough for white text to lie on it anywhere.
fn shade(mut c: Color) -> Color {
    while c.contrast(Color::WHITE) < 14.0 {
        c = c.mix(Color::BLACK, 0.08);
    }
    c
}
/// What is written on a colour.
pub fn ink(c: Color) -> Color {
    let dark = rgb(0x101014);
    if c.contrast(dark) >= c.contrast(Color::WHITE) {
        dark
    } else {
        Color::WHITE
    }
}
/// The same hue, dark enough for so much contrast with white. Black mixed into it would make mud of a yellow.
fn deepen(mut c: Color, contrast: f32) -> Color {
    let (h, s, mut l) = c.hsl();
    while c.contrast(Color::WHITE) < contrast {
        l -= 0.01;
        c = Color::from_hsl(h, s.min(0.85), l);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_can_be_nothing_at_all() {
        for dark in [true, false] {
            let of = |s: f32| Palette::new(dark, hue::SKY, COAL, s);
            assert_eq!((of(0.0).tint.0.a, of(0.0).tint.1.a), (0.0, 0.0), "dark {dark}");
            assert!((0..100).all(|i| of(i as f32 / 100.0).tint.0.a < of((i + 1) as f32 / 100.0).tint.0.a), "more of it is more, dark {dark}");
            let h = of(0.0).haze();
            assert!([h.from, h.to, h.bend, h.of(0.5)].iter().all(|v| v.is_finite()));
        }
    }
    #[test]
    fn written_for_style_sheets() {
        for (c, in_rgb, in_hsl) in [(0x2f7cf6, "rgb(47, 124, 246)", "hsl(217, 92%, 57%)"), (0xffffff, "rgb(255, 255, 255)", "hsl(0, 0%, 100%)"), (0xff0001, "rgb(255, 0, 1)", "hsl(0, 100%, 50%)")] {
            assert_eq!((rgb(c).css_rgb().as_str(), rgb(c).css_hsl().as_str()), (in_rgb, in_hsl));
        }
    }
    #[test]
    fn hsl_round_trip() {
        for c in [0x336699, 0xffcc00, 0x10ff80, 0x7f7f7f, 0xd76689] {
            let (h, s, l) = rgb(c).hsl();
            assert_eq!(Color::from_hsl(h, s, l).hex(), rgb(c).hex());
        }
    }
    #[test]
    fn a_dull_colour_becomes_readable_and_keeps_its_hue() {
        let c = readable(rgb(0x7b797d));
        assert!(c.contrast(rgb(0x131318)) >= 5.0);
        assert!(c.hsl().1 < 0.1, "grey stays grey");
        assert!(readable(Color::BLACK).contrast(rgb(0x131318)) >= 5.0);
        assert_eq!(readable(Color::WHITE), Color::WHITE);
    }
    #[test]
    fn accent_follows_the_image() {
        let img = |hex: u32, n: usize| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255].repeat(n);
        let mut px = img(0x808080, 600);
        px.extend(img(0xd05070, 300));
        px.extend(img(0x3060c0, 100));
        let (h, ..) = accent(&px).unwrap().hsl();
        assert!(!(20.0..=330.0).contains(&h), "{h}");
        assert_eq!(accent(&img(0x404040, 100)), None);
        assert_eq!(accent(&[]), None);
    }
    /// WCAG AA for small text, on panels without glass and on what lies on them. On glass the wallpaper has a say too.
    #[test]
    fn small_grey_text_is_readable() {
        for h in (0..360).step_by(15) {
            for dark in [true, false] {
                let p = Palette::new(dark, vivid(Color::from_hsl(h as f32, 0.9, 0.4)), COAL, 0.7);
                let on = |c: Color, below: Color| below.mix(c.alpha(1.0), c.a);
                for below in [p.solid, on(p.card, p.solid), on(p.well, p.solid)] {
                    let (dim, faint) = (on(p.dim, below).contrast(below), on(p.faint, below).contrast(below));
                    assert!(faint >= 4.5, "hue {h} dark {dark}: {faint}");
                    assert!(dim >= faint * 1.4, "the two greys can be told apart: {dim} {faint}");
                }
            }
        }
    }
    #[test]
    fn a_contrast_theme_stays_readable() {
        let theme = |[window, text, highlight, highlight_text, link]: [u32; 5]| Contrast {
            window: rgb(window),
            text: rgb(text),
            highlight: rgb(highlight),
            highlight_text: rgb(highlight_text),
            link: rgb(link),
        };
        // The four that come with Windows 11.
        for t in [
            [0x2d3236, 0xffffff, 0xa1bfde, 0x212d3b, 0x70ebde],
            [0x000000, 0xffffff, 0xd6b4fd, 0x2b2b2b, 0x8080ff],
            [0x202020, 0xffffff, 0x8ee3f0, 0x263b50, 0x75e9fc],
            [0xfffaef, 0x3d3d3d, 0x903909, 0xfff5e3, 0x1c5e75],
        ] {
            let p = Palette::contrast(theme(t));
            assert_eq!((p.text, p.solid, p.accent), (rgb(t[1]), rgb(t[0]), rgb(t[2])), "colours of the theme, not ours");
            for ink in [p.text, p.dim, p.faint, p.good, p.warn, p.bad] {
                assert!(ink.contrast(p.solid) >= 4.5, "{t:x?}: {}", ink.contrast(p.solid));
            }
            assert!(p.text.contrast(p.track) >= 4.5 && p.on_accent.contrast(p.accent) >= 4.5 && p.on_text.contrast(p.text) >= 4.5, "{t:x?}");
            assert!([p.tint.0, p.tint.1, p.rim.0, p.rim.1, p.card, p.track].iter().all(|c| c.a == 1.0), "nothing shines through");
            assert!([p.with(hue::SKY), p.plain()].iter().all(|x| *x == p), "and no panel has a colour of its own");
        }
        // One made by hand, with a highlight and links nobody could see.
        let p = Palette::contrast(theme([0x000000, 0xffffff, 0x101010, 0x202020, 0x000033]));
        assert_eq!((p.accent, p.on_accent, p.warn), (Color::WHITE, Color::BLACK, Color::WHITE));
    }
    #[test]
    fn text_is_readable_on_every_accent() {
        for h in (0..360).step_by(15) {
            let of = |s, l| Color::from_hsl(h as f32, s, l);
            for dark in [true, false] {
                let p = Palette::new(dark, vivid(of(0.9, 0.4)), of(0.6, 0.18), 0.7);
                assert!(p.text.contrast(p.solid) > 7.0);
                assert!(p.on_accent.contrast(p.accent) > 4.4, "hue {h} dark {dark}: {}", p.on_accent.contrast(p.accent));
            }
        }
    }
    #[test]
    fn every_hue_stands_out_and_can_be_written_on() {
        let all = [hue::SKY, hue::IRIS, hue::ROSE, hue::CORAL, hue::AMBER, hue::SUN, hue::LEAF, hue::MINT];
        assert_eq!(all.map(|c| c.hex()), hue::ALL);
        for c in all.into_iter().chain([hue::CLAY]) {
            for dark in [true, false] {
                let p = Palette::new(dark, Color::WHITE, COAL, 1.0).with(c);
                assert!(p.accent.contrast(p.solid) > 4.0, "{} dark {dark}: {}", c.hex(), p.accent.contrast(p.solid));
                assert!(p.on_accent.contrast(p.accent) > 4.4, "{} dark {dark}: {}", c.hex(), p.on_accent.contrast(p.accent));
                let plain = p.plain();
                assert_eq!((plain.accent, plain.on_accent), (p.text, p.on_text), "or none at all");
                assert!(plain.on_accent.contrast(plain.accent) > 7.0);
            }
        }
    }
    #[test]
    fn glass_can_be_clear_or_solid() {
        for dark in [true, false] {
            let body = |strength| {
                let t = Palette::new(dark, hue::SKY, COAL, strength).tint;
                (t.0.a, t.1.a)
            };
            assert_eq!(body(1.0), (1.0, 1.0));
            assert_eq!(body(0.0), (0.0, 0.0));
            assert!(body(0.5).0 < body(0.5).1, "more of it towards the foot");
        }
    }
    /// `b` with `a` in front of it.
    fn over(b: Color, a: Color) -> Color {
        b.mix(a.alpha(1.0), a.a)
    }
    #[test]
    fn a_shadow_keeps_text_on_clear_glass_readable() {
        for (dark, strength) in [true, false].into_iter().flat_map(|d| (0..=100).map(move |s| (d, s as f32 / 100.0))) {
            let p = Palette::new(dark, hue::SKY, COAL, strength).clear();
            assert!(strength < Palette::ENOUGH || p.halo.a == 0.0, "a shadow only where it is needed");
            for page in [Color::BLACK, rgb(0x808080), Color::WHITE] {
                for on in [p.tint.0, p.tint.1].map(|t| over(over(page, t), p.halo)) {
                    for (name, ink) in [("text", p.text), ("dim", p.dim), ("faint", p.faint)] {
                        let c = over(on, ink).contrast(on);
                        assert!(c >= 4.5, "{name} dark {dark} {strength} on {}: {c}", page.hex());
                    }
                }
            }
        }
    }
    /// The least contrast of everything that is written, on whatever it is written on, in front of any page.
    #[test]
    fn frosted_glass_can_be_read_in_front_of_every_page() {
        let mut worst = std::collections::BTreeMap::new();
        for (dark, strength, glass) in
            [true, false].into_iter().flat_map(|d| [0.0, 0.05, 0.1, 0.3, 0.5, 0.78, 1.0].map(|s| (d, s))).flat_map(|(d, s)| [COAL, hue::SUN, hue::IRIS, Color::WHITE].map(|g| (d, s, g)))
        {
            let new = Palette::new(dark, hue::SKY, glass, strength);
            let all = [new, new.plain()].into_iter().chain(hue::ALL.iter().filter_map(|h| Color::parse(h)).chain([hue::CLAY]).map(|h| new.with(h)));
            for (p, page) in all.flat_map(|p| [0x000000, 0x404040, 0x808080, 0xffffff, 0xff2020, 0x2040ff, 0x20e040].map(|c| (p, rgb(c)))) {
                let h = p.haze();
                let page = Color { r: h.of(page.r), g: h.of(page.g), b: h.of(page.b), a: 1.0 };
                for bare in [p.tint.0, p.tint.1].map(|t| over(page, t)) {
                    let card = over(bare, p.card);
                    let chosen = over(bare, p.accent.alpha(0.22));
                    let of = |ink: Color, on: Color| over(on, ink).contrast(on);
                    let all = [
                        ("text", of(p.text, card).min(of(p.text, over(card, p.raised)))),
                        ("dim", of(p.dim, card)),
                        ("faint", of(p.faint, card)),
                        ("accent", of(p.accent, card)),
                        ("good", of(p.good, card)),
                        ("warn", of(p.warn, card)),
                        ("bad", of(p.bad, card)),
                        ("on accent", of(p.on_accent, p.accent)),
                        ("chosen", of(p.text, chosen)),
                        ("dim on chosen", of(p.dim, chosen)),
                    ];
                    for (name, c) in all {
                        let w = worst.entry((dark, name)).or_insert((c, strength, glass.hex(), page.hex()));
                        if c < w.0 {
                            *w = (c, strength, glass.hex(), page.hex());
                        }
                    }
                }
            }
        }
        let bad: Vec<_> = worst.iter().filter(|w| w.1 .0 < 4.5).map(|w| format!("{w:?}")).collect();
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
    #[test]
    fn dark_glass_stays_dark_in_every_colour() {
        assert!(COAL.hsl().1 < 0.08, "nobody would call it blue");
        let light = |glass| Palette::new(true, hue::SKY, glass, 1.0).tint.0;
        for c in [hue::SUN, hue::MINT, Color::WHITE] {
            assert!(light(c).contrast(Color::WHITE) >= 14.0);
            assert!((light(c).hsl().0 - c.hsl().0).abs() < 1.0, "still the same hue");
        }
    }
}
