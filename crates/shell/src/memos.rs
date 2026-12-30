//! Notes: reading and writing their files, and the keyboard and the mouse in the one that is open.
use crate::acts::At;
use crate::app::{file, App, Tick};
use crate::jobs::{self, Msg};
use crate::overlay::Slot;
use crate::state::*;
use crate::views::{memos as view, topic};
use crate::win;
use smooth_core::edit::{Move, TextBox};
use smooth_core::i18n::tr;
use smooth_core::memo::{self, Memo};
use smooth_core::pad::Pad;
use smooth_core::Between;
use smooth_platform::{clipboard, tray, util};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How long after a letter it is in the file at the latest, in milliseconds.
const SOON: u64 = 1000;

/// Clicks in the same place, one right after the other.
#[derive(Clone, Copy)]
pub struct Clicks {
    at: (i32, i32),
    when: Instant,
    n: u8,
}

impl App {
    pub fn memo_dir(&self) -> PathBuf {
        match self.st.cfg.memos.folder.trim() {
            "" => file("Notes"),
            f => f.into(),
        }
    }
    /// Somebody else may have changed them.
    pub fn look_at_memos(&self) {
        jobs::memos(&self.link, self.st.memos.turn, self.memo_dir());
    }
    pub fn memos_read(&mut self, turn: u32, all: Vec<Memo>, books: Vec<String>) {
        let m = &mut self.st.memos;
        if turn != m.turn {
            // We have changed something since.
            return self.look_at_memos();
        }
        (m.all, m.books) = (all, books);
        let first = !std::mem::replace(&mut m.known, true);
        if m.book.as_ref().is_some_and(|b| !m.books.contains(b)) {
            m.book = None;
        }
        if let Some(was) = m.open.clone() {
            let now = m.get(&was.path).cloned();
            match now {
                _ if m.unsaved() => {}
                Some(now) if now.text != was.text => {
                    // The same note, so the caret stays where it was.
                    let at = m.pad.caret;
                    m.pad = Pad::new(&now.text);
                    m.pad.place(at, false);
                    m.open = Some(now);
                }
                Some(now) => m.open = Some(now),
                None => self.open_next(0),
            }
        } else if first && !self.st.memos.unsaved() {
            self.open_next(0);
        }
        self.list_memos();
    }
    /// Look up what the list shows.
    pub fn list_memos(&mut self) {
        let m = &self.st.memos;
        let list = memo::find(&m.all, m.book.as_deref(), self.st.draft(Field::Memos));
        self.st.memos.list = list;
        self.dirty |= topic::MEMOS;
    }

    /// The panel opens.
    pub fn open_memos(&mut self) {
        self.st.drafts.insert(Field::Memos, TextBox::default());
        self.st.memos.naming = None;
        self.st.now = util::local_now();
        self.list_memos();
        self.look_at_memos();
        self.set_field(Some(Field::Memo));
        self.reveal = true;
    }
    pub fn on_memo(&mut self, a: OnMemo, at: At) {
        match a {
            OnMemo::Show => self.act(Act::Toggle(What::Memos), at),
            OnMemo::Open(path) => {
                let there = self.panel() == Some(&What::Memos);
                self.write_in(&path);
                if !there {
                    self.act(Act::Open(What::Memos), at);
                }
                self.set_field(Some(Field::Memo));
            }
            OnMemo::New => {
                if self.panel() != Some(&What::Memos) {
                    self.act(Act::Open(What::Memos), at);
                }
                self.new_memo("");
                self.set_field(Some(Field::Memo));
            }
            OnMemo::Write(text) => {
                if !self.note_down(&text) {
                    return;
                }
                self.close(true);
                let to = self.st.memos.open.as_ref().map_or(To::Sender, |o| To::Memo(o.path.clone()));
                self.say_to(&text, tr("It is in your notes"), to, Duration::ZERO);
            }
            OnMemo::Tick(row) => {
                self.st.memos.pad.tick(row);
                self.pad_changed();
            }
            OnMemo::Boxes => {
                self.st.memos.pad.box_here();
                self.set_field(Some(Field::Memo));
                self.pad_changed();
            }
            OnMemo::Delete(path) => {
                // The last letters go to the bin with it.
                if self.st.memos.open.as_ref().is_some_and(|o| o.path == path) {
                    self.write_memo();
                }
                self.delete_memo(&path);
            }
            OnMemo::Copy(path) => {
                let open = self.st.memos.open.as_ref().is_some_and(|o| o.path == path);
                let text = if open { Some(self.st.memos.pad.text.clone()) } else { self.st.memos.get(&path).map(|m| m.text.clone()) };
                if let Some(t) = text {
                    self.copy(&t);
                }
            }
            OnMemo::Book(b) => {
                self.st.memos.book = b;
                self.first_memo();
            }
            OnMemo::Move(path, book) => self.move_memo(&path, &book),
            OnMemo::Name(n) => {
                let now = if let Naming::Old(b) = &n { b.clone() } else { String::new() };
                self.st.memos.naming = Some(n);
                self.set_field(Some(Field::Book));
                let mut t = TextBox::new(&now);
                t.select_all();
                self.st.drafts.insert(Field::Book, t);
                self.dirty |= topic::MEMOS;
            }
            OnMemo::DropBook(b) => {
                // Only an empty one goes, whatever may have come into it in the meantime.
                if std::fs::remove_dir(self.memo_dir().join(&b)).is_err() {
                    self.say(&b, tr("There is still something in it"));
                }
                self.st.memos.book = None;
                self.files_changed();
            }
            OnMemo::Folder => {
                let dir = self.memo_dir();
                let _ = std::fs::create_dir_all(&dir);
                self.act(Act::Url(dir.to_string_lossy().into_owned()), at);
            }
            OnMemo::Choose => {
                self.close(false);
                jobs::choose_folder(&self.link, Msg::MemoFolder);
            }
        }
    }
    /// They are in another folder from now on. The files stay where they are.
    pub fn memos_moved(&mut self, dir: String) {
        let left = if self.settle_memo() { String::new() } else { self.st.memos.pad.text.clone() };
        let ours = file("Notes");
        let dir = if Path::new(&dir) == ours { String::new() } else { dir };
        self.set(|c| c.memos.folder = dir);
        self.st.memos = Memos { turn: self.st.memos.turn.wrapping_add(1), ..Default::default() };
        // What the old one would not take goes into the new one.
        self.new_memo(&left);
        self.settle_memo();
        self.look_at_memos();
    }

    // The one that is open.

    fn put_in_pad(&mut self, m: Option<Memo>) {
        let s = &mut self.st.memos;
        s.pad = Pad::new(m.as_ref().map_or("", |m| m.text.as_str()));
        s.named = m.as_ref().is_none_or(|m| memo::named_after(&m.path, &m.text));
        s.open = m;
        s.stuck = false;
        s.page = s.page.wrapping_add(1);
        self.reveal = true;
        self.dirty |= topic::MEMOS | topic::EDIT;
    }
    fn write_in(&mut self, path: &Path) {
        if self.st.memos.open.as_ref().is_some_and(|o| o.path == path) {
            return;
        }
        if self.settle_memo() {
            let m = self.st.memos.get(path).cloned();
            self.put_in_pad(m);
        }
    }
    /// `false` when the one before it could not be written down. Then that one stays.
    fn new_memo(&mut self, text: &str) -> bool {
        let ok = self.settle_memo();
        if ok {
            self.put_in_pad(None);
            self.st.memos.pad.insert(text);
            self.list_memos();
        }
        ok
    }
    /// A new one from outside of the panel, where nobody sees which notebook is on show.
    fn note_down(&mut self, text: &str) -> bool {
        if self.settle_memo() {
            self.st.memos.book = None;
        }
        self.new_memo(text) && self.settle_memo()
    }
    /// The one that stands in the list where another one was.
    fn open_next(&mut self, at: usize) {
        self.list_memos();
        let m = &self.st.memos;
        let next = m.list.get(at.min(m.list.len().saturating_sub(1))).and_then(|i| m.all.get(*i)).cloned();
        self.put_in_pad(next);
    }
    /// Another list: open what is first in it, unless the one that is open is there as well.
    pub fn first_memo(&mut self) {
        self.list_memos();
        let m = &self.st.memos;
        let there = m.open.as_ref().is_some_and(|o| m.list.iter().any(|i| m.all[*i].path == o.path));
        let first = m.list.first().map(|i| m.all[*i].path.clone());
        if let Some(p) = first.filter(|_| !there) {
            self.write_in(&p);
            self.list_memos();
        }
    }
    /// The next one in the list, or the one before.
    fn step_memo(&mut self, by: isize) {
        let m = &self.st.memos;
        let now = m.list.iter().position(|i| m.is_open(&m.all[*i])).map_or(if by < 0 { 0 } else { -1 }, |i| i as isize);
        let to = (now + by).between(0, m.list.len() as isize - 1);
        if let Some(p) = m.list.get(to as usize).map(|i| m.all[*i].path.clone()) {
            self.write_in(&p);
        }
    }

    /// Something is different in the text.
    fn pad_changed(&mut self) {
        self.unsaved.memo = true;
        self.after(Tick::Save, SOON);
        self.reveal = true;
        self.dirty |= topic::MEMOS | topic::EDIT;
    }
    fn files_changed(&mut self) {
        self.st.memos.turn = self.st.memos.turn.wrapping_add(1);
        self.look_at_memos();
        self.list_memos();
    }
    /// Write down what is in the pad. `false` when the disk would not take it.
    pub fn write_memo(&mut self) -> bool {
        let dir = self.memo_dir();
        let m = &mut self.st.memos;
        if !m.unsaved() || m.pad.is_blank() {
            // A note that was emptied keeps what it had until somebody leaves it, and takes that to the bin.
            return true;
        }
        let text = m.pad.text.clone();
        let changed = |o: &Memo| std::fs::metadata(&o.path).and_then(|f| f.modified()).map_or(true, |t| t != o.at) && memo::one(&o.path, "").is_none_or(|now| now.text != o.text);
        let theirs = m.open.as_ref().is_some_and(changed);
        let (path, book, crlf) = match &m.open {
            // Somebody else has written into it, or has taken it away: theirs stays theirs.
            Some(o) if theirs => (memo::free(o.path.parent().unwrap_or(&dir), &memo::name(&text), "txt", None), o.book.clone(), o.crlf),
            Some(o) => (o.path.clone(), o.book.clone(), o.crlf),
            None => {
                let book = m.book.clone().unwrap_or_default();
                m.named = true;
                (memo::free(&dir.join(&book), &memo::name(&text), "txt", None), book, true)
            }
        };
        let Ok(at) = memo::write(&path, &text, crlf) else {
            m.stuck = true;
            self.dirty |= topic::MEMOS;
            return false;
        };
        m.stuck = false;
        let new = Memo { path, book, text, at, crlf };
        m.all.retain(|x| x.path != new.path);
        m.all.push(new.clone());
        memo::sort(&mut m.all);
        m.open = Some(new);
        m.turn = m.turn.wrapping_add(1);
        if theirs {
            self.look_at_memos();
        }
        self.list_memos();
        true
    }
    /// The one in the pad is left alone for now: everything is written down, and its file is called what it begins
    /// with. One that has been emptied goes. `false` when it would be lost if another one took its place.
    pub fn settle_memo(&mut self) -> bool {
        if !self.write_memo() {
            let name = memo::name(&self.st.memos.pad.text);
            self.say(&name, tr("It could not be saved"));
            return false;
        }
        let m = &mut self.st.memos;
        let Some(o) = m.open.clone() else { return true };
        if m.pad.is_blank() && m.unsaved() {
            self.delete_memo(&o.path);
            return true;
        }
        let name = memo::name(&m.pad.text);
        let ending = o.path.extension().unwrap_or_default().to_string_lossy().into_owned();
        if !m.named || memo::named_after(&o.path, &m.pad.text) {
            return true;
        }
        let to = memo::free(o.path.parent().unwrap_or(Path::new("")), &name, &ending, Some(&o.path));
        if std::fs::rename(&o.path, &to).is_ok() {
            self.renamed(&o.path, to, o.book);
        }
        true
    }
    /// The program ends. What cannot be written where it belongs is kept next to the settings.
    pub fn leave_memo(&mut self) {
        if !self.settle_memo() {
            let text = &self.st.memos.pad.text;
            let _ = memo::write(&memo::free(&file("Notes"), &memo::name(text), "txt", None), text, true);
        }
    }
    fn renamed(&mut self, from: &Path, to: PathBuf, book: String) {
        let m = &mut self.st.memos;
        for x in m.all.iter_mut().chain(&mut m.open).filter(|x| x.path == from) {
            (x.path, x.book) = (to.clone(), book.clone());
        }
        m.turn = m.turn.wrapping_add(1);
        self.list_memos();
    }
    fn delete_memo(&mut self, path: &Path) {
        let m = &mut self.st.memos;
        let at = m.list.iter().position(|i| m.all[*i].path == path).unwrap_or(0);
        m.all.retain(|x| x.path != path);
        m.turn = m.turn.wrapping_add(1);
        let open = m.open.as_ref().is_some_and(|o| o.path == path);
        jobs::recycle(&self.link, path.into(), Msg::MemoGone);
        if open {
            self.open_next(at);
        }
        self.list_memos();
    }
    pub fn recycled(&mut self, path: PathBuf, gone: bool) {
        if !gone && path.exists() {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            self.say(&name, tr("It could not be deleted"));
            self.files_changed();
        }
    }
    fn move_memo(&mut self, path: &Path, book: &str) {
        if !self.settle_memo() {
            return;
        }
        // Its name may have become another one just now.
        let path = if path.exists() { path.to_path_buf() } else { self.st.memos.open.as_ref().map(|o| o.path.clone()).unwrap_or_default() };
        let dir = self.memo_dir().join(book);
        let (name, ending) = (path.file_stem().unwrap_or_default().to_string_lossy(), path.extension().unwrap_or_default().to_string_lossy());
        if path.parent() == Some(&dir) {
            return;
        }
        let to = memo::free(&dir, &name, &ending, None);
        if std::fs::create_dir_all(&dir).and_then(|()| std::fs::rename(&path, &to)).is_err() {
            return self.say(&name, tr("It could not be moved"));
        }
        self.renamed(&path, to, book.into());
        self.look_at_memos();
    }
    /// Enter in the field with the name of a notebook.
    pub fn name_book(&mut self) {
        let name = memo::plain(self.st.draft(Field::Book));
        let Some(n) = self.st.memos.naming.take().filter(|_| !name.is_empty()) else { return self.stop_naming() };
        let dir = self.memo_dir();
        let there = self.st.memos.books.iter().find(|b| b.to_lowercase() == name.to_lowercase()).cloned();
        match n {
            Naming::New(memo) => {
                let name = there.unwrap_or(name);
                if std::fs::create_dir_all(dir.join(&name)).is_err() {
                    return self.say(&name, tr("Windows did not allow it"));
                }
                match memo {
                    Some(path) => self.move_memo(&path, &name),
                    None => {
                        // Before that, or the one in the pad would go there if it has no file yet.
                        self.new_memo("");
                        self.st.memos.book = Some(name);
                    }
                }
            }
            Naming::Old(old) => {
                if !self.settle_memo() {
                    return self.stop_naming();
                }
                if there.is_some_and(|t| t != old) || std::fs::rename(dir.join(&old), dir.join(&name)).is_err() {
                    self.say(&name, tr("There is one like that already"));
                } else {
                    let m = &mut self.st.memos;
                    for x in m.all.iter_mut().chain(&mut m.open).filter(|x| x.book == old) {
                        x.path = dir.join(&name).join(x.path.file_name().unwrap_or_default());
                        x.book.clone_from(&name);
                    }
                    m.book = Some(name);
                }
            }
        }
        self.stop_naming();
        self.files_changed();
    }
    pub fn stop_naming(&mut self) {
        self.st.memos.naming = None;
        self.st.drafts.insert(Field::Book, TextBox::default());
        self.dirty |= topic::MEMOS;
        if self.panel() == Some(&What::Memos) {
            self.set_field(Some(Field::Memo));
        }
    }
    /// Enter in the field for a new one in Home.
    pub fn jot_down(&mut self) {
        let text = self.st.draft(Field::Jot).trim().to_string();
        if text.is_empty() {
            return;
        }
        if self.note_down(&text) {
            self.st.drafts.insert(Field::Jot, TextBox::default());
            self.dirty |= topic::EDIT;
        }
    }

    // The keyboard and the mouse in it.

    /// Lay the text out as it is on the screen, and do something with that and the height that shows.
    fn on_sheet<T>(&self, f: impl FnOnce(&view::Sheet, f32) -> T) -> Option<T> {
        let (n, slot) = self.front()?;
        let page = &self.screens[n].surface(slot)?.page;
        let (r, _) = page.edit(Field::Memo)?;
        Some(f(&view::sheet(&self.gfx.shared, &self.st.memos.pad.text, r.w, self.st.rtl), page.view()))
    }
    /// `false` when the key means nothing here.
    pub fn memo_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if self.panel() != Some(&What::Memos) || self.shown.menu.is_some() {
            return false;
        }
        // Where AltGr makes letters it counts as both.
        let ctrl = ctrl && !win::held(VK_MENU);
        match k {
            VK_N if ctrl => self.on_memo(OnMemo::New, self.keyboard()),
            VK_F if ctrl => {
                self.set_field(Some(Field::Memos));
                if let Some(t) = self.st.drafts.get_mut(&Field::Memos) {
                    t.select_all();
                }
            }
            _ if self.focus.is_some() => return false,
            VK_PRIOR | VK_NEXT if ctrl => self.step_memo(if k == VK_PRIOR { -1 } else { 1 }),
            _ if matches!(self.st.field, None | Some(Field::Memo)) => return self.pad_key(k, ctrl, shift),
            VK_UP | VK_DOWN if self.st.field == Some(Field::Memos) => self.step_memo(if k == VK_UP { -1 } else { 1 }),
            VK_RETURN if self.st.field == Some(Field::Memos) => self.set_field(Some(Field::Memo)),
            _ => return false,
        }
        true
    }
    fn pad_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let host = self.link_host();
        let was = self.st.memos.pad.text.clone();
        let at = self.st.memos.pad.caret;
        // The arrows go where they point, also in a line that is read from right to left.
        let k = if matches!(k, VK_LEFT | VK_RIGHT) && self.on_sheet(|s, _| s.rtl(at)) == Some(true) { crate::input::turned(k) } else { k };
        if matches!(k, VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT) {
            let want = self.st.memos.pad.want;
            let to = self.on_sheet(|s, view| {
                let r = s.caret(at);
                let x = want.unwrap_or(r.x);
                let by = if matches!(k, VK_PRIOR | VK_NEXT) { ((view / (r.h + 4.0)) as isize - 1).max(1) } else { 1 };
                (s.beside(at, if matches!(k, VK_UP | VK_PRIOR) { -by } else { by }, x), x)
            });
            if let Some((to, x)) = to {
                self.st.memos.pad.place(to, shift);
                self.st.memos.pad.want = Some(x);
            }
        } else if matches!(k, VK_HOME | VK_END) && !ctrl {
            if let Some((from, to)) = self.on_sheet(|s, _| s.ends(at)) {
                self.st.memos.pad.place(if k == VK_HOME { from } else { to }, shift);
            }
        } else {
            let pad = &mut self.st.memos.pad;
            let word = |m: Move, w: Move| if ctrl { w } else { m };
            match k {
                VK_LEFT => pad.go(word(Move::Left, Move::WordLeft), shift),
                VK_RIGHT => pad.go(word(Move::Right, Move::WordRight), shift),
                VK_HOME => pad.go(Move::Start, shift),
                VK_END => pad.go(Move::End, shift),
                VK_BACK => pad.delete(word(Move::Left, Move::WordLeft)),
                VK_DELETE if !shift => pad.delete(word(Move::Right, Move::WordRight)),
                VK_RETURN if ctrl => pad.tick_here(),
                VK_RETURN if shift => pad.new_line(),
                VK_RETURN => pad.enter(),
                // Outside of a list it goes on to the next control, as everywhere.
                VK_TAB if ctrl || !pad.set_in(!shift) => return false,
                VK_TAB => {}
                VK_A if ctrl => pad.select_all(),
                VK_Z if ctrl && !shift => _ = pad.undo(),
                VK_Z | VK_Y if ctrl => _ = pad.redo(),
                VK_C | VK_X | VK_INSERT | VK_DELETE if ctrl || k == VK_DELETE => {
                    let s = pad.selected();
                    // What the clipboard would not take stays where it is.
                    if !s.is_empty() && clipboard::write(host, &clipboard::Clip::Text(s.replace('\n', "\r\n"))) && matches!(k, VK_X | VK_DELETE) {
                        pad.delete(Move::Right);
                    }
                }
                VK_V | VK_INSERT if ctrl || shift && k == VK_INSERT => {
                    if let Some(s) = clipboard::read_text(host) {
                        pad.insert(&s);
                    }
                }
                _ => return false,
            }
        }
        if self.st.memos.pad.text != was {
            self.pad_changed();
        }
        self.reveal = true;
        self.dirty |= topic::EDIT;
        true
    }
    pub fn pad_typed(&mut self, s: &str) {
        self.st.memos.pad.insert(s);
        self.pad_changed();
    }
    pub fn pad_ime(&mut self, ime: win::Ime) {
        let pad = &mut self.st.memos.pad;
        match ime {
            win::Ime::Preedit(s, cursor) => pad.set_preedit(&s, cursor),
            win::Ime::Commit(s) => {
                pad.commit_preedit(&s);
                self.pad_changed();
            }
            win::Ime::End => pad.preedit = None,
        }
        self.reveal = true;
        self.dirty |= topic::EDIT;
    }
    /// Put the caret where the pointer is. `again`: the button is still down.
    pub fn point_pad(&mut self, n: usize, slot: Slot, x: f32, y: f32, select: bool, again: bool) {
        let Some((r, at)) = self.screens[n].surface(slot).and_then(|s| Some((s.page.edit(Field::Memo)?.0, (x - s.rect.x, y - s.rect.y)))) else { return };
        let to = view::sheet(&self.gfx.shared, &self.st.memos.pad.text, r.w, self.st.rtl).at(at.0 - r.x, at.1 - r.y);
        if !again {
            let last = self.clicks.filter(|c| (c.at.0 - self.last.0).abs() < 4 && (c.at.1 - self.last.1).abs() < 4 && c.when.elapsed() < tray::double_click_time());
            self.clicks = Some(Clicks { at: self.last, when: Instant::now(), n: last.map_or(1, |c| c.n % 3 + 1) });
        }
        let pad = &mut self.st.memos.pad;
        match self.clicks.map_or(1, |c| c.n) {
            // What a double click has chosen stays, or the slightest movement would undo it.
            2 | 3 if again => return,
            2 if !select => pad.select_word(to),
            3 if !select => pad.select_line(to),
            _ => pad.place(to, select),
        }
        // Beyond the edge it goes on.
        self.reveal = again;
        self.dirty |= topic::EDIT;
    }
}
