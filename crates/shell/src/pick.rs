//! Picking a file, and picking a colour from the screen.
use crate::jobs::{Link, Msg};
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use std::sync::atomic::{AtomicI64, AtomicU8, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// These wait for an answer, so each of them needs its own thread.
pub fn picture() -> Option<String> {
    ask(&FileOpenDialog, |d| only(d, tr("Picture"), w!("*.png;*.ico;*.jpg;*.jpeg;*.webp;*.bmp")))
}
pub fn program() -> Option<String> {
    ask(&FileOpenDialog, |d| only(d, tr("Programs"), w!("*.exe")))
}
/// A file with settings, to write into or to read from.
pub fn settings(save: bool) -> Option<String> {
    ask(if save { &FileSaveDialog } else { &FileOpenDialog }, |d| unsafe {
        only(d, tr("Settings"), w!("*.toml"))?;
        if save {
            d.SetFileName(w!("Sheer.toml"))?;
            d.SetDefaultExtension(w!("toml"))?;
        }
        Ok(())
    })
}
pub fn folder() -> Option<String> {
    ask(&FileOpenDialog, |d| unsafe { d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM) })
}
/// Any number of files.
pub fn files() -> Vec<String> {
    let of = |d: IFileDialog| unsafe {
        let all = d.cast::<IFileOpenDialog>()?.GetResults()?;
        (0..all.GetCount()?).map(|i| all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH).map(smooth_platform::util::take)).collect::<Result<_>>()
    };
    show(&FileOpenDialog, |d| unsafe { d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM) }).and_then(|d| of(d).ok()).unwrap_or_default()
}
/// Offer nothing but this kind of file.
fn only(d: &IFileDialog, name: &str, pattern: PCWSTR) -> Result<()> {
    let name = HSTRING::from(name);
    unsafe { d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: pattern }]) }
}
fn ask(kind: &GUID, prepare: impl FnOnce(&IFileDialog) -> Result<()>) -> Option<String> {
    let d = show(kind, prepare)?;
    unsafe { d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(smooth_platform::util::take) }
}
fn show(kind: &GUID, prepare: impl FnOnce(&IFileDialog) -> Result<()>) -> Option<IFileDialog> {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileDialog = CoCreateInstance(kind, None, CLSCTX_ALL).ok()?;
        prepare(&d).ok()?;
        in_front(|| d.Show(None)).ok()?;
        Some(d)
    }
}
/// The settings stay open, and in front of everything. A window to choose a file in would open behind them, so those that
/// this thread opens on the way stay in front as well.
fn in_front<R>(ask: impl FnOnce() -> R) -> R {
    unsafe extern "system" fn comes(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if code == HCBT_ACTIVATE as i32 {
                let _ = SetWindowPos(HWND(w.0 as _), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            CallNextHookEx(None, code, w, l)
        }
    }
    unsafe {
        let hook = SetWindowsHookExW(WH_CBT, Some(comes), None, GetCurrentThreadId());
        let r = ask();
        if let Ok(h) = hook {
            let _ = UnhookWindowsHookEx(h);
        }
        r
    }
}

/// Where the pointer is while a colour is being picked: x above, y below.
static AT: AtomicI64 = AtomicI64::new(0);
static STATE: AtomicU8 = AtomicU8::new(IDLE);
const IDLE: u8 = 0;
const LOOKING: u8 = 1;
const TAKEN: u8 = 2;
const DROPPED: u8 = 3;

fn under(x: i32, y: i32) -> Color {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        smooth_core::color::rgb((c & 0xff) << 16 | (c & 0xff00) | (c >> 16 & 0xff))
    }
}
fn finish(state: u8) -> LRESULT {
    STATE.store(state, SeqCst);
    unsafe { PostQuitMessage(0) };
    LRESULT(1)
}
// Reading a pixel can take a whole frame, and every movement of the mouse waits for this
// function. So it only writes down where the pointer is.
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && STATE.load(SeqCst) == LOOKING {
            let p = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
            AT.store((p.x as i64) << 32 | p.y as u32 as i64, SeqCst);
            match w.0 as u32 {
                // Both the press and the release are ours, so nothing under the pointer is clicked.
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => return LRESULT(1),
                WM_LBUTTONUP => return finish(TAKEN),
                WM_RBUTTONUP => return finish(DROPPED),
                _ => {}
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
unsafe extern "system" fn keys(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && (*(l.0 as *const KBDLLHOOKSTRUCT)).vkCode == VK_ESCAPE.0 as u32 {
            return finish(DROPPED);
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Follow the pointer until a click, Esc or the right button.
pub fn colour(link: &Link) {
    if STATE.compare_exchange(IDLE, LOOKING, SeqCst, SeqCst).is_err() {
        return;
    }
    let (x, y) = smooth_platform::util::cursor();
    AT.store((x as i64) << 32 | y as u32 as i64, SeqCst);
    smooth_platform::util::thread("colour hook", || unsafe {
        let hooks = [SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0), SetWindowsHookExW(WH_KEYBOARD_LL, Some(keys), None, 0)];
        if hooks.iter().all(|h| h.is_ok()) {
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        } else {
            STATE.store(DROPPED, SeqCst);
        }
        for h in hooks.into_iter().flatten() {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    let link = link.clone();
    smooth_platform::util::thread("colour", move || {
        let mut last = None;
        loop {
            let state = STATE.load(SeqCst);
            let at = AT.load(SeqCst);
            let (x, y) = ((at >> 32) as i32, at as i32);
            if state == DROPPED {
                link.send(Msg::Picked(None));
                break;
            }
            // What is under a resting pointer may change as well.
            let now = (under(x, y), x, y, state == TAKEN);
            if last != Some(now) {
                last = Some(now);
                link.send(Msg::Picked(last));
            }
            if state == TAKEN {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        STATE.store(IDLE, SeqCst);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_choice_comes_in_front_of_the_settings() {
        unsafe {
            let make = || CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("choice"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            let stays = |h| GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            let open = |h| {
                let _ = ShowWindow(h, SW_SHOW);
                stays(h)
            };
            let (a, b) = (make(), make());
            assert_eq!((in_front(|| open(a)), open(b)), (true, false));
            [a, b].into_iter().for_each(|w| DestroyWindow(w).unwrap());
        }
    }
}
