//! The mouse and the keyboard.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::overlay::{moves, Cargo, Panel, Side, Slot, Stem};
use crate::state::*;
use crate::surface::{Place, Poke};
use crate::ui::{Role, Spot, Take};
use crate::uia::Ask;
use crate::views::topic;
use crate::win::{self, Button, Ev};
use smooth_core::config::{AltTab, Bar, Island, Look, StatusBar, TilesCfg};
use smooth_core::edit::{Move, TextBox};
use smooth_core::i18n::tr;
use smooth_core::layout::{drop_index, move_item};
use smooth_core::signs::Sign;
use smooth_core::tiles::{BIG_MAX, BIG_MIN};
use smooth_core::{rect, Rect};
use smooth_platform::{audio, clipboard, keys, taskbar, util, wins};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What the held mouse button is doing. Screens are given by their input window.
pub enum Grab {
    None,
    /// Pressed on a place; it counts when released on the same one.
    Press {
        win: isize,
        slot: Slot,
        place: Place,
        label: String,
        button: Button,
        x: f32,
        y: f32,
        drag: Option<String>,
        take: Option<Take>,
    },
    /// The slider and its box.
    Slide(Slide, Rect),
    Text(Field, Slot),
    /// An app being moved along the bar.
    App(String, isize),
    Island(Island),
    /// A sign being moved along the status bar.
    Sign(Sign),
    /// A window hanging on the pointer by its picture.
    Window,
    /// The window of the settings, held at that point of it. It was pressed there on the desktop, and only moves once the
    /// pointer has.
    Sheet {
        grip: (f32, f32),
        from: (i32, i32),
        going: bool,
    },
}

/// Pointer travel that turns a click into a drag.
const APP_DRAG: f32 = 5.0;
const ISLAND_DRAG: f32 = 9.0;
const TAKE_DRAG: f32 = 6.0;
/// A click on a preview may be a hurried one.
const WINDOW_DRAG: f32 = 14.0;
const SHEET_DRAG: i32 = 3;
/// The upper part of the settings. A double click there takes them back to the middle.
const HEAD: f32 = 64.0;
/// How far one notch of the wheel scrolls.
const NOTCH: f32 = 92.0;

/// The wheel over something that has a volume.
pub struct Turned {
    /// Parts of a step not used yet.
    part: i32,
    /// The app under the pointer; none if it is about everything.
    app: Option<String>,
    at: (i32, i32),
    when: Instant,
}

impl App {
    pub fn index(&self, win: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.input == win)
    }

    pub fn input(&mut self, e: Ev) {
        match e {
            Ev::Move(h, x, y) => self.moved(h, x, y),
            Ev::Leave(h) => {
                // Automatic checks only pretend to have a pointer, so Windows says it is not here.
                if matches!(self.grab, Grab::None) && !self.run.hands_off {
                    if let Some(n) = self.index(h) {
                        self.point(n, None);
                    }
                }
            }
            Ev::Press(h, b, x, y) => self.press(h, b, x, y),
            Ev::Release(h, b, x, y) => self.release(h, b, x, y),
            // Letting go ourselves also reports this, perhaps after the next press.
            Ev::Lost if !win::captured() => self.let_go(),
            Ev::Wheel(h, d, x, y) => self.wheel(h, d, x, y),
            Ev::Key(k) => self.key_down(k),
            Ev::Char(c) => self.typed(c),
            Ev::Ime(ime) => self.ime(ime),
            _ => {}
        }
    }

    // The mouse.

    /// The pointer moved on screen `n`; if the bar is away, see whether it is being called.
    fn at_the_edge(&mut self, n: usize) {
        // What is full screen has the edge to itself: a video has buttons there, and in a game the
        // pointer goes anywhere without being seen.
        let s = &self.screens[n];
        if self.waiting(Tick::Reveal) || self.covered.contains(&s.m.id) {
            return;
        }
        if self.st.top_on(s.m.id) && !s.crowned() && self.at_top(s) {
            self.after(Tick::Reveal, 30);
        }
        if self.screens[n].side == Side::Here {
            return;
        }
        // While the bar is away, a panel in the middle of the screen hears the pointer too.
        if !self.at_edge(&self.screens[n]) {
            return;
        }
        let x = self.screens[n].point(self.last.0 - self.screens[n].m.x, 0).0;
        self.screens[n].touched(&self.st, self.motion, x);
        // On the way to a tab the pointer only passes.
        self.after(Tick::Reveal, if self.st.other.is_some() { 250 } else { 30 });
    }
    fn moved(&mut self, h: isize, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let pos = (sx, sy);
        self.last = pos;
        if self.switch_cursor.is_some() && pointer_moved(&mut self.switch_cursor, pos) && matches!(self.hover, Some((_, Slot::Sheet, _))) {
            // Re-evaluate hover if a synthetic move already cached the spot under the still cursor.
            self.hover = None;
        }
        if matches!(self.grab, Grab::Window) {
            return self.haul();
        }
        if matches!(self.grab, Grab::Sheet { .. }) {
            return self.carry_sheet();
        }
        self.at_the_edge(n);
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        match &self.grab {
            Grab::None => {
                self.point(n, Some((x, y)));
                self.point_clip();
            }
            Grab::Press { slot, place, x: px, y: py, take: Some(what), button: Button::Left, .. } => {
                if (x - px).hypot(y - py) > TAKE_DRAG {
                    let (what, slot, place, scale) = (what.clone(), *slot, *place, self.screens[n].scale);
                    self.grab = Grab::None;
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                    self.point(n, None);
                    self.take_out(what, scale);
                }
            }
            Grab::Press { slot, place, x: px, y: py, drag, button, .. } => {
                let far = (x - px).hypot(y - py);
                if *button != Button::Left {
                    return;
                }
                match (slot, drag.clone()) {
                    (Slot::Bar(Island::Apps), Some(key)) if far > APP_DRAG => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Apps), place, None);
                        self.grab = Grab::App(key, h);
                        self.drag_app(n, x);
                    }
                    (Slot::Bar(i), None) if far > ISLAND_DRAG && self.idle() => {
                        let i = *i;
                        let place = *place;
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(i), false);
                        self.feel(n, Slot::Bar(i), place, None);
                        self.grab = Grab::Island(i);
                        self.drag_island(n, i, x);
                    }
                    (Slot::Top, _) if far > ISLAND_DRAG && self.idle() => {
                        let (place, from) = (*place, *px);
                        let s = &self.screens[n];
                        let Some(sign) = crate::views::top::sign_at(&self.st, &self.gfx.shared, s.ctx, from) else { return };
                        self.hide_tip();
                        self.feel(n, Slot::Top, place, None);
                        self.point(n, None);
                        self.grab = Grab::Sign(sign);
                        self.drag_sign(n, sign, x);
                    }
                    (Slot::Pop, None) if far > WINDOW_DRAG && matches!(self.panel(), Some(What::Windows(_))) => {
                        let (place, px, py) = (*place, *px, *py);
                        let Some((Act::Window(win), r)) = self.screens[n].spot(Slot::Pop, place).map(|(s, r)| (s.act.clone(), r)) else { return };
                        let home = self.screens[n].nest(&self.st).unwrap_or_default();
                        self.feel(n, Slot::Pop, place, None);
                        self.close(false);
                        self.point(n, None);
                        // An earlier press does not count.
                        util::pressed(VK_ESCAPE);
                        self.grab = Grab::Window;
                        self.shown.cargo = Some(Cargo { win, at: self.last, grip: (px - r.x, py - r.y), home, to: None });
                        self.haul();
                    }
                    _ => {}
                }
            }
            Grab::Slide(s, r) => {
                let (s, v) = (s.clone(), along(*r, x));
                self.slide_to(&s, v);
            }
            Grab::Text(Field::Memo, slot) => {
                let slot = *slot;
                self.point_pad(n, slot, x, y, true, true);
            }
            Grab::Text(f, slot) => {
                let (f, slot) = (*f, *slot);
                self.place_caret(n, slot, f, x, true);
            }
            Grab::App(..) => self.drag_app(n, x),
            Grab::Island(i) => {
                let i = *i;
                self.drag_island(n, i, x);
            }
            Grab::Sign(s) => {
                let s = *s;
                self.drag_sign(n, s, x);
            }
            Grab::Window | Grab::Sheet { .. } => {}
        }
    }
    /// The settings are held by their head. Further down somebody only missed what they wanted to press.
    fn hold_sheet(&mut self, n: usize, x: f32, y: f32) {
        let s = &self.screens[n];
        let Some(r) = s.surface(Slot::Sheet).filter(|s| moves(&s.what)).map(|s| s.rect).filter(|r| y - r.y < HEAD) else { return };
        let twice = self
            .taps
            .replace((self.last, Instant::now()))
            .is_some_and(|(at, when)| when.elapsed() < smooth_platform::tray::double_click_time() && (at.0 - self.last.0).abs() < 4 && (at.1 - self.last.1).abs() < 4);
        if twice {
            self.taps = None;
            self.st.window = (0.0, 0.0);
            return self.sheet_stays();
        }
        win::capture(Some(s.input));
        self.grab = Grab::Sheet { grip: (x - r.x, y - r.y), from: self.last, going: false };
    }
    /// It goes along with the pointer, to another screen too.
    fn carry_sheet(&mut self) {
        let (sx, sy) = self.last;
        let Grab::Sheet { grip, from, going } = &mut self.grab else { return };
        *going |= (sx - from.0).abs().max((sy - from.1).abs()) > SHEET_DRAG;
        let (grip, true) = (*grip, *going) else { return };
        let there = util::monitor_at(sx, sy);
        let Some(p) = [&mut self.shown.panel, &mut self.shown.stays].into_iter().flatten().find(|p| moves(&p.what)) else { return };
        let Some(n) = self.screens.iter().position(|s| s.m.id == there).or(self.screens.iter().position(|s| s.m.id == p.monitor)) else { return };
        let s = &mut self.screens[n];
        if p.monitor != s.m.id {
            p.monitor = s.m.id;
            self.dirty |= topic::VIEW;
        }
        let size = crate::views::size(&self.st, &self.gfx.shared, s.ctx, &p.what);
        let (at, middle) = (s.desktop_point(sx, sy), crate::layout::middle(s.ctx, size));
        self.st.window = (at.0 - grip.0 - middle.x, at.1 - grip.1 - middle.y);
        // Kept is where it is, and not how far the pointer has gone beyond that.
        let r = crate::layout::window(&self.st, s.ctx, size, self.st.window);
        self.st.window = (r.x - middle.x, r.y - middle.y);
        let _ = s.follow_sheet(&self.st, self.motion);
    }
    /// It has been let go of, and opens there from now on.
    fn sheet_stays(&mut self) {
        let at = self.st.window;
        self.set(|c| c.general.window = at.into());
        self.dirty |= topic::VIEW;
    }

    /// The window on the pointer follows it, and where it would go is marked.
    pub fn haul(&mut self) {
        let Some(mut c) = self.shown.cargo else { return };
        // The keyboard belongs to another program, so nobody tells us about its keys.
        self.later(Tick::Haul, 60);
        if util::pressed(VK_ESCAPE) || !wins::exists(c.win) {
            win::capture(None);
            return self.let_go();
        }
        c.at = self.last;
        let (x, y) = c.at;
        let glass = |s: &crate::overlay::Overlay| {
            let (x, y) = s.point(x - s.m.x, y - s.m.y);
            s.hit(&self.st, x, y).is_some()
        };
        let back = c.home.contains(x as f32, y as f32) || self.screens.iter().any(glass);
        c.to = if back { None } else { wins::landing(c.win, x, y) };
        self.shown.cargo = Some(c);
        if self.dirty == 0 {
            // Nothing else has changed, so there is no need to look at everything.
            self.aside();
            for s in &mut self.screens {
                if s.haul(&self.st, self.motion, Some(&c), None, 0).is_err() {
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn drop_window(&mut self) {
        self.dirty |= topic::VIEW;
        let Some((win, to)) = self.shown.cargo.take().and_then(|c| Some((c.win, c.to?))) else { return };
        if wins::move_to(win, &to) {
            if !self.run.hands_off {
                wins::front(win);
            }
            self.after(Tick::Windows, 200);
        } else {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
    }

    /// The pointer is at a point of screen `n`, or has left it.
    pub fn point(&mut self, n: usize, at: Option<(f32, f32)>) {
        let win = self.screens[n].input;
        let hit = at.and_then(|(x, y)| self.screens[n].hit(&self.st, x, y)).filter(|(s, _)| self.shown.menu.is_none() || *s == Slot::Menu).map(|(s, p)| (win, s, p));
        self.pointer = at.map(|(x, y)| (win, x, y));
        let over_apps = at.filter(|(_, y)| matches!(hit, Some((_, Slot::Bar(Island::Apps), _))) && self.screens[n].on_row(&self.st, *y)).map(|(x, _)| x);
        // What grows under the pointer shrinks again when that has left it.
        if let Some(k) = self.lens.filter(|w| *w != win || over_apps.is_none()).and_then(|w| self.index(w)) {
            self.screens[k].magnify(None, self.motion);
            self.lens = None;
        }
        match over_apps {
            Some(x) if self.lens.is_some() => self.screens[n].lens_to(x),
            Some(x) => {
                self.screens[n].magnify(Some(x), self.motion);
                self.lens = Some(win);
            }
            None => {}
        }
        if hit == self.hover {
            return;
        }
        let was = std::mem::replace(&mut self.hover, hit);
        // Another surface than before: that one loses its highlight.
        if let Some((w, slot, _)) = was.filter(|w| hit.is_none_or(|h| (h.0, h.1) != (w.0, w.1))) {
            if let Some(k) = self.index(w) {
                let _ = self.screens[k].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, None));
                if let Slot::Bar(i) = slot {
                    self.screens[k].lift(&self.st, i, false, self.motion);
                }
            }
        }
        if let Some((_, slot, place)) = hit {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
            if let (Slot::Bar(i), true) = (slot, was.is_none_or(|w| (w.0, w.1) != (win, slot))) {
                self.screens[n].lift(&self.st, i, true, self.motion);
            }
        }
        let spot = hit.and_then(|(_, s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| s.clone());
        win::text_cursor(spot.as_ref().is_some_and(|s| s.role == Role::Field));
        // Pointing chooses in the switcher only after the cursor has moved.
        if let (Some(What::Switcher), Some(Act::Window(w))) = (self.panel(), spot.as_ref().map(|s| &s.act)) {
            if self.switch_cursor.is_none() {
                if let Some(i) = self.st.switch.iter().position(|x| x == w).filter(|i| *i != self.st.selected) {
                    self.st.selected = i;
                    self.dirty |= topic::VIEW;
                }
            }
        }
        self.previews(hit, spot.map(|s| (s.act, s.tip)));
    }

    /// Tooltips, and pictures of an app's windows when pointing at it.
    fn previews(&mut self, hit: Option<(isize, Slot, Option<Place>)>, spot: Option<(Act, Option<String>)>) {
        self.hide_tip();
        // Whoever has just called the bar is still looking for something, not pointing at it.
        let calling = self.revealed.is_some() && self.screens.iter().any(|s| self.at_edge(s));
        let rest = if calling { 1000 } else { 450 };
        let windows = match &spot {
            Some((Act::App(id), _)) if matches!(hit, Some((_, Slot::Bar(_), _))) => self.st.tasks.iter().find(|t| t.id == *id).filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()),
            _ => None,
        };
        if self.soft {
            let over_it = matches!(hit, Some((_, s, _)) if s == Slot::Pop || matches!(s, Slot::Bar(i) if self.panel().and_then(crate::overlay::panel_owner) == Some(i)));
            match (&windows, self.panel()) {
                (Some(a), Some(What::Windows(b))) if a == b => self.cancel(Tick::Unhover),
                // From one app to the next without waiting.
                (Some(_), Some(What::Windows(_))) => {
                    self.cancel(Tick::Unhover);
                    self.after(Tick::Tip, 60);
                }
                _ if over_it => self.cancel(Tick::Unhover),
                _ => self.after(Tick::Unhover, 260),
            }
            if windows.is_none() && spot.as_ref().is_some_and(|s| s.1.is_some()) {
                self.after(Tick::Tip, rest);
            }
        } else if self.idle() && matches!(spot, Some((Act::Open(What::Shot), _))) {
            // Long enough for a pointer that only passes by.
            self.after(Tick::Tip, 140);
        } else if windows.is_some() && self.idle() || windows.is_none() && spot.is_some_and(|s| s.1.is_some()) {
            self.after(Tick::Tip, rest);
        }
    }
    pub fn hide_tip(&mut self) {
        self.cancel(Tick::Tip);
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    /// The pointer has rested on something long enough.
    pub fn show_tip(&mut self) {
        let Some((win, slot, Some(place))) = self.hover else { return };
        let Some(n) = self.index(win) else { return };
        if !matches!(self.grab, Grab::None) || self.shown.menu.is_some() {
            return;
        }
        let Some(s) = self.screens[n].spot(slot, place).map(|s| s.0.clone()) else { return };
        let (mon, from) = (self.screens[n].m.id, self.screens[n].stem(slot, Some(place)));
        if let (Act::App(id), Slot::Bar(_)) = (&s.act, slot) {
            if self.st.tasks.iter().any(|t| t.id == *id && !t.windows.is_empty()) {
                if self.soft || self.idle() {
                    self.open_soft(What::Windows(id.clone()), mon, from);
                }
                return;
            }
        }
        if matches!(s.act, Act::Open(What::Shot)) && self.idle() {
            return self.open_soft(What::Shot, mon, from);
        }
        if let Some(t) = s.tip.filter(|t| !t.is_empty()) {
            if self.soft {
                self.close(false);
            }
            self.shown.tip = Some(Panel { what: What::Tip(t), monitor: mon, from, island: None });
            self.dirty |= topic::VIEW;
        }
    }

    fn press(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            // Any other button means "never mind".
            win::capture(None);
            return self.let_go();
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        self.point(n, Some((x, y)));
        self.hide_tip();
        self.show_focus(None);
        let hit = self.screens[n].hit(&self.st, x, y);
        if self.shown.menu.is_some() && !matches!(hit, Some((Slot::Menu, _))) {
            self.leave_menu();
            // The menu was in the way of whatever is under it: this click only closed it.
            return;
        }
        let Some((slot, place)) = hit else { return };
        let Some((spot, r)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|(s, r)| (s.clone(), r)) else {
            // On an empty part of the bar the right button still means the bar's menu.
            if self.on_bar(n, slot) && button == Button::Right {
                self.open_menu(What::Menu(Menu::Bar), self.screens[n].m.id, self.screens[n].stem(slot, None).point(x, y));
            } else {
                self.set_field(self.home_field());
                if slot == Slot::Sheet && button == Button::Left {
                    self.hold_sheet(n, x, y);
                }
            }
            return;
        };
        let place = place.unwrap();
        // A tray right-click hands focus over on release, after the click is confirmed.
        if button != Button::Right || !matches!(spot.alt, Act::TrayMenu(_)) {
            self.resume_tray_input(h);
        }
        // Using a panel that opened by itself makes it stay, and gives it the keyboard.
        if self.soft && button == Button::Left && matches!(spot.act, Act::Field(_)) {
            self.keep_open(h);
        }
        // Back from another window to one of ours that stayed open.
        if slot == Slot::Sheet && self.shown.stays.is_some() {
            // The settings are wanted again, and not what was opened next to them.
            self.close(false);
            self.keep_open(h);
        }
        if slot == Slot::Sheet && matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) && wins::foreground() != h {
            self.keep_open(h);
        }
        win::capture(Some(h));
        self.grab = match (&spot.act, button) {
            (Act::Slide(s), Button::Left) => {
                self.slide_to(s, along(r, x));
                Grab::Slide(s.clone(), r)
            }
            (Act::Field(f), Button::Left) => {
                self.set_field(Some(*f));
                if *f == Field::Memo {
                    self.point_pad(n, slot, x, y, win::held(VK_SHIFT), false);
                } else {
                    self.place_caret(n, slot, *f, x, win::held(VK_SHIFT));
                }
                Grab::Text(*f, slot)
            }
            _ => {
                if button == Button::Left && matches!(slot, Slot::Bar(_)) {
                    self.squeeze(n, slot, true);
                }
                self.feel(n, slot, place, Some((x, y)));
                Grab::Press { win: h, slot, place, label: spot.label.clone(), button, x, y, drag: spot.drag.clone(), take: spot.take.clone() }
            }
        };
    }
    /// What was pressed gives way and lights up at that point; `None` when it is let go.
    fn feel(&mut self, n: usize, slot: Slot, place: Place, at: Option<(f32, f32)>) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            s.page.press(cx, place, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y)))?;
            match s.page.spot(place).and_then(|p| p.pic.as_ref()) {
                Some(key) => s.page.poke(cx, key, if at.is_some() { Poke::Down } else { Poke::Up }),
                None => Ok(()),
            }
        });
    }
    /// A panel that has grown out of an island takes its place, but is not the bar.
    /// On the bar or the status bar, and not on a panel that has grown out of one.
    fn on_bar(&self, n: usize, slot: Slot) -> bool {
        slot == Slot::Top || matches!(slot, Slot::Bar(_)) && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(_)))
    }
    /// The glass gives way a little under the finger.
    fn squeeze(&mut self, n: usize, slot: Slot, down: bool) {
        let on = if down { self.motion.feedback() } else { self.motion.bounce() };
        let island = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(i)) if *i != Island::Apps);
        // Letting go always counts, whatever the island has become since.
        if !down || island && !self.motion.reduced {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |_, s| s.glass.press(down, on));
        }
    }

    fn release(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            self.moved(h, sx, sy);
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let monitor = self.screens[n].m.id;
        let grab = std::mem::replace(&mut self.grab, Grab::None);
        win::capture(None);
        match grab {
            Grab::Press { win, slot, place, label, button: b, .. } if win == h && b == button => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
                let hit = self.screens[n].hit(&self.st, x, y);
                let Some(spot) = self.screens[n].spot(slot, place).map(|s| s.0.clone()) else { return };
                // The page may have changed in the meantime; then this is a different button.
                if hit != Some((slot, Some(place))) || spot.label != label {
                    return;
                }
                let at = At { monitor, slot, from: self.screens[n].stem(slot, Some(place)), x, y };
                match button {
                    Button::Left => self.act(spot.act, at),
                    Button::Right => {
                        // The menu is about this one, so the card next to the results should be too.
                        if let Act::Result(i) = spot.act {
                            self.st.selected = i;
                            self.dirty |= topic::SEARCH;
                        }
                        let act = match (&spot.alt, slot) {
                            (Act::None, _) if self.on_bar(n, slot) => Act::Open(What::Menu(Menu::Bar)),
                            (Act::TrayMenu(i), _) if win::held(VK_SHIFT) => {
                                let Some(icon) = self.st.tray.get(*i) else { return };
                                let pid = smooth_platform::tray::owner_pid(icon);
                                let end = (pid != 0 && !wins::is_shell(pid)).then_some(pid);
                                Act::Open(What::Menu(Menu::Tray(end, icon.pin_key.clone())))
                            }
                            _ => spot.alt,
                        };
                        self.act(act, at);
                    }
                    Button::Middle => match spot.act {
                        Act::App(id) if slot == Slot::Bar(Island::Apps) && self.st.cfg.bar.middle_click_closes => self.act(Act::CloseApp(id), at),
                        Act::App(id) => self.act(Act::NewWindow(id), at),
                        Act::Window(w) => self.act(Act::CloseWindow(w), at),
                        _ => {}
                    },
                }
            }
            Grab::Press { slot, place, .. } => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, _) => self.drop_app(n, &id),
            Grab::Island(..) => {
                self.shown.held = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Sign(..) => self.drop_sign(),
            Grab::Window => self.drop_window(),
            Grab::Sheet { going: true, .. } => self.sheet_stays(),
            _ => {}
        }
        // What was pressed may have taken the bar off this screen.
        if let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) {
            self.point(n, Some((x, y)));
        }
    }
    /// The button was released where we could not see it.
    pub fn let_go(&mut self) {
        match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::None => {}
            Grab::Press { win, slot, place, .. } => {
                if let Some(n) = self.index(win) {
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                }
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, win) => {
                if let Some(n) = self.index(win) {
                    self.drop_app(n, &id);
                }
            }
            Grab::Island(..) => {
                self.shown.held = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Sign(..) => self.drop_sign(),
            Grab::Window => {
                self.shown.cargo = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Sheet { .. } => self.sheet_stays(),
            Grab::Text(..) => {}
        }
    }

    pub fn slide_to(&mut self, s: &Slide, v: f32) {
        // Said the other way round: how much shines through.
        let with_least = |v: f32, least: f32| (100.0 - (1.0 - least) * 100.0 * v).round() / 100.0;
        let through = |v: f32| with_least(v, Look::TINT_MIN);
        match s {
            Slide::Volume => {
                if self.st.sound.muted && v > 0.0 {
                    let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                }
                (self.st.sound.volume, self.st.sound.muted) = (v, false);
                let _ = self.to.audio.send(audio::Cmd::Volume(v));
                self.dirty |= topic::SOUND;
            }
            Slide::App(exe) => {
                for x in self.st.sound.sessions.iter_mut().filter(|x| x.exe == *exe) {
                    x.volume = v;
                }
                let _ = self.to.audio.send(audio::Cmd::Session(exe.clone(), v));
                self.dirty |= topic::SOUND;
            }
            Slide::Brightness(m) => {
                for x in self.st.screens.iter_mut().filter(|x| x.monitor == *m) {
                    x.level = v;
                }
                let _ = self.to.light.send(smooth_platform::power::Cmd::Set(*m, v));
                self.dirty |= topic::SOUND;
            }
            Slide::Seek => {
                if let Some(t) = &mut self.st.track {
                    (t.position, t.at) = (t.duration * v as f64, Instant::now());
                    self.dirty |= topic::MEDIA;
                }
            }
            Slide::Big => self.tile_big(BIG_MIN + (BIG_MAX - BIG_MIN) * v),
            Slide::Gap => self.set(|c| c.tiles.set_gap((TilesCfg::GAP_MAX as f32 * v).round() as u32)),
            Slide::Edge => self.set(|c| c.tiles.edge = Some((TilesCfg::GAP_MAX as f32 * v).round() as u32)),
            Slide::Line => self.set(|c| c.tiles.outline_part = ((TilesCfg::LINE_LEAST + (1.0 - TilesCfg::LINE_LEAST) * v) * 100.0).round() / 100.0),
            Slide::LineWidth => self.set(|c| c.tiles.outline_width = (1.0 + (TilesCfg::LINE_MAX - 1.0) * v).round()),
            Slide::Mic | Slide::Ears => self.discord_level(s, v),
            Slide::Tint => self.set(|c| c.look.tint = through(v)),
            Slide::Panels => self.set(|c| c.look.panels = with_least(v, c.look.panels_least())),
            Slide::TopTint => self.set(|c| c.status.tint = through(v)),
            Slide::IslesTint => self.set(|c| c.status.isles_tint = through(v)),
            Slide::TopHeight => self.set(|c| c.status.height = (StatusBar::HEIGHT_MIN + (StatusBar::HEIGHT_MAX - StatusBar::HEIGHT_MIN) * v).round()),
            Slide::IconSize => self.set(|c| c.bar.icon_size = (Bar::ICON_SIZE_MIN + (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN) * v).round()),
        }
    }
    fn slide_end(&mut self, s: &Slide) {
        // A song is moved once, when the finger lifts.
        if let (Slide::Seek, Some(t)) = (s, &self.st.track) {
            let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(t.position));
        }
    }

    fn drag_app(&mut self, n: usize, x: f32) {
        let Grab::App(id, _) = &self.grab else { return };
        let id = id.clone();
        let scale = self.screens[n].scale;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| {
            s.page.held = Some(id.clone());
            s.page.carry(&id, x - s.rect.x, scale)
        });
        // The others make room.
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return };
        let centres: Vec<(String, f32)> = s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone()?, p.r.cx() + s.rect.x))).collect();
        let Some(from) = centres.iter().position(|c| c.0 == id) else { return };
        let to = drop_index(&centres.iter().map(|c| c.1).collect::<Vec<_>>(), from, x);
        if to != from {
            let place = |st: &State, k: &str| st.order.iter().position(|o| o == k);
            if let (Some(a), Some(b)) = (place(&self.st, &id), place(&self.st, &centres[to].0)) {
                move_item(&mut self.st.order, a, b);
                self.windows();
            }
        }
    }
    fn drop_app(&mut self, n: usize, _id: &str) {
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| s.page.held = None);
        self.dirty |= topic::APPS;
        let pins: Vec<String> = self.st.order.iter().filter(|o| self.st.pins().contains(o)).cloned().collect();
        if pins != self.st.pins() {
            self.set(|c| c.bar.pins = Some(pins));
        }
    }
    fn drag_island(&mut self, n: usize, i: Island, x: f32) {
        self.shown.held = Some((i, x));
        self.dirty |= topic::VIEW;
        // The first island to the right of the pointer comes after it.
        let next = self.screens[n].bar.iter().filter(|b| b.0 != i && b.1.rect.cx() > x).min_by(|a, b| a.1.rect.x.total_cmp(&b.1.rect.x)).map(|b| b.0);
        let mut order = self.st.cfg.bar.order.clone();
        order.retain(|o| *o != i);
        let at = next.and_then(|k| order.iter().position(|o| *o == k)).unwrap_or(order.len());
        order.insert(at, i);
        if order != self.st.cfg.bar.order {
            self.set(|c| c.bar.order = order);
        }
    }

    /// The sign follows the pointer, and the others make room for it.
    fn drag_sign(&mut self, n: usize, s: Sign, x: f32) {
        let ctx = self.screens[n].ctx;
        let signs = crate::views::top::put(&self.st, &self.gfx.shared, ctx, s, x);
        self.st.held_sign = Some((s, ctx.monitor, x));
        if signs != self.st.cfg.status.signs {
            self.set(|c| c.status.signs = signs);
        }
        self.paint_top(n);
    }
    fn drop_sign(&mut self) {
        self.st.held_sign = None;
        (0..self.screens.len()).for_each(|n| self.paint_top(n));
    }
    /// Only that, and at once.
    fn paint_top(&mut self, n: usize) {
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Top, |cx, s| s.repaint(cx));
        self.go_on();
    }

    fn wheel(&mut self, h: isize, delta: i32, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let Some((slot, place)) = self.screens[n].hit(&self.st, x, y) else { return };
        let island = match self.screens[n].surface(slot).map(|s| &s.what) {
            Some(What::Island(i)) => Some(*i),
            Some(What::Top) => Some(Island::Status),
            _ => None,
        };
        // The large sliders go up and down with it. Small ones are on pages, which it moves.
        if let Some((Act::Slide(s), v)) = place.and_then(|p| self.screens[n].spot(slot, p)).filter(|(s, _)| s.r.h > 36.0).map(|(s, _)| (s.act.clone(), s.value)) {
            self.slide_to(&s, (v + delta as f32 / 120.0 * 0.04).clamp(0.0, 1.0));
            return self.slide_end(&s);
        }
        let app = match place.filter(|_| island == Some(Island::Apps) && self.st.cfg.bar.wheel_on_apps).and_then(|p| self.screens[n].spot(slot, p)) {
            Some((Spot { act: Act::App(id), .. }, _)) => Some(id.clone()),
            _ => None,
        };
        // It goes on with the same app as long as the pointer stays, whatever the bar moves under it in the meantime.
        let before = self.turned.take().filter(|t| t.at == (sx, sy) && t.when.elapsed() < Duration::from_secs(1));
        if before.is_some() || app.is_some() || matches!(island, Some(Island::Status)) {
            let mut t = before.unwrap_or(Turned { part: 0, app, at: (sx, sy), when: Instant::now() });
            // Fine wheels send many small steps.
            t.part += delta;
            let steps = t.part / 60;
            t.part -= steps * 60;
            t.when = Instant::now();
            match t.app.clone() {
                _ if steps == 0 => {}
                Some(id) => self.app_volume(id, steps),
                None => self.volume(steps),
            }
            self.turned = Some(t);
            return;
        }
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.scroll(cx, &what, -delta as f32 / 120.0 * NOTCH, (x - s.rect.x, y - s.rect.y))
        });
        self.hover = None;
        self.point(n, Some((x, y)));
        self.point_clip();
    }
    /// Louder or quieter, and show how much.
    pub fn volume(&mut self, steps: i32) {
        let _ = self.to.audio.send(audio::Cmd::Step(steps));
        self.st.sound.volume = (self.st.sound.volume + steps as f32 / 100.0).clamp(0.0, 1.0);
        if steps > 0 {
            self.st.sound.muted = false;
        }
        self.volume_shown(None);
    }
    /// The same for one app alone. How loud it is then is up to the answer, `Msg::Heard`.
    fn app_volume(&mut self, id: String, steps: i32) {
        let st = &self.st;
        let its = st.tasks.iter().find(|t| t.id == id).map_or(&[][..], |t| &t.windows);
        let mut w = audio::Whose { id: id.clone(), ..Default::default() };
        for x in &st.wins {
            if !its.contains(&x.hwnd) {
                w.others.push(x.pid);
                continue;
            }
            w.exes.push(x.exe.clone());
            // The desktop has started nearly everything.
            if !wins::is_shell(x.pid) {
                w.own.push(x.pid);
            }
        }
        // It may play without a window.
        w.exes.extend(st.app(&id).map(|a| a.target.clone()).filter(|t| !t.is_empty()));
        let _ = self.to.audio.send(audio::Cmd::App(w, steps));
    }
    /// Let the bar show how loud it is: this app, or else everything.
    pub fn volume_shown(&mut self, of: Option<audio::Heard>) {
        self.st.volume_of = of;
        self.st.volume_until = Some(Instant::now() + Duration::from_millis(1500));
        self.dirty |= topic::SOUND | topic::LIVE;
    }

    // Text.

    /// The field that has the caret when nothing else does.
    fn home_field(&self) -> Option<Field> {
        match self.panel()? {
            What::Start => Some(Field::Search),
            What::Clips => Some(Field::Clips),
            What::Memos => Some(Field::Memo),
            _ => None,
        }
    }
    fn composing(&self) -> bool {
        self.st.field == Some(Field::Memo) && self.st.memos.pad.composing() || self.st.field.and_then(|f| self.st.drafts.get(&f)).is_some_and(TextBox::composing)
    }
    fn cancel_ime(&mut self) {
        if self.st.memos.pad.preedit.take().is_some() {
            self.dirty |= topic::EDIT;
        }
        if let Some(f) = self.st.field {
            if let Some(t) = self.st.drafts.get_mut(&f) {
                if t.preedit.take().is_some() {
                    self.dirty |= topic::EDIT;
                }
            }
        }
        if let Some((n, _)) = self.front() {
            win::cancel_ime(self.screens[n].input);
        }
    }
    pub fn set_field(&mut self, f: Option<Field>) {
        if self.st.field == f {
            return;
        }
        self.cancel_ime();
        self.commit_field();
        self.st.field = f;
        if let Some(f) = f {
            self.st.drafts.entry(f).or_default();
        }
        self.dirty |= topic::EDIT;
    }
    fn place_caret(&mut self, n: usize, slot: Slot, f: Field, x: f32, select: bool) {
        if self.composing() {
            self.cancel_ime();
        }
        let Some((left, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.x + s.rect.x, q))) else { return };
        let sh = self.gfx.shared.clone();
        let Some(t) = self.st.drafts.get_mut(&f) else { return };
        let shown = if f.secret() { "•".repeat(t.len()) } else { t.text.clone() };
        t.place(sh.char_at(&shown, size, 400, x - left), select);
        self.dirty |= topic::EDIT;
    }
    /// Typing into a field; `true` when it changed the text.
    fn edit_key(&mut self, f: Field, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let host = self.link_host();
        let t = self.st.drafts.entry(f).or_default();
        let before = t.text.clone();
        match k {
            VK_LEFT => t.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => t.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => t.go(Move::Start, shift),
            VK_END => t.go(Move::End, shift),
            VK_BACK => t.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => t.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => t.select_all(),
            VK_C | VK_X | VK_INSERT if ctrl => {
                let s = t.selected();
                // A password is never copied out.
                if !s.is_empty() && !f.secret() {
                    // What the clipboard would not take stays where it is.
                    if clipboard::write(host, &clipboard::Clip::Text(s)) && k == VK_X {
                        t.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::paste(host) {
                    t.insert(&s);
                    // So that is what it was.
                    if f.secret() && self.st.stash.forget(&s) {
                        self.forget_pictures(vec![]);
                    }
                }
            }
            _ => return false,
        }
        self.dirty |= topic::EDIT;
        self.st.drafts[&f].text != before
    }
    pub fn ime(&mut self, ime: win::Ime) {
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        if f == Field::Memo {
            return self.pad_ime(ime);
        }
        match ime {
            win::Ime::Preedit(s, cursor) => {
                self.st.drafts.entry(f).or_default().set_preedit(&s, cursor);
                self.dirty |= topic::EDIT;
            }
            win::Ime::Commit(s) => {
                let changed = !s.is_empty();
                self.st.drafts.entry(f).or_default().commit_preedit(&s);
                self.dirty |= topic::EDIT;
                if changed {
                    self.edited(f);
                }
            }
            win::Ime::End => {
                if let Some(t) = self.st.drafts.get_mut(&f) {
                    if t.preedit.take().is_some() {
                        self.dirty |= topic::EDIT;
                    }
                }
            }
        }
    }
    pub fn typed(&mut self, c: char) {
        if self.key_used || c.is_control() || win::held(VK_CONTROL) && !win::held(VK_MENU) {
            return;
        }
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        if f == Field::Memo {
            return self.pad_typed(c.encode_utf8(&mut [0; 4]));
        }
        self.st.drafts.entry(f).or_default().insert(c.encode_utf8(&mut [0; 4]));
        self.dirty |= topic::EDIT;
        self.edited(f);
    }
    /// The text of a field is different now.
    pub fn edited(&mut self, f: Field) {
        match f {
            Field::Search => {
                let q = self.st.draft(f).to_string();
                crate::search::typed(&mut self.st, &q);
                self.later(Tick::Files, 120);
                self.dirty |= topic::SEARCH;
            }
            Field::Town => self.later(Tick::Towns, 350),
            Field::MailAddress | Field::MailServer | Field::MailUser | Field::MailKey => self.mail_edited(f),
            Field::Filter => self.filter_switcher(),
            Field::Clips => self.first_clip(),
            Field::Memos => self.first_memo(),
            Field::PhoneFind | Field::PhoneSay => self.dirty |= topic::PHONE,
            _ => {}
        }
    }

    // The keyboard.

    fn key_down(&mut self, k: u16) {
        let k = VIRTUAL_KEY(k);
        self.key_used = false;
        if self.composing() {
            return;
        }
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if self.shown.panel.is_none() && self.shown.menu.is_none() {
            return;
        }
        let menu = self.shown.menu.is_some();
        let searching = self.panel() == Some(&What::Start) && !self.st.draft(Field::Search).trim().is_empty();
        match k {
            VK_ESCAPE if menu => return self.leave_menu(),
            VK_ESCAPE => {
                match self.st.field {
                    Some(f) if !self.st.draft(f).is_empty() && matches!(f, Field::Search | Field::Filter | Field::Clips | Field::Memos | Field::PhoneFind | Field::Setting) => {
                        if f == Field::Search {
                            self.keep_sum();
                        }
                        self.st.drafts.insert(f, TextBox::default());
                        self.dirty |= topic::EDIT;
                        self.edited(f);
                    }
                    Some(f) if f.secret() && (f == Field::WifiPassword || !self.st.draft(f).is_empty()) => {
                        self.set_field(None);
                        self.forget_password();
                        self.dirty |= topic::VIEW;
                    }
                    Some(Field::Todo) if self.st.editing.is_some() => self.stop_editing(),
                    Some(Field::Book) => self.stop_naming(),
                    // From all apps back to those that are pinned.
                    _ if self.panel() == Some(&What::Start) && self.st.start != Shows::Pins => self.act(Act::Start(Shows::Pins), self.keyboard()),
                    _ => self.shut(true),
                }
                return;
            }
            _ if self.clips_key(k, ctrl) => return,
            _ if self.memo_key(k, ctrl, shift) => return,
            _ if self.mail_key(k, ctrl) => return,
            _ if self.phone_key(k, ctrl) => return,
            VK_TAB => return self.step(if shift { -1 } else { 1 }),
            VK_UP | VK_DOWN if menu => return self.step(if k == VK_UP { -1 } else { 1 }),
            VK_UP | VK_DOWN if searching && self.focus.is_none() => {
                let n = self.st.results.len().min(crate::views::start::ROWS);
                if n > 0 {
                    self.st.selected = (self.st.selected + if k == VK_UP { n - 1 } else { 1 }) % n;
                    self.dirty |= topic::SEARCH;
                }
                return;
            }
            VK_RETURN if self.focus.is_none() => {
                if searching {
                    let hit = self.st.results.get(self.st.selected).cloned();
                    if let Some(h) = hit {
                        let admin = h.more.iter().find(|m| ctrl && matches!(m.2, Act::Admin(_))).map(|m| m.2.clone());
                        self.act(admin.unwrap_or(h.act), self.keyboard());
                    }
                } else if let Some(f) = self.st.field {
                    self.submit(f);
                } else if let Some(What::Welcome(n)) = self.panel() {
                    let next = if *n < 2 { Act::Open(What::Welcome(n + 1)) } else { Act::Close };
                    self.act(next, self.keyboard());
                } else if self.panel() == Some(&What::Desk) {
                    self.act(Act::Desk(OnDesk::Open), self.keyboard());
                } else if self.panel() == Some(&What::Tiles) && !self.st.tiles.floor.on {
                    self.act(Act::Tile(OnTile::Turn), self.keyboard());
                }
                return;
            }
            VK_RETURN | VK_SPACE if self.focus.is_some() => {
                self.key_used = true;
                return self.press_focus(false);
            }
            VK_APPS | VK_F10 if (k == VK_APPS || shift) && !menu => return self.press_focus(true),
            _ => {}
        }
        if let (Some(f), None) = (self.st.field, self.focus) {
            if self.edit_key(f, k, ctrl, shift) {
                self.edited(f);
            }
            if !matches!(k, VK_UP | VK_DOWN) {
                return;
            }
        }
        match k {
            VK_LEFT | VK_RIGHT if self.nudge(k == VK_RIGHT) => {}
            VK_LEFT => self.go(-1.0, 0.0),
            VK_RIGHT => self.go(1.0, 0.0),
            VK_UP => self.go(0.0, -1.0),
            VK_DOWN => self.go(0.0, 1.0),
            _ => {}
        }
    }
    /// An action started from the keyboard happens on the open panel.
    pub fn keyboard(&self) -> At {
        let monitor = self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor);
        let from = self.screen(monitor).map_or(Stem::default(), |s| s.stem(Slot::Bar(Island::Status), None));
        At { monitor, slot: Slot::Pop, from, x: from.at.cx(), y: from.at.y }
    }
    /// The surface that has the keyboard.
    pub fn front(&self) -> Option<(usize, Slot)> {
        let p = self.shown.menu.as_ref().or(self.shown.panel.as_ref())?;
        let n = self.screens.iter().position(|s| s.m.id == p.monitor)?;
        let slot = [Slot::Menu, Slot::Sheet, Slot::Pop].into_iter().find(|s| self.screens[n].surface(*s).is_some());
        Some((n, slot.or_else(|| crate::overlay::grows_from(&self.st, p).map(Slot::Bar))?))
    }
    /// Move the focus along the reading order.
    fn step(&mut self, by: isize) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all = s.page.order();
        if all.is_empty() {
            return;
        }
        let now = self.focus.filter(|f| f.1 == slot).and_then(|f| all.iter().position(|p| *p == f.2));
        let next = match now {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            // From a field to what comes after it.
            None => {
                let field = self.st.field.and_then(|f| all.iter().position(|p| matches!(s.page.spot(*p).map(|s| &s.act), Some(Act::Field(g)) if *g == f)));
                field.map_or(0, |i| (i + 1) % all.len())
            }
        };
        self.focus_on(n, slot, all[next]);
    }
    /// Move the focus to the nearest place in a direction.
    fn go(&mut self, dx: f32, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all: Vec<(Place, Rect)> = s.page.order().into_iter().filter_map(|p| Some((p, s.page.place(p)?))).collect();
        let here = match self.focus.filter(|f| f.1 == slot).and_then(|f| s.page.place(f.2)) {
            Some(r) => r,
            None => match self.st.field.and_then(|f| s.page.edit(f)) {
                Some((r, _)) => r,
                None => return self.step(1),
            },
        };
        let best = all
            .into_iter()
            .filter_map(|(p, r)| {
                let (ox, oy) = (r.cx() - here.cx(), r.cy() - here.cy());
                let (along, across) = if dx != 0.0 { (ox * dx, (oy.abs() - (r.h + here.h) / 2.0).max(0.0)) } else { (oy * dy, (ox.abs() - (r.w + here.w) / 2.0).max(0.0)) };
                let edge = if dx != 0.0 { along - (r.w + here.w) / 2.0 } else { along - (r.h + here.h) / 2.0 };
                (edge > -4.0 && along > 1.0).then(|| (p, edge.max(0.0) + across * 3.0 + if dx != 0.0 { oy.abs() } else { ox.abs() } * 0.2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((p, _)) = best {
            self.focus_on(n, slot, p);
        }
    }
    fn focus_on(&mut self, n: usize, slot: Slot, p: Place) {
        let act = self.screens[n].spot(slot, p).map(|s| s.0.act.clone());
        if let Some(Act::Field(f)) = act {
            // A field shows its own caret.
            self.show_focus(None);
            self.set_field(Some(f));
            return;
        }
        if self.st.field.is_some() && self.st.field != self.home_field() {
            self.set_field(None);
        }
        self.show_focus(Some((self.screens[n].input, slot, p)));
    }
    pub fn show_focus(&mut self, f: Option<(isize, Slot, Place)>) {
        if f.is_none() && self.focus.is_none() {
            return;
        }
        if let Some((w, slot, _)) = self.focus.filter(|o| f.is_none_or(|n| (n.0, n.1) != (o.0, o.1))) {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), None));
            }
        }
        self.focus = f;
        if let Some((w, slot, p)) = f {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), Some(p)));
                self.focus_name = self.screens[n].spot(slot, p).map(|s| s.0.label.clone()).unwrap_or_default();
            }
        }
        crate::uia::focused(self);
    }
    fn press_focus(&mut self, menu: bool) {
        let Some((w, slot, p)) = self.focus else { return };
        let Some(n) = self.index(w) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, p).map(|(s, r)| (s.clone(), r)) else { return };
        // Shift+F10 opens the normal menu, never the Shift+right click action (End task).
        let act = if menu { s.alt } else { s.act };
        let (x, y) = if matches!(act, Act::Tray(_) | Act::TrayMenu(_)) { r.center_point() } else { (r.x, r.bottom()) };
        self.act(act, At { monitor: self.screens[n].m.id, slot, from: self.screens[n].stem(slot, Some(p)), x, y });
    }
    /// Left and right change a slider, by a pixel where it is about those. The other arrow keys leave it.
    fn nudge(&mut self, more: bool) -> bool {
        let Some((w, slot, p)) = self.focus else { return false };
        let Some(n) = self.index(w) else { return false };
        let Some((Act::Slide(s), v)) = self.screens[n].spot(slot, p).map(|(s, _)| (s.act.clone(), s.value)) else { return false };
        let by = match s {
            Slide::Gap | Slide::Edge => 1.0 / TilesCfg::GAP_MAX as f32,
            Slide::LineWidth => 1.0 / (TilesCfg::LINE_MAX - 1.0),
            Slide::TopHeight => 1.0 / (StatusBar::HEIGHT_MAX - StatusBar::HEIGHT_MIN),
            Slide::IconSize => 1.0 / (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN),
            _ => 0.05,
        };
        self.slide_to(&s, if more { v + by } else { v - by }.clamp(0.0, 1.0));
        self.slide_end(&s);
        true
    }
    /// After repainting: places have new numbers or are gone, and pages may be new.
    pub fn check_focus(&mut self) {
        // A list changed under its chrome: a place kept by number would be another control.
        let swapped: Vec<(isize, Slot)> = self.screens.iter_mut().flat_map(|s| s.swapped().into_iter().map(move |slot| (s.input, slot))).collect();
        if let Some((w, slot, p)) = self.focus.filter(|f| swapped.contains(&(f.0, f.1))) {
            // The tab that was pressed is still there, and the keyboard goes on from it.
            let name = self.index(w).and_then(|n| self.screens[n].spot(slot, p)).map(|s| s.0.label.as_str());
            if name != Some(self.focus_name.as_str()) {
                self.show_focus(None);
            }
        }
        if self.hover.is_some_and(|h| swapped.contains(&(h.0, h.1))) {
            self.hover = None;
        }
        if std::mem::take(&mut self.focus_tray) && self.panel() == Some(&What::Quick(Quick::Main)) && self.shown.menu.is_none() {
            if let Some((n, slot)) = self.front() {
                let p = self.screens[n].surface(slot).and_then(|s| first_tray(s.page.order().into_iter().filter_map(|p| Some((p, &s.page.spot(p)?.act)))));
                if let Some(p) = p {
                    self.focus_on(n, slot, p);
                }
            }
        } else if let Some((w, slot, p)) = self.focus {
            let there = self.index(w).is_some_and(|n| self.screens[n].spot(slot, p).is_some());
            self.show_focus(there.then_some((w, slot, p)));
        }
        if let (Some((w, x, y)), Grab::None) = (self.pointer, &self.grab) {
            if let Some(n) = self.index(w) {
                let over = self.hover;
                let hit = self.screens[n].hit(&self.st, x, y).map(|(s, p)| (w, s, p));
                if hit == over {
                    if let Some((_, slot, place)) = over {
                        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
                    }
                } else {
                    self.point(n, Some((x, y)));
                }
            }
        }
        self.tell_caret();
    }
    /// Input methods open their windows next to the caret.
    pub fn tell_caret(&self) {
        if self.st.field.is_some() {
            if let Some((n, slot)) = self.front() {
                let s = &self.screens[n];
                if let Some(r) = s.surface(slot).and_then(|f| Some(f.page.caret()?.offset(f.rect.x, f.rect.y))) {
                    let r = crate::surface::px(r, s.scale);
                    win::caret(s.input, r.x as i32 - s.input_bounds.0, r.y as i32 - s.input_bounds.1, r.h as i32);
                }
            }
        }
    }

    // Keys pressed anywhere, from the hook.

    pub fn key(&mut self, k: keys::Key) {
        use keys::Key;
        match k {
            Key::Does(d, n) => self.does(d, n),
            Key::Holds(h) => self.holding(h),
            Key::Heard(c) => self.heard(c),
            Key::VolumeUp => self.volume(2),
            Key::VolumeDown => self.volume(-2),
            Key::Mute => {
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.st.sound.muted ^= true;
                self.volume_shown(None);
            }
            Key::Switch(back) => {
                if self.st.switch.is_empty() {
                    self.windows();
                    let stacked: Vec<isize> = self.st.wins.iter().map(|w| w.hwnd).collect();
                    self.switch_all = smooth_core::tasks::by_use(&stacked, &self.recent);
                    self.st.switch = self.switch_all.clone();
                    self.st.selected = 0;
                    self.st.drafts.remove(&Field::Filter);
                    // A quick press switches at once, without showing anything.
                    self.after(Tick::Switcher, 90);
                }
                self.choose(if back { -1 } else { 1 });
            }
            Key::Native(k, shift) => self.native(VIRTUAL_KEY(k), shift),
            Key::Win(on) => self.win_held(on),
            Key::SwitchKey(k) => self.switch_key(VIRTUAL_KEY(k)),
            Key::SwitchDone => {
                let to = self.st.switch.get(self.st.selected).copied();
                self.end_switch(to.is_none());
                if let Some(h) = to {
                    wins::activate(h);
                }
            }
        }
    }
    /// What Windows does with Win and a letter. Only asked for when Windows did not get to see the keys.
    fn native(&mut self, k: VIRTUAL_KEY, shift: bool) {
        let program = match k {
            VK_L => return util::session::lock(),
            VK_UP | VK_DOWN => return wins::resize(wins::foreground(), k == VK_UP),
            VK_S if shift => "ms-screenclip:",
            VK_G => "ms-gamebar:",
            VK_I => "ms-settings:",
            VK_P => "DisplaySwitch.exe",
            VK_E => "explorer.exe",
            VK_R => {
                self.close(false);
                return util::thread("run", || {
                    taskbar::run_dialog();
                });
            }
            VK_D | VK_M => return self.show_desktop(),
            _ => return,
        };
        self.close(false);
        util::thread("open", move || {
            util::run(program, "", false);
        });
    }
    fn choose(&mut self, by: isize) {
        let n = self.st.switch.len();
        if n > 0 {
            self.st.selected = (self.st.selected as isize + by).rem_euclid(n as isize) as usize;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_switcher(&mut self) {
        if keys::SWITCHING.load(Relaxed) && !self.switch_all.is_empty() {
            self.open(What::Switcher, Some(self.here()), None);
        }
    }
    fn end_switch(&mut self, back: bool) {
        if self.panel() == Some(&What::Switcher) {
            self.close(back);
        } else {
            self.clear_switch();
        }
    }
    pub fn clear_switch(&mut self) {
        self.cancel(Tick::Switcher);
        keys::SWITCHING.store(false, Relaxed);
        self.st.switch.clear();
        self.switch_all.clear();
    }
    fn switch_key(&mut self, k: VIRTUAL_KEY) {
        let filter = !self.st.draft(Field::Filter).is_empty();
        match k {
            VK_ESCAPE => return self.end_switch(true),
            VK_LEFT => return self.choose(-1),
            VK_RIGHT => return self.choose(1),
            VK_UP | VK_DOWN if self.st.cfg.general.alt_tab_shows == AltTab::List => return self.choose(if k == VK_UP { -1 } else { 1 }),
            VK_UP | VK_DOWN => return self.go_switcher(if k == VK_UP { -1.0 } else { 1.0 }),
            VK_DELETE => {
                if let Some(h) = self.st.switch.get(self.st.selected).copied() {
                    wins::close(h);
                    self.st.wins.retain(|x| x.hwnd != h);
                    self.st.switch.retain(|x| *x != h);
                    self.switch_all.retain(|x| *x != h);
                    self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                    self.dirty |= topic::ALL;
                }
                return;
            }
            VK_RETURN => return self.key(keys::Key::SwitchDone),
            VIRTUAL_KEY(0x31..=0x39) if !filter => {
                let i = (k.0 - VK_1.0) as usize;
                if i < self.st.switch.len() {
                    self.st.selected = i;
                    self.key(keys::Key::SwitchDone);
                }
                return;
            }
            VK_BACK => self.st.drafts.entry(Field::Filter).or_default().delete(Move::Left),
            _ => {
                let c = unsafe { char::from_u32(MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) & 0xffff) };
                let Some(c) = c.filter(|c| c.is_alphanumeric() || *c == ' ') else { return };
                self.st.drafts.entry(Field::Filter).or_default().insert(&c.to_lowercase().to_string());
            }
        }
        self.filter_switcher();
    }
    /// One row up or down.
    fn go_switcher(&mut self, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let Some(here) = s.page.out.spots.get(self.st.selected).map(|s| s.r) else { return };
        let best = s.page.out.spots.iter().enumerate().filter(|(_, s)| (s.r.y - here.y) * dy > 1.0).min_by(|a, b| {
            let d = |r: &Rect| (r.y - here.y).abs() * 10.0 + (r.cx() - here.cx()).abs();
            d(&a.1.r).total_cmp(&d(&b.1.r))
        });
        if let Some((i, _)) = best {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }
    fn filter_switcher(&mut self) {
        let q = self.st.draft(Field::Filter).trim().to_string();
        let st = &self.st;
        let fits = |h: &isize| {
            let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) else { return false };
            let app = st.owner.get(h).map(|o| st.app_name(o)).unwrap_or_default();
            q.is_empty() || smooth_core::search::score(&q, &app).max(smooth_core::search::score(&q, &w.title)).is_some()
        };
        let v: Vec<isize> = self.switch_all.iter().filter(|h| fits(h)).copied().collect();
        self.st.switch = v;
        self.st.selected = 0;
        self.dirty |= topic::VIEW | topic::EDIT;
        if self.waiting(Tick::Switcher) {
            self.later(Tick::Switcher, 0);
        }
    }

    /// Put a panel that opened by itself under the user's control.
    fn keep_open(&mut self, h: isize) {
        self.soft = false;
        self.cancel(Tick::Unhover);
        if !self.run.hands_off {
            let front = wins::foreground();
            if !self.screens.iter().any(|s| s.input == front) {
                self.before = front;
            }
            win::focus(h);
        }
    }

    // Dragging from other programs.

    pub fn dragged(&mut self, h: isize, at: Option<(i32, i32)>) {
        let Some(n) = self.index(h) else { return };
        match at {
            Some((sx, sy)) => {
                self.last = (sx, sy);
                self.at_the_edge(n);
                let (x, y) = self.screens[n].desktop_point(sx, sy);
                let on = self.screens[n].hit(&self.st, x, y).map(|h| h.0).filter(|s| matches!(s, Slot::Bar(Island::Status) | Slot::Top));
                if let Some(slot) = on.filter(|_| self.idle() && self.st.cfg.home.stash) {
                    self.st.tab = Tab::Stash;
                    let (m, from) = (self.screens[n].m.id, self.screens[n].stem(slot, None));
                    let from = if slot == Slot::Top { from.point(x, y) } else { from };
                    self.open_soft(What::Home, m, from);
                }
                self.cancel(Tick::Unhover);
            }
            None => self.after(Tick::Unhover, 350),
        }
    }
    pub fn dropped(&mut self, _h: isize, files: Vec<String>, text: Option<String>) {
        use smooth_core::stash::StashKind;
        if !files.is_empty() {
            self.keep(StashKind::Files(files));
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            self.keep(StashKind::Text(t));
        }
        self.after(Tick::Unhover, 1200);
    }
    /// Asked for by a screen reader.
    pub fn asked(&mut self, h: isize, id: usize, what: Ask) {
        let Some((slot, place)) = crate::uia::decode(id) else { return };
        let Some(n) = self.index(h) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        match (what, &s.act) {
            (Ask::Focus, _) => self.focus_on(n, slot, place),
            (Ask::Value(v), Act::Slide(x)) => {
                self.slide_to(x, v);
                self.slide_end(x);
            }
            (Ask::Text(t), Act::Field(Field::Memo)) => {
                self.set_field(Some(Field::Memo));
                self.st.memos.pad.select_all();
                self.pad_typed(&t);
            }
            (Ask::Text(t), Act::Field(f)) => {
                self.set_field(Some(*f));
                self.st.drafts.insert(*f, TextBox::new(&t));
                self.dirty |= topic::EDIT;
                self.edited(*f);
            }
            _ => self.act(s.act, At { monitor: self.screens[n].m.id, slot, from: self.screens[n].stem(slot, Some(place)), x: r.x, y: r.bottom() }),
        }
    }

    /// Beside the pointer, far enough for its shadow not to change the colour being picked.
    pub fn cursor_tip(&mut self, text: String, x: i32, y: i32) {
        let id = util::monitor_at(x, y);
        let Some(s) = self.screens.iter().find(|s| s.m.id == id) else { return };
        let (ux, uy) = s.point(x - s.m.x, y - s.m.y);
        let side = if ux + 180.0 > s.ctx.w { -90.0 } else { 90.0 };
        self.shown.picker = Some(Panel { what: What::Tip(text), monitor: id, from: rect(ux + side - 20.0, uy + 10.0, 40.0, 20.0).into(), island: None });
        self.dirty |= topic::VIEW;
    }
}

fn first_tray<'a>(mut spots: impl Iterator<Item = (Place, &'a Act)>) -> Option<Place> {
    spots.find_map(|(p, a)| matches!(a, Act::Tray(_)).then_some(p))
}

/// What a key for a panel does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Open,
    Close,
    /// What is open is on another screen than the pointer.
    Move,
}
/// `open`: the panel that is open and its screen. `any`: the key closes every panel, not only its own.
pub fn answer(open: Option<(&What, isize)>, key: &What, here: isize, any: bool) -> Answer {
    match open {
        Some((w, _)) if !any && w != key => Answer::Open,
        Some((_, screen)) if screen == here => Answer::Close,
        Some(_) => Answer::Move,
        None => Answer::Open,
    }
}

fn pointer_moved(origin: &mut Option<(i32, i32)>, at: (i32, i32)) -> bool {
    match *origin {
        Some(start) if (at.0 - start.0).abs().max((at.1 - start.1).abs()) <= 4 => false,
        Some(_) => {
            *origin = None;
            true
        }
        None => true,
    }
}

/// How far along a slider a point is.
fn along(r: Rect, x: f32) -> f32 {
    ((x - r.x) / r.w).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slider_ends_where_the_pointer_is() {
        assert_eq!([0.0, 10.0, 125.0, 240.0, 300.0].map(|x| along(rect(10.0, 0.0, 230.0, 30.0), x)), [0.0, 0.0, 0.5, 1.0, 1.0]);
    }

    #[test]
    fn win_b_skips_controls_and_hidden_icons() {
        let controls = [(Place::Chrome(0), &Act::Wifi(true))];
        assert_eq!(first_tray(controls.into_iter()), None);
        let icons = [(Place::Chrome(1), &Act::Tray(3)), (Place::Chrome(2), &Act::Tray(6))];
        assert_eq!(first_tray(controls.into_iter().chain(icons)), Some(Place::Chrome(1)));
    }

    #[test]
    fn a_key_opens_its_panel_where_the_pointer_is() {
        let (start, home, clips) = (What::Start, What::Home, What::Clips);
        assert_eq!(answer(None, &start, 1, true), Answer::Open);
        assert_eq!(answer(Some((&start, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&start, 1)), &start, 2, true), Answer::Move);
        // The Windows key closes whatever is open, but only on its own screen.
        assert_eq!(answer(Some((&home, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&home, 1)), &start, 2, true), Answer::Move);
        assert_eq!(answer(Some((&start, 1)), &clips, 1, false), Answer::Open);
        assert_eq!(answer(Some((&clips, 1)), &clips, 2, false), Answer::Move);
    }

    #[test]
    fn switcher_ignores_still_cursor_until_it_moves() {
        let mut origin = Some((500, 300));
        assert!(!pointer_moved(&mut origin, (500, 300)));
        assert!(!pointer_moved(&mut origin, (504, 297)));
        assert_eq!(origin, Some((500, 300)));
        assert!(pointer_moved(&mut origin, (505, 300)));
        assert_eq!(origin, None);
        assert!(pointer_moved(&mut origin, (500, 300)));
    }
}
