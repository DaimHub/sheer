//! Calls in Discord: what it tells about them or shows in its window, and what can be done with it.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::icons::DISCORD;
use crate::input::Grab;
use crate::jobs::{self, Msg};
use crate::state::*;
use crate::views::{discord as view, topic};
use smooth_core::config::Island;
use smooth_core::discord::{app_id, Room, Set};
use smooth_core::i18n::tr;
use smooth_platform::discord::{forget, start, Ask, Event, Now, Way};
use smooth_platform::{calls, wins};
use std::time::{Duration, Instant};

/// With this Discord itself comes to the front.
const FRONT: &str = "discord://";
/// Whoever changes to another microphone is without one for a moment, in milliseconds.
const PAUSE: u64 = 2000;
/// Whatever is in use so soon after our start was so before.
const BEFORE: Duration = Duration::from_secs(5);

impl App {
    /// Talk to Discord as the application the user has registered, or go by its window while it has the microphone, or do
    /// nothing at all, whatever the settings say now. `fresh` if it has only just taken the microphone.
    pub fn follow_discord(&mut self, fresh: bool) {
        let (turn, talked) = (self.st.discord.turn + 1, self.st.discord.room().is_some());
        self.to.discord = None;
        self.st.discord = Discord { turn, ..Default::default() };
        self.dirty |= topic::DISCORD;
        if talked {
            self.take_keys();
            self.discord_faces();
        }
        let (cfg, post) = (&self.st.cfg.discord, self.link.post(move |e| Msg::Discord(turn, e)));
        self.to.discord = match cfg.app.as_str() {
            _ if self.run.tame => None,
            "" if cfg.window && self.st.in_use.discord() => calls::start(fresh, post),
            "" => None,
            app => start(app.into(), post),
        };
    }
    /// Discord has taken the microphone, or has let go of it.
    pub fn discord_listens(&mut self) {
        if !self.st.cfg.discord.app.is_empty() {
            return;
        }
        if !self.st.in_use.discord() {
            self.later(Tick::Call, PAUSE);
        } else if self.to.discord.is_none() {
            self.follow_discord(self.begun.elapsed() > BEFORE);
        }
    }
    /// It has not taken it again. That is the end of the call, unless its window can be seen and says otherwise.
    pub fn discord_rests(&mut self) {
        if self.st.in_use.discord() || !self.st.cfg.discord.app.is_empty() || self.to.discord.is_none() {
            return;
        }
        if self.st.discord.room().is_some() && !self.st.discord.now.old {
            self.later(Tick::Call, PAUSE);
        } else {
            self.follow_discord(false);
        }
    }
    fn tell_discord(&self, a: Ask) {
        if let Some(d) = &self.to.discord {
            d.ask(a);
        }
    }

    // What it tells.

    pub fn discord(&mut self, turn: u32, e: Event) {
        if self.to.discord.is_none() || self.st.discord.turn != turn {
            // Said before we stopped listening.
            return;
        }
        match e {
            Event::Now(n) => self.discord_now(*n),
            Event::Not(words) => {
                self.st.discord.keyed = false;
                let (title, words) = match self.st.discord.by_window() {
                    true => (tr("Discord does not react"), tr("Open Discord and try again").into()),
                    false => (tr("Discord does not do that"), words),
                };
                // The pill cannot be seen while the panel is open.
                match self.panel() {
                    Some(What::Discord(_)) => self.st.discord.not = Some(words),
                    _ => self.say(title, &words),
                }
            }
        }
        self.dirty |= topic::DISCORD;
    }
    fn discord_now(&mut self, mut n: Now) {
        let who = |r: Option<&Room>| r.map_or(vec![], |r| r.people.iter().map(view::picture).collect());
        let pulled = |s: Slide| matches!(&self.grab, Grab::Slide(x, ..) if *x == s);
        let was = &self.st.discord.now;
        // What it says about a slider is old news as long as somebody pulls it.
        for (s, now, was) in [(Slide::Mic, &mut n.voice.mic, &was.voice.mic), (Slide::Ears, &mut n.voice.ears, &was.voice.ears)] {
            if pulled(s) {
                now.level = was.level;
            }
        }
        let id = |n: &Now| n.room.as_ref().map(|r| r.id.clone());
        let (other, others, hushed) = (id(was) != id(&n), who(was.room.as_ref()) != who(n.room.as_ref()), was.voice.silent() != n.voice.silent());
        let call = was.room.is_some() != n.room.is_some();
        if other {
            self.st.discord.since = n.room.as_ref().filter(|r| r.began).map(|_| Instant::now());
        }
        self.st.discord.now = n;
        if call {
            self.take_keys();
        }
        if others {
            self.discord_faces();
        }
        if hushed && std::mem::take(&mut self.st.discord.keyed) {
            self.say_heard();
        }
    }
    /// The bar may be out of sight, so whoever uses the keyboard reads it on the bar.
    fn say_heard(&mut self) {
        let d = &self.st.discord;
        let room = d.room().map_or(String::new(), |r| r.title(&d.now.me));
        self.say(if d.now.voice.silent() { tr("Microphone off") } else { tr("Microphone on") }, &room);
    }
    /// Have the pictures ready of those who are in the call, as long as somebody looks, and of nobody else.
    pub fn discord_faces(&self) {
        let people = self.st.discord.room().map_or(&[][..], |r| &r.people);
        let mut icons = self.st.icons.borrow_mut();
        icons.retain(|k, _| !k.starts_with(DISCORD) || people.iter().any(|p| view::picture(p) == *k));
        if self.panel() != Some(&What::Discord(Pane::Call)) {
            return;
        }
        let all: Vec<(String, String)> = people.iter().take(view::MOST).filter_map(|p| Some((view::picture(p), p.picture()?))).filter(|f| !icons.contains_key(&f.0)).collect();
        if !all.is_empty() {
            icons.extend(all.iter().map(|f| (f.0.clone(), None)));
            jobs::faces(&self.link, all);
        }
    }

    // What can be done.

    /// With the number of the application that has been written down.
    pub fn add_discord(&mut self) {
        let Some(app) = app_id(self.st.draft(Field::DiscordApp)) else { return };
        self.st.drafts.remove(&Field::DiscordApp);
        self.set_field(None);
        self.set(|c| {
            c.discord.app = app;
            c.bar.bring(Island::Discord);
        });
        // Whoever has come this far is waiting for the question.
        self.tell_discord(Ask::In);
    }
    pub fn on_discord(&mut self, d: OnDiscord, at: At) {
        let asked = std::mem::take(&mut self.st.discord.asks);
        self.st.discord.not = None;
        let v = &self.st.discord.now.voice;
        match d {
            OnDiscord::Show => self.act(Act::Toggle(What::Discord(Pane::Call)), at),
            OnDiscord::Mute => self.tell_discord(Ask::Set(Set::Mute(!v.silent()))),
            OnDiscord::Deafen => self.tell_discord(Ask::Set(Set::Deaf(!v.deaf))),
            OnDiscord::Mic(id) => self.tell_discord(Ask::Set(Set::Mic(id))),
            OnDiscord::Ears(id) => self.tell_discord(Ask::Set(Set::Ears(id))),
            OnDiscord::Go => match self.st.discord.now.way {
                // Where it is closed but not gone only Discord itself can open it.
                Way::Window(h) if wins::visible(h) => self.act(Act::Window(h), at),
                Way::In => self.act(Act::Url(self.st.discord.room().map_or(FRONT.into(), Room::address)), at),
                _ => self.act(Act::Url(FRONT.into()), at),
            },
            OnDiscord::HangUp => self.tell_discord(Ask::HangUp),
            OnDiscord::Connect => self.tell_discord(Ask::In),
            OnDiscord::Forget if asked => {
                let app = self.st.cfg.discord.app.clone();
                self.set(|c| {
                    c.discord.app.clear();
                    if !c.discord.window {
                        c.bar.put(Island::Discord, None);
                    }
                });
                forget(app);
            }
            OnDiscord::Forget => self.st.discord.asks = true,
            OnDiscord::Stay => {}
        }
        self.dirty |= topic::DISCORD;
    }
    /// Win+Alt+K. Windows and other programs have it for the same.
    pub fn discord_hush(&mut self) {
        if self.st.discord.room().is_some() {
            self.st.discord.keyed = true;
            self.tell_discord(Ask::Set(Set::Mute(!self.st.discord.now.voice.silent())));
        }
    }
    /// Where such a slider stands.
    pub fn discord_stands(&self, s: &Slide) -> f32 {
        let voice = &self.st.discord.now.voice;
        if *s == Slide::Mic {
            voice.mic.level / 100.0
        } else {
            voice.ears.level / view::LOUDEST
        }
    }
    pub fn discord_level(&mut self, s: &Slide, v: f32) {
        let mic = *s == Slide::Mic;
        let to = (v * if mic { 100.0 } else { view::LOUDEST }).round();
        let voice = &mut self.st.discord.now.voice;
        if mic { &mut voice.mic } else { &mut voice.ears }.level = to;
        self.tell_discord(Ask::Set(if mic { Set::MicLevel(to) } else { Set::EarsLevel(to) }));
        self.dirty |= topic::DISCORD;
    }
}
