//! Files that go to a phone and come from it, each over a connection of its own.
use crate::cert::Me;
use crate::wire::{bad, secure, First, Wire, PATIENCE};
use rustls::Connection;
use smooth_core::downloads::OURS;
use smooth_core::phone::{another, offer, FILE_PORTS};
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A file on its way.
#[derive(Clone, Debug, PartialEq)]
pub struct Moving {
    /// Its number, as long as the program runs.
    pub id: u64,
    /// The phone at the other end.
    pub phone: String,
    /// It goes there.
    pub out: bool,
    pub name: String,
    /// Where it is on this computer, once it is there.
    pub path: PathBuf,
    pub done: u64,
    /// `None` if nobody knows.
    pub size: Option<u64>,
    pub state: State,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Going,
    Done,
    Failed(Why),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The user wants no more of it.
    Stopped,
    /// The connection broke, or nobody came for it.
    Lost,
    /// It cannot be read or written here.
    Disk,
}
fn lost<E>(_: E) -> Why {
    Why::Lost
}
fn disk<E>(_: E) -> Why {
    Why::Disk
}

/// So long nothing may happen before we give up.
const SILENCE: Duration = Duration::from_secs(30);

fn read(c: &mut Connection, tcp: &TcpStream, b: &mut [u8]) -> io::Result<usize> {
    loop {
        match c.reader().read(b) {
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            x => return x,
        }
        c.read_tls(&mut &*tcp)?;
        c.process_new_packets().map_err(bad)?;
        while c.wants_write() {
            c.write_tls(&mut &*tcp)?;
        }
    }
}

/// Fetches what waits beside a line, piece by piece.
pub fn fetch(at: SocketAddr, me: &Me, whom: &[u8], size: Option<u64>, mut each: impl FnMut(&[u8]) -> Result<(), Why>) -> Result<(), Why> {
    let tcp = TcpStream::connect_timeout(&at, PATIENCE).map_err(lost)?;
    let mut c = secure(&tcp, First::We, me, Some(whom)).map_err(lost)?;
    let (mut got, mut b) = (0, vec![0; 1 << 16]);
    loop {
        let whole = size.is_some_and(|n| got >= n);
        // There can be more than was said, but nobody waits long for it.
        tcp.set_read_timeout(Some(if whole { Duration::from_secs(2) } else { SILENCE })).map_err(lost)?;
        match read(&mut c, &tcp, &mut b) {
            Ok(0) => break,
            Ok(n) => {
                each(&b[..n])?;
                got += n as u64;
            }
            // Some hang up without a word.
            Err(e) if whole || size.is_none() && e.kind() == ErrorKind::UnexpectedEof => break,
            Err(_) => return Err(Why::Lost),
        }
    }
    match size {
        Some(n) if got < n => Err(Why::Lost),
        _ => Ok(()),
    }
}

/// The path of a file that is not there yet, for one that wants to be called like this.
fn free(folder: &Path, name: &str) -> PathBuf {
    let taken = |p: &Path| fs::symlink_metadata(p).is_ok();
    let first = folder.join(name);
    if !taken(&first) {
        return first;
    }
    (1..).map(|n| folder.join(another(name, n))).find(|p| !taken(p)).unwrap_or(first)
}
/// A file that is being written. Until it is whole its name says so, and if it is never whole it goes away.
struct Landing {
    file: Option<File>,
    path: PathBuf,
}
impl Landing {
    fn new(folder: &Path, name: &str) -> io::Result<Landing> {
        fs::create_dir_all(folder)?;
        let part = format!("{name}{OURS}");
        for _ in 0..100 {
            let path = free(folder, &part);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(f) => return Ok(Landing { file: Some(f), path }),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }
    /// It is whole now. Says where it is.
    fn finish(mut self, folder: &Path, name: &str, changed: Option<i64>) -> io::Result<PathBuf> {
        if let Some(f) = self.file.take() {
            if let Some(at) = changed.and_then(|s| u64::try_from(s).ok()).and_then(|s| UNIX_EPOCH.checked_add(Duration::from_secs(s))) {
                let _ = f.set_modified(at);
            }
            f.sync_all()?;
        }
        let to = free(folder, name);
        fs::rename(&self.path, &to)?;
        self.path.clear();
        Ok(to)
    }
}
impl Drop for Landing {
    fn drop(&mut self) {
        self.file.take();
        if !self.path.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Not more often than this somebody is told how far it is.
const PACE: Duration = Duration::from_millis(150);
/// Tells how far a file is, and hears whether that is still wanted.
pub struct Teller<'a> {
    pub of: Moving,
    pub tell: &'a dyn Fn(Moving),
    pub stop: &'a dyn Fn() -> bool,
    told: Instant,
}
impl<'a> Teller<'a> {
    pub fn new(of: Moving, tell: &'a dyn Fn(Moving), stop: &'a dyn Fn() -> bool) -> Self {
        tell(of.clone());
        Teller { of, tell, stop, told: Instant::now() }
    }
    fn more(&mut self, n: usize) -> Result<(), Why> {
        self.of.done += n as u64;
        if self.told.elapsed() >= PACE {
            self.told = Instant::now();
            (self.tell)(self.of.clone());
        }
        if (self.stop)() {
            Err(Why::Stopped)
        } else {
            Ok(())
        }
    }
    fn end(mut self, r: Result<(), Why>) -> bool {
        self.of.state = match r {
            Ok(()) => State::Done,
            Err(w) => State::Failed(w),
        };
        (self.tell)(self.of);
        r.is_ok()
    }
}

/// Takes a file that the phone hands over into this folder. Nothing waits beside one with nothing in it.
pub fn take(at: Option<SocketAddr>, me: &Me, whom: &[u8], folder: &Path, changed: Option<i64>, mut t: Teller) {
    let mut all = || {
        let mut l = Landing::new(folder, &t.of.name).map_err(disk)?;
        if let (Some(at), Some(f)) = (at, &mut l.file) {
            fetch(at, me, whom, t.of.size, |b| {
                f.write_all(b).map_err(disk)?;
                t.more(b.len())
            })?;
        }
        t.of.path = l.finish(folder, &t.of.name, changed).map_err(disk)?;
        Ok(())
    };
    let r = all();
    t.end(r);
}

/// Hands these files over, one after the other. `next` numbers them.
pub fn give(files: &[PathBuf], to: &Wire, me: &Me, phone: &str, next: &dyn Fn() -> u64, tell: &dyn Fn(Moving), stop: &dyn Fn(u64) -> bool) {
    let sizes: Vec<u64> = files.iter().map(|p| fs::metadata(p).map_or(0, |m| m.len())).collect();
    let total = sizes.iter().sum();
    let door = FILE_PORTS.into_iter().find_map(|p| Some((TcpListener::bind((Ipv4Addr::UNSPECIFIED, p)).ok()?, p)));
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let moving = |(p, n): (&PathBuf, &u64)| Moving { id: next(), phone: phone.into(), out: true, name: name(p), path: p.clone(), done: 0, size: Some(*n), state: State::Going };
    // All of them are on their way now, even if they wait for each other.
    let all: Vec<Moving> = files.iter().zip(&sizes).map(moving).collect();
    all.iter().for_each(|m| tell(m.clone()));
    let mut broken = false;
    for ((path, size), moving) in files.iter().zip(&sizes).zip(all) {
        let id = moving.id;
        let stopped = || stop(id);
        let mut t = Teller::new(moving, tell, &stopped);
        let mut one = || {
            if stopped() {
                return Err(Why::Stopped);
            }
            let (door, port) = door.as_ref().filter(|_| !broken).ok_or(Why::Lost)?;
            let mut f = File::open(path).map_err(disk)?;
            let changed = f.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
            to.say(&offer(&t.of.name, *size, changed, *port, files.len(), total).line(crate::now_ms())).map_err(lost)?;
            if *size == 0 {
                return Ok(());
            }
            let (tcp, mut c) = visitor(door, to, me, &stopped)?;
            let (mut b, mut left) = (vec![0; 1 << 16], *size);
            while left > 0 {
                // It is as long as we said, also if somebody is still writing in it.
                let n = f.read(&mut b[..left.min(1 << 16) as usize]).map_err(disk)?;
                if n == 0 {
                    return Err(Why::Disk);
                }
                for part in b[..n].chunks(16_000) {
                    c.writer().write_all(part).map_err(lost)?;
                    while c.wants_write() {
                        c.write_tls(&mut &tcp).map_err(lost)?;
                    }
                }
                left -= n as u64;
                t.more(n)?;
            }
            c.send_close_notify();
            while c.wants_write() {
                c.write_tls(&mut &tcp).map_err(lost)?;
            }
            // It is only there when they hang up as well.
            let _ = tcp.shutdown(Shutdown::Write);
            let _ = tcp.set_read_timeout(Some(PATIENCE));
            while (&tcp).read(&mut b).is_ok_and(|n| n > 0) {}
            Ok(())
        };
        let r = one();
        // If one of them does not get through, the others will not either.
        broken |= r == Err(Why::Lost);
        t.end(r);
    }
}
/// Waits for the phone to come and fetch it. Nobody else gets it.
fn visitor(door: &TcpListener, who: &Wire, me: &Me, stop: &dyn Fn() -> bool) -> Result<(TcpStream, Connection), Why> {
    door.set_nonblocking(true).map_err(lost)?;
    let end = Instant::now() + SILENCE;
    while Instant::now() < end {
        if stop() {
            return Err(Why::Stopped);
        }
        match door.accept() {
            Ok((tcp, from)) if from.ip() == who.from => {
                // On Windows it takes that over from the door.
                tcp.set_nonblocking(false).map_err(lost)?;
                if let Ok(c) = secure(&tcp, First::They, me, Some(&who.cert)) {
                    return Ok((tcp, c));
                }
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    Err(Why::Lost)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_land_beside_each_other() {
        let dir = std::env::temp_dir().join(format!("sheer-landing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let write = |name: &str, what: &[u8]| {
            let mut l = Landing::new(&dir, name).unwrap();
            assert!(l.path.to_string_lossy().ends_with(OURS));
            l.file.as_mut().unwrap().write_all(what).unwrap();
            l.finish(&dir, name, Some(1_798_440_000)).unwrap()
        };
        assert_eq!(write("cat.jpg", b"one"), dir.join("cat.jpg"));
        assert_eq!(write("cat.jpg", b"two"), dir.join("cat (1).jpg"));
        assert_eq!(fs::read(dir.join("cat.jpg")).unwrap(), b"one");
        assert_eq!(fs::metadata(dir.join("cat (1).jpg")).unwrap().modified().unwrap(), UNIX_EPOCH + Duration::from_secs(1_798_440_000));
        // Half a file goes away again.
        drop(Landing::new(&dir, "dog.jpg").unwrap());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
