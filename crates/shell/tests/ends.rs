//! The program as others start it, from its first moment to its last.
#![cfg(windows)]
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

/// It has its own folder for its data, and leaves the keys and the taskbar alone.
fn sheer(home: &Path, args: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_sheer")).args(args).env("SHEER_HOME", home).env("SHEER_TEST", "1").spawn().unwrap()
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
        let end = sheer(&dir, &["--render", view, to.to_str().unwrap()]).wait().unwrap();
        assert!(to.metadata().is_ok_and(|f| f.len() > 1000), "{view} is painted");
        assert_eq!(end.code(), Some(0), "{view}: {end}");
    }
    let _ = std::fs::remove_dir_all(dir);
}
/// Whoever quits it wants it gone. Its guard starts it again after a crash, and a crash at the very end is one too.
#[test]
fn quitting_ends_well() {
    let dir = folder("quits");
    let mut it = sheer(&dir, &["--try"]);
    let since = Instant::now();
    // Not before it has painted something.
    std::thread::sleep(Duration::from_secs(8));
    let end = loop {
        if let Some(end) = it.try_wait().unwrap() {
            break end;
        }
        assert!(since.elapsed() < Duration::from_secs(60), "it does not end");
        sheer(&dir, &["--quit"]).wait().unwrap();
        std::thread::sleep(Duration::from_millis(500));
    };
    assert_eq!(end.code(), Some(0), "{end}");
    let _ = std::fs::remove_dir_all(dir);
}
