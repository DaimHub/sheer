//! Finds phones on the network and talks to the app KDE Connect on them.
//!
//! One thread decides, the `Hub`, and tells what happens through a closure. Others wait: one for those who announce
//! themselves, one for those who call, one on each line, and one for each file that is on its way.
pub mod cert;
pub mod files;
pub mod wire;

pub use cert::Me;
use files::{give, take, Teller};
pub use files::{Moving, State, Why};
pub use smooth_core::phone::{Ask, Device, Kind, Said};
use smooth_core::phone::{Load, Packet, Trust, PORTS, VERSION};
use std::collections::HashMap;
use std::io::{self, ErrorKind, Read};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use wire::{First, Lines, Wire, PATIENCE};

/// No introduction is longer than this.
const CARD: usize = 8192;
/// So long both sides have to compare the codes.
const DECIDE: Duration = Duration::from_secs(30);
/// Two clocks may differ by so many seconds.
const CLOCKS: i64 = 1800;
/// Phones often hang up only to call again, and nobody has to hear of that.
const BACK: Duration = Duration::from_secs(2);
/// So many strangers are let in at once, and so many may be at the door.
const MANY: usize = 16;
/// The picture of a notification is not larger than this.
const PICTURE: u64 = 2 << 20;

/// A phone that is trusted.
#[derive(Clone, Debug, PartialEq)]
pub struct Friend {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Only whoever has this one is let in under that name.
    pub cert: Vec<u8>,
    /// Where it was the last time.
    pub last: Option<Ipv4Addr>,
}
/// How far we are with somebody.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Pairing {
    #[default]
    None,
    /// We have asked, and this code should be on their screen.
    Asked(String),
    /// They have asked, and have this code on their screen.
    Asks(String),
    Done,
}
/// Somebody who is around, or who is trusted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Near {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub pairing: Pairing,
    pub here: bool,
    /// The app over there is too old for us.
    pub old: bool,
}
/// Why two devices do not trust each other after all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    Refused,
    /// Nobody has answered in time.
    Late,
    /// One of the clocks is wrong.
    Clocks,
    /// The connection is gone.
    Lost,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Everybody we know of, those we trust first.
    Near(Vec<Near>),
    /// These are trusted from now on, to be kept for the next time.
    Friends(Vec<Friend>),
    Failed(String, No),
    /// There is a line to this phone. It is asked for its notifications as well, but may not be ready to hear that yet.
    Here(Device),
    Said(String, Said),
    /// What belongs to a notification, by its name.
    Picture(String, Vec<u8>),
    Moving(Moving),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Call out into the network once more.
    Look,
    /// Whether those we do not know may come in, as long as the user is looking for a phone.
    Strangers(bool),
    /// Say hello to somebody at this address.
    Greet(SocketAddrV4),
    Pair(String),
    /// The codes are the same, or they are not.
    Answer(String, bool),
    Forget(String),
    Ask(String, Ask),
    Send(String, Vec<PathBuf>),
    /// No more of this file.
    Stop(u64),
    /// What this computer is called.
    Name(String),
    /// Where files go.
    Folder(PathBuf),
}

pub type Post = Arc<dyn Fn(Event) + Send + Sync>;
pub struct Setup {
    pub me: Me,
    pub name: String,
    pub friends: Vec<Friend>,
    pub folder: PathBuf,
    /// The addresses this computer has at the moment.
    pub addresses: Box<dyn Fn() -> Vec<Ipv4Addr> + Send>,
    /// Where everybody listens. Only the tests have another one.
    pub port: u16,
}
impl Setup {
    pub const PORT: u16 = *PORTS.start();
}

/// It all goes on as long as somebody holds on to this.
pub struct Phones(Sender<In>);
impl Phones {
    pub fn tell(&self, c: Cmd) {
        let _ = self.0.send(In::Cmd(c));
    }
}
impl Drop for Phones {
    fn drop(&mut self) {
        let _ = self.0.send(In::Over);
    }
}

/// What the thread that decides gets to hear.
enum In {
    Cmd(Cmd),
    Over,
    /// Somebody has announced themselves.
    Heard(Device, IpAddr),
    /// There is a line to them, with this number.
    Met(Device, Arc<Wire>, u64),
    /// They do not come to the door, but may come to ours.
    Missed(IpAddr),
    Line(u64, Vec<u8>),
    Gone(u64),
}
/// What all of the threads know.
struct Shared {
    me: Me,
    /// Where we can be called, and where everybody listens.
    door: Option<u16>,
    port: u16,
    book: Mutex<Book>,
    to: Sender<In>,
    over: AtomicBool,
    /// So many are at the door right now.
    busy: AtomicUsize,
    turns: AtomicU64,
}
struct Book {
    name: String,
    friends: Vec<Friend>,
    strangers: bool,
}
impl Shared {
    fn book(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn tell(&self, x: In) {
        let _ = self.to.send(x);
    }
    fn turn(&self) -> u64 {
        self.turns.fetch_add(1, Relaxed) + 1
    }
    fn this(&self) -> Device {
        Device::this(&self.me.id, &self.book().name)
    }
    /// Announces us to whoever is at this address.
    fn greet(&self, from: Ipv4Addr, to: SocketAddrV4) -> io::Result<()> {
        let mut d = self.this();
        d.port = Some(self.door.ok_or(ErrorKind::AddrInUse)?);
        let s = UdpSocket::bind((from, 0))?;
        s.set_broadcast(true)?;
        s.send_to(&d.card().line(now_ms()), to).map(drop)
    }
    /// The certificate they have to have, or an error if they are not welcome.
    fn whom(&self, id: &str) -> io::Result<Option<Vec<u8>>> {
        let b = self.book();
        match b.friends.iter().find(|f| f.id == id) {
            Some(f) => Ok(Some(f.cert.clone())),
            None if b.strangers => Ok(None),
            None => Err(ErrorKind::PermissionDenied.into()),
        }
    }
}
pub(crate) fn now_ms() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).spawn(f);
}

/// Begins to look for phones.
pub fn start(s: Setup, post: Post) -> Phones {
    let (to, rx) = channel();
    let door = PORTS.into_iter().find_map(|p| Some((TcpListener::bind((Ipv4Addr::UNSPECIFIED, p)).ok()?, p)));
    let sh = Arc::new(Shared {
        me: s.me,
        door: door.as_ref().map(|d| d.1),
        port: s.port,
        book: Mutex::new(Book { name: s.name, friends: s.friends, strangers: false }),
        to: to.clone(),
        over: AtomicBool::new(false),
        busy: AtomicUsize::new(0),
        turns: AtomicU64::new(0),
    });
    if let Some((door, _)) = door {
        let sh = sh.clone();
        thread("phone door", move || attend(&sh, &door));
    }
    // If another program has it to itself we are not told of anybody, but they are still told of us.
    if let Ok(ear) = ear(s.port) {
        let sh = sh.clone();
        thread("phone ear", move || listen(&sh, &ear));
    }
    let mut hub = Hub {
        sh,
        post,
        peers: vec![],
        old: vec![],
        tried: HashMap::new(),
        gone: HashMap::new(),
        stops: HashMap::new(),
        looked: Instant::now(),
        looks: 0,
        addresses: s.addresses,
        folder: s.folder,
        told: vec![],
    };
    // One thing that goes wrong is not the end of all lines.
    thread("phone", move || {
        while catch_unwind(AssertUnwindSafe(|| hub.run(&rx))).is_err() {
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    Phones(to)
}
fn ear(port: u16) -> io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // The original may run here as well.
    s.set_reuse_address(true)?;
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
    Ok(s.into())
}
/// Hears of everybody who announces themselves.
fn listen(sh: &Shared, ear: &UdpSocket) {
    let mut b = [0; CARD + 1];
    while !sh.over.load(Relaxed) {
        match ear.recv_from(&mut b) {
            Ok((n, from)) => {
                if let Some(d) = Packet::read(&b[..n]).and_then(|p| Device::read(&p)) {
                    sh.tell(In::Heard(d, from.ip()));
                }
            }
            // Windows tells here that something we sent has not arrived.
            Err(e) if matches!(e.kind(), ErrorKind::ConnectionReset | ErrorKind::Interrupted) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}
/// Opens to those who call.
fn attend(sh: &Arc<Shared>, door: &TcpListener) {
    for tcp in door.incoming() {
        if sh.over.load(Relaxed) {
            break;
        }
        let Ok(tcp) = tcp else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if let Some(c) = Caller::new(sh) {
            thread("phone line", move || {
                let met = answer(&c.0, tcp);
                talk(c, met);
            });
        }
    }
}
/// Somebody, the line to them, and what else has come on it already.
type Met = (Device, Wire, Lines);
/// Somebody calls: they say who they are, and we begin.
fn answer(sh: &Shared, tcp: TcpStream) -> io::Result<Met> {
    let line = first_line(&tcp)?;
    let d = Packet::read(&line).and_then(|p| Device::read(&p)).ok_or_else(|| wire::bad("not an introduction"))?;
    if d.version < VERSION {
        sh.tell(In::Heard(d, tcp.peer_addr()?.ip()));
        return Err(ErrorKind::Unsupported.into());
    }
    if d.to.as_ref().is_some_and(|(id, v)| *id != sh.me.id || *v != VERSION) {
        return Err(wire::bad("not for us"));
    }
    let whom = sh.whom(&d.id)?;
    let w = Wire::new(tcp, First::We, &sh.me, whom.as_deref())?;
    introduce(sh, d, w)
}
/// One byte after the other, as what comes behind the line is not for us to read.
fn first_line(mut tcp: &TcpStream) -> io::Result<Vec<u8>> {
    let end = Instant::now() + Duration::from_secs(3);
    let (mut line, mut b) = (vec![], [0]);
    while !line.ends_with(b"\n") {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() || line.len() >= CARD {
            return Err(ErrorKind::TimedOut.into());
        }
        tcp.set_read_timeout(Some(left))?;
        if tcp.read(&mut b)? == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        line.push(b[0]);
    }
    Ok(line)
}
/// We call somebody who has announced themselves: we say who we are, and they begin.
fn call(sh: &Shared, d: Device, at: SocketAddr) -> io::Result<Met> {
    let whom = sh.whom(&d.id)?;
    let tcp = TcpStream::connect_timeout(&at, Duration::from_secs(5)).inspect_err(|_| sh.tell(In::Missed(at.ip())))?;
    let mut me = sh.this();
    me.to = Some((d.id.clone(), VERSION));
    tcp.set_write_timeout(Some(PATIENCE))?;
    io::Write::write_all(&mut &tcp, &me.card().line(now_ms()))?;
    let w = Wire::new(tcp, First::They, &sh.me, whom.as_deref())?;
    introduce(sh, d, w)
}
/// So far anybody could have said that. Now both say it once more where nobody else can, and it has to be the same.
fn introduce(sh: &Shared, d: Device, w: Wire) -> io::Result<Met> {
    if cert::Card::read(&w.cert).is_none_or(|c| c.name != d.id) {
        return Err(wire::bad("somebody else"));
    }
    w.say(&sh.this().card().line(now_ms()))?;
    let (mut lines, end) = (Lines::default(), Instant::now() + PATIENCE);
    let line = loop {
        if let Some(l) = w.line(&mut lines)? {
            break l;
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() || !w.hear(&mut lines, Some(left))? {
            return Err(ErrorKind::UnexpectedEof.into());
        }
    };
    let again = Packet::read(&line).and_then(|p| Device::read(&p)).filter(|a| a.id == d.id && a.version == d.version);
    again.map(|a| (a, w, lines)).ok_or_else(|| wire::bad("somebody else"))
}
/// Passes on what is said on a line, until it is over.
fn talk(c: Caller, met: io::Result<Met>) {
    let sh = c.0.clone();
    drop(c);
    let Ok((d, w, mut lines)) = met else { return };
    let (w, turn) = (Arc::new(w), sh.turn());
    sh.tell(In::Met(d, w.clone(), turn));
    // Told whatever happens, or this one would be there for ever.
    let _over = Hangs(&sh, &w, turn);
    'on: loop {
        loop {
            match w.line(&mut lines) {
                Ok(Some(l)) => sh.tell(In::Line(turn, l)),
                Ok(None) => break,
                Err(_) => break 'on,
            }
        }
        if !w.hear(&mut lines, None).unwrap_or(false) {
            break;
        }
    }
}
struct Hangs<'a>(&'a Shared, &'a Wire, u64);
impl Drop for Hangs<'_> {
    fn drop(&mut self) {
        self.1.hang_up();
        self.0.tell(In::Gone(self.2));
    }
}
/// Counts as busy for as long as it is not known who that is.
struct Caller(Arc<Shared>);
impl Caller {
    /// Nothing when there are too many already.
    fn new(sh: &Arc<Shared>) -> Option<Caller> {
        let c = Caller(sh.clone());
        (sh.busy.fetch_add(1, Relaxed) < MANY).then_some(c)
    }
}
impl Drop for Caller {
    fn drop(&mut self) {
        self.0.busy.fetch_sub(1, Relaxed);
    }
}

/// Somebody there is a line to.
struct Peer {
    device: Device,
    wire: Arc<Wire>,
    turn: u64,
    since: Instant,
    bond: Bond,
}
#[derive(Clone, Copy, PartialEq)]
enum Bond {
    None,
    /// In this second of theirs or ours, and since then.
    Asked(i64, Instant),
    Asks(i64, Instant),
    Friend,
}
impl Bond {
    /// Until then they have to have decided.
    fn until(self) -> Option<Instant> {
        match self {
            Bond::Asked(_, at) | Bond::Asks(_, at) => Some(at + DECIDE),
            _ => None,
        }
    }
}
struct Hub {
    sh: Arc<Shared>,
    post: Post,
    peers: Vec<Peer>,
    /// Those whose app is too old, and when they were heard of.
    old: Vec<(Device, Instant)>,
    /// When we have called whom.
    tried: HashMap<String, Instant>,
    /// Friends whose line has just ended.
    gone: HashMap<String, Instant>,
    /// To stop the files that are on their way.
    stops: HashMap<u64, Arc<AtomicBool>>,
    /// The next call into the network counts from here.
    looked: Instant,
    /// How often in a row nobody has come.
    looks: usize,
    addresses: Box<dyn Fn() -> Vec<Ipv4Addr> + Send>,
    folder: PathBuf,
    told: Vec<Near>,
}
impl Hub {
    fn run(&mut self, rx: &Receiver<In>) {
        self.tell();
        if !self.sh.book().friends.is_empty() {
            self.look_anew();
        }
        loop {
            self.tick();
            let wait = self.next().map_or(Duration::from_secs(3600), |t| t.saturating_duration_since(Instant::now()));
            match rx.recv_timeout(wait) {
                Ok(In::Over) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(x) => self.hear(x),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        self.sh.over.store(true, Relaxed);
        self.peers.iter().for_each(|p| p.wire.hang_up());
        self.stops.values().for_each(|s| s.store(true, Relaxed));
        // Those who wait at the door and listen need a push to notice.
        if let Some(p) = self.sh.door {
            let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, p).into(), Duration::from_secs(1));
        }
        let _ = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|s| s.send_to(b"\n", (Ipv4Addr::LOCALHOST, self.sh.port)));
    }
    /// When to call out the next time, as long as somebody is missing.
    fn look_at(&self) -> Option<Instant> {
        let b = self.sh.book();
        // Those who are here answer such a call with a new line, so it is not made too often, and not while they decide.
        let pause = match (b.strangers, self.peers.is_empty()) {
            (true, _) if self.peers.iter().any(|p| p.bond.until().is_some()) => return None,
            (true, alone) => {
                if alone {
                    5
                } else {
                    20
                }
            }
            _ if b.friends.is_empty() || self.peers.iter().any(|p| p.bond == Bond::Friend) => return None,
            _ => [2, 5, 10, 30, 60].get(self.looks).copied().unwrap_or(120),
        };
        Some(self.looked + Duration::from_secs(pause))
    }
    fn next(&self) -> Option<Instant> {
        self.peers.iter().filter_map(|p| p.bond.until()).chain(self.gone.values().map(|t| *t + BACK)).chain(self.look_at()).min()
    }
    fn tick(&mut self) {
        let now = Instant::now();
        let late: Vec<_> = self.peers.iter().filter(|p| p.bond.until().is_some_and(|t| t <= now)).map(|p| p.turn).collect();
        for turn in late {
            self.no(turn, Some(No::Late), true);
        }
        let away = self.gone.len();
        self.gone.retain(|_, t| *t + BACK > now);
        if self.gone.len() < away {
            self.tell();
        }
        if self.look_at().is_some_and(|t| t <= now) {
            self.look();
        }
    }
    /// Announces us now, and soon again if nobody comes.
    fn look_anew(&mut self) {
        self.look();
        self.looks = 0;
    }
    /// Announces us to everybody.
    fn look(&mut self) {
        self.looked = Instant::now();
        self.looks += 1;
        for from in (self.addresses)() {
            let _ = self.sh.greet(from, SocketAddrV4::new(Ipv4Addr::BROADCAST, self.sh.port));
        }
        // Some networks keep such calls to themselves, but let through what is for one address.
        let away: Vec<_> = self.sh.book().friends.iter().filter(|f| !self.peers.iter().any(|p| p.device.id == f.id)).filter_map(|f| f.last).collect();
        for to in away {
            let _ = self.sh.greet(Ipv4Addr::UNSPECIFIED, SocketAddrV4::new(to, self.sh.port));
        }
        self.old.retain(|o| o.1.elapsed() < Duration::from_secs(60));
        self.tell();
    }
    fn peer(&mut self, turn: u64) -> Option<&mut Peer> {
        self.peers.iter_mut().find(|p| p.turn == turn)
    }
    fn named(&self, id: &str) -> Option<&Peer> {
        self.peers.iter().find(|p| p.device.id == id)
    }
    fn hear(&mut self, x: In) {
        match x {
            In::Cmd(c) => self.obey(c),
            In::Over => {}
            In::Heard(d, from) => self.heard(d, from),
            In::Met(d, w, turn) => self.met(d, w, turn),
            In::Missed(IpAddr::V4(to)) => drop(self.sh.greet(Ipv4Addr::UNSPECIFIED, SocketAddrV4::new(to, self.sh.port))),
            In::Missed(_) => {}
            In::Line(turn, l) => self.line(turn, &l),
            In::Gone(turn) => {
                let Some(i) = self.peers.iter().position(|p| p.turn == turn) else { return };
                let p = self.peers.remove(i);
                self.tried.remove(&p.device.id);
                (self.looks, self.looked) = (0, Instant::now());
                if p.bond.until().is_some() {
                    (self.post)(Event::Failed(p.device.id, No::Lost));
                } else if p.bond == Bond::Friend {
                    self.gone.insert(p.device.id, Instant::now());
                }
                self.tell();
            }
        }
    }
    fn obey(&mut self, c: Cmd) {
        match c {
            Cmd::Look => self.look_anew(),
            Cmd::Strangers(yes) => {
                let was = std::mem::replace(&mut self.sh.book().strangers, yes);
                if yes && !was {
                    self.look_anew();
                } else if !yes {
                    self.old.clear();
                    // Whoever is about to become a friend may stay until that is decided.
                    self.peers.iter().filter(|p| p.bond == Bond::None).for_each(|p| p.wire.hang_up());
                }
            }
            Cmd::Greet(to) => drop(self.sh.greet(Ipv4Addr::UNSPECIFIED, to)),
            Cmd::Pair(id) => {
                let Some((turn, bond)) = self.named(&id).map(|p| (p.turn, p.bond)) else {
                    return (self.post)(Event::Failed(id, No::Lost));
                };
                match bond {
                    Bond::Asks(..) => self.befriend(turn, true),
                    Bond::None => {
                        let at = now_ms() / 1000;
                        self.trust(turn, Trust::Yes(Some(at)));
                        if let Some(p) = self.peer(turn) {
                            p.bond = Bond::Asked(at, Instant::now());
                        }
                        self.tell();
                    }
                    _ => {}
                }
            }
            Cmd::Answer(id, yes) => {
                let Some((turn, bond)) = self.named(&id).map(|p| (p.turn, p.bond)) else { return };
                match bond {
                    Bond::Asks(..) if yes => self.befriend(turn, true),
                    Bond::Asks(..) | Bond::Asked(..) if !yes => self.no(turn, None, true),
                    _ => {}
                }
            }
            Cmd::Forget(id) => {
                if let Some(turn) = self.named(&id).map(|p| p.turn) {
                    self.no(turn, None, true);
                }
                self.unfriend(&id);
            }
            Cmd::Ask(id, a) => {
                let p = a.packet();
                if let Some(x) = self.named(&id).filter(|x| x.bond == Bond::Friend && x.device.hears(&p.kind)) {
                    self.say(x, &p);
                }
            }
            Cmd::Send(id, files) => {
                let Some(p) = self.named(&id).filter(|p| p.bond == Bond::Friend) else { return };
                let (sh, wire, post) = (self.sh.clone(), p.wire.clone(), self.post.clone());
                let ids: Vec<_> = files.iter().map(|_| self.sh.turn()).collect();
                let stops: Vec<_> = ids.iter().map(|i| (*i, self.stop(*i))).collect();
                thread("phone files", move || {
                    let (left, stops) = (std::cell::RefCell::new(ids.into_iter()), stops);
                    give(&files, &wire, &sh.me, &id, &|| left.borrow_mut().next().unwrap_or(0), &|m| post(Event::Moving(m)), &|i| stops.iter().any(|s| s.0 == i && s.1.load(Relaxed)));
                });
            }
            Cmd::Stop(id) => {
                if let Some(s) = self.stops.get(&id) {
                    s.store(true, Relaxed);
                }
            }
            Cmd::Name(n) => {
                let was = std::mem::replace(&mut self.sh.book().name, n.clone());
                // They get to know it when they come the next time.
                if was != n {
                    self.look();
                }
            }
            Cmd::Folder(f) => self.folder = f,
        }
    }
    fn stop(&mut self, id: u64) -> Arc<AtomicBool> {
        self.stops.retain(|_, s| Arc::strong_count(s) > 1);
        self.stops.entry(id).or_default().clone()
    }
    fn say(&self, to: &Peer, p: &Packet) {
        if to.wire.say(&p.line(now_ms())).is_err() {
            to.wire.hang_up();
        }
    }
    fn trust(&mut self, turn: u64, t: Trust) {
        if let Some(p) = self.peers.iter().find(|p| p.turn == turn) {
            self.say(p, &t.packet());
        }
    }
    /// Somebody has announced themselves: call them, if we want to know them.
    fn heard(&mut self, d: Device, from: IpAddr) {
        if d.id == self.sh.me.id || self.sh.whom(&d.id).is_err() {
            return;
        }
        if d.version < VERSION {
            // A friend is not outdated because somebody says so.
            if self.sh.whom(&d.id).is_ok_and(|w| w.is_none()) {
                self.old.retain(|o| o.0.id != d.id);
                self.old.push((d, Instant::now()));
                self.tell();
            }
            return;
        }
        let soon = |t: &Instant| t.elapsed() < Duration::from_secs(1);
        // Both of us announce ourselves, and one line is enough.
        let busy = self.tried.get(&d.id).is_some_and(soon) || self.named(&d.id).is_some_and(|p| soon(&p.since));
        let Some((port, c)) = d.port.filter(|_| !busy).zip(Caller::new(&self.sh)) else { return };
        self.tried.retain(|_, t| soon(t));
        self.tried.insert(d.id.clone(), Instant::now());
        thread("phone line", move || {
            let met = call(&c.0, d, (from, port).into());
            talk(c, met);
        });
    }
    fn met(&mut self, d: Device, w: Arc<Wire>, turn: u64) {
        let friend = self.sh.book().friends.iter().find(|f| f.id == d.id).map(|f| f.cert == w.cert);
        let before = self.peers.iter().position(|p| p.device.id == d.id);
        let strangers = self.peers.iter().filter(|p| p.bond != Bond::Friend).count();
        let welcome = match (friend, before) {
            (Some(same), _) => same,
            // Nobody takes the place of somebody else.
            (None, Some(i)) => self.peers[i].wire.cert == w.cert,
            (None, None) => self.sh.book().strangers && strangers < MANY,
        };
        if !welcome {
            return w.hang_up();
        }
        let mut bond = if friend.is_some() { Bond::Friend } else { Bond::None };
        if let Some(i) = before {
            let p = self.peers.remove(i);
            p.wire.hang_up();
            if p.bond.until().is_some() {
                bond = p.bond;
            }
        }
        self.gone.remove(&d.id);
        w.trusted.store(friend.is_some(), Relaxed);
        self.peers.push(Peer { device: d, wire: w, turn, since: Instant::now(), bond });
        if bond == Bond::Friend {
            self.looks = 0;
            self.arrived(turn);
        }
        self.tell();
    }
    /// A friend is here.
    fn arrived(&mut self, turn: u64) {
        let Some(p) = self.peers.iter().find(|p| p.turn == turn) else { return };
        let last = if let IpAddr::V4(a) = p.wire.from { Some(a) } else { None };
        let now = Friend { id: p.device.id.clone(), name: p.device.name.clone(), kind: p.device.kind, cert: p.wire.cert.clone(), last };
        let changed = {
            let mut b = self.sh.book();
            match b.friends.iter_mut().find(|f| f.id == now.id) {
                Some(f) if *f == now => None,
                Some(f) => {
                    *f = now;
                    Some(b.friends.clone())
                }
                None => {
                    b.friends.push(now);
                    Some(b.friends.clone())
                }
            }
        };
        if let Some(all) = changed {
            (self.post)(Event::Friends(all));
        }
        (self.post)(Event::Here(p.device.clone()));
        self.say(p, &Ask::Notes.packet());
    }
    /// Both have agreed. `tell`: they do not know it yet.
    fn befriend(&mut self, turn: u64, tell: bool) {
        if tell {
            self.trust(turn, Trust::Yes(None));
        }
        let Some(p) = self.peer(turn) else { return };
        p.bond = Bond::Friend;
        p.wire.trusted.store(true, Relaxed);
        self.arrived(turn);
        self.tell();
    }
    /// Nothing comes of it. `tell`: they do not know it yet.
    fn no(&mut self, turn: u64, why: Option<No>, tell: bool) {
        if tell {
            self.trust(turn, Trust::No);
        }
        let Some(p) = self.peer(turn) else { return };
        p.bond = Bond::None;
        p.wire.trusted.store(false, Relaxed);
        let id = p.device.id.clone();
        if let Some(why) = why {
            (self.post)(Event::Failed(id, why));
        }
        self.tell();
    }
    fn unfriend(&mut self, id: &str) {
        let left = {
            let mut b = self.sh.book();
            let n = b.friends.len();
            b.friends.retain(|f| f.id != id);
            (b.friends.len() < n).then(|| b.friends.clone())
        };
        if let Some(all) = left {
            (self.post)(Event::Friends(all));
        }
        self.tell();
    }
    fn line(&mut self, turn: u64, l: &[u8]) {
        let (Some(p), Some((bond, id))) = (Packet::read(l), self.peer(turn).map(|p| (p.bond, p.device.id.clone()))) else { return };
        if let Some(t) = Trust::read(&p) {
            return self.pair(turn, bond, &id, t);
        }
        if bond != Bond::Friend {
            // They believe we are friends. Now they know better.
            if bond == Bond::None {
                self.trust(turn, Trust::No);
            }
            return;
        }
        let Some(said) = Said::of(&p) else { return };
        match said {
            Said::File(f) => {
                let n = self.sh.turn();
                let (sh, post, stop, folder) = (self.sh.clone(), self.post.clone(), self.stop(n), self.folder.clone());
                let Some((at, cert)) = self.beside(turn, p.load) else { return };
                let of = Moving { id: n, phone: id, out: false, name: f.name, path: PathBuf::new(), done: 0, size: p.load.map_or(Some(0), |l| l.size), state: State::Going };
                thread("phone file", move || take(at, &sh.me, &cert, &folder, f.at, Teller::new(of, &|m| post(Event::Moving(m)), &|| stop.load(Relaxed))));
            }
            Said::Note(n) => {
                if let (Some((Some(at), cert)), false) = (self.beside(turn, p.load), n.picture.is_empty()) {
                    // Also if we know it: until somebody has fetched it the phone tells nothing more.
                    let (sh, post, name, size) = (self.sh.clone(), self.post.clone(), n.picture.clone(), p.load.and_then(|l| l.size));
                    thread("phone picture", move || {
                        let mut b = vec![];
                        let r = files::fetch(at, &sh.me, &cert, size, |more| {
                            b.extend_from_slice(more);
                            if b.len() as u64 > PICTURE {
                                Err(Why::Stopped)
                            } else {
                                Ok(())
                            }
                        });
                        if r.is_ok() {
                            post(Event::Picture(name, b));
                        }
                    });
                }
                (self.post)(Event::Said(id, Said::Note(n)));
            }
            said => (self.post)(Event::Said(id, said)),
        }
    }
    /// Where something waits beside a line, and who has to be there.
    fn beside(&self, turn: u64, l: Option<Load>) -> Option<(Option<SocketAddr>, Vec<u8>)> {
        let p = self.peers.iter().find(|p| p.turn == turn)?;
        Some((l.map(|l| (p.wire.from, l.port).into()), p.wire.cert.clone()))
    }
    fn pair(&mut self, turn: u64, bond: Bond, id: &str, t: Trust) {
        match (t, bond) {
            (Trust::Yes(_), Bond::Asked(..)) => self.befriend(turn, false),
            (Trust::Yes(_), Bond::Asks(..)) => {}
            (Trust::Yes(at), Bond::None | Bond::Friend) => {
                // They do not trust us any longer, but want to begin again.
                if bond == Bond::Friend {
                    self.no(turn, None, false);
                    self.unfriend(id);
                }
                match at {
                    Some(at) if (now_ms() / 1000).abs_diff(at) <= CLOCKS as u64 => {
                        if let Some(p) = self.peer(turn) {
                            p.bond = Bond::Asks(at, Instant::now());
                        }
                        self.tell();
                    }
                    _ => self.no(turn, Some(No::Clocks), true),
                }
            }
            (Trust::No, Bond::None) => {}
            (Trust::No, Bond::Friend) => {
                self.no(turn, None, false);
                self.unfriend(id);
            }
            (Trust::No, _) => self.no(turn, Some(No::Refused), false),
        }
    }
    /// Tells who is around, if that has changed.
    fn tell(&mut self) {
        let mut all: Vec<Near> = {
            let b = self.sh.book();
            b.friends
                .iter()
                .map(|f| Near { id: f.id.clone(), name: f.name.clone(), kind: f.kind, pairing: Pairing::Done, here: self.named(&f.id).is_some() || self.gone.contains_key(&f.id), old: false })
                .collect()
        };
        for p in &self.peers {
            let pairing = match p.bond {
                Bond::Friend => continue,
                Bond::None => Pairing::None,
                Bond::Asked(at, _) => Pairing::Asked(cert::code(&self.sh.me.cert, &p.wire.cert, at).unwrap_or_default()),
                Bond::Asks(at, _) => Pairing::Asks(cert::code(&self.sh.me.cert, &p.wire.cert, at).unwrap_or_default()),
            };
            all.push(Near { id: p.device.id.clone(), name: p.device.name.clone(), kind: p.device.kind, pairing, here: true, old: false });
        }
        for (d, _) in &self.old {
            all.push(Near { id: d.id.clone(), name: d.name.clone(), kind: d.kind, pairing: Pairing::None, here: true, old: true });
        }
        if all != self.told {
            self.told = all.clone();
            (self.post)(Event::Near(all));
        }
    }
}
