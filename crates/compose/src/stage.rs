//! For tests. The program paints on one thread, which looks at its messages between two events and is there until the end. A test has a
//! thread for itself that does neither: nothing of what it changes is ever sent to the screen, and what is still on its way then is let go
//! of while Windows takes the thread apart, where nobody may wait for anybody. So whatever needs the compositor happens here, on one
//! thread, one after the other.
use crate::Gfx;
use std::cell::RefCell;
use std::panic::{catch_unwind, resume_unwind, set_hook, take_hook, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Act = Box<dyn FnOnce() + Send>;

/// Most take less than a second, and the longest about a minute. One that is not over by then never will be.
const LONG: Duration = Duration::from_secs(600);
/// That has happened, and nobody else has a turn any more.
static STUCK: AtomicBool = AtomicBool::new(false);
/// What the thread is doing, for whoever never hears of it again.
static DOES: Mutex<String> = Mutex::new(String::new());
thread_local!(static SAID: RefCell<String> = const { RefCell::new(String::new()) });
static STAGE: LazyLock<Sender<Act>> = LazyLock::new(|| {
    let (send, acts) = channel();
    // What a test says when it fails is looked for on its own thread.
    let others = take_hook();
    set_hook(Box::new(move |p| {
        let _ = SAID.try_with(|s| s.replace(p.to_string()));
        others(p);
    }));
    std::thread::Builder::new().name("stage".into()).spawn(move || stay(acts)).unwrap();
    send
});

fn stay(acts: Receiver<Act>) {
    // As the program gets ready.
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.unwrap();
    let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
    std::mem::forget(unsafe { CreateDispatcherQueueController(queue) }.unwrap());
    loop {
        match acts.recv_timeout(Duration::from_millis(5)) {
            Ok(act) => act(),
            Err(RecvTimeoutError::Timeout) => breathe(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

pub fn does(what: &str) {
    *DOES.lock().unwrap() = what.into();
}

/// A test that needs the compositor. It has one for itself.
pub fn play(act: impl FnOnce(&Rc<Gfx>) + Send + 'static) {
    let (tell, told) = channel();
    let turn = move || {
        let _ = tell.send(None);
        let end = catch_unwind(AssertUnwindSafe(|| {
            does("makes a compositor");
            let gfx = Gfx::new().unwrap();
            does("is in the test");
            act(&gfx);
            does("lets go of the compositor");
        }));
        does("looks at its messages");
        breathe();
        let _ = tell.send(Some(end.map_err(|e| (e, SAID.take()))));
    };
    STAGE.send(Box::new(turn)).unwrap();
    loop {
        match told.recv_timeout(Duration::from_secs(1)) {
            Ok(_) => break,
            Err(e) => assert!(e == RecvTimeoutError::Timeout && !STUCK.load(Relaxed), "nobody has a turn any more: see what the others say"),
        }
    }
    match told.recv_timeout(LONG) {
        Ok(Some(Ok(()))) => {}
        Ok(Some(Err((e, said)))) => {
            eprintln!("{said}");
            resume_unwind(e)
        }
        _ => {
            STUCK.store(true, Relaxed);
            let does = DOES.lock().unwrap();
            panic!("it is not over after {} seconds: its thread still {does}", LONG.as_secs())
        }
    }
}
/// What the program does between two events: what was changed is sent to the screen, and what has gone is let go of. The compositor does that
/// from inside `GetMessageW`, once there is nothing else to do, and not while others look whether there is something. So this waits a moment.
pub fn breathe() {
    let mut m = MSG::default();
    rest();
    unsafe {
        let soon = SetTimer(None, 0, 1, None);
        if soon != 0 {
            let _ = GetMessageW(&mut m, None, 0, 0);
            let _ = (KillTimer(None, soon), TranslateMessage(&m));
            DispatchMessageW(&m);
        }
    }
    rest();
}
/// Whatever has come in. If there is always something, it does not go on for ever.
fn rest() {
    let mut m = MSG::default();
    for _ in 0..10_000 {
        unsafe {
            if !PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                break;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// Many come at once, some take longer, and some fall. Each has the thread for itself, and hears of its own end only.
    #[test]
    fn everybody_has_a_turn() {
        static ON: AtomicUsize = AtomicUsize::new(0);
        let one = |n: u64| {
            let end = catch_unwind(|| {
                play(move |_| {
                    assert_eq!((ON.fetch_add(1, Relaxed), std::thread::current().name()), (0, Some("stage")));
                    std::thread::sleep(Duration::from_millis(n % 3 * 4));
                    ON.fetch_sub(1, Relaxed);
                    assert!(n % 4 > 0, "{n} falls");
                })
            });
            let said = end.err().map(|e| *e.downcast::<String>().unwrap());
            assert_eq!(said, (n % 4 == 0).then(|| format!("{n} falls")));
        };
        std::thread::scope(|s| (0..12).for_each(|n| drop(s.spawn(move || one(n)))));
    }
}
