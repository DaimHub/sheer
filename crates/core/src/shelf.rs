//! Things that were put away, to be taken again instead of made again. There is only so much room: what has not been used for
//! longest goes first.
use std::cell::RefCell;

pub struct Shelf<K, V> {
    room: u64,
    /// The one that was put there last is at the end.
    all: RefCell<Vec<(K, V, u64)>>,
}

impl<K: PartialEq, V> Shelf<K, V> {
    pub fn new(room: u64) -> Self {
        Shelf { room, all: RefCell::default() }
    }
    /// What finds no place is given back to be let go, and so is one of the same name.
    pub fn put(&self, k: K, v: V, size: u64) -> Vec<V> {
        let mut all = self.all.borrow_mut();
        let mut out: Vec<V> = all.extract_if(.., |x| x.0 == k).map(|x| x.1).collect();
        if size > self.room {
            out.push(v);
            return out;
        }
        all.push((k, v, size));
        let mut used: u64 = all.iter().map(|x| x.2).sum();
        while used > self.room {
            let x = all.remove(0);
            used -= x.2;
            out.push(x.1);
        }
        out
    }
    pub fn take(&self, k: &K) -> Option<V> {
        let mut all = self.all.borrow_mut();
        all.iter().position(|x| x.0 == *k).map(|i| all.remove(i).1)
    }
    pub fn has(&self, k: &K) -> bool {
        self.all.borrow().iter().any(|x| x.0 == *k)
    }
    pub fn clear(&self) {
        self.all.take();
    }
    /// How much of the room is taken.
    pub fn used(&self) -> u64 {
        self.all.borrow().iter().map(|x| x.2).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_goes_first() {
        let s = Shelf::new(10);
        assert!(s.put("a", 1, 4).is_empty() && s.put("b", 2, 4).is_empty());
        // Used again: it is the newest now.
        assert_eq!(s.take(&"a"), Some(1));
        assert!(s.take(&"a").is_none() && s.put("a", 1, 4).is_empty());
        assert_eq!(s.put("c", 3, 4), [2]);
        assert!(s.has(&"a") && !s.has(&"b") && s.has(&"c"));
        // The same thing again, and something that does not fit at all.
        assert_eq!((s.put("c", 5, 6), s.used()), (vec![3], 10));
        assert_eq!((s.put("d", 6, 11), s.used()), (vec![6], 10));
        s.clear();
        assert_eq!(s.used(), 0);
    }
    #[test]
    fn nothing_gets_lost_and_there_is_always_room() {
        let (s, mut n, mut there) = (Shelf::new(100), 0x2545_F491_4F6C_DD1Du64, std::collections::BTreeSet::new());
        for i in 0..20_000u32 {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            let k = n % 30;
            if n >> 40 & 1 == 0 {
                there.insert(i);
                for v in s.put(k, i, n >> 20 & 63) {
                    assert!(there.remove(&v));
                }
            } else if let Some(v) = s.take(&k) {
                assert!(there.remove(&v));
            }
            assert!(s.used() <= 100 && s.all.borrow().len() == there.len());
        }
    }
}
