//! When to look at something that cannot say that it has changed, but leaves a mark somewhere when it does.
use std::time::{Duration, Instant};

/// So many looks follow a change: the mark may be there a moment before the thing itself.
const AFTER: u32 = 2;
/// And after so many turns without one there is a look anyway, in case the mark is wrong.
const ANYWAY: u32 = 40;

/// Asked once every turn, with the mark as it is now.
pub struct Looks<M> {
    mark: Option<M>,
    more: u32,
    skipped: u32,
}
impl<M> Default for Looks<M> {
    fn default() -> Self {
        Looks { mark: None, more: 0, skipped: 0 }
    }
}
impl<M: PartialEq> Looks<M> {
    /// Is it worth a look? Without a mark it always is.
    pub fn due(&mut self, mark: Option<M>) -> bool {
        if mark.is_none() || mark != self.mark {
            self.mark = mark;
            self.more = AFTER;
        } else if self.more > 0 {
            self.more -= 1;
        } else if self.skipped < ANYWAY {
            self.skipped += 1;
            return false;
        }
        self.skipped = 0;
        true
    }
    /// Nothing is left to be looked at until something changes.
    pub fn quiet(&self) -> bool {
        self.more == 0
    }
    /// The last look was not the whole truth, or something is about to change.
    pub fn again(&mut self) {
        self.more = self.more.max(1);
    }
}

/// Something says that it is being written right now, so somebody wants to see it as soon as it is there: how long after
/// that to look, in milliseconds. Each look only asks for the mark.
const SOON: [u64; 9] = [0, 20, 50, 100, 200, 400, 800, 1600, 3200];

/// When to look after a sign that comes a moment before the thing itself.
#[derive(Default)]
pub struct Soon {
    since: Option<Instant>,
    done: usize,
}
impl Soon {
    pub fn told(&mut self, now: Instant) {
        *self = Soon { since: Some(now), done: 0 };
    }
    /// How long until the next look, as long as there is one.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        let at = self.since? + Duration::from_millis(*SOON.get(self.done)?);
        Some(at.saturating_duration_since(now))
    }
    /// One that took long stands for those that were due meanwhile.
    pub fn looked(&mut self, now: Instant) {
        while self.wait(now).is_some_and(|w| w.is_zero()) {
            self.done += 1;
        }
    }
}

/// How long to leave it alone after it was asked, and when there is no mark to tell whether it is worth asking.
const APART: Duration = Duration::from_secs(60);
const BLIND: Duration = Duration::from_secs(600);
/// So long the mark may still change because of the question. Something new within that time waits for the next change.
const SETTLES: Duration = Duration::from_secs(5);

/// For something that costs a lot to ask, and changes its own mark when it is.
pub struct Asks<M> {
    /// When it was, and whether there was an answer.
    last: Option<(Instant, bool)>,
    mark: Option<M>,
}
impl<M> Default for Asks<M> {
    fn default() -> Self {
        Asks { last: None, mark: None }
    }
}
impl<M: PartialEq> Asks<M> {
    pub fn due(&mut self, mark: Option<M>, now: Instant) -> bool {
        let Some((at, answered)) = self.last else { return true };
        let since = now.saturating_duration_since(at);
        if since < SETTLES {
            self.mark = mark;
            return false;
        }
        !(answered && self.knows(&mark)) && since >= if mark.is_some() { APART } else { BLIND }
    }
    /// Is this how it was left by the last question, so that there is nothing to wait for?
    pub fn knows(&self, mark: &Option<M>) -> bool {
        mark.is_some() && *mark == self.mark
    }
    pub fn asked(&mut self, now: Instant, answered: bool) {
        (self.last, self.mark) = (Some((now, answered)), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asking_is_no_reason_to_ask_again() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut a = Asks::default();
        assert!(a.due(Some(1), at(0)));
        a.asked(at(1), true);
        // The question itself changes the mark, twice.
        assert!(!a.due(Some(2), at(2)) && !a.due(Some(3), at(4)));
        assert!(a.knows(&Some(3)) && !a.knows(&Some(4)) && !a.knows(&None));
        assert!((6..4000).all(|s| !a.due(Some(3), at(s))), "nothing has happened since");
        assert!(a.due(Some(4), at(4000)));
        a.asked(at(4000), true);
        assert!(!a.due(Some(5), at(4002)));
        assert!(!a.due(Some(6), at(4030)) && a.due(Some(6), at(4060)), "something new, but not at once");
        a.asked(at(4060), false);
        assert!(!a.due(Some(6), at(4062)) && a.due(Some(6), at(4120)), "there was no answer");
        a.asked(at(4120), true);
        assert!(!a.due(None, at(4200)) && a.due(None, at(4720)), "no mark, so only now and then");
    }
    #[test]
    fn what_is_announced_is_seen_at_once() {
        // However long it takes to be written, it is seen before twice that time is over.
        for ms in 1..3000 {
            let start = Instant::now();
            let there = start + Duration::from_millis(ms);
            let (mut s, mut now, mut looks) = (Soon::default(), start, 0);
            assert!(s.wait(now).is_none(), "nobody has said anything");
            s.told(now);
            while now < there {
                now += s.wait(now).unwrap();
                s.looked(now);
                looks += 1;
            }
            assert!(now - there <= Duration::from_millis(ms.max(30)) && looks <= SOON.len(), "{ms} ms: {:?}", now - there);
        }
        let start = Instant::now();
        let mut s = Soon::default();
        s.told(start);
        s.looked(start + Duration::from_millis(60));
        assert_eq!(s.wait(start + Duration::from_millis(60)), Some(Duration::from_millis(40)));
        s.looked(start + Duration::from_secs(9));
        assert!(s.wait(start + Duration::from_secs(9)).is_none(), "then nothing runs any more");
    }
    fn turns(l: &mut Looks<u32>, mark: Option<u32>, n: usize) -> usize {
        (0..n).filter(|_| l.due(mark)).count()
    }
    #[test]
    fn nothing_new_is_not_looked_at() {
        let mut l = Looks::default();
        assert!(l.due(Some(1)), "the first time there is always something to see");
        assert!(!l.quiet());
        assert_eq!(turns(&mut l, Some(1), 40), AFTER as usize);
        assert!(l.quiet());
        assert!(l.due(Some(2)), "a change is seen in the same turn");
    }
    #[test]
    fn a_wrong_mark_only_delays() {
        let mut l = Looks::default();
        turns(&mut l, Some(1), 1 + AFTER as usize);
        assert_eq!(turns(&mut l, Some(1), ANYWAY as usize), 0);
        assert!(l.due(Some(1)));
        assert_eq!(turns(&mut l, Some(1), ANYWAY as usize), 0, "one look, then it is quiet again");
        assert_eq!(turns(&mut l, None, 5), 5, "no mark, no shortcut");
    }
    #[test]
    fn an_unfinished_look_is_repeated() {
        let mut l = Looks::default();
        turns(&mut l, Some(1), 10);
        for _ in 0..5 {
            l.again();
            assert!(l.due(Some(1)));
        }
        assert!(!l.due(Some(1)));
    }
}
