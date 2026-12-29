//! Where another screen goes on beyond the edge a bar hides at, the pointer is over there before it can call the bar. So it is
//! held at the edge for a moment. What stops there has arrived, and what keeps pushing gets across.

use crate::config::Edge;

type Spot = (i32, i32);
/// Left, top, width and height of a screen, in pixels of the desktop.
pub type Area = [i32; 4];

/// A part of an edge that holds the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rim {
    /// The screen that is left there.
    pub screen: Area,
    pub edge: Edge,
    /// From where to where along it.
    pub along: [i32; 2],
    /// For how long somebody has to push, in milliseconds, and how far after that, in pixels.
    pub hold: u64,
    pub push: i32,
}

/// Who stops pushing for this long, in milliseconds, has arrived, and begins anew.
const REST: u64 = 120;

/// The same place as if that edge were one along the top or the bottom: how far along it, and then how far down. Twice is back.
fn turn(edge: Edge, (x, y): Spot) -> Spot {
    if edge.upright() {
        (y, x)
    } else {
        (x, y)
    }
}
fn lay(edge: Edge, [x, y, w, h]: Area) -> Area {
    let ((x, y), (w, h)) = (turn(edge, (x, y)), turn(edge, (w, h)));
    [x, y, w, h]
}
/// Does the screen begin at this edge?
fn first(edge: Edge) -> bool {
    matches!(edge, Edge::Top | Edge::Left)
}

impl Rim {
    /// The parts of an edge beyond which there is one of `all` screens, as far as they lie within `along`.
    pub fn along(screen: Area, edge: Edge, along: [i32; 2], all: &[Area], hold: u64, push: i32) -> Vec<Rim> {
        let [left, top, long, deep] = lay(edge, screen);
        let beyond = if first(edge) { top - 1 } else { top + deep };
        let next = all.iter().map(|s| lay(edge, *s)).filter(|[_, y, _, h]| (*y..y + h).contains(&beyond));
        let shared = next.map(|[x, _, w, _]| [along[0].max(left).max(x), along[1].min(left + long).min(x + w)]);
        shared.filter(|[l, r]| l < r).map(|along| Rim { screen, edge, along, hold, push }).collect()
    }
    /// How far beyond the edge that is, if somebody gets there from this side of it.
    fn beyond(&self, from: Spot, to: Spot) -> Option<i32> {
        let ([x, y, w, h], from, to) = (lay(self.edge, self.screen), turn(self.edge, from), turn(self.edge, to));
        if !(x..x + w).contains(&from.0) || !(y..y + h).contains(&from.1) {
            return None;
        }
        let (edge, far) = if first(self.edge) { (y, y - to.1) } else { (y + h - 1, to.1 - (y + h - 1)) };
        // Where it crosses the edge counts, not where it ends: with one jerk the pointer goes far.
        let part = (edge - from.1) as f32 / (to.1 - from.1) as f32;
        let at = if far > 0 { from.0 + ((to.0 - from.0) as f32 * part) as i32 } else { return None };
        (self.along[0]..self.along[1]).contains(&at).then_some(far)
    }
    /// The place at the edge where it is held on its way there.
    fn stop(&self, to: Spot) -> Spot {
        let ([x, y, w, h], to) = (lay(self.edge, self.screen), turn(self.edge, to));
        // As in a corner, it still goes along the edge.
        turn(self.edge, (to.0.max(x).min(x + w - 1), if first(self.edge) { y } else { y + h - 1 }))
    }
}

/// The pointer at such an edge.
#[derive(Default, Debug)]
pub struct Held {
    push: Option<Push>,
}
#[derive(Debug)]
struct Push {
    rim: Rim,
    since: u64,
    last: u64,
    far: i32,
}
impl Held {
    /// The pointer wants to go from one place to another. Where it has to stay instead, if it is held. `free`: whether nothing
    /// may hold it now, which is only asked at an edge. `now`: in milliseconds.
    pub fn moved(&mut self, rims: &[Rim], from: Spot, to: Spot, now: u64, free: impl FnOnce() -> bool) -> Option<Spot> {
        let (rim, far) = rims.iter().find_map(|r| Some((r, r.beyond(from, to)?)))?;
        if free() {
            self.push = None;
            return None;
        }
        // Who goes along the edge does not mean to get across, however crooked the way is.
        let (along, over) = turn(rim.edge, (to.0 - from.0, to.1 - from.1));
        let across = over.abs() * 2 >= along.abs();
        let p = match &mut self.push {
            Some(p) if p.rim == *rim && now.saturating_sub(p.last) <= REST => p,
            p => p.insert(Push { rim: *rim, since: now, last: now, far: 0 }),
        };
        if across {
            p.last = now;
            if now.saturating_sub(p.since) >= rim.hold {
                p.far += far;
            }
            if p.far > rim.push {
                self.push = None;
                return None;
            }
        }
        Some(rim.stop(to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABOVE: Area = [0, 0, 3840, 2160];
    const BELOW: Area = [640, 2160, 2560, 720];
    fn rims() -> Vec<Rim> {
        Rim::along(ABOVE, Edge::Bottom, [900, 2900], &[ABOVE, BELOW], 250, 60)
    }
    /// Pushes from `from` by the same step again and again, and says after how many milliseconds it gets across.
    fn across(held: &mut Held, rims: &[Rim], mut from: Spot, step: Spot, from_then: u64, every: u64) -> Option<u64> {
        for n in 0..400 {
            let to = (from.0 + step.0, from.1 + step.1);
            match held.moved(rims, from, to, from_then + n * every, || false) {
                Some(at) => from = at,
                None if !(ABOVE[1]..ABOVE[1] + ABOVE[3]).contains(&to.1) => return Some(n * every),
                None => from = to,
            }
        }
        None
    }

    #[test]
    fn only_where_another_screen_goes_on() {
        assert_eq!(rims().iter().map(|r| r.along).collect::<Vec<_>>(), [[900, 2900]]);
        let wide = Rim::along(ABOVE, Edge::Bottom, [-100, 9000], &[ABOVE, BELOW], 250, 60);
        assert_eq!(wide.iter().map(|r| r.along).collect::<Vec<_>>(), [[640, 3200]]);
        for all in [&[ABOVE][..], &[ABOVE, [3840, 0, 1920, 1080]], &[ABOVE, [0, -1080, 1920, 1080]], &[ABOVE, [3840, 2160, 1920, 1080]]] {
            assert!(Rim::along(ABOVE, Edge::Bottom, [900, 2900], all, 250, 60).is_empty(), "{all:?}");
        }
        // Two next to each other below it, and one above.
        let all = [ABOVE, [0, 2160, 1920, 1080], [1920, 2160, 1920, 1080], [-500, -1440, 2560, 1440]];
        assert_eq!(Rim::along(ABOVE, Edge::Bottom, [900, 2900], &all, 250, 60).iter().map(|r| r.along).collect::<Vec<_>>(), [[900, 1920], [1920, 2900]]);
        assert_eq!(Rim::along(ABOVE, Edge::Top, [0, 3840], &all, 250, 60).iter().map(|r| (r.edge, r.along)).collect::<Vec<_>>(), [(Edge::Top, [0, 2060])]);
    }
    /// A bar that stands at the side holds the pointer like one that lies there.
    #[test]
    fn the_sides_do_the_same() {
        let over = |[x, y, w, h]: Area| [y, x, h, w];
        let (left, right) = (over(ABOVE), over(BELOW));
        let there = Rim::along(left, Edge::Right, [900, 2900], &[left, right], 250, 60);
        assert_eq!(there.iter().map(|r| (r.edge, r.along)).collect::<Vec<_>>(), [(Edge::Right, [900, 2900])]);
        assert!(Rim::along(left, Edge::Left, [900, 2900], &[left, right], 250, 60).is_empty());
        let mut held = Held::default();
        assert_eq!(held.moved(&there, (1500, 1500), (2500, 1520), 0, || false), Some((2159, 1520)));
        // Up and down along the edge nobody falls off, and who pushes gets across.
        assert_eq!(held.moved(&there, (2159, 1520), (2162, 1530), 400, || false), Some((2159, 1530)));
        let last = (0..100).find(|n| held.moved(&there, (2159, 1530), (2199, 1530), 1000 + n * 8, || false).is_none());
        assert!(last.is_some_and(|n| (31..40).contains(&n)), "{last:?}");
        let back = Rim::along(right, Edge::Left, [900, 2900], &[left, right], 250, 60);
        assert_eq!(Held::default().moved(&back, (2160, 1500), (2100, 1500), 0, || false), Some((2160, 1500)));
    }
    #[test]
    fn a_jerk_ends_at_the_edge() {
        let (mut held, rims) = (Held::default(), rims());
        // Far over it with one step, from high above.
        assert_eq!(held.moved(&rims, (1500, 1500), (1520, 2500), 0, || false), Some((1520, 2159)));
        for n in 1..12 {
            assert_eq!(held.moved(&rims, (1520, 2159), (1520, 2359), n * 8, || false), Some((1520, 2159)), "{n}");
        }
        // It rests there, and the next one is held as long as the first.
        assert_eq!(held.moved(&rims, (1520, 2159), (1520, 2359), 2000, || false), Some((1520, 2159)));
        assert_eq!(held.moved(&rims, (1520, 2159), (1530, 2100), 2010, || false), None, "back up it is free");
    }
    #[test]
    fn who_keeps_pushing_gets_across() {
        for (step, every) in [(3, 8), (40, 8), (300, 8), (5, 1), (80, 16)] {
            let ms = across(&mut Held::default(), &rims(), (1500, 2100), (0, step), 0, every).unwrap();
            assert!((250..700).contains(&ms), "{step} every {every}: {ms}");
        }
        // The same up and down.
        let up = Rim::along(BELOW, Edge::Top, [900, 2900], &[ABOVE, BELOW], 250, 60);
        let (mut held, mut n) = (Held::default(), 0);
        while held.moved(&up, (1500, 2160), (1500, 2140), n * 8, || false) == Some((1500, 2160)) {
            n += 1;
        }
        assert!((32..40).contains(&n), "{n}");
    }
    #[test]
    fn along_the_edge_nobody_falls_off() {
        let mut held = Held::default();
        // Crooked, as a hand does it, for much longer than somebody has to push.
        let (mut at, mut now) = ((950, 2159), 0);
        while at.0 < 2850 {
            let to = (at.0 + 9, at.1 + 3);
            at = held.moved(&rims(), at, to, now, || false).expect("held");
            assert_eq!(at, (to.0, 2159));
            now += 8;
        }
        assert!(now > 1000);
    }
    #[test]
    fn beside_the_bar_the_way_is_free() {
        for x in [100, 700, 899, 2900, 3150] {
            assert_eq!(across(&mut Held::default(), &rims(), (x, 2150), (0, 20), 0, 8), Some(0), "{x}");
        }
        // Over the edge beside it, although it ends below the bar.
        assert_eq!(Held::default().moved(&rims(), (700, 2150), (1000, 2300), 0, || false), None);
        // Whoever comes from the other screen, or moves about there, is none of its business.
        for (from, to) in [((1500, 2200), (1500, 2100)), ((1500, 2200), (1500, 2300)), ((-5, 100), (1500, 2200))] {
            assert_eq!(Held::default().moved(&rims(), from, to, 0, || false), None);
        }
    }
    #[test]
    fn with_something_in_the_hand_it_is_not_held() {
        let mut held = Held::default();
        assert_eq!(held.moved(&rims(), (1500, 2150), (1500, 2170), 0, || true), None);
        let mut asked = false;
        held.moved(&rims(), (1500, 1000), (1500, 1100), 0, || std::mem::replace(&mut asked, true));
        assert!(!asked, "in the middle of the screen nobody has to know");
        assert!(held.moved(&rims(), (1500, 2150), (1500, 2170), 0, || false).is_some());
    }
}
