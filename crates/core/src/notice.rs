//! How long something stays that is told for a moment. Its time only runs while it can be seen and nobody is busy with it, and
//! whoever had it in hand gets a little more of it afterwards.
use std::time::{Duration, Instant};

/// When others wait, each of them is to be seen for this long at least.
pub const TURN: Duration = Duration::from_millis(3500);
/// So many wait, at most. Those before them are in the list of notifications.
pub const WAIT: usize = 5;
/// Nobody waits for that.
const EVER: Duration = Duration::from_secs(365 * 86_400);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stay {
    whole: Duration,
    left: Duration,
    /// It runs, since then.
    since: Option<Instant>,
    /// Somebody is busy with it.
    held: bool,
}

impl Stay {
    /// `None`: until somebody takes it away.
    pub fn new(time: impl Into<Option<Duration>>) -> Stay {
        let time = time.into().unwrap_or(Duration::MAX);
        Stay { whole: time, left: time, since: None, held: false }
    }
    /// What is left of it. `others` wait for their turn.
    pub fn left(&self, now: Instant, others: bool) -> Duration {
        let left = self.left.saturating_sub(self.since.map_or(Duration::ZERO, |t| now.saturating_duration_since(t)));
        if others {
            left.min(TURN.saturating_sub(self.whole.saturating_sub(left)))
        } else {
            left
        }
    }
    /// Has it been seen for as long as each of several is? What stays until somebody takes it away never has.
    pub fn had_turn(&self, now: Instant) -> bool {
        self.whole < EVER && self.whole - self.left(now, false) >= TURN
    }
    /// Somebody has it in hand.
    pub fn held(&self) -> bool {
        self.held
    }
    /// Something else is seen in its place. What is left of its time stays.
    pub fn rest(&mut self, now: Instant) {
        self.run(false, now);
    }
    /// Is anybody busy with it, and can it be seen? Afterwards there is at least `after` left.
    pub fn mind(&mut self, busy: bool, seen: bool, after: Duration, now: Instant) {
        if self.held && !busy {
            self.least(after, now);
        }
        self.held = busy;
        self.run(seen && !busy, now);
    }
    /// From now on it stays for that long at least, also when others wait.
    pub fn least(&mut self, time: Duration, now: Instant) {
        self.left = self.left(now, false).max(time);
        self.whole = self.left;
        self.since = self.since.map(|_| now);
    }
    fn run(&mut self, on: bool, now: Instant) {
        if on != self.since.is_some() {
            self.left = self.left(now, false);
            self.since = on.then_some(now);
        }
    }
    /// When it is over, as long as it runs.
    pub fn ends(&self, now: Instant, others: bool) -> Option<Instant> {
        self.since.and_then(|_| now.checked_add(self.left(now, others)))
    }
    pub fn over(&self, now: Instant, others: bool) -> bool {
        self.since.is_some() && self.left(now, others).is_zero()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: Duration = Duration::from_secs(1);
    const AFTER: Duration = Duration::from_millis(2500);

    #[test]
    fn the_time_only_runs_while_it_is_seen() {
        let t = Instant::now();
        let mut s = Stay::new(6 * S);
        assert!(s.ends(t, false).is_none() && !s.over(t + 60 * S, false), "nobody has seen it yet");
        s.mind(false, true, AFTER, t);
        assert_eq!(s.ends(t + 2 * S, false), Some(t + 6 * S));
        // Something lies on it for ten seconds.
        s.mind(false, false, AFTER, t + 2 * S);
        assert!(s.ends(t + 5 * S, false).is_none());
        s.mind(false, true, AFTER, t + 12 * S);
        assert_eq!(s.ends(t + 13 * S, false), Some(t + 16 * S));
        assert!(!s.over(t + 15 * S, false) && s.over(t + 16 * S, false));
    }
    #[test]
    fn whoever_is_busy_with_it_keeps_it() {
        let t = Instant::now();
        let mut s = Stay::new(6 * S);
        s.mind(false, true, AFTER, t);
        s.mind(true, true, AFTER, t + 5 * S);
        assert!(!s.over(t + 500 * S, false));
        // One second was left, and there is more after somebody had it in hand. Others wait for that too.
        s.mind(false, true, AFTER, t + 500 * S);
        assert_eq!(s.ends(t + 500 * S, false), Some(t + 500 * S + AFTER));
        assert_eq!(s.ends(t + 500 * S, true), Some(t + 500 * S + AFTER));
        // Early on it loses nothing by that.
        let mut s = Stay::new(20 * S);
        s.mind(false, true, AFTER, t);
        s.mind(true, true, AFTER, t + S);
        s.mind(false, true, AFTER, t + 3 * S);
        assert_eq!(s.ends(t + 3 * S, false), Some(t + 22 * S));
    }
    #[test]
    fn others_get_their_turn() {
        let t = Instant::now();
        let mut s = Stay::new(20 * S);
        s.mind(false, true, AFTER, t);
        assert_eq!(s.ends(t + S, true), Some(t + TURN));
        assert!(s.over(t + 4 * S, true) && !s.over(t + 4 * S, false), "it has been seen for long enough");
        // One that is shorter than a turn stays as short.
        let mut s = Stay::new(2 * S);
        s.mind(false, true, AFTER, t);
        assert_eq!(s.ends(t, true), Some(t + 2 * S));
    }
    #[test]
    fn whoever_steps_back_keeps_the_rest_of_the_time() {
        let t = Instant::now();
        let mut s = Stay::new(6 * S);
        s.mind(false, true, AFTER, t);
        assert!(!s.had_turn(t + S) && s.had_turn(t + 4 * S));
        s.rest(t + S);
        assert!(!s.over(t + 60 * S, true) && s.left(t + 60 * S, false) == 5 * S);
        s.mind(false, true, AFTER, t + 60 * S);
        assert_eq!((s.ends(t + 60 * S, true), s.ends(t + 60 * S, false)), (Some(t + 59 * S + TURN), Some(t + 65 * S)));
        let mut s = Stay::new(None);
        s.mind(false, true, AFTER, t);
        s.least(AFTER, t + 99 * S);
        assert!(!s.had_turn(t + 999 * S), "it waits for somebody");
    }
    #[test]
    fn some_stay_until_they_are_taken_away() {
        let t = Instant::now();
        let mut s = Stay::new(None);
        for (i, (busy, seen)) in [(false, true), (true, true), (false, false), (false, true)].into_iter().enumerate() {
            let now = t + i as u32 * 86_400 * S;
            s.mind(busy, seen, AFTER, now);
            assert!(!s.over(now + 86_399 * S, false) && s.ends(now, false).is_none());
        }
    }
    /// Whatever happens to it, it is seen by itself for as long as it was given, and never leaves while somebody is busy with it.
    #[test]
    fn made_up_days() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut dice = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for _ in 0..3000 {
            let whole = Duration::from_millis(500 + dice(20_000));
            let (mut s, mut now) = (Stay::new(whole), Instant::now());
            let mut ran = Duration::ZERO;
            loop {
                let (busy, seen) = (dice(4) == 0, dice(3) > 0);
                s.mind(busy, seen, AFTER, now);
                let step = Duration::from_millis(1 + dice(1500));
                if busy || !seen {
                    now += step;
                    assert!(!s.over(now, false) && !s.over(now, true));
                    continue;
                }
                let ends = s.ends(now, false).unwrap();
                if ends <= now + step {
                    ran += ends - now;
                    assert!(s.over(ends, false) && ran >= whole, "it was given {whole:?} and seen for {ran:?}");
                    break;
                }
                ran += step;
                now += step;
                assert!(!s.over(now, false));
            }
        }
    }
}
