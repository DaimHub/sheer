//! Places for windows on screens of any size, with any number of windows: made up at random, and checked for what has to be
//! true of all of them.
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
