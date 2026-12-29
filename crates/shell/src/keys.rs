//! Shortcuts: which keys are ours at the moment, what comes of them, and how the user chooses others.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::input::{answer, Answer};
use crate::jobs::Msg;
use crate::overlay::Slot;
use crate::state::*;
use crate::ui::Spot;
use crate::views::{settings::does, topic};
use smooth_core::config::{Island, WinKey};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::keys::{Chord, Does, Held, No, Row, BACKSPACE, DELETE, ESCAPE};
use smooth_core::tiles::Way;
use smooth_platform::keys;
use std::mem::discriminant;
use std::sync::atomic::Ordering::Relaxed;

/// So long somebody may think about new keys, in seconds. Nobody else gets a key until then.
const THINKS: u64 = 15;

/// So long the Windows key is held before the apps show their numbers. Whoever knows the number is faster.
const HOLDS: u64 = 350;

/// Where the arrow keys point, as `Does::meant` counts them.
const WAYS: [Way; 4] = [Way::Left, Way::Up, Way::Right, Way::Down];

/// What is in the way of new keys. There is room for one line.
fn why(no: &No) -> String {
    match no {
        No::Bare => tr("Hold Ctrl, Alt or the Windows key with it").into(),
        No::Theirs => tr("Every program uses these keys").into(),
        No::Taken(d) => tr("Taken by “{}”").replace("{}", does(*d)),
        No::Row(Row::Arrows) => tr("This one needs an arrow key").into(),
        No::Row(_) => tr("This one needs a digit").into(),
    }
}

impl App {
    /// See to it that our keys come to us, and all others stay where they are.
    pub fn take_keys(&self) {
        let c = &self.st.cfg;
        let (trial, game) = (self.trial(), self.game);
        let ours = |d: &Does| {
            // Another program may have the usual ones. Those the user has chosen here are ours all the same.
            let may = !trial || !self.run.trial && c.own_chord(*d).is_some();
            may && match d {
                // Nobody wants to leave a game to mute the microphone.
                Does::Mute => self.st.discord.room().is_some(),
                // Unless it is one of ours, Windows gives the window in front half of the screen.
                Does::Focus => !game && self.tiling.arranged,
                Does::Swap | Does::Size => !game && self.shares(),
                _ => !game,
            }
        };
        let mut all: Vec<Does> = Does::ALL.into_iter().filter(ours).collect();
        // What somebody has chosen comes before what was there from the beginning.
        all.sort_by_key(|d| c.own_chord(*d).is_none());
        let bound: Vec<_> = all.into_iter().flat_map(|d| c.chords(d).into_iter().map(move |k| (k, d))).filter(|b| b.0 != Chord::WIN).collect();
        let alone = match c.win_alone() {
            _ if trial => WinKey::Windows,
            // Theirs is wanted, and ours is still to be had with a shortcut.
            WinKey::Start if c.search.windows_start => WinKey::Windows,
            k => k,
        };
        let (alt_tab, volume) = (!trial && c.general.alt_tab, !trial && !game && c.general.media_keys);
        // Caps Lock and its like, which the bar tells about.
        let locks = !trial && !game && c.pill.changes;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::SAME_APP.store(alt_tab && c.switcher.same_app, Relaxed);
        keys::VOLUME.store(volume, Relaxed);
        keys::LOCKS.store(locks, Relaxed);
        let any = alt_tab || volume || locks || !bound.is_empty() || alone != WinKey::Windows || self.st.keys.asks.is_some();
        let numbers = bound.iter().any(|b| b.1 == Does::App && b.0.held == Chord::WIN.held);
        keys::WATCH_WIN.store(numbers && c.bar.numbers && !game, Relaxed);
        keys::bind(bound, alone, game);
        if any {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }

    /// Somebody holds the Windows key, or has let go of it, or pressed something with it.
    pub fn win_held(&mut self, on: bool) {
        if on {
            self.after(Tick::Numbers, HOLDS);
        } else {
            self.cancel(Tick::Numbers);
            self.number(false);
        }
    }
    /// Held for so long, it asks for the numbers of the apps.
    pub fn hold_on(&mut self) {
        if !self.st.digits {
            // Not over a film, and not in the middle of something else.
            let free = self.st.switch.is_empty() && self.st.keys.asks.is_none() && !self.covered.contains(&self.st.main);
            if !free || self.st.cfg.bar.zone(Island::Apps).is_none() || self.st.apps_on(self.st.main).is_empty() {
                return;
            }
            self.number(true);
        } else if keys::win_down() {
            // Whoever is only slow to let go still gets Start.
            keys::looked();
        } else {
            return self.number(false);
        }
        self.after(Tick::Numbers, 400);
    }
    fn number(&mut self, on: bool) {
        if std::mem::replace(&mut self.st.digits, on) != on {
            self.dirty |= topic::APPS;
            self.aside();
        }
    }

    /// Do what a shortcut is for. If there is a row of them, `n` says which one it was.
    pub fn does(&mut self, d: Does, n: u8) {
        match d {
            Does::Start => self.toggle(What::Start, true),
            Does::Search => self.toggle(What::Start, false),
            Does::Quick => self.toggle(What::Quick(Quick::Main), false),
            Does::Sound => self.toggle(What::Quick(Quick::Sound), false),
            Does::Clips => self.toggle(What::Clips, false),
            Does::System => {
                let here = self.here();
                if self.shown.menu.as_ref().is_some_and(|m| m.what == What::Menu(Menu::System) && m.monitor == here) {
                    return self.leave_menu();
                }
                // The keyboard goes back to the same window as before.
                let before = self.before;
                self.close(false);
                self.before = before;
                let from = self.screen(here).map(|s| {
                    let bar = Slot::Bar(Island::Apps);
                    let button = |b: &Spot| matches!(b.act, Act::Toggle(What::Start));
                    let place = s.surface(bar).and_then(|f| f.page.order().into_iter().find(|p| f.page.spot(*p).is_some_and(button)));
                    match s.surface(bar) {
                        Some(_) => s.stem(bar, place),
                        // No bar with the apps there: from where that would be.
                        None => s.anchor(&self.st).into(),
                    }
                });
                if let Some(from) = from {
                    let (x, y) = from.at.center_point();
                    self.open_menu(What::Menu(Menu::System), here, from.point(x, y));
                }
            }
            Does::Notifications => {
                if self.screen(self.here()).is_some_and(|s| crate::views::crowded_out(&self.st, s.ctx)) {
                    self.st.month = false;
                }
                if self.panel() == Some(&What::Home) && self.st.tab != Tab::Notes {
                    self.set_field(None);
                    self.st.tab = Tab::Notes;
                    self.open(What::Home, Some(self.here()), None);
                } else {
                    self.st.tab = Tab::Notes;
                    self.toggle(What::Home, false);
                }
            }
            Does::Tray => {
                let here = self.here();
                let arrow = self.screens.iter().any(|s| s.m.id == here && !crate::views::bar::other_tray(&self.st, s.ctx).is_empty());
                self.open(if arrow { What::Widget(Island::Tray) } else { What::Quick(Quick::Main) }, Some(here), None);
                // The icons only have places once the panel has been painted.
                self.focus_tray = true;
            }
            Does::App | Does::NewWindow => {
                // Counted along the bar of the main screen, whatever the others show.
                let at = At { monitor: self.st.main, ..self.keyboard() };
                let id = (n as usize).checked_sub(1).and_then(|n| self.st.apps_on(at.monitor).get(n).map(|t| t.id.clone()));
                if let Some(id) = id {
                    self.act(if d == Does::NewWindow { Act::NewWindow(id) } else { Act::App(id) }, at);
                }
            }
            Does::Space => self.desk_key(n),
            Does::Sums | Does::Todo => self.write_key(d == Does::Sums),
            Does::Mail => self.shelf_key(What::Mail),
            Does::Downloads => self.shelf_key(What::Downloads),
            Does::Memos => self.shelf_key(What::Memos),
            Does::Phone => self.shelf_key(What::Phone),
            Does::Call => self.shelf_key(What::Discord(Pane::Call)),
            Does::Mute => self.discord_hush(),
            Does::Tile => self.tile_key(false),
            Does::TileWay => self.tile_key(true),
            Does::Focus => self.tile_focus(WAYS[n as usize & 3]),
            Does::Swap => self.tile_swap(WAYS[n as usize & 3]),
            // Right and down give it more.
            Does::Size => self.tile_grow(n >= 2),
        }
    }
    fn toggle(&mut self, w: What, any: bool) {
        let here = self.here();
        let open = self.shown.panel.as_ref().filter(|_| !self.soft && !self.idle()).map(|p| (&p.what, p.monitor));
        match answer(open, &w, here, any) {
            Answer::Close => self.close(true),
            Answer::Open => self.open(w, Some(here), None),
            Answer::Move => {
                // The keyboard goes back to the same window as before.
                let before = self.before;
                self.close(false);
                self.before = before;
                self.open(w, Some(here), None)
            }
        }
    }
    /// The same once more closes it, whatever it has come to show.
    fn shelf_key(&mut self, w: What) {
        if !self.soft && self.panel().is_some_and(|p| discriminant(p) == discriminant(&w)) {
            self.close(true);
        } else {
            self.open(w, Some(self.here()), None);
        }
    }
    /// Ready to calculate, or to write down what is to be done.
    fn write_key(&mut self, sums: bool) {
        let open = match self.panel().filter(|_| !self.soft) {
            Some(What::Start) => sums && self.st.draft(Field::Search).starts_with('='),
            Some(What::Home) => !sums && self.st.tab == Tab::Todo,
            _ => false,
        };
        if open {
            return self.close(true);
        }
        let (what, f) = if sums { (What::Start, Field::Search) } else { (What::Home, Field::Todo) };
        self.st.tab = if sums { self.st.tab } else { Tab::Todo };
        self.open(what, Some(self.here()), None);
        if sums {
            self.st.drafts.insert(f, TextBox::new("="));
            self.edited(f);
        } else if self.st.cfg.home.todo {
            self.set_field(Some(f));
        }
    }

    // New keys.

    pub fn on_keys(&mut self, k: OnKeys) {
        let asked = self.st.keys.asks;
        self.stop_asking();
        match k {
            OnKeys::Ask(d) if asked != Some(d) => {
                self.st.keys.asks = Some(d);
                // Whoever comes last is the first to hear of a key, and others may want the same ones.
                keys::stop();
                self.take_keys();
                self.listen();
            }
            // The same button leaves everything as it was.
            OnKeys::Ask(_) => {}
            OnKeys::Usual(d) => {
                let mut c = self.st.cfg.clone();
                c.keys.own.remove(d.key());
                match c.chords(d).into_iter().find_map(|k| c.may_have(d, k).err()) {
                    Some(no) => self.st.keys.said = Some((d, why(&no))),
                    None => self.set(|to| to.keys = c.keys.clone()),
                }
            }
        }
        self.dirty |= topic::VIEW;
    }
    fn listen(&mut self) {
        keys::listen(THINKS);
        self.later(Tick::Keys, THINKS * 1000);
    }
    /// The keyboard belongs to everybody again. What was said about a shortcut is over as well.
    pub fn stop_asking(&mut self) {
        let k = std::mem::take(&mut self.st.keys);
        if k.asks.is_some() {
            keys::listen(0);
            self.cancel(Tick::Keys);
            // It may have been the only reason to look at the keyboard.
            self.take_keys();
        }
        if k != Choosing::default() {
            self.dirty |= topic::VIEW;
        }
    }
    /// This much of a new shortcut is held.
    pub fn holding(&mut self, h: Held) {
        if self.st.keys.asks.is_some() {
            self.st.keys.held = h;
            self.dirty |= topic::VIEW;
        }
    }
    /// These are to be the keys, if they can be.
    pub fn heard(&mut self, c: Chord) {
        let Some(d) = self.st.keys.asks else { return };
        self.st.keys.held = Held::default();
        self.dirty |= topic::VIEW;
        let new = match c.key {
            ESCAPE if c.held == Held::default() => return self.stop_asking(),
            BACKSPACE | DELETE if c.held == Held::default() => Ok(None),
            _ => self.st.cfg.may_have(d, c).map_err(|no| why(&no)).and_then(|c| {
                // Ctrl and Alt together are how many keyboards write €, @ and the like.
                match d.keys(c).find_map(|key| keys::writes(Chord { key, ..c })) {
                    Some(l) => Err(tr("On your keyboard this writes “{}”").replace("{}", &l.to_string())),
                    None => Ok(Some(c)),
                }
            }),
        };
        match new {
            Ok(new) => {
                let shared = new.is_some_and(|c| d.row() == Row::One && keys::wanted(c));
                self.stop_asking();
                self.set(|c| c.choose_chord(d, new));
                self.st.keys.said = shared.then(|| (d, tr("Another program wants these keys too, but they come here first").into()));
            }
            Err(why) => {
                self.st.keys.said = Some((d, why));
                self.listen();
            }
        }
    }
}
