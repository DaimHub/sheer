//! What was copied: keeping it, choosing from it, putting it where the user was writing, and offering
//! a screenshot on the bar.
use crate::app::{file, App, Tick};
use crate::icons::BIG;
use crate::jobs::{self, Copied};
use crate::state::*;
use crate::surface::Place;
use crate::take::{self, Load};
use crate::ui::{Take, Ui};
use crate::views::{clips, topic};
use crate::win;
use smooth_compose::Bitmap;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::notice::Stay;
use smooth_core::rect;
use smooth_core::secrets::looks_secret;
use smooth_core::stash::{is_shot, Picture, Sort, Stash, StashItem, StashKind};
use smooth_platform::image::Pixels;
use smooth_platform::{apps, clipboard, keys, seal, util, wins};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// On its way to where the user was writing.
pub struct Pasting {
    what: Option<StashKind>,
    to: isize,
    since: Instant,
    /// Since when that window has the keyboard.
    there: Option<Instant>,
}
/// On the pointer, on its way into another program.
pub struct Taking {
    /// Which one of the stash it is, 0 for none of them.
    id: u64,
    /// The file that was downloaded, if it is one.
    file: Option<String>,
    /// What hangs on the pointer, and how large.
    look: Rc<Bitmap>,
    pub size: (f32, f32),
    /// The picture itself, if it is one.
    face: Option<Rc<Bitmap>>,
    pub at: (i32, i32),
    when: Instant,
    /// How fast it goes to the right, in pixels a second, and how far it leans for that.
    speed: f32,
    lean: f32,
}
/// A picture that is about to fly to the bar, and from where.
pub struct Flight {
    pub picture: Rc<Bitmap>,
    pub at: (i32, i32),
    pub width: f32,
    /// It has not been seen yet.
    pub fresh: bool,
}
/// How long a screenshot stays after a drag that came to nothing.
const AGAIN: Duration = Duration::from_secs(5);
/// The Snipping Tool tells about its screenshot too.
const SNIPPING: &str = "Microsoft.ScreenSketch_";
/// How many pictures are read each time the list is opened, at most.
const READ: usize = 12;
/// How many large pictures stay in memory while the list is open.
const LARGE: usize = 12;

/// What would stay forever: pictures whose list was lost, and files that were only half written.
pub fn sweep(stash: &Stash) {
    // Nothing at all on the list can also mean that it could not be read this time.
    let names = (!stash.items.is_empty()).then(|| smooth_core::stash::names(&stash.items));
    util::thread("sweep", move || {
        smooth_core::store::tidy(&util::data_dir());
        let Some(names) = names else { return };
        for p in smooth_core::stash::strays(&file("stash"), &names, &file("stash.bad"), std::time::SystemTime::now()) {
            for f in std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()) {
                if f.extension().is_some_and(|e| e == "png" || e == "tmp") {
                    let _ = std::fs::remove_file(f);
                }
            }
            // A folder with anything else in it stays.
            let _ = if p.is_dir() { std::fs::remove_dir(&p) } else { std::fs::remove_file(&p) };
        }
    });
}

impl App {
    /// Is this text to be on the list?
    fn remembers(&self, t: &str) -> bool {
        let f = &self.st.cfg.feeds;
        f.clipboard && !(f.skip_secrets && looks_secret(t))
    }
    /// Something was copied somewhere.
    pub fn copied(&mut self, c: Copied) {
        // A code that was just offered is already there.
        if let (StashKind::Text(t), Some(code)) = (&c.kind, &self.st.code) {
            if *t == code.digits {
                return;
            }
        }
        if !self.remembers(if let StashKind::Text(t) = &c.kind { t } else { "" }) {
            return;
        }
        let shot = c.picture.is_some_and(|p| p.shot);
        // Its editor copies after every stroke. Only the last version is worth keeping.
        let front = wins::foreground();
        let editing = shot && self.st.wins.iter().any(|w| w.hwnd == front && is_shot(&w.exe, None));
        if let Some(old) = self.sketch.take().filter(|_| editing) {
            if self.st.stash.items.first().is_some_and(|i| i.id == old && !i.pinned && i.kind != c.kind) {
                let gone = self.st.stash.remove(old);
                self.forget_pictures(gone);
            }
        }
        self.keep_as(c.kind, c.picture);
        // The next stroke is about to make another one of it.
        if c.picture.is_some() && !editing {
            self.read_pictures(1);
        }
        let Some(id) = self.st.stash.items.first().map(|i| i.id) else { return };
        if editing {
            self.sketch = Some(id);
        } else if let Some(p) = c.small.filter(|_| shot) {
            self.offer(id, p);
        }
    }
    /// Pictures were dropped on the bar. If none of them could be read, the text that came along is better than nothing.
    pub fn brought(&mut self, all: Vec<Copied>, text: Option<String>) {
        if all.is_empty() {
            if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
                self.keep(StashKind::Text(t));
            }
        }
        for c in all {
            self.keep_as(c.kind, c.picture);
        }
    }
    pub fn keep(&mut self, k: StashKind) {
        self.keep_as(k, None);
    }
    fn keep_as(&mut self, k: StashKind, p: Option<Picture>) {
        if matches!(&k, StashKind::Text(t) if self.st.cfg.feeds.skip_secrets && looks_secret(t)) {
            return;
        }
        let gone = self.st.stash.push(k, util::now(), p);
        self.forget_pictures(gone);
    }
    /// Find out what is written in the newest pictures nobody has read yet. A game needs the processor more.
    fn read_pictures(&mut self, most: usize) {
        if !self.st.cfg.feeds.written || self.game {
            return;
        }
        let new: Vec<_> = self.st.stash.unread().filter(|u| !self.reading.contains(&u.0)).take(most).map(|(id, p)| (id, p.to_string())).collect();
        if !new.is_empty() {
            self.reading.extend(new.iter().map(|n| n.0));
            jobs::read_pictures(&self.link, new);
        }
    }
    pub fn written(&mut self, id: u64, text: String) {
        self.reading.retain(|r| *r != id);
        let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id).filter(|_| self.st.cfg.feeds.written) else { return };
        i.written = Some(text);
        self.forget_pictures(vec![]);
    }
    /// Somebody does not want that.
    pub fn forget_written(&mut self) {
        for i in &mut self.st.stash.items {
            i.written = None;
        }
        self.forget_pictures(vec![]);
    }
    /// The list has changed, and these pictures are no longer in it.
    pub fn forget_pictures(&mut self, gone: Vec<String>) {
        let ours = file("stash");
        for p in gone {
            let path = std::path::Path::new(&p);
            if path.starts_with(&ours) {
                let mut icons = self.st.icons.borrow_mut();
                icons.remove(&format!("preview:{p}"));
                icons.remove(&format!("{BIG}{p}"));
                let _ = std::fs::remove_file(path);
                // Its folder goes with it; one that is not empty stays by itself.
                if let Some(dir) = path.parent().filter(|d| *d != ours) {
                    let _ = std::fs::remove_dir(dir);
                }
            }
        }
        if self.st.shot.is_some_and(|s| self.st.stash.get(s.id).is_none()) {
            self.drop_shot();
        }
        if self.panel() == Some(&What::Clips) {
            self.list_clips();
        }
        self.unsaved.stash = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    /// Let go of what is more or older than the settings allow. Not at once when the setting changes:
    /// whoever slips on the way to another choice has a moment to put it right.
    pub fn expire_clips(&mut self) {
        if let Some(gone) = self.st.stash.tidy(util::now(), self.st.cfg.feeds.forget_days) {
            self.forget_pictures(gone);
        }
    }
    /// Large pictures come in one by one while somebody goes through the list.
    pub fn thin_out(&mut self) {
        let shot = self.st.shot.and_then(|s| Some(format!("{BIG}{}", self.st.stash.get(s.id)?.face()?)));
        let open = matches!(self.panel(), Some(What::Clips | What::Shot));
        let mut icons = self.st.icons.borrow_mut();
        let n = icons.keys().filter(|k| k.starts_with(BIG)).count();
        if !open && n > 0 || n > LARGE {
            icons.retain(|k, _| !k.starts_with(BIG) || shot.as_ref() == Some(k));
        }
    }

    // The list.

    /// Look up what the list shows, and stay with what was selected.
    pub fn list_clips(&mut self) {
        let st = &mut self.st;
        let on = st.clips.get(st.selected).copied();
        st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
        let at = on.and_then(|o| st.clips.iter().position(|c| *c == o));
        st.selected = at.unwrap_or(st.selected.min(st.clips.len().saturating_sub(1)));
        self.dirty |= topic::LISTS;
    }
    pub fn open_clips(&mut self) {
        self.st.drafts.insert(Field::Clips, TextBox::default());
        self.st.now = util::local_now();
        self.sort_clips(Sort::All);
        self.set_field(Some(Field::Clips));
        // Those from before, and those that came while a game ran.
        self.read_pictures(READ);
    }
    pub fn sort_clips(&mut self, s: Sort) {
        self.st.sort = s;
        self.first_clip();
    }
    pub fn peek(&mut self) {
        self.st.peek = !self.st.peek && !self.st.clips.is_empty();
        // The list comes back where it was left.
        self.reveal = true;
        self.dirty |= topic::VIEW;
    }
    /// Another list: begin at its top.
    pub fn first_clip(&mut self) {
        self.st.peek = false;
        self.st.clips.clear();
        self.list_clips();
        self.st.selected = self.st.newest();
        self.reveal = true;
        self.dirty |= topic::VIEW;
    }
    /// The pointer has moved: what it is on is selected.
    pub fn point_clip(&mut self) {
        if self.panel() != Some(&What::Clips) || self.shown.menu.is_some() {
            return;
        }
        let Some((h, slot, Some(place @ Place::Body(_)))) = self.hover else { return };
        let Some(Act::Paste(id)) = self.screens.iter().find(|s| s.input == h).and_then(|s| s.spot(slot, place)).map(|(s, _)| s.act.clone()) else { return };
        if let Some(i) = self.st.clips.iter().position(|c| *c == id).filter(|i| *i != self.st.selected) {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }
    /// The keyboard in the list; `false` when the key means nothing there.
    pub fn clips_key(&mut self, k: VIRTUAL_KEY, ctrl: bool) -> bool {
        if self.panel() != Some(&What::Clips) || self.focus.is_some() || self.shown.menu.is_some() {
            return false;
        }
        let (n, at) = (self.st.clips.len(), self.st.selected);
        let grid = self.st.sort == Sort::Pictures;
        let row = if grid { clips::COLS } else { 1 };
        let last = n.saturating_sub(1);
        let on = self.st.clips.get(at).copied();
        let to = match self.ahead(k) {
            VK_UP if at >= row => at - row,
            // The last row may be a short one.
            VK_DOWN if at / row < last / row => (at + row).min(last),
            VK_UP | VK_DOWN => at,
            VK_LEFT if grid => at.saturating_sub(1),
            VK_RIGHT if grid => (at + 1).min(last),
            VK_PRIOR => at.saturating_sub(row * clips::PAGE),
            VK_NEXT => (at + row * clips::PAGE).min(last),
            VK_HOME if ctrl => 0,
            VK_END if ctrl => last,
            VK_TAB if ctrl => {
                let i = Sort::ALL.iter().position(|s| *s == self.st.sort).unwrap_or(0);
                self.sort_clips(Sort::ALL[(i + 1) % Sort::ALL.len()]);
                return true;
            }
            _ => {
                let Some(id) = on else { return false };
                let text = self.st.drafts.get(&Field::Clips);
                let act = match k {
                    VK_RETURN if ctrl => Act::StashCopy(id),
                    VK_RETURN => Act::Paste(id),
                    VK_P if ctrl => Act::StashPin(id),
                    VK_SPACE if !ctrl && self.st.draft(Field::Clips).is_empty() => Act::Peek,
                    // These belong to the text of the search as long as they can do something there.
                    VK_C if ctrl && text.is_none_or(|t| t.selected().is_empty()) => Act::StashCopy(id),
                    VK_DELETE if text.is_none_or(|t| t.selected().is_empty() && t.caret == t.len()) => Act::StashDelete(id),
                    _ => return false,
                };
                // Not also a character for the search.
                self.key_used = k == VK_SPACE;
                self.act(act, self.keyboard());
                return true;
            }
        };
        self.st.selected = to;
        self.reveal = true;
        self.dirty |= topic::VIEW;
        true
    }

    // Using it.

    /// Put it on the clipboard, if it is still there.
    pub fn put(&mut self, k: &StashKind) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        let clip = match k {
            StashKind::Code { code, .. } => return clipboard::write_secret(self.link_host(), code),
            StashKind::Text(t) => Some(clipboard::Clip::Text(t.clone())),
            StashKind::Files(f) => {
                Some(f.iter().inspect(|f| seal::lend(f)).filter(|f| std::path::Path::new(f).exists()).cloned().collect::<Vec<_>>()).filter(|f| !f.is_empty()).map(clipboard::Clip::Files)
            }
            StashKind::Image(p) => seal::read(p).ok().map(clipboard::Clip::Png),
        };
        match clip {
            Some(c) => clipboard::write(self.link_host(), &c),
            None => {
                self.say(tr("It is no longer there"), tr("The file was moved or deleted"));
                false
            }
        }
    }
    pub fn copy_item(&mut self, id: u64) {
        let Some(k) = self.st.stash.get(id).map(|i| i.kind.clone()) else { return };
        if self.put(&k) {
            self.keep(k);
            self.close(true);
            self.say(tr("Copied"), "");
        }
    }
    /// Copy what is written in the picture.
    pub fn copy_written(&mut self, id: u64) {
        let Some(t) = self.st.stash.get(id).and_then(|i| i.written()).map(str::to_string) else { return };
        let first = t.lines().next().unwrap_or_default().to_string();
        let k = StashKind::Text(t);
        if self.put(&k) {
            self.keep(k);
            self.close(true);
            // That was what it waited for.
            if self.st.shot.is_some_and(|s| s.id == id) {
                self.drop_shot();
            }
            self.say(tr("Text copied"), &first);
        }
    }
    /// Copy it, go back to the window the user was in, and press Ctrl+V there.
    pub fn paste(&mut self, id: u64) {
        let Some(k) = self.st.stash.get(id).map(|i| i.kind.clone()) else { return };
        let to = self.before();
        // Windows does not pass keys on to a program that may do more than we may.
        let blocked = to == 0 || !wins::exists(to) || wins::is_shell(wins::pid(util::hwnd(to))) || wins::elevated(wins::pid(util::hwnd(to))) && !wins::elevated(std::process::id());
        if blocked || self.run.hands_off {
            return self.copy_item(id);
        }
        // Moving up is for when nobody is looking any more.
        self.close(false);
        self.keep(k.clone());
        self.pasting = Some(Pasting { what: Some(k), to, since: Instant::now(), there: None });
        self.later(Tick::Paste, 0);
    }
    /// The next step on the way. It waits for the keys that chose it to be released: an Enter that is
    /// still down would repeat in the other window, and in a chat that sends the message.
    pub fn go_on_pasting(&mut self) {
        let Some(mut p) = self.pasting.take() else { return };
        if let Some(k) = p.what.take() {
            if !self.put(&k) {
                return;
            }
            wins::activate(p.to);
        }
        if p.since.elapsed() > Duration::from_secs(3) || !wins::exists(p.to) {
            return self.say(tr("Copied"), tr("Ctrl+V puts it where you want it"));
        }
        if wins::foreground() != p.to {
            p.there = None;
        } else if keys::pasting_by_hand() {
            // The user was quicker. It is on the clipboard already, so pressing it again would paste it twice.
            return;
        } else if !keys::busy() {
            // The window needs a moment to give the keyboard to the field that had it.
            if p.there.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(30) {
                return keys::paste();
            }
        }
        self.pasting = Some(p);
        self.after(Tick::Paste, 12);
    }

    // A screenshot on offer.

    fn offer(&mut self, id: u64, p: Pixels) {
        if !self.st.cfg.alerts.shots || self.game {
            return;
        }
        let Some(path) = self.st.stash.get(id).and_then(|i| i.face()).map(str::to_string) else { return };
        let now = Instant::now();
        if !self.shots.accept(id, now) {
            return;
        }
        self.stop_flight();
        let b = Bitmap::new(p.w, p.h, p.bgra);
        self.st.icons.borrow_mut().insert(format!("{BIG}{path}"), Some(b.clone()));
        self.told(|t| t.note.aumid.starts_with(SNIPPING));
        // The old one makes room.
        if self.panel() == Some(&What::Shot) {
            self.close(false);
        }
        let away = !self.motion.flight().is_zero();
        let time = Some(self.st.cfg.alerts.shot_seconds as u64).filter(|s| *s > 0).map(Duration::from_secs);
        self.st.shot = Some(Shot { id, at: now, stay: Stay::new(time), away });
        self.flight = away.then(|| Flight { picture: b, at: self.pointer(), width: 230.0, fresh: true });
        self.dirty |= topic::LIVE | topic::NOTES;
    }
    /// The bar knows where the picture goes, so off it flies.
    pub fn take_off(&mut self) {
        let Some(f) = self.flight.take() else { return };
        let m = util::monitor_at(f.at.0, f.at.1);
        let (st, motion) = (&self.st, self.motion);
        let time = self.screens.iter_mut().find(|s| s.m.id == m).and_then(|s| s.fly(st, motion, &f));
        // Switch from the moving picture to the thumbnail in the same compositor update.
        self.at(Tick::Land, Instant::now() + time.unwrap_or_default());
    }
    pub fn land(&mut self) {
        let Some(s) = self.st.shot.as_mut().filter(|s| s.away) else { return };
        s.away = false;
        self.dirty |= topic::LIVE;
        for screen in &mut self.screens {
            if screen.end_flight() {
                screen.land(Island::Status, self.motion);
            }
        }
    }

    fn stop_flight(&mut self) {
        self.cancel(Tick::Land);
        self.flight = None;
        for screen in &mut self.screens {
            screen.end_flight();
        }
    }

    /// It leaves the bar. The stash keeps it.
    pub fn drop_shot(&mut self) {
        if self.st.shot.take().is_some() {
            self.stop_flight();
            if self.panel() == Some(&What::Shot) {
                self.close(false);
            }
            self.dirty |= topic::LIVE | topic::NOTES;
            self.thin_out();
        }
    }
    /// Is this the Snipping Tool telling what the bar already shows?
    pub fn told_by_shot(&self, aumid: &str) -> bool {
        aumid.starts_with(SNIPPING) && self.shots.recent(Instant::now())
    }
    pub fn draw_on(&mut self, path: String) {
        self.expect();
        self.close(false);
        self.drop_shot();
        util::thread("edit", move || {
            seal::lend(&path);
            apps::draw_on(&path);
        });
    }

    // Dragging it into another program.

    pub fn take_out(&mut self, what: Take, scale: f32) {
        let (item, file) = match what {
            Take::Clip(id) => (self.st.stash.get(id).cloned(), None),
            Take::File(f) => (Some(StashItem { id: 0, at: 0, pinned: false, kind: StashKind::Files(vec![f.clone()]), picture: None, written: None }), Some(f)),
        };
        let Some(item) = item else { return };
        let id = item.id;
        let load = match &item.kind {
            StashKind::Text(t) | StashKind::Code { code: t, .. } => Load::Text(t.clone()),
            StashKind::Files(f) => Load::Files(f.clone()),
            StashKind::Image(p) => Load::Files(vec![p.clone()]),
        };
        // What hangs on the pointer: the picture, or a scrap with the text or the name on it.
        let face = item.face().and_then(|p| [BIG, "preview:"].iter().find_map(|k| self.st.icons.borrow().get(&format!("{k}{p}")).cloned().flatten()));
        let (w, h) = match &face {
            Some(b) => {
                let k = (200.0 / b.w as f32).min(150.0 / b.h as f32).min(1.0);
                ((b.w as f32 * k).max(24.0), (b.h as f32 * k).max(24.0))
            }
            None => ((self.gfx.shared.measure(&clips::title(&item), 13.0, 400, None).0 + 62.0).clamp(90.0, 280.0), 44.0),
        };
        let (pw, ph) = ((w * scale).ceil() as u32, (h * scale).ceil() as u32);
        let (st, monitor) = (&self.st, self.st.monitor);
        let drawn = self.gfx.offscreen(pw, ph, scale, |p| {
            let a = p.area();
            match &face {
                Some(b) => {
                    p.image(b, a, 12.0, 1.0);
                    p.stroke(a, 12.0, 1.0, st.pal.line);
                }
                None => {
                    let mut ui = Ui::new(p, st, crate::ui::Ctx { apps: 0, monitor, w, h, ..Default::default() }, &What::Clips);
                    let c = ui.c;
                    ui.plate(a, 13.0, if c.dark { smooth_core::color::SHEET } else { smooth_core::color::PAPER });
                    let mut r = a.inset(7.0, 7.0);
                    clips::tile(&ui, &item, r.cut_left(30.0), 9.0);
                    r.cut_left(9.0);
                    ui.text(&clips::title(&item), rect(r.x, r.y, r.w, r.h), 13.0, 400, c.text);
                    ui.out = Default::default();
                }
            }
        });
        let Ok(bgra) = drawn else { return };
        win::capture(None);
        // Back to the program the user came from, which is often where it goes.
        self.close(true);
        // It is on the pointer now, and no longer on the bar.
        if let Some(s) = self.st.shot.as_mut().filter(|s| s.id == id) {
            s.away = true;
            self.stop_flight();
            self.dirty |= topic::LIVE;
        }
        self.taking = Some(Taking { id, file, look: Bitmap::new(pw, ph, bgra), size: (w, h), face, at: self.pointer(), when: Instant::now(), speed: 0.0, lean: 0.0 });
        self.aside();
        self.hang();
        if self.run.hands_off || !take::start(&self.link, load) {
            self.taken(false);
        }
    }
    /// The pointer goes somewhere with it.
    pub fn drag_on(&mut self) {
        let (at, calm) = (self.pointer(), self.motion.flight().is_zero());
        let Some(t) = self.taking.as_mut().filter(|t| t.at != at) else { return };
        let secs = t.when.elapsed().as_secs_f32().max(0.001);
        // Smoothed over some 50 ms, because single steps of a mouse say little.
        t.speed += ((at.0 - t.at.0) as f32 / secs - t.speed) * (secs / 0.05).min(1.0);
        let lean = if calm { 0.0 } else { (t.speed * -0.006).clamp(-10.0, 10.0) };
        // Small differences are not worth a new start of the spring.
        if (lean - t.lean).abs() > 1.0 {
            t.lean = lean;
        }
        let other = util::monitor_at(at.0, at.1) != util::monitor_at(t.at.0, t.at.1);
        (t.at, t.when) = (at, Instant::now());
        self.later(Tick::Level, 70);
        if other {
            self.aside();
        }
        self.hang();
    }
    /// The pointer has stopped.
    pub fn level(&mut self) {
        if let Some(t) = &mut self.taking {
            (t.speed, t.lean) = (0.0, 0.0);
            self.hang();
        }
    }
    fn hang(&mut self) {
        let Some(t) = &self.taking else { return };
        for s in &mut self.screens {
            let _ = s.hold(self.motion, &t.look, t.size, t.at, t.lean);
        }
    }
    /// It was let go of, over a program that took it or not.
    pub fn taken(&mut self, yes: bool) {
        let Some(t) = self.taking.take() else { return };
        self.cancel(Tick::Level);
        let shot = self.st.shot.filter(|s| s.id == t.id);
        // A screenshot nobody wanted returns to the bar.
        let back = t.face.filter(|_| shot.is_some() && !yes && !self.motion.flight().is_zero());
        for s in &mut self.screens {
            s.let_go(self.motion, back.is_none());
        }
        if yes {
            if let Some(f) = &t.file {
                self.seen(Some(f));
            }
        }
        if let Some(s) = shot {
            if yes {
                self.drop_shot();
            } else {
                let mut stay = s.stay;
                stay.least(AGAIN, Instant::now());
                self.st.shot = Some(Shot { stay, away: back.is_some(), ..s });
                self.flight = back.map(|picture| Flight { picture, at: self.pointer(), width: t.size.0, fresh: false });
                self.dirty |= topic::LIVE | topic::NOTES;
            }
        }
        self.aside();
    }
}
