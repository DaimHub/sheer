//! Mouse pointers of our own: their shapes, and the files Windows reads them from.
//!
//! A shape is nothing but the distance of a point from its edge. The fill and the rim around it follow from that, clean at
//! any size, so every screen gets pictures made for it. No corner is sharp, and nothing throws a shadow.
use crate::color::{rgb, Color, COAL};

type P = (f32, f32);

/// Everything is laid out on a square of this size, which is also the size in pixels where nothing is enlarged.
const BOX: f32 = 32.0;
/// How wide the rim around a shape is.
const RIM: f32 = 1.15;
/// The pictures of a pointer that moves, and how long each one stays, in sixtieths of a second.
const STEPS: u32 = 30;
const PACE: u32 = 2;
/// What is not allowed is red in every set, and deep enough for a white page.
const STOP: Color = rgb(0xee5a45);

/// What the pointer says. There is a file for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Arrow,
    Help,
    Busy,
    Wait,
    Cross,
    Text,
    Pen,
    No,
    UpDown,
    LeftRight,
    Falling,
    Rising,
    Move,
    Up,
    Hand,
    Pin,
    Person,
}

/// The colours of a set, and how large it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub top: Color,
    pub foot: Color,
    pub rim: Color,
    /// What turns, and what stands on a shape.
    pub mark: Color,
    /// 1 fills the size that is set in Windows as far as its own largest ones do.
    pub size: f32,
}

impl Ink {
    /// Dark glass, as the panels are made of.
    pub fn dark(glass: Color, accent: Color) -> Ink {
        Ink { top: glass.mix(Color::WHITE, 0.12), foot: Color::BLACK.mix(glass, 0.3), rim: Color::WHITE.alpha(0.96), mark: accent, size: 1.0 }
    }
    pub fn light(glass: Color, accent: Color) -> Ink {
        Ink { top: Color::WHITE, foot: Color::WHITE.mix(glass, 0.14), rim: glass.mix(Color::BLACK, 0.35).alpha(0.92), mark: accent.mix(glass, 0.25), size: 1.0 }
    }
    pub fn sized(self, size: f32) -> Ink {
        Ink { size, ..self }
    }
    /// All in the bright colour.
    pub fn bright(accent: Color) -> Ink {
        Ink { top: accent.mix(Color::WHITE, 0.22), foot: accent.mix(COAL, 0.3), rim: Color::WHITE, mark: Color::WHITE, size: 1.0 }
    }
}

/// A line with round ends.
fn line(p: P, a: P, b: P, r: f32) -> f32 {
    let (px, py, bx, by) = (p.0 - a.0, p.1 - a.1, b.0 - a.0, b.1 - a.1);
    let t = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    (px - bx * t).hypot(py - by * t) - r
}
fn disc(p: P, c: P, r: f32) -> f32 {
    (p.0 - c.0).hypot(p.1 - c.1) - r
}
fn ring(p: P, c: P, r: f32, half: f32) -> f32 {
    disc(p, c, r).abs() - half
}
/// A surface with round corners. The points are the middles of the rounding.
fn area(p: P, all: &[P], r: f32) -> f32 {
    let (mut d, mut inside, mut a) = (f32::MAX, false, all[all.len() - 1]);
    for b in all.iter().copied() {
        d = d.min(line(p, a, b, 0.0));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        a = b;
    }
    if inside {
        -d - r
    } else {
        d - r
    }
}
/// Both shapes, with the corner between them filled.
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k / 4.0
}
fn turned(p: P, degrees: f32) -> P {
    let (s, c) = degrees.to_radians().sin_cos();
    let (x, y) = (p.0 - BOX / 2.0, p.1 - BOX / 2.0);
    (x * c + y * s + BOX / 2.0, y * c - x * s + BOX / 2.0)
}

/// The middle of the round tip of the arrow, how round it is, and the point of it that counts.
const TIP: P = (5.4, 5.8);
const ROUND: f32 = 2.3;
const POINT: P = (TIP.0 - 1.3, TIP.1 - 2.1);
/// Beside the foot of the arrow, for what goes with it.
const BESIDE: P = (21.8, 22.2);

fn arrow(p: P) -> f32 {
    let at = |x, y| (TIP.0 + x, TIP.1 + y);
    let (right, left, notch) = (at(10.6, 7.6), at(0.9, 13.0), at(3.7, 7.6));
    melt(area(p, &[TIP, right, notch], ROUND), area(p, &[TIP, notch, left], ROUND), 2.4)
}
/// The head of an arrow that points up, with the middle of its round tip at `y`.
fn head(p: P, y: f32, w: f32, h: f32) -> f32 {
    area(p, &[(16.0, y), (16.0 + w, y + h), (16.0 - w, y + h)], 1.6)
}
/// Two heads, one at each end of a line.
fn both_ways(p: P) -> f32 {
    let p = (p.0, 16.0 - (p.1 - 16.0).abs());
    melt(head(p, 5.8, 3.3, 3.1), line(p, (16.0, 9.0), (16.0, 16.0), 1.35), 1.2)
}

impl Kind {
    pub const ALL: [Kind; 17] = {
        use Kind::*;
        [Arrow, Help, Busy, Wait, Cross, Text, Pen, No, UpDown, LeftRight, Falling, Rising, Move, Up, Hand, Pin, Person]
    };
    /// What Windows calls it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Arrow => "Arrow",
            Kind::Help => "Help",
            Kind::Busy => "AppStarting",
            Kind::Wait => "Wait",
            Kind::Cross => "Crosshair",
            Kind::Text => "IBeam",
            Kind::Pen => "NWPen",
            Kind::No => "No",
            Kind::UpDown => "SizeNS",
            Kind::LeftRight => "SizeWE",
            Kind::Falling => "SizeNWSE",
            Kind::Rising => "SizeNESW",
            Kind::Move => "SizeAll",
            Kind::Up => "UpArrow",
            Kind::Hand => "Hand",
            Kind::Pin => "Pin",
            Kind::Person => "Person",
        }
    }
    /// The file Windows brings along for it. For some it has none and draws it by itself.
    pub fn plain(self) -> Option<&'static str> {
        Some(match self {
            Kind::Arrow => "aero_arrow.cur",
            Kind::Help => "aero_helpsel.cur",
            Kind::Busy => "aero_working.ani",
            Kind::Wait => "aero_busy.ani",
            Kind::Cross | Kind::Text => return None,
            Kind::Pen => "aero_pen.cur",
            Kind::No => "aero_unavail.cur",
            Kind::UpDown => "aero_ns.cur",
            Kind::LeftRight => "aero_ew.cur",
            Kind::Falling => "aero_nwse.cur",
            Kind::Rising => "aero_nesw.cur",
            Kind::Move => "aero_move.cur",
            Kind::Up => "aero_up.cur",
            Kind::Hand => "aero_link.cur",
            Kind::Pin => "aero_pin.cur",
            Kind::Person => "aero_person.cur",
        })
    }
    pub fn moves(self) -> bool {
        matches!(self, Kind::Busy | Kind::Wait)
    }
    /// The point that counts.
    fn spot(self) -> P {
        match self {
            Kind::Arrow | Kind::Help | Kind::Busy | Kind::Pin | Kind::Person => POINT,
            Kind::Pen => (4.4, 27.6),
            Kind::Up => (16.0, 5.0),
            Kind::Hand => (12.4, 3.4),
            _ => (16.0, 16.0),
        }
    }
    fn edge(self, p: P) -> f32 {
        match self {
            Kind::Arrow => arrow(p),
            Kind::Help => arrow(p).min(disc(p, BESIDE, 5.8)),
            Kind::Busy => arrow(p).min(ring(p, BESIDE, 4.7, 1.45)),
            Kind::Pin => arrow(p).min(melt(disc(p, (21.6, 19.6), 4.2), area(p, &[(19.4, 21.4), (23.8, 21.4), (21.6, 25.4)], 1.3), 1.2)),
            Kind::Person => arrow(p).min(disc(p, (21.6, 17.6), 2.7)).min(area(p, &[(18.6, 24.6), (20.2, 22.8), (23.0, 22.8), (24.6, 24.6), (24.6, 26.0), (18.6, 26.0)], 1.2)),
            Kind::Wait => ring(p, (16.0, 16.0), 8.4, 2.1),
            Kind::Cross => {
                let q = ((p.0 - 16.0).abs(), (p.1 - 16.0).abs());
                line(q, (4.2, 0.0), (11.4, 0.0), 0.95).min(line(q, (0.0, 4.2), (0.0, 11.4), 0.95)).min(disc(p, (16.0, 16.0), 1.1))
            }
            Kind::Text => {
                let q = ((p.0 - 16.0).abs(), 16.0 - (p.1 - 16.0).abs());
                melt(line(q, (0.0, 7.0), (0.0, 16.0), 0.85), line(q, (0.0, 6.6), (2.5, 6.0), 0.85), 1.2)
            }
            Kind::Pen => {
                let (u, v) = ((p.0 - 3.2 + 28.8 - p.1) / std::f32::consts::SQRT_2, (p.0 - 3.2 - 28.8 + p.1).abs() / std::f32::consts::SQRT_2);
                area((u, v), &[(3.0, 0.0), (7.8, 1.5), (23.6, 1.5), (23.6, -1.5), (7.8, -1.5)], 1.7)
            }
            Kind::No => ring(p, (16.0, 16.0), 8.2, 1.6).min(line(p, (10.6, 10.6), (21.4, 21.4), 1.5)),
            Kind::UpDown => both_ways(p),
            Kind::LeftRight => both_ways(turned(p, 90.0)),
            Kind::Falling => both_ways(turned(p, 135.0)),
            Kind::Rising => both_ways(turned(p, 45.0)),
            Kind::Move => {
                let four = |p: P| head((p.0, 16.0 - (p.1 - 16.0).abs()), 5.0, 2.5, 2.3);
                four(p).min(four(turned(p, 90.0))).min(line(p, (16.0, 8.0), (16.0, 24.0), 1.25)).min(line(p, (8.0, 16.0), (24.0, 16.0), 1.25))
            }
            Kind::Up => melt(head(p, 6.4, 4.4, 4.4), line(p, (16.0, 11.0), (16.0, 25.0), 1.7), 1.4),
            Kind::Hand => {
                let fingers = line(p, (12.4, 5.6), (12.4, 17.0), 2.05).min(line(p, (16.2, 12.4), (16.2, 17.0), 1.95)).min(line(p, (19.8, 13.2), (19.8, 18.0), 1.9)).min(line(
                    p,
                    (23.1, 14.6),
                    (23.1, 19.0),
                    1.75,
                ));
                let palm = area(p, &[(14.0, 17.4), (21.2, 17.4), (21.2, 20.0), (18.8, 22.6), (15.4, 22.6)], 3.6);
                melt(fingers.min(palm), line(p, (7.6, 16.0), (13.0, 21.4), 1.95), 1.4)
            }
        }
    }
    /// What is drawn on the shape: how far away it is, and how strong.
    fn mark(self, p: P, turn: f32) -> (f32, f32) {
        // The end of the arc is strong, and it fades towards its beginning.
        let arc = |c: P, r: f32, half: f32| {
            let (s, k) = ((turn * std::f32::consts::TAU).sin_cos().0, (turn * std::f32::consts::TAU).sin_cos().1);
            let end = disc(p, (c.0 + s * r, c.1 - k * r), half);
            let behind = (turn - (p.0 - c.0).atan2(c.1 - p.1) / std::f32::consts::TAU).rem_euclid(1.0);
            if end < 0.0 {
                (end, 1.0)
            } else {
                (ring(p, c, r, half), (1.0 - behind / 0.72).max(0.0))
            }
        };
        let none = (f32::MAX, 0.0);
        match self {
            Kind::Wait => arc((16.0, 16.0), 8.4, 1.25),
            Kind::Busy => arc(BESIDE, 4.7, 0.85),
            Kind::Help => {
                let c = (BESIDE.0, BESIDE.1 - 1.3);
                let hook = if p.0 < c.0 && p.1 > c.1 { f32::MAX } else { ring(p, c, 1.75, 0.6) };
                (hook.min(line(p, (c.0, c.1 + 1.75), (c.0, c.1 + 2.3), 0.6)).min(disc(p, (c.0, c.1 + 4.3), 0.75)), 1.0)
            }
            Kind::Pin => (disc(p, (21.6, 19.6), 1.7), 1.0),
            Kind::Cross => (disc(p, (16.0, 16.0), 1.1), 1.0),
            Kind::Pen => {
                let u = (p.0 - 3.2 + 28.8 - p.1) / std::f32::consts::SQRT_2;
                (self.edge(p).max(u - 6.6), 1.0)
            }
            Kind::Hand => {
                let between = |x: f32, y: f32| line(p, (x, y), (x, 18.2), 0.34);
                (between(14.35, 14.2).min(between(18.0, 14.8)).min(between(21.5, 15.8)), 0.55)
            }
            _ => none,
        }
    }
}

/// The pixel that counts in a picture of this size.
pub fn hot(kind: Kind, size: u32) -> (u32, u32) {
    let (x, y) = kind.spot();
    let at = |v: f32| ((v * size as f32 / BOX) as u32).min(size - 1);
    (at(x), at(y))
}

/// One picture, a part `turn` (0–1) into its movement: BGRA with the colours as they are, the top row first.
pub fn draw(kind: Kind, size: u32, ink: &Ink, turn: f32) -> Vec<u8> {
    let k = size as f32 / BOX * ink.size;
    // How much of a pixel lies within an edge.
    let cover = |d: f32| (0.5 - d * k).clamp(0.0, 1.0);
    let ink = if kind == Kind::No { Ink { top: STOP, foot: STOP.mix(COAL, 0.12), ..*ink } } else { *ink };
    // On a hand it is the lines between the fingers.
    let mark = if kind == Kind::Hand { ink.rim } else { ink.mark };
    // The middle of the pixel that counts lies on the point that counts, so thin lines through it stay sharp.
    let (spot, (hx, hy)) = (kind.spot(), hot(kind, size));
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let p = (spot.0 + (x as f32 - hx as f32) / k, spot.1 + (y as f32 - hy as f32) / k);
            let d = kind.edge(p);
            let mut c = Color::BLACK.alpha(0.0);
            // Premultiplied, from the back to the front.
            let mut over = |o: Color, much: f32| {
                let a = o.a * much;
                let m = |new: f32, old: f32| new * a + old * (1.0 - a);
                c = Color { r: m(o.r, c.r), g: m(o.g, c.g), b: m(o.b, c.b), a: a + c.a * (1.0 - a) };
            };
            over(ink.rim, cover(d - RIM));
            over(ink.top.mix(ink.foot, (p.1 / 25.0).clamp(0.0, 1.0)), cover(d));
            let (away, strong) = kind.mark(p, turn);
            over(mark, cover(away) * strong);
            let q = |v: f32| if c.a > 0.0 { (v / c.a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            out.extend([q(c.b), q(c.g), q(c.r), (c.a * 255.0).round() as u8]);
        }
    }
    out
}

/// The sizes to make: what each screen asks for, and the usual ones for whatever it may be tomorrow. `base` is the size
/// somebody chose in Windows, 32 unless they did.
pub fn sizes(base: u32, scales: &[f32]) -> Vec<u32> {
    let mut all: Vec<u32> = scales.iter().map(|s| (base as f32 * s).round() as u32).chain([32, 48, 64, 96]).map(|s| s.clamp(16, 256)).collect();
    all.sort_unstable();
    all.dedup();
    all
}

fn words(out: &mut Vec<u8>, all: &[u16]) {
    all.iter().for_each(|w| out.extend(w.to_le_bytes()));
}
fn longs(out: &mut Vec<u8>, all: &[u32]) {
    all.iter().for_each(|l| out.extend(l.to_le_bytes()));
}
/// A piece of a file with moving pictures: its name, its length and what is in it.
fn chunk(name: &[u8; 4], what: &[u8]) -> Vec<u8> {
    let mut out = name.to_vec();
    longs(&mut out, &[what.len() as u32]);
    out.extend(what);
    // The next one begins at an even place.
    out.resize(out.len().next_multiple_of(2), 0);
    out
}

/// A `.cur` file with one picture in all sizes.
fn still(kind: Kind, sizes: &[u32], ink: &Ink, turn: f32) -> Vec<u8> {
    let (mut head, mut body) = (vec![], vec![]);
    words(&mut head, &[0, 2, sizes.len() as u16]);
    let from = 6 + 16 * sizes.len();
    for size in sizes.iter().copied() {
        let px = draw(kind, size, ink, turn);
        let mut one = vec![];
        // As high as the picture and its mask together.
        longs(&mut one, &[40, size, size * 2]);
        words(&mut one, &[1, 32]);
        longs(&mut one, &[0; 6]);
        let rows = || px.chunks_exact(size as usize * 4).rev();
        rows().for_each(|r| one.extend(r));
        for r in rows() {
            let mut bits = vec![0u8; (size as usize).div_ceil(32) * 4];
            r.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] == 0).for_each(|(i, _)| bits[i / 8] |= 0x80 >> (i % 8));
            one.extend(bits);
        }
        let (x, y) = hot(kind, size);
        // A size of 256 is written as 0.
        head.extend([size as u8, size as u8, 0, 0]);
        words(&mut head, &[x as u16, y as u16]);
        longs(&mut head, &[one.len() as u32, (from + body.len()) as u32]);
        body.extend(one);
    }
    head.extend(body);
    head
}
/// The file for a pointer: a `.cur`, or an `.ani` if it moves.
pub fn file(kind: Kind, sizes: &[u32], ink: &Ink) -> Vec<u8> {
    if !kind.moves() {
        return still(kind, sizes, ink, 0.0);
    }
    let mut head = vec![];
    // The last one says that what follows are pointers rather than bare pictures.
    longs(&mut head, &[36, STEPS, STEPS, 0, 0, 0, 0, PACE, 1]);
    let frames = (0..STEPS).flat_map(|n| chunk(b"icon", &still(kind, sizes, ink, n as f32 / STEPS as f32)));
    let list: Vec<u8> = b"fram".iter().copied().chain(frames).collect();
    let all: Vec<u8> = b"ACON".iter().copied().chain(chunk(b"anih", &head)).chain(chunk(b"LIST", &list)).collect();
    chunk(b"RIFF", &all)
}
/// What the file is called.
pub fn file_name(kind: Kind) -> String {
    format!("{}.{}", kind.name().to_lowercase(), if kind.moves() { "ani" } else { "cur" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::hue;

    const INKS: [fn(Color, Color) -> Ink; 3] = [Ink::dark, Ink::light, |_, accent| Ink::bright(accent)];

    fn at(px: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        px[((y * size + x) * 4) as usize..][..4].try_into().unwrap()
    }

    #[test]
    fn every_pointer_fits_and_points() {
        for kind in Kind::ALL {
            for size in [32, 40, 48, 72, 96] {
                let px = draw(kind, size, &Ink::dark(COAL, hue::SKY), 0.3);
                assert_eq!(px.len() as u32, size * size * 4);
                let edge = (0..size).flat_map(|i| [(i, 0), (i, size - 1), (0, i), (size - 1, i)]);
                // Only the shadow may reach the edge.
                assert!(edge.map(|(x, y)| at(&px, size, x, y)[3]).max().unwrap() < 100, "{kind:?} is cut off at {size}");
                let (x, y) = hot(kind, size);
                // The ring turns around its middle, and the others have something there.
                assert!(kind == Kind::Wait || at(&px, size, x, y)[3] > 150, "{kind:?} has nothing where it points, at {size}");
                let full = px.as_chunks::<4>().0.iter().filter(|p| p[3] > 200).count() as f32 / (size * size) as f32;
                assert!((0.04..0.4).contains(&full), "{kind:?} covers {full} of its square");
            }
        }
    }
    #[test]
    fn they_are_seen_on_white_and_on_black() {
        for (n, ink) in INKS.iter().enumerate() {
            for kind in Kind::ALL {
                let px = draw(kind, 32, &ink(COAL, hue::SKY), 0.3);
                for back in [Color::WHITE, Color::BLACK] {
                    let seen = |p: &[u8; 4]| {
                        let f = |v: u8| v as f32 / 255.0;
                        back.mix(Color { r: f(p[2]), g: f(p[1]), b: f(p[0]), a: 1.0 }, f(p[3])).contrast(back) > if n == 2 || kind == Kind::No { 1.9 } else { 4.5 }
                    };
                    assert!(px.as_chunks::<4>().0.iter().filter(|p| seen(p)).count() > 24, "{kind:?} of set {n} is lost on {}", back.hex());
                }
            }
        }
    }
    /// Each is as large as it was asked to be, and points at the same place.
    #[test]
    fn smaller_ones_point_as_well() {
        let ink = Ink::light(COAL, hue::SKY);
        for kind in Kind::ALL {
            for size in [32, 48, 96] {
                let much = |s: f32| draw(kind, size, &ink.sized(s), 0.3).as_chunks::<4>().0.iter().map(|p| p[3] as f32).sum::<f32>();
                let (small, whole) = (much(0.7), much(1.0));
                assert!((0.4..0.6).contains(&(small / whole)), "{kind:?} at {size}: {}", small / whole);
                let (x, y) = hot(kind, size);
                assert!(kind == Kind::Wait || at(&draw(kind, size, &ink.sized(0.7), 0.3), size, x, y)[3] > 150, "{kind:?} at {size}");
            }
        }
    }
    /// A sharp corner is thin a little way in. A round one is not.
    #[test]
    fn no_tip_is_sharp() {
        let far = |kind: Kind, p: P| -> usize { (-60..60).filter(|i| kind.edge((p.0 + *i as f32 / 10.0, p.1)) < 0.0).count() };
        // One unit below the highest point there is something three units wide.
        for kind in [Kind::Arrow, Kind::UpDown, Kind::Up, Kind::Hand, Kind::Move] {
            let x = if kind == Kind::Arrow { TIP.0 } else { kind.spot().0 };
            let top = (0..320).map(|i| i as f32 / 10.0).find(|y| kind.edge((x, *y)) < 0.0).unwrap();
            assert!(far(kind, (x, top + 1.0)) >= 24, "{kind:?}: {}", far(kind, (x, top + 1.0)));
        }
    }
    #[test]
    fn makes_what_the_screens_ask_for() {
        assert_eq!(sizes(32, &[1.5, 1.0]), [32, 48, 64, 96]);
        assert_eq!(sizes(48, &[1.25, 2.0]), [32, 48, 60, 64, 96]);
        assert_eq!(sizes(200, &[3.0]), [32, 48, 64, 96, 256]);
        assert_eq!(sizes(0, &[]), [32, 48, 64, 96]);
    }

    fn u16_at(b: &[u8], i: usize) -> usize {
        u16::from_le_bytes([b[i], b[i + 1]]) as usize
    }
    fn u32_at(b: &[u8], i: usize) -> usize {
        u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize
    }
    fn check_still(b: &[u8], kind: Kind, sizes: &[u32]) {
        assert_eq!((u16_at(b, 0), u16_at(b, 2), u16_at(b, 4)), (0, 2, sizes.len()));
        let mut next = 6 + 16 * sizes.len();
        for (n, size) in sizes.iter().enumerate() {
            let (e, s) = (6 + 16 * n, *size as usize);
            assert_eq!((b[e] as usize, b[e + 1] as usize), (s % 256, s % 256));
            assert_eq!((u16_at(b, e + 4) as u32, u16_at(b, e + 6) as u32), hot(kind, *size));
            let (len, from) = (u32_at(b, e + 8), u32_at(b, e + 12));
            assert_eq!((from, len), (next, 40 + s * s * 4 + s.div_ceil(32) * 4 * s));
            assert_eq!((u32_at(b, from), u32_at(b, from + 4), u32_at(b, from + 8), u16_at(b, from + 14)), (40, s, s * 2, 32));
            next += len;
        }
        assert_eq!(next, b.len());
    }
    #[test]
    fn files_are_what_windows_expects() {
        let ink = Ink::bright(hue::MINT);
        let all = [32, 60, 256];
        check_still(&file(Kind::Hand, &all, &ink), Kind::Hand, &all);
        let b = file(Kind::Busy, &[32, 48], &ink);
        assert_eq!((&b[..4], u32_at(&b, 4), &b[8..12]), (&b"RIFF"[..], b.len() - 8, &b"ACON"[..]));
        assert_eq!((&b[12..16], u32_at(&b, 16), u32_at(&b, 20), u32_at(&b, 24)), (&b"anih"[..], 36, 36, STEPS as usize));
        assert_eq!((&b[56..60], &b[64..68]), (&b"LIST"[..], &b"fram"[..]));
        let (mut i, mut n) = (68, 0);
        while i < b.len() {
            assert_eq!(&b[i..i + 4], b"icon");
            let len = u32_at(&b, i + 4);
            check_still(&b[i + 8..i + 8 + len], Kind::Busy, &[32, 48]);
            (i, n) = (i + 8 + len.next_multiple_of(2), n + 1);
        }
        assert_eq!((i, n), (b.len(), STEPS));
    }
    #[test]
    fn has_a_file_for_everything_windows_asks_for() {
        let mut all: Vec<_> = Kind::ALL.iter().map(|k| file_name(*k)).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 17);
        assert!(all.contains(&"arrow.cur".into()) && all.contains(&"wait.ani".into()) && all.contains(&"sizenwse.cur".into()));
    }
}
