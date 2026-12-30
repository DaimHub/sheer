//! Windows that share a screen without lying on each other: who gets which part of it.
use crate::aim::How;
use crate::halves::{Room, Tree};
use serde::{Deserialize, Serialize};

/// A place on the desktop, in pixels: left, top, width, height.
pub type Place = [i32; 4];

/// How a screen is shared. On one that is higher than wide everything is turned: what was beside it is below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Plan {
    /// A new one halves the place of the one in front.
    #[default]
    #[serde(alias = "spiral")]
    Halves,
    /// A big one, and the others on top of each other beside it.
    Main,
    /// The big one in the middle, the others on both sides.
    Middle,
    /// Side by side.
    Columns,
    /// In rows.
    Grid,
}
impl Plan {
    pub const ALL: [Plan; 5] = [Plan::Halves, Plan::Main, Plan::Middle, Plan::Columns, Plan::Grid];
    /// What suits a screen of that shape until somebody chooses.
    pub fn for_screen(area: Place) -> Plan {
        let (long, short) = (area[2].max(area[3]), area[2].min(area[3]));
        if long > short * 5 / 2 {
            Plan::Columns
        } else {
            Plan::Halves
        }
    }
    pub fn next(self) -> Plan {
        let i = Plan::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Plan::ALL[(i + 1) % Plan::ALL.len()]
    }
    /// Is there one that may be bigger than the others?
    pub fn has_big(self) -> bool {
        matches!(self, Plan::Main | Plan::Middle)
    }
}

/// How much of the screen the big window has: at first, at least and at most.
pub const BIG: f32 = 0.5;
pub const BIG_MIN: f32 = 0.25;
pub const BIG_MAX: f32 = 0.8;

/// What is remembered of a screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shared {
    /// The screen, the way `desk::Screen` names it.
    pub key: String,
    pub on: bool,
    /// `None` until somebody chooses.
    pub plan: Option<Plan>,
    pub big: f32,
}
impl Default for Shared {
    fn default() -> Self {
        Shared { key: String::new(), on: false, plan: None, big: BIG }
    }
}

/// Share out a length by weight: for each its weight and what it needs, which is no less than `least`. Everybody gets what
/// they need, as long as there is enough for all. Where each part begins, and how long it is.
pub(crate) fn split(from: i32, len: i32, gap: i32, least: i32, parts: &[(f32, i32)]) -> Vec<(i32, i32)> {
    let n = parts.len() as i32;
    let room = (len - gap * (n - 1)).max(n);
    // Those who get what they need, because their share would be less.
    let mut own: Vec<Option<f32>> = vec![None; parts.len()];
    let rest = |own: &[Option<f32>]| {
        let left = room as f32 - own.iter().flatten().sum::<f32>();
        let weight: f32 = parts.iter().zip(own).filter(|(_, o)| o.is_none()).map(|(p, _)| p.0).sum();
        left / weight.max(f32::EPSILON)
    };
    let (needed, spare) = (parts.iter().map(|p| p.1).sum::<i32>(), room - n * least);
    if needed <= room {
        while let Some(i) = parts.iter().zip(&own).position(|(p, o)| o.is_none() && rest(&own) * p.0 < p.1 as f32) {
            own[i] = Some(parts[i].1 as f32);
        }
    } else if spare >= 0 {
        // What is missing is missing for all in the same way, down to the least. They lie a little on each other.
        let part = spare as f32 / (needed - n * least).max(1) as f32;
        own = parts.iter().map(|p| Some(least as f32 + (p.1 - least) as f32 * part)).collect();
    }
    let k = rest(&own);
    let mut at = from as f32;
    let mut out = vec![];
    for (p, o) in parts.iter().zip(&own) {
        let w = o.unwrap_or(k * p.0);
        // Rounded are the edges and not the lengths, so nothing is missing at the end.
        out.push((at.round() as i32, (at + w).round() as i32 - at.round() as i32));
        at += w + gap as f32;
    }
    out
}
/// The most any of them needs, in one direction.
fn most(needs: &[[i32; 2]], axis: usize) -> i32 {
    needs.iter().map(|n| n[axis]).max().unwrap_or(0)
}
/// On top of each other in a column.
fn stack((x, w): (i32, i32), y: i32, h: i32, gap: i32, least: i32, needs: &[[i32; 2]]) -> Vec<Place> {
    let parts: Vec<(f32, i32)> = needs.iter().map(|n| (1.0, n[1])).collect();
    split(y, h, gap, least, &parts).into_iter().map(|(y, h)| [x, y, w, h]).collect()
}
fn turned(p: Place) -> Place {
    [p[1], p[0], p[3], p[2]]
}

/// A place for each of them. `needs` is how small each can be made: width and height, and no less than `least`.
fn share(plan: Plan, area: Place, gap: i32, big: f32, least: [i32; 2], needs: &[[i32; 2]]) -> Vec<Place> {
    let [x, y, w, h] = area;
    let n = needs.len();
    if n < 2 {
        return vec![area; n];
    }
    if h > w && !matches!(plan, Plan::Grid | Plan::Halves) {
        let needs: Vec<[i32; 2]> = needs.iter().map(|n| [n[1], n[0]]).collect();
        return share(plan, turned(area), gap, big, [least[1], least[0]], &needs).into_iter().map(turned).collect();
    }
    match plan {
        Plan::Middle if n > 2 => {
            let (first, rest) = (needs[0], &needs[1..]);
            let (right, left) = rest.split_at(rest.len().div_ceil(2));
            let side = (1.0 - big) / 2.0;
            let c = split(x, w, gap, least[0], &[(side, most(left, 0)), (big, first[0]), (side, most(right, 0))]);
            let mut v = vec![[c[1].0, y, c[1].1, h]];
            v.extend(stack(c[2], y, h, gap, least[1], right));
            v.extend(stack(c[0], y, h, gap, least[1], left));
            v
        }
        Plan::Main | Plan::Middle => {
            let rest = &needs[1..];
            let c = split(x, w, gap, least[0], &[(big, needs[0][0]), (1.0 - big, most(rest, 0))]);
            let mut v = vec![[c[0].0, y, c[0].1, h]];
            v.extend(stack(c[1], y, h, gap, least[1], rest));
            v
        }
        Plan::Columns => {
            let parts: Vec<(f32, i32)> = needs.iter().map(|n| (1.0, n[0])).collect();
            split(x, w, gap, least[0], &parts).into_iter().map(|(x, w)| [x, y, w, h]).collect()
        }
        Plan::Grid => {
            // So many rows that a window is about half as wide again as it is high.
            let shape = |r: usize| ((w as f32 * (r * r) as f32) / (n as f32 * h as f32) / 1.5).ln().abs();
            let rows = (1..=n).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
            let mut left = needs;
            let of: Vec<&[[i32; 2]]> = (0..rows)
                .map(|r| {
                    let (row, rest) = left.split_at(n / rows + usize::from(r < n % rows));
                    left = rest;
                    row
                })
                .collect();
            let parts: Vec<(f32, i32)> = of.iter().map(|r| (1.0, most(r, 1))).collect();
            let mut v = vec![];
            for ((y, h), row) in split(y, h, gap, least[1], &parts).into_iter().zip(of) {
                let parts: Vec<(f32, i32)> = row.iter().map(|n| (1.0, n[0])).collect();
                v.extend(split(x, w, gap, least[0], &parts).into_iter().map(|(x, w)| [x, y, w, h]));
            }
            v
        }
        Plan::Halves => {
            // As if they had come one after the other. Where they really share a screen, `Table` knows better.
            let here: Vec<(isize, [i32; 2])> = (0..).zip(needs.iter().copied()).collect();
            Tree::chain(0..n as isize).places(area, &Room { gap, least, here: &here }).into_iter().map(|p| p.1).collect()
        }
    }
}

/// The space between two windows, and between them and the edges of what they share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    pub between: i32,
    pub edge: i32,
}
/// The same everywhere.
impl From<i32> for Gap {
    fn from(n: i32) -> Gap {
        Gap { between: n, edge: n }
    }
}
/// The part of the screen that is shared, without the space at its edges.
pub fn inside(area: Place, gap: impl Into<Gap>) -> Place {
    let e = gap.into().edge;
    [area[0] + e, area[1] + e, (area[2] - 2 * e).max(1), (area[3] - 2 * e).max(1)]
}
/// A place on the screen for each window. Smaller than `least` none is of any use: the big one takes no more than that
/// leaves it, and those for whom there is no room lie on top of each other in the last place.
pub fn places(plan: Plan, area: Place, gap: impl Into<Gap>, big: f32, least: [i32; 2], needs: &[[i32; 2]]) -> Vec<Place> {
    let gap = gap.into();
    let (area, gap, n) = (inside(area, gap), gap.between, needs.len());
    let needs: Vec<[i32; 2]> = needs.iter().map(|n| [n[0].max(least[0]), n[1].max(least[1])]).collect();
    for k in (1..=n).rev() {
        let mut some = needs[..k].to_vec();
        some[k - 1] = [most(&needs[k - 1..], 0), most(&needs[k - 1..], 1)];
        let mut v = share(plan, area, gap, big, least, &some);
        if k == 1 || v.iter().all(|p| p[2] >= least[0] && p[3] >= least[1]) {
            v.resize(n, v[k - 1]);
            return v;
        }
    }
    vec![]
}

fn common(a: Place, b: Place) -> i64 {
    let side = |i: usize| ((a[i] + a[i + 2]).min(b[i] + b[i + 2]) - a[i].max(b[i])).max(0) as i64;
    side(0) * side(1)
}
/// Who goes where to begin with, so that as little as possible moves: everybody takes the free place they are on already,
/// the ones in front first. `now` is front to back; for each place the window that gets it.
pub fn settle(now: &[Place], places: &[Place]) -> Vec<usize> {
    let mut out = vec![None; places.len()];
    for (w, at) in now.iter().enumerate() {
        let size = |p: Place| p[2] as i64 * p[3] as i64;
        let on = |i: &usize| (common(*at, places[*i]) * 1000 / size(*at).min(size(places[*i])).max(1), std::cmp::Reverse(*i));
        if let Some(i) = (0..places.len()).filter(|i| out[*i].is_none()).max_by_key(on) {
            out[i] = Some(w);
        }
    }
    out.into_iter().flatten().collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Up,
    Right,
    Down,
}
/// Does `q` lie beside `p` in that direction? How far away, and how much of their sides face each other.
pub(crate) fn facing(p: Place, q: Place, way: Way) -> Option<(i32, i32)> {
    let (axis, on) = match way {
        Way::Left => (0, false),
        Way::Right => (0, true),
        Way::Up => (1, false),
        Way::Down => (1, true),
    };
    let across = 1 - axis;
    let far = if on { q[axis] - (p[axis] + p[axis + 2]) } else { p[axis] - (q[axis] + q[axis + 2]) };
    let shared = (p[across] + p[across + 2]).min(q[across] + q[across + 2]) - p[across].max(q[across]);
    // What only touches a corner is not beside it.
    (q != p && far >= 0 && shared > 0).then_some((far, shared))
}
/// The place next to place `i` in that direction. Works for screens as well.
pub fn beside(places: &[Place], i: usize, way: Way) -> Option<usize> {
    let p = *places.get(i)?;
    let across = usize::from(matches!(way, Way::Left | Way::Right));
    let aside = |q: &Place| ((p[across] * 2 + p[across + 2]) - (q[across] * 2 + q[across + 2])).abs();
    let next = |q: &Place| facing(p, *q, way).map(|(far, shared)| (far, -shared, aside(q)));
    places.iter().enumerate().filter_map(|(i, q)| Some((next(q)?, i))).min().map(|n| n.1)
}

/// Somebody has changed the size of the window at place `i` by hand. How much the big one has from now on, if that is
/// what they pulled at.
pub fn pulled(plan: Plan, area: Place, gap: impl Into<Gap>, was: &[Place], i: usize, is: Place) -> Option<f32> {
    let gap = gap.into();
    let (area, gap) = (inside(area, gap), gap.between);
    if was.len() < 2 || !plan.has_big() {
        return None;
    }
    if area[3] > area[2] {
        let was: Vec<Place> = was.iter().map(|p| turned(*p)).collect();
        return split_at(plan, turned(area), gap, &was, i, turned(is));
    }
    split_at(plan, area, gap, was, i, is)
}
/// In the middle there is a gap on both sides of the big one.
fn in_the_middle(plan: Plan, n: usize) -> bool {
    plan == Plan::Middle && n > 2
}
fn split_at(plan: Plan, area: Place, gap: i32, was: &[Place], i: usize, is: Place) -> Option<f32> {
    let p = *was.get(i)?;
    let middle = in_the_middle(plan, was.len());
    let room = (area[2] - if middle { 2 * gap } else { gap }).max(1) as f32;
    let (first, right) = (was[0], |p: Place| p[0] + p[2]);
    let big = if i == 0 {
        (is[2] != p[2]).then_some(is[2])
    } else if p[0] == right(first) + gap {
        // The edge between it and the big one, seen from the other side.
        let moved = is[0] - p[0];
        (moved != 0).then_some(first[2] + if middle { 2 * moved } else { moved })
    } else if middle && right(p) + gap == first[0] {
        let moved = right(p) - right(is);
        (moved != 0).then_some(first[2] + 2 * moved)
    } else {
        None
    };
    big.map(|b| (b as f32 / room).clamp(BIG_MIN, BIG_MAX))
}

/// How much the big one has at these places, which may be less than it was meant to.
pub fn big_now(plan: Plan, area: Place, gap: impl Into<Gap>, places: &[Place]) -> Option<f32> {
    let gap = gap.into();
    let (area, gap, first) = (inside(area, gap), gap.between, places.first()?);
    if places.len() < 2 || !plan.has_big() {
        return None;
    }
    let along = usize::from(area[3] > area[2]) + 2;
    let gaps = if in_the_middle(plan, places.len()) { 2 * gap } else { gap };
    Some((first[along] as f32 / (area[along] - gaps).max(1) as f32).clamp(BIG_MIN, BIG_MAX))
}

/// The windows of a screen in the order of their places. One that is away for a while finds its seat again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    seats: Vec<(isize, bool)>,
    /// Who has halved whose place, for `Plan::Halves`.
    tree: Tree,
}
/// A screen and what is known about its windows, in the order of their seats: see `places`.
pub struct Ground<'a> {
    pub area: Place,
    pub gap: Gap,
    pub least: [i32; 2],
    pub needs: &'a [[i32; 2]],
}
impl Ground<'_> {
    fn room<'b>(&self, here: &'b [(isize, [i32; 2])]) -> Room<'b> {
        Room { gap: self.gap.between, least: self.least, here }
    }
}
impl Table {
    pub fn new(order: impl IntoIterator<Item = isize>) -> Table {
        let seats: Vec<(isize, bool)> = order.into_iter().map(|h| (h, true)).collect();
        Table { tree: Tree::chain(seats.iter().map(|s| s.0)), seats }
    }
    /// Those that are here.
    pub fn here(&self) -> Vec<isize> {
        self.seats.iter().filter(|s| s.1).map(|s| s.0).collect()
    }
    /// Those that are here and those that are away.
    pub fn all(&self) -> Vec<isize> {
        self.seats.iter().map(|s| s.0).collect()
    }
    /// `now` are the windows to be arranged, front to back. The others keep their seats as long as they are `alive`. A new one
    /// comes beside the one in front. `true` when something has changed.
    pub fn look(&mut self, now: &[isize], alive: impl Fn(isize) -> bool) -> bool {
        let was = self.here();
        self.seats.retain(|s| now.contains(&s.0) || alive(s.0));
        for s in &mut self.seats {
            s.1 = now.contains(&s.0);
        }
        let seats = &self.seats;
        self.tree.keep(&|h| seats.iter().any(|s| s.0 == h));
        // Those in the back were there first.
        for h in now.iter().rev() {
            if !self.sits(*h) {
                let front = now.iter().find(|o| self.sits(**o)).copied();
                self.join(*h, front, true);
            }
        }
        self.here() != was
    }
    fn sits(&self, h: isize) -> bool {
        self.seats.iter().any(|s| s.0 == h)
    }
    pub fn swap(&mut self, a: isize, b: isize) {
        let at = |h| self.seats.iter().position(|s| s.0 == h);
        if let (Some(i), Some(j)) = (at(a), at(b)) {
            self.seats.swap(i, j);
            self.tree.swap(a, b);
        }
    }
    /// It changes places with this one, or sits down beside it.
    pub fn come(&mut self, h: isize, other: Option<isize>, how: How) {
        match other {
            Some(o) if how == How::Swap => self.swap(h, o),
            _ => self.join(h, other, how != How::Before),
        }
    }
    /// It gives up its seat.
    pub fn leave(&mut self, h: isize) {
        self.seats.retain(|s| s.0 != h);
        self.tree.leave(h);
    }
    /// It sits down beside `other`, `after` it or before it, or at the end.
    pub fn join(&mut self, h: isize, other: Option<isize>, after: bool) {
        self.leave(h);
        let i = other.and_then(|o| self.seats.iter().position(|s| s.0 == o)).map(|i| i + usize::from(after)).unwrap_or(self.seats.len());
        self.seats.insert(i, (h, true));
        self.tree.halve(h, other, after);
    }

    /// A place for each of those that are here.
    pub fn places(&self, plan: Plan, big: f32, g: &Ground) -> Vec<Place> {
        if plan != Plan::Halves {
            return places(plan, g.area, g.gap, big, g.least, g.needs);
        }
        let here = self.with_needs(g);
        let v = self.tree.places(inside(g.area, g.gap), &g.room(&here));
        here.iter().map(|(h, _)| v.iter().find(|p| p.0 == *h).map_or(g.area, |p| p.1)).collect()
    }
    fn with_needs(&self, g: &Ground) -> Vec<(isize, [i32; 2])> {
        self.here().into_iter().zip(g.needs.iter().copied()).collect()
    }
    /// Somebody has changed the size of window `h` by hand, from `was` to `is`. For `Plan::Halves`; see `pulled` for others.
    pub fn pull(&mut self, h: isize, was: Place, is: Place, g: &Ground) {
        let edges = |p: Place| [p[0], p[1], p[0] + p[2], p[1] + p[3]];
        let (a, b, here) = (edges(was), edges(is), self.with_needs(g));
        let moved = [0, 1, 2, 3].map(|i| (a[i] != b[i]).then_some(b[i]));
        self.tree.pull(h, moved, inside(g.area, g.gap), &g.room(&here));
    }
    /// It gets that much more of the place it shares with the one beside it.
    pub fn grow(&mut self, h: isize, by: f32, g: &Ground) {
        let here = self.with_needs(g);
        self.tree.grow(h, by, inside(g.area, g.gap), &g.room(&here));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HD: Place = [0, 0, 1920, 1080];
    const ANY: [i32; 2] = [0, 0];

    /// Nothing overlaps, nothing is outside, and between neighbours is exactly the gap.
    fn sound(v: &[Place], area: Place, gap: impl Into<Gap>) {
        let gap = gap.into();
        let (inner, gap) = (inside(area, gap), gap.between);
        for (i, a) in v.iter().enumerate() {
            assert!(a[2] > 0 && a[3] > 0, "{a:?}");
            assert_eq!(common(*a, inner), a[2] as i64 * a[3] as i64, "{a:?} is not inside {inner:?}");
            for b in &v[i + 1..] {
                let wide = [a[0] - gap + 1, a[1] - gap + 1, a[2] + 2 * gap - 2, a[3] + 2 * gap - 2];
                assert_eq!(common(wide, *b), 0, "{a:?} and {b:?} are too close");
            }
        }
        let used: i64 = v.iter().map(|p| (p[2] + gap) as i64 * (p[3] + gap) as i64).sum();
        assert_eq!(used, (inner[2] + gap) as i64 * (inner[3] + gap) as i64, "nothing is left over: {v:?}");
    }
    #[test]
    fn every_plan_fills_every_screen() {
        for area in [HD, [-1080, 40, 1080, 1920], [0, 2160, 2560, 720], [0, 0, 3840, 2088], [100, 0, 1000, 1000]] {
            for plan in Plan::ALL {
                for n in 1..12 {
                    let uneven = |between, edge| Gap { between, edge };
                    for (gap, big) in [(0.into(), BIG), (8.into(), BIG), (13.into(), 0.62), (8.into(), BIG_MIN), (8.into(), BIG_MAX), (uneven(0, 24), BIG), (uneven(17, 0), BIG), (uneven(3, 5), 0.7)] {
                        let v = places(plan, area, gap, big, [1, 1], &vec![ANY; n]);
                        assert_eq!(v.len(), n);
                        sound(&v, area, gap);
                    }
                }
            }
        }
        assert!(places(Plan::Main, HD, 8, BIG, [1, 1], &[]).is_empty());
    }
    #[test]
    fn the_plans_look_as_they_are_called() {
        let v = |plan, n| places(plan, HD, 0, 0.6, [1, 1], &vec![ANY; n]);
        assert_eq!(v(Plan::Main, 1), [HD]);
        assert_eq!(v(Plan::Main, 3), [[0, 0, 1152, 1080], [1152, 0, 768, 540], [1152, 540, 768, 540]]);
        assert_eq!(v(Plan::Middle, 2), v(Plan::Main, 2), "with two there is no middle");
        assert_eq!(v(Plan::Middle, 4), [[384, 0, 1152, 1080], [1536, 0, 384, 540], [1536, 540, 384, 540], [0, 0, 384, 1080]]);
        assert_eq!(v(Plan::Columns, 3), [[0, 0, 640, 1080], [640, 0, 640, 1080], [1280, 0, 640, 1080]]);
        assert_eq!(v(Plan::Grid, 4), [[0, 0, 960, 540], [960, 0, 960, 540], [0, 540, 960, 540], [960, 540, 960, 540]]);
        assert_eq!(v(Plan::Grid, 5).iter().filter(|p| p[1] == 0).count(), 3, "three above two");
        assert_eq!(v(Plan::Halves, 4), [[0, 0, 960, 1080], [960, 0, 960, 540], [960, 540, 480, 540], [1440, 540, 480, 540]]);
        // Turned, on a screen that stands.
        let high = |plan, n| places(plan, [0, 0, 1080, 1920], 0, 0.6, [1, 1], &vec![ANY; n]);
        assert_eq!(high(Plan::Main, 3), [[0, 0, 1080, 1152], [0, 1152, 540, 768], [540, 1152, 540, 768]]);
        assert_eq!(high(Plan::Columns, 2), [[0, 0, 1080, 960], [0, 960, 1080, 960]]);
        assert_eq!(high(Plan::Grid, 2), [[0, 0, 1080, 960], [0, 960, 1080, 960]]);
        assert_eq!(high(Plan::Halves, 2), high(Plan::Grid, 2));
    }
    #[test]
    fn a_wide_low_screen_begins_with_columns() {
        assert_eq!(Plan::for_screen([0, 0, 2560, 720]), Plan::Columns);
        assert_eq!(Plan::for_screen([0, 0, 720, 2560]), Plan::Columns);
        assert_eq!(Plan::for_screen(HD), Plan::Halves);
        assert_eq!(Plan::for_screen([0, 0, 3440, 1440]), Plan::Halves);
        let mut p = Plan::Main;
        for _ in Plan::ALL {
            p = p.next();
        }
        assert_eq!(p, Plan::Main, "once around");
    }
    #[test]
    fn who_needs_more_gets_more() {
        let v = places(Plan::Main, HD, 0, 0.5, [1, 1], &[ANY, [1200, 0], [0, 700]]);
        assert_eq!(v, [[0, 0, 720, 1080], [720, 0, 1200, 380], [720, 380, 1200, 700]]);
        // The rest is shared as before.
        let v = places(Plan::Columns, HD, 0, 0.5, [1, 1], &[[900, 0], ANY, ANY]);
        assert_eq!(v.iter().map(|p| p[2]).collect::<Vec<_>>(), [900, 510, 510]);
        // Not enough for all: then nobody is preferred, and those who need little do not pay for it.
        let v = places(Plan::Columns, HD, 0, 0.5, [1, 1], &[[1500, 0], [1500, 0]]);
        assert_eq!(v.iter().map(|p| p[2]).collect::<Vec<_>>(), [960, 960]);
        let v = places(Plan::Columns, HD, 0, 0.5, [320, 200], &[[900, 0], [900, 0], ANY]);
        assert_eq!(v.iter().map(|p| p[2]).collect::<Vec<_>>(), [800, 800, 320]);
        for plan in Plan::ALL {
            sound(&places(plan, HD, 8, 0.5, [1, 1], &[[700, 300], ANY, [500, 0], ANY, [0, 400]]), HD, 8);
        }
    }
    #[test]
    fn too_many_lie_on_each_other() {
        let v = places(Plan::Columns, HD, 0, 0.5, [500, 300], &[ANY; 6]);
        assert_eq!(v[..3].iter().map(|p| p[2]).collect::<Vec<_>>(), [640; 3]);
        assert!(v[3..].iter().all(|p| *p == v[2]), "the others in the last place");
        assert_eq!(places(Plan::Columns, [0, 0, 300, 200], 0, 0.5, [500, 300], &[ANY; 3]), [[0, 0, 300, 200]; 3], "no room at all");
        // Whoever lies there needs what they need.
        let v = places(Plan::Main, HD, 0, 0.5, [500, 600], &[ANY, ANY, [1100, 0]]);
        assert_eq!(v, [[0, 0, 820, 1080], [820, 0, 1100, 1080], [820, 0, 1100, 1080]]);
    }
    #[test]
    fn at_first_little_moves() {
        let p = places(Plan::Main, HD, 0, 0.5, [1, 1], &[ANY; 3]);
        let (left, top, low) = ([100, 90, 700, 800], [1100, 20, 700, 400], [1000, 600, 900, 400]);
        assert_eq!(settle(&[low, left, top], &p), [1, 2, 0]);
        // Whatever covers everything: in front means first.
        assert_eq!(settle(&[HD, HD, HD], &p), [0, 1, 2]);
        assert_eq!(settle(&[HD, left, low], &p), [0, 1, 2], "the one in front chooses first, the others take what is left");
        assert_eq!(settle(&[low, HD, HD], &p), [1, 2, 0]);
        // Somewhere else, or nowhere.
        assert_eq!(settle(&[[5000, 0, 100, 100], [0, 0, 0, 0]], &p[..2]), [0, 1]);
        assert!(settle(&[], &[]).is_empty());
    }
    #[test]
    fn the_neighbour_in_a_direction() {
        let p = places(Plan::Main, HD, 8, 0.5, [1, 1], &[ANY; 4]);
        assert_eq!(beside(&p, 0, Way::Right), Some(2), "the one at the same height");
        assert_eq!([1, 2, 3].map(|i| beside(&p, i, Way::Left)), [Some(0); 3]);
        assert_eq!((beside(&p, 1, Way::Down), beside(&p, 3, Way::Up)), (Some(2), Some(2)));
        assert_eq!([Way::Left, Way::Up, Way::Down].map(|w| beside(&p, 0, w)), [None; 3]);
        assert_eq!((beside(&p, 9, Way::Up), beside(&[], 0, Way::Up)), (None, None));
        // Two in one place are not beside each other.
        assert_eq!(beside(&[p[0], p[1], p[1]], 1, Way::Down), None);
        // A screen below another one, and one that only touches a corner.
        let screens = [[0, 0, 3840, 2160], [640, 2160, 2560, 720], [3840, 2160, 1920, 1080]];
        assert_eq!(beside(&screens, 0, Way::Down), Some(1));
        assert_eq!(beside(&screens, 1, Way::Up), Some(0));
        assert_eq!(beside(&screens, 0, Way::Right), None);
    }
    #[test]
    fn pulling_at_the_edge_of_the_big_one() {
        let p = places(Plan::Main, HD, 10, 0.5, [1, 1], &[ANY; 3]);
        let near = |a: Option<f32>, b: f32| assert!(a.is_some_and(|a| (a - b).abs() < 0.002), "{a:?} is not {b}");
        // The right edge of the big one, and the left edge of one beside it: the same line.
        near(pulled(Plan::Main, HD, 10, &p, 0, [10, 10, 1200, 1060]), 1200.0 / 1890.0);
        near(pulled(Plan::Main, HD, 10, &p, 2, [1220, p[2][1], 690, p[2][3]]), 1200.0 / 1890.0);
        assert_eq!(pulled(Plan::Main, HD, 10, &p, 2, [p[2][0], 300, p[2][2], 770]), None, "that was another edge");
        assert_eq!(pulled(Plan::Main, HD, 10, &p, 0, [10, 10, 1900, 1060]), Some(BIG_MAX));
        assert_eq!(pulled(Plan::Columns, HD, 10, &p, 0, [10, 10, 1200, 1060]), None);
        let m = places(Plan::Middle, HD, 10, 0.5, [1, 1], &[ANY; 3]);
        near(pulled(Plan::Middle, HD, 10, &m, 0, [400, 10, 1100, 1060]), 1100.0 / 1880.0);
        near(pulled(Plan::Middle, HD, 10, &m, 1, [m[1][0] + 50, 10, m[1][2] - 50, 1060]), (m[0][2] + 100) as f32 / 1880.0);
        near(pulled(Plan::Middle, HD, 10, &m, 2, [10, 10, m[2][2] - 50, 1060]), (m[0][2] + 100) as f32 / 1880.0);
        // On a screen that stands it is the edge below.
        let high = [0, 0, 1080, 1920];
        let p = places(Plan::Main, high, 0, 0.5, [1, 1], &[ANY; 2]);
        near(pulled(Plan::Main, high, 0, &p, 0, [0, 0, 1080, 1344]), 0.7);
        assert_eq!(pulled(Plan::Main, HD, 10, &p[..1], 0, HD), None, "nobody there to take it from");
    }
    #[test]
    fn the_big_one_leaves_enough_for_the_others() {
        let near = |a: Option<f32>, b: f32| assert!(a.is_some_and(|a| (a - b).abs() < 0.002), "{a:?} is not {b}");
        for plan in [Plan::Main, Plan::Middle] {
            for (area, n) in [(HD, 3), ([0, 0, 1080, 1920], 3), (HD, 2)] {
                let p = places(plan, area, 8, 0.5, [320, 200], &vec![ANY; n]);
                near(big_now(plan, area, 8, &p), 0.5);
                let p = places(plan, area, 8, 0.8, [320, 200], &vec![ANY; n]);
                sound(&p, area, 8);
                assert_eq!(p.iter().collect::<std::collections::HashSet<_>>().len(), n, "{plan:?}: nobody has to go below another");
                assert!(p.iter().all(|p| p[2] >= 320 && p[3] >= 200), "{plan:?} {p:?}");
            }
        }
        let p = places(Plan::Middle, HD, 8, 0.8, [320, 200], &[ANY; 3]);
        near(big_now(Plan::Middle, HD, 8, &p), (1888 - 2 * 320) as f32 / 1888.0);
        assert_eq!((big_now(Plan::Grid, HD, 8, &p), big_now(Plan::Main, HD, 8, &p[..1]), big_now(Plan::Main, HD, 8, &[])), (None, None, None));
    }
    #[test]
    fn a_seat_is_kept_while_somebody_is_away() {
        let mut t = Table::new([1, 2, 3]);
        assert!(!t.look(&[3, 1, 2], |_| true), "what is in front does not matter");
        assert!(t.look(&[1, 3], |_| true), "2 is minimised");
        assert_eq!((t.here(), t.all()), (vec![1, 3], vec![1, 2, 3]));
        assert!(t.look(&[4, 1, 3], |_| true));
        assert_eq!(t.here(), [1, 4, 3], "a new one comes beside the one that was in front");
        assert!(t.look(&[1, 2, 3, 4], |_| true));
        assert_eq!(t.here(), [1, 4, 2, 3], "2 is back where it was");
        assert!(t.look(&[1, 3, 4], |h| h != 2));
        assert!(t.look(&[2, 3, 1, 4], |_| true));
        assert_eq!(t.here(), [1, 4, 3, 2], "it had been closed, so this is another one");
        assert!(t.look(&[6, 5, 1, 2, 3, 4], |_| true));
        assert_eq!(t.here(), [1, 5, 6, 4, 3, 2], "two at once: the one in the back came first");
        t.leave(5);
        t.leave(6);
        t.swap(1, 2);
        assert_eq!(t.here(), [2, 4, 3, 1]);
        t.swap(1, 99);
        t.join(1, Some(3), false);
        assert_eq!(t.here(), [2, 4, 1, 3]);
        t.join(9, None, true);
        t.leave(2);
        assert_eq!(t.here(), [4, 1, 3, 9]);
    }
    #[test]
    fn halves_remember_who_came_beside_whom() {
        let mut t = Table::new([1]);
        t.look(&[2, 1], |_| true);
        // The first one is in front again when the third comes.
        t.look(&[3, 1, 2], |_| true);
        let at = |t: &Table| {
            let needs = vec![ANY; t.here().len()];
            t.here().into_iter().zip(t.places(Plan::Halves, BIG, &Ground { area: HD, gap: 0.into(), least: [1, 1], needs: &needs })).collect::<Vec<_>>()
        };
        assert_eq!(at(&t), [(1, [0, 0, 960, 540]), (3, [0, 540, 960, 540]), (2, [960, 0, 960, 1080])]);
        t.look(&[1, 2], |_| true);
        assert_eq!(at(&t), [(1, [0, 0, 960, 1080]), (2, [960, 0, 960, 1080])], "3 is minimised");
        t.look(&[3, 1, 2], |_| true);
        let g = Ground { area: HD, gap: 0.into(), least: [1, 1], needs: &[ANY; 3] };
        t.pull(3, [0, 540, 960, 540], [0, 700, 1200, 380], &g);
        assert_eq!(at(&t), [(1, [0, 0, 1200, 700]), (3, [0, 700, 1200, 380]), (2, [1200, 0, 720, 1080])]);
        t.grow(2, 0.125, &g);
        assert_eq!(at(&t)[2].1, [960, 0, 960, 1080]);
        // It takes the place of another one, and what they shared stays as it was.
        t.swap(1, 2);
        assert_eq!(at(&t)[0], (2, [0, 0, 960, 700]));
        // Another way to share, and back: nobody has forgotten anything.
        assert_eq!(t.places(Plan::Columns, BIG, &g).len(), 3);
        t.look(&[], |_| false);
        assert_eq!(t, Table::default());
    }
}
