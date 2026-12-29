//! Phones with the app KDE Connect: which ones are trusted, what they tell, and what can be done with it.
use crate::acts::At;
use crate::app::{file, App, Tick};
use crate::icons::PHONE;
use crate::jobs::{self, Msg};
use crate::state::*;
use crate::views::{phone as view, topic};
use smooth_compose::Bitmap;
use smooth_core::config::Island;
use smooth_core::downloads::base;
use smooth_core::edit::TextBox;
use smooth_core::i18n::{plural, tr};
use smooth_core::mime::{base64, to_base64};
use smooth_core::phone::{is_id, is_link, Call, Note, Stage};
use smooth_core::stash::StashKind;
use smooth_core::store;
use smooth_core::texts::{find, Contact, Text};
use smooth_phone::{Ask, Cmd, Device, Event, Friend, Kind, Me, Moving, Near, Pairing, Said, Setup, State as Way, Why};
use smooth_platform::downloads::Got;
use smooth_platform::vault::{self, Secret};
use smooth_platform::{clipboard, image, net, notify, util};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Those that are trusted are written down here, and our own key is in the vault.
const FRIENDS: &str = "phones.json";
const KEY: &str = "phone/key";
/// Whoever comes back within this time still finds the same thing open.
const LINGER: Duration = Duration::from_secs(180);
/// So long a phone may take to tell its notifications once more.
const AGAIN: Duration = Duration::from_secs(6);
/// It does not hear the first question for them when it has not yet got everything ready. So it is asked this often, with
/// so much time in between.
pub const BEGS: u8 = 3;
pub const BEG: Duration = Duration::from_millis(2500);
/// Without an answer by then, it is not allowed to tell its messages.
pub const ANSWER: Duration = Duration::from_secs(6);
/// Nobody lets it ring for longer. This is for when we are not told that it has stopped.
const RINGING: Duration = Duration::from_secs(120);
/// So many messages of a conversation are asked for at once, and so many entries of the address book.
const MANY: i64 = 40;
const CARDS: usize = 100;
/// More notifications than these are nobody's to read.
const NOTES: usize = 100;

fn friends() -> Vec<Friend> {
    let all: Vec<serde_json::Value> = store::load(&file(FRIENDS));
    let read = |v: &serde_json::Value| {
        let s = |name: &str| v.get(name).and_then(|s| s.as_str()).unwrap_or("");
        let (id, cert) = (s("id"), base64(s("cert").as_bytes()));
        (is_id(id) && !cert.is_empty()).then(|| Friend { id: id.into(), name: s("name").into(), kind: Kind::of(s("kind")), cert, last: s("last").parse().ok() })
    };
    all.iter().filter_map(read).collect()
}
fn keep(all: &[Friend]) {
    let write = |f: &Friend| serde_json::json!({ "id": f.id, "name": f.name, "kind": f.kind.name(), "cert": to_base64(&f.cert), "last": f.last.map_or(String::new(), |l| l.to_string()) });
    let _ = store::save(&file(FRIENDS), &all.iter().map(write).collect::<Vec<_>>());
}
/// This computer, the way phones know it.
fn me() -> Option<Me> {
    if let Some(me) = vault::find(KEY).and_then(|k| Me::of_text(k.get())) {
        return Some(me);
    }
    let me = Me::new(util::now())?;
    let _ = vault::keep(KEY, &me.id, &Secret::new(me.to_text()));
    Some(me)
}
/// Before the first one of them is there.
fn new(id: &str) -> Phone {
    Phone { id: id.into(), ..Default::default() }
}

impl App {
    fn phone_name(&self) -> String {
        match self.st.cfg.phone.name.trim() {
            "" => std::env::var("COMPUTERNAME").unwrap_or_default(),
            n => n.into(),
        }
    }
    /// Look for phones, or stop doing so, whatever the settings say now.
    pub fn follow_phones(&mut self) {
        let on = self.st.cfg.phone.on;
        if on == self.to.phones.is_some() {
            return;
        }
        self.to.phones = None;
        self.st.phone = Phones { turn: self.st.phone.turn + 1, ..Default::default() };
        self.st.drafts.remove(&Field::PhoneSay);
        self.dirty |= topic::PHONE;
        self.gather();
        if on {
            let Some(me) = me() else { return };
            let turn = self.st.phone.turn;
            let s = Setup { me, name: self.phone_name(), friends: friends(), folder: self.phone_folder(), addresses: Box::new(net::addresses), port: Setup::PORT };
            self.to.phones = Some(smooth_phone::start(s, self.link.post(move |e| Msg::Phone(turn, e))));
        }
    }
    fn phone_folder(&self) -> PathBuf {
        self.downloads_dir().unwrap_or_else(|| file("phone"))
    }
    /// What the phones have to know about the settings has changed.
    pub fn phones_changed(&self) {
        self.tell_phones(Cmd::Name(self.phone_name()));
        self.tell_phones(Cmd::Folder(self.phone_folder()));
    }
    fn tell_phones(&self, c: Cmd) {
        if let Some(p) = &self.to.phones {
            p.tell(c);
        }
    }
    fn ask_phone(&self, id: &str, a: Ask) {
        self.tell_phones(Cmd::Ask(id.into(), a));
    }
    /// Call out for them: the network is another one, or there has been none for a while.
    pub fn look_at_phones(&self) {
        self.tell_phones(Cmd::Look);
    }
    /// As long as somebody looks for a new one, those are let in that we do not know.
    pub fn seek_phones(&mut self) {
        let looking = self.to.phones.is_some() && self.page() == Some(Page::Phone);
        let p = &mut self.st.phone;
        if p.looking != looking {
            (p.looking, p.failed, p.asks) = (looking, None, None);
            self.tell_phones(Cmd::Strangers(looking));
            self.dirty |= topic::PHONE;
        }
    }

    // What they tell.

    pub fn phone(&mut self, turn: u32, e: Event) {
        if self.to.phones.is_none() || self.st.phone.turn != turn {
            // Said before they were switched off.
            return;
        }
        match e {
            Event::Near(v) => self.phones_near(v),
            Event::Friends(v) => self.phone_friends(&v),
            Event::Failed(id, why) => self.st.phone.failed = Some((id, why)),
            Event::Here(d) => self.phone_here(d),
            Event::Said(id, s) => self.phone_said(&id, s),
            Event::Picture(name, bytes) => self.phone_picture(&name, &bytes),
            Event::Moving(m) => self.phone_moving(m),
        }
        self.dirty |= topic::PHONE;
    }
    fn phones_near(&mut self, v: Vec<Near>) {
        let p = &mut self.st.phone;
        p.near = v;
        // Another try is on its way.
        if p.failed.as_ref().is_some_and(|f| p.near.iter().any(|n| n.id == f.0 && n.pairing != Pairing::None)) {
            p.failed = None;
        }
        let friends: Vec<(String, bool)> = p.near.iter().filter(|n| n.pairing == Pairing::Done).map(|n| (n.id.clone(), n.here)).collect();
        p.all.retain(|x| friends.iter().any(|f| f.0 == x.id));
        for (id, here) in &friends {
            if p.get(id).is_none() {
                p.all.push(new(id));
            }
            if let Some(x) = p.get_mut(id).filter(|_| !here) {
                // What it said last is not true for long.
                (x.battery, x.signal, x.asked, x.older) = (None, None, None, None);
            }
        }
        if p.rings.as_ref().is_some_and(|r| !p.here(&r.phone)) {
            p.rings = None;
        }
        if p.only.as_ref().is_some_and(|o| p.get(o).is_none()) {
            self.take_up(None);
            self.st.phone.only = None;
        }
        self.forget_faces();
    }
    fn phone_friends(&mut self, v: &[Friend]) {
        keep(v);
        let p = &mut self.st.phone;
        let come: Vec<&Friend> = v.iter().filter(|f| p.get(&f.id).is_none()).collect();
        let gone = p.all.iter().find(|x| !v.iter().any(|f| f.id == x.id)).map(|x| p.named(&x.id).to_string());
        p.all.extend(come.iter().map(|f| new(&f.id)));
        if let Some(f) = come.first() {
            p.failed = None;
            self.set(|c| c.bar.bring(Island::Phone));
            self.say(tr("Linked"), &f.name);
        } else if let Some(name) = gone {
            // It does without us. What was done here is known already.
            self.say(tr("No longer linked"), &name);
        }
        if v.is_empty() {
            self.set(|c| c.bar.order.retain(|i| *i != Island::Phone));
        }
    }
    fn phone_here(&mut self, d: Device) {
        let Some(p) = self.st.phone.get_mut(&d.id) else { return };
        p.mute = !d.tells_notes();
        p.hears = d.hears;
        // It tells all of its notifications again, except for those that are gone.
        p.begged = Some((1, Instant::now()));
        p.stale = p.notes.iter().map(|n| n.id.clone()).collect();
        p.stale_at = Some(Instant::now() + AGAIN);
        let texts = p.told || p.asked.is_some();
        self.after(Tick::Phone, BEG.as_millis() as u64);
        if texts {
            self.ask_texts(&d.id);
        } else if self.panel() == Some(&What::Phone) {
            self.show_texts();
        }
    }
    fn phone_said(&mut self, id: &str, s: Said) {
        let name = self.st.phone.named(id).to_string();
        let Some(p) = self.st.phone.get_mut(id) else { return };
        match s {
            Said::Battery(b) => p.battery = Some(b),
            Said::Signal(s) => p.signal = Some(s),
            Said::Note(n) => self.phone_note(id, n),
            Said::NoteGone(n) => {
                p.begged = None;
                self.phone_note_gone(id, &n);
            }
            Said::Call(c) => self.phone_call(id, c),
            Said::CallOver => self.call_over(id),
            Said::Texts(v) => self.phone_texts(id, v),
            Said::People(ids) => {
                p.people = Default::default();
                for some in ids.chunks(CARDS) {
                    self.ask_phone(id, Ask::Cards(some.to_vec()));
                }
            }
            Said::Cards(v) => v.iter().for_each(|c| p.people.add(c)),
            Said::Clip(t) => {
                if self.copy(&t) {
                    if self.st.cfg.feeds.clipboard {
                        self.keep(StashKind::Text(t));
                    }
                    self.say(&tr("Copied on {}").replace("{}", &name), tr("Ready to be pasted here"));
                }
            }
            Said::Words(t) | Said::Link(t) => {
                // Without the list of what was copied there is no other place to find it again.
                if self.st.cfg.feeds.clipboard {
                    self.keep(StashKind::Text(t.clone()));
                } else {
                    self.copy(&t);
                }
                self.say_to(&tr("From {}").replace("{}", &name), &t, To::Handed(t.clone()), Duration::ZERO);
            }
            Said::Hello(t) => self.say(&name, if t.is_empty() { tr("Says hello") } else { &t }),
            // They come as something that moves.
            Said::File(_) => {}
        }
    }

    // Notifications.

    /// Ask it for all of them, for the `n`th time since it is here.
    fn beg(&mut self, id: &str, n: u8) {
        let Some(p) = self.st.phone.get_mut(id) else { return };
        p.begged = Some((n, Instant::now()));
        self.after(Tick::Phone, BEG.as_millis() as u64);
        self.ask_phone(id, Ask::Notes);
        self.dirty |= topic::PHONE;
    }
    fn phone_note(&mut self, id: &str, mut n: Note) {
        let Some(p) = self.st.phone.get_mut(id) else { return };
        p.begged = None;
        p.stale.retain(|s| *s != n.id);
        let before = p.notes.iter().position(|x| x.id == n.id).map(|i| p.notes.remove(i));
        n.at = n.at.or(before.as_ref().and_then(|b| b.at)).or(Some(util::now()));
        let i = p.notes.partition_point(|x| x.at > n.at);
        p.notes.insert(i, n.clone());
        p.notes.truncate(NOTES);
        let other = before.is_none_or(|b| (&b.title, &b.body) != (&n.title, &n.body));
        if other {
            p.said.retain(|s| s.0 != n.id);
        }
        // One that cannot be put away only says how things are: a song, a call, a download.
        let news = n.clear && !n.quiet && other;
        let p = &self.st.phone;
        let seen = self.panel() == Some(&What::Phone) && p.tab == PhoneTab::Notes && p.now().is_some_and(|p| p.id == id);
        if self.st.cfg.phone.tell && news && !seen {
            let note = notify::Note { id: 0, app: n.app, aumid: String::new(), title: n.title, body: n.body, at: util::now(), face: None, link: None };
            self.toast(note, To::Phone(id.into(), Some(n.id)));
        }
    }
    fn phone_note_gone(&mut self, id: &str, note: &str) {
        let Some(p) = self.st.phone.get_mut(id) else { return };
        p.notes.retain(|n| n.id != note);
        p.said.retain(|s| s.0 != note);
        p.stale.retain(|n| n != note);
        self.told(|t| matches!(&t.to, To::Phone(p, Some(n)) if p == id && n == note));
        let p = &self.st.phone;
        if p.open.as_ref() == Some(&Talk::Note(note.into())) && p.now().is_some_and(|p| p.id == id) {
            self.take_up(None);
        }
        self.forget_faces();
    }
    fn phone_picture(&mut self, name: &str, bytes: &[u8]) {
        let wanted = self.st.phone.all.iter().any(|p| p.notes.iter().any(|n| n.picture == name));
        if let (true, Ok(p)) = (wanted, image::decode(bytes, 128)) {
            self.st.icons.borrow_mut().insert(format!("{PHONE}{name}"), Some(Bitmap::new(p.w, p.h, p.bgra)));
            self.dirty |= topic::ICONS;
        }
    }
    /// Pictures go when the notifications do that they belong to.
    fn forget_faces(&self) {
        let used = |name: &str| self.st.phone.all.iter().any(|p| p.notes.iter().any(|n| n.picture == name));
        self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(PHONE).is_none_or(used) || k.starts_with(view::SMALL));
    }
    /// The pictures in the conversation that is open, and no others.
    fn text_faces(&mut self) {
        let texts = self.st.phone.thread().map_or(&[][..], |t| &t.texts);
        let small = |t: &'_ Text| t.files.iter().map(|f| f.small.clone()).enumerate().filter(|f| !f.1.is_empty()).map(|(i, b)| (view::small(t, i), b)).collect::<Vec<_>>();
        let all: Vec<(String, Vec<u8>)> = texts.iter().flat_map(small).collect();
        let mut icons = self.st.icons.borrow_mut();
        icons.retain(|k, _| !k.starts_with(view::SMALL) || all.iter().any(|a| a.0 == *k));
        for (k, b) in all {
            icons.entry(k).or_insert_with(|| image::decode(&b, 512).ok().map(|p| Bitmap::new(p.w, p.h, p.bgra)));
        }
    }
    /// Enough has been said about what has come.
    fn phone_told(&mut self) {
        self.told(|t| matches!(t.to, To::Phone(..) | To::Handed(_)));
    }

    // Calls.

    fn phone_call(&mut self, id: &str, call: Call) {
        match call.stage {
            Stage::Rings if self.st.cfg.phone.tell && !self.quiet() => {
                let before = self.st.phone.rings.take().filter(|r| r.phone == id);
                if before.is_none() {
                    crate::uia::announce(self, &format!("{} {}", tr("Incoming call"), view::caller(&call)));
                }
                self.st.phone.rings = Some(Rings { phone: id.into(), call, hushed: before.is_some_and(|r| r.hushed), until: Instant::now() + RINGING });
                self.dirty |= topic::LIVE;
            }
            Stage::Rings => {}
            Stage::Talks => self.call_over(id),
            Stage::Missed => {
                self.call_over(id);
                if self.st.cfg.phone.tell {
                    let app = self.st.phone.named(id).to_string();
                    let note = notify::Note { id: 0, app, aumid: String::new(), title: view::caller(&call), body: tr("Missed call").into(), at: util::now(), face: None, link: None };
                    self.toast(note, To::Phone(id.into(), None));
                }
            }
        }
    }
    fn call_over(&mut self, id: &str) {
        self.st.phone.rings.take_if(|r| r.phone == id);
        self.dirty |= topic::LIVE;
    }

    // Text messages.

    /// The last ones of every conversation, and the names behind the numbers.
    fn ask_texts(&mut self, id: &str) {
        let open = self.st.phone.now().is_some_and(|p| p.id == id).then(|| self.st.phone.open.clone()).flatten();
        let Some(p) = self.st.phone.get_mut(id).filter(|p| p.can(&Ask::Threads)) else { return };
        p.asked = Some(Instant::now());
        let people = p.people.list.is_empty();
        self.after(Tick::Phone, ANSWER.as_millis() as u64);
        self.ask_phone(id, Ask::Threads);
        if people {
            self.ask_phone(id, Ask::People);
        }
        if let Some(Talk::Thread(t)) = open {
            self.ask_thread(id, t, None);
        }
    }
    fn ask_thread(&mut self, id: &str, thread: i64, before: Option<i64>) {
        let Some(p) = self.st.phone.get_mut(id).filter(|_| thread >= 0) else { return };
        p.older = Some(Older { thread, before, since: Instant::now() });
        self.after(Tick::Phone, ANSWER.as_millis() as u64);
        self.ask_phone(id, Ask::Thread { id: thread, before, many: MANY });
    }
    fn phone_texts(&mut self, id: &str, v: Vec<Text>) {
        let shown = self.panel() == Some(&What::Phone);
        let p = &mut self.st.phone;
        let here = p.now().is_some_and(|p| p.id == id);
        let Some(x) = p.get_mut(id) else { return };
        // It tells the last message of each conversation on its own, so one alone says nothing about what came before.
        let about = x.older.take_if(|o| v.iter().all(|t| t.thread == o.thread && o.before.is_none_or(|b| t.at <= b)) && (v.len() != 1 || o.before.is_some()));
        let few = (v.len() as i64) < MANY;
        x.threads.add(v);
        let known = x.threads.settle();
        if let Some(t) = about.filter(|_| few).and_then(|o| x.threads.0.iter_mut().find(|t| t.id == o.thread)) {
            t.whole = true;
        }
        (x.asked, x.told) = (None, true);
        for (was, now) in known {
            for u in p.unsent.iter_mut().filter(|u| u.0 == id && u.1 == Talk::Thread(was)) {
                u.1 = Talk::Thread(now);
            }
            if here && p.open == Some(Talk::Thread(was)) {
                p.open = Some(Talk::Thread(now));
            }
        }
        if here {
            self.text_faces();
        }
        if shown && here {
            self.read_thread();
        }
    }
    /// What is open now has been seen.
    fn read_thread(&mut self) {
        let p = &mut self.st.phone;
        if let (Some(at), Some(id)) = (p.thread().and_then(|t| Some((t.id, t.last()?.at))), p.now().map(|p| p.id.clone())) {
            if let Some(p) = p.get_mut(&id) {
                p.read.insert(at.0, at.1);
            }
        }
    }

    // Files.

    fn phone_moving(&mut self, m: Moving) {
        let p = &mut self.st.phone;
        let (id, out, over) = (m.phone.clone(), m.out, m.state != Way::Going);
        match p.moving.iter_mut().find(|x| x.0.id == m.id) {
            Some(x) => x.0 = m,
            None => p.moving.push((m, Instant::now())),
        }
        // Those that belong together are told of together.
        if over && !p.moving.iter().any(|(m, _)| m.phone == id && m.out == out && m.state == Way::Going) {
            let done = p.moving.extract_if(.., |(m, _)| m.phone == id && m.out == out).map(|x| x.0).collect();
            if out {
                self.files_sent(&id, done);
            } else {
                self.files_came(&id, done);
            }
        }
        self.gather();
    }
    fn files_sent(&mut self, id: &str, v: Vec<Moving>) {
        let name = self.st.phone.named(id).to_string();
        let names = |v: Vec<&Moving>| v.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ");
        let failed: Vec<&Moving> = v.iter().filter(|m| matches!(m.state, Way::Failed(why) if why != Why::Stopped)).collect();
        let done: Vec<&Moving> = v.iter().filter(|m| m.state == Way::Done).collect();
        if !failed.is_empty() {
            self.say(&tr("Not sent to {}").replace("{}", &name), &names(failed));
        } else if !done.is_empty() {
            self.say(&tr("Sent to {}").replace("{}", &name), &names(done));
        }
    }
    fn files_came(&mut self, id: &str, v: Vec<Moving>) {
        let name = self.st.phone.named(id).to_string();
        for m in v {
            match m.state {
                Way::Done => self.has_come(Got { path: m.path.to_string_lossy().into_owned(), size: m.done, at: util::now(), from: name.clone() }, Some(&name)),
                Way::Failed(why) if why != Why::Stopped => {
                    let what = if why == Why::Disk { tr("It could not be written to the disk") } else { tr("The connection has broken off") };
                    self.say(&m.name, what);
                }
                _ => {}
            }
        }
    }
    fn send_files(&mut self, v: Vec<String>) {
        let p = &self.st.phone;
        let Some(id) = p.ready().map(|p| p.id.clone()) else { return self.phone_away() };
        let (v, others): (Vec<PathBuf>, Vec<PathBuf>) = v.into_iter().map(PathBuf::from).partition(|p| p.is_file());
        if v.is_empty() {
            let folder = others.iter().any(|p| p.exists());
            return if folder { self.tell(tr("Folders cannot be sent"), tr("Only the files in them")) } else { self.tell(tr("It is no longer there"), tr("The file was moved or deleted")) };
        }
        if self.panel() != Some(&What::Phone) {
            let what = if let [one] = &v[..] { base(&one.to_string_lossy()).to_string() } else { plural(v.len() as u64, "file", "files") };
            let title = tr("On its way to {}").replace("{}", p.named(&id));
            self.tell(&title, &what);
        }
        self.tell_phones(Cmd::Send(id, v));
    }
    pub fn phone_files(&mut self, v: Vec<String>) {
        if !v.is_empty() {
            self.send_files(v);
        }
    }
    fn phone_away(&mut self) {
        let p = &self.st.phone;
        let name = p.now().map_or(String::new(), |x| p.named(&x.id).to_string());
        self.tell(tr("The phone is not here"), &name);
    }
    /// The pill tells it, which cannot be seen as long as something is open.
    fn tell(&mut self, title: &str, body: &str) {
        self.close(true);
        self.say(title, body);
    }
    /// Hand over something that was copied.
    fn hand_over(&mut self, k: &StashKind) {
        let Some(id) = self.st.phone.ready().map(|p| p.id.clone()) else { return self.phone_away() };
        let words = match k {
            StashKind::Files(f) => return self.send_files(f.clone()),
            StashKind::Image(p) => return self.send_files(vec![p.clone()]),
            StashKind::Text(t) | StashKind::Code { code: t, .. } => t.clone(),
        };
        let title = tr("Sent to {}").replace("{}", self.st.phone.named(&id));
        self.tell(&title, words.trim());
        self.ask_phone(&id, if is_link(&words) { Ask::Link(words.trim().into()) } else { Ask::Clip(words) });
    }

    // The panel.

    /// The panel is about to be shown.
    pub fn open_phones(&mut self) {
        self.phone_told();
        self.st.drafts.remove(&Field::PhoneFind);
        if self.st.phone.left.take().is_some_and(|t| t.elapsed() > LINGER) {
            self.take_up(None);
        }
        self.show_texts();
        self.read_thread();
    }
    /// The messages are about to be shown: ask for them, unless that has been done.
    fn show_texts(&mut self) {
        let p = &self.st.phone;
        // Meanwhile somebody may have allowed it to tell its notifications.
        if let Some(id) = p.ready().filter(|x| p.tab == PhoneTab::Notes && x.silent()).map(|x| x.id.clone()) {
            return self.beg(&id, BEGS + 1);
        }
        if let Some(id) = p.ready().filter(|x| p.tab == PhoneTab::Texts && !x.told && x.asked.is_none()).map(|x| x.id.clone()) {
            self.ask_texts(&id);
        }
    }
    /// Turn to this, or to nothing. What is being written stays with whom it is meant for.
    fn take_up(&mut self, talk: Option<Talk>) {
        let words = self.st.drafts.remove(&Field::PhoneSay).map_or(String::new(), |t| t.text);
        let p = &mut self.st.phone;
        let phone = p.only.clone().or_else(|| p.now().map(|p| p.id.clone())).unwrap_or_default();
        if let Some(o) = p.open.take().filter(|_| !words.trim().is_empty()) {
            p.unsent.push((phone.clone(), o, words));
        }
        let kept = talk.as_ref().and_then(|t| p.unsent.iter().position(|u| u.0 == phone && u.1 == *t));
        let words = kept.map(|i| p.unsent.remove(i).2).unwrap_or_default();
        if talk.is_some() {
            // Another phone that comes is not to take its place: there the same number may mean somebody else.
            p.only = Some(phone);
        }
        (p.open, p.page) = (talk, p.page + 1);
        self.st.drafts.insert(Field::PhoneSay, TextBox::new(&words));
        self.text_faces();
        if self.st.field == Some(Field::PhoneSay) {
            self.set_field(None);
        }
        self.dirty |= topic::PHONE | topic::EDIT;
    }
    /// `write`: the caret goes where an answer is written.
    fn open_talk(&mut self, talk: Talk, from: At, write: bool) {
        self.phone_told();
        self.st.phone.tab = if matches!(talk, Talk::Note(_)) { PhoneTab::Notes } else { PhoneTab::Texts };
        if self.panel() != Some(&What::Phone) {
            self.act(Act::Open(What::Phone), from);
        }
        if self.st.phone.open.as_ref() != Some(&talk) {
            self.take_up(Some(talk));
            let p = &self.st.phone;
            if let Some((t, id)) = p.thread().map(|t| t.id).zip(p.ready().map(|p| p.id.clone())) {
                self.ask_thread(&id, t, None);
            }
        }
        self.read_thread();
        if write && self.st.phone.answer("").is_some() {
            self.set_field(Some(Field::PhoneSay));
        }
        self.reveal = true;
        self.dirty |= topic::PHONE;
    }
    fn write_to(&mut self, number: String, from: At) {
        let p = &mut self.st.phone;
        let Some(id) = p.now().map(|p| p.id.clone()) else { return };
        let Some(t) = p.get_mut(&id).map(|p| p.threads.begin(vec![number])) else { return };
        self.open_talk(Talk::Thread(t), from, true);
    }
    /// Send what is written in the field.
    pub fn phone_say(&mut self) {
        let words = self.st.draft(Field::PhoneSay).trim().to_string();
        if words.is_empty() {
            return;
        }
        let Some(a) = self.st.phone.answer(&words) else {
            if self.st.phone.ready().is_none() {
                self.phone_away();
            }
            return;
        };
        let p = &mut self.st.phone;
        let Some(id) = p.now().map(|p| p.id.clone()) else { return };
        let open = p.open.clone();
        self.st.drafts.insert(Field::PhoneSay, TextBox::default());
        match (open, p.get_mut(&id)) {
            (Some(Talk::Thread(t)), Some(p)) => p.threads.write(t, &words, util::now() * 1000),
            (Some(Talk::Note(n)), Some(p)) => p.said.push((n, words)),
            _ => {}
        }
        self.ask_phone(&id, a);
        self.read_thread();
        self.dirty |= topic::PHONE | topic::EDIT;
    }
    /// Enter in the field for looking somebody up: the first one of the list.
    pub fn phone_found(&mut self) {
        let first = self.st.phone.now().and_then(|p| find(&p.threads, &p.people, self.st.draft(Field::PhoneFind)).into_iter().next());
        let at = self.keyboard();
        self.st.drafts.remove(&Field::PhoneFind);
        match first {
            Some(Contact::Thread(t)) => self.open_talk(Talk::Thread(t), at, true),
            Some(Contact::Number(_, n)) => self.write_to(n, at),
            None => {}
        }
    }
    /// Put it away, here and there.
    fn dismiss_on_phone(&mut self, phone: &str, note: &str) {
        self.phone_note_gone(phone, note);
        self.ask_phone(phone, Ask::Dismiss(note.into()));
        self.dirty |= topic::PHONE;
    }

    pub fn on_phone(&mut self, a: OnPhone, at: At) {
        let ready = self.st.phone.ready().map(|p| p.id.clone());
        match a {
            OnPhone::Show => {
                self.phone_told();
                self.act(Act::Toggle(What::Phone), at);
            }
            OnPhone::Tab(t) => {
                if self.st.phone.tab != t {
                    self.take_up(None);
                    self.st.phone.tab = t;
                    self.show_texts();
                }
            }
            OnPhone::Choose(id) => {
                self.take_up(None);
                self.st.phone.only = Some(id);
                self.show_texts();
            }
            OnPhone::Open(t) => {
                // Whoever has been found needs no more looking for.
                self.st.drafts.remove(&Field::PhoneFind);
                self.open_talk(t, at, true);
            }
            OnPhone::OpenAt(id, note) => {
                if self.st.phone.now().is_none_or(|p| p.id != id) {
                    self.take_up(None);
                    self.st.phone.only = Some(id);
                }
                if self.st.phone.now().is_some_and(|p| p.note(&note).is_some()) {
                    self.open_talk(Talk::Note(note), at, true);
                } else {
                    self.phone_told();
                    self.act(Act::Open(What::Phone), at);
                }
            }
            OnPhone::Write(n) => {
                self.st.drafts.remove(&Field::PhoneFind);
                self.write_to(n, at);
            }
            OnPhone::Older => {
                let first = self.st.phone.thread().map(|t| (t.id, t.texts.iter().find(|t| t.id != 0).map(|t| t.at)));
                if let (Some(id), Some((t, before))) = (ready, first) {
                    self.ask_thread(&id, t, before);
                }
            }
            OnPhone::Again => {
                if let Some(id) = ready {
                    self.ask_texts(&id);
                }
            }
            OnPhone::Beg => {
                if let Some(id) = ready {
                    self.beg(&id, BEGS);
                }
            }
            OnPhone::Dismiss(id, note) => self.dismiss_on_phone(&id, &note),
            OnPhone::DismissAll => {
                let Some(id) = ready else { return };
                let all: Vec<String> = self.st.phone.get(&id).map_or(vec![], |p| p.notes.iter().filter(|n| n.clear).map(|n| n.id.clone()).collect());
                all.iter().for_each(|n| self.dismiss_on_phone(&id, n));
            }
            OnPhone::Press(note, action) => {
                if let Some(id) = ready {
                    self.ask_phone(&id, Ask::Press(note, action));
                }
            }
            OnPhone::Ring => {
                if let Some(id) = ready {
                    self.ask_phone(&id, Ask::Ring);
                    let title = tr("{} rings").replace("{}", self.st.phone.named(&id));
                    self.tell(&title, tr("Until somebody finds it"));
                }
            }
            OnPhone::Silence => {
                if let Some(r) = &mut self.st.phone.rings {
                    r.hushed = true;
                    let id = r.phone.clone();
                    self.ask_phone(&id, Ask::Silence);
                }
                self.dirty |= topic::LIVE;
            }
            OnPhone::Ignore => {
                self.st.phone.rings = None;
                self.dirty |= topic::LIVE;
            }
            OnPhone::Clip => match clipboard::read(self.link_host()) {
                Some(clipboard::Clip::Text(t)) if !t.trim().is_empty() => {
                    let Some(id) = ready else { return self.phone_away() };
                    let title = tr("Copied to {}").replace("{}", self.st.phone.named(&id));
                    self.tell(&title, tr("Ready to be pasted there"));
                    self.ask_phone(&id, Ask::Clip(t));
                }
                Some(clipboard::Clip::Files(f)) => {
                    self.close(true);
                    self.send_files(f);
                }
                // The clipboard here has the picture as a file already.
                Some(_) => match self.st.stash.items.iter().map(|i| &i.kind).find(|k| matches!(k, StashKind::Image(_))).cloned() {
                    Some(k) => self.hand_over(&k),
                    None => self.tell(tr("Nothing has been copied"), ""),
                },
                None => self.tell(tr("Nothing has been copied"), ""),
            },
            OnPhone::Kept(id) => {
                if let Some(k) = self.st.stash.get(id).map(|i| i.kind.clone()) {
                    self.hand_over(&k);
                }
            }
            OnPhone::Files => {
                self.close(false);
                jobs::choose_files(&self.link, Msg::PhoneFiles);
            }
            OnPhone::Send(v) => self.send_files(v),
            OnPhone::Stop(id) => self.tell_phones(Cmd::Stop(id)),
            OnPhone::Told => self.phone_told(),
            OnPhone::Look => self.look_at_phones(),
            OnPhone::Pair(id) => {
                self.st.phone.failed = None;
                self.tell_phones(Cmd::Pair(id));
            }
            OnPhone::Answer(id, yes) => self.tell_phones(Cmd::Answer(id, yes)),
            OnPhone::Forget(id) if self.st.phone.asks.as_ref() != Some(&id) => self.st.phone.asks = Some(id),
            OnPhone::Forget(id) => {
                if self.st.phone.now().is_some_and(|p| p.id == id) {
                    self.take_up(None);
                }
                let p = &mut self.st.phone;
                p.asks = None;
                p.all.retain(|x| x.id != id);
                p.near.retain(|n| n.id != id);
                p.unsent.retain(|u| u.0 != id);
                self.tell_phones(Cmd::Forget(id));
            }
            OnPhone::Stay => self.st.phone.asks = None,
        }
        self.dirty |= topic::PHONE;
    }
    /// Some time has passed: what it has not told again is gone, and what it has not answered will not come.
    pub fn phone_tick(&mut self) {
        let now = Instant::now();
        let mut next = None::<Instant>;
        let mut gone = vec![];
        let here = self.st.phone.all.iter().filter(|p| self.st.phone.here(&p.id));
        let beg: Vec<(String, u8)> = here.filter_map(|p| p.begged.filter(|(n, t)| *n < BEGS && *t + BEG <= now).map(|b| (p.id.clone(), b.0 + 1))).collect();
        beg.iter().for_each(|(id, n)| self.beg(id, *n));
        for p in &mut self.st.phone.all {
            if p.stale_at.is_some_and(|t| t <= now) {
                p.stale_at = None;
                gone.extend(std::mem::take(&mut p.stale).into_iter().map(|n| (p.id.clone(), n)));
            }
            p.older.take_if(|o| o.since + ANSWER <= now);
            let later = |t: Option<Instant>| t.filter(|t| *t > now);
            let waits = [p.stale_at, p.older.as_ref().map(|o| o.since + ANSWER), later(p.asked.map(|t| t + ANSWER)), later(p.begged.map(|b| b.1 + BEG))];
            next = waits.into_iter().flatten().chain(next).min();
        }
        for (id, n) in gone {
            self.phone_note_gone(&id, &n);
        }
        if let Some(t) = next {
            self.at(Tick::Phone, t);
        }
        self.dirty |= topic::PHONE;
    }
    /// `false` when the key means nothing here.
    pub fn phone_key(&mut self, k: VIRTUAL_KEY, ctrl: bool) -> bool {
        if self.panel() != Some(&What::Phone) || self.shown.menu.is_some() || ctrl {
            return false;
        }
        if k == VK_F5 {
            self.look_at_phones();
            return true;
        }
        // Fields of a single line have no use for these.
        let ours = matches!(self.st.field, Some(Field::PhoneFind | Field::PhoneSay)) && matches!(k, VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT);
        if self.focus.is_some() || self.st.field.is_some() && !ours {
            return false;
        }
        let p = &self.st.phone;
        let (all, open) = (view::list(&self.st), p.open.clone());
        let place = open.as_ref().and_then(|o| all.iter().position(|t| t == o));
        match (k, open) {
            (VK_UP | VK_DOWN, _) => {
                let next = place.map_or(0, |i| if k == VK_UP { i.saturating_sub(1) } else { (i + 1).min(all.len().saturating_sub(1)) });
                if let Some(t) = all.get(next).filter(|_| place != Some(next)).cloned() {
                    // Whoever writes goes on writing, and whoever looks for somebody goes on looking.
                    let field = self.st.field;
                    self.open_talk(t, self.keyboard(), field == Some(Field::PhoneSay));
                    if field == Some(Field::PhoneFind) {
                        self.set_field(field);
                    }
                }
            }
            (VK_PRIOR | VK_NEXT, Some(_)) => self.page_phone(k == VK_NEXT),
            (VK_RETURN, Some(_)) if p.answer("").is_some() => self.set_field(Some(Field::PhoneSay)),
            (VK_DELETE, Some(Talk::Note(n))) => {
                let Some((id, true)) = p.ready().map(|p| (p.id.clone(), p.note(&n).is_some_and(|n| n.clear))) else { return true };
                // The next one takes its place, so that one key is enough for a row of them.
                let next = place.and_then(|i| all.get(i + 1).or(i.checked_sub(1).and_then(|i| all.get(i)))).cloned();
                self.dismiss_on_phone(&id, &n);
                if let Some(t) = next {
                    self.open_talk(t, self.keyboard(), false);
                }
            }
            _ => return false,
        }
        true
    }
    /// A screenful further, or back.
    fn page_phone(&mut self, on: bool) {
        let Some((n, slot)) = self.front() else { return };
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let by = (s.page.view() - 40.0) * if on { 1.0 } else { -1.0 };
            // A place that is not on the list means what is open.
            s.page.scroll(cx, &What::Phone, by, (-1.0, -1.0))
        });
    }
}
