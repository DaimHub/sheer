//! Where windows are, how they get back there, and what else belongs to that: the screens, the session, the folders
//! that are open in Explorer.
use crate::util::{hwnd, id, text, Monitor};
use crate::wins;
use smooth_core::desk::Screen;
use smooth_core::pile;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What Windows says about this session. `T` is what it answers to `what`.
unsafe fn session<T: Copy>(what: WTS_INFO_CLASS) -> Option<T> {
    unsafe {
        let (mut p, mut n) = (PWSTR::null(), 0);
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, what, &mut p, &mut n).ok()?;
        let v = (!p.is_null() && n as usize >= size_of::<T>()).then(|| (p.0 as *const T).read_unaligned());
        WTSFreeMemory(p.0 as _);
        v
    }
}
/// When the user signed in, in seconds since 1970; 0 if Windows does not say.
pub fn logon() -> i64 {
    /// 1970 on the clock of Windows, which counts tenths of a microsecond.
    const EPOCH: i64 = 116_444_736_000_000_000;
    let at = unsafe { session::<WTSINFOW>(WTSSessionInfo) }.map_or(0, |i| i.LogonTime);
    if at > EPOCH {
        (at - EPOCH) / 10_000_000
    } else {
        0
    }
}
/// Has the user locked the screen? Nothing if Windows does not say.
pub fn locked() -> Option<bool> {
    let i = unsafe { session::<WTSINFOEXW>(WTSSessionInfoEx) }.filter(|i| i.Level == 1)?;
    match unsafe { i.Data.WTSInfoExLevel1.SessionFlags } as u32 {
        WTS_SESSIONSTATE_LOCK => Some(true),
        WTS_SESSIONSTATE_UNLOCK => Some(false),
        _ => None,
    }
}
/// Windows is about to end the session, and closes one program after another.
pub fn ending() -> bool {
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

/// The screens the way they are written down.
pub fn screens(all: &[Monitor]) -> Vec<Screen> {
    all.iter().map(|m| Screen { key: device(&m.name), area: [m.x, m.y, m.w, m.h], primary: m.primary }).collect()
}
/// The monitor behind a name like `\\.\DISPLAY1`, which may belong to another one after the next start.
fn device(name: &str) -> String {
    let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    let known = unsafe { EnumDisplayDevicesW(&HSTRING::from(name), 0, &mut d, EDD_GET_DEVICE_INTERFACE_NAME) }.as_bool();
    if known {
        text(&d.DeviceID)
    } else {
        String::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub monitor: isize,
    /// While it is neither maximised nor minimised, on the desktop, with the invisible edges that are there to be
    /// grabbed: left, top, width, height.
    pub at: [i32; 4],
    pub maximised: bool,
    pub minimised: bool,
}
fn four(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right - r.left, r.bottom - r.top]
}
/// What Windows keeps for later is counted from the corner of what the taskbar leaves of a screen. This is how far that
/// is from the corner of the screen.
fn shift(m: HMONITOR) -> (i32, i32) {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    match unsafe { GetMonitorInfoW(m, &mut i) }.as_bool() {
        true => (i.rcWork.left - i.rcMonitor.left, i.rcWork.top - i.rcMonitor.top),
        false => (0, 0),
    }
}

pub fn place(h: isize) -> Option<Place> {
    unsafe {
        let w = hwnd(h);
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let minimised = IsIconic(w).as_bool();
        let maximised = IsZoomed(w).as_bool() || minimised && p.flags.contains(WPF_RESTORETOMAXIMIZED);
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
        let at = if minimised || maximised {
            let (dx, dy) = shift(m);
            let [x, y, w, h] = four(p.rcNormalPosition);
            [x + dx, y + dy, w, h]
        } else {
            // One that sits in a half or a corner of the screen is there, whatever it would go back to.
            let mut r = RECT::default();
            GetWindowRect(w, &mut r).ok()?;
            four(r)
        };
        Some(Place { monitor: m.0 as isize, at, maximised, minimised })
    }
}

/// Put it there. `false` when Windows does not allow it, because the program runs as administrator. A program that hangs
/// does it when it is back.
pub fn put(h: isize, to: &Place) -> bool {
    let near = |a: [i32; 4], b: [i32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1);
    let Some(is) = place(h) else { return false };
    let same = is.maximised == to.maximised && is.minimised == to.minimised;
    // A maximised one only has to be on the right screen.
    if same && (near(is.at, to.at) || to.maximised && !to.minimised && is.monitor == to.monitor) {
        return true;
    }
    unsafe {
        let w = hwnd(h);
        let [x, y, wide, high] = to.at;
        if is.minimised || is.maximised || to.minimised {
            let (dx, dy) = shift(MonitorFromPoint(POINT { x: x + wide / 2, y: y + high / 2 }, MONITOR_DEFAULTTONEAREST));
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                flags: WPF_ASYNCWINDOWPLACEMENT | if to.maximised { WPF_RESTORETOMAXIMIZED } else { WINDOWPLACEMENT_FLAGS(0) },
                showCmd: if to.minimised { SW_SHOWMINNOACTIVE } else { SW_SHOWNOACTIVATE }.0 as u32,
                rcNormalPosition: RECT { left: x - dx, top: y - dy, right: x - dx + wide, bottom: y - dy + high },
                ..Default::default()
            };
            if SetWindowPlacement(w, &p).is_err() {
                return false;
            }
        }
        if to.minimised {
            return true;
        }
        // On a screen with another scale it changes its size by itself, so it is told twice.
        for _ in 0..2 {
            if SetWindowPos(w, None, x, y, wide, high, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_err() {
                return false;
            }
        }
        if to.maximised {
            let _ = ShowWindowAsync(w, SW_MAXIMIZE);
        }
        true
    }
}
/// Lay them on each other in this order, unless they already do, which is what this says. The first stays where it is, and
/// so do those that are in front of everything anyway: behind another they would no longer be. Each is moved by its own
/// program, and one that takes its time is behind another that has gone somewhere else since. So ask again a moment later, up to
/// `pile::times` times.
pub fn stack(order: &[isize]) -> bool {
    let above = |h: HWND| unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 };
    let shown: Vec<isize> = order.iter().copied().filter(|h| unsafe { IsWindow(Some(hwnd(*h))).as_bool() && !IsIconic(hwnd(*h)).as_bool() && !above(hwnd(*h)) }).collect();
    let all: Vec<isize> = wins::all().into_iter().map(id).collect();
    pile::stack(&shown, &all, |h, before| unsafe { SetWindowPos(hwnd(h), Some(hwnd(before)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_ok() })
}

/// Is it still there, but on a virtual desktop that is not shown? A store app that was closed looks the same, but it is
/// on none.
pub fn elsewhere(h: isize) -> bool {
    thread_local!(static DESKTOPS: Option<IVirtualDesktopManager> = unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL) }.ok());
    let w = hwnd(h);
    let there = unsafe { IsWindow(Some(w)).as_bool() && IsWindowVisible(w).as_bool() };
    there && DESKTOPS.with(|d| d.as_ref().is_some_and(|d| unsafe { d.GetWindowDesktopId(w) }.is_ok_and(|g| g != GUID::zeroed())))
}

/// The folders that are open in Explorer: window, name and path. With several tabs a window is there several times; This PC
/// and its like have no path. Explorer has to answer, so not for the thread of the interface.
pub fn folders() -> Vec<(isize, String, String)> {
    let all = || -> Result<Vec<(isize, String, String)>> {
        unsafe {
            let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let mut out = vec![];
            for i in 0..all.Count()? {
                let Ok(b) = all.Item(&VARIANT::from(i)).and_then(|d| d.cast::<IWebBrowserApp>()) else { continue };
                let Ok(h) = b.HWND() else { continue };
                let name = b.LocationName().map(|n| n.to_string()).unwrap_or_default();
                let path = b.LocationURL().ok().and_then(|u| from_url(&u.to_string())).unwrap_or_default();
                out.push((h.0, name, path));
            }
            Ok(out)
        }
    };
    all().unwrap_or_default()
}
/// `file:///C:/Users` → `C:\Users`.
fn from_url(url: &str) -> Option<String> {
    if !url.starts_with("file:") {
        return None;
    }
    let (mut b, mut n) = ([0u16; 2084], 2084u32);
    unsafe { PathCreateFromUrlW(&HSTRING::from(url), PWSTR(b.as_mut_ptr()), &mut n, 0) }.ok()?;
    Some(text(&b)).filter(|p| !p.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{monitors, now};

    #[test]
    fn the_user_signed_in_before_now() {
        let at = logon();
        assert!(at >= 0 && at <= now());
        assert_eq!(at, logon(), "it does not change");
        assert_eq!(locked(), locked());
        assert!(!ending());
    }
    #[test]
    fn screens_are_written_down_as_they_are() {
        let all = monitors();
        let v = screens(&all);
        assert_eq!(v.len(), all.len());
        for (s, m) in v.iter().zip(&all) {
            assert_eq!(s.area, [m.x, m.y, m.w, m.h]);
        }
        assert_eq!(device("nonsense"), "");
    }
    #[test]
    fn addresses_become_paths() {
        assert_eq!(from_url("file:///C:/Users/me/My%20Files").as_deref(), Some(r"C:\Users\me\My Files"));
        assert_eq!(from_url("file://server/share/a").as_deref(), Some(r"\\server\share\a"));
        assert_eq!(from_url(""), None);
        assert_eq!(from_url("https://example.com/"), None);
    }
    #[test]
    fn a_window_goes_where_it_is_put() {
        unsafe {
            let w = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("place"), WS_OVERLAPPEDWINDOW, 50, 60, 400, 300, None, None, None, None).unwrap();
            let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
            let h = id(w);
            let was = place(h).unwrap();
            assert_eq!((was.at, was.maximised, was.minimised), ([50, 60, 400, 300], false, false));
            let to = Place { at: [90, 80, 500, 350], ..was };
            assert!(put(h, &to));
            pump();
            assert_eq!(place(h).unwrap().at, to.at);
            assert!(put(h, &Place { minimised: true, ..to }));
            pump();
            let is = place(h).unwrap();
            assert!(is.minimised && !is.maximised);
            assert_eq!(is.at, to.at, "it knows where it goes back to");
            assert!(put(h, &to));
            pump();
            assert_eq!(place(h).unwrap(), Place { monitor: is.monitor, ..to });
            DestroyWindow(w).unwrap();
            assert_eq!(place(h), None);
            assert!(!put(h, &to) && !elsewhere(h));
        }
    }
    #[test]
    fn windows_lie_on_each_other_as_they_were() {
        unsafe {
            // Beside each other: Wine puts one that comes out from under another in front of it.
            let open = |n: i32| {
                let w = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("stack"), WS_POPUP | WS_BORDER | WS_MINIMIZEBOX, 50 + 120 * n, 60, 100, 100, None, None, None, None).unwrap();
                let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
                w
            };
            let all = [0, 1, 2, 3].map(open);
            let [a, b, c, d] = all.map(id);
            let order = |v: [isize; 4]| wins::all().into_iter().map(id).filter(|h| v.contains(h)).collect::<Vec<_>>();
            for to in [[a, b, c, d], [d, b, a, c], [c, d, a, b]] {
                stack(&to);
                pump();
                assert_eq!(order(to), to);
                assert!(stack(&to), "nothing is left to do");
            }
            // One that is in front of everything stays there, and one that is put aside or gone is in nobody's way.
            SetWindowPos(all[1], Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).unwrap();
            let _ = ShowWindow(all[3], SW_SHOWMINNOACTIVE);
            assert!(!stack(&[a, 1, c, b, d]));
            pump();
            assert!(stack(&[a, 1, c, b, d]));
            let is = order([a, b, c, d]);
            assert!(is[0] == b && is.iter().position(|h| *h == a) < is.iter().position(|h| *h == c), "{is:?}");
            all.into_iter().for_each(|w| DestroyWindow(w).unwrap());
        }
    }
    /// What was asked for in passing happens when the window looks at its messages.
    fn pump() {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }
}
