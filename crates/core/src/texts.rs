//! Text messages on a phone: who wrote what, sorted into conversations, and the names behind the numbers.
use crate::mime::{base64, clean, turns, unpack};
use crate::phone::{number, text};
use crate::search::fold;
use serde_json::Value;
use std::collections::HashMap;

/// Where a message is on its way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    /// It came to us.
    #[default]
    In,
    Sent,
    Waiting,
    Failed,
}
/// A message.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    /// Its number on the phone, 0 as long as only we know it.
    pub id: i64,
    /// The conversation it belongs to.
    pub thread: i64,
    /// The numbers of everyone else in it. Whoever wrote it comes first, if that was not the user.
    pub who: Vec<String>,
    pub words: String,
    /// In milliseconds since 1970.
    pub at: i64,
    pub way: Way,
    pub seen: bool,
    /// Pictures and other things that came with it.
    pub files: Vec<Attached>,
    /// Which card of the phone it belongs to.
    pub card: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attached {
    /// `image/jpeg`
    pub kind: String,
    /// A small version of the picture.
    pub small: Vec<u8>,
}
impl Text {
    /// Reads one the way a phone tells it. Drafts are left out.
    pub fn read(v: &Value) -> Option<Text> {
        let num = |name: &str| v.get(name).and_then(number);
        let way = match num("type")? {
            1 => Way::In,
            2 => Way::Sent,
            4 | 6 => Way::Waiting,
            5 => Way::Failed,
            _ => return None,
        };
        let list = |name: &str| v.get(name).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let who: Vec<String> = list("addresses").iter().filter_map(|a| Some(clean(&text(a.get("address")?)))).filter(|a| !a.is_empty()).take(100).collect();
        let files = list("attachments").iter().take(20).map(|a| Attached {
            kind: a.get("mime_type").map(text).unwrap_or_default().to_ascii_lowercase(),
            small: a.get("encoded_thumbnail").and_then(Value::as_str).map(|t| base64(t.as_bytes())).unwrap_or_default(),
        });
        let words: String = v.get("body").map(text).unwrap_or_default().chars().filter(|c| !turns(*c) && (!c.is_control() || *c == '\n')).take(20_000).collect();
        Some(Text {
            id: num("_id").unwrap_or(0),
            thread: num("thread_id")?,
            who,
            words: words.trim().into(),
            at: num("date").filter(|t| (0..=9_999_999_999_999).contains(t))?,
            way,
            seen: num("read").map_or_else(|| v.get("read").and_then(Value::as_bool).unwrap_or(true), |n| n != 0),
            files: files.collect(),
            card: num("sub_id").filter(|n| *n >= 0),
        })
    }
}

/// Those who write to each other, and what they wrote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thread {
    pub id: i64,
    pub who: Vec<String>,
    /// The oldest first.
    pub texts: Vec<Text>,
    /// Nothing came before these.
    pub whole: bool,
}
impl Thread {
    pub fn last(&self) -> Option<&Text> {
        self.texts.last()
    }
    fn is_with(&self, who: &[String]) -> bool {
        self.who.len() == who.len() && who.iter().all(|w| self.who.iter().any(|x| same(x, w)))
    }
    /// The card that is used in it.
    pub fn card(&self) -> Option<i64> {
        self.texts.iter().rev().find_map(|t| t.card)
    }
}
/// All conversations that are known, the one with the latest message first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Threads(pub Vec<Thread>);
impl Threads {
    pub fn get(&self, id: i64) -> Option<&Thread> {
        self.0.iter().find(|t| t.id == id)
    }
    /// The one with exactly these people.
    pub fn with(&self, who: &[String]) -> Option<&Thread> {
        self.0.iter().find(|t| t.is_with(who))
    }
    /// The conversation with these people, or a new one. As long as the phone knows nothing of it, its number is below
    /// zero.
    pub fn begin(&mut self, who: Vec<String>) -> i64 {
        if let Some(t) = self.with(&who) {
            return t.id;
        }
        let id = self.0.iter().map(|t| t.id).min().unwrap_or(0).min(0) - 1;
        self.0.push(Thread { id, who, texts: vec![], whole: true });
        id
    }
    /// Those that were begun here and that the phone knows of by now: their numbers so far, and the real ones.
    pub fn settle(&mut self) -> Vec<(i64, i64)> {
        let mut now = vec![];
        while let Some((i, real)) = self.0.iter().enumerate().filter(|(_, t)| t.id < 0).find_map(|(i, t)| Some((i, self.0.iter().find(|r| r.id >= 0 && r.is_with(&t.who))?.id))) {
            let begun = self.0.remove(i);
            if let Some(t) = self.0.iter_mut().find(|t| t.id == real) {
                // Whatever the phone has not told of yet comes along.
                for x in begun.texts.into_iter().filter(|x| !t.texts.iter().any(|y| y.way != Way::In && y.words == x.words)).collect::<Vec<_>>() {
                    t.texts.push(Text { thread: real, ..x });
                }
            }
            now.push((begun.id, real));
        }
        self.sort();
        now
    }
    /// Takes in what the phone tells, and says which conversations have changed.
    pub fn add(&mut self, texts: Vec<Text>) -> Vec<i64> {
        let mut changed = vec![];
        for t in texts {
            let at = match self.0.iter().position(|x| x.id == t.thread) {
                Some(i) => i,
                None => {
                    self.0.push(Thread { id: t.thread, ..Default::default() });
                    self.0.len() - 1
                }
            };
            let c = &mut self.0[at];
            // The phone counts those with pictures on their own, so a number alone may mean two. Some apps give a message
            // another time once it has gone.
            let ours = t.way != Way::In;
            match c.texts.iter().position(|x| x.id != 0 && x.id == t.id && (x.at == t.at || ours && x.way != Way::In && x.words == t.words)) {
                Some(i) if c.texts[i] == t => continue,
                Some(i) => drop(c.texts.remove(i)),
                // What was written here comes back from the phone.
                None if ours => {
                    if let Some(i) = c.texts.iter().position(|x| x.id == 0 && x.words == t.words) {
                        c.texts.remove(i);
                    }
                }
                None => {}
            }
            // Whoever wrote it comes first in a message, but in the conversation everybody keeps their place.
            if c.who.len() < t.who.len() {
                c.who = t.who.clone();
            }
            let i = c.texts.partition_point(|x| (x.at, x.id) <= (t.at, t.id));
            c.texts.insert(i, t);
            if !changed.contains(&c.id) {
                changed.push(c.id);
            }
        }
        self.sort();
        changed
    }
    /// The user has written this, and the phone has not sent it yet.
    pub fn write(&mut self, thread: i64, words: &str, now: i64) {
        if let Some(c) = self.0.iter_mut().find(|t| t.id == thread) {
            let at = c.last().map_or(now, |l| l.at.max(now));
            c.texts.push(Text { id: 0, thread, who: c.who.clone(), words: words.into(), at, way: Way::Waiting, seen: true, files: vec![], card: c.card() });
        }
        self.sort();
    }
    fn sort(&mut self) {
        self.0.sort_by_key(|t| std::cmp::Reverse(t.last().map_or(0, |l| l.at)));
    }
}

/// The address book of the phone, as far as it matters here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct People {
    /// A name, and the numbers behind it.
    pub list: Vec<(String, Vec<String>)>,
    /// Who may be behind a number with this end.
    ends: HashMap<String, Vec<usize>>,
}
/// So many digits at the end of a number are enough to look for it.
const END: usize = 7;
impl People {
    /// Reads an entry, a vCard.
    pub fn add(&mut self, card: &str) {
        let Some((name, numbers)) = entry(card) else { return };
        let i = self.list.len();
        for n in &numbers {
            self.ends.entry(end(n)).or_default().push(i);
        }
        self.list.push((name, numbers));
    }
    /// Who has this number.
    pub fn name(&self, number: &str) -> Option<&str> {
        let i = self.ends.get(&end(number))?.iter().find(|i| self.list[**i].1.iter().any(|n| same(n, number)))?;
        Some(&self.list[*i].0)
    }
    /// The name, or else the number the way people write it.
    pub fn call(&self, number: &str) -> String {
        self.name(number).map_or_else(|| pretty(number), Into::into)
    }
    /// All of them, for a conversation.
    pub fn call_all(&self, who: &[String]) -> String {
        who.iter().map(|w| self.call(w)).collect::<Vec<_>>().join(", ")
    }
}
/// Somebody to write to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Contact {
    /// A conversation there is already.
    Thread(i64),
    /// A name from the address book, or nothing, and a number.
    Number(String, String),
}
/// So many of them are enough to choose from.
const MOST: usize = 60;
/// Who can be meant by this: conversations with it in their names, numbers or last words, then others from the address
/// book. A number that nobody has is one to write to as well.
pub fn find(all: &Threads, people: &People, what: &str) -> Vec<Contact> {
    let folded = |s: &str| s.chars().map(fold).collect::<String>();
    let words: Vec<String> = what.split_whitespace().map(folded).collect();
    if words.is_empty() {
        return all.0.iter().map(|t| Contact::Thread(t.id)).collect();
    }
    let has = |s: &str| {
        let s = folded(s);
        words.iter().all(|w| s.contains(w.as_str()))
    };
    let typed = core(what);
    let number = typed.len() > 2 && what.chars().all(|c| c.is_ascii_digit() || " .-()+/".contains(c));
    let like = |n: &str| number && digits(n).contains(&typed);
    let mut v = vec![];
    let mut known: Vec<&str> = vec![];
    for t in &all.0 {
        if has(&people.call_all(&t.who)) || t.who.iter().any(|w| like(w)) || t.last().is_some_and(|l| has(&l.words)) {
            v.push(Contact::Thread(t.id));
        }
        if let [one] = &t.who[..] {
            known.push(one);
        }
    }
    for (name, n) in people.list.iter().flat_map(|(name, all)| all.iter().map(move |n| (name, n))).filter(|(name, n)| has(name) || like(n)) {
        if v.len() < MOST && !known.iter().any(|k| same(k, n)) {
            known.push(n);
            v.push(Contact::Number(name.clone(), n.clone()));
        }
    }
    if number && !known.iter().any(|k| same(k, what)) {
        v.push(Contact::Number(String::new(), what.trim().into()));
    }
    v
}

/// Some write `+33 (0)6`, where the zero is only there for those who call from the same country.
fn digits(s: &str) -> String {
    s.replace("(0)", "").chars().filter(char::is_ascii_digit).collect()
}
/// Without what comes in front of it only sometimes.
fn core(s: &str) -> String {
    let d = digits(s);
    let short = d.trim_start_matches('0');
    if short.is_empty() || s.chars().any(char::is_alphabetic) {
        s.trim().to_lowercase()
    } else {
        short.into()
    }
}
fn end(number: &str) -> String {
    let c = core(number);
    let n = c.chars().count();
    c.chars().skip(n.saturating_sub(END)).collect()
}
/// Whether two numbers lead to the same phone: `06 39 98 00 01` and `+33639980001` do.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (core(a), core(b));
    let (short, long) = if a.len() < b.len() { (&a, &b) } else { (&b, &a) };
    a == b || short.len() >= END && short.bytes().all(|c| c.is_ascii_digit()) && long.bytes().all(|c| c.is_ascii_digit()) && long.ends_with(short.as_str())
}
/// A number the way it is written in France, if it is from there; others stay the way they are.
pub fn pretty(number: &str) -> String {
    let d = digits(number);
    let plain = number.chars().all(|c| c.is_ascii_digit() || " .-()+".contains(c));
    let pairs = |s: &str| s.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ");
    let abroad = d.strip_prefix("0033").or_else(|| d.strip_prefix("33").filter(|_| number.trim_start().starts_with('+')));
    match abroad {
        Some(rest) if plain && rest.len() == 9 => format!("+33 {} {}", &rest[..1], pairs(&rest[1..])),
        None if plain && d.len() == 10 && d.starts_with('0') && !number.trim_start().starts_with('+') => pairs(&d),
        _ => clean(number),
    }
}

/// The name and the numbers in a vCard. Phones still write version 2.1 of them.
fn entry(card: &str) -> Option<(String, Vec<String>)> {
    let (mut full, mut parts, mut numbers) = (String::new(), String::new(), vec![]);
    let mut lines = card.lines().peekable();
    while let Some(first) = lines.next() {
        let Some(colon) = first.find(':') else { continue };
        let head = first[..colon].to_ascii_uppercase();
        let mut labels = head.split(';');
        let name = labels.next().unwrap_or("").rsplit('.').next().unwrap_or("");
        let quoted = labels.any(|l| l.contains("QUOTED-PRINTABLE"));
        let mut value = first[colon + 1..].to_string();
        // It goes on in the next line, in one of two ways.
        loop {
            if quoted && value.ends_with('=') {
                value.pop();
                let Some(l) = lines.next() else { break };
                value.push_str(l);
            } else if let Some(l) = lines.next_if(|l| l.starts_with([' ', '\t'])) {
                value.push_str(&l[1..]);
            } else {
                break;
            }
        }
        if !matches!(name, "FN" | "N" | "TEL") {
            continue;
        }
        let value = if quoted { String::from_utf8_lossy(&unpack(value.as_bytes(), "quoted-printable")).into_owned() } else { value };
        match name {
            "FN" if full.is_empty() => full = clean(&plain(&value)),
            // Family name, given name, others in between.
            "N" if parts.is_empty() => {
                let p: Vec<String> = fields(&value).iter().map(|f| clean(&plain(f))).collect();
                let of = |i: usize| p.get(i).map_or("", String::as_str);
                parts = clean(&format!("{} {} {}", of(1), of(2), of(0)));
            }
            "TEL" if numbers.len() < 20 => {
                let n = clean(&plain(&value));
                let n = n.strip_prefix("tel:").unwrap_or(&n);
                if !digits(n).is_empty() {
                    numbers.push(n.into());
                }
            }
            _ => {}
        }
    }
    let name: String = if full.is_empty() { parts } else { full }.chars().take(80).collect();
    (!name.is_empty() && !numbers.is_empty()).then_some((name, numbers))
}
/// The parts between semicolons, except for those that belong to the text.
fn fields(s: &str) -> Vec<String> {
    let (mut out, mut free) = (vec![String::new()], true);
    for c in s.chars() {
        if c == ';' && free {
            out.push(String::new());
        } else if let Some(l) = out.last_mut() {
            l.push(c);
        }
        free = c != '\\' || !free;
    }
    out
}
fn plain(s: &str) -> String {
    let (mut out, mut it) = (String::new(), s.chars());
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('n' | 'N') => out.push(' '),
                Some(c) => out.push(c),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(id: i64, thread: i64, who: &str, words: &str, at: i64, way: Way) -> Text {
        Text { id, thread, who: who.split(',').map(Into::into).collect(), words: words.into(), at, way, seen: true, ..Default::default() }
    }

    #[test]
    fn messages_the_way_a_phone_tells_them() {
        let t = Text::read(&json!({
            "event": 1, "body": "Lunch?\nAt one ", "addresses": [{ "address": "+33639980001" }], "date": "1798440000123", "type": "1",
            "thread_id": 4, "read": 0, "_id": 77, "sub_id": 2, "attachments": [{ "part_id": 3, "mime_type": "IMAGE/jpeg", "encoded_thumbnail": "/9j/", "unique_identifier": "a.jpg" }]
        }))
        .unwrap();
        assert_eq!((t.id, t.thread, t.at, t.way, t.seen, t.card), (77, 4, 1_798_440_000_123, Way::In, false, Some(2)));
        assert_eq!((t.who, t.words.as_str(), t.files), (vec!["+33639980001".to_string()], "Lunch?\nAt one", vec![Attached { kind: "image/jpeg".into(), small: vec![0xff, 0xd8, 0xff] }]));
        let with = |name: &str, v: Value| {
            let mut m = json!({ "body": "a", "date": 5, "type": 2, "thread_id": 4, "read": true, "sub_id": -1 });
            m[name] = v;
            Text::read(&m)
        };
        assert_eq!(with("type", json!(5)).map(|t| (t.way, t.seen, t.card)), Some((Way::Failed, true, None)));
        assert_eq!(with("type", json!("6")).unwrap().way, Way::Waiting);
        // A draft, one without a time, and one from nowhere.
        assert_eq!((with("type", json!(3)), with("date", json!(null)), with("thread_id", json!("x"))), (None, None, None));
    }
    #[test]
    fn conversations() {
        let mut c = Threads::default();
        assert_eq!(c.add(vec![text(1, 7, "0639980001", "a", 10, Way::In), text(2, 9, "0639980002", "b", 30, Way::Sent)]), [7, 9]);
        assert_eq!(c.0.iter().map(|t| t.id).collect::<Vec<_>>(), [9, 7]);
        // What came before, twice, and in any order.
        assert_eq!(c.add(vec![text(5, 7, "0639980001", "c", 5, Way::In), text(1, 7, "0639980001", "a", 10, Way::In), text(4, 7, "0639980001", "d", 4, Way::Sent)]), [7]);
        assert_eq!(c.get(7).unwrap().texts.iter().map(|t| t.words.as_str()).collect::<String>(), "dca");
        assert_eq!(c.add(vec![text(1, 7, "0639980001", "a", 10, Way::In)]), [] as [i64; 0]);
        // What is written here stands there at once, and only once when the phone has sent it.
        c.write(7, "e", 40);
        assert_eq!((c.0[0].id, c.get(7).unwrap().last().map(|t| (t.words.as_str(), t.way))), (7, Some(("e", Way::Waiting))));
        c.add(vec![text(8, 7, "0639980001", "e", 41, Way::Waiting)]);
        c.add(vec![text(8, 7, "0639980001", "e", 41, Way::Sent)]);
        assert_eq!(c.get(7).unwrap().texts.iter().map(|t| t.words.as_str()).collect::<String>(), "dcae");
        assert_eq!(c.get(7).unwrap().last().unwrap().way, Way::Sent);
        // Some apps give it another time once it has gone, and another one with a picture may have the same number.
        c.add(vec![text(8, 7, "0639980001", "e", 55, Way::Sent), text(8, 7, "0639980001", "f", 50, Way::In)]);
        assert_eq!(c.get(7).unwrap().texts.iter().map(|t| t.words.as_str()).collect::<String>(), "dcafe");
        assert_eq!(c.with(&["+33 6 39 98 00 01".into()]).map(|t| t.id), Some(7));
        assert_eq!(c.with(&["0639980001".into(), "0639980002".into()]), None);
    }
    #[test]
    fn a_conversation_begins_here() {
        let mut c = Threads::default();
        c.add(vec![text(1, 7, "0639980001", "a", 10, Way::In)]);
        assert_eq!(c.begin(vec!["+33639980001".into()]), 7);
        let (new, other) = (c.begin(vec!["0639980002".into()]), c.begin(vec!["0639980003".into()]));
        assert_eq!((new, other, c.begin(vec!["06 39 98 00 02".into()])), (-1, -2, -1));
        c.write(new, "b", 20);
        c.write(new, "c", 21);
        assert_eq!(c.settle(), []);
        // The phone has sent one of them, and tells its own number for the conversation.
        c.add(vec![text(2, 9, "+33639980002", "b", 22, Way::Sent)]);
        assert_eq!(c.settle(), [(-1, 9)]);
        assert!(c.get(new).is_none());
        let t = c.get(9).unwrap();
        assert_eq!(t.texts.iter().map(|t| (t.words.as_str(), t.way, t.thread)).collect::<Vec<_>>(), [("b", Way::Sent, 9), ("c", Way::Waiting, 9)]);
        c.add(vec![text(3, 9, "+33639980002", "c", 23, Way::Sent)]);
        assert_eq!(c.get(9).unwrap().texts.len(), 2);
        assert_eq!(c.0.iter().map(|t| t.id).collect::<Vec<_>>(), [9, 7, -2]);
    }
    #[test]
    fn everybody_keeps_their_place() {
        let mut c = Threads::default();
        c.add(vec![text(1, 7, "1112223,4445556", "a", 10, Way::In), text(2, 7, "4445556,1112223", "b", 20, Way::In)]);
        assert_eq!(c.0[0].who, ["1112223", "4445556"]);
        assert_eq!(c.0[0].texts[1].who[0], "4445556");
    }
    #[test]
    fn numbers() {
        for (a, b, yes) in [
            ("06 39 98 00 01", "+33639980001", true),
            ("0033 6 39 98 00 01", "+33 (0)6.39.98.00.01", true),
            ("0033639980001", "0639980001", true),
            ("+1 (222) 333-4444", "222 333 4444", true),
            ("0639980001", "0639980002", false),
            ("36180", "36180", true),
            ("36180", "0639936180", false),
            ("Ameli", "ameli", true),
            ("Ameli", "Orange", false),
            ("", "0639980001", false),
            ("INFO24", "24", false),
        ] {
            assert_eq!(same(a, b), yes, "{a} {b}");
            assert_eq!(same(b, a), yes, "{b} {a}");
        }
        for (from, to) in [
            ("+33639980001", "+33 6 39 98 00 01"),
            ("0639980001", "06 39 98 00 01"),
            ("06.39.98.00.01", "06 39 98 00 01"),
            ("36180", "36180"),
            ("+12223334444", "+12223334444"),
            ("Ameli", "Ameli"),
            ("0033639980001", "+33 6 39 98 00 01"),
        ] {
            assert_eq!(pretty(from), to);
        }
    }
    #[test]
    fn names_behind_numbers() {
        let mut p = People::default();
        p.add("BEGIN:VCARD\r\nVERSION:2.1\r\nN:Martin;Bob;;;\r\nFN:Bob Martin\r\nTEL;CELL:06 39 98 00 01\r\nTEL;WORK;PREF:+33 1 99 00 00 07\r\nPHOTO;ENCODING=BASE64;JPEG:/9j/4AAQ\r\n SkZJRg==\r\nEND:VCARD\r\n");
        p.add("BEGIN:VCARD\nVERSION:2.1\nFN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:=C3=89lo=C3=AFse =\n=C5=92uvrard\nTEL;CELL:0639980002\nEND:VCARD");
        p.add("BEGIN:VCARD\nVERSION:3.0\nN:de la\n  Tour\\; fils;Ada;Marie;;\nitem1.TEL;TYPE=CELL:tel:+33-6-39-98-00-03\nEND:VCARD");
        // Without a number, or without a name.
        p.add("BEGIN:VCARD\nFN:Nobody\nEND:VCARD");
        p.add("BEGIN:VCARD\nTEL:0639980009\nEND:VCARD");
        assert_eq!(p.list.len(), 3);
        assert_eq!(p.name("+33639980001"), Some("Bob Martin"));
        assert_eq!(p.name("0199000007"), Some("Bob Martin"));
        assert_eq!(p.name("+33639980002"), Some("Éloïse Œuvrard"));
        assert_eq!(p.name("0639980003"), Some("Ada Marie de la Tour; fils"));
        assert_eq!(p.name("0639980009"), None);
        assert_eq!(p.call_all(&["0639980001".into(), "0639980009".into()]), "Bob Martin, 06 39 98 00 09");
    }
    #[test]
    fn somebody_to_write_to() {
        let mut all = Threads::default();
        let from = |thread: i64, who: &[&str], words: &str, at: i64| Text { id: at, thread, who: who.iter().map(|w| w.to_string()).collect(), words: words.into(), at, ..Default::default() };
        all.add(vec![from(1, &["+33639980001"], "The boat leaves at nine", 30), from(2, &["Bank"], "Your card", 20), from(3, &["+33639980001", "0639980002"], "Who brings the tent?", 10)]);
        let mut people = People::default();
        for (name, number) in [("Zoé Martin", "06 39 98 00 01"), ("Zoé Martin", "01 99 00 00 01"), ("Ola", "+33 6 39 98 00 02")] {
            people.add(&format!("BEGIN:VCARD\nVERSION:3.0\nFN:{name}\nTEL:{number}\nEND:VCARD"));
        }
        let look = |what: &str| find(&all, &people, what);
        let (thread, number) = (Contact::Thread, |name: &str, n: &str| Contact::Number(name.into(), n.into()));
        assert_eq!(look(" "), [thread(1), thread(2), thread(3)]);
        // Her first number has a conversation, the other one not yet.
        assert_eq!(look("zoe"), [thread(1), thread(3), number("Zoé Martin", "01 99 00 00 01")]);
        assert_eq!(look("BOAT nine"), [thread(1)]);
        assert_eq!(look("ola"), [thread(3), number("Ola", "+33 6 39 98 00 02")]);
        assert_eq!(look("06 39 98 00 01"), [thread(1), thread(3)]);
        assert_eq!(look("0199"), [number("Zoé Martin", "01 99 00 00 01"), number("", "0199")]);
        assert_eq!(look("06 39 98 00 07"), [number("", "06 39 98 00 07")]);
        assert_eq!(look("36180"), [number("", "36180")]);
        assert_eq!(look("nobody"), []);
    }
}
