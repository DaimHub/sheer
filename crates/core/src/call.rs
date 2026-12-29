//! A call in Discord, as far as its window tells about it.
//!
//! A window that is out of sight is not drawn any more and goes on telling what was before, while its buttons work all the same.
//! So what was done from here counts until the window tells something new, or has been in sight for long enough to be right.
use crate::discord::{Room, Set, Voice};
use crate::mime::clean;
use std::time::{Duration, Instant};

/// So long after a press, and after it is back in sight, the window may still show what was before.
const LATE: Duration = Duration::from_millis(1500);

/// What there is to press in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Mute,
    Deaf,
    Leave,
}
/// What the window shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shows {
    pub mute: bool,
    pub deaf: bool,
    /// What the room is called, as long as there is a way out of one.
    pub room: Option<String>,
}
/// How things stand, as far as anybody can know.
#[derive(Default)]
pub struct Call {
    pub voice: Voice,
    pub room: Option<Room>,
    /// What the window has shown last.
    shown: Option<Shows>,
    /// From when on it is right about that. It is not, as long as nobody can see it.
    right: Option<Instant>,
    /// A button was pressed in plain sight, and nothing has come of it yet.
    tried: bool,
    /// If there is a room now, the user has come in just now.
    fresh: bool,
}
impl Call {
    /// `fresh` if it is known that there was no call a moment ago.
    pub fn new(fresh: bool) -> Call {
        Call { fresh, ..Default::default() }
    }
    /// The window shows this, or nothing that would help. Returns whether a press has come to nothing.
    pub fn look(&mut self, shows: Option<Shows>, in_sight: bool, now: Instant) -> bool {
        self.right = self.right.filter(|_| in_sight).or(in_sight.then_some(now + LATE));
        let Some(s) = shows else {
            self.fresh &= in_sight;
            return false;
        };
        let news = self.shown.as_ref() != Some(&s);
        let mut lost = false;
        if news || self.right.is_some_and(|t| t <= now) {
            lost = std::mem::take(&mut self.tried) && !news && !self.is(&s);
            self.take(&s);
        }
        (self.shown, self.fresh) = (Some(s), in_sight);
        lost
    }
    fn is(&self, s: &Shows) -> bool {
        (self.voice.silent(), self.voice.deaf, self.room.is_some()) == (s.mute || s.deaf, s.deaf, s.room.is_some())
    }
    fn take(&mut self, s: &Shows) {
        // Whoever hears nobody is shown as muted. What it is going to be after that is not said.
        if !(s.mute && s.deaf) {
            self.voice.mute = s.mute;
        }
        self.voice.deaf = s.deaf;
        let name = s.room.as_ref().map(|n| clean(n).trim().chars().take(80).collect::<String>());
        if self.room.as_ref().map(|r| &r.name) != name.as_ref() {
            self.room = name.map(|name| Room { id: name.clone(), name, linked: true, began: self.fresh, ..Default::default() });
        }
    }
    /// What there is to press for that, if anything.
    pub fn takes(&self, wish: &Set) -> Option<Button> {
        match wish {
            Set::Mute(on) => (*on != self.voice.silent()).then_some(Button::Mute),
            Set::Deaf(on) => (*on != self.voice.deaf).then_some(Button::Deaf),
            _ => None,
        }
    }
    /// This button has been pressed.
    pub fn pressed(&mut self, b: Button, now: Instant) {
        match b {
            // To be heard while hearing nobody is not possible.
            Button::Mute if self.voice.silent() => (self.voice.mute, self.voice.deaf) = (false, false),
            Button::Mute => self.voice.mute = true,
            Button::Deaf => self.voice.deaf ^= true,
            Button::Leave => self.room = None,
        }
        self.tried = self.right.is_some();
        self.right = self.right.map(|_| now + LATE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shows(mute: bool, deaf: bool, room: Option<&str>) -> Option<Shows> {
        Some(Shows { mute, deaf, room: room.map(Into::into) })
    }
    /// Muted, hears nobody, and where.
    fn is(c: &Call) -> (bool, bool, Option<&str>) {
        (c.voice.silent(), c.voice.deaf, c.room.as_ref().map(|r| r.name.as_str()))
    }
    /// A call that begins at once, and a clock for it.
    fn call() -> (Call, impl Fn(u64) -> Instant) {
        let start = Instant::now();
        let at = move |ms| start + Duration::from_millis(ms);
        let mut c = Call::new(true);
        assert!(!c.look(shows(false, false, Some("Pier")), true, at(0)));
        assert_eq!(is(&c), (false, false, Some("Pier")));
        (c, at)
    }

    #[test]
    fn a_press_counts_before_it_can_be_seen() {
        let (mut c, at) = call();
        assert_eq!((c.takes(&Set::Mute(false)), c.takes(&Set::Mute(true)), c.takes(&Set::MicLevel(3.0))), (None, Some(Button::Mute), None));
        c.pressed(Button::Mute, at(100));
        assert!(!c.look(shows(false, false, Some("Pier")), true, at(110)));
        assert_eq!(is(&c), (true, false, Some("Pier")));
        assert!(!c.look(shows(true, false, Some("Pier")), true, at(150)));
        assert_eq!(is(&c), (true, false, Some("Pier")));
        // Switched in Discord itself.
        assert!(!c.look(shows(false, false, Some("Pier")), true, at(650)));
        assert_eq!(is(&c), (false, false, Some("Pier")));
    }
    #[test]
    fn a_press_without_effect_is_noticed_once() {
        let (mut c, at) = call();
        for b in [Button::Mute, Button::Deaf, Button::Leave] {
            let mut c = Call::new(true);
            c.look(shows(false, false, Some("Pier")), true, at(0));
            c.pressed(b, at(5000));
            assert!(!c.look(shows(false, false, Some("Pier")), true, at(6400)), "{b:?}");
            assert_ne!(is(&c), (false, false, Some("Pier")));
            assert!(c.look(shows(false, false, Some("Pier")), true, at(6500)), "{b:?}");
            assert_eq!(is(&c), (false, false, Some("Pier")));
            assert!(!c.look(shows(false, false, Some("Pier")), true, at(7000)), "{b:?}");
        }
        // On and off again is what it shows already.
        c.pressed(Button::Mute, at(5000));
        c.pressed(Button::Mute, at(5100));
        assert!(!c.look(shows(false, false, Some("Pier")), true, at(9000)));
    }
    #[test]
    fn out_of_sight_it_tells_what_was_before() {
        let (mut c, at) = call();
        let old = || shows(false, false, Some("Pier"));
        assert!(!c.look(old(), false, at(5000)));
        c.pressed(Button::Mute, at(5000));
        for t in [5100, 9000, 60_000] {
            assert!(!c.look(old(), false, at(t)));
            assert_eq!(is(&c), (true, false, Some("Pier")));
        }
        // Back in sight it takes a moment to catch up.
        assert!(!c.look(old(), true, at(61_000)));
        assert_eq!(is(&c), (true, false, Some("Pier")));
        assert!(!c.look(shows(true, false, Some("Pier")), true, at(61_800)));
        assert_eq!(is(&c), (true, false, Some("Pier")));
        // Pressed here and then once more over there: in the end it is right, and nothing has gone wrong.
        assert!(!c.look(shows(true, false, Some("Pier")), false, at(70_000)));
        c.pressed(Button::Mute, at(70_000));
        assert!(!c.look(shows(true, false, Some("Pier")), true, at(80_000)));
        assert_eq!(is(&c), (false, false, Some("Pier")));
        assert!(!c.look(shows(true, false, Some("Pier")), true, at(81_500)));
        assert_eq!(is(&c), (true, false, Some("Pier")));
    }
    #[test]
    fn hearing_nobody_leaves_the_microphone_as_it_was() {
        for mute in [false, true] {
            let (mut c, at) = call();
            c.look(shows(mute, false, Some("Pier")), true, at(100));
            c.pressed(Button::Deaf, at(200));
            c.look(shows(true, true, Some("Pier")), true, at(250));
            assert_eq!(is(&c), (true, true, Some("Pier")));
            // Out of sight, so nobody else says how it was.
            c.look(shows(true, true, Some("Pier")), false, at(300));
            c.pressed(Button::Deaf, at(400));
            c.look(shows(true, true, Some("Pier")), false, at(500));
            assert_eq!(is(&c), (mute, false, Some("Pier")));
        }
        let (mut c, at) = call();
        c.look(shows(true, true, Some("Pier")), false, at(100));
        assert_eq!((c.takes(&Set::Mute(false)), c.takes(&Set::Deaf(true))), (Some(Button::Mute), None));
        c.pressed(Button::Mute, at(200));
        assert_eq!(is(&c), (false, false, Some("Pier")));
    }
    #[test]
    fn a_call_ends_and_another_one_begins() {
        let (mut c, at) = call();
        assert!(c.room.as_ref().unwrap().began);
        c.pressed(Button::Leave, at(100));
        assert_eq!(is(&c), (false, false, None));
        c.look(shows(false, false, None), true, at(150));
        assert_eq!(is(&c), (false, false, None));
        c.look(shows(false, false, Some(" Harbour\u{202e} ")), true, at(700));
        assert_eq!(is(&c), (false, false, Some("Harbour")));
        assert!(c.room.as_ref().unwrap().began);
        // A page of its own hides the buttons, and the call goes on.
        assert!(!c.look(None, true, at(5000)));
        assert_eq!(is(&c), (false, false, Some("Harbour")));
        // Nobody knows when this one began.
        c.look(None, false, at(6000));
        c.look(shows(false, false, Some("Quay")), true, at(90_000));
        assert_eq!((is(&c), c.room.as_ref().unwrap().began), ((false, false, Some("Quay")), false));
        let mut c = Call::new(false);
        c.look(shows(true, false, Some("Pier")), true, at(0));
        assert!(!c.room.unwrap().began);
    }
}
