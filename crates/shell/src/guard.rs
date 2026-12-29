//! A second, tiny process that waits for the first one to end. However that happens, the
//! Windows taskbar and its mouse pointers come back.
use smooth_platform::{indicator, pointer, taskbar, util, wins};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;

/// How many times in a row it has crashed, for the next one and its guard.
const FELL: &str = "SHEER_FELL";
/// Crashes that are further apart have nothing to do with each other.
const ROW: Duration = Duration::from_secs(60 * 60);

/// Whether to start it again, and what the next one is told about how often it fell. Come back after a crash, but not in
/// circles, and not when somebody ended it on purpose. After the third in a row the taskbar stays with Windows.
fn again(code: u32, lived: Duration, fell: u32) -> Option<u32> {
    let crashed = code == PANIC || code >= 0xC000_0000;
    let row = if lived < ROW { fell + 1 } else { 1 };
    (crashed && row < 3).then_some(row)
}

/// Others that take the place of the taskbar: their file and their name. Two at once would pull at it, and at the keys,
/// from both sides, so as long as one of them runs this one only stands beside it.
const SAME_WORK: [(&str, &str); 2] = [("refract.exe", "Refract"), ("smooth.exe", "Smooth")];

/// The one of them that is running.
pub fn other() -> Option<&'static str> {
    others().map(|o| o.0)
}
/// The same, and its process.
pub fn others() -> Option<(&'static str, u32)> {
    let named = util::process(&SAME_WORK.map(|p| p.0)).map(|(i, pid)| (SAME_WORK[i].1, pid));
    named.or_else(|| crate::heir::running().map(|pid| (crate::heir::WAS, pid)))
}
/// Come back when this process is over, however long that takes. `false`: it does not let itself be watched.
pub fn outlast(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return false };
        let over = WaitForSingleObject(p, INFINITE) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        over
    }
}
/// Put everything back at the end, without waiting for Explorer longer than that. What another program has taken over in the
/// meantime is not touched: the guard gives it back once that one has ended too.
pub fn give_back(time: Duration) {
    pointer::give_back();
    indicator::restore();
    if other().is_none() {
        taskbar::give_back(time);
    }
}
/// Everything this program has changed about Windows, for good and from any process. What is maximised takes the room there is then.
pub fn restore() {
    pointer::restore();
    indicator::restore();
    let rooms = taskbar::hidden().then(taskbar::Rooms::now);
    taskbar::restore();
    if let Some(rooms) = rooms {
        rooms.follow_soon();
    }
}

fn spawn(how: &str, pid: u32, trial: bool, fell: u32) {
    if let Ok(exe) = std::env::current_exe() {
        // Its own process group, so closing a console does not take it along.
        let _ = Command::new(exe).args([how, &pid.to_string()]).args(trial.then_some("--try")).env(FELL, fell.to_string()).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
/// Whether a guard has started this one. If a copy is there already, nobody asked for a second one, or for its settings: an update
/// ends the old version, and its guard may take that for a crash.
pub fn sent() -> bool {
    std::env::var_os(FELL).is_some()
}
/// How often it has fallen, as whoever started this process says.
fn fell() -> u32 {
    std::env::var(FELL).ok().and_then(|n| n.parse().ok()).unwrap_or(0)
}
/// `trial`: how this one was started, in case it has to be started again.
///
/// Somebody may end the guard, which looks like a second copy that nobody needs. So this one looks after it as well: a thread
/// that sleeps until the guard is gone, and then starts another one.
pub fn start(trial: bool) {
    let (me, fell) = (std::process::id(), fell());
    // Nobody else who is started from here has to know.
    std::env::remove_var(FELL);
    util::thread("guard", move || {
        // Where something ends each of them at once there is no use in going on.
        for _ in 0..20 {
            spawn("--guard", me, trial, fell);
            // It takes a moment to get there.
            let Some(post) = (0..100).find_map(|n| {
                std::thread::sleep(Duration::from_millis(if n == 0 { 0 } else { 100 }));
                unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &post(me)) }.ok()
            }) else {
                return;
            };
            unsafe {
                WaitForSingleObject(post, INFINITE);
                let _ = CloseHandle(post);
            }
        }
    });
}
/// Held by the guard of this process, for as long as it is there.
fn post(pid: u32) -> HSTRING {
    HSTRING::from(format!("Local\\SheerGuard-{pid}"))
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32, trial: bool) {
    spawn("--watch", pid, trial, fell());
}

/// Wait until it has ended: what it says at the end, and for how long it was watched.
fn outlive(pid: u32) -> (u32, Duration) {
    unsafe {
        // It may have ended before anybody could look. Then nobody knows how, but there is still something to put back.
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (0, Duration::ZERO) };
        // Holds almost nothing in memory while it waits.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let since = Instant::now();
        WaitForSingleObject(p, INFINITE);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, since.elapsed())
    }
}
/// The guard itself.
pub fn watch(pid: u32, trial: bool) {
    // `taskkill /F /IM sheer.exe` ends the one it watches and leaves this one, which then has the taskbar to give back.
    util::stays();
    // Kept until this process ends.
    let _post = unsafe { CreateMutexW(None, true, &post(pid)) };
    let (code, lived) = outlive(pid);
    let second = Duration::from_secs(1);
    // The next copy may be there already, or come at any time. It looks after all this itself.
    let put_back = || {
        if running() {
            return;
        }
        if other().is_none() {
            restore();
        } else {
            pointer::restore();
            indicator::restore();
        }
        std::thread::sleep(second * 2);
        if !running() && other().is_none() {
            taskbar::settle();
        }
    };
    // It may have shown a window behind the others at that moment. Whoever quits ends that before.
    if (code != 0 || lived.is_zero()) && !running() {
        wins::peek(None);
    }
    put_back();
    if let (Some(fell), false, Ok(exe)) = (again(code, lived, fell()), running(), std::env::current_exe()) {
        // The next one looks after the taskbar. Where there is none, this one goes on.
        if Command::new(exe).args(trial.then_some("--try")).env(FELL, fell.to_string()).spawn().is_ok() {
            return;
        }
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back,
    // unless another copy has taken over. If another program has it, that may take as long as it likes.
    let (mut tries, mut calm) = (0, 0);
    while tries < 600 && taskbar::hidden() && !running() {
        std::thread::sleep(second);
        if other().is_some() || calm > 0 && wins::fullscreen(wins::foreground()).is_some() {
            // Once it is gone it may only be starting again, or make room for a game.
            (tries, calm) = (0, 5);
            continue;
        }
        tries += 1;
        if tries >= calm {
            put_back();
        }
    }
}

/// Each data folder has its own instance.
fn name() -> HSTRING {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    HSTRING::from(format!("Local\\SheerShell-{id:016x}"))
}
fn running() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name()).map(|m| CloseHandle(m)).is_ok() }
}
/// `true` when this is the only instance using this data folder.
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name()) else { return false };
        // Kept open until the process ends, but not if it belongs to somebody else: it would outlive them.
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
/// Wait until nobody holds the mutex of this name any more, but not for longer than that.
pub fn left(name: &HSTRING, time: Duration) {
    unsafe {
        if let Ok(m) = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, name) {
            WaitForSingleObject(m, time.as_millis() as u32);
            let _ = CloseHandle(m);
        }
    }
}
/// Wait for a process to end, but not for longer than that.
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_comes_back_but_not_in_circles() {
        let after = |code, seconds, fell| again(code, Duration::from_secs(seconds), fell);
        // One bad moment, however soon after the start, and what crashes again and again stays away.
        for seconds in [3, 61, 3000] {
            assert_eq!([after(PANIC, seconds, 0), after(0xC000_0005, seconds, 1), after(PANIC, seconds, 2)], [Some(1), Some(2), None]);
        }
        // It went well for long, so that counts from the beginning again.
        assert_eq!(after(PANIC, 86_400, 2), Some(1));
        for code in [0, 1, 2, 0x4001_0004] {
            assert!((0..5).all(|n| after(code, 3600, n).is_none()), "ended on purpose");
        }
    }
}
