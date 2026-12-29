//! A picture that floats above everything else: where it stands, how large it is, and how it looks with its corners and
//! its edge. The window it is in is in `platform/float.rs`.
use crate::{rect, Between, Rect};

/// A picture beside the work, not in front of it.
const WIDE: f32 = 0.4;
const HIGH: f32 = 0.5;
/// The smallest it gets on its longer side, and how much of it can always be reached.
const LEAST: f32 = 96.0;
const HOLD: f32 = 48.0;

/// Where a picture of this size (in its own pixels) goes at first: in the upper right corner of the room, in its own size if that
/// is not too large. `n` others are there already, `k` is the scale of the screen.
pub fn first(size: (f32, f32), room: Rect, k: f32, n: usize) -> Rect {
    let (w, h) = (size.0.max(1.0), size.1.max(1.0));
    let z = (room.w * WIDE / w).min(room.h * HIGH / h).min(1.0).max((LEAST * k / w.max(h)).min(1.0));
    let (w, h) = ((w * z).round().max(1.0), (h * z).round().max(1.0));
    // Each one a little further down, and again from the top when there is no room.
    let step = 28.0 * k;
    let turns = (((room.h - h - 48.0 * k) / step).max(0.0) as usize + 1).min(12);
    let d = step * (n % turns) as f32;
    let at = |a: f32, size: f32, all: f32, v: f32| v.between(a, a + (all - size).max(0.0)).round();
    rect(at(room.x, w, room.w, room.right() - w - 24.0 * k - d), at(room.y, h, room.h, room.y + 24.0 * k + d), w, h)
}

/// Larger or smaller by a factor, and what is at this point of the desktop stays there. It rests for a moment in its own size, as it is
/// sharpest then.
pub fn zoom(now: Rect, size: (f32, f32), room: Rect, k: f32, by: f32, about: (f32, f32)) -> Rect {
    let (w, h) = (size.0.max(1.0), size.1.max(1.0));
    let least = (LEAST * k / w.max(h)).min(1.0);
    let most = (room.w / w).min(room.h / h).between(1.0, 8.0);
    let was = now.w / w;
    let mut z = (was * by).between(least, most);
    if !z.is_finite() {
        z = 1.0;
    }
    // On the way past it, not when it is there already.
    if (was - 1.0) * (z - 1.0) < -1e-6 && (was - 1.0).abs() > 0.001 {
        z = 1.0;
    }
    let share = |p: f32, a: f32, n: f32| if n > 0.0 { ((p - a) / n).between(0.0, 1.0) } else { 0.5 };
    let (fx, fy) = (share(about.0, now.x, now.w), share(about.1, now.y, now.h));
    let (nw, nh) = ((w * z).round().max(1.0), (h * z).round().max(1.0));
    let (px, py) = (now.x + now.w * fx, now.y + now.h * fy);
    rect((px - nw * fx).round(), (py - nh * fy).round(), nw, nh)
}

/// Back to where it can be reached, when a screen has gone.
pub fn within(at: Rect, room: Rect, k: f32) -> Rect {
    let hold = |a: f32, n: f32, from: f32, all: f32| a.between(from + (HOLD * k - n).min(0.0), from + (all - HOLD * k).max(0.0)).round();
    rect(hold(at.x, at.w, room.x, room.w), hold(at.y, at.h, room.y, room.h), at.w, at.h)
}

/// Pixels as they are everywhere here: blue, green, red and opacity, the colours multiplied by it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub w: usize,
    pub h: usize,
    pub bgra: Vec<u8>,
}

/// Another size of it, quickly, for a picture on its way. Good as long as the size is not less than half.
pub fn stretch(p: &[u8], pw: usize, ph: usize, w: usize, h: usize) -> Sheet {
    let mut out = Sheet { w, h, bgra: vec![0; w * h * 4] };
    if w * h == 0 || pw * ph == 0 || p.len() < pw * ph * 4 {
        return out;
    }
    // Two neighbours and how far it is from the first to the second, of 256.
    let steps = |n: usize, of: usize| -> Vec<(usize, usize, u32)> {
        let place = |i: usize| ((i as f32 + 0.5) * of as f32 / n as f32 - 0.5).between(0.0, of as f32 - 1.0);
        (0..n).map(|i| (place(i) as usize, (place(i) as usize + 1).min(of - 1), (place(i).fract() * 256.0) as u32)).collect()
    };
    let across = steps(w, pw);
    for ((y0, y1, fy), line) in steps(h, ph).into_iter().zip(out.bgra.chunks_exact_mut(w * 4)) {
        let (a, b) = (&p[y0 * pw * 4..][..pw * 4], &p[y1 * pw * 4..][..pw * 4]);
        for ((x0, x1, fx), px) in across.iter().zip(line.as_chunks_mut::<4>().0) {
            for (c, v) in px.iter_mut().enumerate() {
                let of = |r: &[u8]| r[x0 * 4 + c] as u32 * (256 - fx) + r[x1 * 4 + c] as u32 * fx;
                *v = ((of(a) * (256 - fy) + of(b) * fy) >> 16) as u8;
            }
        }
    }
    out
}

/// How a picture is dressed: the radius of its corners, and the button that closes it, from 0 for not there to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    pub round: f32,
    pub button: f32,
    pub k: f32,
}
impl Dress {
    pub fn new(k: f32) -> Self {
        Dress { round: 14.0 * k, button: 0.0, k }
    }
    /// The middle of the button and its radius, in a picture of this width. A tiny one has none.
    pub fn close(&self, w: f32, h: f32) -> Option<(f32, f32, f32)> {
        (w.min(h) >= 56.0 * self.k).then_some((w - 22.0 * self.k, 22.0 * self.k, 13.0 * self.k))
    }
}

/// How far a point is outside of a box with round corners around the origin; inside it is less than 0.
fn outside(x: f32, y: f32, hw: f32, hh: f32, q: f32) -> f32 {
    let (dx, dy) = (x.abs() - hw + q, y.abs() - hh + q);
    dx.max(dy).min(0.0) + dx.max(0.0).hypot(dy.max(0.0)) - q
}
/// Put something over a pixel: a grey, and how much of it.
fn over(px: &mut [u8; 4], grey: f32, a: f32) {
    let a = a.between(0.0, 1.0);
    for (i, v) in px.iter_mut().enumerate() {
        let top = if i == 3 { 255.0 } else { grey };
        *v = (top * a + *v as f32 * (1.0 - a)).round() as u8;
    }
}

/// The picture with all that belongs to it.
pub fn dressed(p: &Sheet, d: &Dress) -> Sheet {
    let (w, h) = (p.w, p.h);
    let mut out = Sheet { w, h, bgra: vec![0; w * h * 4] };
    if w * h == 0 || p.bgra.len() < w * h * 4 {
        return out;
    }
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let q = d.round.min(hw).min(hh);
    let edge = (q.ceil() as usize + 2).min(w / 2);
    for (y, line) in out.bgra.chunks_exact_mut(w * 4).enumerate() {
        // Between the corners there is nothing to work out.
        let plain = if y > 1 && y + 2 < h {
            let from = if y < edge || y + edge >= h { edge } else { 2 };
            (from * 2 < w).then(|| from..w - from)
        } else {
            None
        };
        if let Some(r) = &plain {
            line[r.start * 4..r.end * 4].copy_from_slice(&p.bgra[(y * w + r.start) * 4..(y * w + r.end) * 4]);
        }
        let cy = y as f32 + 0.5 - hh;
        for (x, px) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if plain.as_ref().is_some_and(|r| r.contains(&x)) {
                continue;
            }
            let far = outside(x as f32 + 0.5 - hw, cy, hw, hh, q);
            let cover = (0.5 - far).between(0.0, 1.0);
            if cover > 0.0 {
                for (v, s) in px.iter_mut().zip(&p.bgra[(y * w + x) * 4..][..4]) {
                    *v = (*s as f32 * cover).round() as u8;
                }
                // A thin line of light, so that dark on dark has an end.
                let line = (1.0 - (far + 0.5 * d.k).abs() / (0.5 * d.k).max(0.5)).between(0.0, 1.0);
                over(px, 255.0, 0.2 * line * cover);
            }
        }
    }
    if let Some((bx, by, r)) = d.close(w as f32, h as f32).filter(|_| d.button > 0.0) {
        let (x0, y0, n) = ((bx - r) as usize, (by - r) as usize, (2.0 * r).ceil() as usize + 2);
        for y in y0..(y0 + n).min(h) {
            for x in x0..(x0 + n).min(w) {
                let (dx, dy) = (x as f32 + 0.5 - bx, y as f32 + 0.5 - by);
                let Some(px) = out.bgra[(y * w + x) * 4..].first_chunk_mut::<4>() else { continue };
                over(px, 20.0, 0.78 * d.button * (r - dx.hypot(dy) + 0.5).between(0.0, 1.0));
                // Two strokes across each other.
                let arm = 4.2 * d.k;
                let near = |a: f32, b: f32| (a.abs() - arm).max(0.0).hypot(b);
                let (a, b) = ((dx + dy) * std::f32::consts::FRAC_1_SQRT_2, (dx - dy) * std::f32::consts::FRAC_1_SQRT_2);
                over(px, 255.0, 0.95 * d.button * (0.65 * d.k + 0.5 - near(a, b).min(near(b, a))).between(0.0, 1.0));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Rect = Rect { x: 0.0, y: 40.0, w: 1920.0, h: 1000.0 };
    fn dice() -> impl FnMut(usize) -> usize {
        let mut seed = 11u64;
        move |n| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        }
    }

    #[test]
    fn begins_in_the_corner_in_its_own_size() {
        assert_eq!(first((400.0, 300.0), ROOM, 1.0, 0), rect(1496.0, 64.0, 400.0, 300.0));
        assert_eq!(first((400.0, 300.0), ROOM, 1.0, 2), rect(1440.0, 120.0, 400.0, 300.0), "the next ones beside it");
        let big = first((3840.0, 2160.0), ROOM, 1.0, 0);
        assert_eq!((big.w, big.h), (768.0, 432.0), "a large one as large as fits beside the work");
        for n in 0..60 {
            let r = first((600.0, 480.0), ROOM, 1.5, n);
            assert!(r.x >= ROOM.x && r.y >= ROOM.y && r.right() <= ROOM.right() && r.bottom() <= ROOM.bottom(), "{n}: {r:?}");
        }
    }
    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let mut roll = dice();
        for _ in 0..3000 {
            let size = (1.0 + roll(5000) as f32, 1.0 + roll(5000) as f32);
            let k = [1.0, 1.5, 2.0][roll(3)];
            let room = rect(roll(4000) as f32 - 2000.0, roll(3000) as f32 - 1500.0, 300.0 + roll(4000) as f32, 200.0 + roll(2000) as f32);
            let mut r = first(size, room, k, roll(9));
            for _ in 0..12 {
                let p = (r.x + r.w * roll(101) as f32 / 100.0, r.y + r.h * roll(101) as f32 / 100.0);
                let by = [0.5, 0.8, 0.93, 1.07, 1.25, 3.0, f32::NAN, 0.0][roll(8)];
                let to = zoom(r, size, room, k, by, p);
                assert!(to.w >= 1.0 && to.h >= 1.0 && to.w.is_finite() && to.x.is_finite() && to.y.is_finite(), "{r:?} by {by} -> {to:?}");
                let (a, b) = ((p.0 - r.x) / r.w * to.w + to.x, (p.1 - r.y) / r.h * to.h + to.y);
                assert!((a - p.0).abs() <= 1.6 && (b - p.1).abs() <= 1.6, "{r:?} by {by} at {p:?} -> {to:?}");
                r = to;
            }
        }
    }
    #[test]
    fn rests_in_its_own_size_and_has_ends() {
        let size = (800.0, 600.0);
        let mut r = first(size, ROOM, 1.0, 0);
        let widths: Vec<f32> = (0..40)
            .map(|_| {
                r = zoom(r, size, ROOM, 1.0, 1.1, (r.x, r.y));
                r.w
            })
            .collect();
        assert!(widths.contains(&800.0), "{widths:?}");
        assert_eq!(widths.last(), Some(&1333.0), "as high as the room");
        for _ in 0..80 {
            r = zoom(r, size, ROOM, 1.0, 0.9, (r.x, r.y));
        }
        assert_eq!((r.w, r.h), (96.0, 72.0));
    }
    #[test]
    fn can_always_be_reached() {
        let mut roll = dice();
        for _ in 0..2000 {
            let at = rect(roll(20_000) as f32 - 10_000.0, roll(20_000) as f32 - 10_000.0, 1.0 + roll(3000) as f32, 1.0 + roll(3000) as f32);
            let r = within(at, ROOM, 1.5);
            let seen = |a: f32, b: f32, from: f32, to: f32| b.min(to) - a.max(from);
            assert!(seen(r.x, r.right(), ROOM.x, ROOM.right()) >= at.w.min(70.0) && seen(r.y, r.bottom(), ROOM.y, ROOM.bottom()) >= at.h.min(70.0), "{at:?} -> {r:?}");
        }
        let there = rect(100.0, 100.0, 300.0, 200.0);
        assert_eq!(within(there, ROOM, 1.0), there);
    }

    fn even(w: usize, h: usize, c: [u8; 4]) -> Sheet {
        Sheet { w, h, bgra: c.repeat(w * h) }
    }
    #[test]
    fn stretched_it_keeps_its_colours() {
        let p = even(7, 5, [10, 20, 200, 255]);
        for (w, h) in [(1, 1), (7, 5), (30, 41), (4, 3)] {
            let s = stretch(&p.bgra, 7, 5, w, h);
            assert!(s.bgra.len() == w * h * 4 && s.bgra.chunks(4).all(|c| c.iter().zip([10, 20, 200, 255]).all(|(a, b)| a.abs_diff(b) <= 1)));
        }
        let two = [0, 0, 0, 255, 200, 200, 200, 255];
        let s = stretch(&two, 2, 1, 8, 1);
        assert!(s.bgra.chunks(4).is_sorted_by_key(|c| c[0]) && s.bgra[0] == 0 && s.bgra[28] >= 199, "{:?}", s.bgra);
        assert_eq!(stretch(&two, 2, 1, 2, 1).bgra, two, "the same size is the same picture");
        assert!(stretch(&[], 3, 3, 2, 2).bgra.iter().all(|b| *b == 0));
    }
    #[test]
    fn dressed_it_has_round_corners_and_nothing_around_it() {
        let p = even(120, 90, [40, 80, 160, 255]);
        let mut d = Dress::new(1.0);
        let s = dressed(&p, &d);
        let at = |s: &Sheet, x: usize, y: usize| -> [u8; 4] { s.bgra[(y * s.w + x) * 4..][..4].try_into().unwrap() };
        assert_eq!((s.w, s.h), (120, 90));
        assert_eq!(at(&s, 60, 45), [40, 80, 160, 255]);
        for (x, y) in [(0, 0), (119, 0), (0, 89), (119, 89), (2, 2)] {
            assert_eq!(at(&s, x, y), [0; 4], "nothing in the corner");
        }
        assert!([(60, 0), (60, 89), (0, 45), (119, 45)].iter().all(|(x, y)| at(&s, *x, *y)[3] == 255), "up to its edges");
        assert!(s.bgra.chunks(4).all(|c| c[0] <= c[3] && c[1] <= c[3] && c[2] <= c[3]), "colours stay below their opacity");
        d.button = 1.0;
        let with = dressed(&p, &d);
        let (bx, by, r) = d.close(120.0, 90.0).unwrap();
        for y in 0..s.h {
            for x in 0..s.w {
                let near = (x as f32 + 0.5 - bx).hypot(y as f32 + 0.5 - by) <= r + 1.0;
                assert!(near || at(&s, x, y) == at(&with, x, y), "only the button changes: {x} {y}");
            }
        }
        assert!(at(&with, bx as usize, by as usize)[0] > 200, "the cross");
        assert!(d.close(50.0, 400.0).is_none());
    }
    #[test]
    fn any_size_can_be_dressed() {
        let mut roll = dice();
        for _ in 0..400 {
            let (w, h) = (roll(90), roll(90));
            let k = [0.5, 1.0, 1.25, 1.5, 3.0][roll(5)];
            let p = even(w, h, [roll(120) as u8, 9, 60, 120]);
            let d = Dress { button: roll(3) as f32 / 2.0, round: roll(80) as f32, ..Dress::new(k) };
            let s = dressed(&p, &d);
            assert_eq!(s.bgra.len(), w * h * 4);
            assert!(s.bgra.chunks(4).all(|c| c[0] <= c[3] && c[1] <= c[3] && c[2] <= c[3]));
        }
    }
}
