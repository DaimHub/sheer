//! A look into mailboxes. Every one has a connection of its own that stays open and hears of new letters by itself.
//! A password comes out of the vault of Windows and goes to nobody but the server of its mailbox, and to that only
//! once it has shown a certificate Windows trusts.
use crate::util::Bell;
use crate::vault::{self, Secret};
use crate::Post;
use schannel::schannel_cred::{Direction, SchannelCred};
use schannel::tls_stream::{Builder, HandshakeError, TlsStream};
use smooth_core::imap::{numbers, quote, Answer, How, Reader, Value};
use smooth_core::mail::{folder, letter, parts, seen, Letter, Part, Place};
use smooth_core::mime::{text, to_base64, unpack};
use smooth_core::reading::{page, plain, Line};
use std::cell::Cell;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::windows::io::AsRawSocket;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::{MultiByteToWideChar, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
use windows::Win32::NetworkManagement::Dns::*;
use windows::Win32::Networking::WinSock::*;
use windows::Win32::System::Threading::WaitForMultipleObjects;

/// Encrypted from the first word on.
pub const PORT: u16 = 993;
/// So many of the latest letters are looked at.
const LETTERS: u32 = 50;
/// So much of the text of a letter is fetched at most.
const TEXT: usize = 192 << 10;
const LINES: usize = 1000;
/// How long to wait for a server that says nothing, and for one that may have been gone for hours.
const PATIENCE: Duration = Duration::from_secs(20);
const STILL_THERE: Duration = Duration::from_secs(8);
const CONNECT: Duration = Duration::from_secs(8);
/// After this time it is asked again to tell what is new: some hang up on those who are silent for longer.
const WATCH: Duration = Duration::from_secs(9 * 60);
/// How often to ask one that does not tell by itself, in milliseconds.
const ASK: u32 = 120_000;
/// How long to wait before each new attempt, in seconds.
const PAUSES: [u64; 7] = [2, 10, 30, 60, 120, 300, 600];
/// A connection that has lasted this long was a good one, and the next will be too.
const GOOD: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    /// The password is in the vault under it.
    pub address: String,
    pub host: String,
    pub port: u16,
    /// The names to sign in with, one after the other.
    pub users: Vec<String>,
}
/// What the password for an address is called in the vault.
pub fn key_name(address: &str) -> String {
    format!("mail/{}", address.trim().to_lowercase())
}

/// What is in the way.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// There is no way to the server, or not any more.
    Away(String),
    /// Whoever answers cannot show who it is.
    Stranger(String),
    /// It does not take the password. What it says about that.
    Refused(String),
    /// There is none in the vault.
    NoKey,
    /// It has not done what it was asked for.
    Not(String),
}
impl From<io::Error> for Trouble {
    fn from(e: io::Error) -> Trouble {
        let code = e.raw_os_error().unwrap_or(0) as u32;
        // Certificates have errors of their own, and some of those about encryption are about them.
        const THEIRS: [u32; 6] = [0x8009_0322, 0x8009_0325, 0x8009_0327, 0x8009_0328, 0x8009_2010, 0x8009_2013];
        if code >> 16 == 0x800b || THEIRS.contains(&code) {
            Trouble::Stranger(e.to_string())
        } else {
            Trouble::Away(e.to_string())
        }
    }
}

/// What of an inbox is on show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inbox {
    /// The latest first.
    pub letters: Vec<Letter>,
    /// Whether it has a folder for letters that are thrown away or put away.
    pub bin: bool,
    pub archive: bool,
}
/// A letter to be read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    pub lines: Vec<Line>,
    /// The files that came with it.
    pub files: Vec<Part>,
    /// It is longer than this.
    pub cut: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Whether there is a connection.
    Way(std::result::Result<(), Trouble>),
    Inbox(Inbox),
    /// These have come since the last time.
    New(Vec<Letter>),
    Text(u32, std::result::Result<Text, Trouble>),
    /// Something it was asked for has not been done.
    Not(String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Look again, also if there was no way before.
    Look,
    Read(u32),
    Seen(Vec<u32>, bool),
    Move(u32, Place),
}

/// Looks after a mailbox until it is dropped.
pub struct Watch {
    tx: Sender<Ask>,
    bell: Arc<Bell>,
    over: Arc<AtomicBool>,
}
impl Watch {
    pub fn ask(&self, a: Ask) {
        let _ = self.tx.send(a);
        self.bell.ring();
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        self.bell.ring();
    }
}
pub fn watch(account: Account, post: Post<Event>) -> Option<Watch> {
    let (tx, asks) = channel();
    let w = Watch { tx, bell: Arc::new(Bell::new()?), over: Default::default() };
    let mut k = Keeper { account, asks, post, bell: w.bell.clone(), over: w.over.clone(), todo: vec![], later: vec![], up: None, letters: vec![], valid: 0, last: None };
    crate::util::always("mail", move || k.run());
    Some(w)
}
/// Whether the server takes this password.
pub fn try_key(a: &Account, key: &Secret) -> std::result::Result<(), Trouble> {
    let mut s = call(a, Arc::new(Bell::new().ok_or(Trouble::Away(String::new()))?))?;
    s.sign_in(&a.users, key)?;
    s.ask("SELECT INBOX")?;
    s.leave();
    Ok(())
}

/// The names of the machines that take in the letters for a domain.
pub fn takers(domain: &str) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let mut first: *mut DNS_RECORDA = std::ptr::null_mut();
        if DnsQuery_W(&HSTRING::from(domain), DNS_TYPE_MX, DNS_QUERY_STANDARD, None, &mut first, None) == ERROR_SUCCESS {
            // SAFETY: asked by its wide name, it answers with wide ones.
            let mut r = first as *const DNS_RECORDW;
            while let Some(x) = r.as_ref() {
                if x.wType == DNS_TYPE_MX.0 {
                    out.extend(x.Data.MX.pNameExchange.to_string());
                }
                r = x.pNext;
            }
            DnsFree(Some(first as _), DnsFreeRecordList);
        }
    }
    out
}

/// Text of an alphabet Windows knows.
fn decode(page: u32, b: &[u8]) -> Option<String> {
    if b.is_empty() {
        return Some(String::new());
    }
    unsafe {
        let n = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, None);
        let mut w = vec![0u16; n.max(0) as usize];
        let n = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut w));
        (n > 0).then(|| String::from_utf16_lossy(&w[..n as usize]))
    }
}

/// How long the server is waited for, and whether somebody who rings is heard meanwhile.
struct Patience {
    until: Cell<Instant>,
    listens: Cell<bool>,
    bell: Arc<Bell>,
}
impl Patience {
    fn new(bell: Arc<Bell>) -> Rc<Patience> {
        Rc::new(Patience { until: Cell::new(Instant::now() + PATIENCE), listens: Cell::new(false), bell })
    }
    fn wait(&self, t: Duration) {
        self.until.set(Instant::now() + t);
    }
}

/// The line to the server.
struct Wire {
    line: TcpStream,
    news: Bell,
    patience: Rc<Patience>,
}
impl Wire {
    fn open(host: &str, port: u16, patience: Rc<Patience>) -> io::Result<Wire> {
        let mut last = ErrorKind::NotFound.into();
        for a in (host, port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&a, CONNECT) {
                Ok(line) => {
                    let news = Bell::new().ok_or(ErrorKind::OutOfMemory)?;
                    let s = SOCKET(line.as_raw_socket() as usize);
                    // A line that is dead without anybody saying so is found out within a few minutes.
                    let alive = tcp_keepalive { onoff: 1, keepalivetime: 120_000, keepaliveinterval: 5000 };
                    let mut n = 0;
                    unsafe {
                        WSAIoctl(s, SIO_KEEPALIVE_VALS, Some(&alive as *const _ as _), size_of_val(&alive) as u32, None, 0, &mut n, None, None);
                        if WSAEventSelect(s, Some(WSAEVENT(news.handle().0 as isize)), (FD_READ | FD_WRITE | FD_CLOSE) as i32) != 0 {
                            return Err(io::Error::last_os_error());
                        }
                    }
                    patience.wait(PATIENCE);
                    return Ok(Wire { line, news, patience });
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }
    fn wait(&self) -> io::Result<()> {
        let p = &self.patience;
        let left = p.until.get().saturating_duration_since(Instant::now()).as_millis() as u32;
        let all = [self.news.handle(), p.bell.handle()];
        match unsafe { WaitForMultipleObjects(&all[..1 + p.listens.get() as usize], false, left) } {
            WAIT_OBJECT_0 => Ok(()),
            WAIT_TIMEOUT => Err(ErrorKind::TimedOut.into()),
            WAIT_FAILED => Err(io::Error::last_os_error()),
            // Nothing is lost by this: whoever reads goes on where it was.
            _ => Err(ErrorKind::WouldBlock.into()),
        }
    }
}
impl Read for Wire {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        loop {
            match self.line.read(b) {
                Err(e) if e.kind() == ErrorKind::WouldBlock => self.wait()?,
                r => return r,
            }
        }
    }
}
impl Write for Wire {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        loop {
            match self.line.write(b) {
                Err(e) if e.kind() == ErrorKind::WouldBlock => self.wait()?,
                r => return r,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A piece of what the server is told.
enum Say<'a> {
    As(&'a str),
    /// A name or a password, which may have any signs in it.
    Any(&'a str),
}
use Say::{Any, As};

type Told<T> = std::result::Result<T, Trouble>;

/// A conversation with a server.
struct Session<S> {
    line: S,
    patience: Rc<Patience>,
    reader: Reader,
    count: u32,
    /// What it says it can do.
    can: Vec<String>,
    /// How many letters there are in the inbox, and whether that is news nobody has looked at yet.
    letters: u32,
    news: bool,
}
fn call(a: &Account, bell: Arc<Bell>) -> Told<Session<TlsStream<Wire>>> {
    let patience = Patience::new(bell);
    let wire = Wire::open(&a.host, a.port, patience.clone())?;
    let ways = SchannelCred::builder().acquire(Direction::Outbound)?;
    // The library has Windows check the certificate, and for this name.
    let tls = Builder::new().domain(&a.host).connect(ways, wire).map_err(|e| match e {
        HandshakeError::Failure(e) => Trouble::from(e),
        HandshakeError::Interrupted(_) => Trouble::Away(String::new()),
    })?;
    Session::new(tls, patience)
}
impl<S: Read + Write> Session<S> {
    fn new(line: S, patience: Rc<Patience>) -> Told<Session<S>> {
        let mut s = Session { line, patience, reader: Reader::default(), count: 0, can: vec![], letters: 0, news: false };
        // It speaks first.
        match s.hear()? {
            Answer::State { how: How::Ok, code, .. } => s.learn(&[code]),
            Answer::State { text, .. } => return Err(Trouble::Away(text)),
            _ => return Err(Trouble::Away(String::new())),
        }
        Ok(s)
    }
    /// The next thing it says.
    fn hear(&mut self) -> io::Result<Answer> {
        loop {
            if let Some(a) = self.reader.take().map_err(|_| ErrorKind::FileTooLarge)? {
                if let Answer::Data(v) = &a {
                    let now = match (v[0].number(), v.get(1)) {
                        (Some(n), Some(w)) if w.is("EXISTS") => n as u32,
                        (_, Some(w)) if w.is("EXPUNGE") => self.letters.saturating_sub(1),
                        _ => self.letters,
                    };
                    self.news |= now != self.letters;
                    self.letters = now;
                }
                return Ok(a);
            }
            let mut b = [0; 16384];
            let n = self.line.read(&mut b)?;
            if n == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            if !self.patience.listens.get() {
                self.patience.wait(PATIENCE);
            }
            self.reader.push(&b[..n]);
        }
    }
    fn say(&mut self, what: &[Say]) -> Told<String> {
        self.count += 1;
        let tag = format!("a{}", self.count);
        // There may be a password in it.
        let mut line = Secret::new(String::with_capacity(4096));
        line.push(&tag);
        for w in what {
            line.push(" ");
            match w {
                As(s) => line.push(s),
                Any(s) => match quote(s).map(Secret::new) {
                    Some(q) => line.push(q.get()),
                    // First how long it is, and the text itself when the server is ready for it.
                    None => {
                        line.push(&format!("{{{}}}\r\n", s.len()));
                        self.send(&line)?;
                        self.ready()?;
                        line = Secret::new(String::with_capacity(4096));
                        line.push(s);
                    }
                },
            }
        }
        line.push("\r\n");
        self.send(&line)?;
        Ok(tag)
    }
    fn send(&mut self, s: &Secret) -> Told<()> {
        self.patience.wait(PATIENCE);
        Ok(self.line.write_all(s.get().as_bytes())?)
    }
    /// Waits until the server wants to hear the rest.
    fn ready(&mut self) -> Told<()> {
        loop {
            match self.hear()? {
                Answer::GoOn => return Ok(()),
                Answer::State { tag, text, .. } if !tag.is_empty() => return Err(Trouble::Not(text)),
                _ => {}
            }
        }
    }
    /// Everything it says up to the end of this, and how that went.
    fn end(&mut self, tag: &str) -> Told<(Vec<Vec<Value>>, Told<()>)> {
        let mut out = vec![];
        loop {
            match self.hear()? {
                Answer::Data(v) => out.push(v),
                Answer::State { tag: t, how, code, text } if t == tag => {
                    let named = |names: &[&str]| code.first().is_some_and(|c| names.iter().any(|n| c.is(n)));
                    let r = match how {
                        How::Ok => Ok(()),
                        // It may be better later.
                        _ if named(&["UNAVAILABLE", "INUSE", "LIMIT", "SERVERBUG"]) => Err(Trouble::Away(text)),
                        _ => Err(Trouble::Not(text)),
                    };
                    out.push(code);
                    return Ok((out, r));
                }
                Answer::State { how: How::Bye, text, .. } => return Err(Trouble::Away(text)),
                Answer::State { code, .. } => out.push(code),
                Answer::GoOn => {}
            }
        }
    }
    /// What it says when it is told this. What stands in brackets is like the rest.
    fn tell(&mut self, what: &[Say]) -> Told<Vec<Vec<Value>>> {
        let tag = self.say(what)?;
        let (out, r) = self.end(&tag)?;
        r.map(|_| out)
    }
    fn ask(&mut self, what: &str) -> Told<Vec<Vec<Value>>> {
        self.tell(&[As(what)])
    }
    /// What it says about letters. If it cannot tell everything about all of them, it is still good for the others.
    fn fetch(&mut self, what: &str) -> Told<Vec<Value>> {
        let tag = self.say(&[As(what)])?;
        let (out, r) = self.end(&tag)?;
        if let Err(Trouble::Away(why)) = r {
            return Err(Trouble::Away(why));
        }
        Ok(out.into_iter().filter(|v| v.get(1).is_some_and(|w| w.is("FETCH"))).filter_map(|v| v.into_iter().nth(2)).collect())
    }
    fn learn(&mut self, said: &[Vec<Value>]) {
        if let Some(v) = said.iter().rev().find(|v| v.first().is_some_and(|w| w.is("CAPABILITY"))) {
            self.can = v[1..].iter().map(|w| w.text().to_uppercase()).collect();
        }
    }
    fn can(&self, what: &str) -> bool {
        self.can.iter().any(|c| c == what)
    }
    fn sign_in(&mut self, users: &[String], key: &Secret) -> Told<()> {
        if self.can.is_empty() {
            let said = self.ask("CAPABILITY")?;
            self.learn(&said);
        }
        let mut r = Err(Trouble::Refused(String::new()));
        for user in users {
            r = self.name(user, key);
            if !matches!(r, Err(Trouble::Refused(_))) {
                break;
            }
        }
        // Afterwards it may be able to do more, and it does not always say so by itself.
        let said = r?;
        self.can.clear();
        self.learn(&said);
        if self.can.is_empty() {
            let said = self.ask("CAPABILITY")?;
            self.learn(&said);
        }
        Ok(())
    }
    fn name(&mut self, user: &str, key: &Secret) -> Told<Vec<Vec<Value>>> {
        let said = if self.can("AUTH=PLAIN") {
            let both = Secret::new(format!("\0{user}\0{}", key.get()));
            let both = Secret::new(to_base64(both.get().as_bytes()));
            if self.can("SASL-IR") {
                self.tell(&[As("AUTHENTICATE PLAIN"), As(both.get())])
            } else {
                let tag = self.say(&[As("AUTHENTICATE PLAIN")])?;
                self.ready().and_then(|_| {
                    let mut line = Secret::new(String::with_capacity(both.get().len() + 2));
                    line.push(both.get());
                    line.push("\r\n");
                    self.send(&line)?;
                    let (out, r) = self.end(&tag)?;
                    r.map(|_| out)
                })
            }
        } else {
            self.tell(&[As("LOGIN"), Any(user), Any(key.get())])
        };
        said.map_err(|e| match e {
            Trouble::Not(why) => Trouble::Refused(why),
            e => e,
        })
    }
    /// Waits for news. `false`: somebody has rung.
    fn wait(&mut self) -> Told<bool> {
        // A server tells everything only once, and it may have done so along with something else.
        if self.news {
            return Ok(true);
        }
        if !self.can("IDLE") {
            return Ok(!self.patience.bell.wait(ASK));
        }
        let tag = self.say(&[As("IDLE")])?;
        if let Err(e) = self.ready() {
            // It has promised too much.
            self.can.retain(|c| c != "IDLE");
            return if matches!(e, Trouble::Not(_)) { Ok(true) } else { Err(e) };
        }
        self.patience.wait(WATCH);
        self.patience.listens.set(true);
        let r = loop {
            if self.news {
                break Ok(true);
            }
            match self.hear() {
                Ok(Answer::Data(_)) => break Ok(true),
                Ok(Answer::State { how: How::Bye, text, .. }) => break Err(Trouble::Away(text)),
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::TimedOut => break Ok(true),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break Ok(false),
                Err(e) => break Err(e.into()),
            }
        };
        self.patience.listens.set(false);
        let news = r?;
        self.send(&Secret::new("DONE\r\n".into()))?;
        self.patience.wait(STILL_THERE);
        self.end(&tag)?.1?;
        Ok(news)
    }
    /// Says goodbye, and does not wait for an answer.
    fn leave(&mut self) {
        let _ = self.say(&[As("LOGOUT")]);
    }
    /// The letter itself, as far as it is to be read.
    fn read(&mut self, uid: u32) -> Told<Text> {
        let gone = || Trouble::Not(String::new());
        let said = self.fetch(&format!("UID FETCH {uid} (UID BODYSTRUCTURE)"))?;
        let what = said.iter().map(|v| v.after("BODYSTRUCTURE")).find(|v| !v.list().is_empty()).ok_or_else(gone)?;
        let p = parts(what, &decode);
        let mut out = Text { files: p.files, ..Default::default() };
        let mut room = TEXT;
        for t in &p.text {
            if room == 0 {
                out.cut = true;
                break;
            }
            let said = self.fetch(&format!("UID FETCH {uid} (UID BODY.PEEK[{}]<0.{room}>)", t.number))?;
            let body = said.iter().flat_map(|v| v.list().windows(2)).find(|w| matches!(&w[0], Value::Word(n) if n.to_ascii_uppercase().starts_with("BODY[")));
            let raw = body.map_or(&[][..], |w| w[1].bytes());
            let cut = raw.len() >= room;
            room -= raw.len().min(room);
            let mut b = unpack(raw, &t.wrapping);
            if cut {
                out.cut = true;
                // Not in the middle of a word or of a tag.
                b.truncate(b.iter().rposition(|c| matches!(c, b'\n' | b'>')).map_or(b.len(), |i| i + 1));
            }
            let s = text(&b, &t.charset, &decode);
            let lines = if t.is_page() { page(&s) } else { plain(&s, t.flowed, t.no_space) };
            if !out.lines.is_empty() && !lines.is_empty() {
                out.lines.push(Line::default());
            }
            out.lines.extend(lines);
        }
        out.cut |= out.lines.len() > LINES;
        out.lines.truncate(LINES);
        Ok(out)
    }
    fn put(&mut self, uid: u32, to: &Value) -> Told<()> {
        let to = to.text();
        if self.can("MOVE") {
            self.tell(&[As(&format!("UID MOVE {uid}")), Any(&to)])?;
            return Ok(());
        }
        self.tell(&[As(&format!("UID COPY {uid}")), Any(&to)])?;
        self.ask(&format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)"))?;
        // Without a way to name it, all letters would go that somebody has marked. Then it stays, and is not shown.
        if self.can("UIDPLUS") {
            self.ask(&format!("UID EXPUNGE {uid}"))?;
        }
        Ok(())
    }
}

/// Keeps up with a mailbox, connection after connection.
struct Keeper {
    account: Account,
    asks: Receiver<Ask>,
    post: Post<Event>,
    bell: Arc<Bell>,
    over: Arc<AtomicBool>,
    todo: Vec<Ask>,
    /// What is done as soon as there is a connection again.
    later: Vec<Ask>,
    /// When this connection began to be of use.
    up: Option<Instant>,
    letters: Vec<Letter>,
    /// The numbers of letters hold for as long as this stays the same.
    valid: u64,
    /// The highest of them there was; none before the first look.
    last: Option<u32>,
}
impl Keeper {
    fn over(&self) -> bool {
        self.over.load(SeqCst)
    }
    fn tell(&self, e: Event) {
        if !self.over() {
            (self.post)(e);
        }
    }
    fn run(&mut self) {
        let mut turn = 0;
        while !self.over() {
            self.up = None;
            let Err(why) = self.session() else { return };
            // It may have been dead since the computer went to sleep, and nobody could tell. A new one will do, and goes
            // on with what this one has not got round to.
            if self.up.is_some_and(|t| t.elapsed() > GOOD) {
                turn = 0;
                continue;
            }
            self.give_up(&why);
            // Asking again and again with a password that is not taken could get the mailbox locked.
            let wait = !matches!(why, Trouble::Refused(_) | Trouble::NoKey);
            self.tell(Event::Way(Err(why.clone())));
            let until = wait.then(|| Instant::now() + Duration::from_secs(PAUSES[turn.min(PAUSES.len() - 1)]));
            if !self.rest(&why, until) {
                turn += 1;
            }
        }
    }
    /// Waits for the next attempt, or until somebody wants one, and returns whether somebody did. Without a time that
    /// has to be said in so many words.
    fn rest(&mut self, why: &Trouble, until: Option<Instant>) -> bool {
        loop {
            let left = until.map_or(u32::MAX, |u| u.saturating_duration_since(Instant::now()).as_millis() as u32);
            if left == 0 || !self.bell.wait(left) || self.over() {
                return false;
            }
            self.todo.extend(self.asks.try_iter());
            if self.todo.contains(&Ask::Look) || until.is_some() && !self.todo.is_empty() {
                return true;
            }
            self.give_up(why);
        }
    }
    /// Nobody waits for an answer any longer than this. What has been read or put away stays that way.
    fn give_up(&mut self, why: &Trouble) {
        for a in std::mem::take(&mut self.todo) {
            match a {
                Ask::Read(uid) => self.tell(Event::Text(uid, Err(why.clone()))),
                Ask::Look => {}
                a => self.later.push(a),
            }
        }
    }
    fn session(&mut self) -> Told<()> {
        let key = vault::find(&key_name(&self.account.address)).ok_or(Trouble::NoKey)?;
        let mut s = call(&self.account, self.bell.clone())?;
        s.sign_in(&self.account.users, &key)?;
        drop(key);
        let said = s.ask("SELECT INBOX")?;
        let valid = said.iter().find(|v| v.first().is_some_and(|w| w.is("UIDVALIDITY"))).and_then(|v| v.get(1)?.number()).unwrap_or(1);
        if valid != self.valid {
            (self.valid, self.last, self.letters) = (valid, None, vec![]);
            // It was about other letters.
            self.give_up(&Trouble::Not(String::new()));
            self.later.clear();
        }
        let folders: Vec<_> = s.ask("LIST \"\" \"*\"")?.into_iter().filter(|v| v.first().is_some_and(|w| w.is("LIST"))).collect();
        let places = [Place::Bin, Place::Archive].map(|p| folder(&folders, p));
        self.tell(Event::Way(Ok(())));
        self.up = Some(Instant::now());
        // First, or it would all show up once more that has been put away.
        self.todo.splice(0..0, std::mem::take(&mut self.later));
        self.work(&mut s, &places)?;
        self.look(&mut s, &places, true)?;
        while !self.over() {
            self.todo.extend(self.asks.try_iter());
            let idle = self.todo.is_empty();
            if self.work(&mut s, &places)? || idle && s.wait()? {
                self.look(&mut s, &places, false)?;
            }
        }
        s.leave();
        Ok(())
    }
    /// Does all there is to do. Returns whether something may be different now.
    fn work<S: Read + Write>(&mut self, s: &mut Session<S>, places: &[Option<Value>; 2]) -> Told<bool> {
        let mut look = false;
        while let Some(a) = self.todo.first().cloned() {
            // It is only done with once it has been done: the line may turn out to be dead.
            look |= self.on(s, places, a)?;
            self.todo.remove(0);
        }
        Ok(look)
    }
    /// Does what somebody wants. Returns whether something may be different now.
    fn on<S: Read + Write>(&mut self, s: &mut Session<S>, places: &[Option<Value>; 2], a: Ask) -> Told<bool> {
        let done = match a {
            Ask::Look => return Ok(true),
            Ask::Read(uid) => {
                let r = s.read(uid);
                if let Err(e @ (Trouble::Away(_) | Trouble::Stranger(_))) = r {
                    return Err(e);
                }
                self.tell(Event::Text(uid, r));
                return Ok(false);
            }
            Ask::Seen(all, _) if all.is_empty() => return Ok(false),
            Ask::Seen(all, yes) => s.ask(&format!("UID STORE {} {}FLAGS.SILENT (\\Seen)", numbers(&all), if yes { '+' } else { '-' })).map(drop),
            Ask::Move(uid, to) => match &places[(to == Place::Archive) as usize] {
                Some(f) => s.put(uid, f),
                None => return Ok(true),
            },
        };
        match done {
            Err(Trouble::Not(why)) => {
                self.tell(Event::Not(why));
                // It may already look as if it had been done, so all of it is told again.
                self.letters.clear();
            }
            r => r?,
        }
        Ok(true)
    }
    /// Finds out what is in the inbox now.
    fn look<S: Read + Write>(&mut self, s: &mut Session<S>, places: &[Option<Value>; 2], first: bool) -> Told<()> {
        s.ask("NOOP")?;
        s.news = false;
        let mut letters: Vec<Letter> = vec![];
        if s.letters > 0 {
            let from = s.letters.saturating_sub(LETTERS - 1).max(1);
            let there: Vec<(u32, bool)> = s
                .fetch(&format!("FETCH {from}:* (UID FLAGS)"))?
                .iter()
                .filter(|v| !v.after("FLAGS").list().iter().any(|f| f.is("\\Deleted")))
                .filter_map(|v| Some((v.after("UID").number()? as u32, seen(v))))
                .collect();
            let new: Vec<u32> = there.iter().map(|t| t.0).filter(|u| !self.letters.iter().any(|l| l.uid == *u)).collect();
            let mut come: Vec<Letter> = vec![];
            if !new.is_empty() {
                let said = s.fetch(&format!("UID FETCH {} (UID FLAGS INTERNALDATE ENVELOPE)", numbers(&new)))?;
                come.extend(said.iter().filter(|v| !v.after("ENVELOPE").list().is_empty()).filter_map(|v| letter(v, &decode)));
            }
            for (uid, seen) in there {
                letters.extend(self.letters.iter().chain(&come).find(|l| l.uid == uid).map(|l| Letter { seen, ..l.clone() }));
            }
        }
        letters.sort_by_key(|l| std::cmp::Reverse((l.at, l.uid)));
        let new: Vec<Letter> = letters.iter().filter(|l| self.last.is_some_and(|n| l.uid > n) && !l.seen).cloned().collect();
        self.last = letters.iter().map(|l| l.uid).chain(self.last).max().or(Some(0));
        if first || letters != self.letters {
            self.letters = letters;
            self.tell(Event::Inbox(Inbox { letters: self.letters.clone(), bin: places[0].is_some(), archive: places[1].is_some() }));
        }
        if !new.is_empty() {
            self.tell(Event::New(new));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    /// A server that knows what it will be told, and says what it has been told to say then.
    struct Script {
        plan: VecDeque<(&'static str, &'static str)>,
        heard: Vec<u8>,
        says: Vec<u8>,
    }
    impl Read for Script {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            if self.says.is_empty() {
                return Err(ErrorKind::TimedOut.into());
            }
            // In small pieces, as it comes from far away.
            let n = self.says.len().min(b.len()).min(50);
            b[..n].copy_from_slice(&self.says[..n]);
            self.says.drain(..n);
            Ok(n)
        }
    }
    impl Write for Script {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.heard.extend(b);
            while let Some(i) = self.heard.windows(2).position(|w| w == b"\r\n") {
                let line = String::from_utf8(self.heard.drain(..i + 2).collect()).unwrap();
                let (wanted, answer) = self.plan.pop_front().unwrap_or_else(|| panic!("nobody has thought of {line:?}"));
                assert_eq!(line.trim_end_matches("\r\n"), wanted);
                self.says.extend(answer.replace('\n', "\r\n").bytes());
            }
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    fn session(hello: &str, plan: &[(&'static str, &'static str)]) -> Session<Script> {
        let line = Script { plan: plan.iter().copied().collect(), heard: vec![], says: format!("{hello}\r\n").into() };
        Session::new(line, Patience::new(Arc::new(Bell::new().unwrap()))).unwrap()
    }
    fn over(s: &Session<Script>) {
        assert!(s.line.plan.is_empty() && s.line.says.is_empty(), "{:?} is still to come", s.line.plan);
    }
    fn users() -> Vec<String> {
        vec!["ada".into(), "ada@exemple.test".into()]
    }
    /// Everything a mailbox has told.
    type Told = Arc<Mutex<Vec<Event>>>;
    fn keeper() -> (Keeper, Told) {
        let told = Told::default();
        let t = told.clone();
        let k = Keeper {
            account: Account::default(),
            asks: channel().1,
            post: Arc::new(move |e| t.lock().unwrap().push(e)),
            bell: Arc::new(Bell::new().unwrap()),
            over: Default::default(),
            todo: vec![],
            later: vec![],
            up: None,
            letters: vec![],
            valid: 1,
            last: None,
        };
        (k, told)
    }
    fn uids(e: &Event) -> Vec<(u32, bool)> {
        match e {
            Event::Inbox(Inbox { letters: v, .. }) | Event::New(v) => v.iter().map(|l| (l.uid, l.seen)).collect(),
            _ => panic!("{e:?}"),
        }
    }

    #[test]
    fn signing_in_at_once() {
        let mut s =
            session("* OK [CAPABILITY IMAP4rev1 SASL-IR AUTH=PLAIN] hello", &[("a1 AUTHENTICATE PLAIN AGFkYQBjbMOp", "* CAPABILITY IMAP4rev1 IDLE\na1 OK [CAPABILITY IMAP4rev1 IDLE MOVE] in\n")]);
        s.sign_in(&users(), &Secret::new("clé".into())).unwrap();
        assert!(s.can("MOVE") && !s.can("SASL-IR"));
        over(&s);
    }
    #[test]
    fn signing_in_step_by_step() {
        let plan = [
            ("a1 CAPABILITY", "* CAPABILITY IMAP4rev1 AUTH=PLAIN\na1 OK\n"),
            ("a2 AUTHENTICATE PLAIN", "+ \n"),
            // The short name is not known there, the long one is.
            ("AGFkYQB4", "a2 NO [AUTHENTICATIONFAILED] who?\n"),
            ("a3 AUTHENTICATE PLAIN", "+ \n"),
            ("AGFkYUBleGVtcGxlLnRlc3QAeA==", "a3 OK in\n"),
            ("a4 CAPABILITY", "* CAPABILITY IMAP4rev1 IDLE\na4 OK\n"),
        ];
        let mut s = session("* OK hello", &plan);
        s.sign_in(&users(), &Secret::new("x".into())).unwrap();
        assert!(s.can("IDLE"));
        over(&s);
    }
    #[test]
    fn signing_in_the_old_way() {
        let mut s = session("* OK [CAPABILITY IMAP4rev1] hello", &[("a1 LOGIN \"ada\" \"a \\\"b\\\" \\\\\"", "a1 OK [CAPABILITY X] in\n")]);
        s.sign_in(&users(), &Secret::new("a \"b\" \\".into())).unwrap();
        over(&s);
        // A sign that cannot stand in a command is sent by itself.
        let mut s = session("* OK [CAPABILITY IMAP4rev1] hello", &[("a1 LOGIN \"ada\" {4}", "+ go on\n"), ("clé", "a1 OK [CAPABILITY X] in\n")]);
        s.sign_in(&users(), &Secret::new("clé".into())).unwrap();
        over(&s);
    }
    #[test]
    fn a_password_that_is_not_taken() {
        let hello = "* OK [CAPABILITY SASL-IR AUTH=PLAIN] hello";
        let mut s = session(hello, &[("a1 AUTHENTICATE PLAIN AGFkYQB4", "a1 NO [ALERT] Application-specific password required\n")]);
        assert_eq!(s.sign_in(&users()[..1], &Secret::new("x".into())), Err(Trouble::Refused("Application-specific password required".into())));
        // That is no reason to give up, and the other name need not be tried.
        let mut s = session(hello, &[("a1 AUTHENTICATE PLAIN AGFkYQB4", "a1 NO [UNAVAILABLE] later\n")]);
        assert_eq!(s.sign_in(&users(), &Secret::new("x".into())), Err(Trouble::Away("later".into())));
        let mut s = session(hello, &[("a1 AUTHENTICATE PLAIN AGFkYQB4", "* BYE too many of you\n")]);
        assert_eq!(s.sign_in(&users(), &Secret::new("x".into())), Err(Trouble::Away("too many of you".into())));
    }

    const FIRST: &str = "* 1 FETCH (UID 7 FLAGS (\\Seen))\n* 2 FETCH (FLAGS () UID 9)\n* 3 FETCH (UID 10 FLAGS (\\Deleted))\na2 OK\n";
    const LETTERS: &str = "* 1 FETCH (UID 7 INTERNALDATE \"25-Dec-2026 06:00:18 +0000\" FLAGS (\\Seen) ENVELOPE (NIL \"un\" NIL NIL NIL NIL NIL NIL NIL NIL))\n* 2 FETCH (UID 9 INTERNALDATE \"24-Dec-2026 06:00:18 +0000\" FLAGS () ENVELOPE (NIL \"deux\" NIL NIL NIL NIL NIL NIL NIL NIL))\na3 NO Some messages could not be FETCHed\n";
    #[test]
    fn what_is_in_the_inbox() {
        let plan = [
            ("a1 NOOP", "* 3 EXISTS\na1 OK\n"),
            ("a2 FETCH 1:* (UID FLAGS)", FIRST),
            ("a3 UID FETCH 7,9 (UID FLAGS INTERNALDATE ENVELOPE)", LETTERS),
            // One is read elsewhere, another one comes.
            ("a4 NOOP", "* 4 EXISTS\na4 OK\n"),
            ("a5 FETCH 1:* (UID FLAGS)", "* 1 FETCH (UID 7 FLAGS (\\Seen))\n* 2 FETCH (FLAGS (\\Seen) UID 9)\n* 4 FETCH (UID 12 FLAGS ())\na5 OK\n"),
            ("a6 UID FETCH 12 (UID FLAGS INTERNALDATE ENVELOPE)", "* 4 FETCH (UID 12 INTERNALDATE \"28-Dec-2026 06:00:18 +0000\" ENVELOPE (NIL \"trois\" NIL NIL NIL NIL NIL NIL NIL NIL))\na6 OK\n"),
            // Nothing has changed.
            ("a7 NOOP", "a7 OK\n"),
            ("a8 FETCH 1:* (UID FLAGS)", "* 1 FETCH (UID 7 FLAGS (\\Seen))\n* 2 FETCH (FLAGS (\\Seen) UID 9)\n* 4 FETCH (UID 12 FLAGS ())\na8 OK\n"),
            // All of it goes away.
            ("a9 NOOP", "* 4 EXPUNGE\n* 3 EXPUNGE\n* 2 EXPUNGE\n* 1 EXPUNGE\na9 OK\n"),
        ];
        let mut s = session("* OK hello", &plan);
        let (mut k, told) = keeper();
        let places = [Some(Value::Word("Bin".into())), None];
        k.look(&mut s, &places, true).unwrap();
        // By when they came, and nobody is told of those that were there before.
        let all = std::mem::take(&mut *told.lock().unwrap());
        assert_eq!(all.iter().map(uids).collect::<Vec<_>>(), [vec![(7, true), (9, false)]]);
        assert!(matches!(&all[0], Event::Inbox(i) if i.bin && !i.archive && i.letters[1].subject == "deux"));
        k.look(&mut s, &places, false).unwrap();
        let all = std::mem::take(&mut *told.lock().unwrap());
        assert_eq!(all.iter().map(uids).collect::<Vec<_>>(), [vec![(12, false), (7, true), (9, true)], vec![(12, false)]]);
        k.look(&mut s, &places, false).unwrap();
        assert!(told.lock().unwrap().is_empty());
        k.look(&mut s, &places, false).unwrap();
        assert_eq!(told.lock().unwrap().iter().map(uids).collect::<Vec<_>>(), [vec![]]);
        over(&s);
    }
    #[test]
    fn the_first_letter_of_all() {
        let line = "* 1 FETCH (UID 1 FLAGS () INTERNALDATE \"28-Dec-2026 06:00:18 +0000\" ENVELOPE (NIL \"un\" NIL NIL NIL NIL NIL NIL NIL NIL))\n";
        let plan = [
            ("a1 NOOP", "a1 OK\n"),
            ("a2 NOOP", "* 1 EXISTS\na2 OK\n"),
            ("a3 FETCH 1:* (UID FLAGS)", "* 1 FETCH (UID 1 FLAGS ())\na3 OK\n"),
            ("a4 UID FETCH 1 (UID FLAGS INTERNALDATE ENVELOPE)", Box::leak(format!("{line}a4 OK\n").into_boxed_str())),
        ];
        let mut s = session("* OK hello", &plan);
        let (mut k, told) = keeper();
        k.look(&mut s, &[None, None], true).unwrap();
        k.look(&mut s, &[None, None], false).unwrap();
        assert_eq!(told.lock().unwrap().iter().map(uids).collect::<Vec<_>>(), [vec![], vec![(1, false)], vec![(1, false)]]);
        over(&s);
    }
    #[test]
    fn letters_are_put_away() {
        let bin = Value::Text("[Gmail]/Corbeille".into());
        let mut s = session("* OK [CAPABILITY MOVE] hello", &[("a1 UID MOVE 7 \"[Gmail]/Corbeille\"", "a1 OK\n")]);
        s.put(7, &bin).unwrap();
        over(&s);
        let steps = [("a1 UID COPY 7 \"[Gmail]/Corbeille\"", "a1 OK\n"), ("a2 UID STORE 7 +FLAGS.SILENT (\\Deleted)", "a2 OK\n"), ("a3 UID EXPUNGE 7", "a3 OK\n")];
        let mut s = session("* OK [CAPABILITY UIDPLUS] hello", &steps);
        s.put(7, &bin).unwrap();
        over(&s);
        // Without a copy it is not taken away here, and what else has been marked never is.
        let mut s = session("* OK [CAPABILITY X] hello", &[("a1 UID COPY 7 \"[Gmail]/Corbeille\"", "a1 NO full\n")]);
        assert_eq!(s.put(7, &bin), Err(Trouble::Not("full".into())));
        let mut s = session("* OK [CAPABILITY X] hello", &steps[..2]);
        s.put(7, &bin).unwrap();
        over(&s);
    }
    #[test]
    fn what_has_to_wait_for_the_next_connection() {
        let places = [Some(Value::Word("Bin".into())), None];
        let plan = [("a1 UID STORE 7 +FLAGS.SILENT (\\Seen)", "a1 OK\n"), ("a2 UID MOVE 9 \"Bin\"", "")];
        let mut s = session("* OK [CAPABILITY MOVE] hello", &plan);
        let (mut k, told) = keeper();
        k.todo = vec![Ask::Seen(vec![7], true), Ask::Move(9, Place::Bin), Ask::Look, Ask::Read(9)];
        // Nothing comes back about the second, so it has not been done yet.
        let why = k.work(&mut s, &places).unwrap_err();
        assert!(matches!(why, Trouble::Away(_)));
        assert_eq!(k.todo.len(), 3);
        k.give_up(&why);
        assert_eq!((&k.todo, &k.later), (&vec![], &vec![Ask::Move(9, Place::Bin)]));
        assert_eq!(*told.lock().unwrap(), [Event::Text(9, Err(why))]);
        // Somebody wants something, and then nobody does.
        let (tx, asks) = channel();
        k.asks = asks;
        tx.send(Ask::Seen(vec![12], false)).unwrap();
        k.bell.ring();
        let soon = || Some(Instant::now() + Duration::from_millis(30));
        assert!(k.rest(&Trouble::NoKey, soon()));
        assert!(!k.rest(&Trouble::NoKey, soon()));
        assert_eq!(k.todo, [Ask::Seen(vec![12], false)]);
    }
    #[test]
    fn waiting_for_news() {
        let plan = [
            ("a1 IDLE", "+ idling\n* OK Still here\n* 5 EXISTS\n"),
            ("DONE", "* 1 RECENT\na1 OK\n"),
            // Nothing for a long time.
            ("a2 IDLE", "+ idling\n"),
            ("DONE", "a2 OK\n"),
            ("a3 IDLE", "+ idling\n* BYE going home\n"),
            ("a4 IDLE", "a4 BAD what?\n"),
        ];
        let mut s = session("* OK [CAPABILITY IDLE] hello", &plan);
        assert_eq!((s.wait(), s.letters), (Ok(true), 5));
        s.news = false;
        assert_eq!(s.wait(), Ok(true));
        assert_eq!(s.wait(), Err(Trouble::Away("going home".into())));
        assert_eq!((s.wait(), s.can("IDLE")), (Ok(true), false));
        over(&s);
    }
    #[test]
    fn news_is_heard_whenever_it_comes() {
        // The server says it at any point between two looks, and never again.
        const NEWS: &str = "* 2 EXISTS\n";
        let one = "* 1 FETCH (UID 1 FLAGS (\\Seen))\n";
        for at in 0..7 {
            let say = |i: usize, s: String| -> &'static str { Box::leak(if i == at { format!("{NEWS}{s}") } else { s }.into_boxed_str()) };
            let mut plan = vec![
                ("a1 NOOP", "* 1 EXISTS\na1 OK\n"),
                ("a2 FETCH 1:* (UID FLAGS)", say(0, format!("{one}a2 OK\n"))),
                ("a3 UID FETCH 1 (UID FLAGS INTERNALDATE ENVELOPE)", say(1, "* 1 FETCH (UID 1 ENVELOPE (NIL \"un\" NIL NIL NIL NIL NIL NIL NIL NIL))\na3 OK\n".into())),
                ("a4 UID STORE 1 +FLAGS.SILENT (\\Seen)", say(2, "a4 OK\n".into())),
            ];
            if at > 2 {
                // Before it begins to listen, while it does, and once somebody has rung.
                plan.push(("a5 IDLE", say(3, if at == 4 { format!("+ idling\n{NEWS}") } else { "+ idling\n".into() })));
                plan.push(("DONE", say(5, "a5 OK\n".into())));
            }
            if at == 6 {
                plan.push(("a6 IDLE", say(6, "+ idling\n".into())));
                plan.push(("DONE", "a6 OK\n"));
            }
            let mut s = session("* OK [CAPABILITY IDLE] hello", &plan);
            let (mut k, _) = keeper();
            k.look(&mut s, &[None, None], true).unwrap();
            k.todo = vec![Ask::Seen(vec![1], true)];
            k.work(&mut s, &[None, None]).unwrap();
            for _ in 0..3 {
                if s.news {
                    break;
                }
                assert_eq!(s.wait(), Ok(true), "{at}");
            }
            assert!(s.wait() == Ok(true) && s.news && s.letters == 2, "{at}");
            over(&s);
        }
    }
    #[test]
    fn a_letter_is_read() {
        let plan = [
            ("a1 UID FETCH 4 (UID BODYSTRUCTURE)", "* 1 FETCH (UID 4 BODYSTRUCTURE ((\"text\" \"plain\" (\"charset\" \"iso-8859-1\") NIL NIL \"quoted-printable\" 9 1)(\"application\" \"pdf\" (\"name\" \"a.pdf\") NIL NIL \"base64\" 780) \"mixed\"))\na1 OK\n"),
            ("a2 UID FETCH 4 (UID BODY.PEEK[1]<0.196608>)", "* 1 FETCH (UID 4 BODY[1]<0> {9}\n=C9t=E9 !)\na2 OK\n"),
            ("a3 UID FETCH 5 (UID BODYSTRUCTURE)", "a3 OK\n"),
        ];
        let mut s = session("* OK hello", &plan);
        let t = s.read(4).unwrap();
        assert_eq!((t.lines[0].text.as_str(), t.lines.len(), t.cut), ("Été !", 1, false));
        assert_eq!(t.files.iter().map(|f| (f.name.as_str(), f.number.as_str(), f.bytes())).collect::<Vec<_>>(), [("a.pdf", "2", 570)]);
        assert_eq!(s.read(5), Err(Trouble::Not(String::new())));
        over(&s);
    }
    #[test]
    fn whose_fault_it_is() {
        let of = |code: u32| Trouble::from(io::Error::from_raw_os_error(code as i32));
        for code in [0x800b_0109, 0x800b_010a, 0x800b_010f, 0x8009_0322] {
            assert!(matches!(of(code), Trouble::Stranger(_)), "{code:x}");
        }
        assert!(matches!(of(10061), Trouble::Away(_)) && matches!(Trouble::from(io::Error::from(ErrorKind::TimedOut)), Trouble::Away(_)));
    }
}
