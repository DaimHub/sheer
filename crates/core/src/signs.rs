//! The signs on the status bar: which there are, where they stand, and where one that is dragged belongs.
use crate::config::{Island, Isles};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sign {
    /// The mark of the program, with the menu of the bar.
    Mark,
    /// The app in front.
    App,
    /// What its window says about itself.
    Title,
    /// The song that plays.
    Music,
    Cpu,
    Memory,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Mail,
    Phone,
    Discord,
    Tray,
    /// Notifications, or the way to Home.
    Home,
    Weather,
    /// The network, the volume and the battery.
    Quick,
    Clock,
}
impl Sign {
    pub const ALL: [Sign; 19] = {
        use Sign::*;
        [Mark, App, Title, Music, Cpu, Memory, Disk, Network, Ai, Github, ScreenTime, Mail, Phone, Discord, Tray, Home, Weather, Quick, Clock]
    };
    /// The island that tells the same in more words.
    pub fn island(self) -> Option<Island> {
        Some(match self {
            Sign::Cpu => Island::Cpu,
            Sign::Memory => Island::Memory,
            Sign::Disk => Island::Disk,
            Sign::Network => Island::Network,
            Sign::Ai => Island::Ai,
            Sign::Github => Island::Github,
            Sign::ScreenTime => Island::ScreenTime,
            Sign::Mail => Island::Mail,
            Sign::Phone => Island::Phone,
            Sign::Discord => Island::Discord,
            Sign::Tray => Island::Tray,
            _ => return None,
        })
    }
    /// What is about the same thing. Side by side they share an island.
    pub fn about(self) -> u8 {
        match self {
            Sign::Mark | Sign::App | Sign::Title => 0,
            Sign::Music => 1,
            Sign::Cpu | Sign::Memory | Sign::Disk | Sign::Network => 2,
            Sign::Ai | Sign::Github | Sign::ScreenTime => 3,
            Sign::Mail | Sign::Phone | Sign::Discord => 4,
            Sign::Home | Sign::Weather => 5,
            Sign::Tray | Sign::Quick => 6,
            Sign::Clock => 7,
        }
    }
    /// Whether the one beside it lies on the same island.
    pub fn shares(self, next: Sign, isles: Isles) -> bool {
        match isles {
            Isles::None | Isles::Signs => false,
            Isles::Parts => self.about() == next.about(),
            Isles::Sides => true,
        }
    }
    /// Who stays longest when there is too little room for all.
    fn matters(self) -> u8 {
        match self {
            Sign::Clock => 9,
            Sign::Quick => 8,
            Sign::App => 7,
            Sign::Home => 6,
            Sign::Discord | Sign::Ai => 5,
            Sign::Mail | Sign::Phone => 4,
            Sign::Mark | Sign::Weather => 3,
            Sign::Title => 0,
            _ => 2,
        }
    }
}

/// The three parts of the status bar: at its left end, in the middle of the screen and at its right end.
pub type Sides<T> = [Vec<T>; 3];
pub const LEFT: usize = 0;
pub const MIDDLE: usize = 1;
pub const RIGHT: usize = 2;

/// How wide something would like to be, and how narrow it may get.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub sign: Sign,
    pub w: f32,
    pub least: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    pub sign: Sign,
    pub side: usize,
    pub x: f32,
    pub w: f32,
}

/// Where they stand on a line from `from` to `to`. Titles get shorter first; when that is not enough, what matters least goes.
/// The middle part keeps to the middle of the screen as long as the others leave it room there. `gap`: between two parts.
/// `between`: the same for two signs beside each other.
pub fn stand(mut sides: Sides<Want>, (from, to): (f32, f32), gap: f32, between: impl Fn(Sign, Sign) -> f32) -> Vec<Stands> {
    let apart = |v: &[Want]| v.windows(2).map(|p| between(p[0].sign, p[1].sign)).sum::<f32>();
    let long = |v: &[Want]| v.iter().map(|w| w.w).sum::<f32>() + apart(v);
    let room = (to - from).max(0.0);
    // Between two parts there is a gap.
    let gaps = |s: &Sides<Want>| gap * s.iter().filter(|v| !v.is_empty()).count().saturating_sub(1) as f32;
    let over = |s: &Sides<Want>| s.iter().map(|v| long(v)).sum::<f32>() + gaps(s) - room;
    while over(&sides) > 0.0 && sides.iter().map(|v| v.iter().map(|w| w.least.min(w.w)).sum::<f32>() + apart(v)).sum::<f32>() + gaps(&sides) > room {
        // The last one of those that matter least.
        let Some(least) = sides.iter().flatten().map(|w| w.sign).min_by_key(|s| (s.matters(), std::cmp::Reverse(*s))) else { break };
        sides.iter_mut().for_each(|v| v.retain(|w| w.sign != least));
    }
    let left = over(&sides);
    shrink(sides.iter_mut().flatten(), left);
    if !sides[MIDDLE].is_empty() {
        // What can get shorter beside it does so before it has to leave the middle.
        let free = (room - long(&sides[MIDDLE])) / 2.0 - gap;
        for i in [LEFT, RIGHT] {
            let too_long = long(&sides[i]) - free.max(0.0);
            shrink(sides[i].iter_mut(), too_long);
        }
    }
    let wide = [0, 1, 2].map(|i| long(&sides[i]));
    let after = |i: usize| if sides[i].is_empty() { 0.0 } else { wide[i] + gap };
    let middle = crate::Between::between(from + (room - wide[MIDDLE]) / 2.0, from + after(LEFT), to - after(RIGHT) - wide[MIDDLE]);
    let mut out = vec![];
    for (side, (v, start)) in sides.iter().zip([from, middle, to - wide[RIGHT]]).enumerate() {
        let mut x = start;
        for (i, w) in v.iter().enumerate() {
            x += if i > 0 { between(v[i - 1].sign, w.sign) } else { 0.0 };
            out.push(Stands { sign: w.sign, side, x, w: w.w });
            x += w.w;
        }
    }
    out
}
/// The islands under them, each from its first sign to its last.
pub fn isles(line: &[Stands], isles: Isles) -> Vec<&[Stands]> {
    if isles == Isles::None {
        return vec![];
    }
    line.chunk_by(|a, b| a.side == b.side && a.sign.shares(b.sign, isles)).collect()
}
/// Take so much away in all, first from whoever can spare the most.
fn shrink<'a>(all: impl Iterator<Item = &'a mut Want>, mut by: f32) {
    let mut v: Vec<_> = all.collect();
    v.sort_by(|a, b| (b.w - b.least).total_cmp(&(a.w - a.least)));
    for w in v {
        let less = by.min(w.w - w.least).max(0.0);
        w.w -= less;
        by -= less;
    }
}

/// How much room there is for a number that changes all the time: as much as it lately took at most. So what stands beside it does
/// not twitch with every digit, and nothing is kept free for what is hardly ever said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    like: String,
    left: u8,
}
impl Room {
    /// So many times something shorter is said before it gets less.
    const STAYS: u8 = 30;
    pub fn say(&mut self, now: &str) {
        let like: String = now.chars().map(|c| if c.is_ascii_digit() { '8' } else { c }).collect();
        if self.left == 0 || like.chars().count() >= self.like.chars().count() {
            (self.like, self.left) = (like, Self::STAYS);
        } else {
            self.left -= 1;
        }
    }
    /// Something of that length.
    pub fn like(&self) -> &str {
        &self.like
    }
}

/// Where `who` belongs when it is held at `x`: the place between two others that is nearest. `line`: where the others stand.
pub fn put(sides: &Sides<Sign>, line: &[Stands], who: Sign, x: f32, (from, to): (f32, f32)) -> Sides<Sign> {
    let mut out = sides.clone();
    out.iter_mut().for_each(|v| v.retain(|s| *s != who));
    let mut best: Option<(f32, usize, usize)> = None;
    let mut offer = |at: f32, side: usize, i: usize| {
        if best.is_none_or(|b| (at - x).abs() < b.0) {
            best = Some(((at - x).abs(), side, i));
        }
    };
    for (side, v) in out.iter().enumerate() {
        let place = |s: Sign| v.iter().position(|o| *o == s);
        let here: Vec<_> = line.iter().filter(|l| l.sign != who && l.side == side).filter_map(|l| Some((l, place(l.sign)?))).collect();
        match (here.first(), here.last()) {
            (Some(first), Some(_)) => {
                offer(first.0.x, side, first.1);
                here.iter().for_each(|(l, i)| offer(l.x + l.w, side, i + 1));
            }
            // Nobody is to be seen there.
            _ => offer([from, (from + to) / 2.0, to][side], side, if side == RIGHT { v.len() } else { 0 }),
        }
    }
    if let Some((_, side, i)) = best {
        out[side].insert(i, who);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Numbers that are always the same from one run to the next.
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize % n.max(1)
        }
        /// Some of the signs in any order, on any side.
        fn sides(&mut self) -> Sides<Sign> {
            let mut all = Sign::ALL.to_vec();
            let mut out: Sides<Sign> = Default::default();
            for _ in 0..self.roll(all.len() + 1) {
                let s = all.swap_remove(self.roll(all.len()));
                out[self.roll(3)].push(s);
            }
            out
        }
    }
    fn wants(d: &mut Dice, s: &Sides<Sign>) -> Sides<Want> {
        s.clone().map(|v| {
            v.into_iter()
                .map(|sign| {
                    let w = 20.0 + d.roll(160) as f32;
                    Want { sign, w, least: if matches!(sign, Sign::Title | Sign::Music) { 0.0 } else { w } }
                })
                .collect()
        })
    }

    fn close(_: Sign, _: Sign) -> f32 {
        0.0
    }

    #[test]
    fn what_belongs_together_shares_an_island() {
        use Sign::*;
        let line = |v: &[Sign], isles| {
            let line: Vec<_> = v.iter().enumerate().map(|(i, s)| Stands { sign: *s, side: (*s != App) as usize * 2, x: i as f32 * 50.0, w: 50.0 }).collect();
            super::isles(&line, isles).iter().map(|v| v.iter().map(|l| l.sign).collect::<Vec<_>>()).collect::<Vec<_>>()
        };
        let all = [App, Network, Disk, Cpu, Home, Weather, Quick, Clock];
        assert_eq!(line(&all, Isles::Parts), [vec![App], vec![Network, Disk, Cpu], vec![Home, Weather], vec![Quick], vec![Clock]]);
        assert_eq!(line(&all, Isles::Sides), [vec![App], all[1..].to_vec()]);
        assert_eq!(line(&all, Isles::Signs).len(), 8);
        assert!(line(&all, Isles::None).is_empty());
        // Only as long as they stand side by side.
        assert_eq!(line(&[Cpu, Clock, Disk], Isles::Parts).len(), 3);
    }
    #[test]
    fn there_is_room_for_what_was_lately_said() {
        let mut r = Room::default();
        r.say("7%");
        assert_eq!(r.like(), "8%");
        r.say("12%");
        for _ in 0..Room::STAYS {
            assert_eq!(r.like(), "88%", "one more digit does not go at once");
            r.say("9%");
        }
        r.say("9%");
        assert_eq!(r.like(), "8%", "what is no longer said takes no room");
        // Between two that take turns nothing moves.
        for i in 0..200 {
            r.say(if i % 9 == 0 { "10%" } else { "9%" });
            assert_eq!(r.like(), "88%");
        }
    }

    #[test]
    fn nothing_lies_on_anything_else() {
        let mut d = Dice(7);
        for _ in 0..20_000 {
            let sides = d.sides();
            let w = wants(&mut d, &sides);
            let (from, to) = (d.roll(20) as f32, d.roll(2600) as f32);
            let isles = Isles::ALL[d.roll(Isles::ALL.len())];
            let space = |a: Sign, b: Sign| if isles == Isles::None || a.shares(b, isles) { 0.0 } else { 14.0 };
            let line = stand(w.clone(), (from, to), 14.0, space);
            for p in line.windows(2) {
                let apart = if p[0].side == p[1].side { space(p[0].sign, p[1].sign) } else { 14.0 };
                assert!(p[1].x >= p[0].x + p[0].w + apart - 0.01, "{p:?} on {from}..{to}");
            }
            // Every sign is on one island, and two of those have room between them.
            let on = super::isles(&line, isles);
            assert_eq!(on.concat().len(), if isles == Isles::None { 0 } else { line.len() });
            assert!(on.windows(2).all(|p| p[1][0].x >= p[0].last().map_or(0.0, |l| l.x + l.w) + 13.99), "{on:?}");
            for l in &line {
                assert!(l.w >= 0.0 && l.x >= from - 0.01 && l.x + l.w <= to.max(from) + 0.01, "{l:?} on {from}..{to}");
            }
            // In the order that was asked for, and all of them where there is room for all.
            for (side, v) in sides.iter().enumerate() {
                let there: Vec<_> = line.iter().filter(|l| l.side == side).map(|l| l.sign).collect();
                assert_eq!(there, v.iter().copied().filter(|s| there.contains(s)).collect::<Vec<_>>());
            }
            let all: f32 = w.iter().flatten().map(|w| w.w).sum();
            if all + 14.0 * 18.0 <= to - from {
                assert_eq!(line.len(), w.iter().flatten().count());
            }
        }
    }
    #[test]
    fn the_middle_is_in_the_middle_and_the_time_goes_last() {
        let want = |sign, w, least| Want { sign, w, least };
        let full = || [vec![want(Sign::App, 60.0, 60.0), want(Sign::Title, 900.0, 0.0)], vec![want(Sign::Music, 200.0, 80.0)], vec![want(Sign::Quick, 70.0, 70.0), want(Sign::Clock, 90.0, 90.0)]];
        let line = stand(full(), (0.0, 1200.0), 10.0, close);
        let at = |s| line.iter().find(|l| l.sign == s).copied().unwrap();
        assert_eq!((at(Sign::Music).x, at(Sign::Title).w), (500.0, 430.0), "a long title makes room");
        assert_eq!(at(Sign::Clock).x + at(Sign::Clock).w, 1200.0);
        assert_eq!(stand(full(), (0.0, 100.0), 10.0, close).iter().map(|l| l.sign).collect::<Vec<_>>(), [Sign::Clock]);
        assert!(stand(full(), (0.0, 5.0), 10.0, close).is_empty() && stand(Default::default(), (0.0, 100.0), 10.0, close).is_empty());
    }
    /// Whatever is dragged wherever: nobody is lost or doubled, the others keep their order, and where it was let go it stays.
    #[test]
    fn a_dragged_one_finds_its_place() {
        let mut d = Dice(11);
        for _ in 0..20_000 {
            let sides = d.sides();
            let all: Vec<_> = sides.iter().flatten().copied().collect();
            let Some(who) = all.get(d.roll(all.len())).copied() else { continue };
            let w = wants(&mut d, &sides).map(|v| v.into_iter().filter(|w| w.sign != who).collect());
            let line = stand(w, (6.0, 1900.0), 12.0, close);
            let x = d.roll(2000) as f32 - 50.0;
            let now = put(&sides, &line, who, x, (6.0, 1900.0));
            let order = |s: &Sides<Sign>| s.clone().map(|v| v.into_iter().filter(|s| *s != who).collect::<Vec<_>>());
            assert_eq!(order(&now), order(&sides));
            assert_eq!(now.iter().flatten().filter(|s| **s == who).count(), 1);
            assert_eq!(put(&now, &line, who, x, (6.0, 1900.0)), now, "it stays there");
        }
        let none: Sides<Sign> = [vec![Sign::App], vec![], vec![Sign::Clock]];
        let line = [Stands { sign: Sign::App, side: 0, x: 0.0, w: 50.0 }, Stands { sign: Sign::Clock, side: 2, x: 950.0, w: 50.0 }];
        for (x, want) in [(20.0, 0), (60.0, 0), (480.0, 1), (940.0, 2), (999.0, 2)] {
            let now = put(&none, &line, Sign::Weather, x, (0.0, 1000.0));
            assert_eq!(now.iter().position(|v| v.contains(&Sign::Weather)), Some(want), "{x}");
        }
        assert_eq!(put(&none, &line, Sign::Weather, 999.0, (0.0, 1000.0))[2], [Sign::Clock, Sign::Weather]);
    }
}
