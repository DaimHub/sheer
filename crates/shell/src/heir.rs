//! Until version 1.0 this program had another name, and with it another folder, other entries in the registry and in the vault.
//! Whoever used it then finds everything as it was: at its first start this one asks the other to end, and copies what it had.
//! Nothing of the other is changed but its start with Windows, which this one takes over, so it can still be used.
use crate::{guard, install};
use smooth_platform::{util, vault};
use std::path::Path;
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How it was called. This is not a place for the name of today.
pub const WAS: &str = "Plinthe";
/// The window of it that hears about the system, and what it can be asked.
const HOST: PCWSTR = w!("PlintheShellHost");
const CALL: PCWSTR = w!("PlintheShellCall");
/// `win::Call::Quit`, as it was then.
const QUIT: usize = 2;
/// What belongs to one run or one file of the program, and not to its user.
const NOT: [&str; 4] = ["taskbar.txt", "pointers.json", "update.json", "crash.txt"];

/// Its window, if it runs with that folder. One that was started to try something has another.
fn window(theirs: &Path) -> Option<(HWND, u32)> {
    let h = unsafe { FindWindowW(HOST, &HSTRING::from(theirs)) }.ok()?;
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    (pid != 0).then_some((h, pid))
}
/// The one that is running now.
pub fn running() -> Option<u32> {
    window(&util::data_dir().with_file_name(WAS)).map(|w| w.1)
}
/// Ask it to end, and wait until its guard has given everything back.
fn quit(theirs: &Path) {
    let Some((h, pid)) = window(theirs) else { return };
    unsafe {
        let _ = PostMessageW(Some(h), RegisterWindowMessageW(CALL), WPARAM(QUIT), LPARAM(0));
    }
    if guard::ended(pid, Duration::from_secs(10)) {
        guard::left(&HSTRING::from(format!("Local\\{WAS}Guard-{pid}")), Duration::from_secs(8));
    }
}

/// Called before anything of this program is read. It does something only once: when there is nothing of its own yet.
pub fn succeed() {
    // A folder chosen by a variable is meant to begin empty.
    if std::env::var_os("SHEER_HOME").is_some() {
        return;
    }
    let ours = util::data_dir();
    let theirs = ours.with_file_name(WAS);
    if theirs == ours || ours.join("config.toml").exists() || !theirs.join("config.toml").is_file() {
        return;
    }
    quit(&theirs);
    if take(&theirs, &ours).is_ok() {
        vault::adopt(WAS);
        install::succeed(WAS);
    }
}

/// Copy its folder. The settings come last: without them the next start tries it again.
fn take(theirs: &Path, ours: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(ours)?;
    let moved = |text: String| {
        // Pictures and files that are kept in that folder are named with their whole path.
        let (a, b) = (theirs.to_string_lossy(), ours.to_string_lossy());
        let twice = |s: &str| s.replace('\\', "\\\\");
        text.replace(&twice(&a), &twice(&b)).replace(&*a, &b)
    };
    for f in std::fs::read_dir(theirs)?.flatten() {
        let name = f.file_name();
        let (from, to) = (f.path(), ours.join(&name));
        let name = name.to_string_lossy();
        if NOT.contains(&&*name) || name == "config.toml" {
            continue;
        }
        if from.is_dir() {
            all(&from, &to)?;
        } else if let Some(text) = std::fs::read_to_string(&from).ok().filter(|_| name.ends_with(".json")) {
            std::fs::write(to, moved(text))?;
        } else {
            std::fs::copy(from, to)?;
        }
    }
    // Told as what it is: a newer version of the same program.
    std::fs::write(ours.join("update.json"), r#"{"ran":"0.0.0"}"#)?;
    let config = moved(std::fs::read_to_string(theirs.join("config.toml"))?);
    // That was the mark of the program it comes from, and what everybody had who had chosen nothing.
    std::fs::write(ours.join("config.toml"), config.replace("start_sign = \"drops\"", "start_sign = \"mark\""))
}
fn all(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)?.flatten() {
        let to = to.join(f.file_name());
        if f.path().is_dir() {
            all(&f.path(), &to)?;
        } else {
            std::fs::copy(f.path(), to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everything_of_the_user_comes_along() {
        let dir = std::env::temp_dir().join(format!("heir-{}", std::process::id()));
        let (theirs, ours) = (dir.join("Before"), dir.join("Now"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(theirs.join("stash").join("deep")).unwrap();
        let (a, b) = (theirs.to_string_lossy().into_owned(), ours.to_string_lossy().into_owned());
        let twice = |s: &str| s.replace('\\', "\\\\");
        let put = |name: &str, text: &str| std::fs::write(theirs.join(name), text).unwrap();
        let get = |name: &str| std::fs::read_to_string(ours.join(name)).ok();
        put("config.toml", &format!("[bar]\nstart_sign = \"drops\"\nicons = \"{}\"\n", twice(&a)));
        put("stash.json", &format!("[\"{}\\\\stash\\\\x.txt\", \"C:\\\\Else\"]", twice(&a)));
        put("claude-line.txt", "say hello");
        std::fs::write(theirs.join("stash").join("deep").join("x.bin"), [0, 159, 146]).unwrap();
        NOT.iter().for_each(|n| put(n, "{}"));
        take(&theirs, &ours).unwrap();
        assert_eq!(get("config.toml").unwrap(), format!("[bar]\nstart_sign = \"mark\"\nicons = \"{}\"\n", twice(&b)));
        assert_eq!(get("stash.json").unwrap(), format!("[\"{}\\\\stash\\\\x.txt\", \"C:\\\\Else\"]", twice(&b)));
        assert_eq!(get("claude-line.txt").as_deref(), Some("say hello"));
        assert_eq!(std::fs::read(ours.join("stash").join("deep").join("x.bin")).unwrap(), [0, 159, 146]);
        for n in NOT {
            assert_eq!(get(n).is_some(), n == "update.json", "{n}");
        }
        assert_eq!(std::fs::read_to_string(theirs.join("update.json")).unwrap(), "{}", "the other stays as it was");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
