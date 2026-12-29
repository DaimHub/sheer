//! A text of several lines while it is being written, without the drawing. Positions count characters, not bytes.
//! It stays plain text: a line beginning with `- [ ] ` is a box to tick, one with `- ` belongs to a list, one with
//! `# ` is a heading. Such a mark is shown as what it means, so the caret never stands inside it.
use crate::edit::{Move, Preedit};
use std::ops::Range;

/// Nothing written by hand is longer; a whole log pasted by mistake is.
pub const MOST: usize = 200_000;
/// How many steps can be taken back.
const STEPS: usize = 500;
/// How far a list goes in.
const DEEP: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Head,
    Dot,
    /// Ticked or not.
    Box(bool),
}
impl Kind {
    pub fn listed(self) -> bool {
        matches!(self, Kind::Dot | Kind::Box(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// Its first character, and the place after its last one, where the line break is.
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
    /// Where its words begin, after the mark if it has one.
    pub text: usize,
    /// How many steps it is set in.
    pub deep: usize,
}
impl Line {
    pub fn is_blank(&self) -> bool {
        self.text == self.to
    }
}

/// One change, to be taken back.
#[derive(Clone, Debug, PartialEq)]
struct Step {
    at: usize,
    was: String,
    now: String,
    /// Where the caret and the other end of the selection were, before and after.
    before: (usize, usize),
    after: (usize, usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pad {
    pub text: String,
    pub caret: usize,
    /// The other end of the selection.
    pub anchor: usize,
    /// What an input method is composing, not yet part of the text.
    pub preedit: Option<Preedit>,
    /// Where the caret would like to be from left to right while it goes up and down.
    pub want: Option<f32>,
    done: Vec<Step>,
    undone: Vec<Step>,
    /// The next letter still belongs to the last step.
    open: bool,
}

/// The mark at the beginning of a line: what it means, how long it is, how far the line is set in.
fn mark(l: &[char]) -> (Kind, usize, usize) {
    let space = l.iter().take_while(|c| matches!(c, ' ' | '\t')).count();
    let deep = l[..space].iter().map(|c| if *c == '\t' { 2 } else { 1 }).sum::<usize>() / 2;
    let rest = &l[space..];
    let hashes = rest.iter().take_while(|c| **c == '#').count();
    if space == 0 && (1..=3).contains(&hashes) && rest.get(hashes) == Some(&' ') {
        return (Kind::Head, hashes + 1, 0);
    }
    let dash = if matches!(rest, ['-' | '*' | '•', ' ', ..]) { 2 } else { 0 };
    if let ['[', t @ (' ' | 'x' | 'X'), ']', end @ ..] = &rest[dash..] {
        // Some programs take away the space at the end of a line.
        if matches!(end, [] | [' ', ..]) {
            return (Kind::Box(*t != ' '), space + dash + 3 + end.len().min(1), deep.min(DEEP));
        }
    }
    if dash > 0 {
        return (Kind::Dot, space + dash, deep.min(DEEP));
    }
    (Kind::Plain, 0, 0)
}
/// The number a line begins with, as in `3. `, and how long that is with what stands before it.
fn number(l: &[char]) -> Option<(u32, usize)> {
    let space = l.iter().take_while(|c| **c == ' ').count();
    let digits: String = l[space..].iter().take_while(|c| c.is_ascii_digit()).collect();
    let end = space + digits.len();
    (digits.len() <= 4 && l.get(end) == Some(&'.') && l.get(end + 1) == Some(&' ')).then(|| Some((digits.parse().ok()?, end + 2)))?
}

pub fn lines(text: &str) -> Vec<Line> {
    let mut at = 0;
    text.split('\n')
        .map(|l| {
            let c: Vec<char> = l.chars().collect();
            let (kind, n, deep) = mark(&c);
            let from = at;
            at += c.len() + 1;
            Line { from, to: from + c.len(), kind, text: from + n, deep }
        })
        .collect()
}
/// What a line says, without its mark.
pub fn words(line: &str) -> &str {
    let c: Vec<char> = line.chars().collect();
    let n = mark(&c).1;
    line.char_indices().nth(n).map_or("", |(i, _)| &line[i..])
}

/// Whether `c` is drawn together with what stands before it, so that there is no place between them.
fn joins(before: char, c: char) -> bool {
    const JOINER: char = '\u{200d}';
    before == JOINER || c == JOINER || matches!(c, '\u{300}'..='\u{36f}' | '\u{fe00}'..='\u{fe0f}' | '\u{20d0}'..='\u{20ff}' | '\u{1f3fb}'..='\u{1f3ff}')
}

impl Pad {
    pub fn new(text: &str) -> Pad {
        let mut p = Pad { text: clean(text), ..Default::default() };
        p.caret = p.lines()[0].text;
        p.anchor = p.caret;
        p
    }
    fn len(&self) -> usize {
        self.text.chars().count()
    }
    /// Whether there is nothing in it but marks and empty lines.
    pub fn is_blank(&self) -> bool {
        self.text.split('\n').all(|l| words(l).trim().is_empty())
    }
    pub fn composing(&self) -> bool {
        self.preedit.as_ref().is_some_and(|p| !p.text.is_empty())
    }
    pub fn lines(&self) -> Vec<Line> {
        lines(&self.text)
    }
    /// The number of the line a position is in.
    pub fn row(&self, at: usize) -> usize {
        self.text.chars().take(at).filter(|c| *c == '\n').count()
    }
    fn line(&self, at: usize) -> Line {
        self.lines()[self.row(at)]
    }
    /// The nearest place where the caret can stand.
    fn rest(&self, at: usize) -> usize {
        let at = at.min(self.len());
        at.max(self.line(at).text)
    }
    fn byte(&self, at: usize) -> usize {
        self.text.char_indices().nth(at).map_or(self.text.len(), |c| c.0)
    }
    fn part(&self, r: Range<usize>) -> &str {
        let a = self.byte(r.start);
        &self.text[a..self.byte(r.end).max(a)]
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    /// The selection for copying and deleting: with the mark of its first line if it goes on into another one,
    /// and without the mark of its last line if nothing else of that one is in it.
    fn range(&self) -> (usize, usize) {
        let (a, b) = self.selection();
        let (first, last) = (self.line(a), self.line(b));
        if a != first.text || b <= first.to {
            return (a, b);
        }
        (first.from, if b == last.text { last.from } else { b })
    }
    pub fn selected(&self) -> String {
        let (a, b) = self.range();
        self.part(a..b).to_string()
    }
    /// The text as it is to be drawn, with what is being composed; then where the caret is in it, and where the
    /// composed part is.
    pub fn shown(&self) -> (String, usize, Option<(usize, usize)>) {
        match self.preedit.as_ref().filter(|p| !p.text.is_empty()) {
            Some(p) => {
                let n = p.text.chars().count();
                let i = self.byte(self.caret);
                (format!("{}{}{}", &self.text[..i], p.text, &self.text[i..]), self.caret + p.cursor.min(n), Some((self.caret, self.caret + n)))
            }
            None => (self.text.clone(), self.caret, None),
        }
    }

    // Changing it.

    /// Every change goes through here.
    fn change(&mut self, a: usize, b: usize, with: &str, after: (usize, usize)) {
        let (i, j) = (self.byte(a), self.byte(b));
        let was = self.text[i..j].to_string();
        let before = (self.caret, self.anchor);
        self.preedit = None;
        self.want = None;
        self.text.replace_range(i..j, with);
        // Words that were in the middle of a line may be a mark now.
        let after = (self.rest(after.0), self.rest(after.1));
        (self.caret, self.anchor) = after;
        if was == with {
            self.open = false;
            return;
        }
        self.undone.clear();
        let letter = with.chars().count() + was.chars().count() == 1 && !with.contains('\n') && !was.contains('\n');
        if let Some(s) = self.done.last_mut().filter(|_| self.open && letter) {
            // Word by word, and letters that are taken away one after the other belong together too.
            let new_word = s.now.ends_with(char::is_whitespace) && !with.starts_with(char::is_whitespace);
            if s.was.is_empty() && was.is_empty() && !new_word && s.at + s.now.chars().count() == a {
                s.now.push_str(with);
                s.after = after;
                return;
            }
            if s.now.is_empty() && with.is_empty() && (b == s.at || a == s.at) {
                s.was = if b == s.at { was + &s.was } else { s.was.clone() + &was };
                s.at = a;
                s.after = after;
                return;
            }
        }
        self.done.push(Step { at: a, was, now: with.into(), before, after });
        if self.done.len() > STEPS {
            self.done.remove(0);
        }
        self.open = letter;
    }
    fn replace(&mut self, a: usize, b: usize, with: &str) {
        let at = a + with.chars().count();
        self.change(a, b, with, (at, at));
    }
    /// Take back the last change, or do it again. `false` when there is none.
    pub fn undo(&mut self) -> bool {
        self.travel(false)
    }
    pub fn redo(&mut self) -> bool {
        self.travel(true)
    }
    fn travel(&mut self, again: bool) -> bool {
        let Some(s) = (if again { &mut self.undone } else { &mut self.done }).pop() else { return false };
        let (old, new, to) = if again { (&s.was, &s.now, s.after) } else { (&s.now, &s.was, s.before) };
        let (i, j) = (self.byte(s.at), self.byte(s.at + old.chars().count()));
        self.text.replace_range(i..j, new);
        (self.caret, self.anchor) = to;
        self.preedit = None;
        self.want = None;
        self.open = false;
        if again { &mut self.done } else { &mut self.undone }.push(s);
        true
    }

    /// Write something, in place of what is selected.
    pub fn insert(&mut self, s: &str) {
        let (mut a, b) = self.selection();
        let room = MOST.saturating_sub(self.len() - (b - a));
        let mut s: String = clean(s).chars().take(room).collect();
        let l = self.line(a);
        if a != b && a == self.lines()[0].text && b == self.len() {
            // All of it.
            a = 0;
        } else if a == l.text && l.text > l.from {
            if s.chars().count() > 1 && l.is_blank() && mark(&s.chars().collect::<Vec<_>>()).1 > 0 {
                // It brings a mark of its own.
                a = l.from;
            } else if !s.is_empty() && !s.starts_with(' ') && self.part(a - 1..a) == "]" {
                s.insert(0, ' ');
            }
        }
        self.replace(a, b, &s);
        if s == " " {
            self.boxed();
        }
    }
    /// `[]` and a space at the beginning of a line make a box.
    fn boxed(&mut self) {
        let l = self.line(self.caret);
        let head = self.part(l.from..self.caret).to_string();
        let t = head.trim_start();
        if matches!(t, "[] " | "[ ] " | "- [] " | "* [] ") {
            let space = &head[..head.len() - t.len()];
            self.replace(l.from, self.caret, &format!("{space}- [ ] "));
        }
    }
    /// Enter. A list goes on with its next line, and ends when nothing was written in the last one.
    pub fn enter(&mut self) {
        let (a, b) = self.selection();
        if a != b {
            self.replace(a, b, "");
        }
        let (l, at) = (self.line(self.caret), self.caret);
        let own: Vec<char> = self.part(l.from..l.to).chars().collect();
        if !l.kind.listed() {
            if let Some((n, len)) = number(&own).filter(|n| at >= l.from + n.1) {
                if l.from + len == l.to {
                    return self.replace(l.from, l.to, "");
                }
                let space: String = own.iter().take_while(|c| **c == ' ').collect();
                return self.replace(at, at, &format!("\n{space}{}. ", n + 1));
            }
            return self.replace(at, at, "\n");
        }
        if l.is_blank() {
            if l.deep > 0 {
                self.set_in(false);
            } else {
                self.replace(l.from, l.text, "");
            }
            return;
        }
        let space: String = own.iter().take_while(|c| matches!(c, ' ' | '\t')).collect();
        let next = format!("{space}{}", if l.kind == Kind::Dot { "- " } else { "- [ ] " });
        if at == l.text {
            // Before the first word: this line moves down as it is, tick and all.
            let to = at + next.chars().count() + 1;
            return self.change(l.from, l.from, &(next + "\n"), (to, to));
        }
        self.replace(at, at, &format!("\n{next}"));
    }
    /// A new line without a mark.
    pub fn new_line(&mut self) {
        self.insert("\n");
    }
    /// Delete the selection, or what `m` jumps over.
    pub fn delete(&mut self, m: Move) {
        let (a, b) = self.selection();
        if a != b {
            let (a, b) = self.range();
            return self.replace(a, b, "");
        }
        let l = self.line(self.caret);
        if matches!(m, Move::Left | Move::WordLeft) && self.caret == l.text && l.text > l.from {
            // First the mark goes, then the line break before it.
            return self.replace(l.from, l.text, "");
        }
        let t = self.to(m);
        self.replace(t.min(self.caret), t.max(self.caret), "");
    }

    /// Give these lines other marks, as one step. The caret stays where it is in their words.
    fn remark(&mut self, which: Range<usize>, f: impl Fn(&Line, &str) -> String) {
        let all = &self.lines()[which];
        let (Some(first), Some(last)) = (all.first(), all.last()) else { return };
        let (mut new, mut n) = (String::new(), first.from);
        let mut ends = (self.caret, self.anchor);
        for l in all {
            if n > first.from {
                new.push('\n');
                n += 1;
            }
            let m = f(l, self.part(l.from..l.text));
            let long = m.chars().count();
            for (end, was) in [(&mut ends.0, self.caret), (&mut ends.1, self.anchor)] {
                if (l.from..=l.to).contains(&was) {
                    *end = n + long + was.saturating_sub(l.text);
                }
            }
            new.push_str(&m);
            new.push_str(self.part(l.text..l.to));
            n += long + l.to - l.text;
        }
        // What comes after them moves along.
        for (end, was) in [(&mut ends.0, self.caret), (&mut ends.1, self.anchor)] {
            if was > last.to {
                *end = n + was - last.to;
            }
        }
        self.change(first.from, last.to, &new, ends);
    }
    /// The lines the selection touches; those without a word only if there is no other.
    fn touched(&self) -> Range<usize> {
        let (a, b) = self.range();
        // One that is only begun does not count.
        let last = if b > a && b == self.line(b).from { b - 1 } else { b };
        self.row(a)..self.row(last) + 1
    }
    /// Tick the box of a line, or take the tick away.
    pub fn tick(&mut self, row: usize) {
        self.remark(row..row + 1, |l, m| match l.kind {
            Kind::Box(true) => m.replace(['x', 'X'], " "),
            Kind::Box(false) => m.replace("[ ]", "[x]"),
            _ => m.into(),
        });
    }
    /// Tick what is selected, or give it a box if it has none yet.
    pub fn tick_here(&mut self) {
        let rows = self.touched();
        let all = &self.lines()[rows.clone()];
        let several = all.len() > 1;
        if all.iter().any(|l| !matches!(l.kind, Kind::Box(_)) && !(several && l.is_blank())) {
            return self.box_here();
        }
        let on = all.iter().any(|l| l.kind == Kind::Box(false));
        self.remark(rows, |l, m| match l.kind {
            Kind::Box(true) if !on => m.replace(['x', 'X'], " "),
            Kind::Box(false) if on => m.replace("[ ]", "[x]"),
            _ => m.into(),
        });
    }
    /// Give the selected lines boxes, or take them away if all have one.
    pub fn box_here(&mut self) {
        let rows = self.touched();
        let all = &self.lines()[rows.clone()];
        let several = all.len() > 1;
        let counts = |l: &Line| !(several && l.is_blank());
        let have = all.iter().filter(|l| counts(l)).all(|l| matches!(l.kind, Kind::Box(_)));
        self.remark(rows, |l, m| {
            let space: String = m.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
            match l.kind {
                _ if !counts(l) => m.into(),
                Kind::Box(_) if have => String::new(),
                Kind::Box(_) => m.into(),
                _ => space + "- [ ] ",
            }
        });
    }
    /// Set the selected lines of a list one step in or out. `false` when there is no list here.
    pub fn set_in(&mut self, more: bool) -> bool {
        let rows = self.touched();
        let all = &self.lines()[rows.clone()];
        if !all.iter().any(|l| l.kind.listed()) || !more && all.iter().all(|l| l.deep == 0) {
            return false;
        }
        self.remark(rows, |l, m| match l.kind {
            Kind::Dot | Kind::Box(_) if more && l.deep < DEEP => format!("  {m}"),
            Kind::Dot | Kind::Box(_) if !more && m.starts_with('\t') => m[1..].into(),
            Kind::Dot | Kind::Box(_) if !more => m.strip_prefix("  ").unwrap_or(m.trim_start()).into(),
            _ => m.into(),
        });
        true
    }

    // Moving in it.

    fn to(&self, m: Move) -> usize {
        let l = self.line(self.caret);
        let mut i = self.caret;
        match m {
            Move::Start => return self.rest(0),
            Move::End => return self.len(),
            // From one line into the other.
            Move::Left | Move::WordLeft if i <= l.text => return if l.from == 0 { l.text } else { l.from - 1 },
            Move::Right | Move::WordRight if i >= l.to => return if l.to == self.len() { l.to } else { self.rest(l.to + 1) },
            _ => {}
        }
        let c: Vec<char> = self.part(l.from..l.to).chars().collect();
        let at = |i: usize| c[i - l.from];
        match m {
            Move::Left => {
                i -= 1;
                while i > l.text && joins(at(i - 1), at(i)) {
                    i -= 1;
                }
            }
            Move::Right => {
                i += 1;
                while i < l.to && joins(at(i - 1), at(i)) {
                    i += 1;
                }
            }
            Move::WordLeft => {
                while i > l.text && at(i - 1).is_whitespace() {
                    i -= 1;
                }
                while i > l.text && !at(i - 1).is_whitespace() {
                    i -= 1;
                }
            }
            _ => {
                while i < l.to && !at(i).is_whitespace() {
                    i += 1;
                }
                while i < l.to && at(i).is_whitespace() {
                    i += 1;
                }
            }
        }
        i
    }
    pub fn go(&mut self, m: Move, select: bool) {
        let (a, b) = self.selection();
        let to = match m {
            // Arrow keys drop a selection at its edge.
            Move::Left if !select && a != b => a,
            Move::Right if !select && a != b => b,
            _ => self.to(m),
        };
        self.place(to, select);
    }
    pub fn place(&mut self, at: usize, select: bool) {
        self.preedit = None;
        self.want = None;
        self.open = false;
        self.caret = self.rest(at);
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn select_all(&mut self) {
        self.place(0, false);
        self.place(usize::MAX, true);
    }
    /// The word at a position, as a double click takes it.
    pub fn select_word(&mut self, at: usize) {
        let l = self.line(self.rest(at));
        let c: Vec<char> = self.part(l.text..l.to).chars().collect();
        if c.is_empty() {
            return self.place(l.text, false);
        }
        let class = |c: char| if c.is_alphanumeric() || c == '_' { 0 } else { 1 + c.is_whitespace() as u8 };
        let mut i = self.rest(at).saturating_sub(l.text).min(c.len() - 1);
        // Right behind a word it means that one, and not the space.
        if i > 0 && c[i].is_whitespace() && !c[i - 1].is_whitespace() {
            i -= 1;
        }
        let from = i - c[..i].iter().rev().take_while(|x| class(**x) == class(c[i])).count();
        let to = i + c[i..].iter().take_while(|x| class(**x) == class(c[i])).count();
        self.place(l.text + from, false);
        self.place(l.text + to, true);
    }
    /// The whole line.
    pub fn select_line(&mut self, at: usize) {
        let l = self.line(self.rest(at));
        self.place(l.text, false);
        self.place(l.to, true);
    }

    // What an input method composes.

    /// An empty string clears it.
    pub fn set_preedit(&mut self, s: &str, cursor: usize) {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        if s.is_empty() {
            self.preedit = None;
            return;
        }
        let (a, b) = self.selection();
        if a != b {
            self.replace(a, b, "");
        }
        let n = s.chars().count();
        self.preedit = Some(Preedit { text: s, cursor: cursor.min(n) });
    }
    pub fn commit_preedit(&mut self, s: &str) {
        self.preedit = None;
        if !s.is_empty() {
            self.insert(s);
        }
    }
}

/// Line breaks as they are here, and nothing that cannot be seen.
fn clean(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
    s.chars().map(|c| if c == '\r' { '\n' } else { c }).filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pad where `|` is the caret, and `^` the other end of the selection if there is one.
    fn pad(s: &str) -> Pad {
        let at = |m: char, o: char| s.chars().filter(|c| *c != o).position(|c| c == m);
        let caret = at('|', '^').unwrap_or(0);
        Pad { text: s.replace(['|', '^'], ""), caret, anchor: at('^', '|').unwrap_or(caret), ..Default::default() }
    }
    fn show(p: &Pad) -> String {
        let mut c: Vec<char> = p.text.chars().collect();
        c.insert(p.caret, '|');
        if p.anchor != p.caret {
            c.insert(p.anchor + (p.anchor > p.caret) as usize, '^');
        }
        c.into_iter().collect()
    }
    fn after(s: &str, f: impl FnOnce(&mut Pad)) -> String {
        let mut p = pad(s);
        f(&mut p);
        show(&p)
    }
    fn typed(p: &mut Pad, s: &str) {
        for c in s.chars() {
            if c == '\n' {
                p.enter();
            } else {
                p.insert(c.encode_utf8(&mut [0; 4]));
            }
        }
    }

    #[test]
    fn marks() {
        let kinds: Vec<_> = lines("Titre\n# Un\n- lait\n- [ ] pain\n  - [x] œufs\n[X] sel\n- [ ]\n-pas\n\t* thé\n#pas\n[y] non\n").iter().map(|l| (l.kind, l.text - l.from, l.deep)).collect();
        use Kind::*;
        assert_eq!(
            kinds,
            [
                (Plain, 0, 0),
                (Head, 2, 0),
                (Dot, 2, 0),
                (Box(false), 6, 0),
                (Box(true), 8, 1),
                (Box(true), 4, 0),
                (Box(false), 5, 0),
                (Plain, 0, 0),
                (Dot, 3, 1),
                (Plain, 0, 0),
                (Plain, 0, 0),
                (Plain, 0, 0)
            ]
        );
        assert_eq!((words("  - [x] œufs"), words("# Été"), words("- [ ]"), words("rien")), ("œufs", "Été", "", "rien"));
        assert!(Pad::new("\n- [ ] \n  \n").is_blank() && !Pad::new("- [ ] a").is_blank());
    }
    #[test]
    fn the_caret_stays_out_of_marks() {
        assert_eq!(show(&Pad::new("- [ ] pain")), "- [ ] |pain");
        assert_eq!(after("un|\n- [ ] deux", |p| p.go(Move::Right, false)), "un\n- [ ] |deux");
        assert_eq!(after("un\n- [ ] |deux", |p| p.go(Move::Left, false)), "un|\n- [ ] deux");
        assert_eq!(after("un\n- [ ] deux|", |p| p.go(Move::WordLeft, false)), "un\n- [ ] |deux");
        assert_eq!(after("un\n- [ ] |deux", |p| p.go(Move::WordLeft, false)), "un|\n- [ ] deux");
        assert_eq!(after("# un|\ndeux", |p| p.go(Move::Start, true)), "# |un^\ndeux");
        assert_eq!(after("a|b", |p| p.go(Move::End, false)), "ab|");
        // Letters made of several signs are one.
        assert_eq!(after("|e\u{301}t", |p| p.go(Move::Right, false)), "e\u{301}|t");
        assert_eq!(after("👨\u{200d}👩|", |p| p.go(Move::Left, false)), "|👨\u{200d}👩");
    }
    #[test]
    fn a_box_is_typed() {
        let mut p = Pad::default();
        typed(&mut p, "Courses\n[] lait\npain");
        assert_eq!(show(&p), "Courses\n- [ ] lait\n- [ ] pain|");
        // Nothing in the last one: the list is over.
        typed(&mut p, "\n\nfin");
        assert_eq!(show(&p), "Courses\n- [ ] lait\n- [ ] pain\nfin|");
        p = Pad::default();
        typed(&mut p, "[ ] a");
        assert_eq!(p.text, "- [ ] a");
        p = Pad::default();
        typed(&mut p, "voir [] ici");
        assert_eq!(p.text, "voir [] ici");
        // Another program has cut the space away.
        assert_eq!(after("- [ ]|", |p| p.insert("a")), "- [ ] a|");
        assert_eq!(after("- [ ]|", |p| p.insert(" ")), "- [ ] |");
    }
    #[test]
    fn enter() {
        let enter = |s| after(s, |p| p.enter());
        assert_eq!(enter("- [x] pa|in"), "- [x] pa\n- [ ] |in");
        assert_eq!(enter("- [x] |pain"), "- [ ] \n- [x] |pain");
        assert_eq!(enter("  - |"), "- |");
        assert_eq!(enter("- |"), "|");
        assert_eq!(enter("1. un|"), "1. un\n2. |");
        assert_eq!(enter("1. un\n2. |"), "1. un\n|");
        assert_eq!(enter("9. |un"), "9. \n10. |un");
        assert_eq!(enter("|1. un"), "\n|1. un");
        assert_eq!(enter("# Tit|re"), "# Tit\n|re");
        assert_eq!(enter("- |un\ndeux^\n"), "|\n");
        assert_eq!(after("- [ ] un|", |p| p.new_line()), "- [ ] un\n|");
    }
    #[test]
    fn deleting() {
        let back = |s| after(s, |p| p.delete(Move::Left));
        assert_eq!(back("un\n- [ ] |deux"), "un\n|deux");
        assert_eq!(back("un\n|deux"), "un|deux");
        assert_eq!(back("|un"), "|un");
        assert_eq!(after("un|\n- [ ] deux", |p| p.delete(Move::Right)), "un|deux");
        // Whole lines go with their marks and leave the next one its own.
        assert_eq!(back("- [ ] |un\n- [x] ^deux"), "- [x] |deux");
        assert_eq!(back("a\n- [ ] |un\n- [x] deux^"), "a\n|");
        assert_eq!(back("a|b\n- [x] ^deux"), "a|deux");
        assert_eq!(after("un deux|", |p| p.delete(Move::WordLeft)), "un |");
        assert_eq!(after("- un\n- |deux^\n- trois", |p| p.delete(Move::Right)), "- un\n- |\n- trois");
    }
    #[test]
    fn copying_and_pasting() {
        assert_eq!(pad("- [ ] |un\n- [x] deux^").selected(), "- [ ] un\n- [x] deux");
        assert_eq!(pad("- [ ] |un^").selected(), "un");
        assert_eq!(pad("- [ ] |un\n- [x] ^deux").selected(), "- [ ] un\n");
        assert_eq!(after("- [ ] |", |p| p.insert("- [x] a\r\n- [ ] b")), "- [x] a\n- [ ] b|");
        assert_eq!(after("- [ ] x|", |p| p.insert("a\rb\u{7}")), "- [ ] xa\nb|");
        let mut p = pad("# Titre\n- [ ] a|");
        p.select_all();
        assert_eq!(p.selected(), "# Titre\n- [ ] a");
        p.insert("- b");
        assert_eq!(show(&p), "- b|");
        p = Pad::default();
        p.insert(&"a".repeat(MOST + 5));
        assert_eq!(p.len(), MOST);
    }
    #[test]
    fn taking_back() {
        let mut p = Pad::default();
        typed(&mut p, "un deux");
        assert!(p.undo());
        assert_eq!(show(&p), "un |");
        assert!(p.undo() && !p.undo());
        assert_eq!(show(&p), "|");
        assert!(p.redo() && p.redo() && !p.redo());
        assert_eq!(show(&p), "un deux|");
        for _ in 0..4 {
            p.delete(Move::Left);
        }
        assert_eq!(p.text, "un ");
        p.undo();
        assert_eq!(show(&p), "un deux|");
        // After a move something new begins.
        p.go(Move::Left, false);
        p.insert("é");
        p.insert("è");
        p.undo();
        assert_eq!(show(&p), "un deu|x");
        p.insert("!");
        assert!(!p.redo());
        // A box that was made of what was typed can be what was typed again.
        p = Pad::default();
        typed(&mut p, "[] ");
        assert_eq!(p.text, "- [ ] ");
        p.undo();
        assert_eq!(p.text, "[] ");
        // What was selected is selected again.
        p = pad("a|bc^d");
        p.insert("x");
        p.undo();
        assert_eq!(show(&p), "a|bc^d");
        // Long ago is forgotten.
        p = Pad::default();
        for _ in 0..STEPS + 10 {
            p.enter();
        }
        while p.undo() {}
        assert_eq!(p.len(), 10);
    }
    #[test]
    fn ticking() {
        assert_eq!(after("- [ ] un|", |p| p.tick(0)), "- [x] un|");
        assert_eq!(after("- [ ] un\n- [X] xi|", |p| p.tick(1)), "- [ ] un\n- [ ] xi|");
        assert_eq!(after("a|\nb", |p| p.tick_here()), "- [ ] a|\nb");
        assert_eq!(after("- a|", |p| p.tick_here()), "- [ ] a|");
        assert_eq!(after("- [ ] a|", |p| p.tick_here()), "- [x] a|");
        assert_eq!(after("- [x] |a\n- [ ] b^", |p| p.tick_here()), "- [x] |a\n- [x] b^");
        assert_eq!(after("- [x] |a\n- [x] b^\nc", |p| p.tick_here()), "- [ ] |a\n- [ ] b^\nc");
        // Far away from the caret.
        assert_eq!(after("- [ ] un\ndeux|", |p| p.tick(0)), "- [x] un\ndeux|");
        let mut p = pad("- [ ] un|");
        p.tick(0);
        p.undo();
        assert_eq!(show(&p), "- [ ] un|");
    }
    #[test]
    fn boxes_for_several() {
        assert_eq!(after("|a\n\n- b\n  - [x] c^", |p| p.box_here()), "- [ ] |a\n\n- [ ] b\n  - [x] c^");
        assert_eq!(after("- [ ] |a\n- [x] b^", |p| p.box_here()), "|a\nb^");
        assert_eq!(after("|", |p| p.box_here()), "- [ ] |");
        assert_eq!(after("- [ ] |", |p| p.box_here()), "|");
        // The next line was only touched.
        assert_eq!(after("|a\n^b", |p| p.box_here()), "- [ ] |a\n^b");
    }
    #[test]
    fn setting_in() {
        assert_eq!(after("- a\n- b|", |p| assert!(p.set_in(true))), "- a\n  - b|");
        assert_eq!(after("- a\n  - b|", |p| assert!(p.set_in(false))), "- a\n- b|");
        assert_eq!(after("\t- b|", |p| assert!(p.set_in(false))), "- b|");
        assert_eq!(after("a|", |p| assert!(!p.set_in(true))), "a|");
        assert_eq!(after("- a|", |p| assert!(!p.set_in(false))), "- a|");
        assert_eq!(after("- |a\n- [ ] b^", |p| assert!(p.set_in(true))), "  - |a\n  - [ ] b^");
        let mut p = pad("- a|");
        for _ in 0..20 {
            p.set_in(true);
        }
        assert_eq!(p.lines()[0].deep, DEEP);
    }
    #[test]
    fn choosing_with_the_mouse() {
        assert_eq!(after("- [ ] l'été, oui", |p| p.select_word(10)), "- [ ] l'^été|, oui");
        assert_eq!(after("un deux", |p| p.select_word(99)), "un ^deux|");
        assert_eq!(after("un\n\ndeux", |p| p.select_word(3)), "un\n|\ndeux");
        assert_eq!(after("un\n- deux\n", |p| p.select_line(4)), "un\n- ^deux|\n");
    }
    #[test]
    fn composing() {
        let mut p = pad("a\n明天|看牙");
        p.set_preedit("xia'wu", 6);
        assert!(p.composing());
        assert_eq!(p.shown(), ("a\n明天xia'wu看牙".into(), 10, Some((4, 10))));
        p.commit_preedit("下午");
        assert_eq!((show(&p).as_str(), p.composing()), ("a\n明天下午|看牙", false));
        p.set_preedit("abc", 1);
        p.go(Move::Left, false);
        assert!(!p.composing());
        p = pad("|ab^c");
        p.set_preedit("x", 9);
        assert_eq!(p.shown(), ("xc".into(), 1, Some((0, 1))));
    }
    /// Whatever is pressed: the caret stays in the text and out of marks, and everything can be taken back.
    #[test]
    fn nothing_breaks_it() {
        let mut seed = 7u32;
        let mut dice = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) % n
        };
        const PARTS: [&str; 12] = ["a", " ", "[] ", "- [x] é\nb", "\n", "# ", "- ", "👨\u{200d}👩", "[ ]", "  ", "12. ", "\t"];
        const MOVES: [Move; 6] = [Move::Left, Move::Right, Move::WordLeft, Move::WordRight, Move::Start, Move::End];
        for _ in 0..60 {
            let start = PARTS[dice(12) as usize].repeat(2);
            let mut p = Pad::new(&start);
            let mut n = 0;
            for _ in 0..120 {
                match dice(12) {
                    0..=3 => p.insert(PARTS[dice(12) as usize]),
                    4 => p.enter(),
                    5 => p.delete(MOVES[dice(6) as usize]),
                    6 | 7 => p.go(MOVES[dice(6) as usize], dice(2) == 0),
                    8 => p.tick_here(),
                    9 => p.box_here(),
                    10 => _ = p.set_in(dice(2) == 0),
                    _ => p.place(dice(40) as usize, dice(2) == 0),
                }
                n += 1;
                for at in [p.caret, p.anchor] {
                    assert!(at <= p.len() && at >= p.line(at).text, "step {n}: {}", show(&p));
                }
                let _ = p.selected();
            }
            let end = p.text.clone();
            while p.undo() {}
            assert_eq!(p.text, start);
            while p.redo() {}
            assert_eq!(p.text, end);
        }
    }
}
