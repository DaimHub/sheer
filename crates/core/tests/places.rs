//! Places for windows on screens of any size, with any number of windows: made up at random, and checked for what has to be
//! true of all of them.
use smooth_core::aim::{aim, into, Goal, Hand, How};
use smooth_core::desk::{carry, place, stand_in, Screen, Seat};
use smooth_core::tiles::{beside, big_now, places, pulled, settle, Gap, Ground, Place, Plan, Table, Way, BIG_MAX, BIG_MIN};

struct Dice(u64);
impl Dice {
    fn roll(&mut self, from: i32, to: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        from + (self.0 % (to - from + 1).max(1) as u64) as i32
    }
    fn of<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.roll(0, v.len() as i32 - 1) as usize]
    }
    /// A screen as people have them, or next to nothing.
    fn screen(&mut self) -> Place {
        let (w, h) = self.of(&[(3840, 2160), (2560, 720), (1920, 1080), (1080, 1920), (1280, 360), (800, 600), (300, 200), (1, 1)]);
        [self.roll(-4000, 4000), self.roll(-2500, 2500), w, h]
    }
}
fn inside(p: &Place, of: &Place) -> bool {
    p[0] >= of[0] && p[1] >= of[1] && p[0] + p[2] <= of[0] + of[2] && p[1] + p[3] <= of[1] + of[3]
}
fn apart(a: &Place, b: &Place) -> bool {
    a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1]
}

#[test]
fn every_window_gets_a_place() {
    let mut d = Dice(0xD1CE);
    let mut whole = 0;
    for _ in 0..40_000 {
        let (area, plan, n) = (d.screen(), d.of(&Plan::ALL), d.roll(0, 9) as usize);
        let gap = Gap { between: d.roll(0, 24), edge: d.roll(0, 24) };
        let least = [240, 160];
        // Some cannot be made small.
        let needs: Vec<[i32; 2]> = (0..n).map(|_| if d.roll(0, 3) == 0 { [d.roll(0, 1200), d.roll(0, 900)] } else { [0, 0] }).collect();
        let big = d.of(&[BIG_MIN, 0.5, 0.63, BIG_MAX]);
        let v = places(plan, area, gap, big, least, &needs);
        let about = || format!("{plan:?} {area:?} {gap:?} big {big} needs {needs:?}: {v:?}");
        assert_eq!(v.len(), n, "{}", about());
        assert!(v.iter().all(|p| p[2] > 0 && p[3] > 0), "{}", about());
        // With enough room for all of them nobody lies on anybody, and nothing is outside.
        if needs.iter().all(|n| *n == [0, 0]) && area[2] >= 1000 && area[3] >= 700 && n <= 3 {
            assert!(v.iter().all(|p| inside(p, &area)), "{}", about());
            assert!((0..n).all(|i| (0..i).all(|j| apart(&v[i], &v[j]))), "{}", about());
            whole += 1;
        }
        // Everybody is somewhere, and nobody twice.
        let now: Vec<Place> = (0..d.roll(0, 9)).map(|_| [d.roll(-4000, 6000), d.roll(-3000, 4000), d.roll(0, 3000), d.roll(0, 2000)]).collect();
        let mut who = settle(&now, &v);
        assert_eq!(who.len(), now.len().min(n));
        who.sort();
        who.dedup();
        assert_eq!(who.len(), now.len().min(n), "{}", about());
        for i in 0..n + 1 {
            for way in [Way::Left, Way::Up, Way::Right, Way::Down] {
                assert!(beside(&v, i, way).is_none_or(|j| j < n && j != i), "{}", about());
            }
            let is = [d.roll(-4000, 6000), d.roll(-3000, 4000), d.roll(0, 3000), d.roll(0, 2000)];
            assert!(pulled(plan, area, gap, &v, i, is).is_none_or(|b| (BIG_MIN..=BIG_MAX).contains(&b)), "{}", about());
        }
        assert!(big_now(plan, area, gap, &v).is_none_or(|b| (BIG_MIN..=BIG_MAX).contains(&b)), "{}", about());
    }
    assert!(whole > 1000, "{whole}");
}

#[test]
fn a_table_never_loses_or_doubles_anybody() {
    let mut d = Dice(0x7AB1E);
    for run in 0..1500 {
        let mut all: Vec<isize> = (1..=d.roll(0, 5) as isize).collect();
        let (mut t, mut next, area) = (Table::new(all.clone()), 100, d.screen());
        for step in 0..40 {
            let (a, b) = (d.roll(0, 6) as usize, d.roll(0, 6) as usize);
            let (a, b) = (all.get(a).copied().unwrap_or(999), all.get(b).copied().unwrap_or(998));
            match d.roll(0, 6) {
                0 => {
                    next += 1;
                    all.push(next);
                }
                1 => all.retain(|h| *h != a),
                2 => t.swap(a, b),
                3 => {
                    t.leave(a);
                    all.retain(|h| *h != a);
                }
                4 => {
                    next += 1;
                    all.push(next);
                    t.join(next, Some(b), d.roll(0, 1) == 0);
                }
                _ => {}
            }
            t.look(&all, |h| all.contains(&h));
            let needs = vec![[0, 0]; all.len()];
            let g = Ground { area, gap: Gap { between: 8, edge: 13 }, least: [240, 160], needs: &needs };
            if d.roll(0, 2) == 0 {
                t.grow(a, d.of(&[-0.3, 0.05, 2.0]), &g);
            }
            if d.roll(0, 2) == 0 {
                t.pull(a, area, [area[0], area[1], d.roll(0, area[2]), d.roll(0, area[3])], &g);
            }
            let (mut here, mut wanted) = (t.here(), all.clone());
            here.sort();
            wanted.sort();
            assert_eq!(here, wanted, "run {run}, step {step}");
            for plan in Plan::ALL {
                let v = t.places(plan, 0.5, &g);
                assert!(v.len() == all.len() && v.iter().all(|p| p[2] > 0 && p[3] > 0), "run {run}, step {step}: {plan:?} {v:?}");
            }
        }
    }
}

/// Windows on a screen, after some have come beside others and some have changed places, and what they need.
struct Shared {
    plan: Plan,
    big: f32,
    area: Place,
    gap: Gap,
    least: [i32; 2],
    needs: Vec<(isize, [i32; 2])>,
    table: Table,
}
impl Shared {
    /// With room for everybody, unless some are `greedy`.
    fn new(d: &mut Dice, n: isize, greedy: bool) -> Shared {
        let [w, h] = d.of(&[[3840, 2088], [2560, 720], [1920, 1040], [1080, 1880], [3440, 1400], [720, 2560]]);
        let mut table = Table::new([]);
        for h in 1..=n {
            table.join(h, Some(d.roll(1, 6) as isize), d.roll(0, 1) == 0);
            if d.roll(0, 2) == 0 {
                table.swap(d.roll(1, 6) as isize, h);
            }
        }
        let needs = (1..=9).map(|h| (h, if greedy && d.roll(0, 2) == 0 { [d.roll(0, 1200), d.roll(0, 900)] } else { [0; 2] })).collect();
        let least = if greedy { [320, 200] } else { [40, 40] };
        let gap = Gap { between: d.roll(0, 24), edge: d.roll(0, 24) };
        Shared { plan: d.of(&Plan::ALL), big: d.of(&[0.35, 0.5, 0.65]), area: [d.roll(-4000, 4000), d.roll(-2500, 2500), w, h], gap, least, needs, table }
    }
    fn lay(&self, t: &Table) -> Vec<Place> {
        let needs: Vec<[i32; 2]> = t.here().iter().map(|h| self.needs[*h as usize - 1].1).collect();
        t.places(self.plan, self.big, &Ground { area: self.area, gap: self.gap, least: self.least, needs: &needs })
    }
    fn at(&self, t: &Table, h: isize) -> Place {
        t.here().iter().zip(self.lay(t)).find(|x| *x.0 == h).unwrap().1
    }
    fn point(&self, d: &mut Dice) -> [i32; 2] {
        [0, 1].map(|i| self.area[i] + d.roll(0, self.area[i + 2] - 1))
    }
    fn goal(&self, h: isize, at: [i32; 2], from: Option<[i32; 2]>, slack: i32) -> Option<Goal> {
        let by = from.map_or([0; 2], |f| [at[0] - f[0], at[1] - f[1]]);
        aim(&self.table, &Hand { win: h, at, by, slack }, self.plan, |t| self.lay(t))
    }
    fn after(&self, h: isize, g: &Goal) -> Table {
        let mut t = self.table.clone();
        t.come(h, g.whose, g.how);
        t
    }
}
fn off(p: Place, at: [i32; 2]) -> i32 {
    let q = into(p, at);
    (q[0] - at[0]).abs().max((q[1] - at[1]).abs())
}

#[test]
fn a_window_goes_where_it_is_let_go_of() {
    let mut d = Dice(0xD209);
    let (mut own, mut swaps, mut shares, mut new) = (0, 0, 0, 0);
    for run in 0..30_000 {
        let n = d.roll(1, 6) as isize;
        let s = Shared::new(&mut d, n, false);
        // One of them, or one from another screen.
        let h = d.of(&[1, 2, 3, 4, 5, 6, 9]).min(if n < 4 { 9 } else { n });
        let h = if h > n { 9 } else { h };
        let at = s.point(&mut d);
        let about = || format!("run {run}: {h} of {n} at {at:?}, {:?} on {:?}, {:?}: {:?}", s.plan, s.area, s.gap, s.table.here().iter().zip(s.lay(&s.table)).collect::<Vec<_>>());
        let is = (h != 9).then(|| s.at(&s.table, h));
        let Some(g) = s.goal(h, at, None, 0) else {
            // It stays, but only if nobody else is nearer.
            let is = is.unwrap();
            assert!(s.lay(&s.table).iter().all(|p| off(*p, at) >= off(is, at)), "{}", about());
            own += 1;
            continue;
        };
        let t = s.after(h, &g);
        assert_eq!(s.at(&t, h), g.place, "what is shown is what it gets, {}", about());
        // Whoever looks for a gap between two finds one of them.
        assert!(off(g.place, at) <= s.gap.between.max(s.gap.edge), "it ends up at {:?}, {}", g.place, about());
        let (mut was, mut are) = (s.table.here(), t.here());
        was.extend((h == 9).then_some(9));
        was.sort();
        are.sort();
        assert_eq!(was, are, "{}", about());
        match (is, g.how) {
            (Some(is), how) => {
                assert_ne!(is, g.place, "{}", about());
                if how == How::Swap {
                    // Nobody else moves.
                    let whose = g.whose.unwrap();
                    assert_eq!((g.place, s.at(&t, whose)), (s.at(&s.table, whose), is), "{}", about());
                    assert!(s.table.here().iter().all(|o| [h, whose].contains(o) || s.at(&t, *o) == s.at(&s.table, *o)), "{}", about());
                    swaps += 1;
                } else {
                    assert_eq!(s.plan, Plan::Halves);
                    shares += 1;
                }
            }
            (None, _) => new += 1,
        }
    }
    assert!([own, swaps, shares, new].iter().all(|n| *n > 1000), "{own} {swaps} {shares} {new}");
}

#[test]
fn a_window_goes_the_way_it_is_pushed() {
    let mut d = Dice(0x9054);
    let (mut there, mut nobody) = (0, 0);
    for run in 0..30_000 {
        let n = d.roll(2, 6) as isize;
        let s = Shared::new(&mut d, n, false);
        let h = d.roll(1, n as i32) as isize;
        let is = s.at(&s.table, h);
        // By any point of it, and straight in one direction, as far as its own edge.
        let from = [0, 1].map(|i| is[i] + d.roll(0, is[i + 2] - 1));
        let (axis, on) = (d.roll(0, 1) as usize, d.roll(0, 1) == 1);
        let room = if on { is[axis] + is[axis + 2] - 1 - from[axis] } else { from[axis] - is[axis] };
        let by = d.roll(0, room);
        let mut at = from;
        at[axis] += if on { by } else { -by };
        let about = || format!("run {run}: {h} from {from:?} to {at:?}, {:?} on {:?}: {:?}", s.plan, s.area, s.table.here().iter().zip(s.lay(&s.table)).collect::<Vec<_>>());
        let g = s.goal(h, at, Some(from), d.of(&[0, 60]));
        let beyond = |p: &Place| if on { p[axis] >= is[axis] + is[axis + 2] } else { p[axis] + p[axis + 2] <= is[axis] };
        let faces = |p: &Place| p[1 - axis] < is[1 - axis] + is[3 - axis] && is[1 - axis] < p[1 - axis] + p[3 - axis];
        let next: Vec<Place> = s.lay(&s.table).into_iter().filter(|p| beyond(p) && faces(p)).collect();
        if by as f32 >= 0.2 * is[axis + 2] as f32 && !next.is_empty() {
            let g = g.unwrap_or_else(|| panic!("{}", about()));
            assert!(next.contains(&g.place) && next.iter().all(|p| off(*p, at) >= off(g.place, at)), "{:?}, {}", g.place, about());
            there += 1;
        } else {
            assert_eq!(g, None, "{}", about());
            nobody += 1;
        }
    }
    assert!(there > 5000 && nobody > 5000, "{there} {nobody}");
}

#[test]
fn right_is_right_and_left_is_left() {
    let mut d = Dice(0x4E47);
    for run in 0..20_000 {
        // Two windows, on any screen: whatever half it is let go of in, that is the one it gets.
        let s = Shared::new(&mut d, 2, false);
        let (one, two) = (s.at(&s.table, 1), s.at(&s.table, 2));
        let along = usize::from(one[0] == two[0]);
        let first = one[along] < two[along];
        let at = s.point(&mut d);
        let edge = if first { one[along] + one[along + 2] } else { two[along] + two[along + 2] };
        let hers = (at[along] < edge) == first;
        if (at[along] - edge).abs() <= s.gap.between {
            continue;
        }
        let g = s.goal(1, at, None, 0);
        assert_eq!(g.map(|g| g.place), if hers { None } else { Some(two) }, "run {run}: at {at:?} on {:?}, {:?}: {one:?} {two:?}", s.area, s.plan);
        // And one from another screen, beside the only one that is there.
        let mut alone = Shared::new(&mut d, 1, false);
        alone.big = 0.5;
        let at = alone.point(&mut d);
        let g = alone.goal(9, at, None, 0).unwrap();
        let other = alone.at(&alone.after(9, &g), 1);
        let off_middle = |p: Place, i: usize| (2 * (at[i] - p[i]) - p[i + 2]).abs();
        let along = usize::from(other[0] == g.place[0]);
        assert!(off_middle(g.place, along) <= off_middle(other, along) + 2, "run {run}: at {at:?} on {:?}, {:?}: {:?} beside {other:?}", alone.area, alone.plan, g.place);
    }
}

#[test]
fn it_goes_somewhere_whatever_they_need() {
    let mut d = Dice(0xB16);
    for run in 0..30_000 {
        let n = d.roll(0, 8) as isize;
        let mut s = Shared::new(&mut d, n, true);
        if d.roll(0, 3) == 0 {
            // Next to no room, or none.
            (s.area[2], s.area[3]) = (d.roll(1, 700), d.roll(1, 500));
        }
        let h = if d.roll(0, 2) == 0 || n == 0 { 9 } else { d.roll(1, n as i32) as isize };
        let at = [d.roll(-9000, 9000), d.roll(-6000, 6000)];
        let from = (d.roll(0, 1) == 0).then(|| [d.roll(-9000, 9000), d.roll(-6000, 6000)]);
        let goal = s.goal(h, at, from, d.roll(0, 100));
        assert!(goal.is_some() || h != 9, "run {run}: nothing for a new one");
        let Some(g) = goal else { continue };
        let t = s.after(h, &g);
        assert_eq!(s.at(&t, h), g.place, "run {run}");
        let (mut was, mut are) = (s.table.here(), t.here());
        was.extend((h == 9).then_some(9));
        was.sort();
        are.sort();
        assert_eq!(was, are, "run {run}");
    }
}

#[test]
fn windows_find_their_place_on_other_screens() {
    let mut d = Dice(0x5EA7);
    for _ in 0..40_000 {
        let mut screens = |n: i32| -> Vec<Screen> { (0..n).map(|i| Screen { key: d.of(&["", "a", "b"]).into(), area: d.screen(), primary: i == 0 }).collect() };
        let (was, are) = (screens(2), screens(3));
        let old = was[d.roll(0, 1) as usize].area;
        let seat = Seat { screen: d.roll(0, 3) as usize, place: [old[0] + d.roll(-200, 3000), old[1] + d.roll(-200, 2000), d.roll(0, 4000), d.roll(0, 2500)], ..Default::default() };
        let got = place(&seat, &was, &are);
        assert_eq!(got.is_some(), seat.screen < was.len());
        let Some((i, p)) = got else { continue };
        let (from, to) = (was[seat.screen].area, are[i].area);
        assert!(i == stand_in(&was[seat.screen], &are) && p == carry(seat.place, from, to));
        if from[2..] != to[2..] {
            assert!(inside(&p, &to), "{:?} from {from:?} to {to:?} is {p:?}", seat.place);
        }
        // Back again on a screen of the same size it has not moved.
        assert_eq!(carry(carry(seat.place, from, [7, 9, from[2], from[3]]), [7, 9, from[2], from[3]], from), seat.place);
    }
}
