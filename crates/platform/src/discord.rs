//! The line to the program of Discord on this computer, and the key with which it lets us in. The key is in the vault of
//! Windows and is shown to nobody but Discord.
use crate::util::{digest, random, Bell};
use crate::vault::{self, Secret};
use crate::{web, Post};
use smooth_core::discord::{key, letters, with_code, with_old, Frames, Key, Next, No, Room, Session, Set, Voice, BACK, KEYS};
use smooth_core::search::encode;
use std::mem::discriminant;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

/// How often to look whether it has been started, in milliseconds.
const LOOK: u32 = 5000;
/// It wants to be called no more than twice a minute.
const AGAIN: Duration = Duration::from_secs(31);
/// It has this long to take in what it is told, in milliseconds.
const PATIENCE: u32 = 5000;
/// While a slider is pulled it is told how loud no more often than this, in milliseconds.
const PACE: u32 = 80;
/// Where the key is in the vault, and what the next one can be had with.
const PLACES: [&str; 2] = ["discord/key", "discord/next"];

/// How things stand.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Way {
    /// It is not running.
    #[default]
    Away,
    /// There is a line, and it will answer in a moment.
    Calls,
    /// It would have to ask the user whether we may, and nobody has told us to go ahead.
    Stranger,
    /// It is asking the user.
    Asks,
    /// It does what it is told.
    In,
    No(No),
    /// Nobody has asked it for anything. This window of it is read, and its buttons are pressed.
    Window(isize),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub way: Way,
    /// Who the user is there, by number and by name.
    pub me: String,
    pub name: String,
    pub voice: Voice,
    pub room: Option<Room>,
    /// Nothing of its window is to be seen, so this is how it was before that, and what was done from here.
    pub old: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Now(Box<Now>),
    /// Something the user wanted has not been done. What Discord says about that.
    Not(String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Let Discord ask the user whether we may.
    In,
    Set(Set),
    HangUp,
}

/// Keeps up with Discord until it is dropped.
pub struct Line {
    tx: Sender<Ask>,
    bell: Arc<Bell>,
    over: Arc<AtomicBool>,
}
/// The other end of it.
pub(crate) struct Other {
    pub asks: Receiver<Ask>,
    /// Rings when something is asked, and when it is over.
    pub bell: Arc<Bell>,
    pub over: Arc<AtomicBool>,
}
impl Line {
    pub(crate) fn new() -> Option<(Line, Other)> {
        let ((tx, asks), bell, over) = (channel(), Arc::new(Bell::new()?), Arc::<AtomicBool>::default());
        Some((Line { tx, bell: bell.clone(), over: over.clone() }, Other { asks, bell, over }))
    }
    pub fn ask(&self, a: Ask) {
        let _ = self.tx.send(a);
        self.bell.ring();
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        self.bell.ring();
    }
}
/// For the application with this number.
pub fn start(app: String, post: Post<Event>) -> Option<Line> {
    // Every Discord that runs takes the first of these which is free.
    let pipes = (0..10).map(|n| format!(r"\\.\pipe\discord-ipc-{n}")).collect();
    let (line, mut k) = keeper(app, pipes, PLACES, web::post, post)?;
    crate::util::always("discord", move || k.run());
    Some(line)
}
/// We are not to be let in any more. The next time Discord asks the user again.
pub fn forget(app: String) {
    let any = PLACES.iter().rev().find_map(|p| vault::find(p));
    PLACES.into_iter().for_each(vault::forget);
    if let Some(k) = any {
        crate::util::thread("discord-forget", move || {
            // If it cannot be told, the key is of no use to anybody after a week.
            let _ = web::post(BACK, &format!("client_id={app}&token={}", encode(k.get())));
        });
    }
}

/// Our end of the pipe. What comes out of it can be waited for together with other things.
struct Pipe {
    end: HANDLE,
    news: Bell,
    over: Box<OVERLAPPED>,
    buf: Box<[u8; 16384]>,
}
impl Pipe {
    fn open(name: &str) -> Option<Pipe> {
        let news = Bell::new()?;
        // Whoever is at the other end learns who we are, but cannot pass for us.
        let how = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
        let end = unsafe { CreateFileW(&HSTRING::from(name), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, how, None) }.ok()?;
        let mut p = Pipe { end, over: Box::new(OVERLAPPED { hEvent: news.handle(), ..Default::default() }), news, buf: Box::new([0; 16384]) };
        p.listen().is_ok().then_some(p)
    }
    fn listen(&mut self) -> Result<()> {
        later(unsafe { ReadFile(self.end, Some(&mut *self.buf), None, Some(&mut *self.over)) })
    }
    /// Its bell has rung: there is something, or nobody at the other end any more.
    fn hear(&mut self, to: &mut Frames) -> Result<()> {
        let mut n = 0;
        unsafe { GetOverlappedResult(self.end, &*self.over, &mut n, false) }?;
        to.add(&self.buf[..n as usize]);
        self.listen()
    }
    fn write(&self, b: &[u8]) -> Result<()> {
        let done = Bell::new().ok_or(E_OUTOFMEMORY)?;
        let mut over = OVERLAPPED { hEvent: done.handle(), ..Default::default() };
        let mut n = 0;
        unsafe {
            later(WriteFile(self.end, Some(b), None, Some(&mut over)))?;
            if !done.wait(PATIENCE) {
                let _ = CancelIoEx(self.end, Some(&over));
            }
            // Windows is through with the bytes only when this returns.
            GetOverlappedResult(self.end, &over, &mut n, true)
        }
    }
}
/// That it takes a while is not an error.
fn later(r: Result<()>) -> Result<()> {
    r.or_else(|e| if e.code() == ERROR_IO_PENDING.to_hresult() { Ok(()) } else { Err(e) })
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            // Windows writes into the buffer until it has been told to stop, and has done so.
            let mut n = 0;
            if CancelIoEx(self.end, Some(&*self.over)).is_ok() {
                let _ = GetOverlappedResult(self.end, &*self.over, &mut n, true);
            }
            let _ = CloseHandle(self.end);
        }
    }
}

/// Hands in a form at an address.
type Web = fn(&str, &str) -> Result<(u32, String)>;
struct Keeper {
    app: String,
    pipes: Vec<String>,
    places: [&'static str; 2],
    web: Web,
    asks: Receiver<Ask>,
    post: Post<Event>,
    bell: Arc<Bell>,
    over: Arc<AtomicBool>,
    way: Way,
    told: Option<Now>,
    /// The user has said that Discord may ask.
    wants: bool,
    /// What the question was made of.
    secret: String,
    /// How many keys have turned out to be of no use since the line is up.
    stale: u32,
}
fn keeper(app: String, pipes: Vec<String>, places: [&'static str; 2], web: Web, post: Post<Event>) -> Option<(Line, Keeper)> {
    let (line, Other { asks, bell, over }) = Line::new()?;
    Some((line, Keeper { app, pipes, places, web, asks, post, bell, over, way: Way::Away, told: None, wants: false, secret: String::new(), stale: 0 }))
}
impl Keeper {
    fn over(&self) -> bool {
        self.over.load(SeqCst)
    }
    fn tell(&mut self, s: Option<&Session>) {
        let mut now = Now { way: self.way.clone(), ..Default::default() };
        if let Some(s) = s.filter(|_| self.way == Way::In) {
            now = Now { me: s.me.clone(), name: s.name.clone(), voice: s.voice.clone(), room: s.room.clone(), ..now };
        }
        if !self.over() && self.told.as_ref() != Some(&now) {
            self.told = Some(now.clone());
            (self.post)(Event::Now(Box::new(now)));
        }
    }
    fn run(&mut self) {
        while !self.over() {
            let Some(mut line) = self.pipes.iter().find_map(|n| Pipe::open(n)) else {
                self.way = Way::Away;
                self.tell(None);
                self.rest(Some(Instant::now() + Duration::from_millis(LOOK as u64)));
                continue;
            };
            let began = Instant::now();
            self.way = Way::Calls;
            self.tell(None);
            let _ = self.talk(&mut line);
            drop(line);
            // Why it does not want us stays there to be read.
            if !matches!(self.way, Way::No(_)) {
                self.way = Way::Away;
            }
            self.tell(None);
            // With another number there will be another one of us, so there is nothing to wait for.
            let until = (self.way != Way::No(No::App)).then_some(began + AGAIN);
            self.rest(until);
        }
    }
    /// Waits until then, or until the user wants to be asked.
    fn rest(&mut self, until: Option<Instant>) {
        while !self.over() {
            let left = until.map_or(INFINITE, |u| u.saturating_duration_since(Instant::now()).as_millis() as u32);
            if left == 0 || !self.bell.wait(left) {
                return;
            }
            if self.asks.try_iter().any(|a| a == Ask::In) {
                self.wants = true;
                return;
            }
        }
    }
    fn talk(&mut self, line: &mut Pipe) -> Result<()> {
        let (mut s, hello) = Session::new(&self.app);
        let mut frames = Frames::default();
        // What a slider has been pulled to since we last said so.
        let (mut levels, mut said) = (vec![], Instant::now());
        self.stale = 0;
        line.write(&hello)?;
        while !self.over() {
            let patience = if levels.is_empty() { INFINITE } else { PACE.saturating_sub(said.elapsed().as_millis() as u32) };
            if unsafe { WaitForMultipleObjects(&[line.news.handle(), self.bell.handle()], false, patience) } == WAIT_OBJECT_0 {
                line.hear(&mut frames)?;
                while let Some((op, body)) = frames.cut().map_err(|_| Error::from(ERROR_INVALID_DATA))? {
                    for n in s.hear(op, &body) {
                        self.on(n, &mut s, line)?;
                    }
                }
            }
            while let Ok(a) = self.asks.try_recv() {
                match a {
                    Ask::Set(w @ (Set::MicLevel(_) | Set::EarsLevel(_))) => {
                        levels.retain(|l| discriminant(l) != discriminant(&w));
                        levels.push(w);
                    }
                    a => self.does(&a, &mut s, line)?,
                }
            }
            if !levels.is_empty() && said.elapsed().as_millis() >= PACE as u128 {
                for w in levels.drain(..) {
                    self.does(&Ask::Set(w), &mut s, line)?;
                }
                said = Instant::now();
            }
            self.tell(Some(&s));
        }
        Ok(())
    }
    fn does(&mut self, a: &Ask, s: &mut Session, line: &Pipe) -> Result<()> {
        match (a, &self.way) {
            (Ask::In, Way::Stranger | Way::No(_)) => self.ask(false, s, line),
            (Ask::In, Way::Calls) => {
                self.wants = true;
                Ok(())
            }
            (Ask::Set(w), Way::In) => line.write(&s.set(w)),
            (Ask::HangUp, Way::In) if s.room.is_some() => line.write(&s.hang_up()),
            _ => Ok(()),
        }
    }
    fn on(&mut self, n: Next, s: &mut Session, line: &Pipe) -> Result<()> {
        match n {
            Next::Say(b) => return line.write(&b),
            Next::Greets => match vault::find(self.places[0]) {
                Some(k) => return line.write(&s.show(k.get())),
                None if self.wants => return self.ask(false, s, line),
                None => self.way = Way::Stranger,
            },
            Next::Code(code) => {
                let secret = std::mem::take(&mut self.secret);
                let mut r = self.fetch(&with_code(&self.app, &code, &secret, false))?;
                if r == Err(No::Address) {
                    r = self.fetch(&with_code(&self.app, &code, &secret, true))?;
                }
                return self.take(r, s, line);
            }
            Next::Stale => return self.renew(s, line),
            Next::In => (self.way, self.wants) = (Way::In, false),
            Next::No(why) => self.no(why),
            Next::Not(words) => (self.post)(Event::Not(words)),
        }
        Ok(())
    }
    /// Have the user asked. Quietly if the answer was yes before, and it is only the key that got too old.
    fn ask(&mut self, quietly: bool, s: &mut Session, line: &Pipe) -> Result<()> {
        self.secret = letters(&random().ok_or(E_FAIL)?);
        let challenge = letters(&digest(self.secret.as_bytes()).ok_or(E_FAIL)?);
        self.way = if quietly { Way::Calls } else { Way::Asks };
        line.write(&s.ask(&challenge, quietly))
    }
    fn renew(&mut self, s: &mut Session, line: &Pipe) -> Result<()> {
        self.stale += 1;
        match (self.stale, vault::find(self.places[1])) {
            (1, Some(next)) => match self.fetch(&with_old(&self.app, next.get()))? {
                // There is none to be had without a secret, or this one was lost on the way. The user may have agreed all
                // the same, and then Discord hands out a new one.
                Err(No::Private | No::Over) => self.ask(true, s, line),
                r => self.take(r, s, line),
            },
            (1 | 2, _) => self.ask(true, s, line),
            _ => {
                self.no(No::Else(String::new()));
                Ok(())
            }
        }
    }
    fn no(&mut self, why: No) {
        if why == No::Over {
            // The keys are good for nothing any more.
            self.places.into_iter().for_each(vault::forget);
        }
        self.way = Way::No(why);
    }
    /// A key, or why there is none.
    fn take(&mut self, r: std::result::Result<Key, No>, s: &mut Session, line: &Pipe) -> Result<()> {
        match r {
            // It took so long that nobody wants it any more.
            _ if self.over() => Ok(()),
            Ok(k) => {
                let _ = vault::keep(self.places[0], &self.app, &Secret::new(k.key.clone()));
                match k.next {
                    Some(n) => drop(vault::keep(self.places[1], &self.app, &Secret::new(n))),
                    None => vault::forget(self.places[1]),
                }
                line.write(&s.show(&k.key))
            }
            Err(why) => {
                self.no(why);
                Ok(())
            }
        }
    }
    /// An error means that there is no way to the server.
    fn fetch(&mut self, form: &str) -> Result<std::result::Result<Key, No>> {
        match (self.web)(KEYS, form) {
            Ok((_, answer)) => Ok(key(&answer)),
            Err(e) => {
                self.way = Way::No(No::Else(e.message()));
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::RecvTimeoutError;
    use std::sync::Mutex;
    use windows::Win32::System::Pipes::*;

    /// Stands in for Discord, at a pipe of its own.
    struct Fake(HANDLE);
    impl Fake {
        fn new(name: &str) -> Fake {
            Fake(unsafe { CreateNamedPipeW(&HSTRING::from(name), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT, 1, 65536, 65536, 0, None) })
        }
        /// Waits until somebody has come.
        fn opens(&self) {
            let r = unsafe { ConnectNamedPipe(self.0, None) };
            assert!(r.is_ok() || r.unwrap_err().code() == ERROR_PIPE_CONNECTED.to_hresult());
        }
        fn hears(&self) -> String {
            let read = |n: usize| {
                let (mut b, mut at) = (vec![0; n], 0);
                while at < n {
                    let mut m = 0;
                    unsafe { ReadFile(self.0, Some(&mut b[at..]), Some(&mut m), None) }.unwrap();
                    at += m as usize;
                }
                b
            };
            let head = read(8);
            String::from_utf8(read(u32::from_le_bytes(head[4..].try_into().unwrap()) as usize)).unwrap()
        }
        fn says(&self, text: &str) {
            let b = [&1u32.to_le_bytes()[..], &(text.len() as u32).to_le_bytes(), text.as_bytes()].concat();
            // In two pieces.
            for b in [&b[..5], &b[5..]] {
                unsafe { WriteFile(self.0, Some(b), None, None) }.unwrap();
            }
        }
        /// Answers questions of this kind with that, and leaves out all others.
        fn answers(&self, cmd: &str, data: &str) -> String {
            loop {
                let q = self.hears();
                if q.contains(&format!("\"cmd\":\"{cmd}\"")) {
                    self.says(&format!("{{\"cmd\":\"{cmd}\",{data}}}"));
                    return q;
                }
            }
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            unsafe {
                let _ = DisconnectNamedPipe(self.0);
                let _ = CloseHandle(self.0);
            }
        }
    }
    const READY: &str = r#"{"cmd":"DISPATCH","evt":"READY","data":{"v":1,"user":{"id":"1"}}}"#;
    const NAME: &str = r#""data":{"user":{"id":"1","username":"ada"}}"#;

    /// A keeper with places of its own, and what it tells.
    fn begin(name: &str, places: [&'static str; 2], web: Web) -> (Line, impl Fn() -> Event) {
        places.into_iter().for_each(vault::forget);
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let post: Post<Event> = Arc::new(move |e| drop(tx.lock().unwrap().send(e)));
        let (line, mut k) = keeper("99".into(), vec![format!("{name}-nobody"), name.into()], places, web, post).unwrap();
        std::thread::spawn(move || k.run());
        (line, move || match rx.recv_timeout(Duration::from_secs(10)) {
            Err(RecvTimeoutError::Timeout) => panic!("it says nothing"),
            r => r.unwrap(),
        })
    }
    fn way(e: Event) -> Way {
        match e {
            Event::Now(n) => n.way,
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn it_is_let_in_and_leads_discord() {
        static FORMS: Mutex<Vec<String>> = Mutex::new(vec![]);
        let name = format!(r"\\.\pipe\sheer-test-{}", std::process::id());
        let places = ["test-discord/key", "test-discord/next"];
        let discord = Fake::new(&name);
        let (line, next) = begin(&name, places, |url, form| {
            assert_eq!(url, KEYS);
            FORMS.lock().unwrap().push(form.into());
            // It insists on the address.
            Ok(if form.contains("redirect_uri") {
                (200, r#"{"access_token":"k1","refresh_token":"n1"}"#.into())
            } else {
                (400, r#"{"error":"invalid_request","error_description":"redirect_uri"}"#.into())
            })
        });
        assert_eq!(way(next()), Way::Calls);
        discord.opens();
        assert_eq!(discord.hears(), r#"{"v":1,"client_id":"99"}"#);
        discord.says(READY);
        assert_eq!(way(next()), Way::Stranger);
        line.ask(Ask::HangUp);
        line.ask(Ask::In);
        assert_eq!(way(next()), Way::Asks);
        let q = discord.answers("AUTHORIZE", r#""data":{"code":"c1"}"#);
        let q = discord.answers("AUTHENTICATE", NAME) + &q;
        let forms = FORMS.lock().unwrap().clone();
        let secret = forms[0].rsplit('=').next().unwrap();
        assert!(forms.len() == 2 && secret.len() == 43 && forms[1].contains(secret), "{forms:?}");
        assert!(q.contains(r#""access_token":"k1""#) && q.contains(&letters(&digest(secret.as_bytes()).unwrap())), "{q}");
        assert_eq!(places.map(|p| vault::find(p).map(|k| k.get().to_string())), [Some("k1".to_string()), Some("n1".to_string())]);
        let Event::Now(n) = next() else { panic!() };
        assert_eq!((n.way, n.name.as_str()), (Way::In, "ada"));
        // Pulling a slider is one step for Discord, or a few.
        for v in [10.0, 20.0, 30.0] {
            line.ask(Ask::Set(Set::MicLevel(v)));
        }
        while !discord.answers("SET_VOICE_SETTINGS", r#""data":{"mute":false,"input":{"volume":30.0}}"#).contains("30.0") {}
        line.ask(Ask::Set(Set::Mute(true)));
        discord.answers("SET_VOICE_SETTINGS", r#""evt":"ERROR","data":{"code":4000,"message":"no"}"#);
        loop {
            match next() {
                Event::Not(w) => break assert_eq!(w, "no"),
                Event::Now(n) => assert_eq!((n.way, n.voice.mic.level), (Way::In, 30.0)),
            }
        }
        drop(discord);
        assert_eq!(way(next()), Way::Away);
        drop(line);
        places.into_iter().for_each(vault::forget);
    }
    #[test]
    fn old_keys_are_changed_into_new_ones() {
        let name = format!(r"\\.\pipe\sheer-test-old-{}", std::process::id());
        let places = ["test-discord-old/key", "test-discord-old/next"];
        let discord = Fake::new(&name);
        let (line, next) = begin(&name, places, |_, form| {
            Ok(match form {
                "grant_type=refresh_token&client_id=99&refresh_token=n1" => (200, r#"{"access_token":"k2","refresh_token":"n2"}"#.into()),
                _ if form.contains("code=c2") => (200, r#"{"access_token":"k3"}"#.into()),
                _ => (401, r#"{"error":"invalid_client"}"#.into()),
            })
        });
        vault::keep(places[0], "99", &Secret::new("k1".into())).unwrap();
        vault::keep(places[1], "99", &Secret::new("n1".into())).unwrap();
        assert_eq!(way(next()), Way::Calls);
        discord.opens();
        discord.hears();
        discord.says(READY);
        let old = r#""evt":"ERROR","data":{"code":4009,"message":"Invalid access token"}"#;
        assert!(discord.answers("AUTHENTICATE", old).contains("k1"));
        // The new one is not taken either, so the user would be asked again, but not if the answer was yes before.
        assert!(discord.answers("AUTHENTICATE", old).contains("k2"));
        assert!(discord.answers("AUTHORIZE", r#""data":{"code":"c2"}"#).contains(r#""prompt":"none""#));
        assert!(discord.answers("AUTHENTICATE", NAME).contains("k3"));
        assert_eq!(way(next()), Way::In);
        assert_eq!(places.map(|p| vault::find(p).map(|k| k.get().to_string())), [Some("k3".to_string()), None]);
        drop(line);
        places.into_iter().for_each(vault::forget);
    }
    #[test]
    fn what_was_agreed_to_can_be_gone() {
        let name = format!(r"\\.\pipe\sheer-test-gone-{}", std::process::id());
        let places = ["test-discord-gone/key", "test-discord-gone/next"];
        let discord = Fake::new(&name);
        let (line, next) = begin(&name, places, |_, _| Ok((400, r#"{"error":"invalid_grant"}"#.into())));
        places.into_iter().for_each(|p| vault::keep(p, "99", &Secret::new("1".into())).unwrap());
        assert_eq!(way(next()), Way::Calls);
        discord.opens();
        discord.hears();
        discord.says(READY);
        discord.answers("AUTHENTICATE", r#""evt":"ERROR","data":{"code":4009,"message":"Invalid access token"}"#);
        let no = r#""evt":"ERROR","data":{"code":5000,"message":"OAuth2 Error: access_denied"}"#;
        // Nobody is asked just because time has passed.
        assert!(discord.answers("AUTHORIZE", no).contains(r#""prompt":"none""#));
        assert_eq!(way(next()), Way::No(No::Over));
        assert!(places.iter().all(|p| vault::find(p).is_none()));
        line.ask(Ask::In);
        assert_eq!(way(next()), Way::Asks);
        assert!(!discord.answers("AUTHORIZE", no).contains("prompt"));
        assert_eq!(way(next()), Way::No(No::User));
    }
}
