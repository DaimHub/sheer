//! Letters: the list of them on one side, the one that is open on the other.
use super::home::ago;
use crate::mails::service;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Para, Shared};
use smooth_compose::reading::begins_rtl;
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{capital, long_date, plural, tr};
use smooth_core::mail::{domain, Letter, Part, Place as Folder};
use smooth_core::reading::{site, Line};
use smooth_core::search::encode;
use smooth_core::{rect, Rect};
use smooth_platform::mail::{Text, Trouble};
use std::rc::Rc;

const PAD: f32 = 18.0;
const SIDE: f32 = 300.0;
const HEIGHT: f32 = 500.0;
const HEAD: f32 = 46.0;
const ROW: f32 = 54.0;
/// Before there is a mailbox.
const NONE: (f32, f32) = (420.0, 214.0);

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (w, h) = if st.mail.boxes.is_empty() { NONE } else { (920.0, PAD + HEIGHT + 12.0 + 20.0 + PAD) };
    (w.min(ctx.w - 24.0), h.min(ctx.h - 24.0))
}

pub fn subject(l: &Letter) -> &str {
    if l.subject.is_empty() {
        tr("Without a subject")
    } else {
        &l.subject
    }
}
/// How many there are to read, in the least room.
pub fn count(n: usize) -> String {
    if n > 99 {
        "99+".into()
    } else {
        n.to_string()
    }
}
/// How things are, in a few words: what keeps a mailbox shut, or how many there are to read.
pub fn state(st: &State) -> String {
    match (st.mail.stuck().and_then(|b| b.way.as_ref()?.as_ref().err()), st.mail.news()) {
        _ if st.mail.boxes.is_empty() => tr("No mailbox yet").into(),
        (Some(t), _) => trouble(t).0.into(),
        (None, 0) => tr("Everything is read").into(),
        (None, n) if n > 99 => format!("99+ {}", unread(n).split_once(' ').map_or("", |w| w.1)),
        (None, n) => unread(n),
    }
}
fn unread(n: usize) -> String {
    plural(n as u64, "unread mail", "unread mails")
}
/// Whom the island shows: those with something new to say, the latest first and each of them once. When everything is read,
/// it is the one who has written last.
pub fn senders(st: &State, most: usize) -> Vec<&Letter> {
    let any = st.mail.news() > 0;
    let mut all: Vec<&Letter> = st.mail.boxes.iter().flat_map(|b| &b.letters).filter(|l| !any || !l.seen).collect();
    all.sort_by_key(|l| std::cmp::Reverse(l.at));
    let mut out: Vec<&Letter> = vec![];
    for l in all {
        if out.len() == if any { most } else { 1 } {
            break;
        }
        if !out.iter().any(|o| o.address == l.address) {
            out.push(l);
        }
    }
    out
}
/// The same in words: how things are, and who has written.
pub fn tells(st: &State) -> String {
    let who: Vec<&str> = senders(st, 3).into_iter().map(|l| l.sender()).filter(|s| !s.is_empty()).collect();
    match (who.is_empty() || st.mail.stuck().is_some(), st.mail.news()) {
        (true, _) => state(st),
        (_, 0) => format!("{}, {}", state(st), tr("last from {}").replace("{}", who[0])),
        _ => smooth_core::i18n::pair(state(st), who.join(", ")),
    }
}
/// What is in the way, and what is known about it.
pub fn trouble(t: &Trouble) -> (&'static str, String) {
    // Windows puts the number of the error at the end, for programs.
    let plain = |s: &str| s.split(" (os error").next().unwrap_or(s).trim().to_string();
    match t {
        Trouble::Away(why) => (tr("No connection"), plain(why)),
        Trouble::Stranger(why) => (tr("The server could not show who it is, so nothing was sent to it"), plain(why)),
        Trouble::Refused(why) => (tr("The password is not accepted"), plain(why)),
        Trouble::NoKey => (tr("The password is missing"), String::new()),
        Trouble::Not(why) => (tr("The mailbox has not done it"), plain(why)),
    }
}
/// What to call a mailbox where there is little room: as little of its address as tells it from the others.
fn short<'a>(st: &State, address: &'a str) -> &'a str {
    let others = || st.mail.boxes.iter().map(|b| b.of.address.as_str()).filter(|a| *a != address);
    let (who, host) = address.rsplit_once('@').unwrap_or((address, address));
    if !others().any(|a| domain(a) == Some(host)) {
        host
    } else if !others().any(|a| a.split('@').next() == Some(who)) {
        who
    } else {
        address
    }
}
/// The size of a file, which is never nothing.
fn weight(f: &Part) -> String {
    bytes(f.bytes().max(1024))
}
/// Where a letter can be seen as it is meant to look. At Gmail that is the letter itself, elsewhere the mailbox.
pub fn page(st: &State, at: &LetterAt) -> Option<String> {
    let s = service(&st.mail.inbox(&at.address)?.of).filter(|s| !s.site.is_empty())?;
    let id = st.mail.letter(at)?.id.trim_matches(['<', '>']);
    if s.name != "Gmail" || id.is_empty() {
        return Some(s.site.into());
    }
    Some(format!("{}mail/u/?authuser={}#search/rfc822msgid%3A{}", s.site, encode(&at.address), encode(id)))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let m = &st.mail;
    let mut a = ui.p.area().inset(PAD, PAD);
    if m.boxes.is_empty() {
        let b = a.cut_bottom(36.0);
        ui.empty(a, g::MAIL, tr("No mailbox yet"), tr("Gmail, iCloud, Yahoo and all others with IMAP"));
        let label = tr("Add a mailbox");
        let w = ui.p.measure(label, 13.0, 600) + 44.0;
        ui.button(b.center(w, 34.0), None, label, Kind::Primary, Act::Open(What::Settings(Page::Mail)));
        return;
    }
    foot(ui, a.cut_bottom(20.0));
    a.cut_bottom(12.0);

    let mut list = a.cut_left(SIDE);
    a.cut_left(14.0);
    let mut head = list.cut_top(HEAD);
    let b = head.cut_right(32.0);
    ui.icon_button(rect(b.x, b.y, 30.0, 30.0), g::REFRESH, tr("Look for new mails"), Act::Mail(OnMail::Look)).tip = Some(tr("Look for new mails").into());
    if m.list.iter().any(|at| m.get(at).is_some_and(|l| !l.seen)) {
        let b = head.cut_right(32.0);
        ui.icon_button(rect(b.x, b.y, 30.0, 30.0), g::READ, tr("Mark all as read"), Act::Mail(OnMail::AllSeen)).tip = Some(tr("Mark all as read").into());
    }
    ui.text(tr("Mails"), rect(head.x + 4.0, head.y, head.w, 26.0), 19.0, 600, c.text);
    let r = rect(head.x + 4.0, head.y + 26.0, head.w - 4.0, 18.0);
    let name = match &m.boxes[..] {
        [b] => &b.of.address,
        _ => m.only.as_deref().unwrap_or(tr("All mailboxes")),
    };
    let w = (ui.p.measure(name, 12.5, 400).ceil() + 2.0).min(r.w - 18.0);
    ui.text(name, rect(r.x, r.y, w, r.h), 12.5, 400, c.dim);
    ui.p.icon(g::DOWN, rect(r.x + w + 4.0, r.y + 1.0, 12.0, r.h), 9.0, c.faint);
    ui.spot(rect(r.x - 6.0, r.y - 2.0, w + 26.0, r.h + 4.0), name, 8.0, Act::Open(What::Menu(Menu::Mailboxes))).detail = tr("Mailboxes").into();
    list.cut_top(8.0);
    let n = m.news();
    let unread = if n > 0 { format!("{}  {}", tr("Unread"), count(n)) } else { tr("Unread").to_string() };
    ui.segments(list.cut_top(34.0), &[(tr("All mails").to_string(), !m.unread, Act::Mail(OnMail::Unread(false))), (unread, m.unread, Act::Mail(OnMail::Unread(true)))]);
    list.cut_top(8.0);
    if !m.list.is_empty() {
        ui.out.side = Some((list, m.list.len() as f32 * ROW));
    } else if m.boxes.iter().all(|b| b.way.is_none()) {
        ui.empty(list, g::MAIL, tr("One moment…"), "");
    } else if let Some((b, Some(Err(t)))) = m.boxes.iter().map(|b| (b, &b.way)).find(|b| b.1.as_ref().is_some_and(Result::is_err)) {
        ui.empty(list, g::OFFLINE, trouble(t).0, short(st, &b.of.address));
    } else {
        ui.empty(list, g::MAIL, if m.unread { tr("Everything is read") } else { tr("No mails") }, "");
    }

    ui.card(a);
    let mut a = a.inset(8.0, 8.0);
    let Some(o) = &m.open else {
        return idle(ui, a);
    };
    let head = a.cut_top(46.0);
    about(ui, o, head.inset(8.0, 5.0));
    let h = sheet(ui.p.shared(), st, o, a.w).h;
    ui.out.body = Some((a, h.max(a.h)));
}
/// The keys, and what there is to know about the connection.
fn foot(ui: &mut Ui, mut foot: Rect) {
    let (st, c) = (ui.st, ui.c);
    let m = &st.mail;
    let why = |b: &Inbox| b.way.as_ref()?.as_ref().err().map(|t| trouble(t).0);
    if let Some(b) = m.stuck().or_else(|| m.boxes.iter().find(|b| why(b).is_some())) {
        let what = why(b).unwrap_or_default();
        // It is about all of them, or about this one.
        let all = m.boxes.iter().all(|b| why(b) == Some(what));
        let words = if all { what.to_string() } else { format!("{} · {what}", short(st, &b.of.address)) };
        let w = (ui.p.measure(&words, 11.5, 600) + 4.0).min(foot.w * 0.5);
        let r = foot.cut_right(w);
        ui.right(&words, r, 11.5, 600, c.warn);
        let key = matches!(b.way, Some(Err(Trouble::Refused(_) | Trouble::NoKey)));
        let (label, act) = if key { (tr("Sign in again"), OnMail::Again(b.of.address.clone())) } else { (tr("Try again"), OnMail::Look) };
        let s = ui.spot(r.inset(-8.0, -2.0), label, 8.0, Act::Mail(act));
        (s.detail, s.tip) = (words, Some(label.into()));
    }
    // Only those that would do something now.
    let open = m.open.as_ref();
    let has = |what: fn(&Inbox) -> bool| open.is_some_and(|o| m.get(&o.at).is_some() && m.inbox(&o.at.address).is_some_and(what));
    let read = open.is_some_and(|o| m.get(&o.at).is_some_and(|l| l.seen));
    let keys = [
        (!m.list.is_empty(), "↑ ↓", tr("Another mail")),
        (has(|b| b.archive), "E", tr("Archive")),
        (has(|b| b.bin), tr("Del"), tr("Bin")),
        (read, "U", tr("Mark as unread")),
        (open.is_some_and(|o| !o.letter.address.is_empty()), "R", tr("Reply")),
        (true, "Esc", tr("Close")),
    ];
    ui.keys(foot, &keys);
}
/// The right side as long as nothing is open.
fn idle(ui: &mut Ui, a: Rect) {
    let m = &ui.st.mail;
    if let Some(b) = m.stuck() {
        let why = b.way.as_ref().and_then(|w| w.as_ref().err()).map_or(("", String::new()), trouble);
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::KEY, why.0, &b.of.address);
        let w = ui.p.measure(tr("Sign in again"), 13.0, 600) + 44.0;
        let r = rect(a.cx() - w / 2.0, a.cy() + 34.0, w, 34.0);
        ui.button(r, None, tr("Sign in again"), Kind::Primary, Act::Mail(OnMail::Again(b.of.address.clone())));
        return;
    }
    ui.empty(a, g::MAIL, &state(ui.st), if m.list.is_empty() { "" } else { tr("Choose one to read it") });
}
/// Who the open letter is from, and what can be done with it.
fn about(ui: &mut Ui, o: &Reading, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let button = |ui: &mut Ui, r: &mut Rect, glyph, label: &str, act| {
        let b = r.cut_right(34.0).center(32.0, 32.0);
        ui.icon_button(b, glyph, label, act).tip = Some(label.into());
    };
    button(ui, &mut r, g::MORE, tr("More"), Act::Open(What::Menu(Menu::Letter(o.at.clone()))));
    let b = st.mail.inbox(&o.at.address);
    // Once it is gone it is only still to be read.
    if st.mail.get(&o.at).is_some() {
        if b.is_some_and(|b| b.bin) {
            button(ui, &mut r, g::DELETE, tr("Into the bin"), Act::Mail(OnMail::Move(o.at.clone(), Folder::Bin)));
        }
        if b.is_some_and(|b| b.archive) {
            button(ui, &mut r, g::ARCHIVE, tr("Archive"), Act::Mail(OnMail::Move(o.at.clone(), Folder::Archive)));
        }
    }
    if !o.letter.address.is_empty() {
        button(ui, &mut r, g::REPLY, tr("Reply"), Act::Mail(OnMail::Reply(o.at.clone())));
    }
    r.cut_right(8.0);
    face(ui.p, &c, o.letter.sender(), r.cut_left(34.0).center(34.0, 34.0), 1.0);
    r.cut_left(11.0);
    if o.letter.from.is_empty() || o.letter.address.is_empty() {
        return ui.text(if o.letter.sender().is_empty() { tr("Unknown sender") } else { o.letter.sender() }, r, 13.5, 600, c.text);
    }
    ui.text(&o.letter.from, rect(r.x, r.y + 1.0, r.w, 18.0), 13.5, 600, c.text);
    ui.text(&o.letter.address, rect(r.x, r.y + 19.0, r.w, 16.0), 11.5, 400, c.dim);
}

/// The list.
pub fn side(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let m = &st.mail;
    let mut a = ui.p.area();
    for at in &m.list {
        let r = a.cut_top(ROW);
        let Some(l) = m.get(at) else { continue };
        let (on, q) = (m.is_open(at), r.inset(2.0, 1.5));
        if on {
            ui.out.ring = Some((q, ROW_CORNER));
        }
        if ui.p.sees(r) {
            let mut q = q.inset(9.0, (q.h - 38.0) / 2.0);
            let f = q.cut_left(32.0).center(32.0, 32.0);
            face(ui.p, &c, l.sender(), f, 1.0);
            if !l.seen {
                // On its rim, with a gap around it.
                ui.p.circle(f.right() - 3.0, f.y + 4.0, 6.5, c.solid);
                ui.p.circle(f.right() - 3.0, f.y + 4.0, 4.5, c.accent);
            }
            q.cut_left(10.0);
            q.cut_right(2.0);
            let mut top = q.cut_top(20.0);
            let when = ago(st, l.at);
            let w = ui.p.measure(&when, 11.0, 400) + 2.0;
            ui.right(&when, top.cut_right(w), 11.0, 400, c.faint);
            top.cut_right(8.0);
            let from = if l.sender().is_empty() { tr("Unknown sender") } else { l.sender() };
            ui.text(from, top, 13.0, if l.seen { 400 } else { 600 }, c.text);
            let mut q = rect(q.x, q.y + 1.0, q.w, 17.0);
            if m.only.is_none() && m.boxes.len() > 1 {
                let name = short(st, &at.address);
                let w = (ui.p.measure(name, 11.0, 400) + 2.0).min(q.w * 0.4);
                ui.right(name, q.cut_right(w), 11.0, 400, c.faint);
                q.cut_right(8.0);
            }
            ui.text(subject(l), q, 12.0, 400, if l.seen { c.dim } else { c.text });
        }
        let words = [if l.seen { "" } else { tr("Not read yet") }, l.sender(), subject(l)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        let s = ui.spot(q, &words, ROW_CORNER, Act::Mail(OnMail::Open(at.clone())));
        s.alt = Act::Open(What::Menu(Menu::Letter(at.clone())));
        s.role = Role::Radio(on);
    }
}

// The text.

/// Room beside the text, inside of what scrolls.
const EDGE: f32 = 14.0;
/// So much further in is what somebody else is quoted with.
const QUOTE: f32 = 14.0;
/// An empty line.
const BLANK: f32 = 9.0;
const CHIP: f32 = 34.0;

/// A line of the text, where it is drawn.
struct Piece<'a> {
    line: &'a Line,
    para: Rc<Para>,
    /// How far in, from the edge where one begins to read it.
    x: f32,
    y: f32,
}
struct Sheet<'a> {
    title: Option<Rc<Para>>,
    when: String,
    when_y: f32,
    /// The files that came with it: which one, and its place.
    files: Vec<(usize, Rect)>,
    pieces: Vec<Piece<'a>>,
    /// Where what else there is to say has its place.
    end: f32,
    h: f32,
}
fn text(o: &Reading) -> Option<&Text> {
    o.text.as_ref()?.as_ref().ok().map(|t| &**t)
}
/// All of the letter in an area of this width. What has been laid out before costs nothing again.
fn sheet<'a>(sh: &Shared, st: &State, o: &'a Reading, w: f32) -> Sheet<'a> {
    let room = w - 2.0 * EDGE;
    // The first letter of a line says how it is read. One without any goes on like the one before it.
    let mut rtl = begins_rtl(subject(&o.letter)).unwrap_or(st.rtl);
    let title = sh.para(subject(&o.letter), 19.0, 600, room, rtl);
    let mut y = 8.0 + title.as_ref().map_or(0.0, |t| t.h) + 3.0;
    let local = smooth_platform::util::to_local(o.letter.at);
    let day = Date::of(local);
    let year = if day.y == st.today().y { String::new() } else { format!(" {}", day.y) };
    let (when, when_y) = (format!("{}{year}, {}", capital(&long_date(day)), st.clock(minutes(local))), y);
    y += 18.0 + 12.0;
    let (mut files, mut pieces) = (vec![], vec![]);
    if let Some(t) = text(o) {
        let mut x = EDGE;
        for (i, f) in t.files.iter().enumerate() {
            let w = (sh.measure(&f.name, 12.5, 600, None).0 + sh.measure(&weight(f), 11.5, 400, None).0 + 62.0).ceil().min(room);
            if x > EDGE && x + w > EDGE + room {
                (x, y) = (EDGE, y + CHIP + 6.0);
            }
            files.push((i, rect(x, y, w, CHIP)));
            x += w + 6.0;
        }
        if !files.is_empty() {
            y += CHIP + 14.0;
        }
        for line in &t.lines {
            if line.text.is_empty() {
                y += BLANK;
                continue;
            }
            let x = EDGE + line.quoted.min(5) as f32 * QUOTE;
            let (size, weight) = if line.head { (16.0, 600) } else { (13.5, 400) };
            rtl = begins_rtl(&line.text).unwrap_or(rtl);
            let Some(para) = sh.para(&line.text, size, weight, (w - x - EDGE).max(40.0), rtl) else { continue };
            let h = para.h;
            pieces.push(Piece { line, para, x, y });
            y += h + 3.0;
        }
    }
    Sheet { title, when, when_y, files, pieces, end: y, h: y + 40.0 }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(o) = &st.mail.open else { return };
    let a = ui.p.area();
    let s = sheet(ui.p.shared(), st, o, a.w);
    if let Some(t) = &s.title {
        ui.p.para(t, EDGE, 8.0, c.text);
    }
    ui.text(&s.when, rect(EDGE, s.when_y, a.w - 2.0 * EDGE, 18.0), 12.0, 400, c.faint);
    let t = match &o.text {
        None => return ui.text(tr("One moment…"), rect(EDGE, s.end, a.w - 2.0 * EDGE, 20.0), 13.0, 400, c.faint),
        Some(Err(t)) => {
            let gone = *t == Trouble::Not(String::new());
            let (what, why) = if gone { (tr("The mail is no longer there"), String::new()) } else { trouble(t) };
            ui.text(what, rect(EDGE, s.end, a.w - 2.0 * EDGE, 20.0), 13.0, 600, c.warn);
            if gone {
                return;
            }
            ui.text(&why, rect(EDGE, s.end + 20.0, a.w - 2.0 * EDGE, 18.0), 12.0, 400, c.dim);
            let w = ui.p.measure(tr("Try again"), 13.0, 600) + 36.0;
            ui.button(rect(EDGE, s.end + 48.0, w, 32.0), None, tr("Try again"), Kind::Normal, Act::Mail(OnMail::Open(o.at.clone())));
            return;
        }
        Some(Ok(t)) => t,
    };
    for (i, r) in &s.files {
        let f = &t.files[*i];
        ui.p.fill(*r, 11.0, c.track);
        let mut q = r.inset(12.0, 0.0);
        ui.p.icon(g::FILE, q.cut_left(16.0), 14.0, c.dim);
        q.cut_left(8.0);
        let size = weight(f);
        let w = ui.p.measure(&size, 11.5, 400).ceil() + 2.0;
        ui.right(&size, q.cut_right(w), 11.5, 400, c.faint);
        q.cut_right(8.0);
        ui.text(&f.name, q, 12.5, 600, c.text);
    }
    // What is quoted has a line beside it, which goes on through the gaps.
    let mut bars: Vec<((usize, bool), f32, f32)> = vec![];
    for p in &s.pieces {
        for deep in 0..p.line.quoted.min(5) {
            let of = (deep, p.para.rtl);
            match bars.iter_mut().rev().find(|b| b.0 == of).filter(|b| p.y - b.2 < BLANK + 6.0) {
                Some(b) => b.2 = p.y + p.para.h,
                None => bars.push((of, p.y, p.y + p.para.h)),
            }
        }
    }
    for ((deep, rtl), from, to) in bars {
        ui.p.fill(ui.p.beside(rtl, rect(EDGE + deep as f32 * QUOTE, from, 2.5, to - from)), 1.2, c.track);
    }
    for p in &s.pieces {
        let r = rect(0.0, p.y, a.w, p.para.h);
        if !ui.p.sees(r) {
            continue;
        }
        let links: Vec<_> = p.line.links.iter().map(|l| (l.0, l.1, c.accent)).collect();
        let at = ui.p.beside(p.para.rtl, rect(p.x, p.y, p.para.w, p.para.h));
        ui.p.para_with(&p.para, at.x, at.y, if p.line.quoted > 0 { c.dim } else { c.text }, &links);
        for (from, to, url) in &p.line.links {
            for r in p.para.covers(*from, *to).into_iter().filter(|r| r.w > 0.0) {
                let words: String = p.line.text.chars().skip(*from).take(to - from).collect();
                let r = ui.p.within(&p.para, at.x, at.y, r);
                underline(ui, r, c.accent);
                let s = ui.spot(r.inset(-3.0, -1.0), &words, 6.0, Act::Url(url.clone()));
                s.detail = site(url).into();
                s.tip = Some(site(url).into());
            }
        }
    }
    let r = rect(EDGE, s.end + 4.0, a.w - 2.0 * EDGE, 20.0);
    if t.lines.is_empty() {
        ui.text(tr("There is nothing to read in it"), r, 13.0, 400, c.faint);
    } else if t.cut {
        let words = tr("It is longer than this");
        ui.text(words, r, 12.0, 400, c.faint);
        if page(st, &o.at).is_some() {
            let (at, w) = (r.x + ui.p.measure(words, 12.0, 400) + 12.0, ui.p.measure(tr("Open in the browser"), 13.0, 600) + 32.0);
            ui.button(rect(at, r.cy() - 15.0, w, 30.0), None, tr("Open in the browser"), Kind::Normal, Act::Mail(OnMail::Browse(o.at.clone())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::MailBox;

    fn with(boxes: &[&str]) -> State {
        let mut st = State::new(Default::default(), Default::default());
        st.mail.boxes = boxes.iter().map(|a| Inbox { of: MailBox { address: (*a).into(), ..Default::default() }, turn: 0, way: Some(Ok(())), letters: vec![], bin: true, archive: true }).collect();
        st
    }
    fn letter(uid: u32, at: i64, seen: bool) -> Letter {
        Letter { uid, at, seen, id: format!("<{uid}@example.org>"), ..Default::default() }
    }

    #[test]
    fn short_names_that_tell_mailboxes_apart() {
        let names = |v: &[&str]| {
            let st = with(v);
            v.iter().map(|a| short(&st, a).to_string()).collect::<Vec<_>>()
        };
        assert_eq!(names(&["ada@one.test", "ada@two.test"]), ["one.test", "two.test"]);
        assert_eq!(names(&["ada@one.test", "bob@one.test"]), ["ada", "bob"]);
        assert_eq!(names(&["ada@one.test", "bob@one.test", "ada@two.test"]), ["ada@one.test", "bob", "two.test"]);
    }
    #[test]
    fn what_the_island_says() {
        let mut st = with(&[]);
        assert_eq!(state(&st), "No mailbox yet");
        st.mail.boxes = with(&["ada@one.test", "bob@two.test"]).mail.boxes;
        assert_eq!(state(&st), "Everything is read");
        st.mail.boxes[0].letters = vec![letter(1, 1, false), letter(2, 2, true)];
        assert_eq!(state(&st), "1 unread mail");
        st.mail.boxes[1].letters = (0..120).map(|i| letter(i, 1, false)).collect();
        assert_eq!((state(&st).as_str(), count(st.mail.news()).as_str()), ("99+ unread mails", "99+"));
        // Without a connection it is still true what was known before. A password has to be typed in again.
        st.mail.boxes[0].way = Some(Err(Trouble::Away("gone (os error 10061)".into())));
        assert_eq!(state(&st), "99+ unread mails");
        assert_eq!(trouble(&Trouble::Away("gone (os error 10061)".into())).1, "gone");
        st.mail.boxes[1].way = Some(Err(Trouble::NoKey));
        assert_eq!(state(&st), "The password is missing");
    }
    #[test]
    fn where_a_letter_is_in_the_browser() {
        let mut st = with(&["ada+x@gmail.com", "ada@icloud.com", "ada@example.org"]);
        st.mail.boxes.iter_mut().for_each(|b| b.letters = vec![letter(7, 1, true)]);
        let at = |st: &State, i: usize| page(st, &LetterAt { address: st.mail.boxes[i].of.address.clone(), uid: 7 });
        assert_eq!(at(&st, 0).as_deref(), Some("https://mail.google.com/mail/u/?authuser=ada%2Bx%40gmail.com#search/rfc822msgid%3A7%40example.org"));
        assert_eq!(at(&st, 1).as_deref(), Some("https://www.icloud.com/mail"));
        assert_eq!(at(&st, 2), None);
        assert_eq!(page(&st, &LetterAt { address: "ada@icloud.com".into(), uid: 8 }), None);
    }
    #[test]
    fn what_is_in_the_list() {
        let mut st = with(&["ada@one.test", "bob@two.test"]);
        st.mail.boxes[0].letters = vec![letter(3, 30, false), letter(1, 10, true)];
        st.mail.boxes[1].letters = vec![letter(2, 20, true)];
        let uids = |st: &State| st.mail.listed().iter().map(|a| a.uid).collect::<Vec<_>>();
        assert_eq!(uids(&st), [3, 2, 1]);
        st.mail.only = Some("ada@one.test".into());
        assert_eq!(uids(&st), [3, 1]);
        (st.mail.only, st.mail.unread) = (None, true);
        assert_eq!(uids(&st), [3]);
        let at = LetterAt { address: "bob@two.test".into(), uid: 2 };
        st.mail.open = Some(Reading { at, letter: letter(2, 20, true), text: None, again: false });
        assert_eq!(uids(&st), [3, 2]);
    }
}
