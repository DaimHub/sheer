//! The signs of the weather, drawn in code: the same on every version of Windows, and made for the ground they stand on.
use crate::color::{rgb, Color};
use crate::feeds::Sky;
use crate::mark::{square, Paper};

type P = (f32, f32);
/// Everything is laid out on a square of this size.
const BOX: f32 = 100.0;

const SUN: [Color; 2] = [rgb(0xffdf6b), rgb(0xffa730)];
const DROP: [Color; 2] = [rgb(0x5cb8ff), rgb(0x1f7fe0)];

/// How the clouds and the moon look on a dark ground, and on a light one, where white would be lost.
fn cloth(dark: bool) -> ([Color; 2], [Color; 2]) {
    if dark {
        ([rgb(0xffffff), rgb(0xb4bfd4)], [rgb(0xe9ecff), rgb(0xa9b4f0)])
    } else {
        ([rgb(0xa9b7cd), rgb(0x73839f)], [rgb(0x8b97dc), rgb(0x5764b8)])
    }
}

fn disc(p: P, at: P, r: f32) -> f32 {
    (p.0 - at.0).hypot(p.1 - at.1) - r
}
/// A line with round ends.
fn line(p: P, a: P, b: P, half: f32) -> f32 {
    let (d, q) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((q.0 * d.0 + q.1 * d.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0.0, 1.0);
    (q.0 - d.0 * t).hypot(q.1 - d.1 * t) - half
}
/// Two heaps on a flat foot, `up` higher than in the middle.
fn cloud(p: P, up: f32) -> f32 {
    let p = (p.0, p.1 + up);
    disc(p, (55.0, 44.0), 22.0).min(disc(p, (33.0, 53.0), 15.0)).min(line(p, (29.0, 58.0), (75.0, 58.0), 13.0))
}
/// A bolt: two wedges that touch.
fn bolt(p: P) -> f32 {
    const CORNERS: [P; 6] = [(56.0, 56.0), (39.0, 79.0), (50.0, 79.0), (44.0, 98.0), (64.0, 73.0), (52.5, 73.0)];
    let (mut near, mut within) = (f32::MAX, false);
    for i in 0..CORNERS.len() {
        let (a, b) = (CORNERS[i], CORNERS[(i + 1) % CORNERS.len()]);
        near = near.min(line(p, a, b, 0.0));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            within = !within;
        }
    }
    (if within { -near } else { near }) - 1.6
}

/// Premultiplied BGRA, for a ground that is `dark` or light.
pub fn sign(size: u32, sky: Sky, day: bool, dark: bool) -> Vec<u8> {
    let k = size as f32 / BOX;
    let (cloth, night) = cloth(dark);
    square(size, |p| {
        let p = (p.0 / k, p.1 / k);
        let mut paper = Paper::default();
        let cover = |d: f32| (0.5 - d * k).clamp(0.0, 1.0);
        let down = |c: [Color; 2], from: f32, to: f32| c[0].mix(c[1], ((p.1 - from) / (to - from)).clamp(0.0, 1.0));
        // Sun or moon, alone or looking out from behind a cloud.
        let mut light = |at: P, r: f32| {
            if day {
                paper.over(down(SUN, at.1 - r, at.1 + r), cover(disc(p, at, r)));
            } else {
                let bite = disc(p, (at.0 + r * 0.62, at.1 - r * 0.42), r * 0.88);
                paper.over(down(night, at.1 - r, at.1 + r), cover(disc(p, at, r).max(-bite)));
            }
        };
        match sky {
            Sky::Clear if day => {
                light((50.0, 50.0), 21.0);
                // Eight rays: one of them, as seen from its own direction.
                let turn = (p.1 - 50.0).atan2(p.0 - 50.0);
                let part = std::f32::consts::FRAC_PI_4;
                let (turn, far) = (turn - (turn / part).round() * part, disc(p, (50.0, 50.0), 0.0));
                paper.over(down(SUN, 10.0, 90.0), cover(line((far * turn.cos(), far * turn.sin()), (33.0, 0.0), (41.0, 0.0), 3.6)));
            }
            Sky::Clear => light((48.0, 52.0), 36.0),
            _ => {
                let up = match sky {
                    Sky::Partly => -9.0,
                    Sky::Cloudy => 0.0,
                    _ => 14.0,
                };
                if sky == Sky::Partly {
                    light((67.0, 36.0), 22.0);
                    // A little air between the two.
                    let air = cover(cloud(p, up) - 4.5);
                    paper.px = paper.px.map(|v| v * (1.0 - air));
                }
                paper.over(down(cloth, 24.0 - up, 72.0 - up), cover(cloud(p, up)));
            }
        }
        match sky {
            Sky::Fog => {
                for (y, a, b) in [(74.0, 20.0, 66.0), (88.0, 34.0, 80.0)] {
                    paper.over(cloth[1], cover(line(p, (a, y), (b, y), 3.8)));
                }
            }
            Sky::Rain => {
                for x in [33.0, 53.0, 73.0] {
                    paper.over(down(DROP, 66.0, 92.0), cover(line(p, (x, 72.0), (x - 7.0, 88.0), 3.8)));
                }
            }
            Sky::Snow => {
                for at in [(32.0, 74.0), (52.0, 84.0), (72.0, 74.0)] {
                    paper.over(if dark { Color::WHITE } else { DROP[0] }, cover(disc(p, at, 5.4)));
                }
            }
            Sky::Storm => paper.over(down(SUN, 56.0, 98.0), cover(bolt(p))),
            _ => {}
        }
        paper.px
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Sky; 7] = [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Fog, Sky::Rain, Sky::Snow, Sky::Storm];
    #[test]
    fn every_weather_is_seen_and_is_like_no_other() {
        for (dark, back) in [(true, 0.08), (false, 0.95)] {
            for size in [14, 21, 48] {
                let all: Vec<_> = ALL.iter().flat_map(|s| [(*s, true), (*s, false)]).map(|(s, day)| (s, day, sign(size, s, day, dark))).collect();
                for (s, day, px) in &all {
                    let far = |p: &[u8; 4]| p[..3].iter().map(|v| (*v as f32 / 255.0 + back * (1.0 - p[3] as f32 / 255.0) - back).abs()).fold(0.0, f32::max);
                    let seen = px.as_chunks::<4>().0.iter().filter(|p| far(p) > 0.2).count() as f32 / (size * size) as f32;
                    assert!(seen > 0.13, "{s:?} at {size} on {back}: {seen}");
                    assert!(px.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|v| *v <= p[3])), "premultiplied");
                    let edge = |i: usize| px[i * 4 + 3];
                    let n = size as usize;
                    assert!([0, n - 1, n * (n - 1), n * n - 1].into_iter().all(|i| edge(i) == 0), "{s:?}: cut off at a corner");
                    for (other, at, py) in &all {
                        // Only sun and moon tell the night from the day.
                        let same = s == other && (day == at || !matches!(s, Sky::Clear | Sky::Partly));
                        assert_eq!(px == py, same, "{s:?} {day} and {other:?} {at}");
                    }
                }
            }
        }
    }
}
