//! Notes: the list of them on one side, the one that is open on the other. Its text is laid out here, line by line,
//! for drawing it and for finding out what the pointer is on.
use super::home::ago;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Para, Shared};
use smooth_compose::reading::begins_rtl;
use smooth_core::i18n::{plural, tr};
use smooth_core::memo::Memo;
use smooth_core::pad::{lines, Kind as Mark, Line};
use smooth_core::{rect, Between, Rect};
use std::rc::Rc;

const PAD: f32 = 18.0;
const TOP: f32 = 44.0;
const SIDE: f32 = 272.0;
const HEIGHT: f32 = 440.0;
const ROW: f32 = 54.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (880.0f32.min(ctx.w - 24.0), (PAD + TOP + 12.0 + HEIGHT + 12.0 + 20.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let m = &st.memos;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut foot = a.cut_bottom(20.0);
    a.cut_bottom(12.0);
    let n = plural(m.list.len() as u64, "note", "notes");
    let w = ui.p.measure(&n, 11.5, 400) + 4.0;
    ui.right(&n, foot.cut_right(w), 11.5, 400, c.faint);
    let with_ctrl = format!("Ctrl + {}", tr("Enter"));
    ui.keys(foot, &[(true, "Ctrl + N", tr("New note")), (true, &with_ctrl, tr("Box to tick")), (!m.list.is_empty(), "Ctrl + F", tr("Search")), (true, "Esc", tr("Close"))]);

    let mut list = a.cut_left(SIDE);
    a.cut_left(14.0);
    let mut top = list.cut_top(TOP);
    let new = top.cut_right(TOP);
    top.cut_right(10.0);
    // The shape of the field it stands next to.
    ui.p.fill(new, SOFT, c.accent);
    ui.p.icon(g::ADD, new, 16.0, c.on_accent);
    ui.spot(new, tr("New note"), SOFT, Act::Memo(OnMemo::New)).tip = Some(tr("New note").into());
    ui.field(top, Field::Memos, tr("Search your notes"), Some(g::SEARCH), 14.0);
    list.cut_top(8.0);
    let book = list.cut_top(34.0);
    match &m.naming {
        Some(n) => {
            let hint = if matches!(n, Naming::New(_)) { tr("Name of the notebook") } else { tr("Its new name") };
            ui.field(book, Field::Book, hint, Some(g::BOOK), 13.0);
        }
        None => shelf(ui, book),
    }
    list.cut_top(8.0);
    if !m.list.is_empty() {
        ui.out.side = Some((list, m.list.len() as f32 * ROW));
    } else if !st.draft(Field::Memos).trim().is_empty() {
        ui.empty(list, g::SEARCH, tr("Nothing found"), st.draft(Field::Memos));
    } else {
        ui.empty(list, g::MEMO, tr("No notes yet"), tr("What you write is kept here"));
    }

    ui.card(a);
    let mut a = a.inset(8.0, 6.0);
    let mut head = a.cut_top(34.0);
    head.cut_left(14.0);
    if let Some(o) = &m.open {
        let b = head.cut_right(32.0).center(30.0, 30.0);
        ui.icon_button(b, g::DELETE, tr("Into the recycle bin"), Act::Memo(OnMemo::Delete(o.path.clone()))).tip = Some(tr("Into the recycle bin").into());
        let b = head.cut_right(32.0).center(30.0, 30.0);
        ui.icon_button(b, g::BOOK, tr("Move to a notebook"), Act::Open(What::Menu(Menu::MemoTo(o.path.clone())))).tip = Some(tr("Move to a notebook").into());
    }
    let b = head.cut_right(32.0).center(30.0, 30.0);
    ui.icon_button(b, g::TODO, tr("Boxes to tick"), Act::Memo(OnMemo::Boxes)).tip = Some(tr("Boxes to tick").into());
    let (book, time) = match &m.open {
        Some(o) => (o.book.as_str(), when(st, o)),
        None => (m.book.as_deref().unwrap_or_default(), tr("New note").into()),
    };
    let about = [book, &time].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    if m.stuck {
        ui.text(tr("Not saved: its folder cannot be written to"), head, 11.5, 600, c.bad);
    } else {
        ui.text(&about, head, 11.5, 400, c.faint);
    }
    let h = sheet(ui.p.shared(), &m.pad.shown().0, a.w, st.rtl).h;
    ui.out.body = Some((a, h.max(a.h)));
}
/// The notebook on show, which opens the choice among all of them.
fn shelf(ui: &mut Ui, r: Rect) {
    let (m, c) = (&ui.st.memos, ui.c);
    ui.p.fill(r, ROW_CORNER, c.well);
    let name = m.book.as_deref().unwrap_or(tr("All notes"));
    let mut q = r.inset(14.0, 0.0);
    ui.p.icon(g::BOOK, q.cut_left(16.0), 14.0, c.dim);
    q.cut_left(9.0);
    ui.p.icon(g::DOWN, q.cut_right(12.0), 11.0, c.faint);
    q.cut_right(8.0);
    ui.text(name, q, 12.5, 600, c.text);
    ui.spot(r, name, ROW_CORNER, Act::Open(What::Menu(Menu::Books))).detail = tr("Notebooks").into();
}
fn when(st: &State, m: &Memo) -> String {
    ago(st, m.secs())
}

/// The list.
pub fn side(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area();
    for i in &st.memos.list {
        let r = a.cut_top(ROW);
        if let Some(m) = st.memos.all.get(*i) {
            let on = st.memos.is_open(m);
            let q = r.inset(2.0, 1.5);
            if on {
                ui.out.ring = Some((q, ROW_CORNER));
            }
            row(ui, m, q, ROW_CORNER, Act::Memo(OnMemo::Open(m.path.clone())), st.memos.book.is_none()).role = Role::Radio(on);
        }
    }
}
/// One note in a list. `book`: say in which notebook it is.
pub fn row<'u>(ui: &'u mut Ui, m: &Memo, r: Rect, radius: f32, act: Act, book: bool) -> &'u mut Spot {
    let (st, c) = (ui.st, ui.c);
    let (title, about) = (m.title(), m.about());
    if ui.p.sees(r) {
        let (done, all) = m.boxes();
        let book = book && !m.book.is_empty();
        // The title alone stands in the middle.
        let h = if about.is_empty() && all == 0 && !book { 20.0 } else { 38.0 };
        let mut q = r.inset(12.0, (r.h - h) / 2.0);
        let mut top = q.cut_top(20.0);
        let when = when(st, m);
        let w = ui.p.measure(&when, 11.0, 400) + 2.0;
        ui.right(&when, top.cut_right(w), 11.0, 400, c.faint);
        top.cut_right(8.0);
        ui.text(&title, top, 13.0, 600, c.text);
        let mut q = rect(q.x, q.y + 1.0, q.w, 17.0);
        if all > 0 {
            let n = format!("{done}/{all}");
            let w = ui.p.measure(&n, 11.0, 600) + 2.0;
            ui.right(&n, q.cut_right(w), 11.0, 600, if done == all { c.faint } else { c.accent });
            q.cut_right(8.0);
        }
        if book {
            let w = (ui.p.measure(&m.book, 11.5, 600) + 2.0).min(q.w * 0.5);
            ui.text(&m.book, q.cut_left(w), 11.5, 600, c.dim);
            q.cut_left(7.0);
        }
        ui.text(&about, q, 11.5, 400, c.dim);
    }
    let s = ui.spot(r, &[title, about].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), radius, act);
    s.alt = Act::Open(What::Menu(Menu::Memo(m.path.clone())));
    s
}

// The text.

/// Room beside the text, inside of what scrolls.
const EDGE: f32 = 14.0;
const STEP: f32 = 22.0;
/// How far the words of a list are from their sign.
const SIGN: f32 = 28.0;

/// A line of a note, where it is drawn: from the left edge, whichever way the layout runs.
pub struct Piece {
    pub line: Line,
    pub para: Rc<Para>,
    pub x: f32,
    pub y: f32,
}
impl Piece {
    /// The sign in front of it.
    fn sign(&self) -> Rect {
        rect(if self.para.rtl { self.x + self.para.w + SIGN - 18.0 } else { self.x - SIGN }, self.y, 18.0, self.para.rows[0].h)
    }
}
pub struct Sheet {
    pub pieces: Vec<Piece>,
    pub h: f32,
}

fn style(l: &Line, first: bool) -> (f32, u16) {
    match l.kind {
        Mark::Plain | Mark::Head if first => (20.0, 600),
        Mark::Head => (16.0, 600),
        _ => (14.0, 400),
    }
}
/// The text of a note in an area of this width. What has been laid out before costs nothing again. `rtl`: how one reads here,
/// as long as nothing is written.
pub fn sheet(sh: &Shared, text: &str, w: f32, mut rtl: bool) -> Sheet {
    let mut y = 6.0;
    let mut pieces: Vec<Piece> = vec![];
    for (i, (line, words)) in lines(text).into_iter().zip(text.split('\n')).enumerate() {
        let (size, weight) = style(&line, i == 0);
        let x = EDGE + if line.kind.listed() { line.deep as f32 * STEP + SIGN } else { 0.0 };
        let from = words.char_indices().nth(line.text - line.from).map_or(words.len(), |c| c.0);
        // The first letter of a line says how it is read. One without any goes on like the one before it.
        rtl = begins_rtl(words).unwrap_or(rtl);
        let Some(para) = sh.para(&words[from..], size, weight, (w - x - EDGE).max(40.0), rtl) else { continue };
        let x = if rtl { w - x - para.w } else { x };
        if i > 0 && line.kind == Mark::Head {
            y += 8.0;
        }
        let h = para.h;
        pieces.push(Piece { line, para, x, y });
        y += h + if i == 0 && size > 15.0 { 8.0 } else { 4.0 };
    }
    Sheet { pieces, h: y + 24.0 }
}
impl Sheet {
    /// The line a place is in.
    fn piece(&self, at: usize) -> &Piece {
        &self.pieces[self.pieces.partition_point(|p| p.line.from <= at).saturating_sub(1)]
    }
    pub fn caret(&self, at: usize) -> Rect {
        let p = self.piece(at);
        let at = at.saturating_sub(p.line.text);
        let r = p.para.rows[p.para.row(at)];
        rect(p.x + p.para.x(at) - 0.8, p.y + r.y + 1.0, 1.6, r.h - 2.0)
    }
    /// All rows on screen, from top to bottom: the line, its row, and where it begins and ends.
    fn rows(&self) -> impl DoubleEndedIterator<Item = (&Piece, usize, f32, f32)> {
        self.pieces.iter().flat_map(|p| p.para.rows.iter().enumerate().map(move |(i, r)| (p, i, p.y + r.y, p.y + r.y + r.h)))
    }
    /// The place that is nearest to a point.
    pub fn at(&self, x: f32, y: f32) -> usize {
        let away = |r: &(&Piece, usize, f32, f32)| (r.2 - y).max(y - r.3).max(0.0);
        let Some((p, row, ..)) = self.rows().min_by(|a, b| away(a).total_cmp(&away(b))) else { return 0 };
        p.line.text + p.para.at(row, x - p.x)
    }
    /// The place `by` rows further down, as near to `x` as possible; before the first and after the last row there is
    /// only the beginning and the end.
    pub fn beside(&self, at: usize, by: isize, x: f32) -> usize {
        let p = self.piece(at);
        let row = p.para.row(at.saturating_sub(p.line.text));
        let now = self.rows().position(|r| r.0.line.from == p.line.from && r.1 == row).unwrap_or(0) as isize;
        let last = self.rows().count() as isize - 1;
        if now + by < 0 && now == 0 {
            return self.pieces[0].line.text;
        }
        if now + by > last && now == last {
            return p.line.to;
        }
        let Some((p, row, ..)) = self.rows().nth((now + by).between(0, last) as usize) else { return at };
        p.line.text + p.para.at(row, x - p.x)
    }
    /// Whether the line of a place is read from right to left.
    pub fn rtl(&self, at: usize) -> bool {
        self.piece(at).para.rtl
    }
    /// Where the row of a place begins and ends.
    pub fn ends(&self, at: usize) -> (usize, usize) {
        let p = self.piece(at);
        let r = p.para.rows[p.para.row(at.saturating_sub(p.line.text))];
        (p.line.text + r.from, p.line.text + r.to)
    }
    /// What the text between two places covers.
    fn covers(&self, a: usize, b: usize) -> Vec<Rect> {
        let mut all = vec![];
        for p in self.pieces.iter().filter(|p| p.line.from <= b && p.line.to >= a) {
            let (from, to) = (a.max(p.line.text) - p.line.text, b.between(p.line.text, p.line.to) - p.line.text);
            let mut here = p.para.covers(from, to);
            if let Some(r) = p.para.rows.last().filter(|_| b > p.line.to) {
                // The end of the line is part of it.
                let end = p.para.x(p.line.to - p.line.text);
                let more = rect(if p.para.rtl { end - 5.0 } else { end }, r.y, 5.0, r.h);
                match here.last_mut().filter(|h| h.y >= r.y && ((h.right() - more.x).abs() < 1.0 || (h.x - more.right()).abs() < 1.0)) {
                    Some(h) => *h = rect(h.x.min(more.x), h.y, h.w + more.w, h.h),
                    None => here.push(more),
                }
            }
            all.extend(here.into_iter().map(|r| r.offset(p.x, p.y)));
        }
        all
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let m = &st.memos;
    let a = ui.p.area();
    let (text, caret, composed) = m.pad.shown();
    let mirrored = ui.p.mirrored();
    let sheet = sheet(ui.p.shared(), &text, a.w, mirrored);
    // The sheet counts from the left edge, what is drawn from where the layout begins.
    let at = |r: Rect| if mirrored { r.mirror(a.w) } else { r };
    let s = ui.spot(a, tr("Note"), 0.0, Act::Field(Field::Memo));
    s.role = Role::Field;
    s.glow = None;
    ui.out.edits.push((Field::Memo, a, 14.0));
    let on = st.field == Some(Field::Memo);
    if text.is_empty() {
        let r = &sheet.pieces[0];
        ui.text(tr("Write something"), rect(EDGE, r.y, a.w - EDGE, r.para.h), 20.0, 600, c.faint);
    }
    let (from, to) = m.pad.selection();
    if on && from != to {
        for r in sheet.covers(from, to) {
            ui.p.fill(at(r), 3.0, c.accent.alpha(0.35));
        }
    }
    let mut boxes = vec![];
    for (i, p) in sheet.pieces.iter().enumerate() {
        let r = rect(0.0, p.y, a.w, p.para.h);
        if !ui.p.sees(r) {
            continue;
        }
        let sign = at(p.sign());
        match p.line.kind {
            Mark::Box(done) => {
                super::todo::tick(ui, i, sign, done);
                boxes.push((i, sign, done));
            }
            Mark::Dot => {
                let dot = at(p.sign().offset(if p.para.rtl { -2.0 } else { 2.0 }, 0.5));
                ui.p.circle(dot.cx(), dot.cy(), 2.4, c.dim);
            }
            _ => {}
        }
        let words = at(rect(p.x, p.y, p.para.w, p.para.h));
        ui.p.para(&p.para, words.x, words.y, if p.line.kind == Mark::Box(true) { c.faint } else { c.text });
    }
    if let Some((from, to)) = composed.filter(|_| on) {
        for r in sheet.covers(from, to) {
            ui.p.fill(at(rect(r.x, r.bottom() - 2.0, r.w.max(2.0), 1.5)), 0.75, c.accent.alpha(0.85));
        }
    }
    // Above the text, so that a click on them does not only put the caret there.
    let all: Vec<&str> = text.split('\n').collect();
    for (i, r, done) in boxes {
        ui.spot(r.inset(-5.0, -2.0), smooth_core::pad::words(all[i]), 8.0, Act::Memo(OnMemo::Tick(i))).role = Role::Toggle(done);
    }
    if on {
        ui.out.caret = Some(at(sheet.caret(caret)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn laid(text: &str) -> Sheet {
        sheet(&smooth_compose::Gfx::fonts().unwrap(), text, 300.0, false)
    }
    const TEXT: &str = "A list\n- [ ] milk\n  - [x] and a second one that is too long for a single row of this sheet\n\n# Later\nplain";

    #[test]
    fn a_click_puts_the_caret_where_it_is_drawn() {
        let s = laid(TEXT);
        for l in lines(TEXT) {
            for at in l.text..=l.to {
                let c = s.caret(at);
                assert_eq!(s.at(c.cx(), c.cy()), at, "{at}");
            }
        }
        assert_eq!((s.at(-50.0, -50.0), s.at(999.0, 9999.0)), (0, TEXT.chars().count()));
    }
    #[test]
    fn a_line_begins_at_its_own_side() {
        const MIXED: &str = "A list\n- [ ] خبز وجبن\n  - [x] two books\n\n- تفاح\n";
        let fonts = smooth_compose::Gfx::fonts().unwrap();
        for rtl in [false, true] {
            let s = sheet(&fonts, MIXED, 300.0, rtl);
            assert_eq!(s.pieces.iter().map(|p| p.para.rtl).collect::<Vec<_>>(), [false, true, false, false, true, true]);
            for p in &s.pieces {
                let (sign, words) = (p.sign(), rect(p.x, p.y, p.para.w, p.para.h));
                assert!(words.x > EDGE - 0.1 && words.right() < 300.0 - EDGE + 0.1, "{words:?}");
                if p.line.kind.listed() {
                    let beside = if p.para.rtl { sign.x - words.right() } else { words.x - sign.right() };
                    assert!((beside - 10.0).abs() < 0.1 && sign.x > EDGE - 0.1 && sign.right() < 300.0 - EDGE + 0.1, "{sign:?} and {words:?}");
                }
            }
            for l in lines(MIXED) {
                for at in l.text..=l.to {
                    let c = s.caret(at);
                    assert_eq!(s.at(c.cx(), c.cy()), at, "{at}");
                }
            }
            // All of it, and the ends of the lines in one piece with what is before them. Nothing of the last one is chosen.
            let all = s.covers(0, MIXED.chars().count());
            assert_eq!(all.len(), 5);
            assert!(all.iter().all(|r| r.w > 4.9 && r.x > 0.0 && r.right() < 300.0), "{all:?}");
            assert!((all[1].right() - s.caret(lines(MIXED)[1].text).cx()).abs() < 0.1);
        }
        // Where nothing says how it is read, it is as the layout.
        assert_eq!([false, true].map(|rtl| sheet(&fonts, "\n8:12", 300.0, rtl).pieces[1].para.rtl), [false, true]);
    }
    #[test]
    fn up_and_down_go_from_row_to_row() {
        let s = laid(TEXT);
        let end = TEXT.chars().count();
        let (mut at, mut seen) = (0, vec![]);
        while at != end {
            let next = s.beside(at, 1, 0.0);
            assert!(next > at, "{at}");
            seen.push(s.caret(at).y);
            at = next;
        }
        // The long line has more than one row, and after the last one it goes to its end.
        assert!(seen.len() > lines(TEXT).len(), "{seen:?}");
        assert!(seen.windows(2).all(|y| y[0] < y[1]), "{seen:?}");
        while at != 0 {
            let next = s.beside(at, -1, 0.0);
            assert!(next < at, "{at}");
            at = next;
        }
    }
    #[test]
    fn a_row_has_two_ends() {
        let s = laid(TEXT);
        let long = &lines(TEXT)[2];
        let (from, to) = s.ends(long.text + 2);
        assert!(from == long.text && to < long.to, "{from} {to}");
        assert_eq!(s.ends(long.to).1, long.to);
    }
}
