//! Which part of a picture has to be painted again: two lists of what is on it are compared, the one of the picture that is
//! there and the one of the picture that is wanted.
use std::collections::HashMap;

/// Whole pixels, from the upper left corner to the one below right, which is not part of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Px {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl Px {
    pub const fn new(l: i32, t: i32, r: i32, b: i32) -> Px {
        Px { l, t, r, b }
    }
    pub fn none(&self) -> bool {
        self.r <= self.l || self.b <= self.t
    }
    pub fn area(&self) -> i64 {
        if self.none() {
            0
        } else {
            (self.r - self.l) as i64 * (self.b - self.t) as i64
        }
    }
    /// What the two share.
    pub fn both(&self, o: &Px) -> Px {
        Px { l: self.l.max(o.l), t: self.t.max(o.t), r: self.r.min(o.r), b: self.b.min(o.b) }
    }
    pub fn meets(&self, o: &Px) -> bool {
        !self.both(o).none()
    }
    /// The smallest one around the two.
    pub fn around(&self, o: &Px) -> Px {
        if self.none() {
            *o
        } else if o.none() {
            *self
        } else {
            Px { l: self.l.min(o.l), t: self.t.min(o.t), r: self.r.max(o.r), b: self.b.max(o.b) }
        }
    }
    pub fn offset(&self, x: i32, y: i32) -> Px {
        Px { l: self.l + x, t: self.t + y, r: self.r + x, b: self.b + y }
    }
}

/// One thing on a picture: a number that no other thing has, and where all of it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub sum: u64,
    pub at: Px,
}

/// More pieces than this are not worth the bother of beginning anew for each.
pub const MOST: usize = 4;

/// What is there now and was not before, when a picture gets another size.
pub fn bare(was: (i32, i32), now: (i32, i32)) -> [Px; 2] {
    [Px::new(was.0, 0, now.0, now.1), Px::new(0, was.1, was.0.min(now.0), now.1)]
}

/// Where the pictures differ, or nothing is painted yet. Things lie on top of one another in the order of the list, so what is
/// in both only stays when it also keeps its place in it.
pub fn damage(old: &[Mark], new: &[Mark], bare: &[Px]) -> Vec<Px> {
    // Mostly nothing or little has changed, and all of that in one place.
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[head..], &new[head..]);
    let tail = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[..old.len() - tail], &new[..new.len() - tail]);
    if old.is_empty() && new.is_empty() {
        return gather(bare.iter().copied());
    }
    // The nth of its kind belongs to the nth of its kind.
    let mut places: HashMap<Mark, Vec<usize>> = HashMap::new();
    for (i, m) in old.iter().enumerate().rev() {
        places.entry(*m).or_default().push(i);
    }
    let pairs: Vec<(usize, usize)> = new.iter().enumerate().filter_map(|(i, m)| Some((places.get_mut(m)?.pop()?, i))).collect();
    let (mut stays, mut keeps) = (vec![false; old.len()], vec![false; new.len()]);
    for i in rising(&pairs.iter().map(|p| p.0).collect::<Vec<_>>()) {
        stays[pairs[i].0] = true;
        keeps[pairs[i].1] = true;
    }
    let gone = old.iter().zip(&stays).filter(|x| !x.1).map(|x| x.0.at);
    let come = new.iter().zip(&keeps).filter(|x| !x.1).map(|x| x.0.at);
    gather(gone.chain(come).chain(bare.iter().copied()))
}
impl std::hash::Hash for Mark {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.sum.hash(h);
    }
}

/// Which of the numbers form the longest row that only rises.
fn rising(v: &[usize]) -> Vec<usize> {
    // For each length the row that ends with the smallest number, and what was before each.
    let (mut ends, mut before): (Vec<usize>, Vec<Option<usize>>) = (vec![], vec![None; v.len()]);
    for i in 0..v.len() {
        let at = ends.partition_point(|e| v[*e] < v[i]);
        before[i] = at.checked_sub(1).map(|a| ends[a]);
        if at == ends.len() {
            ends.push(i);
        } else {
            ends[at] = i;
        }
    }
    let mut out: Vec<usize> = std::iter::successors(ends.last().copied(), |i| before[*i]).collect();
    out.reverse();
    out
}

/// A few areas that cover all of these.
fn gather(all: impl Iterator<Item = Px>) -> Vec<Px> {
    let mut out: Vec<Px> = vec![];
    for mut p in all.filter(|p| !p.none()) {
        // One that grew may now reach another.
        while let Some(i) = out.iter().position(|o| o.around(&p).area() <= (o.area() + p.area()) * 5 / 4) {
            p = p.around(&out.swap_remove(i));
        }
        out.push(p);
        if out.len() > MOST {
            let waste = |a: &Px, b: &Px| a.around(b).area() - a.area() - b.area();
            let (i, j) = (0..out.len()).flat_map(|i| (i + 1..out.len()).map(move |j| (i, j))).min_by_key(|(i, j)| waste(&out[*i], &out[*j])).unwrap();
            let b = out.swap_remove(j);
            out[i] = out[i].around(&b);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small picture of coloured boxes, painted as a list says.
    fn paint(list: &[Mark], on: &mut [u64], only: &Px) {
        for m in list {
            let a = m.at.both(only);
            for y in a.t..a.b {
                for x in a.l..a.r {
                    // Half of what is below shines through, so the order counts.
                    let p = &mut on[(y * 40 + x) as usize];
                    *p = p.wrapping_mul(31).wrapping_add(m.sum);
                }
            }
        }
    }
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }
    fn some(d: &mut Dice) -> Mark {
        let (l, t) = (d.roll(38) as i32, d.roll(28) as i32);
        // Few kinds, so that the same thing is there more than once.
        Mark { sum: 1 + d.roll(9) as u64, at: Px::new(l, t, (l + 1 + d.roll(12) as i32).min(40), (t + 1 + d.roll(9) as i32).min(30)) }
    }

    #[test]
    fn what_is_painted_again_is_enough() {
        let (all, mut d, mut saved) = (Px::new(0, 0, 40, 30), Dice(0x9E37_79B9_7F4A_7C15), 0);
        for run in 0..3000 {
            let old: Vec<Mark> = (0..d.roll(14)).map(|_| some(&mut d)).collect();
            let mut new = old.clone();
            for _ in 0..d.roll(4) {
                let n = new.len();
                match d.roll(5) {
                    0 if n > 0 => drop(new.remove(d.roll(n))),
                    1 => new.insert(d.roll(n + 1), some(&mut d)),
                    2 if n > 0 => new[d.roll(n)] = some(&mut d),
                    3 if n > 1 => new.swap(d.roll(n), d.roll(n)),
                    4 if n > 0 => {
                        let m = new[d.roll(n)];
                        new.insert(d.roll(n + 1), m);
                    }
                    _ => {}
                }
            }
            let (mut there, mut wanted) = (vec![0; 1200], vec![0; 1200]);
            paint(&old, &mut there, &all);
            paint(&new, &mut wanted, &all);
            let again = damage(&old, &new, &[]);
            assert!(again.len() <= MOST, "run {run}");
            assert!(old != new || again.is_empty(), "run {run}");
            for a in &again {
                for y in a.t..a.b {
                    there[(y * 40 + a.l) as usize..(y * 40 + a.r) as usize].fill(0);
                }
                paint(&new, &mut there, a);
            }
            assert!(there == wanted, "run {run}: {old:?} to {new:?} with {again:?}");
            saved += 1200 - again.iter().map(Px::area).sum::<i64>().min(1200);
        }
        assert!(saved > 3000 * 600, "only {saved} pixels were left alone");
    }
    #[test]
    fn another_size_paints_only_what_is_new() {
        let (mut d, mut saved) = (Dice(0xA076_1D64_78BD_642F), 0);
        let size = |d: &mut Dice| (10 + d.roll(31) as i32, 8 + d.roll(23) as i32);
        for run in 0..3000 {
            // A surface keeps what was on it, also where nobody has seen it for a while.
            let (mut there, mut was, mut old) = (vec![99; 1200], (0, 0), vec![]);
            for step in 0..4 {
                let now = size(&mut d);
                let mut new: Vec<Mark> = if step == 0 { (0..d.roll(10)).map(|_| some(&mut d)).collect() } else { old.clone() };
                if d.roll(2) == 0 {
                    new.push(some(&mut d));
                }
                let all = Px::new(0, 0, now.0, now.1);
                let clip = |v: &[Mark], to: (i32, i32)| v.iter().map(|m| Mark { at: m.at.both(&Px::new(0, 0, to.0, to.1)), ..*m }).filter(|m| !m.at.none()).collect::<Vec<_>>();
                let again = damage(&clip(&old, was), &clip(&new, now), &bare(was, now));
                for a in again.iter().map(|a| a.both(&all)).filter(|a| !a.none()) {
                    for y in a.t..a.b {
                        there[(y * 40 + a.l) as usize..(y * 40 + a.r) as usize].fill(0);
                    }
                    paint(&new, &mut there, &a);
                    saved -= a.area();
                }
                saved += all.area();
                let mut wanted = vec![0; 1200];
                paint(&new, &mut wanted, &all);
                for y in 0..now.1 {
                    let row = (y * 40) as usize..(y * 40 + now.0) as usize;
                    assert!(there[row.clone()] == wanted[row], "run {run}, step {step}, line {y}: {was:?} to {now:?} with {again:?}");
                }
                (was, old) = (now, new);
            }
        }
        assert!(saved > 3000 * 300, "only {saved} pixels were left alone");
    }
    #[test]
    fn a_change_in_one_place_stays_there() {
        let m = |sum, x: i32| Mark { sum, at: Px::new(x, 0, x + 10, 10) };
        let old = [m(1, 0), m(2, 100), m(3, 200), m(4, 300)];
        assert_eq!(damage(&old, &old, &[]), []);
        assert_eq!(damage(&old, &[m(1, 0), m(9, 100), m(3, 200), m(4, 300)], &[]), [Px::new(100, 0, 110, 10)]);
        assert_eq!(damage(&old, &old[..3], &[]), [Px::new(300, 0, 310, 10)]);
        assert_eq!(damage(&[], &old, &[]).iter().map(Px::area).sum::<i64>(), 400);
        // The lowest comes to the top: only that one moves.
        assert_eq!(damage(&old, &[m(2, 100), m(3, 200), m(4, 300), m(1, 0)], &[]), [Px::new(0, 0, 10, 10)]);
    }
    #[test]
    fn many_changes_are_painted_in_few_areas() {
        let all: Vec<Mark> = (0..200).map(|i| Mark { sum: i, at: Px::new(i as i32 % 20 * 50, i as i32 / 20 * 50, i as i32 % 20 * 50 + 30, i as i32 / 20 * 50 + 30) }).collect();
        let a = damage(&[], &all, &[]);
        assert!(!a.is_empty() && a.len() <= MOST);
        assert!(all.iter().all(|m| a.iter().any(|p| p.around(&m.at) == *p)));
    }
}
