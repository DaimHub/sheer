//! Settings. Each page is a list of rows; every change applies at once.
mod pages;

use super::bar::{limit, percent, utc};
use super::{desk, discord, mail, phone};
use crate::state::*;
use crate::ui::*;
pub use pages::{does, island_name};
use pages::{name_of, rows};
use smooth_core::color::{hue, ink, readable, rgb, Color, COAL};
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::discord::{app_id, ADDRESS, DESK};
use smooth_core::i18n::{plural, tr};
use smooth_core::keys::{Chord, Does, Held};
use smooth_core::mail::domain;
use smooth_core::pointer::{Ink, Kind as Pointer};
use smooth_core::release::{Version, ORIGINAL, SOURCE};
use smooth_core::signs::{Sign, LEFT, MIDDLE, RIGHT};
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use smooth_phone::Pairing;
use smooth_platform::mail::Trouble;
use std::rc::Rc;

pub const W: f32 = 940.0;
pub const H: f32 = 730.0;
const NAV: f32 = 248.0;
const ROW_PAD: f32 = 18.0;
/// The height of a row, without and with a second line.
const ROW: f32 = 52.0;
const TWO: f32 = 64.0;

/// Its sign, its name, and the colour of the sign: that of the panels it is about.
fn page(p: Page) -> (char, &'static str, Color) {
    use hue::*;
    match p {
        Page::General => (g::SETTINGS, tr("General"), STEEL),
        Page::Look => (g::BRUSH, tr("Appearance"), IRIS),
        Page::Bar => (g::PIN, tr("Place and apps"), SKY),
        Page::Islands => (g::APPS, tr("Islands"), SKY),
        Page::Top => (g::WINDOW, tr("Status bar"), SKY),
        Page::Search => (g::SEARCH, tr("Start and search"), MINT),
        Page::Home => (g::HOME, tr("Home panel"), AMBER),
        Page::Alerts => (g::BELL, tr("Notifications"), ROSE),
        Page::Kept => (g::STASH, tr("Clipboard, notes, files"), AMBER),
        Page::Tiles => (g::TILES, tr("Arrange windows"), CORAL),
        Page::Desk => (g::HISTORY, tr("Windows and spaces"), IRIS),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts"), STEEL),
        Page::Ai => (g::BOLT, island_name(Island::Ai), CLAY),
        Page::Mail => (g::MAIL, tr("Mails"), SKY),
        Page::Phone => (g::PHONE, tr("Phone"), LEAF),
        Page::Discord => (g::HEADPHONES, "Discord", IRIS),
        Page::Feeds => (g::SUN, tr("Weather and calendars"), SUN),
        Page::About => (g::SHIELD, tr("About and privacy"), MINT),
    }
}
/// The heading above the first page of a group. The last page stands alone.
fn group(p: Page) -> Option<&'static str> {
    match p {
        Page::General => Some(smooth_core::APP),
        Page::Bar => Some(tr("Bar")),
        Page::Search => Some(tr("Panels")),
        Page::Tiles => Some(tr("Your windows")),
        Page::Ai => Some(tr("Apps and services")),
        Page::About => Some(""),
        _ => None,
    }
}
/// The page has a sign wherever it is named. It only has a colour where the panels have one.
fn sign(ui: &Ui, r: Rect, p: Page) {
    let (glyph, _, col) = page(p);
    if ui.st.cfg.look.accent == Look::EACH {
        ui.p.circle(r.cx(), r.cy(), r.h / 2.0, col);
        ui.p.icon(glyph, r, r.h * 0.52, ink(col));
    } else {
        ui.p.icon(glyph, r, r.h * 0.72, ui.c.text);
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(14.0, 18.0);
    ui.field(nav.cut_top(40.0), Field::Setting, tr("Find a setting"), Some(g::SEARCH), 13.0);
    nav.cut_top(12.0);
    let sought = !ui.st.sought().is_empty();
    const HEADING: f32 = 25.0;
    let groups = Page::ALL.iter().filter_map(|p| group(*p)).map(|g| if g.is_empty() { 8.0 } else { HEADING }).sum::<f32>();
    let step = ((nav.h - groups) / Page::ALL.len() as f32).min(34.0);
    for x in Page::ALL {
        match group(x) {
            Some("") => drop(nav.cut_top(8.0)),
            Some(name) => ui.text(name, nav.cut_top(HEADING).inset(9.0, 0.0).offset(0.0, 3.0), 12.0, 600, c.faint),
            None => {}
        }
        let r = nav.cut_top(step).inset(0.0, 1.0);
        let on = x == p && !sought;
        if on {
            ui.out.plate = Some((r, 11.0));
        }
        ui.spot(r, page(x).1, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(7.0, 0.0);
        sign(ui, q.cut_left(24.0).center(22.0, 22.0), x);
        q.cut_left(9.0);
        ui.text(page(x).1, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 16.0, r.cy(), 3.5, c.accent);
        }
    }
    let mut a = rect(a.x + 8.0, 20.0, a.w - 32.0, a.h - 20.0);
    let mut head = a.cut_top(40.0);
    ui.round(head.cut_right(38.0).center(38.0, 38.0), g::CLOSE, tr("Close"), false, Act::Close);
    if sought {
        head.cut_left(4.0);
        ui.text(tr("Found"), head, 24.0, 700, c.text);
    } else {
        head.cut_left(6.0);
        sign(ui, head.cut_left(34.0).center(34.0, 34.0), p);
        head.cut_left(11.0);
        ui.text(page(p).1, head, 24.0, 700, c.text);
    }
    a.cut_top(12.0);
    let h = lay(ui, a.w, p).1;
    if sought && h < 1.0 {
        return ui.empty(a, g::SEARCH, tr("Nothing found"), ui.st.sought());
    }
    let h = ui.length((page(p).1, sought), h + 14.0);
    ui.out.body = Some((a, h));
}

/// How high the cards of a page get, and all of it, found out by going through it without painting.
fn lay(ui: &mut Ui, w: f32, p: Page) -> (Vec<f32>, f32) {
    let mut l = List { ui, a: rect(0.0, 0.0, w, 1e5), top: 0.0, dry: true, cards: vec![], done: 0, open: None, seeks: None, names: None };
    fill(&mut l, p);
    (l.cards, 1e5 - l.a.h)
}
pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    let cards = lay(ui, a.w, p).0;
    fill(&mut List { ui, a, top: a.y, dry: false, cards, done: 0, open: None, seeks: None, names: None }, p);
}
/// Everything there is to set, for the search in Start, found out by going through all pages without painting anything.
pub fn all(gfx: &smooth_compose::Gfx, st: &State) -> Vec<Setting> {
    let mut found = vec![];
    gfx.scene((W, H), 1.0, Rect::default(), |p| found = named(&mut Ui::new(p, st, Ctx::default(), &What::Settings(Page::General))));
    found
}
/// The pages come first, then what is on them.
fn named(ui: &mut Ui) -> Vec<Setting> {
    let named = |p: Page| (page(p).0, page(p).1);
    let mut found: Vec<Setting> = Page::ALL.map(|p| Setting { page: p, glyph: named(p).0, row: false, title: named(p).1.into(), from: smooth_core::APP.into(), whole: String::new() }).into();
    for p in Page::ALL {
        let seeks = Seeks { words: vec![], page: named(p).1, section: String::new(), from: String::new(), told: false };
        let mut l = List { ui, a: rect(0.0, 0.0, W - NAV, 1e5), top: 0.0, dry: true, cards: vec![], done: 0, open: None, seeks: Some(seeks), names: Some(vec![]) };
        rows(&mut l, p);
        // The switch that has the name of its page is found with it.
        let rows = l.names.unwrap_or_default().into_iter().filter(|(title, _)| title != named(p).1);
        found.extend(rows.map(|(title, from)| Setting { page: p, glyph: named(p).0, row: true, whole: format!("{title} {from}"), title, from }));
    }
    found
}
/// The rows of a page, or of all pages those that somebody looks for.
fn fill(l: &mut List, p: Page) {
    let words: Vec<String> = l.ui.st.sought().split_whitespace().map(folded).collect();
    if words.is_empty() {
        rows(l, p);
    } else {
        for p in Page::ALL {
            l.seeks = Some(Seeks { words: words.clone(), page: page(p).1, section: String::new(), from: String::new(), told: false });
            rows(l, p);
            l.end();
        }
    }
    l.end();
}
/// Without capitals and accents, as it is compared.
fn folded(s: &str) -> String {
    s.chars().map(smooth_core::search::fold).collect()
}

/// Rows that belong together lie on a card.
struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    /// Where the page begins.
    top: f32,
    dry: bool,
    /// How high each card is, once that is known, and how many there have been.
    cards: Vec<f32>,
    done: usize,
    /// Where the one begins that rows are put on.
    open: Option<f32>,
    seeks: Option<Seeks>,
    /// Only what the rows are called is wanted, and where they are.
    names: Option<Vec<(String, String)>>,
}
struct Seeks {
    words: Vec<String>,
    page: &'static str,
    section: String,
    /// Where the last row that was found comes from, and whether that holds for the next one.
    from: String,
    told: bool,
}

impl Seeks {
    fn from(&self) -> String {
        if self.section.is_empty() || self.section == self.page {
            self.page.into()
        } else {
            format!("{} · {}", self.page, self.section)
        }
    }
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.end();
        match &mut self.seeks {
            Some(k) => (k.section, k.told) = (s.into(), false),
            None => self.heading(s),
        }
    }
    fn heading(&mut self, s: &str) {
        // The first one is right below the name of the page.
        if self.a.y > self.top {
            self.a.cut_top(12.0);
        }
        let r = self.a.cut_top(30.0);
        if !self.dry {
            let r = self.settle(("heading", s), r);
            self.ui.text(s, rect(r.x + 6.0, r.y, r.w - 12.0, 24.0), 14.0, 700, self.ui.c.text);
        }
    }
    /// What comes next, until something else begins: it goes to its place, and when it is new it shows little by little.
    fn settle(&mut self, name: impl std::hash::Hash + Copy, r: Rect) -> Rect {
        self.ui.within(name);
        let (r, shows) = self.ui.settles("row", r);
        self.ui.p.shows = shows;
        r
    }
    /// The next row lies on another card.
    fn end(&mut self) {
        self.ui.p.shows = 1.0;
        if let Some(y) = self.open.take() {
            if self.dry {
                self.cards.push(self.a.y - y);
            }
            self.done += 1;
            self.a.cut_top(10.0);
        }
    }
    /// A place on the card, below what is there already. None for what nobody looks for.
    fn place(&mut self, h: f32, title: &str, sub: &str) -> Option<Rect> {
        if let (Some(names), Some(k)) = (&mut self.names, &self.seeks) {
            if !title.is_empty() {
                names.push((title.into(), k.from()));
            }
            return None;
        }
        if let Some(k) = &self.seeks {
            let all = folded(&[k.page, &k.section, title, sub].join(" "));
            if !k.words.iter().all(|w| all.contains(w.as_str())) {
                return None;
            }
            if !k.told {
                let from = k.from();
                let again = k.from == from;
                self.end();
                if !again {
                    self.heading(&from);
                }
                self.seeks.iter_mut().for_each(|k| (k.from, k.told) = (from.clone(), true));
            }
        }
        let c = self.ui.c;
        let r = self.a.cut_top(h);
        let first = self.open.is_none();
        self.open.get_or_insert(r.y);
        if self.dry {
            return None;
        }
        let r = self.settle((title, if self.seeks.is_some() { sub } else { "" }), r);
        if first {
            let h = self.cards.get(self.done).copied().unwrap_or(h);
            // One whose first row has gone is not new.
            let h = self.ui.ease_from("card", if self.ui.p.shows < 1.0 { 0.0 } else { h }, h);
            self.ui.card(rect(r.x, r.y, r.w, h));
        } else {
            // A line between two of them.
            self.ui.p.fill(rect(r.x + ROW_PAD, r.y - 0.5, r.w - 2.0 * ROW_PAD, 1.0), 0.0, c.line);
        }
        Some(r)
    }
    /// Inline controls use the padded content area. A switch uses the entire row.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.place(if sub.is_empty() { ROW } else { TWO }, title, sub)?;
        let c = self.ui.c;
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 14.0, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.cy() - 20.0, w, 20.0), 14.0, 400, c.text);
            self.ui.text(sub, rect(q.x, q.cy() + 1.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r.inset(5.0, 4.0), ROW_PAD - 5.0, ROW_CORNER + 3.0, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 13.0, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// Where on the screen a message shows, on a small picture of it. `away`: while the bar is out of sight.
    fn perch(&mut self, title: &str, away: bool, now: Perch, set: fn(&mut Config) -> &mut Perch) {
        const W: f32 = 132.0;
        const H: f32 = 76.0;
        let Some(q) = self.place(H + 24.0, title, name_of(now)) else { return };
        let (c, st, q) = (self.ui.c, self.ui.st, q.inset(ROW_PAD, 0.0));
        self.ui.text(title, rect(q.x, q.cy() - 20.0, q.w - W - 14.0, 20.0), 14.0, 400, c.text);
        self.ui.text(name_of(now), rect(q.x, q.cy() + 1.0, q.w - W - 14.0, 18.0), 12.0, 400, c.faint);
        let r = rect(q.right() - W, q.cy() - H / 2.0, W, H);
        self.ui.p.fill(r, 12.0, c.well);
        let bottom = st.edge() == Edge::Bottom;
        let line = if bottom { r.bottom() - 10.0 } else { r.y + 10.0 };
        if !away {
            // The islands before that of the date.
            for (x, w) in [(-28.0, 10.0), (-16.0, 24.0)] {
                self.ui.p.fill(rect(r.cx() + x, line - 4.0, w, 8.0), 4.0, c.track);
            }
        }
        for at in Perch::ALL {
            let (w, h) = (32.0, 12.0);
            let s = match at {
                Perch::Bar => rect(r.cx() + if away { -10.0 } else { 10.0 }, line - 4.0, 20.0, 8.0),
                at => {
                    let clear = if at.top() != bottom { 14.0 } else { 0.0 };
                    let y = if at.top() { r.y + 6.0 + clear } else { r.bottom() - 6.0 - h - clear };
                    rect(r.x + 6.0 + (W - 12.0 - w) * at.along(), y, w, h)
                }
            };
            let on = self.ui.turns((title, at as u8), at == now);
            self.ui.p.fill(s, s.h / 2.0, c.track.mix(c.text, on));
            let set = Act::Set(Rc::new(move |c: &mut Config| *set(c) = at));
            // Larger than it looks, and none on another.
            self.ui.spot(s.inset(-2.0, -3.0), name_of(at), 8.0, set).detail = title.into();
        }
    }
    /// How far from one end to the other, and what that is in words.
    fn slider(&mut self, title: &str, sub: &str, part: f32, says: &str, s: Slide) {
        let Some(q) = self.row(title, sub, 280.0) else { return };
        self.ui.slider(rect(q.right() - 276.0, q.cy() - 13.0, 220.0, 26.0), part, None, title, s);
        self.ui.right(says, rect(q.right() - 50.0, q.y, 50.0, q.h), 13.0, 600, self.ui.c.text);
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        self.buttons(title, sub, vec![(label, Kind::Normal, act)]);
    }
    /// The last one is at the edge.
    fn buttons(&mut self, title: &str, sub: &str, all: Vec<(&str, Kind, Act)>) {
        const GAP: f32 = 8.0;
        let widths: Vec<f32> = all.iter().map(|b| self.ui.p.measure(b.0, 13.0, 600) + 32.0).collect();
        let whole = widths.iter().map(|w| w + GAP).sum::<f32>() - GAP;
        let Some(q) = self.row(title, sub, whole) else { return };
        let mut x = q.right() - whole;
        for ((label, kind, act), w) in all.into_iter().zip(widths) {
            self.ui.button(rect(x, q.cy() - 16.0, w, 32.0), None, label, kind, act).detail = [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
            x += w + GAP;
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    /// What a shortcut does, and its keys.
    fn key(&mut self, title: &str, keys: &str) {
        if let Some(q) = self.row(title, "", 190.0) {
            let c = self.ui.c;
            let w = self.ui.p.measure(keys, 13.0, 600) + 20.0;
            let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
            self.ui.p.fill(r, 8.0, c.track);
            self.ui.center(keys, r, 13.0, 600, c.dim);
        }
    }
    /// The same with keys that can be others: a click, and the next ones pressed take their place.
    fn chord(&mut self, d: Does, sub: &str) {
        let st = self.ui.st;
        let k = &st.keys;
        let asks = k.asks == Some(d);
        let label = match k.held {
            _ if !asks => st.keys_for(d).unwrap_or(tr("None").into()),
            Held { win: false, ctrl: false, alt: false, shift: false } => tr("Press the keys…").into(),
            h => format!("{}…", h.show()),
        };
        let said = k.said.as_ref().filter(|s| s.0 == d).map(|s| s.1.as_str());
        let own = !asks && st.cfg.own_chord(d).is_some();
        let w = self.ui.p.measure(&label, 13.0, 600) + 32.0;
        let Some(q) = self.row(does(d), said.unwrap_or(sub), w + if own { 36.0 } else { 0.0 }) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        if own {
            self.ui.icon_button(rect(r.x - 36.0, r.y, 32.0, 32.0), g::UNDO, tr("The usual keys"), Act::Keys(OnKeys::Usual(d))).detail = does(d).into();
        }
        self.ui.button(r, None, &label, if asks { Kind::Primary } else { Kind::Normal }, Act::Keys(OnKeys::Ask(d))).detail = does(d).into();
    }
    fn note(&mut self, s: &str) {
        if self.seeks.is_some() {
            return;
        }
        self.end();
        let w = self.a.w - 12.0;
        let h = self.ui.p.shared().measure(s, 13.0, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            let r = self.settle(("note", s), r);
            self.ui.para(s, rect(r.x + 6.0, r.y + 1.0, w, h), 13.0, self.ui.c.dim);
        }
    }
}
