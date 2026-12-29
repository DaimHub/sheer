//! Files on their way from the internet: the folder they come into, and what the browsers on this computer write down
//! about them. Nothing is written there, and of what they keep nothing else is looked at.
use crate::util::{now, Bell};
use crate::Post;
use smooth_core::downloads::{firefox, partial, site, Ledger, Load, Told, Watch, OURS};
use std::ffi::OsString;
use std::fs::{read_dir, File};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;
use windows::Win32::UI::Shell::FOLDERID_Downloads;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// What is on its way now.
    Going(Vec<Load>),
    /// This one is complete.
    Here(Got),
}
/// A file that is here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Got {
    pub path: String,
    pub size: u64,
    /// Since when, in seconds since 1970.
    pub at: i64,
    /// The site it came from, if Windows was told.
    pub from: String,
}

/// The folder Windows has for them.
pub fn folder() -> Option<PathBuf> {
    crate::apps::known_dir(&FOLDERID_Downloads)
}

/// The last files that came into a folder, the latest one first. Of those that are `known` some came into another one;
/// they stay in the list for as long as they are there.
pub fn recent(dir: &Path, known: Vec<Got>, n: usize) -> Vec<Got> {
    let mut v: Vec<Got> = read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let path = e.path().to_string_lossy().into_owned();
            let shown = m.is_file() && m.len() > 0 && m.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM).0 == 0 && !partial(&path) && !path.ends_with(OURS);
            // One that was unpacked or copied here still has the time at which it was made.
            shown.then(|| Got { path, size: m.len(), at: [m.created(), m.modified()].into_iter().flatten().map(seconds).max().unwrap_or(0), from: String::new() })
        })
        .collect();
    // A phone leaves no note in its files, so who sent them is only known from before.
    let from: Vec<(String, String)> = known.iter().map(|g| (g.path.clone(), g.from.clone())).collect();
    let same = |p: Option<&Path>| p.is_some_and(|p| p.as_os_str().to_string_lossy().to_lowercase() == dir.to_string_lossy().trim_end_matches('\\').to_lowercase());
    v.extend(known.into_iter().filter(|g| !same(Path::new(&g.path).parent())).filter_map(|g| Some(Got { size: size(&g.path)?, ..g })));
    v.sort_by_key(|g| std::cmp::Reverse(g.at));
    v.truncate(n);
    for g in v.iter_mut().filter(|g| g.from.is_empty()) {
        g.from = origin(&g.path);
        if g.from.is_empty() {
            g.from = from.iter().find(|f| f.0 == g.path).map_or(String::new(), |f| f.1.clone());
        }
    }
    v
}
fn seconds(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
/// Browsers leave a note with a file about where it came from, for the warnings of Windows.
fn origin(path: &str) -> String {
    let mut b = vec![];
    let read = File::open(format!("{path}:Zone.Identifier")).and_then(|f| f.take(4096).read_to_end(&mut b));
    read.map_or(String::new(), |_| site(&String::from_utf8_lossy(&b)))
}
fn got(path: &str) -> Option<Got> {
    let m = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some(Got { path: path.into(), size: m.len(), at: now(), from: origin(path) })
}
/// How large it is by now. The number in the folder lags behind, only the file itself knows.
fn size(path: &str) -> Option<u64> {
    std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len())
}
fn parts(dir: &Path) -> Vec<String> {
    read_dir(dir).into_iter().flatten().flatten().map(|e| e.path().to_string_lossy().into_owned()).filter(|p| partial(p)).collect()
}

/// Another name for a file of the folder, a new file or one that is gone.
#[derive(Debug, PartialEq)]
enum Change {
    Name(String, String),
    New(String),
    Gone(String),
}
/// Hears what happens to the names in a folder. A browser says with a new one that a file is complete, and so even
/// those are heard of that were too quick to be seen on their way.
struct Ears {
    dir: PathBuf,
    folder: HANDLE,
    bell: Bell,
    over: Box<OVERLAPPED>,
    /// Windows wants it to begin at a multiple of four.
    buf: Box<[u32; 4096]>,
}
impl Ears {
    fn new(dir: &Path) -> Option<Ears> {
        let bell = Bell::new()?;
        let all = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        let folder = unsafe { CreateFileW(&HSTRING::from(dir), FILE_LIST_DIRECTORY.0, all, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED, None) }.ok()?;
        let mut e = Ears { dir: dir.into(), folder, over: Box::new(OVERLAPPED { hEvent: bell.handle(), ..Default::default() }), bell, buf: Box::new([0; 4096]) };
        e.listen().then_some(e)
    }
    fn listen(&mut self) -> bool {
        unsafe { ReadDirectoryChangesW(self.folder, self.buf.as_mut_ptr() as _, size_of_val(&*self.buf) as u32, false, FILE_NOTIFY_CHANGE_FILE_NAME, None, Some(&mut *self.over), None) }.is_ok()
    }
    /// What has happened since the last time; `None` when it was more than there is room for.
    fn heard(&mut self) -> Option<Vec<Change>> {
        let mut n = 0;
        let ok = unsafe { GetOverlappedResult(self.folder, &*self.over, &mut n, false) }.is_ok();
        let bytes = unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const u8, (n as usize).min(size_of_val(&*self.buf))) };
        let v = (ok && n > 0).then(|| changes(bytes, &self.dir));
        self.listen();
        v
    }
}
impl Drop for Ears {
    fn drop(&mut self) {
        unsafe {
            // Windows writes into the buffer until it has been told to stop, and has done so.
            let mut n = 0;
            if CancelIoEx(self.folder, Some(&*self.over)).is_ok() {
                let _ = GetOverlappedResult(self.folder, &*self.over, &mut n, true);
            }
            let _ = CloseHandle(self.folder);
        }
    }
}
fn changes(b: &[u8], dir: &Path) -> Vec<Change> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let (mut out, mut was, mut at) = (vec![], None, 0);
    while let (Some(next), Some(what), Some(n)) = (u(at), u(at + 4), u(at + 8)) {
        let Some(name) = b.get(at + 12..at + 12 + n as usize) else { break };
        let name = OsString::from_wide(&name.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>());
        let path = dir.join(name).to_string_lossy().into_owned();
        match FILE_ACTION(what) {
            FILE_ACTION_ADDED => out.push(Change::New(path)),
            FILE_ACTION_REMOVED => out.push(Change::Gone(path)),
            FILE_ACTION_RENAMED_OLD_NAME => was = Some(path),
            FILE_ACTION_RENAMED_NEW_NAME => out.extend(was.take().map(|w| Change::Name(w, path))),
            _ => {}
        }
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    out
}

/// Folders of that name one or two steps below this one: `Google\Chrome\User Data`, `Vivaldi\User Data`.
fn below(root: &Path, name: &str) -> Vec<PathBuf> {
    let inside = |d: &Path| read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect::<Vec<_>>();
    let mut out = vec![];
    // What came from the store of Windows is of no use here, and there is a lot of it.
    for a in inside(root).into_iter().filter(|a| !a.ends_with("Packages") && !a.ends_with("Temp")) {
        out.extend([a.clone()].into_iter().chain(inside(&a)).map(|d| d.join(name)).filter(|d| d.is_dir()));
    }
    out.iter().flat_map(|d| inside(d)).collect()
}

/// What one user of a browser made of Chromium keeps.
struct Store {
    dir: PathBuf,
    log: PathBuf,
    ledger: Ledger,
}
impl Store {
    fn new(user: &Path) -> Option<Store> {
        let dir = user.join("shared_proto_db");
        Some(Store { log: newest(&dir)?, dir, ledger: Ledger::default() })
    }
    /// Read what was added since the last time.
    fn read(&mut self) -> Vec<Told> {
        // Now and then another log takes over.
        let open = File::open(&self.log).ok().filter(|f| f.metadata().is_ok_and(|m| m.len() >= self.ledger.at() as u64)).or_else(|| {
            self.log = newest(&self.dir)?;
            self.ledger = Ledger::default();
            File::open(&self.log).ok()
        });
        let Some(mut f) = open else { return vec![] };
        let (at, mut b) = (self.ledger.at() as u64, vec![]);
        if f.metadata().is_ok_and(|m| m.len() == at) || f.seek(SeekFrom::Start(at)).is_err() || f.take(MOST).read_to_end(&mut b).is_err() {
            return vec![];
        }
        self.ledger.read(&b)
    }
}
/// A log is given up when it has four of them.
const MOST: u64 = 16 << 20;
fn newest(dir: &Path) -> Option<PathBuf> {
    read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "log")).max()
}

/// What one user of Firefox keeps.
struct Fox {
    file: PathBuf,
    at: Option<SystemTime>,
    list: Vec<Told>,
}
impl Fox {
    fn read(&mut self) {
        let at = std::fs::metadata(&self.file).and_then(|m| m.modified()).ok();
        if at != self.at {
            self.at = at;
            self.list = at.and_then(|_| std::fs::read_to_string(&self.file).ok()).map_or(vec![], |t| firefox(&t));
        }
    }
}

/// What the browsers of this computer know.
#[derive(Default)]
struct Browsers {
    chromium: Vec<Store>,
    firefox: Vec<Fox>,
}
impl Browsers {
    fn find() -> Browsers {
        let dir = |k: &str| std::env::var_os(k).map(PathBuf::from);
        let (local, roaming) = (dir("LOCALAPPDATA"), dir("APPDATA"));
        let users = local.iter().flat_map(|d| below(d, "User Data"));
        // Opera has its own way.
        let opera = roaming.iter().flat_map(|d| read_dir(d.join("Opera Software")).into_iter().flatten().flatten().map(|e| e.path())).flat_map(|d| [d.join("Default"), d]);
        let foxes = roaming.iter().flat_map(|d| below(d, "Profiles"));
        Browsers { chromium: users.chain(opera).filter_map(|u| Store::new(&u)).collect(), firefox: foxes.map(|p| Fox { file: p.join("downloads.json"), at: None, list: vec![] }).collect() }
    }
    /// Look again. Returns those something was said about since the last time.
    fn read(&mut self) -> Vec<Told> {
        self.firefox.iter_mut().for_each(Fox::read);
        self.chromium.iter_mut().flat_map(Store::read).collect()
    }
    fn going(&self) -> Vec<Told> {
        self.chromium.iter().flat_map(|s| s.ledger.going()).chain(self.firefox.iter().flat_map(|f| &f.list)).cloned().collect()
    }
}

/// Follows them until it is dropped.
pub struct Follow {
    bell: Arc<Bell>,
    over: Arc<AtomicBool>,
    browses: Arc<AtomicBool>,
}
impl Follow {
    /// Whether somebody is in a browser now. Else nothing begins there.
    pub fn browses(&self, on: bool) {
        if self.browses.swap(on, SeqCst) != on {
            self.bell.ring();
        }
    }
}
impl Drop for Follow {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        self.bell.ring();
    }
}
pub fn follow(dir: PathBuf, post: Post<Event>) -> Option<Follow> {
    let f = Follow { bell: Arc::new(Bell::new()?), over: Default::default(), browses: Default::default() };
    let (bell, over, browses) = (f.bell.clone(), f.over.clone(), f.browses.clone());
    crate::util::always("downloads", move || run(&dir, &bell, &over, &browses, &*post));
    Some(f)
}

/// How often to look while something is on its way, and while somebody is in a browser: that may put a file into another
/// folder, and there nobody hears of it. In milliseconds.
const OFTEN: u32 = 1000;
const SELDOM: u32 = 3000;
/// So long after that what was asked for there may still begin.
const LATER: Duration = Duration::from_secs(60);
/// How long to wait until the next look, or until somebody says something. `left`: how long ago the browser was left.
fn patience(going: bool, left: Option<Duration>, deaf: bool) -> u32 {
    match left {
        _ if going => OFTEN,
        Some(t) if t < LATER => SELDOM,
        // On some network drives nobody says anything.
        _ if deaf => SELDOM,
        _ => INFINITE,
    }
}
/// How long to wait before looking for browsers again, in seconds.
const NEW: u64 = 60;

fn run(dir: &Path, bell: &Bell, over: &AtomicBool, browses: &AtomicBool, post: &(dyn Fn(Event) + Send + Sync)) {
    let (clock, began) = (Instant::now(), now());
    let mut ears = Ears::new(dir);
    let mut here = parts(dir);
    let mut browsers = Browsers::find();
    let mut found = Instant::now();
    let mut watch = Watch::default();
    let mut last = vec![];
    let mut complete: Vec<String> = vec![];
    // When somebody was in a browser.
    let mut browsed = Some(clock);
    loop {
        let at = clock.elapsed().as_millis() as u64;
        let news = browsers.read();
        let mut told = browsers.going();
        for t in &mut told {
            // The same file, however the browser writes the folder.
            match here.iter().find(|h| h.to_lowercase() == t.part.to_lowercase()) {
                Some(h) => t.part = h.clone(),
                // Without a way to hear of new ones, this is how they are found.
                None if partial(&t.part) => {}
                None => t.part.clear(),
            }
        }
        let elsewhere = told.iter().map(|t| &t.part).filter(|p| !p.is_empty() && !here.contains(p));
        let now: Vec<(String, u64)> = here.iter().chain(elsewhere).filter_map(|p| Some((p.clone(), size(p)?))).collect();
        // Not where it was: it may be complete, and Firefox had an empty file in its place until then.
        complete.extend(watch.look(at, &now, &told).into_iter().filter(|l| size(&l.path).is_some_and(|s| s >= l.done.max(1))).map(|l| l.path));
        complete.extend(news.into_iter().filter(|t| t.ended >= began).map(|t| t.path));
        for path in complete.drain(..) {
            if let Some(g) = got(&path).filter(|_| watch.complete(&path.to_lowercase(), at)) {
                post(Event::Here(g));
            }
        }
        let going = watch.loads();
        if going != last {
            last.clone_from(&going);
            post(Event::Going(going));
        }
        // A browser that was not there before.
        if last.iter().any(|l| l.path.is_empty() && !l.waits) && found.elapsed().as_secs() >= NEW {
            (browsers, found) = (Browsers::find(), Instant::now());
        }

        let mut wait = vec![bell.handle()];
        wait.extend(ears.as_ref().map(|e| e.bell.handle()));
        if browses.load(SeqCst) {
            browsed = Some(Instant::now());
        }
        let woke = unsafe { WaitForMultipleObjects(&wait, false, patience(!last.is_empty(), browsed.map(|t| t.elapsed()), ears.is_none())) };
        if over.load(SeqCst) || woke == WAIT_FAILED {
            return;
        }
        match &mut ears {
            Some(e) if woke.0 == WAIT_OBJECT_0.0 + 1 => match e.heard() {
                Some(v) => {
                    for c in v {
                        match c {
                            Change::Name(from, to) => {
                                here.retain(|h| *h != from);
                                if watch.renamed(&from, &to) {
                                    complete.push(to);
                                } else if partial(&to) {
                                    here.push(to);
                                }
                            }
                            Change::New(p) if partial(&p) && !here.contains(&p) => here.push(p),
                            Change::New(_) => {}
                            Change::Gone(p) => here.retain(|h| *h != p),
                        }
                    }
                }
                None => here = parts(dir),
            },
            Some(_) => {}
            None => here = parts(dir),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobody_looks_while_nothing_can_begin() {
        let ago = |s| Some(Duration::from_secs(s));
        assert_eq!((patience(false, None, false), patience(false, ago(61), false)), (INFINITE, INFINITE));
        assert_eq!((patience(false, ago(0), false), patience(false, ago(59), false), patience(false, None, true)), (SELDOM, SELDOM, SELDOM));
        assert_eq!((patience(true, None, false), patience(true, ago(5), true)), (OFTEN, OFTEN));
    }
    use smooth_core::downloads::base;
    use std::sync::mpsc::{channel, Receiver};

    fn place(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sheer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn next(rx: &Receiver<Event>) -> Event {
        rx.recv_timeout(Duration::from_secs(5)).expect("something happens")
    }
    #[test]
    fn a_file_comes_in() {
        let dir = place("downloads");
        let file = |n: &str| dir.join(n);
        std::fs::write(file("old.zip.part"), b"half").unwrap();
        let (tx, rx) = channel();
        let f = follow(dir.clone(), Arc::new(move |e| drop(tx.send(e)))).unwrap();
        std::thread::sleep(Duration::from_millis(700));
        // Too quick to be seen on its way.
        std::fs::write(file("quick.pdf.crdownload"), b"all of it").unwrap();
        std::fs::rename(file("quick.pdf.crdownload"), file("quick.pdf")).unwrap();
        let here = loop {
            if let Event::Here(g) = next(&rx) {
                break g;
            }
        };
        assert_eq!((here.path.as_str(), here.size), (&*file("quick.pdf").to_string_lossy(), 9));
        // One that takes a while.
        std::fs::write(file("Unconfirmed 1234.crdownload"), vec![0; 1000]).unwrap();
        // It may be seen before anything is in it.
        let until = |done: u64| loop {
            match next(&rx) {
                Event::Going(v) if v.iter().any(|g| g.done == done) => break v,
                Event::Going(v) if v.iter().all(|g| g.done == 0) => {}
                e => panic!("{e:?} on the way to {done}"),
            }
        };
        let going = until(1000);
        assert_eq!((going.len(), base(&going[0].part), going[0].name.as_str(), going[0].done), (1, "Unconfirmed 1234.crdownload", "", 1000), "the old one does not get any further");
        std::fs::write(file("Unconfirmed 1234.crdownload"), vec![0; 5000]).unwrap();
        assert_eq!(until(5000).len(), 1);
        std::fs::rename(file("Unconfirmed 1234.crdownload"), file("film.mp4")).unwrap();
        let ends = [next(&rx), next(&rx)];
        assert!(ends.iter().any(|e| matches!(e, Event::Here(g) if g.path.ends_with("film.mp4") && g.size == 5000)) && ends.contains(&Event::Going(vec![])), "{ends:?}");
        // Nobody wants it any more.
        std::fs::write(file("b.iso.part"), b"x").unwrap();
        assert!(matches!(next(&rx), Event::Going(v) if v[0].name == "b.iso"));
        std::fs::remove_file(file("b.iso.part")).unwrap();
        assert_eq!(next(&rx), Event::Going(vec![]));
        drop(f);
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_err(), "and then it is quiet");
        // One of the others is still there, and what is known of this folder is not listed twice.
        let there = place("elsewhere").join("map.png");
        std::fs::write(&there, b"map").unwrap();
        let known = |p: &Path, at| Got { path: p.to_string_lossy().into(), size: 1, at, from: "example.org".into() };
        let all = recent(&dir, vec![known(&there, i64::MAX), known(&there.with_extension("gone"), 5), known(&file("film.mp4"), 6)], 9);
        let last: Vec<_> = all.iter().map(|g| base(&g.path)).collect();
        assert_eq!((last.len(), last[0], last.contains(&"film.mp4"), last.contains(&"quick.pdf")), (3, "map.png", true, true));
        assert_eq!((all[0].size, all[0].from.as_str(), recent(&dir, vec![], 1).len()), (3, "example.org", 1));
        let _ = (std::fs::remove_dir_all(&dir), std::fs::remove_dir_all(there.parent().unwrap()));
    }
    #[test]
    fn what_windows_says_of_a_folder() {
        let one = |next: u32, what: FILE_ACTION, name: &str| {
            let w: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let mut b = [next, what.0, w.len() as u32].iter().flat_map(|v| v.to_le_bytes()).chain(w).collect::<Vec<u8>>();
            b.resize(b.len().next_multiple_of(4), 0);
            b
        };
        let a = one(24, FILE_ACTION_RENAMED_OLD_NAME, "été.b");
        assert_eq!(a.len(), 24);
        let b = [a, one(20, FILE_ACTION_RENAMED_NEW_NAME, "abc"), one(0, FILE_ACTION_ADDED, "x")].concat();
        let dir = Path::new(r"C:\d");
        assert_eq!(changes(&b, dir), [Change::Name(r"C:\d\été.b".into(), r"C:\d\abc".into()), Change::New(r"C:\d\x".into())]);
        assert_eq!((changes(&b[..b.len() - 4], dir).len(), changes(&[], dir), changes(&[9; 13], dir)), (1, vec![], vec![]));
    }
}
