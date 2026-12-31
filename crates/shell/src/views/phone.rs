//! The phone: what it says and its messages on one side, on the other what is open, to be answered.
use super::bar::percent;
use super::home::ago;
use crate::icons::PHONE;
use crate::phones::ANSWER;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Para, Shared};
use smooth_compose::reading::begins_rtl;
use smooth_compose::{Align, TextStyle};
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{capital, long_date, plural, tr};
use smooth_core::phone::{Battery, Call, Note};
use smooth_core::reading::{links, site};
use smooth_core::texts::{find, pretty, Attached, Contact, Text, Thread, Way};
use smooth_core::{rect, Rect};
use smooth_phone::{Ask, Moving, No, State as Goes};
use smooth_platform::util::to_local;
use std::rc::Rc;
use std::time::Instant;

const PAD: f32 = 18.0;
const SIDE: f32 = 300.0;
const HEIGHT: f32 = 500.0;
const HEAD: f32 = 46.0;
const ROW: f32 = 54.0;
const FIELD: f32 = 38.0;
/// Before there is a phone.
const NONE: (f32, f32) = (420.0, 214.0);

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (w, h) = if st.phone.all.is_empty() { NONE } else { (920.0, PAD + HEIGHT + 12.0 + 20.0 + PAD) };
    (w.min(ctx.w - 24.0), h.min(ctx.h - 24.0))
}

/// Who is calling.
pub fn caller(c: &Call) -> String {
    match (c.name.as_str(), c.number.as_str()) {
        ("", "") => tr("Hidden number").into(),
        ("", n) => pretty(n),
        (name, _) => name.into(),
    }
}
/// All that a notification says.
pub fn words(n: &Note) -> String {
    [n.title.as_str(), n.body.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}
pub fn charge(b: Battery) -> String {
    percent(b.percent as f32 / 100.0)
}
/// Whether it should be plugged in soon.
pub fn low(b: Battery) -> bool {
    b.percent <= 15 && !b.charging
}
/// How the one on show is, in a few words.
pub fn state(st: &State) -> String {
    match st.phone.now() {
        None => tr("No phone yet").into(),
        Some(p) if !st.phone.here(&p.id) => tr("Out of reach").into(),
        Some(p) => how(p),
    }
}
/// The same for one that is here.
pub fn how(p: &Phone) -> String {
    let battery = p.battery.map(|b| if b.charging { tr("{}, charging").replace("{}", &charge(b)) } else { charge(b) });
    let net = p.signal.as_ref().map(|s| s.net.clone()).filter(|n| !n.is_empty());
    let all: Vec<String> = [battery, net].into_iter().flatten().collect();
    if all.is_empty() {
        tr("Connected").into()
    } else {
        all.join(" · ")
    }
}
/// Why it has not become a friend.
pub fn refusal(n: No) -> &'static str {
    match n {
        No::Refused => tr("It was refused there"),
        No::Late => tr("Nobody has answered on it"),
        No::Clocks => tr("The clocks of the two do not agree"),
        No::Lost => tr("The connection has broken off"),
    }
}
/// How many there are that somebody may want to read.
pub fn news(p: &Phone) -> usize {
    p.notes.iter().filter(|n| n.clear).count()
}
/// What stands for it on the bar. While there is something to read on it, it does not look like the bell of Windows either.
pub fn sign(p: Option<&Phone>) -> char {
    if p.is_some_and(|p| news(p) > 0) {
        g::PHONE_NEWS
    } else {
        g::PHONE
    }
}
/// The last of them from each app, the latest first.
pub fn apps(p: &Phone, most: usize) -> Vec<&Note> {
    let mut out: Vec<&Note> = vec![];
    for n in p.notes.iter().filter(|n| n.clear) {
        if out.len() < most && !out.iter().any(|o| o.app == n.app) {
            out.push(n);
        }
    }
    out
}
/// The same, and what it has to say.
pub fn about(st: &State) -> String {
    let p = st.phone.ready();
    let n = p.map_or(0, news);
    let notes = (n > 0).then(|| plural(n as u64, "notification", "notifications"));
    let from = p.map(|p| apps(p, 3).into_iter().map(|n| n.app.as_str()).filter(|a| !a.is_empty()).collect::<Vec<_>>().join(", ")).filter(|a| !a.is_empty());
    let notes = notes.map(|n| [Some(n), from].into_iter().flatten().collect::<Vec<_>>().join(": "));
    [Some(state(st)), notes].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// Whom the list of messages shows.
fn contacts(st: &State, p: &Phone) -> Vec<Contact> {
    let empty = |id: i64| p.threads.get(id).is_none_or(|t| t.texts.is_empty()) && st.phone.open != Some(Talk::Thread(id));
    let mut v = find(&p.threads, &p.people, st.draft(Field::PhoneFind));
    v.retain(|c| !matches!(c, Contact::Thread(id) if empty(*id)));
    // One that has just been begun has no place among the others yet.
    if let Some(i) = v.iter().position(|c| matches!(c, Contact::Thread(id) if p.threads.get(*id).is_some_and(|t| t.texts.is_empty()))) {
        v[..=i].rotate_right(1);
    }
    v
}
/// What can be opened in the list, from the top.
pub fn list(st: &State) -> Vec<Talk> {
    let Some(p) = st.phone.now() else { return vec![] };
    match st.phone.tab {
        PhoneTab::Notes => p.notes.iter().map(|n| Talk::Note(n.id.clone())).collect(),
        PhoneTab::Texts => contacts(st, p).into_iter().filter_map(|c| if let Contact::Thread(t) = c { Some(Talk::Thread(t)) } else { None }).collect(),
    }
}
/// Who is in a conversation.
fn who(p: &Phone, t: &Thread) -> String {
    if t.who.is_empty() {
        tr("Unknown sender").into()
    } else {
        p.people.call_all(&t.who)
    }
}
/// What a message says in one line.
fn briefly(t: &Text) -> String {
    let words = match (t.words.is_empty(), t.files.first()) {
        (true, Some(f)) => kind(f).into(),
        _ => t.words.replace('\n', " "),
    };
    if t.way == Way::In {
        words
    } else {
        format!("{} {words}", tr("You:"))
    }
}
fn kind(f: &Attached) -> &'static str {
    match f.kind.split('/').next().unwrap_or("") {
        "image" => tr("Picture"),
        "video" => tr("Video"),
        "audio" => tr("Voice message"),
        _ => tr("Attachment"),
    }
}
/// What the small version of a picture in a message is kept under.
pub const SMALL: &str = "phone:text/";
pub fn small(t: &Text, i: usize) -> String {
    format!("{SMALL}{}/{}/{i}", t.thread, t.id)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let Some(p) = st.phone.now() else {
        let b = a.cut_bottom(36.0);
        ui.empty(a, g::PHONE, tr("No phone yet"), tr("Any with Android and the free app KDE Connect"));
        let label = tr("Link a phone");
        let w = ui.p.measure(label, 13.0, 600) + 44.0;
        ui.button(b.center(w, 34.0), None, label, Kind::Primary, Act::Open(What::Settings(Page::Phone)));
        return;
    };
    let here = st.phone.here(&p.id);
    foot(ui, here, a.cut_bottom(20.0));
    a.cut_bottom(12.0);

    let mut side = a.cut_left(SIDE);
    a.cut_left(14.0);
    let mut head = side.cut_top(HEAD);
    if here && news(p) > 0 && st.phone.tab == PhoneTab::Notes {
        let b = head.cut_right(32.0);
        ui.icon_button(rect(b.x, b.y, 30.0, 30.0), g::DELETE, tr("Dismiss all"), Act::Phone(OnPhone::DismissAll)).tip = Some(tr("Dismiss all").into());
    }
    // Its name leads back to the phone itself.
    let name = st.phone.named(&p.id);
    let several = st.phone.all.len() > 1;
    let w = (ui.p.measure(name, 19.0, 600).ceil() + 2.0).min(head.w - 30.0);
    let act = if several { Act::Open(What::Menu(Menu::Phones)) } else { Act::Phone(OnPhone::Choose(p.id.clone())) };
    ui.spot(rect(head.x - 4.0, head.y - 2.0, (w + if several { 36.0 } else { 16.0 }).max(120.0), HEAD - 1.0), name, 10.0, act).detail = state(st);
    ui.text(name, rect(head.x + 4.0, head.y, w, 26.0), 19.0, 600, c.text);
    if several {
        ui.p.icon(g::DOWN, rect(head.x + w + 10.0, head.y + 2.0, 12.0, 26.0), 10.0, c.faint);
    }
    ui.text(&state(st), rect(head.x + 4.0, head.y + 26.0, head.w - 4.0, 18.0), 12.5, 400, if here { c.dim } else { c.faint });
    side.cut_top(8.0);
    let with = |label: &str, n: usize| if n > 0 { format!("{label}  {}", super::mail::count(n)) } else { label.to_string() };
    let tabs = [
        (with(tr("Notifications"), news(p)), st.phone.tab == PhoneTab::Notes, Act::Phone(OnPhone::Tab(PhoneTab::Notes))),
        (with(tr("Messages"), p.talks().filter(|t| p.unread(t)).count()), st.phone.tab == PhoneTab::Texts, Act::Phone(OnPhone::Tab(PhoneTab::Texts))),
    ];
    ui.segments(side.cut_top(34.0), &tabs);
    side.cut_top(8.0);
    match st.phone.tab {
        PhoneTab::Notes if p.notes.is_empty() => no_notes(ui, p, here, side),
        PhoneTab::Notes => ui.out.side = Some((side, p.notes.len() as f32 * ROW)),
        PhoneTab::Texts => {
            let n = contacts(st, p).len();
            if n > 0 || p.told {
                ui.field(side.cut_top(34.0), Field::PhoneFind, tr("Name or number"), Some(g::SEARCH), 13.0);
                side.cut_top(8.0);
            }
            if n > 0 {
                ui.out.side = Some((side, n as f32 * ROW));
            } else {
                no_texts(ui, p, here, side);
            }
        }
    }

    ui.card(a);
    let a = a.inset(8.0, 8.0);
    match (st.phone.note(), st.phone.thread()) {
        (Some(n), _) => note(ui, p, n, here, a),
        (_, Some(t)) => talk(ui, p, t, here, a),
        _ => itself(ui, p, here, a),
    }
}
/// Why there are no notifications to be seen.
fn no_notes(ui: &mut Ui, p: &Phone, here: bool, r: Rect) {
    let (title, sub, again) = if p.begged.is_none() {
        // It has told some before.
        (tr("Nothing new"), "", None)
    } else if !here {
        (tr("Out of reach"), "", None)
    } else if p.mute {
        (tr("No notifications from this phone"), tr("The app on it does not pass them on"), None)
    } else if p.silent() {
        (tr("No notifications yet"), leave(), Some(Act::Phone(OnPhone::Beg)))
    } else {
        (tr("One moment…"), "", None)
    };
    nothing(ui, g::PHONE_NEWS, title, sub, again, r);
}
/// What to do on a phone that tells no notifications: Android lets no app read them before the user has said so.
pub fn leave() -> &'static str {
    tr("KDE Connect must be allowed to read them. Open it on the phone, tap this PC, then the line about notifications.")
}
/// Why there are no messages to be seen.
fn no_texts(ui: &mut Ui, p: &Phone, here: bool, r: Rect) {
    let late = p.asked.is_some_and(|t| t.elapsed() >= ANSWER);
    let (title, sub, again) = if p.told && !ui.st.draft(Field::PhoneFind).trim().is_empty() {
        (tr("Nobody found"), "", None)
    } else if !here {
        (tr("Out of reach"), "", None)
    } else if !p.can(&Ask::Threads) {
        (tr("No messages from this phone"), tr("The app on it does not pass them on"), None)
    } else if p.told {
        (tr("No messages"), "", None)
    } else if late {
        (tr("The phone does not answer"), tr("Allow KDE Connect to read and send messages there, then ask again"), Some(Act::Phone(OnPhone::Again)))
    } else {
        (tr("One moment…"), "", None)
    };
    nothing(ui, g::CHAT, title, sub, again, r);
}
/// `again`: how to ask the phone once more, if that may help.
fn nothing(ui: &mut Ui, glyph: char, title: &str, sub: &str, again: Option<Act>, r: Rect) {
    let c = ui.c;
    let w = r.w - 30.0;
    let words = if sub.is_empty() { 0.0 } else { ui.p.height(sub, 12.0, 400, w).ceil() + 1.0 };
    let a = r.center(w, 53.0 + words.max(34.0) + 43.0);
    ui.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, c.faint);
    ui.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, c.dim);
    ui.p.text(sub, rect(a.x, a.y + 53.0, a.w, words), TextStyle { size: 12.0, weight: 400, align: Align::Center, color: c.faint, wrap: true });
    if let Some(act) = again {
        let w = ui.p.measure(tr("Ask again"), 13.0, 600) + 36.0;
        ui.button(rect(a.cx() - w / 2.0, a.bottom() - 32.0, w, 32.0), None, tr("Ask again"), Kind::Normal, act);
    }
}
/// The keys, and whether the phone is there.
fn foot(ui: &mut Ui, here: bool, mut foot: Rect) {
    let (st, c) = (ui.st, ui.c);
    if !here && st.phone.open.is_some() {
        let words = tr("Out of reach");
        let r = foot.cut_right(ui.p.measure(words, 11.5, 600) + 4.0);
        ui.right(words, r, 11.5, 600, c.warn);
        let s = ui.spot(r.inset(-8.0, -2.0), tr("Search again"), 8.0, Act::Phone(OnPhone::Look));
        (s.detail, s.tip) = (words.into(), Some(tr("Search again").into()));
    }
    // Only those that would do something now.
    let (writes, answer) = (st.field == Some(Field::PhoneSay), st.phone.answer("").is_some());
    let keys = [
        (!list(st).is_empty(), "↑ ↓", if st.phone.tab == PhoneTab::Notes { tr("Another notification") } else { tr("Another conversation") }),
        (answer, tr("Enter"), if writes { tr("Send") } else { tr("Write") }),
        (!writes && here && st.phone.note().is_some_and(|n| n.clear), tr("Del"), tr("Put away")),
        (true, "Esc", tr("Close")),
    ];
    ui.keys(foot, &keys);
}

/// The phone itself, as long as nothing else is open.
fn itself(ui: &mut Ui, p: &Phone, here: bool, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let moving: Vec<&(Moving, Instant)> = st.phone.moving.iter().filter(|m| m.0.phone == p.id).collect();
    let shown = moving.len().min(3);
    let files = if shown > 0 { 22.0 + shown as f32 * (MOVES + 6.0) } else { 0.0 };
    let mut a = a.center(a.w, 210.0 + files);
    let top = a.cut_top(96.0);
    match p.battery.filter(|_| here) {
        Some(b) => {
            ui.p.ring(top.cx(), top.cy(), 44.0, 6.0, b.percent as f32 / 100.0, if low(b) { c.bad } else { c.accent }, c.track);
        }
        None => ui.p.ring(top.cx(), top.cy(), 44.0, 6.0, 0.0, c.accent, c.track),
    }
    ui.p.icon(g::PHONE, top, 34.0, if here { c.text } else { c.faint });
    a.cut_top(14.0);
    ui.center(st.phone.named(&p.id), a.cut_top(24.0), 17.0, 600, c.text);
    if !here {
        ui.center(tr("Out of reach"), a.cut_top(20.0), 13.0, 400, c.dim);
        ui.center(tr("It has to be in the same network, with KDE Connect allowed to run"), a.cut_top(20.0), 12.0, 400, c.faint);
        a.cut_top(18.0);
        let w = ui.p.measure(tr("Search again"), 13.0, 600) + 40.0;
        ui.button(a.cut_top(34.0).center(w, 34.0), None, tr("Search again"), Kind::Normal, Act::Phone(OnPhone::Look));
        return;
    }
    ui.center(&state(st), a.cut_top(20.0), 13.0, 400, c.dim);
    a.cut_top(22.0);
    let all = [
        (p.can(&Ask::Ring), g::BELL, tr("Make it ring"), Act::Phone(OnPhone::Ring)),
        (true, g::FILE, tr("Send files…"), Act::Phone(OnPhone::Files)),
        (true, g::PASTE, tr("Send the clipboard"), Act::Phone(OnPhone::Clip)),
    ];
    let all: Vec<_> = all.into_iter().filter(|b| b.0).map(|(_, glyph, label, act)| (ui.p.measure(label, 13.0, 600) + 48.0, glyph, label, act)).collect();
    let w = all.iter().map(|b| b.0).sum::<f32>() + (all.len() - 1) as f32 * 8.0;
    let mut row = a.cut_top(34.0).center(w, 34.0);
    for (w, glyph, label, act) in all {
        ui.button(row.cut_left(w), Some(glyph), label, Kind::Normal, act);
        row.cut_left(8.0);
    }
    a.cut_top(22.0);
    for (m, _) in moving.into_iter().take(shown) {
        moves(ui, m, a.cut_top(MOVES).center(420.0_f32.min(a.w - 20.0), MOVES));
        a.cut_top(6.0);
    }
}
const MOVES: f32 = 44.0;
/// A file on its way there or here.
fn moves(ui: &mut Ui, m: &Moving, r: Rect) {
    let c = ui.c;
    ui.p.fill(r, ROW_CORNER, c.track);
    let mut a = r.inset(12.0, 0.0);
    ui.p.icon(if m.out { g::SEND } else { g::DOWNLOAD }, a.cut_left(16.0), 14.0, c.accent);
    a.cut_left(10.0);
    if m.state == Goes::Going {
        ui.icon_button(a.cut_right(28.0).center(28.0, 28.0), g::CLOSE, &smooth_core::i18n::pair(tr("Stop"), &m.name), Act::Phone(OnPhone::Stop(m.id)));
    } else {
        ui.p.icon(g::CHECK, a.cut_right(28.0), 13.0, c.dim);
    }
    a.cut_right(6.0);
    let part = m.size.filter(|n| *n > 0).map(|n| (m.done as f64 / n as f64) as f32);
    let far = part.map_or_else(|| bytes(m.done), percent);
    let line = rect(a.x, a.bottom() - 12.0, a.w, 4.0);
    let mut top = rect(a.x, a.y + 6.0, a.w, 20.0);
    ui.right(&far, top.cut_right(ui.p.measure(&far, 12.0, 600) + 4.0), 12.0, 600, c.dim);
    top.cut_right(8.0);
    ui.text(&m.name, top, 12.5, 600, c.text);
    ui.p.fill(line, 2.0, c.card);
    if let Some(v) = part.filter(|v| *v > 0.0) {
        ui.p.fill(rect(line.x, line.y, (line.w * v.min(1.0)).max(4.0), line.h), 2.0, c.accent);
    }
}

/// Whoever is looked at, above what they say.
struct Top<'a> {
    title: &'a str,
    sub: &'a str,
}
fn top(ui: &mut Ui, t: Top, mut r: Rect, buttons: Vec<(char, &str, Act)>, face: impl FnOnce(&mut Ui, Rect)) {
    let c = ui.c;
    for (glyph, label, act) in buttons {
        let b = r.cut_right(34.0).center(32.0, 32.0);
        ui.icon_button(b, glyph, label, act).tip = Some(label.into());
    }
    r.cut_right(8.0);
    face(ui, r.cut_left(34.0).center(34.0, 34.0));
    r.cut_left(11.0);
    if t.sub.is_empty() {
        return ui.text(t.title, r, 13.5, 600, c.text);
    }
    ui.text(t.title, rect(r.x, r.y + 1.0, r.w, 18.0), 13.5, 600, c.text);
    ui.text(t.sub, rect(r.x, r.y + 19.0, r.w, 16.0), 11.5, 400, c.dim);
}
/// The picture that came with a notification, or the first letter of its app.
pub fn picture(ui: &Ui, app: &str, name: &str, r: Rect) {
    if !ui.p.sees(r) {
        return;
    }
    // Unlike others it is not asked for: only the phone has it.
    let b = ui.st.icons.borrow().get(&format!("{PHONE}{name}")).cloned().flatten().filter(|_| !name.is_empty());
    match b {
        Some(b) => ui.p.image(&b, r, r.h * 0.26, 1.0),
        None => letter(ui.p, &ui.c, app, r),
    }
}
/// In the corner of a picture: this comes from the phone, although the same app may be on the computer as well.
pub fn badge(ui: &Ui, picture: Rect) {
    const SIZE: f32 = 16.0;
    let c = ui.c;
    let r = rect(picture.right() - SIZE + 5.0, picture.bottom() - SIZE + 5.0, SIZE, SIZE);
    ui.p.circle(r.cx(), r.cy(), SIZE / 2.0 + 1.5, c.solid);
    ui.p.circle(r.cx(), r.cy(), SIZE / 2.0, c.accent);
    ui.p.icon(g::PHONE, r, 10.0, c.on_accent);
}
/// Where the answer is written.
fn answer(ui: &mut Ui, mut r: Rect) {
    let empty = ui.st.draft(Field::PhoneSay).trim().is_empty();
    let b = r.cut_right(FIELD);
    r.cut_right(8.0);
    ui.field(r, Field::PhoneSay, tr("Write an answer"), None, 13.5);
    ui.button(b, Some(g::SEND), "", if empty { Kind::Normal } else { Kind::Primary }, Act::Submit(Field::PhoneSay)).label = tr("Send").into();
}

fn note(ui: &mut Ui, p: &Phone, n: &Note, here: bool, mut a: Rect) {
    let st = ui.st;
    let mut buttons = vec![];
    if here && n.clear {
        buttons.push((g::DELETE, tr("Dismiss on the phone too"), Act::Phone(OnPhone::Dismiss(p.id.clone(), n.id.clone()))));
    }
    buttons.push((g::COPY, tr("Copy the text"), Act::Copy(words(n))));
    let when = n.at.map(|t| when(st, t)).unwrap_or_default();
    top(ui, Top { title: &n.app, sub: &when }, a.cut_top(46.0).inset(8.0, 5.0), buttons, |ui, r| picture(ui, &n.app, &n.picture, r));
    if st.phone.answer("").is_some() {
        answer(ui, a.cut_bottom(FIELD + 4.0).inset(4.0, 2.0));
        a.cut_bottom(8.0);
    }
    let h = leaf(ui.p.shared(), st.rtl, p, n, here, a.w).h;
    ui.out.body = Some((a, h.max(a.h)));
}
fn talk(ui: &mut Ui, p: &Phone, t: &Thread, here: bool, mut a: Rect) {
    let st = ui.st;
    let name = who(p, t);
    // Under a name the number says which phone of theirs it is.
    let sub = match &t.who[..] {
        [one] if p.people.name(one).is_some() => pretty(one),
        [_] | [] => String::new(),
        all => plural(all.len() as u64, "person", "people"),
    };
    let more = vec![(g::MORE, tr("More"), Act::Open(What::Menu(Menu::Talk(Talk::Thread(t.id)))))];
    top(ui, Top { title: &name, sub: &sub }, a.cut_top(46.0).inset(8.0, 5.0), more, |ui, r| face(ui.p, &ui.c, &name, r, 1.0));
    if st.phone.answer("").is_some() {
        answer(ui, a.cut_bottom(FIELD + 4.0).inset(4.0, 2.0));
        a.cut_bottom(8.0);
    }
    if t.texts.is_empty() {
        return ui.empty(a, g::CHAT, tr("Nothing written yet"), if here { "" } else { tr("Out of reach") });
    }
    let h = sheet(ui.p.shared(), st, p, t, a.w).h;
    ui.out.body = Some((a, h.max(a.h)));
    ui.out.tail = true;
}
/// `Friday, 3 March, 14:05`, and only the time if it was today.
fn when(st: &State, utc: i64) -> String {
    let local = to_local(utc);
    let (day, time) = (day(st, Date::of(local)), st.clock(minutes(local)));
    format!("{day}, {time}")
}
fn day(st: &State, d: Date) -> String {
    let today = st.today();
    if d == today {
        tr("Today").into()
    } else if d == today.add(-1) {
        tr("Yesterday").into()
    } else if d.y == today.y {
        capital(&long_date(d))
    } else {
        format!("{} {}", capital(&long_date(d)), d.y)
    }
}

/// The list.
pub fn side(ui: &mut Ui) {
    let Some(p) = ui.st.phone.now() else { return };
    let mut a = ui.p.area();
    match ui.st.phone.tab {
        PhoneTab::Notes => {
            for n in &p.notes {
                note_row(ui, n, a.cut_top(ROW));
            }
        }
        PhoneTab::Texts => {
            let all = contacts(ui.st, p);
            for x in all {
                let r = a.cut_top(ROW);
                match x {
                    Contact::Thread(id) => {
                        if let Some(t) = p.threads.get(id) {
                            talk_row(ui, p, t, r);
                        }
                    }
                    Contact::Number(name, n) => {
                        let (title, sub) = if name.is_empty() { (pretty(&n), tr("Write to this number").to_string()) } else { (name, pretty(&n)) };
                        let q = r.inset(2.0, 1.5);
                        ui.spot(q, &title, 13.0, Act::Phone(OnPhone::Write(n))).detail = sub.clone();
                        line(ui, q, false, &title, "", &sub, |ui, r| ui.p.icon(g::ADD, r, 13.0, ui.c.dim));
                    }
                }
            }
        }
    }
}
/// A picture, a name and how long ago, and below them what was said.
fn line(ui: &mut Ui, q: Rect, strong: bool, title: &str, when: &str, sub: &str, face: impl FnOnce(&mut Ui, Rect)) {
    let c = ui.c;
    if !ui.p.sees(q) {
        return;
    }
    let mut q = q.inset(9.0, (q.h - 38.0) / 2.0);
    face(ui, q.cut_left(32.0).center(32.0, 32.0));
    q.cut_left(10.0);
    q.cut_right(2.0);
    let mut top = q.cut_top(20.0);
    if !when.is_empty() {
        let w = ui.p.measure(when, 11.0, 400) + 2.0;
        ui.right(when, top.cut_right(w), 11.0, 400, c.faint);
        top.cut_right(8.0);
    }
    ui.text(title, top, 13.0, if strong { 600 } else { 400 }, c.text);
    ui.text(sub, rect(q.x, q.y + 1.0, q.w, 17.0), 12.0, 400, if strong { c.text } else { c.dim });
}
fn note_row(ui: &mut Ui, n: &Note, r: Rect) {
    let st = ui.st;
    let (talk, q) = (Talk::Note(n.id.clone()), r.inset(2.0, 1.5));
    let on = st.phone.open.as_ref() == Some(&talk);
    if on {
        ui.out.ring = Some((q, ROW_CORNER));
    }
    let (title, body) = if n.title.is_empty() { (&n.app, &n.body) } else { (&n.title, if n.body.is_empty() { &n.app } else { &n.body }) };
    // Of a conversation the last words are the news.
    let body = body.lines().last().unwrap_or("");
    line(ui, q, n.clear, title, &n.at.map(|t| ago(st, t)).unwrap_or_default(), body, |ui, r| picture(ui, &n.app, &n.picture, r));
    let s = ui.spot(q, &format!("{}: {}", n.app, words(n).replace('\n', ", ")), ROW_CORNER, Act::Phone(OnPhone::Open(talk.clone())));
    s.alt = Act::Open(What::Menu(Menu::Talk(talk)));
    s.role = Role::Radio(on);
}
fn talk_row(ui: &mut Ui, p: &Phone, t: &Thread, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (talk, q) = (Talk::Thread(t.id), r.inset(2.0, 1.5));
    let (on, new) = (st.phone.open.as_ref() == Some(&talk), p.unread(t));
    if on {
        ui.out.ring = Some((q, ROW_CORNER));
    }
    let name = who(p, t);
    let (when, last) = t.last().map_or((String::new(), tr("New message").to_string()), |l| (ago(st, l.at / 1000), briefly(l)));
    line(ui, q, new, &name, &when, &last, |ui, r| {
        face(ui.p, &c, &name, r, 1.0);
        if new {
            ui.p.circle(r.right() - 3.0, r.y + 4.0, 6.5, c.solid);
            ui.p.circle(r.right() - 3.0, r.y + 4.0, 4.5, c.accent);
        }
    });
    let words = [if new { tr("Not read yet") } else { "" }, &name, &last].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let s = ui.spot(q, &words, ROW_CORNER, Act::Phone(OnPhone::Open(talk.clone())));
    s.alt = Act::Open(What::Menu(Menu::Talk(talk)));
    s.role = Role::Radio(on);
}

// What is open.

/// Room beside the text, inside of what scrolls.
const EDGE: f32 = 14.0;

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let Some(p) = st.phone.now() else { return };
    match (st.phone.note(), st.phone.thread()) {
        (Some(n), _) => note_body(ui, p, n, st.phone.here(&p.id)),
        (_, Some(t)) => talk_body(ui, p, t),
        _ => {}
    }
}
/// A text whose links can be followed.
fn linked(ui: &mut Ui, text: &str, para: &Rc<Para>, x: f32, y: f32, col: smooth_core::color::Color, link: smooth_core::color::Color) {
    let links = links(text);
    let parts: Vec<_> = links.iter().map(|l| (l.0, l.1, link)).collect();
    ui.p.para_with(para, x, y, col, &parts);
    for (from, to, url) in links {
        for r in para.covers(from, to).into_iter().filter(|r| r.w > 0.0) {
            let r = ui.p.within(para, x, y, r);
            underline(ui, r, link);
            let s = ui.spot(r.inset(-3.0, -1.0), &url, 6.0, Act::Url(url.clone()));
            s.tip = Some(site(&url).into());
        }
    }
}

/// A notification in an area of this width.
struct Leaf<'a> {
    title: Option<Rc<Para>>,
    body: Option<Rc<Para>>,
    body_y: f32,
    /// What can be pressed in it.
    actions: Vec<(&'a str, Rect)>,
    /// What was answered.
    said: Vec<(Text, Option<Rc<Para>>, f32)>,
    h: f32,
}
fn leaf<'a>(sh: &Shared, rtl: bool, p: &Phone, n: &'a Note, here: bool, w: f32) -> Leaf<'a> {
    let room = w - 2.0 * EDGE;
    let some = |s: &str, size, weight| if s.is_empty() { None } else { sh.para(s, size, weight, room, begins_rtl(s).unwrap_or(rtl)) };
    let title = some(&n.title, 17.0, 600);
    let body_y = 8.0 + title.as_ref().map_or(0.0, |t| t.h + 6.0);
    let body = some(&n.body, 13.5, 400);
    let (mut x, mut y) = (EDGE, body_y + body.as_ref().map_or(0.0, |b| b.h) + 16.0);
    let mut actions = vec![];
    for a in n.actions.iter().filter(|_| here) {
        let w = (sh.measure(a, 13.0, 600, None).0 + 32.0).ceil().min(room);
        if x > EDGE && x + w > EDGE + room {
            (x, y) = (EDGE, y + 38.0);
        }
        actions.push((a.as_str(), rect(x, y, w, 32.0)));
        x += w + 6.0;
    }
    y += if actions.is_empty() { 0.0 } else { 48.0 };
    let mut said = vec![];
    for (_, words) in p.said.iter().filter(|s| s.0 == n.id) {
        let para = sh.para(words, 13.5, 400, most(w) - 26.0, begins_rtl(words).unwrap_or(rtl));
        let h = para.as_ref().map_or(0.0, |p| p.h + 16.0);
        said.push((Text { words: words.clone(), way: Way::Sent, ..Default::default() }, para, y));
        y += h + 3.0;
    }
    let h = if said.is_empty() { y } else { y + 22.0 };
    Leaf { title, body, body_y, actions, said, h }
}
fn note_body(ui: &mut Ui, p: &Phone, n: &Note, here: bool) {
    let (c, w) = (ui.c, ui.p.area().w);
    let s = leaf(ui.p.shared(), ui.st.rtl, p, n, here, w);
    if let Some(t) = &s.title {
        ui.p.para(t, EDGE, 8.0, c.text);
    }
    if let Some(b) = &s.body {
        linked(ui, &n.body, b, EDGE, s.body_y, c.text, c.accent);
    }
    for (label, r) in s.actions {
        ui.button(r, None, label, Kind::Normal, Act::Phone(OnPhone::Press(n.id.clone(), label.into())));
    }
    if !s.said.is_empty() {
        ui.right(tr("Sent"), rect(EDGE + 6.0, s.h - 22.0, w - 2.0 * EDGE - 12.0, 16.0), 11.0, 400, c.faint);
    }
    for (x, para, y) in s.said {
        let h = para.as_ref().map_or(0.0, |p| p.h + 16.0);
        bubble(ui, &x, para, rect(EDGE, y, w - 2.0 * EDGE, h));
    }
}

/// A part of a conversation, and how high up it is.
enum Piece<'a> {
    /// What came before can be asked for, or is on its way.
    Older(bool),
    Day(String),
    /// Who says the next one, where there are several.
    From(String),
    Bubble(&'a Text, Option<Rc<Para>>, f32),
    /// Under the last one of several in a row: when it was, or that it has not gone.
    After(String, bool, bool),
}
struct Sheet<'a> {
    pieces: Vec<(Piece<'a>, f32)>,
    h: f32,
}
const PICTURE: f32 = 150.0;
const CHIP: f32 = 34.0;
/// Messages that follow each other within this many milliseconds belong together.
const TOGETHER: i64 = 5 * 60_000;
/// After so many milliseconds without a word from the phone it may never have been sent.
const DOUBT: i64 = 60_000;

/// How wide a message may get.
fn most(w: f32) -> f32 {
    ((w - 2.0 * EDGE) * 0.74).floor()
}
/// How high the things are that came with a message.
fn files(t: &Text) -> f32 {
    t.files.iter().map(|f| if f.small.is_empty() { CHIP } else { PICTURE } + 4.0).sum()
}
fn sheet<'a>(sh: &Shared, st: &State, p: &Phone, t: &'a Thread, w: f32) -> Sheet<'a> {
    let most = most(w);
    let (mut pieces, mut y) = (vec![], 6.0);
    if !t.whole && t.id >= 0 {
        pieces.push((Piece::Older(p.older.as_ref().is_some_and(|o| o.thread == t.id)), y));
        y += 40.0;
    }
    let several = t.who.len() > 1;
    let says = |x: &Text| if x.way == Way::In { x.who.first().cloned().unwrap_or_default() } else { String::new() };
    let mut last = None::<&Text>;
    for (i, x) in t.texts.iter().enumerate() {
        let on = Date::of(to_local(x.at / 1000));
        let same = |o: &Text| (o.way == Way::In) == (x.way == Way::In) && says(o) == says(x);
        let new_day = last.is_none_or(|l| Date::of(to_local(l.at / 1000)) != on);
        if new_day {
            y += if last.is_some() { 12.0 } else { 0.0 };
            pieces.push((Piece::Day(day(st, on)), y));
            y += 26.0;
        }
        if several && x.way == Way::In && (new_day || last.is_none_or(|l| !same(l))) {
            pieces.push((Piece::From(p.people.call(&says(x))), y));
            y += 17.0;
        }
        let para = if x.words.is_empty() { None } else { sh.para(&x.words, 13.5, 400, most - 26.0, begins_rtl(&x.words).unwrap_or(st.rtl)) };
        let h = para.as_ref().map_or(0.0, |p| p.h + 16.0) + files(x);
        pieces.push((Piece::Bubble(x, para, h), y));
        y += h + 3.0;
        // The time stands below the last one of those that belong together.
        let goes_on = t.texts.get(i + 1).is_some_and(|n| same(n) && n.at - x.at < TOGETHER && n.way == x.way && Date::of(to_local(n.at / 1000)) == on);
        if !goes_on {
            let (words, bad) = match x.way {
                Way::Failed => (tr("Not sent").to_string(), true),
                Way::Waiting if x.id == 0 && super::bar::utc(st) * 1000 - x.at > DOUBT => (tr("The phone has not confirmed it").to_string(), true),
                Way::Waiting => (tr("Sending…").to_string(), false),
                _ => (st.clock(minutes(to_local(x.at / 1000))), false),
            };
            pieces.push((Piece::After(words, x.way != Way::In, bad), y));
            y += 22.0;
        }
        last = Some(x);
    }
    Sheet { pieces, h: y + 2.0 }
}
fn talk_body(ui: &mut Ui, p: &Phone, t: &Thread) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    let s = sheet(ui.p.shared(), st, p, t, a.w);
    // A short one stands at the end, where the answer is written.
    let down = (a.h - s.h).max(0.0);
    let room = a.w - 2.0 * EDGE;
    for (piece, y) in s.pieces {
        let y = y + down;
        match piece {
            Piece::Older(coming) => {
                let label = if coming { tr("One moment…") } else { tr("Older messages") };
                let w = ui.p.measure(label, 12.5, 600) + 32.0;
                let r = rect(a.cx() - w / 2.0, y, w, 30.0);
                if coming {
                    ui.center(label, r, 12.5, 400, c.faint);
                } else {
                    ui.button(r, None, label, Kind::Quiet, Act::Phone(OnPhone::Older));
                }
            }
            Piece::Day(d) => ui.center(&d, rect(EDGE, y, room, 18.0), 11.5, 600, c.faint),
            Piece::From(name) => ui.text(&name, rect(EDGE + 12.0, y, room, 16.0), 11.5, 600, c.dim),
            Piece::After(words, out, bad) => {
                let (r, col) = (rect(EDGE + 6.0, y, room - 12.0, 16.0), if bad { c.bad } else { c.faint });
                if out {
                    ui.right(&words, r, 11.0, 400, col);
                } else {
                    ui.text(&words, r, 11.0, 400, col);
                }
            }
            Piece::Bubble(x, para, h) => bubble(ui, x, para, rect(EDGE, y, room, h)),
        }
    }
}
fn bubble(ui: &mut Ui, x: &Text, para: Option<Rc<Para>>, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    if !ui.p.sees(r) {
        return;
    }
    let out = x.way != Way::In;
    let place = |w: f32, y: f32, h: f32| rect(if out { r.right() - w } else { r.x }, y, w, h);
    let mut y = r.y;
    for (i, f) in x.files.iter().enumerate() {
        if f.small.is_empty() {
            let w = ui.p.measure(kind(f), 12.5, 600) + 46.0;
            let q = place(w, y, CHIP);
            ui.p.fill(q, 11.0, c.track);
            let mut q = q.inset(12.0, 0.0);
            ui.p.icon(g::FILE, q.cut_left(16.0), 14.0, c.dim);
            q.cut_left(6.0);
            ui.text(kind(f), q, 12.5, 600, c.text);
            y += CHIP + 4.0;
            continue;
        }
        let b = st.icons.borrow().get(&small(x, i)).cloned().flatten();
        let w = b.as_ref().map_or(PICTURE, |b| (PICTURE * b.w as f32 / b.h.max(1) as f32).clamp(80.0, 260.0));
        let q = place(w, y, PICTURE);
        match b {
            Some(b) => ui.p.image(&b, q, 14.0, 1.0),
            None => {
                ui.p.fill(q, 14.0, c.track);
                ui.p.icon(g::PICTURE, q, 20.0, c.faint);
            }
        }
        y += PICTURE + 4.0;
    }
    let Some(para) = para else { return };
    let q = place(para.wide().ceil() + 26.0, y, para.h + 16.0);
    let (back, front) = if out { (c.accent, c.on_accent) } else { (c.track, c.text) };
    ui.p.fill(q, 16.0, if x.way == Way::Waiting { back.alpha(0.6) } else { back });
    let s = ui.spot(q, &x.words, 16.0, Act::None);
    s.alt = Act::Open(What::Menu(Menu::Words(x.words.clone())));
    s.glow = None;
    // It has room for more than it takes, on the side where it ends.
    let x0 = if para.rtl == ui.p.mirrored() { q.x + 13.0 } else { q.right() - 13.0 - para.w };
    linked(ui, &x.words, &para, x0, q.y + 8.0, front, if out { c.on_accent } else { c.accent });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{paint, screen, state};

    /// Both can have something new at the same time, right next to each other.
    #[test]
    fn what_is_new_on_the_phone_does_not_look_like_windows() {
        let mut st = crate::render::full(Default::default());
        let p = &mut st.phone.all[0];
        assert!(news(p) > 0 && sign(Some(p)) == g::PHONE_NEWS);
        assert!(![g::BELL, g::PHONE].contains(&g::PHONE_NEWS));
        // What nobody can put away, such as the song that plays there, is no news.
        p.notes.retain(|n| !n.clear);
        assert!(!p.notes.is_empty());
        assert_eq!([sign(Some(p)), sign(None)], [g::PHONE; 2]);
    }
    #[test]
    fn a_message_stands_in_its_bubble() {
        paint(|easel| {
            let mut st = state();
            for (words, rtl) in [("On the map: https://maps.example.org", false), ("على الخريطة: https://maps.example.org", true)] {
                for (way, mirrored) in [(Way::In, false), (Way::Sent, false), (Way::In, true), (Way::Sent, true)] {
                    st.rtl = mirrored;
                    let x = Text { words: words.into(), way, ..Default::default() };
                    let out = easel.draw(&st, screen(1080.0), (500.0, 60.0), |ui| {
                        let para = ui.p.shared().para(words, 13.5, 400, 400.0, rtl);
                        bubble(ui, &x, para, rect(0.0, 0.0, 500.0, 60.0));
                    });
                    let [all, link] = [out.spots[0].r, out.spots[1].r];
                    assert_eq!(all.x < 1.0, (way == Way::In) != mirrored, "{words}: what comes in is where one begins to read");
                    // The text ends with the link, at the edge of the bubble. A link can be clicked a little around it.
                    let (before, behind) = (link.x - all.x, all.right() - link.right());
                    let (begins, ends) = if rtl { (behind, before) } else { (before, behind) };
                    assert!((ends - 10.0).abs() < 1.5 && begins > 50.0, "{words}: {link:?} in {all:?}");
                }
            }
        });
    }
}
