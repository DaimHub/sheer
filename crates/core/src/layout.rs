//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::{rect, Between, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// One island of a row takes a different width and the others make room for it. `row` is how they stood before, `items` how
/// wide they are now. `hold` says which point of the one that grows stays where it was: 0 is the left edge, 1 the right one.
/// When one side has too little room for all, the whole row moves over. Only when the screen has none, the outermost are left
/// out. `from` and `to`: the part of the screen they may use.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], items: &[Item<K>], who: K, hold: f32, (from, to): (f32, f32), gap: f32) -> Vec<Placed<K>> {
    let place = |v: &[Item<K>]| v.iter().position(|i| i.kind == who);
    let long = |v: &[Item<K>]| v.iter().map(|i| i.w + gap).sum::<f32>();
    let mut v = items.to_vec();
    let Some(mut at) = place(&v) else { return row.to_vec() };
    while v.len() > 1 && long(&v) - gap > to - from {
        let first = at > v.len() - 1 - at;
        v.remove(if first { 0 } else { v.len() - 1 });
        at -= usize::from(first);
    }
    let w = v[at].w;
    let x = row.iter().find(|p| p.kind == who).map_or((from + to - w) / 2.0, |old| old.x + (old.w - w) * hold);
    let (left, right) = (from + long(&v[..at]), to - w - long(&v[at + 1..]));
    let mut x = x.round().min(right).max(left) - long(&v[..at]);
    let mut out = Vec::with_capacity(v.len());
    for i in &v {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.between(a, b).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.between(0, mw), t.between(0, mh), r.between(0, mw), b.between(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    /// The same row after `who` has become `w` wide, on a screen `width` wide.
    fn grown(items: &[Item<char>], who: char, w: f32, hold: f32, width: f32) -> Vec<Placed<char>> {
        let now: Vec<_> = items.iter().map(|i| if i.kind == who { it(who, w) } else { *i }).collect();
        grow(&row(items, width, 8.0), &now, who, hold, (8.0, width - 8.0), 8.0)
    }
    fn names(p: &[Placed<char>]) -> String {
        p.iter().map(|p| p.kind).collect()
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let items = [it('s', 200.0), it('p', 200.0), it('a', 300.0)];
        let r = row(&items, 1200.0, 8.0);
        let p = grown(&items, 'p', 400.0, 0.5, 1200.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grown(&items, 's', 300.0, 1.0, 1200.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn the_whole_row_moves_before_anybody_is_left_out() {
        let items = [it('p', 200.0), it('a', 500.0), it('m', 40.0), it('t', 90.0), it('d', 170.0), it('s', 260.0)];
        for width in [2200.0, 2130.0] {
            let r = row(&items, width, 8.0);
            for (i, hold) in [(2, 0.0), (3, 0.0), (4, 0.0), (0, 0.5), (0, 1.0), (5, 0.0)] {
                let p = grown(&items, items[i].kind, 800.0, hold, width);
                assert!(even(&p) && names(&p) == "pamtds", "{p:?}");
                assert!(p[0].x >= 8.0 && p[5].x + p[5].w <= width - 8.0, "{p:?}");
                assert!(p[i].x <= r[i].x && p[i].x + 800.0 >= r[i].x + r[i].w, "what was pressed is still below it: {p:?}");
            }
        }
        // It moves no further than it has to.
        let p = grown(&items, 't', 800.0, 0.0, 2200.0);
        assert_eq!(p[5].x + p[5].w, 2192.0);
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let items = [it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)];
        let p = grown(&items, 'a', 400.0, 0.0, 1000.0);
        assert_eq!(p.last(), Some(&Placed { kind: 'a', x: 592.0, w: 400.0 }));
        assert!(even(&p) && p[0].x >= 8.0);
        assert_eq!(names(&p), "wspa", "there is just enough room for all");
        let p = grown(&items, 'a', 500.0, 0.0, 1000.0);
        assert_eq!(names(&p), "spa", "the outermost gives way");
        let p = grown(&items, 's', 900.0, 1.0, 1000.0);
        assert_eq!(p, [Placed { kind: 's', x: 8.0, w: 900.0 }]);
        // Whoever was not there before opens in the middle.
        let p = grow(&row(&items[..2], 1000.0, 8.0), &items[..3], 'p', 0.0, (8.0, 992.0), 8.0);
        assert_eq!((names(&p).as_str(), p[2].x), ("wsp", 400.0));
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
