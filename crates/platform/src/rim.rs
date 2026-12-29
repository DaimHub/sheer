//! Holds the pointer at an edge between two screens, as `core/rim.rs` says. Windows asks before every step of the pointer, but
//! only while there is such an edge: the rest of the time nobody listens.
use smooth_core::rim::{Held, Rim};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::sync::Mutex;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The edges as they are wanted, for the thread with the hook to fetch.
static WANTED: Mutex<Vec<Rim>> = Mutex::new(vec![]);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// There are other edges, or the hook has to be put there again.
const AGAIN: u32 = WM_APP + 1;

struct Mine {
    rims: Vec<Rim>,
    held: Held,
    began: Instant,
}
thread_local! {
    static MINE: RefCell<Option<Mine>> = const { RefCell::new(None) };
}

/// Pens and fingers say where they are, and cannot be held back.
fn points(m: &MSLLHOOKSTRUCT) -> bool {
    m.dwExtraInfo & 0xffff_ff00 == 0xff51_5700
}
/// Whether nothing may be held now: something is being dragged, or a program keeps the pointer to itself.
fn busy() -> bool {
    let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().any(down) || confined()
}
/// Whether a program has locked the pointer into a part of the desktop.
pub fn confined() -> bool {
    unsafe {
        let mut r = RECT::default();
        GetClipCursor(&mut r).is_ok() && (r.right - r.left < GetSystemMetrics(SM_CXVIRTUALSCREEN) || r.bottom - r.top < GetSystemMetrics(SM_CYVIRTUALSCREEN))
    }
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && w.0 as u32 == WM_MOUSEMOVE {
            let m = &*(l.0 as *const MSLLHOOKSTRUCT);
            // Where it is on the screen is still the place before this step.
            let mut from = POINT::default();
            if !points(m) && GetCursorPos(&mut from).is_ok() {
                let stop = MINE.with(|mine| {
                    let mut mine = mine.try_borrow_mut().ok()?;
                    let Mine { rims, held, began } = mine.as_mut()?;
                    held.moved(rims, (from.x, from.y), (m.pt.x, m.pt.y), began.elapsed().as_millis() as u64, busy)
                });
                if let Some((x, y)) = stop {
                    let _ = SetCursorPos(x, y);
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// The edges that hold the pointer from now on. Without any nobody listens.
pub fn hold(rims: Vec<Rim>) {
    let none = rims.is_empty();
    {
        let mut wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner());
        if *wanted == rims {
            return;
        }
        *wanted = rims;
    }
    match (THREAD.load(SeqCst), none) {
        (0, true) => {}
        (0, false) => start(),
        (t, true) => {
            THREAD.store(0, SeqCst);
            let _ = unsafe { PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
        (t, false) => {
            let _ = unsafe { PostThreadMessageW(t, AGAIN, WPARAM(0), LPARAM(0)) };
        }
    }
}
/// See `keys::renew`.
pub fn renew() {
    let t = THREAD.load(SeqCst);
    if t != 0 {
        let _ = unsafe { PostThreadMessageW(t, AGAIN, WPARAM(0), LPARAM(0)) };
    }
}

fn start() {
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("rim", move || unsafe {
        // Every step of the pointer waits for this.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let fetch = || {
            let rims = WANTED.lock().unwrap_or_else(|e| e.into_inner()).clone();
            MINE.with(|m| {
                let mut m = m.borrow_mut();
                match m.as_mut() {
                    // What is held at the moment stays so, while the bar comes out.
                    Some(m) => m.rims = rims,
                    None => *m = Some(Mine { rims, held: Held::default(), began: Instant::now() }),
                }
            });
        };
        fetch();
        let hang = || SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0).ok();
        let mut h = hang();
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let _ = tx.send(GetCurrentThreadId());
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == AGAIN {
                fetch();
                if let Some(old) = hang().and_then(|new| h.replace(new)) {
                    let _ = UnhookWindowsHookEx(old);
                }
            }
        }
        if let Some(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    if let Ok(t) = rx.recv_timeout(std::time::Duration::from_secs(2)) {
        THREAD.store(t, SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::Edge;
    use std::time::Duration;

    /// One step of a mouse, as Windows gets it from a real one.
    fn step(dx: i32, dy: i32) {
        let mi = MOUSEINPUT { dx, dy, dwFlags: MOUSEEVENTF_MOVE, ..Default::default() };
        unsafe { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }], size_of::<INPUT>() as i32) };
        std::thread::sleep(Duration::from_millis(8));
    }
    fn at() -> (i32, i32) {
        crate::util::cursor()
    }
    fn go(x: i32, y: i32) {
        let _ = unsafe { SetCursorPos(x, y) };
        std::thread::sleep(Duration::from_millis(30));
    }

    #[test]
    fn a_pointer_is_held_and_let_go() {
        let was = at();
        go(300, 300);
        step(0, 20);
        // Where nobody has a mouse, or none may be moved, there is nothing to try.
        if at().0 != 300 || at().1 <= 300 {
            return println!("no pointer here: {:?}", at());
        }
        // An edge in the middle of the screen does as well as one between two.
        let rim = Rim { screen: [0, 0, 640, 400], edge: Edge::Bottom, along: [100, 500], hold: 250, push: 60 };
        hold(vec![rim]);
        go(300, 380);
        for _ in 0..8 {
            step(0, 40);
            assert_eq!(at(), (300, 399), "it is held");
        }
        let began = Instant::now();
        while at().1 == 399 && began.elapsed() < Duration::from_secs(3) {
            step(0, 40);
        }
        assert!(at().1 > 399, "who keeps pushing gets across");
        // Beside it nobody is held, and nobody at all once it is over.
        go(560, 380);
        step(0, 40);
        assert!(at().1 > 399, "{:?}", at());
        hold(vec![]);
        std::thread::sleep(Duration::from_millis(50));
        go(300, 380);
        step(0, 40);
        assert!(at().1 > 399, "{:?}", at());
        go(was.0, was.1);
    }
}
