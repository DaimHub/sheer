//! Where a window goes that the user lets go of among others that share a screen: to the place nearest to it, whatever the
//! screen looks like and wherever it comes from.
//!
//! What counts is where it would really lie then. Once a window has left its place the others move up, so what is under the
//! pointer now need not be what is there afterwards. So everything it could do is tried out before one of them is chosen.
use crate::tiles::{facing, Place, Plan, Table, Way};

/// What becomes of the window whose place it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// They change places.
    Swap,
    /// That one makes room: it comes before it, or after it.
    Before,
    After,
}
/// Where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    /// The one that is there now, and what becomes of that.
    pub whose: Option<isize>,
    pub how: How,
    /// What it will have there.
    pub place: Place,
}
/// A window in the hand of the user.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub win: isize,
    /// Where the pointer is.
    pub at: [i32; 2],
    /// How far it has been carried from its place, to the right and down.
    pub by: [i32; 2],
    /// So far beside its own place it is not over another one yet. A title bar lies right below the window above it.
    pub slack: i32,
}

/// Carried this far, as a part of its own size, a window goes to its neighbour there, even with the pointer still over its
/// own place: by its left end nobody drags a window all the way across itself.
const PUSHED: f32 = 0.2;
/// So near to one end of another window it shares the place with that one. In between they change places.
const END: f32 = 0.3;
/// Sharing leaves something for both: no more than this much of the place.
const PART: f32 = 0.75;

/// How far a point is from a place, squared. Nothing if it is inside.
fn far(p: Place, at: [i32; 2]) -> i64 {
    let off = |i: usize| (p[i] - at[i]).max(at[i] - (p[i] + p[i + 2] - 1)).max(0) as i64;
    off(0) * off(0) + off(1) * off(1)
}
/// How far it is from the middle, squared. Twice as far, to be exact.
fn off_the_middle(p: Place, at: [i32; 2]) -> i64 {
    let off = |i: usize| (2 * (at[i] - p[i]) - p[i + 2]) as i64;
    off(0) * off(0) + off(1) * off(1)
}
/// The point in a place that is nearest to this one.
pub fn into(p: Place, at: [i32; 2]) -> [i32; 2] {
    [0, 1].map(|i| at[i].min(p[i] + p[i + 2] - 1).max(p[i]))
}
/// Is this only a part of the place, and the pointer over it, near that end of the place?
fn shares(place: Place, part: Place, at: [i32; 2]) -> bool {
    let of = |i: usize| part[i + 2] as f32 / place[i + 2].max(1) as f32;
    let axis = usize::from(of(1) < of(0));
    let along = (at[axis] - place[axis]) as f32 / place[axis + 2].max(1) as f32;
    let within = [0, 1].iter().all(|i| part[*i] >= place[*i] && part[*i] + part[i + 2] <= place[*i] + place[i + 2]);
    within && of(axis) <= PART && far(part, at) == 0 && !(END..=1.0 - END).contains(&along)
}
/// The ways it was pushed, the clearest first.
fn pushed(own: Place, by: [i32; 2]) -> impl Iterator<Item = Way> {
    let part = |i: usize| by[i] as f32 / own[i + 2].max(1) as f32;
    let (x, y) = (part(0), part(1));
    let mut ways = [(x, if x < 0.0 { Way::Left } else { Way::Right }), (y, if y < 0.0 { Way::Up } else { Way::Down })];
    ways.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    ways.into_iter().filter(|w| w.0.abs() >= PUSHED).map(|w| w.1)
}

/// Where the window goes if it is let go of now. `None` when it stays where it is. `lay` gives everybody at a table their
/// place.
pub fn aim(table: &Table, hand: &Hand, plan: Plan, lay: impl Fn(&Table) -> Vec<Place>) -> Option<Goal> {
    let (h, at) = (hand.win, hand.at);
    let sits: Vec<(isize, Place)> = table.here().into_iter().zip(lay(table)).collect();
    // As if it had been let go of already, and whether somebody else lies in the same place then.
    let tried = |whose: Option<isize>, how: How| {
        let mut t = table.clone();
        t.come(h, whose, how);
        let (here, v) = (t.here(), lay(&t));
        let i = here.iter().position(|x| *x == h)?;
        let place = *v.get(i)?;
        Some((Goal { whose, how, place }, v.iter().filter(|p| **p == place).count() > 1))
    };
    let goal = |whose, how| tried(Some(whose), how).map(|t| t.0);
    let Some(own) = sits.iter().find(|s| s.0 == h).map(|s| s.1) else {
        // It is new here, so everybody makes room. Below another window it is only where there is none.
        let all = sits.iter().flat_map(|s| [How::Before, How::After].map(|how| (Some(s.0), how))).filter_map(|(whose, how)| tried(whose, how));
        return all.min_by_key(|(g, below)| (*below, far(g.place, at), off_the_middle(g.place, at))).or_else(|| tried(None, How::After)).map(|t| t.0);
    };
    let others = || sits.iter().filter(|s| s.1 != own);
    let near = |s: &&(isize, Place)| far(s.1, at);
    let (whose, place) = *others().min_by_key(near)?;
    let here = far(own, at);
    if here <= (hand.slack as i64).pow(2) || here <= far(place, at) {
        // Still over its own place. It goes the way it was pushed, if somebody is there.
        let there = |way| others().filter(|s| facing(own, s.1, way).is_some()).min_by_key(near);
        return goal(pushed(own, hand.by).find_map(there)?.0, How::Swap);
    }
    let at = into(place, at);
    let ends = [How::Before, How::After].into_iter().filter(|_| plan == Plan::Halves).filter_map(|how| goal(whose, how));
    ends.filter(|g| shares(place, g.place, at)).min_by_key(|g| off_the_middle(g.place, at)).or_else(|| goal(whose, How::Swap))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::{Gap, Ground};
    /// The left half, the upper right quarter, and two that share the one below that.
    const HD: Place = [0, 0, 1920, 1080];

    fn lay(plan: Plan, area: Place) -> impl Fn(&Table) -> Vec<Place> {
        move |t| {
            let needs = vec![[0, 0]; t.here().len()];
            t.places(plan, 0.5, &Ground { area, gap: Gap { between: 0, edge: 0 }, least: [100, 100], needs: &needs })
        }
    }
    /// Take this window by a point of it, and let go of it there. The windows from then on, with their places.
    fn drop(t: &mut Table, plan: Plan, area: Place, h: isize, from: [i32; 2], at: [i32; 2]) -> Option<How> {
        let by = [at[0] - from[0], at[1] - from[1]];
        let goal = aim(t, &Hand { win: h, at, by, slack: 40 }, plan, lay(plan, area))?;
        t.come(h, goal.whose, goal.how);
        assert_eq!(place(t, plan, area, h), goal.place, "what was shown is what it gets");
        Some(goal.how)
    }
    fn place(t: &Table, plan: Plan, area: Place, h: isize) -> Place {
        t.here().iter().zip(lay(plan, area)(t)).find(|x| *x.0 == h).unwrap().1
    }
    fn halves(t: &mut Table, h: isize, from: [i32; 2], at: [i32; 2]) -> Option<How> {
        drop(t, Plan::Halves, HD, h, from, at)
    }

    #[test]
    fn to_the_right_means_to_the_right() {
        let right = [960, 0, 960, 1080];
        // By the middle of its title bar, a little further each time.
        for x in [680, 800, 940, 961, 1010, 1100, 1440, 1900, 1919, 2500] {
            for y in [-5, 0, 10, 500, 1079, 1300] {
                let mut t = Table::new([1, 2]);
                assert_eq!(halves(&mut t, 1, [480, 10], [x, y]), Some(How::Swap), "{x} {y}");
                assert_eq!(place(&t, Plan::Halves, HD, 1), right, "{x} {y}");
                // And back again to the left, from the other side.
                assert_eq!(halves(&mut t, 1, [1440, 10], [1920 - x, y]), Some(How::Swap), "{x} {y}");
                assert_eq!(t.here(), [1, 2]);
            }
        }
        // Hardly moved it stays, also when its title bar was taken at the very end.
        for (from, at) in [([480, 10], [600, 30]), ([480, 10], [330, 200]), ([940, 10], [990, 10]), ([480, 10], [480, 10])] {
            assert_eq!(halves(&mut Table::new([1, 2]), 1, from, at), None, "{from:?} {at:?}");
        }
        // To the left of the one on the left there is nobody, and none above or below it.
        for at in [[-3, 10], [100, 10], [480, 1079], [480, -9]] {
            assert_eq!(halves(&mut Table::new([1, 2]), 1, [480, 10], at), None, "{at:?}");
        }
        assert_eq!(halves(&mut Table::new([1]), 1, [480, 10], [1900, 900]), None, "alone it has everything");
    }
    #[test]
    fn three_windows_and_every_direction() {
        // The left half, and two above each other beside it.
        let (left, above, below) = ([0, 0, 960, 1080], [960, 0, 960, 540], [960, 540, 960, 540]);
        let new = || Table::new([1, 2, 3]);
        for (h, from, at, to) in [
            (1, [480, 10], [1000, 100], above),
            (1, [480, 10], [1900, 500], above),
            (1, [480, 10], [1440, 580], below),
            (1, [480, 10], [1919, 1079], below),
            // Only pushed: what counts is how high it is.
            (1, [100, 10], [700, 300], above),
            (1, [100, 10], [700, 700], below),
            (2, [1440, 10], [480, 540], left),
            // The title bar of the lower one lies right below the upper one.
            (3, [1440, 550], [1440, 480], above),
            (3, [1440, 550], [1440, 300], above),
            (2, [1440, 10], [1440, 130], below),
            (2, [1440, 10], [1440, 900], below),
        ] {
            let mut t = new();
            assert_eq!(halves(&mut t, h, from, at), Some(How::Swap), "{h} at {at:?}");
            assert_eq!(place(&t, Plan::Halves, HD, h), to, "{h} at {at:?}");
        }
        // Near one end of another one they share its place. Who was left behind gets what is free.
        for (at, to, other) in [([480, 100], [0, 0, 960, 540], [0, 540, 960, 540]), ([5, 1000], [0, 540, 960, 540], [0, 0, 960, 540])] {
            let mut t = new();
            assert_ne!(halves(&mut t, 3, [1440, 550], at), Some(How::Swap));
            assert_eq!([3, 1, 2].map(|h| place(&t, Plan::Halves, HD, h)), [to, other, [960, 0, 960, 1080]], "{at:?}");
        }
        for (h, from, at) in [(3, [1440, 550], [1300, 520]), (3, [1440, 550], [1440, 515]), (2, [1440, 10], [1440, 100])] {
            assert_eq!(halves(&mut new(), h, from, at), None, "{h} at {at:?}: hardly moved");
        }
    }
    #[test]
    fn nobody_goes_where_nobody_dropped_it() {
        // The left half, the upper right quarter, and two beside each other below that.
        let new = || Table::new([1, 2, 3, 4]);
        let at = |t: &Table, h| place(t, Plan::Halves, HD, h);
        assert_eq!([1, 2, 3, 4].map(|h| at(&new(), h)), [[0, 0, 960, 1080], [960, 0, 960, 540], [960, 540, 480, 540], [1440, 540, 480, 540]]);
        // If the first one shared the place of the second, both would end up on the left: everybody moves up when it goes.
        for (p, to) in [([1000, 200], [960, 0, 960, 540]), ([1900, 200], [960, 0, 960, 540]), ([1200, 560], [960, 540, 480, 540]), ([1800, 1070], [1440, 540, 480, 540])] {
            let mut t = new();
            assert_eq!(halves(&mut t, 1, [480, 10], p), Some(How::Swap), "{p:?}");
            assert_eq!(at(&t, 1), to, "{p:?}");
        }
        // The upper one has two ends beside each other, and there is room for one more.
        for (p, to) in [([1000, 200], [960, 0, 480, 540]), ([1900, 200], [1440, 0, 480, 540])] {
            let mut t = new();
            halves(&mut t, 4, [1700, 550], p);
            assert_eq!((at(&t, 4), at(&t, 3)), (to, [960, 540, 960, 540]), "{p:?}");
        }
    }
    #[test]
    fn from_another_screen() {
        let new = |plan, area, all: &[isize], at| {
            let mut t = Table::new(all.iter().copied());
            drop(&mut t, plan, area, 9, [0, 0], at);
            place(&t, plan, area, 9)
        };
        // The half that the pointer is over.
        assert_eq!(new(Plan::Halves, HD, &[], [300, 300]), HD);
        assert_eq!(new(Plan::Halves, HD, &[1], [900, 300]), [0, 0, 960, 1080]);
        assert_eq!(new(Plan::Halves, HD, &[1], [1000, 300]), [960, 0, 960, 1080]);
        assert_eq!(new(Plan::Halves, HD, &[1, 2], [1000, 300]), [960, 0, 960, 540]);
        assert_eq!(new(Plan::Halves, HD, &[1, 2], [100, 700]), [0, 540, 960, 540]);
        assert_eq!(new(Plan::Halves, HD, &[1, 2], [2100, 2000]), [960, 540, 960, 540], "beyond the edge");
        // The others move up for it.
        let low = [640, 2160, 2560, 720];
        for (n, x, i) in [(1, 700, 0), (1, 1800, 0), (1, 2000, 1), (1, 3190, 1), (2, 700, 0), (2, 1900, 1), (2, 3000, 2), (3, 2000, 2), (3, 3199, 3)] {
            let w = 2560 / (n as i32 + 1);
            let p = new(Plan::Columns, low, &(1..=n).collect::<Vec<_>>(), [x, 2400]);
            assert!((p[0] - 640 - i * w).abs() <= 1 && (p[2] - w).abs() <= 1, "{n} there, at {x}: {p:?}");
        }
        assert_eq!(new(Plan::Main, HD, &[1, 2], [400, 800]), [0, 0, 960, 1080], "the big one");
        assert_eq!(new(Plan::Main, HD, &[1, 2], [1400, 800]), [960, 540, 960, 540]);
        assert_eq!(new(Plan::Middle, HD, &[1, 2], [100, 800]), [0, 0, 480, 1080]);
        assert_eq!(new(Plan::Grid, HD, &[1, 2, 3], [100, 800]), [0, 540, 960, 540]);
        // Halves of this one would be too small for anybody. Rather a little further away than below another window.
        let mut t = Table::new([1, 2]);
        t.grow(2, -0.4, &Ground { area: HD, gap: Gap { between: 0, edge: 0 }, least: [100, 100], needs: &[[0, 0]; 2] });
        let narrow = |t: &Table| t.places(Plan::Halves, 0.5, &Ground { area: HD, gap: Gap { between: 0, edge: 0 }, least: [150, 600], needs: &vec![[0, 0]; t.here().len()] });
        assert_eq!(narrow(&t), [[0, 0, 1728, 1080], [1728, 0, 192, 1080]]);
        let g = aim(&t, &Hand { win: 9, at: [1900, 500], by: [0, 0], slack: 0 }, Plan::Halves, narrow).unwrap();
        assert_eq!((g.whose, g.place), (Some(1), [864, 0, 864, 1080]));
    }
    #[test]
    fn those_in_a_row_change_places() {
        for (plan, area) in [(Plan::Columns, [0, 0, 1500, 400]), (Plan::Columns, [0, 0, 400, 1500])] {
            let long = usize::from(area[3] > area[2]);
            let p = |along| if long == 0 { [along, 200] } else { [200, along] };
            for (at, order) in [(620, [2, 1, 3]), (999, [2, 1, 3]), (1001, [3, 2, 1]), (1600, [3, 2, 1]), (360, [2, 1, 3])] {
                let mut t = Table::new([1, 2, 3]);
                assert_eq!(drop(&mut t, plan, area, 1, p(250), p(at)), Some(How::Swap));
                assert_eq!(t.here(), order, "{at}");
            }
        }
        let mut t = Table::new([1, 2, 3]);
        drop(&mut t, Plan::Main, HD, 3, [1440, 550], [300, 100]);
        assert_eq!(t.here(), [3, 2, 1], "it is the big one now");
    }
    #[test]
    fn on_a_heap() {
        // So many that the last three lie on each other.
        let few = |t: &Table| t.places(Plan::Columns, 0.5, &Ground { area: HD, gap: Gap { between: 0, edge: 0 }, least: [600, 100], needs: &vec![[0, 0]; t.here().len()] });
        let t = Table::new([1, 2, 3, 4, 5]);
        assert_eq!(few(&t)[2..], [[1280, 0, 640, 1080]; 3]);
        let to = |h, from: i32, x: i32| aim(&t, &Hand { win: h, at: [x, 500], by: [x - from, 0], slack: 40 }, Plan::Columns, few).map(|g| (g.whose, g.place[0]));
        assert_eq!(to(4, 1600, 1700), None, "it is there already");
        assert_eq!(to(4, 1600, 1400), Some((Some(2), 640)), "not one of those in its own place");
        assert_eq!(to(1, 300, 1900), Some((Some(3), 1280)));
    }
}
