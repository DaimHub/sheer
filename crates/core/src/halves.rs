//! Windows that halve each other's place: a new one takes half of the place of another, along its longer side, and when one
//! leaves, the other half gets everything back.
use crate::tiles::{split, Place};

/// The least and the most one of two gets.
const LEAST: f32 = 0.1;

/// What has to be known to give everybody a place: the space between two, how small a place may be, and who is here, with
/// what they need.
pub struct Room<'a> {
    pub gap: i32,
    pub least: [i32; 2],
    pub here: &'a [(isize, [i32; 2])],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Tree {
    #[default]
    Nobody,
    One(isize),
    /// Two that share a place, and how much of it the first one has.
    Two(f32, Box<[Tree; 2]>),
}
/// A place, and how wide and high it would be if nobody had pulled at an edge. That decides which way it is cut, or else a
/// window would jump from the side to the top while its edge is being pulled.
#[derive(Clone, Copy)]
struct Spot {
    is: Place,
    shape: [i32; 2],
}
impl From<Place> for Spot {
    fn from(is: Place) -> Spot {
        Spot { is, shape: [is[2], is[3]] }
    }
}
/// How a place is shared right now.
enum Cut {
    /// Only this one of the two is here.
    Only(usize),
    /// There is no room for both, so they lie on each other.
    Heap,
    /// Beside each other (0) or on top of each other (1), and the two parts.
    Apart(usize, [Spot; 2]),
}

impl Tree {
    /// Each beside the one before it.
    pub fn chain(order: impl IntoIterator<Item = isize>) -> Tree {
        let mut t = Tree::Nobody;
        let mut last = None;
        for h in order {
            t.halve(h, last, true);
            last = Some(h);
        }
        t
    }
    fn has(&self, h: isize) -> bool {
        match self {
            Tree::Nobody => false,
            Tree::One(x) => *x == h,
            Tree::Two(_, two) => two.iter().any(|t| t.has(h)),
        }
    }
    /// The one that came last, as far as one can tell.
    fn last(&self) -> Option<isize> {
        match self {
            Tree::Nobody => None,
            Tree::One(h) => Some(*h),
            Tree::Two(_, two) => two[1].last().or_else(|| two[0].last()),
        }
    }
    /// It gets half of the place of `other`, or of the last one: the half that comes `after`, or the one before.
    pub fn halve(&mut self, h: isize, other: Option<isize>, after: bool) {
        self.leave(h);
        let Some(other) = other.filter(|o| self.has(*o)).or_else(|| self.last()) else {
            *self = Tree::One(h);
            return;
        };
        self.at(other, &mut |t| {
            let (old, new) = (std::mem::take(t), Tree::One(h));
            *t = Tree::Two(0.5, Box::new(if after { [old, new] } else { [new, old] }));
        });
    }
    /// Do something with the place of this one.
    fn at(&mut self, h: isize, f: &mut dyn FnMut(&mut Tree)) {
        match self {
            Tree::One(x) if *x == h => f(self),
            Tree::Two(_, two) => {
                if let Some(t) = two.iter_mut().find(|t| t.has(h)) {
                    t.at(h, f);
                }
            }
            _ => {}
        }
    }
    /// It goes, and who shared a place with it has that alone now.
    pub fn leave(&mut self, h: isize) {
        self.at(h, &mut |t| *t = Tree::Nobody);
        self.close_up();
    }
    /// Only these stay.
    pub fn keep(&mut self, stays: &dyn Fn(isize) -> bool) {
        match self {
            Tree::One(h) if !stays(*h) => *self = Tree::Nobody,
            Tree::Two(_, two) => {
                two.iter_mut().for_each(|t| t.keep(stays));
                self.close_up();
            }
            _ => {}
        }
    }
    fn close_up(&mut self) {
        if let Tree::Two(_, two) = self {
            two.iter_mut().for_each(Tree::close_up);
            if let Some(i) = two.iter().position(|t| *t == Tree::Nobody) {
                *self = std::mem::take(&mut two[1 - i]);
            }
        }
    }
    pub fn swap(&mut self, a: isize, b: isize) {
        match self {
            Tree::One(h) if *h == a => *h = b,
            Tree::One(h) if *h == b => *h = a,
            Tree::Two(_, two) => two.iter_mut().for_each(|t| t.swap(a, b)),
            _ => {}
        }
    }

    /// The most anybody in here needs. Nothing when nobody is here.
    fn needs(&self, r: &Room) -> Option<[i32; 2]> {
        match self {
            Tree::Nobody => None,
            Tree::One(h) => r.here.iter().find(|x| x.0 == *h).map(|x| [x.1[0].max(r.least[0]), x.1[1].max(r.least[1])]),
            Tree::Two(_, two) => match [two[0].needs(r), two[1].needs(r)] {
                [Some(a), Some(b)] => Some([a[0].max(b[0]), a[1].max(b[1])]),
                [a, b] => a.or(b),
            },
        }
    }
    fn cut(part: f32, two: &[Tree; 2], at: Spot, r: &Room) -> Cut {
        let (a, b) = match [two[0].needs(r), two[1].needs(r)] {
            [Some(a), Some(b)] => (a, b),
            [None, _] => return Cut::Only(1),
            [_, None] => return Cut::Only(0),
        };
        let (place, long) = (at.is, usize::from(at.shape[1] > at.shape[0]));
        let Some(axis) = [long, 1 - long].into_iter().find(|i| place[i + 2] - r.gap >= 2 * r.least[*i]) else { return Cut::Heap };
        let v = split(place[axis], place[axis + 2], r.gap, r.least[axis], &[(part, a[axis]), (1.0 - part, b[axis])]);
        Cut::Apart(
            axis,
            [v[0], v[1]].map(|(from, len)| {
                let mut half = at;
                (half.is[axis], half.is[axis + 2]) = (from, len);
                half.shape[axis] = (at.shape[axis] - r.gap) / 2;
                half
            }),
        )
    }
    /// Who is here, and where.
    pub fn places(&self, place: Place, r: &Room) -> Vec<(isize, Place)> {
        self.lay(place.into(), r)
    }
    fn lay(&self, at: Spot, r: &Room) -> Vec<(isize, Place)> {
        match self {
            Tree::Nobody => vec![],
            Tree::One(h) => r.here.iter().any(|x| x.0 == *h).then_some((*h, at.is)).into_iter().collect(),
            Tree::Two(part, two) => {
                let at = match Tree::cut(*part, two, at, r) {
                    Cut::Only(_) | Cut::Heap => [at; 2],
                    Cut::Apart(_, two) => two,
                };
                two.iter().zip(at).flat_map(|(t, p)| t.lay(p, r)).collect()
            }
        }
    }
    /// Somebody has pulled at the edges of `h`: where the left, upper, right and lower one is now, if it has moved. Every
    /// edge lies between two that share a place, or at the side of the screen. `true` when this one is in here.
    pub fn pull(&mut self, h: isize, mut edges: [Option<i32>; 4], place: Place, r: &Room) -> bool {
        self.pulled(h, &mut edges, place.into(), r)
    }
    fn pulled(&mut self, h: isize, edges: &mut [Option<i32>; 4], place: Spot, r: &Room) -> bool {
        let (part, two) = match self {
            Tree::Nobody => return false,
            Tree::One(x) => return *x == h,
            Tree::Two(part, two) => (part, two),
        };
        match Tree::cut(*part, two, place, r) {
            Cut::Only(i) => two[i].pulled(h, edges, place, r),
            Cut::Heap => two.iter_mut().any(|t| t.pulled(h, edges, place, r)),
            Cut::Apart(axis, at) => {
                let Some(i) = (0..2).find(|i| two[*i].pulled(h, edges, at[*i], r)) else { return false };
                if let Some(edge) = edges[if i == 0 { axis + 2 } else { axis }].take() {
                    let first = edge - place.is[axis] - if i == 0 { 0 } else { r.gap };
                    *part = share(first, place.is[axis + 2], r.gap);
                }
                true
            }
        }
    }
    /// It gets more of what it shares with the one beside it, or less: how much, as a part of that. `None` when it is not
    /// in here, and `false` when it has the place for itself.
    pub fn grow(&mut self, h: isize, by: f32, place: Place, r: &Room) -> Option<bool> {
        self.grown(h, by, place.into(), r)
    }
    fn grown(&mut self, h: isize, by: f32, place: Spot, r: &Room) -> Option<bool> {
        let (part, two) = match self {
            Tree::Nobody => return None,
            Tree::One(x) => return (*x == h).then_some(false),
            Tree::Two(part, two) => (part, two),
        };
        match Tree::cut(*part, two, place, r) {
            Cut::Only(i) => two[i].grown(h, by, place, r),
            Cut::Heap => two.iter_mut().find_map(|t| t.grown(h, by, place, r)),
            Cut::Apart(axis, at) => {
                let (i, done) = (0..2).find_map(|i| Some((i, two[i].grown(h, by, at[i], r)?)))?;
                if !done {
                    // Beginning with what can be seen.
                    let now = share(at[0].is[axis + 2], place.is[axis + 2], r.gap);
                    *part = (now + if i == 0 { by } else { -by }).clamp(LEAST, 1.0 - LEAST);
                }
                Some(true)
            }
        }
    }
}
fn share(first: i32, all: i32, gap: i32) -> f32 {
    (first as f32 / (all - gap).max(1) as f32).clamp(LEAST, 1.0 - LEAST)
}

#[cfg(test)]
mod tests {
    use super::*;
    const HD: Place = [0, 0, 1920, 1080];
    const NONE: [i32; 2] = [0, 0];

    fn at(t: &Tree, here: &[isize]) -> Vec<(isize, Place)> {
        let here: Vec<_> = here.iter().map(|h| (*h, NONE)).collect();
        t.places(HD, &Room { gap: 0, least: [100, 100], here: &here })
    }

    #[test]
    fn a_new_one_takes_half_of_the_one_it_comes_beside() {
        let mut t = Tree::default();
        t.halve(1, None, true);
        assert_eq!(at(&t, &[1]), [(1, HD)]);
        t.halve(2, Some(1), true);
        assert_eq!(at(&t, &[1, 2]), [(1, [0, 0, 960, 1080]), (2, [960, 0, 960, 1080])]);
        // Beside the first one, and that is higher than wide now.
        t.halve(3, Some(1), true);
        assert_eq!(at(&t, &[1, 2, 3]), [(1, [0, 0, 960, 540]), (3, [0, 540, 960, 540]), (2, [960, 0, 960, 1080])]);
        t.halve(4, Some(2), false);
        assert_eq!(at(&t, &[1, 2, 3, 4])[2..], [(4, [960, 0, 960, 540]), (2, [960, 540, 960, 540])]);
        // Somebody nobody knows: beside the last one.
        t.halve(5, Some(99), true);
        assert_eq!(at(&t, &[1, 2, 3, 4, 5])[3..], [(2, [960, 540, 480, 540]), (5, [1440, 540, 480, 540])]);
        // The other half gets everything back.
        t.leave(5);
        t.leave(4);
        t.leave(1);
        assert_eq!(at(&t, &[2, 3]), [(3, [0, 0, 960, 1080]), (2, [960, 0, 960, 1080])]);
        t.leave(2);
        t.leave(3);
        assert_eq!(t, Tree::Nobody);
        assert_eq!(Tree::chain([7]), Tree::One(7));
    }
    #[test]
    fn who_is_away_for_a_while_keeps_the_place() {
        let mut t = Tree::chain([1, 2, 3]);
        assert_eq!(at(&t, &[1, 3]), [(1, [0, 0, 960, 1080]), (3, [960, 0, 960, 1080])]);
        assert_eq!(at(&t, &[3]), [(3, HD)]);
        assert!(at(&t, &[]).is_empty());
        assert_eq!(at(&t, &[1, 2, 3])[1], (2, [960, 0, 960, 540]));
        t.swap(1, 3);
        assert_eq!(at(&t, &[1, 2, 3])[0], (3, [0, 0, 960, 1080]));
        t.keep(&|h| h != 2);
        assert_eq!(t, Tree::chain([3, 1]));
        // Going to another place it does not leave a hole.
        t.halve(3, Some(1), true);
        assert_eq!(t, Tree::chain([1, 3]));
    }
    #[test]
    fn everything_is_used_and_nothing_lies_on_anything() {
        // Many ways to come and go, always the same ones.
        let mut seed = 7u32;
        let mut any = |n: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) as usize % n
        };
        for place in [HD, [-1080, 40, 1080, 1920], [0, 2160, 2560, 720]] {
            let (mut t, mut here, mut next) = (Tree::default(), vec![], 0);
            for _ in 0..300 {
                if here.len() < 3 || here.len() < 12 && any(2) == 0 {
                    next += 1;
                    let beside = (!here.is_empty()).then(|| here[any(here.len())]);
                    t.halve(next, beside, any(2) == 0);
                    here.push(next);
                } else {
                    t.leave(here.remove(any(here.len())));
                }
                let needs: Vec<_> = here.iter().map(|h| (*h, NONE)).collect();
                let r = Room { gap: 6, least: [1, 1], here: &needs };
                t.grow(here[any(here.len())], 0.1, place, &r);
                let v = t.places(place, &r);
                assert_eq!(v.len(), here.len());
                let used: i64 = v.iter().map(|(_, p)| (p[2] + 6) as i64 * (p[3] + 6) as i64).sum();
                assert_eq!(used, (place[2] + 6) as i64 * (place[3] + 6) as i64);
                for (i, (_, a)) in v.iter().enumerate() {
                    let apart = |b: &Place| [0, 1].iter().any(|k| a[*k] + a[k + 2] + 6 <= b[*k] || b[*k] + b[k + 2] + 6 <= a[*k]);
                    assert!(v[i + 1..].iter().all(|(_, b)| apart(b)), "{v:?}");
                }
            }
        }
    }
    #[test]
    fn little_room_and_big_needs() {
        let t = Tree::chain([1, 2, 3, 4, 5, 6]);
        let here: Vec<_> = (1..7).map(|h| (h, NONE)).collect();
        let v = t.places([0, 0, 1000, 600], &Room { gap: 0, least: [320, 200], here: &here });
        assert_eq!(v[..3], [(1, [0, 0, 500, 600]), (2, [500, 0, 500, 300]), (3, [500, 300, 500, 300])]);
        assert!(v[3..].iter().all(|x| x.1 == v[2].1), "the others lie there too: {v:?}");
        // One that needs more gets it from its neighbour.
        let v = Tree::chain([1, 2]).places(HD, &Room { gap: 0, least: [100, 100], here: &[(1, NONE), (2, [1200, 0])] });
        assert_eq!(v, [(1, [0, 0, 720, 1080]), (2, [720, 0, 1200, 1080])]);
        assert_eq!(t.places([0, 0, 100, 100], &Room { gap: 0, least: [320, 200], here: &here }).len(), 6, "no room at all");
    }
    #[test]
    fn an_edge_belongs_to_two() {
        let here = [(1, NONE), (2, NONE), (3, NONE)];
        let r = Room { gap: 10, least: [100, 100], here: &here };
        let mut t = Tree::chain([1, 2, 3]);
        let was = t.places(HD, &r);
        assert_eq!(was[1].1, [965, 0, 955, 535]);
        // The left edge of the second one is the line beside the first; the lower one is that above the third.
        assert!(t.pull(2, [Some(1210), None, None, Some(300)], HD, &r));
        assert_eq!(t.places(HD, &r), [(1, [0, 0, 1200, 1080]), (2, [1210, 0, 710, 300]), (3, [1210, 310, 710, 770])]);
        // The same line from the other side, and an edge at the side of the screen, where there is nobody.
        assert!(t.pull(1, [Some(50), None, Some(955), None], HD, &r));
        assert_eq!(t.places(HD, &r)[0].1, [0, 0, 955, 1080]);
        assert!(!t.pull(9, [Some(0); 4], HD, &r));
        // With the keys: the line to whom it shares the place with, whichever side it is on.
        let mut t = Tree::chain([1, 2, 3]);
        assert_eq!((t.grow(3, 0.1, HD, &r), t.grow(1, -0.1, HD, &r), t.grow(9, 0.1, HD, &r)), (Some(true), Some(true), None));
        let v = t.places(HD, &r);
        assert_eq!((v[0].1[2], v[2].1[3]), (764, 642));
        assert_eq!(Tree::One(1).grow(1, 0.1, HD, &r), Some(false));
        for _ in 0..20 {
            t.grow(3, 0.1, HD, &r);
        }
        assert_eq!(t.places(HD, &r)[1].1[3], 107, "a tenth stays");
    }
}
