//! Giving the windows of other programs a part of the screen. Which part is decided in `smooth_core::tiles`.
use crate::desk::{put, Place};
use crate::util::hwnd;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// May others decide how big it is? Not when its size is fixed, and not when it is to stay in front of everything, like
/// a video in a corner of the screen.
pub fn bends(h: isize) -> bool {
    unsafe {
        let (style, ex) = (GetWindowLongW(hwnd(h), GWL_STYLE) as u32, GetWindowLongW(hwnd(h), GWL_EXSTYLE) as u32);
        style & WS_THICKFRAME.0 != 0 && style & WS_CHILD.0 == 0 && ex & WS_EX_TOPMOST.0 == 0
    }
}
/// Does it fill the screen because the user wanted it to?
pub fn maximised(h: isize) -> bool {
    unsafe { IsZoomed(hwnd(h)).as_bool() }
}
pub fn minimised(h: isize) -> bool {
    unsafe { IsIconic(hwnd(h)).as_bool() }
}

fn four(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right - r.left, r.bottom - r.top]
}
/// Around a window are edges nobody sees, which are there to be grabbed. What is seen of it, and those edges: left, top,
/// right, bottom.
fn look(w: HWND) -> Option<([i32; 4], [i32; 4])> {
    unsafe {
        let (mut r, mut q) = (RECT::default(), RECT::default());
        GetWindowRect(w, &mut r).ok()?;
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() || q.right <= q.left {
            return Some((four(r), [0; 4]));
        }
        Some((four(q), [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.max(0))))
    }
}
/// What is seen of a window, on the desktop: left, top, width, height.
pub fn seen(h: isize) -> Option<[i32; 4]> {
    look(hwnd(h)).map(|l| l.0)
}
/// The edges of a common window. As long as one is maximised or minimised, nobody knows its own.
fn usual(w: HWND) -> [i32; 4] {
    unsafe {
        let dpi = GetDpiForWindow(w);
        // One pixel of them is the line around it, and that is seen.
        let e = (GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) - 1).max(0);
        [e, 0, e, e]
    }
}
/// Is the user moving it, or changing its size?
pub fn in_hand(h: isize) -> bool {
    unsafe {
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let thread = GetWindowThreadProcessId(hwnd(h), None);
        thread != 0 && GetGUIThreadInfo(thread, &mut i).is_ok() && i.flags.contains(GUI_INMOVESIZE)
    }
}
/// How small its program lets it become: width and height of what is seen. Nothing if it does not say. It has to answer
/// first, so not for the thread of the interface.
pub fn least(h: isize) -> [i32; 2] {
    unsafe {
        let w = hwnd(h);
        let dpi = GetDpiForWindow(w);
        let of = |x, y| POINT { x: GetSystemMetricsForDpi(x, dpi), y: GetSystemMetricsForDpi(y, dpi) };
        let mut i =
            MINMAXINFO { ptMaxSize: of(SM_CXMAXIMIZED, SM_CYMAXIMIZED), ptMinTrackSize: of(SM_CXMINTRACK, SM_CYMINTRACK), ptMaxTrackSize: of(SM_CXMAXTRACK, SM_CYMAXTRACK), ..Default::default() };
        if SendMessageTimeoutW(w, WM_GETMINMAXINFO, WPARAM(0), LPARAM(&mut i as *mut _ as isize), SMTO_ABORTIFHUNG, 200, None).0 == 0 {
            return [0; 2];
        }
        let [l, t, r, b] = if maximised(h) || minimised(h) { usual(w) } else { look(w).map_or([0; 4], |l| l.1) };
        [(i.ptMinTrackSize.x - l - r).max(0), (i.ptMinTrackSize.y - t - b).max(0)]
    }
}
/// Where the whole window has to be, so that `to` is what is seen of it.
pub fn around(h: isize, to: [i32; 4]) -> Option<[i32; 4]> {
    let (_, own) = look(hwnd(h))?;
    let [l, t, r, b] = if maximised(h) || minimised(h) { usual(hwnd(h)) } else { own };
    Some([to[0] - l, to[1] - t, to[2] + l + r, to[3] + t + b])
}
/// Let `to` be what is seen of it. `false` when Windows does not allow it, because the program runs as administrator. A
/// program that hangs does it when it is back.
pub fn lay(h: isize, to: [i32; 4]) -> bool {
    around(h, to).is_some_and(|at| put(h, &Place { monitor: 0, at, maximised: false, minimised: false }))
}
/// Give the line around a window a colour, or its own again. Windows draws it, so it goes wherever the window goes.
pub fn outline(h: isize, colour: Option<[u8; 3]>) {
    let c = colour.map_or(DWMWA_COLOR_DEFAULT, |[r, g, b]| u32::from_le_bytes([r, g, b, 0]));
    // Before Windows 11 there is no such line.
    let _ = unsafe { DwmSetWindowAttribute(hwnd(h), DWMWA_BORDER_COLOR, &c as *const _ as _, 4) };
}

/// Put one of our own windows right above this one, wherever that lies.
pub fn above(own: isize, h: isize) {
    unsafe {
        let (own, w) = (hwnd(own), hwnd(h));
        let before = GetWindow(w, GW_HWNDPREV).ok();
        if before == Some(own) {
            return;
        }
        let put = |after| drop(SetWindowPos(own, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOREDRAW));
        put(before.unwrap_or(HWND_TOP));
        // After one that stays in front of everything it may do the same. This puts it before all that do not.
        let stays = |h| GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
        if stays(own) && !stays(w) {
            put(HWND_NOTOPMOST);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::id;
    use windows::core::w;

    fn pump() {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }
    #[test]
    fn one_lies_right_above_another() {
        unsafe {
            let make = |ex| {
                let w = CreateWindowExW(ex | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), w!("pile"), WS_POPUP, 50, 60, 100, 80, None, None, None, None).unwrap();
                let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
                w
            };
            let none = WINDOW_EX_STYLE(0);
            let (bar, low, front, own) = (make(WS_EX_TOPMOST), make(none), make(none), make(none));
            let stays = |h| GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            for w in [front, low, front, front] {
                // Whoever is clicked on comes to the front.
                SetWindowPos(w, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).unwrap();
                above(id(own), id(w));
                assert_eq!(GetWindow(w, GW_HWNDPREV).ok(), Some(own));
                assert!(!stays(own) && stays(bar), "it does not stay in front of the others");
            }
            // One that is not in front keeps its line behind the others.
            above(id(own), id(low));
            assert_eq!(GetWindow(low, GW_HWNDPREV).ok(), Some(own));
            [bar, low, front, own].into_iter().for_each(|w| DestroyWindow(w).unwrap());
        }
    }
    #[test]
    fn a_window_takes_the_part_it_is_given() {
        unsafe {
            let make = |style| CreateWindowExW(WS_EX_NOACTIVATE, w!("STATIC"), w!("tile"), style, 50, 60, 400, 300, None, None, None, None).unwrap();
            let w = make(WS_OVERLAPPEDWINDOW);
            let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
            let h = id(w);
            assert!(bends(h) && !maximised(h));
            for to in [[90, 80, 500, 350], [10, 10, 640, 700]] {
                assert!(lay(h, to));
                pump();
                assert_eq!(seen(h), Some(to));
            }
            // Out of the full size as well, if perhaps only at the second attempt.
            let _ = ShowWindow(w, SW_MAXIMIZE);
            pump();
            assert!(maximised(h));
            for _ in 0..2 {
                assert!(lay(h, [90, 80, 500, 350]));
                pump();
            }
            assert!(!maximised(h));
            assert_eq!(seen(h), Some([90, 80, 500, 350]));
            // It does not say anything about its size, so it is what Windows has for all of them.
            let least = least(h);
            assert!(least[0] > 0 && least[0] < 400 && least[1] < 300, "{least:?}");
            // It is said to stay in front of everything.
            SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).unwrap();
            assert!(!bends(h));
            DestroyWindow(w).unwrap();
            assert!(!lay(h, [0, 0, 100, 100]) && !bends(h));
            assert_eq!(seen(h), None);
            let fixed = make(WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU);
            assert!(!bends(id(fixed)), "nobody can change its size");
            DestroyWindow(fixed).unwrap();
        }
    }
}
