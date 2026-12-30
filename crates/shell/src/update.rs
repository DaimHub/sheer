//! Updating. The new version is fetched, checked and tried before anything is replaced. The old file
//! stays next to it, and that old program watches over the first seconds of the new one: if it does not
//! start, everything goes back to how it was. A copy of another version that was started by hand takes over in the same way.
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Memory, Release, Version, LARGEST};
use smooth_core::store;
use smooth_platform::util::{process_path, sha256, thread};
use smooth_platform::web;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// The files next to the program that updating needs: the one to come and the one before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// Once the new one has shown that it works. The one before stays beside it under its number, for whoever wants it back.
pub fn clean() {
    let exe = exe();
    let _ = std::fs::remove_file(new(&exe));
    if old(&exe).exists() {
        thread("clean", move || put_aside(&old(&exe), which(&old(&exe))));
    }
}
fn put_aside(old: &Path, version: Option<Version>) {
    let kept = version.map(|n| old.with_file_name(format!("sheer-{n}.exe"))).filter(|p| !p.exists());
    if kept.is_none_or(|p| std::fs::rename(old, p).is_err()) {
        let _ = std::fs::remove_file(old);
    }
}
/// All that updating has left next to this program.
pub fn clean_beside(exe: &Path) {
    let before = exe.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| numbered(p));
    for f in before.chain([new(exe), old(exe)]) {
        let _ = std::fs::remove_file(f);
    }
}

/// Ask the repository `repo` for its newest release.
pub fn look(link: &Link, repo: &'static str) {
    let link = link.clone();
    thread("update", move || {
        link.send(Msg::Release(match web::get(&format!("https://api.github.com/repos/{repo}/releases/latest")) {
            Ok(t) => release::read(&t, repo).map_or(Answer::Nothing, Answer::Newest),
            Err(e) if web::missing(&e) => Answer::Nothing,
            Err(_) => Answer::Silence,
        }));
    });
}

/// Fetch it and put it in place. When that has worked, this program only has to end.
pub fn fetch(link: &Link, r: Release, trial: bool) {
    let link = link.clone();
    thread("update", move || {
        let done = bytes(&link, &r).and_then(|b| replace(&exe(), &b, &r, trial));
        link.send(Msg::Updated(done));
    });
}
fn bytes(link: &Link, r: &Release) -> Result<Vec<u8>, String> {
    let mut told = 0;
    let part = |n: usize| {
        let p = (n as u64 * 100 / r.size.max(1)).min(100);
        if p >= told + 2 {
            told = p;
            link.send(Msg::Fetched(p as f32 / 100.0));
        }
    };
    let b = web::fetch(&r.url, LARGEST as usize, part).map_err(|e| e.message())?;
    if b.len() as u64 != r.size || sha256(&b) != r.sum {
        return Err(tr("What arrived is not what was published").into());
    }
    Ok(b)
}

fn replace(exe: &Path, bytes: &[u8], r: &Release, trial: bool) -> Result<(), String> {
    let new = new(exe);
    let write = || {
        use std::io::Write;
        let mut f = std::fs::File::create(&new)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    // A folder that belongs to administrators, for example.
    write().map_err(|e| format!("{} {e}", tr("Sheer cannot change its own file:")))?;
    if which(&new) != Some(r.version) {
        let _ = std::fs::remove_file(&new);
        return Err(tr("The new version does not start on this computer").into());
    }
    swap(exe, exe, std::process::id(), &r.version.to_string(), trial)
}
/// The new file takes the name of the program. The one that is running, from the file `was`, is waited for by that old file, which
/// then starts the new one.
fn swap(exe: &Path, was: &Path, running: u32, version: &str, trial: bool) -> Result<(), String> {
    let (new, old) = (new(exe), old(exe));
    make_room(&old, Duration::from_secs(30), which);
    trade([was, &old], [&new, exe], patiently).map_err(|e| format!("{} {e}", tr("Sheer cannot change its own file:")))?;
    let mut c = Command::new(&old);
    c.args(["--handover", &running.to_string(), version]).args(trial.then_some("--try"));
    c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop).map_err(|e| {
        let _ = trade([exe, &new], [&old, was], patiently);
        e.to_string()
    })
}
/// One program goes from its place, and then another one comes to its own. Windows starts what has the name it knows, so that name
/// must never be left without a program: if the second cannot come, the first is back where it was.
fn trade([was, aside]: [&Path; 2], [next, to]: [&Path; 2], mut go: impl FnMut(&Path, &Path) -> std::io::Result<()>) -> std::io::Result<()> {
    go(was, aside)?;
    go(next, to).inspect_err(|_| {
        if go(aside, was).is_err() {
            // What cannot be moved can still be read.
            let _ = std::fs::copy(aside, was);
        }
    })
}
/// Windows lets a program that is running be renamed, but not overwritten. Whoever looks for viruses may hold it for a moment.
fn patiently(from: &Path, to: &Path) -> std::io::Result<()> {
    let since = Instant::now();
    loop {
        match std::fs::rename(from, to) {
            Err(_) if from.exists() && since.elapsed() < Duration::from_secs(3) => std::thread::sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
}

/// Which one of ours it is, by what it answers to `--version`.
fn version(said: &str) -> Option<Version> {
    Version::parse(said.strip_prefix(smooth_core::APP)?.strip_prefix(' ')?.split_whitespace().next()?)
}
fn which(exe: &Path) -> Option<Version> {
    says(exe).and_then(|s| version(&s))
}
/// A version that is put beside another one, like `sheer-1.0.0.exe`.
fn numbered(exe: &Path) -> bool {
    let name = exe.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    name.strip_prefix("sheer-").and_then(|n| n.strip_suffix(".exe")).is_some_and(|n| Version::parse(n).is_some())
}
/// What the program in this file should be called. It has a number only because the name is taken.
fn proper(exe: &Path) -> PathBuf {
    if numbered(exe) {
        exe.with_file_name("sheer.exe")
    } else {
        exe.into()
    }
}
/// Whoever starts another version while one is running wants that one, be it newer or older. So it moves to where the other is, where
/// Windows looks for it at the next start, and the other makes way. `true`: that goes on without this process.
pub fn take_over(trial: bool) -> bool {
    let me = exe();
    let Some((pid, there)) = win::running().and_then(|pid| Some((pid, PathBuf::from(process_path(pid)?)))) else { return false };
    if there == me || which(&there).is_none_or(|v| v == Version::own()) {
        return false;
    }
    let exe = proper(&there);
    let new = new(&exe);
    // It cannot move to another disk while it is running, but it can be copied there.
    let moved = std::fs::rename(&me, &new).or_else(|_| std::fs::copy(&me, &new).map(drop)).is_ok();
    let swapped = moved && swap(&exe, &there, pid, &Version::own().to_string(), trial).is_ok();
    if moved && !swapped && (me.exists() || std::fs::rename(&new, &me).is_err()) {
        let _ = std::fs::remove_file(&new);
    }
    win::call(win::Call::Quit);
    // Where nothing can be moved, this one goes on from its own place.
    swapped || !guard::ended(pid, Duration::from_secs(10))
}
/// Right after an update the program before it still watches over this one, and Windows keeps the file of whatever is running.
/// It gets its number here if another one follows at once, before the one between them has come to it.
fn make_room(old: &Path, time: Duration, which: impl Fn(&Path) -> Option<Version>) {
    let since = Instant::now();
    while old.exists() && since.elapsed() < time {
        // Nobody may write to a program that is running.
        if std::fs::OpenOptions::new().write(true).open(old).is_ok() {
            put_aside(old, which(old));
        }
        if old.exists() {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}
/// What a program answers to `--version`, if it does so within a moment.
fn says(exe: &Path) -> Option<String> {
    let mut p = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    // Whoever looks for viruses wants to see a new program first, and may take a while.
    let end = wait(&mut p, Duration::from_secs(20));
    if end.is_none() {
        let _ = p.kill();
    }
    let out = p.wait_with_output().ok()?;
    end.filter(|ok| *ok).map(|_| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
/// `Some(true)`: it has ended well. `None`: it is still running after that time.
fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The old program, started under its new name: wait for the running copy to end, start the new one,
/// and take its place again if it ends badly or never gets anywhere.
pub fn hand_over(pid: u32, version: &str, args: &[String]) {
    if !guard::ended(pid, Duration::from_secs(20)) {
        smooth_platform::wins::end(pid);
        // The new one would find it still there, and leave again.
        guard::ended(pid, Duration::from_secs(10));
    }
    let me = exe();
    // sheer.old.exe → sheer.exe
    let exe = me.with_extension("").with_extension("exe");
    if exe == me {
        return;
    }
    let start = |exe: &Path| Command::new(exe).args(args).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    let ok = start(&exe).is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(20)) {
        // Somebody may have closed it already.
        Some(ok) => ok,
        None if win::there() => true,
        None => {
            let _ = p.kill();
            wait(&mut p, Duration::from_secs(10));
            false
        }
    });
    if ok {
        return;
    }
    // Its guard may still be busy with the taskbar, so the file can be renamed but not deleted.
    let _ = std::fs::remove_file(new(&exe));
    let back = trade([&exe, &new(&exe)], [&me, &exe], patiently).is_ok();
    let mut m: Memory = store::load(&memory_file());
    m.failed = version.into();
    let _ = store::save(&memory_file(), &m);
    // Where its name cannot be had again, this one goes on from its own file.
    let _ = start(if back { &exe } else { &me });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_our_own_programs_have_a_version() {
        assert_eq!(version("Sheer 1.2.0 (Smooth 0.6.0)"), Some(Version(1, 2, 0)));
        assert_eq!(version(&smooth_core::says()), Some(Version::own()), "what this one says about itself");
        for other in ["Smooth 0.6.0", "smooth 1.2.0", "", "1.2.0", "Sheer", "Sheer x", "Sheer 8 (Smooth 0.6.0)", "Sheers 1.2.0"] {
            assert_eq!(version(other), None, "{other}");
        }
    }
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\sheer.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\sheer.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
        assert_eq!(proper(&exe.with_file_name("Sheer-1.12.0.exe")), exe);
        for name in ["sheer.exe", "sheer-test.exe", "sheer-12.exe", "bar-1.0.0.exe"] {
            assert_eq!(proper(&exe.with_file_name(name)), exe.with_file_name(name));
        }
    }
    #[test]
    fn the_one_before_stays_under_its_number() {
        let dir = std::env::temp_dir().join(format!("sheer-aside-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("sheer.exe");
        let names = || {
            let mut n: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
            n.sort();
            n
        };
        for f in ["sheer.exe", "sheer-notes.exe", "sheer-0.7.0.txt"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        // Twice the same, and something that does not say what it is.
        for (version, n) in [(Some(Version(0, 8, 0)), 4), (Some(Version(0, 8, 0)), 4), (None, 4), (Some(Version(0, 9, 1)), 5)] {
            std::fs::write(old(&exe), "the one before").unwrap();
            put_aside(&old(&exe), version);
            assert!(!old(&exe).exists() && names().len() == n, "{version:?}: {:?}", names());
        }
        assert_eq!(std::fs::read_to_string(dir.join("sheer-0.8.0.exe")).unwrap(), "the one before");
        std::fs::write(new(&exe), "x").unwrap();
        clean_beside(&exe);
        assert_eq!(names(), ["sheer-0.7.0.txt", "sheer-notes.exe", "sheer.exe"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Two updates in a row: the second one waits for the watch of the first to end.
    #[test]
    fn waits_for_a_file_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("sheer-room-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("sheer.old.exe");
        std::fs::write(&old, "the one before").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&old).unwrap();
        make_room(&old, Duration::from_millis(100), |_| Some(Version(0, 8, 0)));
        assert!(old.exists());
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        make_room(&old, Duration::from_secs(20), |_| Some(Version(0, 8, 0)));
        assert!(!old.exists());
        t.join().unwrap();
        // It is not lost because the next one comes so soon, and something that is not ours does not stay in the way.
        assert_eq!(std::fs::read_to_string(dir.join("sheer-0.8.0.exe")).unwrap(), "the one before");
        std::fs::write(&old, "what else").unwrap();
        make_room(&old, Duration::from_secs(20), |_| None);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Whatever goes wrong, and however often: there is a program under the name that Windows starts, and none is lost.
    #[test]
    fn there_is_always_a_program_to_start() {
        let dir = std::env::temp_dir().join(format!("sheer-trade-{}", std::process::id()));
        // Each step in turn, once more with everything that may follow it, for an update and for one that is taken back.
        for (round, fails) in (0..16u32).chain(0..16).enumerate() {
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join("sheer.exe");
            let (aside, next) = if round < 16 { (old(&exe), new(&exe)) } else { (new(&exe), old(&exe)) };
            std::fs::write(&exe, "was").unwrap();
            std::fs::write(&next, "next").unwrap();
            let mut step = 0;
            let done = trade([&exe, &aside], [&next, &exe], |from, to| {
                step += 1;
                if fails >> (step - 1) & 1 == 1 {
                    return Err(std::io::ErrorKind::PermissionDenied.into());
                }
                std::fs::rename(from, to)
            });
            let holds = |f: &Path| std::fs::read_to_string(f).unwrap_or_default();
            assert_eq!(done.is_ok(), fails & 3 == 0);
            if done.is_ok() {
                assert_eq!((holds(&exe), holds(&aside)), ("next".into(), "was".into()));
            } else {
                assert_eq!((holds(&exe), holds(&next)), ("was".into(), "next".into()), "{fails:04b}");
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_file_that_is_held_for_a_moment_is_moved_after_that() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("sheer-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (from, to) = (dir.join("sheer.new.exe"), dir.join("sheer.exe"));
        std::fs::write(&from, "next").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&from).unwrap();
        assert!(std::fs::rename(&from, &to).is_err());
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        assert!(patiently(&from, &to).is_ok() && to.exists());
        t.join().unwrap();
        // What is not there is not waited for.
        let since = Instant::now();
        assert!(patiently(&from, &to).is_err() && since.elapsed() < Duration::from_secs(1));
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Something that is not the program must leave the running one alone.
    #[test]
    fn a_wrong_file_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("smooth-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("sheer.exe");
        std::fs::write(&exe, "the old one").unwrap();
        let r = Release { version: release::Version(9, 9, 9), notes: vec![], url: String::new(), size: 0, sum: String::new(), page: String::new() };
        assert!(replace(&exe, b"not a program", &r, false).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "the old one");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
