//! Two of us, who find each other on this computer, get to know each other and hand things over.
use smooth_core::phone::Ask;
use smooth_phone::{start, Cmd, Event, Friend, Kind, Me, Moving, Near, No, Pairing, Phones, Said, Setup, State, Why};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU16, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct One {
    me: Me,
    port: u16,
    folder: PathBuf,
    phones: Option<Phones>,
    heard: Receiver<Event>,
    /// What came while something else was awaited.
    kept: Vec<Event>,
    friends: Vec<Friend>,
}
impl One {
    fn new(name: &str) -> One {
        // One for each of them, below those that the system hands out itself.
        static NEXT: AtomicU16 = AtomicU16::new(0);
        let port = (20_000..32_000).nth(std::process::id() as usize * 16 % 11_000 + NEXT.fetch_add(1, Relaxed) as usize).unwrap();
        let folder = std::env::temp_dir().join(format!("sheer-phone-{}-{name}-{port}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut o = One { me: Me::new(1_798_440_000).unwrap(), port, folder, phones: None, heard: channel().1, kept: vec![], friends: vec![] };
        o.start(name);
        o
    }
    fn start(&mut self, name: &str) {
        self.phones = None;
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let setup = Setup { me: self.me.clone(), name: name.into(), friends: self.friends.clone(), folder: self.folder.clone(), addresses: Box::new(Vec::new), port: self.port };
        self.phones = Some(start(setup, Arc::new(move |e| drop(tx.lock().unwrap().send(e)))));
        self.heard = rx;
        self.kept.clear();
    }
    fn tell(&self, c: Cmd) {
        self.phones.as_ref().unwrap().tell(c);
    }
    fn greet(&self, other: &One) {
        self.tell(Cmd::Greet(SocketAddrV4::new(Ipv4Addr::LOCALHOST, other.port)));
    }
    /// The first thing that fits, also if it has come before something else that did.
    #[track_caller]
    fn wait<T>(&mut self, mut want: impl FnMut(&Event) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(8);
        let mut i = 0;
        loop {
            while i < self.kept.len() {
                if let Some(x) = want(&self.kept[i]) {
                    self.kept.remove(i);
                    return x;
                }
                i += 1;
            }
            match self.heard.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(Event::Friends(f)) => {
                    self.friends = f.clone();
                    self.kept.push(Event::Friends(f));
                }
                Ok(e) => self.kept.push(e),
                Err(_) => panic!("never came; instead: {:?}", self.kept),
            }
        }
    }
    #[track_caller]
    fn near(&mut self, of: &Me, want: impl Fn(&Near) -> bool) -> Near {
        self.wait(|e| if let Event::Near(all) = e { all.iter().find(|n| n.id == of.id && want(n)).cloned() } else { None })
    }
    #[track_caller]
    fn nobody(&mut self) {
        self.wait(|e| matches!(e, Event::Near(all) if all.is_empty()).then_some(()));
    }
    #[track_caller]
    fn moved(&mut self, name: &str, end: State) -> Moving {
        self.wait(|e| if let Event::Moving(m) = e { (m.state == end && m.name == name).then(|| m.clone()) } else { None })
    }
}
impl Drop for One {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
fn friends() -> (One, One) {
    let (mut a, mut b) = (One::new("A"), One::new("B"));
    a.tell(Cmd::Strangers(true));
    b.tell(Cmd::Strangers(true));
    a.greet(&b);
    let (ma, mb) = (a.me.clone(), b.me.clone());
    assert_eq!(a.near(&mb, |n| n.here).name, "B");
    assert_eq!(b.near(&ma, |n| n.here).name, "A");
    a.tell(Cmd::Pair(mb.id.clone()));
    let Pairing::Asked(ours) = a.near(&mb, |n| n.pairing != Pairing::None).pairing else { panic!() };
    let Pairing::Asks(theirs) = b.near(&ma, |n| n.pairing != Pairing::None).pairing else { panic!() };
    assert!(ours == theirs && ours.len() == 8);
    b.tell(Cmd::Answer(ma.id.clone(), true));
    a.near(&mb, |n| n.pairing == Pairing::Done);
    b.near(&ma, |n| n.pairing == Pairing::Done);
    a.wait(|e| matches!(e, Event::Here(d) if d.id == mb.id).then_some(()));
    b.wait(|e| matches!(e, Event::Here(d) if d.id == ma.id).then_some(()));
    a.tell(Cmd::Strangers(false));
    b.tell(Cmd::Strangers(false));
    (a, b)
}

#[test]
fn friends_find_each_other_again() {
    let (mut a, mut b) = friends();
    assert!(a.friends[0].cert == b.me.cert && b.friends[0].cert == a.me.cert);
    let (ma, mb) = (a.me.clone(), b.me.clone());
    // One of them starts anew, and they do not have to ask again.
    a.start("New name");
    b.near(&ma, |n| !n.here);
    a.greet(&b);
    a.wait(|e| matches!(e, Event::Here(d) if d.id == mb.id && d.hears("kdeconnect.clipboard")).then_some(()));
    assert_eq!(b.near(&ma, |n| n.here).pairing, Pairing::Done);
    b.wait(|e| if let Event::Friends(f) = e { (f[0].name == "New name").then_some(()) } else { None });
    a.tell(Cmd::Ask(mb.id.clone(), Ask::Clip("Zoë\n\"1\"".into())));
    b.wait(|e| (*e == Event::Said(ma.id.clone(), Said::Clip("Zoë\n\"1\"".into()))).then_some(()));
    // One of them wants to know nothing more of the other, and both forget.
    a.tell(Cmd::Forget(mb.id.clone()));
    a.wait(|e| matches!(e, Event::Friends(f) if f.is_empty()).then_some(()));
    b.wait(|e| matches!(e, Event::Friends(f) if f.is_empty()).then_some(()));
}
#[test]
fn a_new_line_in_place_of_the_old_one_is_not_told() {
    let (mut a, mut b) = friends();
    let (ma, mb) = (a.me.clone(), b.me.clone());
    // The network has changed for a moment, or somebody has looked for others.
    std::thread::sleep(Duration::from_millis(1100));
    a.kept.clear();
    b.kept.clear();
    a.greet(&b);
    a.wait(|e| matches!(e, Event::Here(d) if d.id == mb.id).then_some(()));
    b.wait(|e| matches!(e, Event::Here(d) if d.id == ma.id).then_some(()));
    a.tell(Cmd::Ask(mb.id.clone(), Ask::Clip("still here".into())));
    b.wait(|e| matches!(e, Event::Said(_, Said::Clip(_))).then_some(()));
    assert!([&a.kept, &b.kept].iter().all(|k| !k.iter().any(|e| matches!(e, Event::Near(_)))));
    // This time it stays away.
    a.phones = None;
    b.near(&ma, |n| !n.here);
}
#[test]
fn friends_are_called_right_away() {
    let mut a = One::new("A");
    a.phones = None;
    // Where the other one listened the last time, somebody listens again.
    let ear = UdpSocket::bind((Ipv4Addr::LOCALHOST, a.port + 12_000)).unwrap();
    ear.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
    (a.port, a.friends) = (a.port + 12_000, vec![Friend { id: "b".repeat(32), name: "B".into(), kind: Kind::Phone, cert: vec![1], last: Some(Ipv4Addr::LOCALHOST) }]);
    let begun = Instant::now();
    a.start("A");
    let heard = || {
        let mut b = [0; 8192];
        let n = ear.recv(&mut b).unwrap();
        assert!(String::from_utf8_lossy(&b[..n]).contains(&a.me.id));
        begun.elapsed().as_secs()
    };
    // And once more a little later, as nobody has come.
    assert_eq!((heard(), heard()), (0, 2));
}
#[test]
fn strangers_stay_outside() {
    let (mut a, mut b) = (One::new("A"), One::new("B"));
    let (ma, mb) = (a.me.clone(), b.me.clone());
    a.tell(Cmd::Strangers(true));
    a.greet(&b);
    std::thread::sleep(Duration::from_millis(300));
    assert!(a.heard.try_recv().is_err() && b.heard.try_recv().is_err());
    // Somebody is looking, and then no longer.
    b.tell(Cmd::Strangers(true));
    std::thread::sleep(Duration::from_millis(100));
    a.greet(&b);
    a.near(&mb, |n| n.here);
    b.near(&ma, |n| n.here);
    b.tell(Cmd::Strangers(false));
    b.nobody();
    a.nobody();
    // What a stranger asks for is not heard, and nothing is said to them.
    a.tell(Cmd::Ask(mb.id.clone(), Ask::Clip("a".into())));
    a.tell(Cmd::Pair(mb.id.clone()));
    a.wait(|e| (*e == Event::Failed(mb.id.clone(), No::Lost)).then_some(()));
}
#[test]
fn no_is_no() {
    let (mut a, mut b) = (One::new("A"), One::new("B"));
    let (ma, mb) = (a.me.clone(), b.me.clone());
    a.tell(Cmd::Strangers(true));
    b.tell(Cmd::Strangers(true));
    a.greet(&b);
    a.near(&mb, |n| n.here);
    b.near(&ma, |n| n.here);
    a.tell(Cmd::Pair(mb.id.clone()));
    b.near(&ma, |n| matches!(n.pairing, Pairing::Asks(_)));
    b.tell(Cmd::Answer(ma.id.clone(), false));
    a.wait(|e| (*e == Event::Failed(mb.id.clone(), No::Refused)).then_some(()));
    a.near(&mb, |n| n.pairing == Pairing::None);
    b.near(&ma, |n| n.pairing == Pairing::None);
    // Whoever has asked can think better of it.
    b.tell(Cmd::Pair(ma.id.clone()));
    a.near(&mb, |n| matches!(n.pairing, Pairing::Asks(_)));
    b.tell(Cmd::Answer(ma.id.clone(), false));
    a.wait(|e| (*e == Event::Failed(mb.id.clone(), No::Refused)).then_some(()));
    assert!(a.friends.is_empty() && b.friends.is_empty());
}
#[test]
fn files_go_over() {
    let (mut a, mut b) = friends();
    let (ma, mb) = (a.me.clone(), b.me.clone());
    let from = a.folder.join("from here");
    std::fs::create_dir_all(&from).unwrap();
    let big: Vec<u8> = (0..5_000_000u32).map(|i| ((i * 7) >> 3) as u8).collect();
    let files = [("big.bin", big.as_slice()), ("empty.txt", b""), ("Zoë.txt", b"hello")];
    let paths = files.iter().map(|(n, what)| {
        let p = from.join(n);
        std::fs::write(&p, what).unwrap();
        p
    });
    let paths: Vec<_> = paths.collect();
    a.tell(Cmd::Send(mb.id.clone(), paths.clone()));
    for (name, what) in files {
        let (there, here) = (b.moved(name, State::Done), a.moved(name, State::Done));
        assert_eq!((there.name.as_str(), there.path.clone(), there.out, there.phone.as_str()), (name, b.folder.join(name), false, ma.id.as_str()));
        assert_eq!((here.name.as_str(), here.out, here.done, here.size), (name, true, what.len() as u64, Some(what.len() as u64)));
        assert!(std::fs::read(there.path).unwrap() == what);
    }
    // Once more, beside the first ones; one that is not there; and one that is stopped at once.
    a.tell(Cmd::Send(mb.id.clone(), vec![paths[2].clone(), from.join("gone.txt")]));
    assert_eq!(b.moved("Zoë.txt", State::Done).path, b.folder.join("Zoë (1).txt"));
    a.moved("Zoë.txt", State::Done);
    a.moved("gone.txt", State::Failed(Why::Disk));
    b.kept.clear();
    a.tell(Cmd::Send(mb.id.clone(), vec![paths[0].clone()]));
    let id = b.wait(|e| if let Event::Moving(m) = e { (m.state == State::Going && m.name == "big.bin").then_some(m.id) } else { None });
    b.tell(Cmd::Stop(id));
    assert_eq!(b.wait(|e| if let Event::Moving(m) = e { (m.id == id && m.state != State::Going).then_some(m.state) } else { None }), State::Failed(Why::Stopped));
    assert_eq!(std::fs::read_dir(&b.folder).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".incoming")).count(), 0);
}
