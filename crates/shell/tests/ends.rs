//! The program as others start it, from its first moment to its last.
#![cfg(windows)]
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, PostThreadMessageW, WM_QUIT};

/// A copy that is gone when the test is over, however that ends. Otherwise whoever reads what the tests say waits for it as well.
struct Copy(Child);
impl Copy {
    /// `None`: it goes on and on.
    fn end(mut self) -> Option<ExitStatus> {
        (0..1200).find_map(|_| {
            std::thread::sleep(Duration::from_millis(100));
            self.0.try_wait().unwrap()
        })
    }
}
impl Drop for Copy {
    fn drop(&mut self) {
        let _ = (self.0.kill(), self.0.wait());
    }
}
/// It has its own folder for its data, and leaves the keys and the taskbar alone.
fn sheer(home: &Path, args: &[&str]) -> Copy {
    Copy(Command::new(env!("CARGO_BIN_EXE_sheer")).args(args).env("SHEER_HOME", home).env("SHEER_TEST", "1").spawn().unwrap())
}
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheer-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The mark of the app and the weather are pictures that are kept until the end. Letting them go there was a crash, after all was
/// written.
#[test]
fn painting_ends_well() {
    let dir = folder("paints");
    for view in ["bar", "start", "home", "settings-about", "notes"] {
        let to = dir.join(format!("{view}.png"));
        let end = sheer(&dir, &["--render", view, to.to_str().unwrap()]).end().unwrap_or_else(|| panic!("{view} is never done"));
        assert!(to.metadata().is_ok_and(|f| f.len() > 1000), "{view} is painted");
        assert_eq!(end.code(), Some(0), "{view}: {end}");
    }
    let _ = std::fs::remove_dir_all(dir);
}
/// The thread that has its windows, as soon as it has some.
fn thread(pid: u32) -> Option<u32> {
    let mut last = None;
    loop {
        last = Some(unsafe { FindWindowExW(None, last, w!("SheerShellHost"), None) }.ok()?);
        let mut owner = 0;
        let thread = unsafe { GetWindowThreadProcessId(last?, Some(&mut owner)) };
        if owner == pid {
            return Some(thread);
        }
    }
}
/// Whoever quits it wants it gone. Its guard starts it again after a crash, and a crash at the very end is one too. Nobody else ends it
/// without a word.
#[test]
fn quitting_ends_well() {
    let dir = folder("quits");
    let mut it = sheer(&dir, &["--try"]);
    // A computer that has much else to do starts it late.
    let hears = (0..600).find_map(|_| {
        std::thread::sleep(Duration::from_millis(100));
        thread(it.0.id())
    });
    let hears = hears.expect("it hears about the system");
    // Not before it has painted something.
    std::thread::sleep(Duration::from_secs(8));
    let since = Instant::now();
    for _ in 0..3 {
        // Any program can send this to any thread, and may mean another one.
        unsafe { PostThreadMessageW(hears, WM_QUIT, WPARAM(0), LPARAM(0)) }.unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(it.0.try_wait().unwrap().is_none(), "it was not asked");
    }
    assert!(!dir.join("ends.txt").exists());
    let end = loop {
        if let Some(end) = it.0.try_wait().unwrap() {
            break end;
        }
        assert!(since.elapsed() < Duration::from_secs(60), "it does not end");
        sheer(&dir, &["--quit"]).end().expect("asking for it does not take long");
        std::thread::sleep(Duration::from_millis(500));
    };
    assert_eq!(end.code(), Some(0), "{end}");
    let said = std::fs::read_to_string(dir.join("ends.txt")).unwrap();
    assert!(said.lines().count() == 1 && said.contains("asked to by another copy"), "{said}");
    let _ = std::fs::remove_dir_all(dir);
}
