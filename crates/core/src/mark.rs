//! The mark of the app: a light, half of it behind a pane of frosted glass. It is drawn here and nowhere else, for the icon
//! of the program as well as for the signs on the bar, so it is the same everywhere and clean at any size.
use crate::color::{rgb, Color};

type P = (f32, f32);

/// Everything is laid out on a square of this size.
const BOX: f32 = 256.0;
/// The light, from its upper left to its lower right.
pub const LIGHT: [Color; 2] = [rgb(0xbfe3ff), rgb(0x4d9dff)];
const SUN: (P, f32) = ((112.0, 128.0), 60.0);
/// The pane: its middle, half of its size, and how round it is.
const PANE: (P, P, f32) = ((165.0, 128.0), (47.0, 84.0), 30.0);
/// How far the light spreads in the glass.
const FROST: f32 = 15.0;
/// The ground of the icon, from its top to its foot.
const GROUND: [Color; 2] = [rgb(0x3a3b40), rgb(0x0e0e10)];
/// The part of the square that light and pane take up.
const MIDDLE: P = (132.0, 128.0);
const HIGH: f32 = 168.0;

/// Premultiplied, with the first row at the top.
#[derive(Default)]
pub(crate) struct Paper {
    pub px: [f32; 4],
}
impl Paper {
    pub fn over(&mut self, c: Color, much: f32) {
        let a = (c.a * much).clamp(0.0, 1.0);
        for (old, new) in self.px.iter_mut().zip([c.b, c.g, c.r, 1.0]) {
            *old = new * a + *old * (1.0 - a);
        }
    }
}

/// How far `p` is from the edge of the pane.
fn pane(p: P) -> f32 {
    let (at, half, round) = PANE;
    let q = ((p.0 - at.0).abs() - half.0 + round, (p.1 - at.1).abs() - half.1 + round);
    q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) - round
}
/// The same for the ground of the icon, whose sides are bent a little all the way.
fn ground(p: P) -> f32 {
    const R: f32 = 120.0;
    let (x, y) = ((p.0 - BOX / 2.0).abs() / R, (p.1 - BOX / 2.0).abs() / R);
    let n = (x.powi(3) + y.powi(3)).cbrt();
    let steep = (x.powi(4) + y.powi(4)).sqrt() / (n * n).max(1e-6);
    (n - 1.0) * R / steep.max(0.5)
}
/// What is left of an edge after it went through frosted glass: 1 well within, 0 well outside.
fn blurred(d: f32, much: f32) -> f32 {
    // Close to the integral of a bell curve.
    1.0 / (1.0 + (1.7 * d / much).exp())
}

/// Light and pane, with `k` pixels to a unit. The pane is made of `glass`.
fn draw_on(paper: &mut Paper, p: P, k: f32, light: [Color; 2], glass: Color, own: Option<Color>) {
    let cover = |d: f32| (0.5 - d * k).clamp(0.0, 1.0);
    let (at, r) = SUN;
    let away = (p.0 - at.0).hypot(p.1 - at.1);
    let shade = (((p.0 - at.0) + (p.1 - at.1)) / (r * 2.8) + 0.5).clamp(0.0, 1.0);
    let col = light[0].mix(light[1], shade);
    let d = pane(p);
    let within = cover(d);
    // The part behind the glass is only seen through it.
    paper.over(col, cover(away - r) * (1.0 - within));
    if let Some(own) = own {
        paper.over(own, within);
    }
    paper.over(col, blurred(away - r - 4.0, FROST.min(9.0 / k)) * within);
    paper.over(glass, 0.17 * within);
    // The edge of the pane is never thinner than a pixel, but then it is fainter.
    let half = (0.5 / k).max(1.5);
    let edge = cover((d + half).abs() - half);
    paper.over(glass, edge * 0.6);
}

/// A square of pixels, each with what is at its middle.
pub(crate) fn square(size: u32, at: impl Fn(P) -> [f32; 4]) -> Vec<u8> {
    let all = (0..size * size).map(|i| ((i % size) as f32 + 0.5, (i / size) as f32 + 0.5));
    all.flat_map(|p| at(p).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)).collect()
}
/// The mark by itself, for whatever ground it stands on: premultiplied BGRA. `light` in place of the one of its own, and the
/// pane in the colour of what is written beside it.
pub fn sign(size: u32, light: Option<Color>, ink: Color) -> Vec<u8> {
    let k = size as f32 / HIGH;
    let light = light.map_or(LIGHT, |c| [c.mix(Color::WHITE, 0.25), c]);
    square(size, |p| {
        let mut paper = Paper::default();
        let at = |v: f32, m: f32| (v - size as f32 / 2.0) / k + m;
        draw_on(&mut paper, (at(p.0, MIDDLE.0), at(p.1, MIDDLE.1)), k, light, ink, None);
        paper.px
    })
}
/// The icon of the program: the mark on dark ground.
pub fn icon(size: u32) -> Vec<u8> {
    // In small ones everything is a little larger, as there is no room to lose.
    let grown = if size < 40 { 1.16 } else { 1.0 };
    let k = size as f32 / BOX;
    square(size, |p| {
        let p = (p.0 / k, p.1 / k);
        let mut paper = Paper::default();
        let d = ground(p);
        let cover = |d: f32| (0.5 - d * k).clamp(0.0, 1.0);
        let down = (p.1 - 8.0) / 240.0;
        paper.over(GROUND[0].mix(GROUND[1], (down * 0.9 + (p.0 - 8.0) / 240.0 * 0.12).clamp(0.0, 1.0)), 1.0);
        let q = ((p.0 - BOX / 2.0) / grown + MIDDLE.0 - 1.0, (p.1 - BOX / 2.0) / grown + MIDDLE.1);
        draw_on(&mut paper, q, k * grown, LIGHT, Color::WHITE, Some(rgb(0x2a2b30)));
        let half = (0.5 / k).max(1.5);
        let rim = if down < 0.5 { 0.45 - 0.74 * down } else { 0.08 + 0.16 * (down - 0.5) };
        paper.over(Color::WHITE, cover((d + half).abs() - half) * rim);
        let whole = cover(d);
        paper.px.map(|v| v * whole)
    })
}

/// The sizes Windows asks for, at every scale from 100 to 400 %.
pub const SIZES: [u32; 12] = [16, 20, 24, 28, 32, 40, 48, 56, 64, 96, 128, 256];
/// The icon as the file of a program holds it.
pub fn ico() -> Vec<u8> {
    let (mut head, mut body) = (vec![0, 0, 1, 0, SIZES.len() as u8, 0], vec![]);
    for size in SIZES {
        let mut one: Vec<u8> = [40, size, size * 2].iter().flat_map(|v| v.to_le_bytes()).collect();
        one.extend([1, 0, 32, 0]);
        one.extend([0; 24]);
        let px = icon(size);
        // Its rows are written from the foot up, and its colours are not premultiplied.
        for p in px.chunks_exact(size as usize * 4).rev().flat_map(|row| row.as_chunks::<4>().0) {
            let plain = |v: u8| (v as u32 * 255 + p[3] as u32 / 2).checked_div(p[3] as u32).unwrap_or(0).min(255) as u8;
            one.extend([plain(p[0]), plain(p[1]), plain(p[2]), p[3]]);
        }
        one.extend(vec![0; (size as usize).div_ceil(32) * 4 * size as usize]);
        head.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        head.extend((one.len() as u32).to_le_bytes());
        head.extend((6 + 16 * SIZES.len() as u32 + body.len() as u32).to_le_bytes());
        body.extend(one);
    }
    head.extend(body);
    head
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(px: &[u8], size: u32, x: f32, y: f32) -> [u8; 4] {
        let i = |v: f32| ((v * size as f32 / BOX) as u32).min(size - 1);
        px[((i(y) * size + i(x)) * 4) as usize..][..4].try_into().unwrap()
    }
    #[test]
    fn it_is_the_same_at_every_size() {
        for size in SIZES {
            let px = icon(size);
            assert_eq!(px.len() as u32, size * size * 4);
            let (light, glass, dark) = (at(&px, size, 80.0, 128.0), at(&px, size, 190.0, 80.0), at(&px, size, 40.0, 60.0));
            assert!(light[0] > 230 && light[2] < light[0], "{size}: the light is blue, {light:?}");
            assert!(light[1] as i32 - glass[1] as i32 > 60 && glass[1] > dark[1], "{size}: {glass:?} is glass, {dark:?} the ground");
            assert_eq!((at(&px, size, 0.0, 0.0)[3], dark[3]), (0, 255), "{size}: round corners");
            assert!(px.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|v| *v <= p[3])), "{size}: premultiplied");
        }
    }
    #[test]
    fn a_sign_is_seen_on_any_ground() {
        for (ink, back) in [(Color::WHITE, 0.08), (Color::BLACK, 0.95)] {
            for light in [None, Some(rgb(0xff8d6b)), Some(ink)] {
                for size in [14, 16, 20, 27, 40] {
                    let px = sign(size, light, ink);
                    let far = |p: &[u8; 4]| (p[1] as f32 / 255.0 + back * (1.0 - p[3] as f32 / 255.0) - back).abs();
                    let seen = px.as_chunks::<4>().0.iter().filter(|p| far(p) > 0.15).count() as f32 / (size * size) as f32;
                    assert!(seen > 0.25, "{size} on {back}: {seen}");
                }
            }
        }
    }
    /// Whether two icons look the same. The last digit of a root or a curve is not the same on every system, so a point may be a
    /// step lighter or darker, and what can hardly be seen may have any colour.
    fn alike(a: &[u8], b: &[u8]) -> bool {
        let shown = |p: &[u8; 4], i: usize| if i == 3 { p[3] as i32 } else { p[i] as i32 * p[3] as i32 / 255 };
        let mut at = 6 + 16 * SIZES.len();
        a.len() == b.len()
            && a[..at] == b[..at]
            && SIZES.iter().all(|size| {
                let (px, end) = (at + 40, at + 40 + (size * size * 4) as usize);
                let next = end + (size.div_ceil(32) * 4 * size) as usize;
                let same = a[at..px] == b[at..px] && a[end..next] == b[end..next];
                let mut points = a[px..end].as_chunks::<4>().0.iter().zip(b[px..end].as_chunks::<4>().0);
                at = next;
                same && points.all(|(a, b)| (0..4).all(|i| shown(a, i).abs_diff(shown(b, i)) <= 3))
            })
    }
    /// After a change of the drawing: `cargo run -p smooth-core --example icon`.
    #[test]
    fn the_program_has_this_icon() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../shell/res/app.ico");
        let (there, here) = (std::fs::read(file).unwrap(), ico());
        assert!(alike(&there, &here), "{file} is not what is drawn here");
        // A step more or less is no other icon, a point of another colour is.
        let first = 6 + 16 * SIZES.len() + 40;
        let middle = first + (16 * 8 + 8) * 4;
        for (by, same) in [(1, true), (2, true), (40, false)] {
            let mut other = here.clone();
            other[middle + 1] = other[middle + 1].wrapping_add(by);
            assert_eq!(alike(&there, &other), same, "{by}");
        }
        assert!(!alike(&there, &here[..here.len() - 1]));
    }
}
