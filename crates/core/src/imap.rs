//! The language of mail servers, IMAP (RFC 3501 and 9051), as far as a look into the inbox needs it: what a server says
//! is read into values here, answer by answer.

/// A value in an answer.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    #[default]
    Nil,
    /// A name, a number, a flag. `BODY[1.2]<0>` is one, too.
    Word(String),
    Text(Vec<u8>),
    List(Vec<Value>),
}
impl Value {
    pub fn list(&self) -> &[Value] {
        match self {
            Value::List(v) => v,
            _ => &[],
        }
    }
    /// One of a list; nothing if it has no so many.
    pub fn at(&self, i: usize) -> &Value {
        self.list().get(i).unwrap_or(&Value::Nil)
    }
    pub fn bytes(&self) -> &[u8] {
        match self {
            Value::Word(w) => w.as_bytes(),
            Value::Text(b) => b,
            _ => &[],
        }
    }
    /// The same as text, for names that have nothing but plain letters.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(self.bytes()).into_owned()
    }
    pub fn is(&self, word: &str) -> bool {
        self.bytes().eq_ignore_ascii_case(word.as_bytes())
    }
    pub fn number(&self) -> Option<u64> {
        std::str::from_utf8(self.bytes()).ok()?.parse().ok()
    }
    /// What follows this name in a list of names and values.
    pub fn after(&self, name: &str) -> &Value {
        let v = self.list();
        v.iter().step_by(2).position(|n| n.is(name)).and_then(|i| v.get(2 * i + 1)).unwrap_or(&Value::Nil)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Ok,
    No,
    /// It has not understood.
    Bad,
    /// It is about to hang up.
    Bye,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// It waits for the rest of what it is told.
    GoOn,
    /// `* 3 EXISTS`, `* LIST …`
    Data(Vec<Value>),
    /// How things are. With a name it is the end of what was asked under it.
    State { tag: String, how: How, code: Vec<Value>, text: String },
}

/// Nothing we ask for is as long as this.
const MOST: usize = 4 << 20;
/// Letters inside of letters are not looked at any deeper.
const DEEP: usize = 40;

/// A server says more than anyone wants to hear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooMuch;

/// Takes in what arrives, and hands it out again answer by answer.
#[derive(Default)]
pub struct Reader {
    b: Vec<u8>,
    /// Where the line begins that is being read, behind texts of a given length.
    line: usize,
    /// Up to here there is no end of it.
    seen: usize,
}
impl Reader {
    pub fn push(&mut self, b: &[u8]) {
        self.b.extend_from_slice(b);
    }
    /// The next answer; `None` until all of it is there.
    pub fn take(&mut self) -> Result<Option<Answer>, TooMuch> {
        loop {
            let Some(end) = self.end()? else { return if self.b.len() > MOST { Err(TooMuch) } else { Ok(None) } };
            let a = answer(&self.b[..end]);
            self.b.drain(..end + 2);
            (self.line, self.seen) = (0, 0);
            if a.is_some() {
                return Ok(a);
            }
        }
    }
    /// Where the answer ends that comes first.
    fn end(&mut self) -> Result<Option<usize>, TooMuch> {
        loop {
            let from = self.seen.max(self.line);
            let Some(i) = self.b.get(from..).and_then(|b| b.windows(2).position(|w| w == b"\r\n")) else {
                self.seen = self.b.len().saturating_sub(1).max(from);
                return Ok(None);
            };
            let i = from + i;
            // What it says in its own words may look like that by chance.
            match state(&self.b).is_none().then(|| length(&self.b[self.line..i])).flatten() {
                Some(n) if n > MOST => return Err(TooMuch),
                Some(n) => (self.line, self.seen) = (i + 2 + n, i + 2 + n),
                None => return Ok(Some(i)),
            }
        }
    }
}
/// The length that is announced at the end of a line, `{310}`.
fn length(line: &[u8]) -> Option<usize> {
    let n = line.strip_suffix(b"}")?;
    let from = n.iter().rposition(|c| *c == b'{')? + 1;
    let n = n[from..].strip_suffix(b"+").unwrap_or(&n[from..]);
    // Too many digits are too long, not no length.
    (!n.is_empty() && n.iter().all(u8::is_ascii_digit)).then(|| n.iter().fold(0usize, |a, c| a.saturating_mul(10).saturating_add((c - b'0') as usize)))
}
/// Whether an answer says how things are: its name, that, and the rest of it.
fn state(b: &[u8]) -> Option<(&[u8], How, &[u8])> {
    let gap = b.iter().take(40).position(|c| *c == b' ')?;
    let rest = &b[gap + 1..];
    let n = rest.iter().take(8).position(|c| matches!(c, b' ' | b'\r')).unwrap_or(rest.len().min(8));
    let how = match rest[..n].to_ascii_uppercase().as_slice() {
        b"OK" | b"PREAUTH" => How::Ok,
        b"NO" => How::No,
        b"BAD" => How::Bad,
        b"BYE" => How::Bye,
        _ => return None,
    };
    Some((&b[..gap], how, rest.get(n + 1..).unwrap_or(&[])))
}

fn answer(b: &[u8]) -> Option<Answer> {
    if b.first() == Some(&b'+') {
        return Some(Answer::GoOn);
    }
    if let Some((tag, how, rest)) = state(b) {
        let (code, text) = match rest.strip_prefix(b"[").and_then(|r| r.iter().position(|c| *c == b']').map(|i| r.split_at(i))) {
            Some((code, text)) => (Scan { b: code, i: 0 }.all(0), &text[1..]),
            None => (vec![], rest),
        };
        let tag = if tag == b"*" { String::new() } else { String::from_utf8_lossy(tag).into_owned() };
        return Some(Answer::State { tag, how, code, text: String::from_utf8_lossy(text).trim().into() });
    }
    let v = Scan { b: b.strip_prefix(b"* ")?, i: 0 }.all(0);
    (!v.is_empty()).then_some(Answer::Data(v))
}

struct Scan<'a> {
    b: &'a [u8],
    i: usize,
}
impl Scan<'_> {
    fn here(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    /// All values up to the end of the list. What cannot be read ends it, too.
    fn all(&mut self, deep: usize) -> Vec<Value> {
        let mut out = vec![];
        loop {
            while self.here().is_some_and(|c| c.is_ascii_whitespace()) {
                self.i += 1;
            }
            match self.here() {
                None => return out,
                Some(b')') => {
                    self.i += 1;
                    return out;
                }
                _ => {}
            }
            match self.one(deep) {
                Some(v) => out.push(v),
                None => {
                    self.i = self.b.len();
                    return out;
                }
            }
        }
    }
    fn one(&mut self, deep: usize) -> Option<Value> {
        match self.here()? {
            b'(' if deep < DEEP => {
                self.i += 1;
                Some(Value::List(self.all(deep + 1)))
            }
            b'(' => None,
            b'"' => {
                self.i += 1;
                let mut out = vec![];
                loop {
                    let c = self.here()?;
                    self.i += 1;
                    match c {
                        b'"' => return Some(Value::Text(out)),
                        b'\\' => {
                            out.push(self.here()?);
                            self.i += 1;
                        }
                        c => out.push(c),
                    }
                }
            }
            b'{' | b'~' => {
                let line = self.i + self.b[self.i..].windows(2).position(|w| w == b"\r\n")?;
                let from = line + 2;
                let to = from.checked_add(length(&self.b[self.i..line])?)?;
                self.i = to;
                self.b.get(from..to).map(|b| Value::Text(b.into()))
            }
            _ => {
                let from = self.i;
                while let Some(c) = self.here() {
                    match c {
                        b' ' | b'(' | b')' | b'\r' | b'\n' => break,
                        // What part of a letter it is may have spaces and lists of its own.
                        b'[' => self.i += self.b[self.i..].iter().position(|c| *c == b']')?,
                        _ => {}
                    }
                    self.i += 1;
                }
                let w = String::from_utf8_lossy(&self.b[from..self.i]);
                Some(if w.eq_ignore_ascii_case("nil") { Value::Nil } else { Value::Word(w.into_owned()) })
            }
        }
    }
}

/// Text as it can stand in a command. `None`: it has signs that have to be sent another way.
pub fn quote(s: &str) -> Option<String> {
    s.chars().all(|c| matches!(c, ' '..='~')).then(|| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
}
/// Numbers of letters, as a command names them.
pub fn numbers(all: &[u32]) -> String {
    all.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn word(s: &str) -> Value {
        Value::Word(s.into())
    }
    fn text(s: &str) -> Value {
        Value::Text(s.into())
    }
    fn read(b: &[u8]) -> Vec<Answer> {
        let mut r = Reader::default();
        r.push(b);
        std::iter::from_fn(|| r.take().unwrap()).collect()
    }
    fn state(tag: &str, how: How, code: Vec<Value>, text: &str) -> Answer {
        Answer::State { tag: tag.into(), how, code, text: text.into() }
    }

    #[test]
    fn how_things_are() {
        let said = b"* OK [CAPABILITY IMAP4rev1 AUTH=PLAIN] Serveur d'essai\r\n+ idling\r\na1 NO [AUTHENTICATIONFAILED] Authentication failed.\r\na2 BAD (what? {5}\r\n* BYE\r\n";
        let code = vec![word("CAPABILITY"), word("IMAP4rev1"), word("AUTH=PLAIN")];
        assert_eq!(
            read(said),
            [
                state("", How::Ok, code, "Serveur d'essai"),
                Answer::GoOn,
                state("a1", How::No, vec![word("AUTHENTICATIONFAILED")], "Authentication failed."),
                state("a2", How::Bad, vec![], "(what? {5}"),
                state("", How::Bye, vec![], ""),
            ]
        );
    }
    #[test]
    fn values() {
        let said = b"* 2 FETCH (UID 2 FLAGS (\\Seen \\Recent) ENVELOPE (\"a \\\"b\\\" \\\\\" (({23}\r\nExemple, Jos\xe9 (atelier) NIL \"jose\" \"exemple.test\")) NIL \"\"))\r\n* LIST (\\HasNoChildren \\Trash) \"/\" \"[Gmail]/Corbeille\"\r\n";
        let all = read(said);
        let Answer::Data(v) = &all[0] else { panic!("{all:?}") };
        assert_eq!((v[0].number(), v[1].is("fetch")), (Some(2), true));
        assert_eq!(v[2].after("uid").number(), Some(2));
        assert_eq!(v[2].after("FLAGS").list(), [word("\\Seen"), word("\\Recent")]);
        let e = v[2].after("envelope");
        assert_eq!(e.at(0), &text("a \"b\" \\"));
        assert_eq!(e.at(1).at(0).at(0).bytes(), b"Exemple, Jos\xe9 (atelier)");
        assert_eq!((e.at(2), e.at(3), e.at(9), v[2].after("rien")), (&Value::Nil, &text(""), &Value::Nil, &Value::Nil));
        assert_eq!(all[1], Answer::Data(vec![word("LIST"), Value::List(vec![word("\\HasNoChildren"), word("\\Trash")]), text("/"), text("[Gmail]/Corbeille")]));
    }
    #[test]
    fn parts_of_letters() {
        let all = read(b"* 4 FETCH (UID 4 BODY[1.1.MIME] {4}\r\na)\r\n BODY[HEADER.FIELDS (FROM TO)]<0> \"x\" BODY[1]<0> NIL)\r\na3 OK done\r\n");
        let Answer::Data(v) = &all[0] else { panic!("{all:?}") };
        assert_eq!(v[2].after("BODY[1.1.MIME]"), &text("a)\r\n"));
        assert_eq!(v[2].after("BODY[HEADER.FIELDS (FROM TO)]<0>"), &text("x"));
        assert_eq!(v[2].list().len(), 8);
        assert_eq!(all[1], state("a3", How::Ok, vec![], "done"));
    }
    #[test]
    fn it_arrives_in_pieces() {
        let said: &[u8] = b"* 1 FETCH (BODY[] {7}\r\nab\r\n{3} X \"y\")\r\n* 3 EXISTS\r\na1 OK fini\r\n";
        let whole = read(said);
        assert_eq!(whole.len(), 3);
        for n in 1..said.len() {
            let (mut r, mut all) = (Reader::default(), vec![]);
            for piece in said.chunks(n) {
                r.push(piece);
                while let Some(a) = r.take().unwrap() {
                    all.push(a);
                }
            }
            assert_eq!(all, whole, "{n}");
        }
    }
    #[test]
    fn nobody_listens_for_ever() {
        for said in ["* 1 FETCH (BODY[] {99999999}\r\n", "* 1 FETCH (BODY[] {99999999999999999999999}\r\n"] {
            let mut r = Reader::default();
            r.push(said.as_bytes());
            assert!(r.take().is_err());
        }
        let mut r = Reader::default();
        r.push(&vec![b'x'; MOST + 1]);
        assert!(r.take().is_err());
        // Neither does it go down for ever.
        let deep = format!("* {}\r\na OK\r\n", "(".repeat(100_000));
        assert_eq!(read(deep.as_bytes()).len(), 2);
    }
    #[test]
    fn what_we_say() {
        assert_eq!(quote(r#"a "b" \"#).as_deref(), Some(r#""a \"b\" \\""#));
        assert_eq!((quote("é"), quote("a\r\nb"), quote("\0")), (None, None, None));
        assert_eq!(numbers(&[3, 4, 11]), "3,4,11");
    }
}
