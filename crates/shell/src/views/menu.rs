//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::every::{Every, Round, Unit};
use smooth_core::i18n::{capital, tr};
use smooth_core::mail::Place as Folder;
use smooth_core::reading::{links, site};
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use smooth_core::texts::pretty;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Of the screen, so much is not for a menu.
const ROOM: f32 = 40.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Sheer"), Act::Open(What::Update)), None];
            }
            if st.other.is_some_and(|o| o.gone) {
                v.extend([i(g::SCREEN, tr("Take the taskbar and the keys"), Act::TakePlace), None]);
            }
            v.extend([i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))), i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Islands)))]);
            if st.has_top() {
                v.push(i(g::WINDOW, tr("What is on the status bar"), Act::Open(What::Settings(Page::Top))));
            }
            v.extend([
                None,
                i(g::MEMO, tr("Notes"), Act::Memo(OnMemo::Show)),
                i(g::DOWNLOAD, tr("Downloads"), Act::Download(OnDownload::Show)),
                i(g::MAIL, tr("Mails"), Act::Mail(OnMail::Show)),
                i(g::PHONE, tr("Phone"), Act::Phone(OnPhone::Show)),
                i(g::HISTORY, tr("Windows and spaces"), Act::Desk(OnDesk::Show(Shelf::Past(0)))),
                i(g::TILES, tr("Arrange windows"), Act::Tile(OnTile::Show)),
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => {
            let mut v = vec![i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)), i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep))];
            v.extend(items(st, monitor, &Menu::Off));
            v
        }
        Menu::Off => vec![
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Todo(n) => {
            let Some(t) = st.todos.get(*n) else { return vec![] };
            let mut v = vec![Some(Item { glyph: QUESTION, label: tr("Remind me").into(), act: Act::None, bad: false })];
            v.extend(super::todo::later(st).into_iter().map(|(label, at)| i(g::TIMER, &label, Act::Todo(OnTodo::Later(*n, at)))));
            if t.bell.is_some() {
                v.push(i(g::NO_BELL, tr("Not at all"), Act::Todo(OnTodo::Plain(*n))));
            }
            v.push(None);
            v.push(i(g::REPEAT, tr("Repeat…"), Act::Open(What::Menu(Menu::Repeat(*n)))));
            v.push(i(g::EDIT, tr("Change…"), Act::Todo(OnTodo::Edit(*n))));
            v.push(None);
            v.push(bad(g::DELETE, tr("Delete"), Act::TodoDelete(*n)));
            v
        }
        Menu::Repeat(n) => {
            let Some(t) = st.todos.get(*n) else { return vec![] };
            let round = t.bell.as_ref().and_then(|b| b.round);
            let now = t.bell.as_ref().and_then(|b| b.every);
            let all = [None, Some(Unit::Day), Some(Unit::Week), Some(Unit::Month), Some(Unit::Year)];
            let line = |unit: Option<Unit>| {
                let every = unit.map(|u| Every::new(1, u, 0, t.day));
                let on = round.is_none() && now.map(|e| (e.n, e.unit, e.days)) == every.map(|e| (e.n, e.unit, e.days));
                let label = every.map_or(tr("Only once").to_string(), |e| capital(&super::todo::often(&e)));
                (on, i(if on { g::CHECK } else { NONE }, &label, Act::Todo(OnTodo::Every(*n, unit))))
            };
            let mut lines: Vec<_> = all.into_iter().map(line).collect();
            let hourly = now.is_none() && round == Some(Round { n: 60, hours: None });
            lines.insert(1, (hourly, i(if hourly { g::CHECK } else { NONE }, &capital(tr("every hour")), Act::Todo(OnTodo::Hourly(*n)))));
            // What was written in words may be none of these.
            let words = || [round.map(|r| super::todo::round(st, &r)), now.map(|e| super::todo::often(&e))].into_iter().flatten().collect::<Vec<_>>().join(", ");
            let own = (!lines.iter().any(|l| l.0)).then(|| i(g::CHECK, &capital(&words()), Act::None));
            own.into_iter().chain(lines.into_iter().map(|l| l.1)).collect()
        }
        Menu::Books => {
            let m = &st.memos;
            let line = |to: Option<String>, label: &str| i(if m.book == to { g::CHECK } else { NONE }, label, Act::Memo(OnMemo::Book(to)));
            let mut v = vec![line(None, tr("All notes"))];
            v.extend(m.books.iter().map(|b| line(Some(b.clone()), b)));
            v.push(None);
            v.push(i(g::ADD, tr("New notebook…"), Act::Memo(OnMemo::Name(Naming::New(None)))));
            if let Some(b) = &m.book {
                v.push(i(g::EDIT, tr("Rename this one…"), Act::Memo(OnMemo::Name(Naming::Old(b.clone())))));
                if !m.all.iter().any(|x| x.book == *b) {
                    v.push(bad(g::DELETE, tr("Delete this one"), Act::Memo(OnMemo::DropBook(b.clone()))));
                }
            }
            v.push(None);
            v.push(i(g::FOLDER, tr("Show the files"), Act::Memo(OnMemo::Folder)));
            v
        }
        Menu::Memo(path) => {
            let file = path.to_string_lossy().into_owned();
            vec![
                i(g::BOOK, tr("Move to a notebook…"), Act::Open(What::Menu(Menu::MemoTo(path.clone())))),
                i(g::COPY, tr("Copy the text"), Act::Memo(OnMemo::Copy(path.clone()))),
                None,
                i(g::WINDOW, tr("Open in another app"), Act::Url(file.clone())),
                i(g::FOLDER, tr("Show in folder"), Act::Reveal(file)),
                None,
                bad(g::DELETE, tr("Into the recycle bin"), Act::Memo(OnMemo::Delete(path.clone()))),
            ]
        }
        Menu::Download(path) => {
            let mut v = vec![
                i(g::WINDOW, tr("Open"), Act::Download(OnDownload::Open(path.clone()))),
                i(g::FOLDER, tr("Show in folder"), Act::Download(OnDownload::Reveal(path.clone()))),
                None,
                i(g::COPY, tr("Copy"), Act::Download(OnDownload::Copy(path.clone()))),
                i(g::LINK, tr("Copy the path"), Act::Copy(path.clone())),
            ];
            if st.phone.ready().is_some() {
                v.push(i(g::PHONE, tr("Send to the phone"), Act::Phone(OnPhone::Send(vec![path.clone()]))));
            }
            v.extend([None, bad(g::DELETE, tr("Into the recycle bin"), Act::Download(OnDownload::Delete(path.clone())))]);
            v
        }
        Menu::Phones => {
            let all = &st.phone.all;
            let now = st.phone.now().map(|p| p.id.as_str());
            let line = |p: &Phone| i(if now == Some(&p.id) { g::CHECK } else { NONE }, st.phone.named(&p.id), Act::Phone(OnPhone::Choose(p.id.clone())));
            let mut v: Vec<_> = all.iter().map(line).collect();
            v.push(None);
            v.push(i(g::SETTINGS, tr("Link or remove one…"), Act::Open(What::Settings(Page::Phone))));
            v
        }
        Menu::Words(t) => {
            let mut v = vec![i(g::COPY, tr("Copy"), Act::Copy(t.clone()))];
            v.extend(links(t).into_iter().take(3).map(|l| i(g::GLOBE, &tr("Open {}").replace("{}", site(&l.2)), Act::Url(l.2.clone()))));
            v
        }
        Menu::Talk(Talk::Note(id)) => {
            let Some((p, n)) = st.phone.now().and_then(|p| Some((p, p.note(id)?))) else { return vec![] };
            let mut v = vec![i(g::COPY, tr("Copy the text"), Act::Copy(super::phone::words(n)))];
            if st.phone.here(&p.id) && !n.actions.is_empty() {
                v.push(None);
                v.extend(n.actions.iter().map(|a| i(NONE, a, Act::Phone(OnPhone::Press(n.id.clone(), a.clone())))));
            }
            if st.phone.here(&p.id) && n.clear {
                v.extend([None, bad(g::DELETE, tr("Dismiss on the phone too"), Act::Phone(OnPhone::Dismiss(p.id.clone(), n.id.clone())))]);
            }
            v
        }
        Menu::Talk(Talk::Thread(id)) => {
            let Some(t) = st.phone.now().and_then(|p| p.threads.get(*id)) else { return vec![] };
            let mut v = vec![];
            if let Some(l) = t.last().filter(|l| !l.words.is_empty()) {
                v.push(i(g::COPY, tr("Copy the last message"), Act::Copy(l.words.clone())));
            }
            v.extend(t.who.iter().take(5).map(|w| i(g::PERSON, &format!("{} {}", tr("Copy"), pretty(w)), Act::Copy(pretty(w)))));
            v
        }
        Menu::Mailboxes => {
            let boxes = &st.mail.boxes;
            let line = |to: Option<String>, label: &str| i(if st.mail.only == to || boxes.len() == 1 { g::CHECK } else { NONE }, label, Act::Mail(OnMail::Only(to)));
            let mut v = vec![];
            if boxes.len() > 1 {
                v.push(line(None, tr("All mailboxes")));
            }
            v.extend(boxes.iter().map(|b| line(Some(b.of.address.clone()), &b.of.address)));
            v.push(None);
            v.push(i(g::SETTINGS, tr("Add or remove one…"), Act::Open(What::Settings(Page::Mail))));
            v
        }
        Menu::Letter(at) => {
            let Some(l) = st.mail.letter(at) else { return vec![] };
            let b = st.mail.inbox(&at.address).filter(|_| st.mail.get(at).is_some());
            let on = |a: fn(LetterAt) -> OnMail| Act::Mail(a(at.clone()));
            let (mut first, mut then, mut last) = (vec![], vec![], vec![]);
            if b.is_some() {
                first.push(if l.seen { i(g::MAIL, tr("Mark as unread"), on(|at| OnMail::Seen(at, false))) } else { i(g::READ, tr("Mark as read"), on(|at| OnMail::Seen(at, true))) });
            }
            if !l.address.is_empty() {
                first.push(i(g::REPLY, tr("Reply"), on(OnMail::Reply)));
            }
            if b.is_some_and(|b| b.archive) {
                first.push(i(g::ARCHIVE, tr("Archive"), on(|at| OnMail::Move(at, Folder::Archive))));
            }
            if super::mail::page(st, at).is_some() {
                then.push(i(g::GLOBE, tr("Open in the browser"), on(OnMail::Browse)));
            }
            if st.mail.texts.iter().any(|t| t.0 == *at) {
                then.push(i(g::COPY, tr("Copy the text"), on(OnMail::Copy)));
            }
            if !l.address.is_empty() {
                then.push(i(g::LINK, tr("Copy the address"), Act::Copy(l.address.clone())));
            }
            if b.is_some_and(|b| b.bin) {
                last.push(bad(g::DELETE, tr("Into the bin"), on(|at| OnMail::Move(at, Folder::Bin))));
            }
            let mut v = vec![];
            for some in [first, then, last].into_iter().filter(|some| !some.is_empty()) {
                if !v.is_empty() {
                    v.push(None);
                }
                v.extend(some);
            }
            v
        }
        Menu::MemoTo(path) => {
            let now = st.memos.get(path).map(|m| m.book.as_str());
            let line = |to: &str, label: &str| i(if now == Some(to) { g::CHECK } else { NONE }, label, Act::Memo(OnMemo::Move(path.clone(), to.into())));
            let mut v = vec![line("", tr("No notebook"))];
            v.extend(st.memos.books.iter().map(|b| line(b, b)));
            v.push(None);
            v.push(i(g::ADD, tr("New notebook…"), Act::Memo(OnMemo::Name(Naming::New(Some(path.clone()))))));
            v
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend(st.cfg.feeds.float.then(|| i(g::WINDOW, tr("Keep on the screen"), Act::Float(p.clone()))));
                    v.extend(x.written().map(|_| i(g::TEXT, tr("Copy the text"), Act::StashText(*id))));
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if st.phone.ready().is_some() {
                v.push(i(g::PHONE, tr("Send to the phone"), Act::Phone(OnPhone::Kept(*id))));
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let cols = columns(items(st, ctx.monitor, m), ctx.h - ROOM);
    let w = cols.iter().flatten().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let n = cols.len() as f32;
    let w = w.fold(120.0, f32::max).min(320.0).min((ctx.w - ROOM) / n - 54.0);
    ((w.ceil() + 54.0) * n + 14.0, cols.iter().map(|c| c.iter().map(high).sum()).fold(0.0, f32::max) + 14.0)
}
fn high(i: &Option<Item>) -> f32 {
    if i.is_some() {
        ROW
    } else {
        GAP
    }
}
/// What does not fit below the rest goes on beside it.
fn columns(v: Vec<Option<Item>>, room: f32) -> Vec<Vec<Option<Item>>> {
    let (mut all, mut h) = (vec![vec![]], 0.0);
    for i in v {
        if h > 0.0 && h + high(&i) > room {
            all.push(vec![]);
            h = 0.0;
        }
        // No line above the first of a column.
        if h > 0.0 || i.is_some() {
            h += high(&i);
            all.last_mut().unwrap().push(i);
        }
    }
    all
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let cols = columns(items(ui.st, ui.ctx.monitor, m), ui.ctx.h - ROOM);
    let places = ui.p.area().inset(7.0, 7.0).columns(cols.len(), 0.0);
    for (i, a) in cols.into_iter().zip(places).flat_map(|(c, a)| {
        let mut y = a.y;
        c.into_iter().map(move |i| {
            y += high(&i);
            let h = high(&i);
            (i, rect(a.x, y - h, a.w, h))
        })
    }) {
        let Some(i) = i else {
            ui.p.fill(rect(a.x + 8.0, a.cy() - 0.5, a.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        if i.glyph == QUESTION {
            ui.text(&i.label, a.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(a, &i.label, 13.0, i.act);
        let mut q = a.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_menu_goes_on_beside_itself() {
        let item = |n: usize| Some(Item { glyph: NONE, label: n.to_string(), act: Act::None, bad: false });
        for n in 1..90usize {
            for (every, room) in [(2, 300.0), (5, 680.0), (100, 34.0), (3, 1040.0)] {
                let all: Vec<_> = (0..n).map(|i| if i % every == every - 1 { None } else { item(i) }).collect();
                let whole: f32 = all.iter().map(high).sum();
                let cols = columns(all, room);
                assert!(cols.iter().all(|c| c.iter().map(high).sum::<f32>() <= room), "{n}");
                assert!(whole > room || cols.len() == 1);
                // Nothing is lost or in another place, and no column begins with a line.
                let names: Vec<_> = cols.iter().flatten().flatten().map(|i| i.label.clone()).collect();
                assert_eq!(names, (0..n).filter(|i| i % every != every - 1).map(|i| i.to_string()).collect::<Vec<_>>());
                assert!(cols.iter().all(|c| c.first().is_none_or(|i| i.is_some())));
            }
        }
    }
}
