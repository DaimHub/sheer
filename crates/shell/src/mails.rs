//! Letters: looking after the mailboxes, saying when something has come, and what can be done with it then.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::jobs::{self, Msg};
use crate::state::*;
use crate::views::{mail as view, topic};
use smooth_core::codes;
use smooth_core::config::MailBox;
use smooth_core::edit::TextBox;
use smooth_core::i18n::{plural, tr};
use smooth_core::mail::{self as core, Letter, Place as Folder, Service};
use smooth_core::reading::joined;
use smooth_core::search::encode;
use smooth_platform::mail::{self as os, Account, Ask, Event, Text, Trouble};
use smooth_platform::vault::{self, Secret};
use std::rc::Rc;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// The texts of so many letters are kept, to go back to them at once.
const TEXTS: usize = 30;
/// Whoever comes back within this time still finds the same letter open.
const LINGER: Duration = Duration::from_secs(180);

fn account(b: &MailBox) -> Option<Account> {
    let (host, port) = core::server(&b.server)?;
    Some(Account { address: b.address.clone(), users: core::users(&b.address, &b.user, &host), host, port })
}

impl App {
    /// Look after the mailboxes in the settings, and no others.
    pub fn follow_mail(&mut self) {
        let all = &self.st.cfg.mail.boxes;
        let m = &mut self.st.mail;
        m.boxes.retain(|b| all.contains(&b.of));
        self.to.mail.retain(|w| m.boxes.iter().any(|b| b.turn == w.0));
        for of in all {
            if m.boxes.iter().any(|b| b.of == *of) {
                continue;
            }
            m.turn += 1;
            let turn = m.turn;
            let watch = account(of).and_then(|a| os::watch(a, self.link.post(move |e| Msg::Mail(turn, e))));
            self.to.mail.extend(watch.map(|w| (turn, w)));
            m.boxes.push(Inbox { of: of.clone(), turn, way: None, letters: vec![], bin: false, archive: false });
        }
        m.boxes.sort_by_key(|b| all.iter().position(|of| *of == b.of));
        let known = |address: &str| m.boxes.iter().any(|b| b.of.address == address);
        m.texts.retain(|t| known(&t.0.address));
        m.codes.retain(|c| known(&c.0.address));
        if m.only.as_ref().is_some_and(|o| !known(o)) {
            m.only = None;
        }
        if m.open.as_ref().is_some_and(|o| !known(&o.at.address)) {
            (m.open, m.page) = (None, m.page + 1);
        }
        self.list_mail();
    }
    fn list_mail(&mut self) {
        self.st.mail.list = self.st.mail.listed();
        self.dirty |= topic::MAIL;
    }
    fn ask_mail(&self, address: &str, what: Ask) {
        let turn = self.st.mail.inbox(address).map(|b| b.turn);
        if let Some((_, w)) = self.to.mail.iter().find(|w| Some(w.0) == turn) {
            w.ask(what);
        }
    }
    /// Ask for new letters. A password that has not been taken is left alone: trying it over and over could get the
    /// mailbox locked.
    pub fn look_at_mail(&self) {
        for b in self.st.mail.boxes.iter().filter(|b| !matches!(b.way, Some(Err(Trouble::Refused(_) | Trouble::NoKey)))) {
            self.ask_mail(&b.of.address, Ask::Look);
        }
    }

    /// Something a mailbox has to tell.
    pub fn mail(&mut self, turn: u32, e: Event) {
        let Some(b) = self.st.mail.boxes.iter_mut().find(|b| b.turn == turn) else { return };
        let address = b.of.address.clone();
        match e {
            Event::Way(r) => {
                let back = r.is_ok();
                b.way = Some(r);
                // What could not be read without a connection is asked for again, but only once: it may be what breaks it.
                let missed = |o: &&mut Reading| o.at.address == address && !o.again && matches!(o.text, Some(Err(_)));
                if let Some(o) = self.st.mail.open.as_mut().filter(|o| back && missed(o)) {
                    (o.text, o.again) = (None, true);
                    let uid = o.at.uid;
                    self.ask_mail(&address, Ask::Read(uid));
                }
            }
            Event::Inbox(i) => {
                (b.letters, b.bin, b.archive) = (i.letters, i.bin, i.archive);
                let m = &mut self.st.mail;
                // It may have been read somewhere else in the meantime.
                let now = m.open.as_ref().and_then(|o| m.get(&o.at)).cloned();
                if let (Some(o), Some(l)) = (&mut m.open, now) {
                    o.letter = l;
                }
                let news = |v: &[LetterAt]| v.iter().any(|at| self.st.mail.get(at).is_some_and(|l| !l.seen));
                if self.st.telling().any(|t| matches!(&t.to, To::Mail(v) if !news(v))) {
                    self.mail_told();
                }
            }
            Event::New(v) => self.letters_come(&address, v),
            Event::Text(uid, r) => self.letter_text(LetterAt { address, uid }, r),
            Event::Not(why) => self.say(tr("The mailbox has not done it"), if why.is_empty() { &address } else { &why }),
        }
        self.list_mail();
    }
    fn letters_come(&mut self, address: &str, new: Vec<Letter>) {
        // A code is worth more than the news that there is a letter with it.
        for l in &new {
            if self.offer_code(&l.subject, l.sender()) {
                return;
            }
        }
        if let Some(l) = new.iter().find(|l| self.st.cfg.alerts.codes && codes::promised(&l.subject)) {
            let at = LetterAt { address: address.into(), uid: l.uid };
            self.ask_mail(address, Ask::Read(l.uid));
            return self.st.mail.codes.push((at, new));
        }
        self.tell_letters(address, new);
    }
    /// The code is there, or whatever came instead of it.
    fn code_came(&mut self, at: &LetterAt, r: &Result<Text, Trouble>) {
        while let Some(i) = self.st.mail.codes.iter().position(|c| c.0 == *at) {
            let (_, new) = self.st.mail.codes.remove(i);
            let l = new.iter().find(|l| l.uid == at.uid);
            let code = l.zip(r.as_ref().ok()).and_then(|(l, t)| Some((codes::in_letter(&l.subject, t.lines.iter().map(|x| x.text.as_str()))?, l)));
            match code {
                Some((code, l)) => self.show_code(code, l.sender()),
                None => self.tell_letters(&at.address, new),
            }
        }
    }
    fn tell_letters(&mut self, address: &str, new: Vec<Letter>) {
        if !self.st.cfg.mail.tell || self.quiet() || self.panel() == Some(&What::Mail) {
            return;
        }
        // Several of them, one right after the other, share the bar.
        let mut all: Vec<LetterAt> = new.iter().map(|l| LetterAt { address: address.into(), uid: l.uid }).collect();
        if let Some(v) = self.st.telling().find_map(|t| if let To::Mail(v) = &t.to { Some(v) } else { None }) {
            let before: Vec<_> = v.iter().filter(|at| !all.contains(at)).cloned().collect();
            all.extend(before);
        }
        let letters: Vec<&Letter> = all.iter().filter_map(|at| self.st.mail.get(at)).collect();
        let (title, body) = match letters[..] {
            [] => return,
            [l] => (l.sender().to_string(), view::subject(l).to_string()),
            _ => {
                let mut from: Vec<&str> = vec![];
                for l in &letters {
                    if !from.contains(&l.sender()) {
                        from.push(l.sender());
                    }
                }
                (plural(letters.len() as u64, "new mail", "new mails"), from.join(", "))
            }
        };
        self.say_to(&title, &body, To::Mail(all), Duration::ZERO);
    }
    /// Enough has been said about what has come.
    fn mail_told(&mut self) {
        self.told(|t| matches!(t.to, To::Mail(_)));
    }

    // Reading.

    fn letter_text(&mut self, at: LetterAt, r: Result<Text, Trouble>) {
        self.code_came(&at, &r);
        let r = r.map(Rc::new);
        let m = &mut self.st.mail;
        if let Ok(t) = &r {
            m.texts.retain(|t| t.0 != at);
            m.texts.push_front((at.clone(), t.clone()));
            m.texts.truncate(TEXTS);
        }
        if let Some(o) = m.open.as_mut().filter(|o| o.at == at) {
            let read = r.is_ok();
            o.text = Some(r);
            m.page += 1;
            if read && self.panel() == Some(&What::Mail) {
                self.mark(&[at], true);
            }
        }
    }
    /// The panel is about to be shown.
    pub fn open_mails(&mut self) {
        self.mail_told();
        let m = &mut self.st.mail;
        if m.left.take().is_some_and(|t| t.elapsed() > LINGER) {
            (m.open, m.page) = (None, m.page + 1);
            self.list_mail();
        }
    }
    fn open_letter(&mut self, at: LetterAt, from: At) {
        self.mail_told();
        let Some(letter) = self.st.mail.get(&at).cloned() else {
            return self.say(tr("The mail is no longer there"), "");
        };
        if self.panel() != Some(&What::Mail) {
            self.act(Act::Open(What::Mail), from);
        }
        let m = &mut self.st.mail;
        let text = m.texts.iter().find(|t| t.0 == at).map(|t| Ok(t.1.clone()));
        let known = text.is_some();
        (m.open, m.page) = (Some(Reading { at: at.clone(), letter, text, again: false }), m.page + 1);
        if known {
            self.mark(&[at], true);
        } else {
            self.ask_mail(&at.address, Ask::Read(at.uid));
        }
        self.list_mail();
        self.reveal = true;
    }
    /// They have been read, or are to look as if they had not.
    fn mark(&mut self, all: &[LetterAt], seen: bool) {
        let mut asks = vec![];
        for b in &mut self.st.mail.boxes {
            let mut uids = vec![];
            for l in b.letters.iter_mut().filter(|l| l.seen != seen && all.iter().any(|at| at.uid == l.uid && at.address == b.of.address)) {
                l.seen = seen;
                uids.push(l.uid);
            }
            if !uids.is_empty() {
                asks.push((b.of.address.clone(), Ask::Seen(uids, seen)));
            }
        }
        for (address, a) in asks {
            self.ask_mail(&address, a);
        }
        if let Some(o) = self.st.mail.open.as_mut().filter(|o| all.contains(&o.at)) {
            o.letter.seen = seen;
        }
        self.list_mail();
    }
    fn put_away(&mut self, at: &LetterAt, to: Folder) {
        let m = &mut self.st.mail;
        let Some(b) = m.boxes.iter_mut().find(|b| b.of.address == at.address).filter(|b| if to == Folder::Bin { b.bin } else { b.archive }) else { return };
        b.letters.retain(|l| l.uid != at.uid);
        if m.is_open(at) {
            (m.open, m.page) = (None, m.page + 1);
        }
        self.told(|t| matches!(&t.to, To::Mail(v) if v.contains(at)));
        self.ask_mail(&at.address, Ask::Move(at.uid, to));
        self.list_mail();
    }

    pub fn on_mail(&mut self, a: OnMail, at: At) {
        match a {
            OnMail::Show => {
                self.mail_told();
                self.act(Act::Toggle(What::Mail), at);
            }
            OnMail::Only(o) => {
                self.st.mail.only = o;
                self.list_mail();
            }
            OnMail::Unread(on) => {
                self.st.mail.unread = on;
                self.list_mail();
            }
            OnMail::Look => self.look_at_mail(),
            OnMail::Open(l) => self.open_letter(l, at),
            OnMail::Seen(l, yes) => {
                self.mail_told();
                self.mark(&[l], yes);
            }
            OnMail::AllSeen => {
                let all = self.st.mail.list.clone();
                self.mark(&all, true);
            }
            OnMail::Move(l, to) => self.put_away(&l, to),
            OnMail::Told => self.mail_told(),
            OnMail::Reply(l) => {
                if let Some(x) = self.st.mail.letter(&l) {
                    let to = format!("mailto:{}?subject={}", x.address, encode(&core::reply(&x.subject)));
                    self.act(Act::Url(to), at);
                }
            }
            OnMail::Browse(l) => {
                if let Some(page) = view::page(&self.st, &l) {
                    self.act(Act::Url(page), at);
                }
            }
            OnMail::Copy(l) => {
                if let Some(t) = self.st.mail.texts.iter().find(|t| t.0 == l).map(|t| joined(&t.1.lines)) {
                    if self.copy(&t) {
                        self.close(true);
                        self.say(tr("Copied"), "");
                    }
                }
            }
            OnMail::Again(address) => {
                let Some(of) = self.st.mail.inbox(&address).map(|b| b.of.clone()) else { return };
                self.act(Act::Open(What::Settings(Page::Mail)), at);
                for (f, t) in [(Field::MailAddress, &of.address), (Field::MailServer, &of.server), (Field::MailUser, &of.user)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.mail.form = MailForm { service: service(&of), own: true, turn: self.st.mail.form.turn + 1, ..Default::default() };
                self.set_field(Some(Field::MailKey));
                self.dirty |= topic::MAIL;
            }
            OnMail::Drop(address) if self.st.mail.asks.as_ref() != Some(&address) => {
                self.st.mail.asks = Some(address);
                self.dirty |= topic::MAIL;
            }
            OnMail::Drop(address) => {
                self.st.mail.asks = None;
                vault::forget(&os::key_name(&address));
                self.set(|c| c.drop_mailbox(&address));
            }
            OnMail::Stay => {
                self.st.mail.asks = None;
                self.dirty |= topic::MAIL;
            }
        }
    }
    /// `false` when the key means nothing here.
    pub fn mail_key(&mut self, k: VIRTUAL_KEY, ctrl: bool) -> bool {
        if self.panel() != Some(&What::Mail) || self.shown.menu.is_some() || ctrl {
            return false;
        }
        if k == VK_F5 {
            self.look_at_mail();
            return true;
        }
        if self.focus.is_some() {
            return false;
        }
        let m = &self.st.mail;
        let place = m.open.as_ref().and_then(|o| m.list.iter().position(|at| *at == o.at));
        let (at, last) = (m.open.as_ref().map(|o| o.at.clone()), m.list.len().saturating_sub(1));
        match (k, at) {
            (VK_UP | VK_DOWN, _) => {
                let next = place.map_or(0, |i| if k == VK_UP { i.saturating_sub(1) } else { (i + 1).min(last) });
                if let Some(l) = m.list.get(next).filter(|_| place != Some(next)).cloned() {
                    self.on_mail(OnMail::Open(l), self.keyboard());
                }
            }
            (VK_PRIOR | VK_NEXT | VK_SPACE, Some(_)) => self.page_mail(k != VK_PRIOR),
            (VK_DELETE | VK_E, Some(l)) => {
                // The next one takes its place, so that one key is enough for a row of them.
                let next = place.and_then(|i| m.list.get(i + 1).or(i.checked_sub(1).and_then(|i| m.list.get(i)))).cloned();
                self.put_away(&l, if k == VK_E { Folder::Archive } else { Folder::Bin });
                if let Some(next) = next.filter(|_| self.st.mail.open.is_none()) {
                    self.on_mail(OnMail::Open(next), self.keyboard());
                }
            }
            (VK_U, Some(l)) => self.mark(&[l], false),
            (VK_R, Some(l)) => self.on_mail(OnMail::Reply(l), self.keyboard()),
            _ => return false,
        }
        true
    }
    /// A screenful further in the text, or back.
    fn page_mail(&mut self, on: bool) {
        let Some((n, slot)) = self.front() else { return };
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let by = (s.page.view() - 40.0) * if on { 1.0 } else { -1.0 };
            // A place that is not on the list means the text.
            s.page.scroll(cx, &What::Mail, by, (-1.0, -1.0))
        });
    }

    // A new mailbox.

    /// Something is written down about it.
    pub fn mail_edited(&mut self, f: Field) {
        self.st.mail.form.trouble = None;
        match f {
            Field::MailAddress => {
                self.st.mail.form.service = core::service(self.st.draft(f));
                self.guess_server();
                self.later(Tick::Mailbox, 400);
            }
            Field::MailServer => {
                let server = self.st.draft(f).trim().to_string();
                self.st.mail.form.own = !server.is_empty();
            }
            _ => {}
        }
        self.dirty |= topic::MAIL;
    }
    /// Its server, by what is known of the address, unless the user has written one down.
    fn guess_server(&mut self) {
        let form = &self.st.mail.form;
        if form.own {
            return;
        }
        let host = match (form.service, core::domain(self.st.draft(Field::MailAddress))) {
            (Some(s), _) => s.host.to_string(),
            (None, Some(d)) => format!("imap.{}", d.to_lowercase()),
            (None, None) => String::new(),
        };
        self.st.drafts.insert(Field::MailServer, TextBox::new(&host));
        self.dirty |= topic::EDIT;
    }
    /// Many have an address of their own at one of the large ones.
    pub fn who_runs_it(&self) {
        let address = self.st.draft(Field::MailAddress).trim();
        if self.st.mail.form.service.is_none() && core::domain(address).is_some() {
            jobs::mail_service(&self.link, address.into());
        }
    }
    pub fn mail_service(&mut self, address: String, s: Option<&'static Service>) {
        if s.is_some() && self.st.draft(Field::MailAddress).trim() == address {
            self.st.mail.form.service = s;
            self.guess_server();
            self.dirty |= topic::MAIL;
        }
    }
    /// Try the password, which is taken out of its field.
    pub fn add_mail(&mut self) {
        let [address, server, user] = [Field::MailAddress, Field::MailServer, Field::MailUser].map(|f| self.st.draft(f).trim().to_string());
        let form = &mut self.st.mail.form;
        if form.trying || core::domain(&address).is_none() || form.service.is_some_and(|s| s.host.is_empty()) {
            return;
        }
        let b = MailBox { address, server, user };
        let Some(a) = account(&b) else {
            return self.say(tr("This is not the name of a server"), &b.server);
        };
        let key = self.st.drafts.get_mut(&Field::MailKey).map(|t| Secret::new(std::mem::take(&mut t.text)));
        let Some(key) = key.filter(|k| !k.get().is_empty()) else {
            return self.set_field(Some(Field::MailKey));
        };
        let made = form.service.filter(|s| !s.keys.is_empty()).and_then(|_| core::closed_up(key.get()));
        let key = made.map_or(key, Secret::new);
        (form.trying, form.trouble, form.turn) = (true, None, form.turn + 1);
        jobs::try_mail(&self.link, form.turn, b, a, key);
        self.set_field(None);
        self.st.drafts.remove(&Field::MailKey);
        self.dirty |= topic::MAIL | topic::EDIT;
    }
    pub fn mail_tried(&mut self, turn: u32, b: MailBox, r: Result<(), Trouble>) {
        let form = &mut self.st.mail.form;
        let same = form.turn == turn;
        if same {
            (form.trying, form.trouble) = (false, r.clone().err());
        }
        self.dirty |= topic::MAIL;
        if r.is_err() {
            return;
        }
        if same {
            for f in [Field::MailAddress, Field::MailServer, Field::MailUser] {
                self.st.drafts.insert(f, TextBox::default());
            }
            self.st.mail.form = MailForm { turn, ..Default::default() };
            self.dirty |= topic::EDIT;
        }
        let address = b.address.clone();
        let known = self.st.cfg.mail.boxes.contains(&b);
        self.set(|c| c.add_mailbox(b));
        if known {
            // Its password is another one now.
            self.ask_mail(&address, Ask::Look);
        }
        self.say(tr("Connected"), &address);
    }
}
/// Who runs a mailbox that is in the settings.
pub fn service(of: &MailBox) -> Option<&'static Service> {
    core::server(&of.server).and_then(|(host, _)| core::at_host(&host)).or_else(|| core::service(&of.address))
}
