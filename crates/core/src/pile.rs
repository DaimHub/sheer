//! Windows that are to lie on each other as they did before. Each of them is moved by its own program, whenever that gets round to it,
//! and some cannot be moved at all.

/// Do they lie like that, front to back? `all` is every window there is, front to back as well. Those that are not there do not matter.
fn lies(order: &[isize], all: &[isize]) -> bool {
    order.iter().filter_map(|h| all.iter().position(|a| a == h)).is_sorted()
}
/// Tell each of them to go right behind the one before it, unless they all lie as they should already, which is what this says. The first
/// stays where it is. `tell` gets who it is and behind whom, and says `false` if that one cannot be told, like a program that runs as
/// administrator. It stays where it is then, and nobody goes along with it.
pub fn stack(order: &[isize], all: &[isize], mut tell: impl FnMut(isize, isize) -> bool) -> bool {
    if lies(order, all) {
        return true;
    }
    let mut told: Vec<isize> = vec![];
    for h in order {
        if told.last().is_none_or(|before| tell(*h, *before)) {
            told.push(*h);
        }
    }
    lies(&told, all)
}
/// So often they have to be told at most, as they get in each other's way: one is behind another that goes somewhere else after that. But whoever
/// has got behind the right one, and that one before it, stays there. So each time at least one more of them is where it belongs for good.
/// A few times more than that do no harm, as a program may be busy.
pub fn times(order: &[isize]) -> u32 {
    order.len().max(4) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dice() -> impl FnMut(usize) -> usize {
        let mut seed = 17u64;
        move |n| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        }
    }
    fn mix(v: &mut [isize], below: &mut impl FnMut(usize) -> usize) {
        (1..v.len()).for_each(|i| v.swap(i, below(i + 1)));
    }
    /// Any number of windows, however they lie and whichever program is first each time, with others in between that nobody asks for and some
    /// that do not do what they are told.
    #[test]
    fn everybody_gets_to_their_place() {
        let (mut below, mut most) = (dice(), 0);
        for round in 0..30_000 {
            let n = 1 + below(16) as isize;
            let mut all: Vec<isize> = (1..=n + below(5) as isize).collect();
            let mut order: Vec<isize> = (1..=n).collect();
            mix(&mut all, &mut below);
            mix(&mut order, &mut below);
            let firm: Vec<isize> = (1..=n).filter(|_| round % 2 == 1 && below(6) == 0).collect();
            // The worst there is: whoever is told last is the first to go.
            let (was, backwards) = (all.clone(), below(3) == 0);
            let mut told = 0;
            loop {
                let mut goes = vec![];
                let done = stack(&order, &all, |h, before| {
                    let can = !firm.contains(&h);
                    goes.extend(can.then_some((h, before)));
                    can
                });
                if done {
                    break;
                }
                told += 1;
                assert!(told < times(&order), "{round}: {was:?} should be {order:?} without {firm:?}, and is {all:?} after {told} times");
                while !goes.is_empty() {
                    let (h, before) = goes.remove(if backwards { goes.len() - 1 } else { below(goes.len()) });
                    all.retain(|a| *a != h);
                    let i = all.iter().position(|a| *a == before).unwrap();
                    all.insert(i + 1, h);
                }
            }
            most = most.max(told);
            let first = order[0];
            let can: Vec<isize> = order.iter().copied().filter(|h| *h == first || !firm.contains(h)).collect();
            assert!(lies(&can, &all), "{round}: {can:?} in {all:?}");
            // Whoever was not told lies as before.
            let rest = |v: &[isize]| v.iter().copied().filter(|h| !can.contains(h) || *h == first).collect::<Vec<_>>();
            assert_eq!(rest(&all), rest(&was), "{round}");
        }
        assert!(most > 10, "that was too easy: {most}");
    }
}
