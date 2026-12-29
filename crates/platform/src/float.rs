//! Pictures that float above everything else. Each has a window and a thread of its own, which sleeps until somebody touches the
//! picture. It never takes the keyboard. Dragged it moves, the wheel makes it larger or smaller (with Ctrl: lets more or less
//! through), a double click or its button closes it.
use crate::image::{self, Pixels};
use crate::util::{cursor, hwnd, id, thread};
use smooth_core::float::{dressed, first, stretch, within, zoom, Dress, Sheet};
use smooth_core::{rect, Between, Rect};
use smooth_motion::{Animated, Motion};
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("SheerFloat");
/// How many there are now.
static THERE: AtomicUsize = AtomicUsize::new(0);
/// Less of it and it could not be found again.
const FAINT: f32 = 0.2;

/// What happened to the window, read after its messages have been handed out.
enum Did {
    Press,
    Move,
    Release,
    Leave,
    Wheel(f32, bool),
    Close,
    Screens,
}
thread_local!(static DID: RefCell<Vec<Did>> = const { RefCell::new(vec![]) });

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let did = match m {
        WM_LBUTTONDOWN => Did::Press,
        WM_MOUSEMOVE => Did::Move,
        WM_LBUTTONUP | WM_CAPTURECHANGED => Did::Release,
        WM_MOUSELEAVE => Did::Leave,
        WM_LBUTTONDBLCLK | WM_MBUTTONUP | WM_CLOSE => Did::Close,
        WM_MOUSEWHEEL => Did::Wheel((w.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32, w.0 & 8 != 0),
        WM_DISPLAYCHANGE | WM_DPICHANGED => Did::Screens,
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    };
    DID.with_borrow_mut(|d| d.push(did));
    LRESULT(0)
}

/// Put a picture there. It grows out of the pointer.
pub fn show(path: String, motion: Motion) {
    thread("float", move || {
        let n = THERE.fetch_add(1, SeqCst);
        if let Err(e) = run(&path, motion, n) {
            eprintln!("cannot show a picture: {e}");
        }
        THERE.fetch_sub(1, SeqCst);
    });
}

/// The part of a screen that is free, and its scale.
fn room(m: HMONITOR) -> Option<(Rect, f32)> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(m, &mut i) }.as_bool().then_some(())?;
    let (r, k) = (i.rcWork, crate::util::monitors().iter().find(|s| s.id == m.0 as isize).map_or(1.0, |s| s.scale));
    Some((rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32), k))
}

struct Float {
    h: isize,
    motion: Motion,
    /// The picture as it is in the file, and in a size near the one it has now, for the way there, if that is another one.
    whole: Pixels,
    near: Option<Pixels>,
    dress: Dress,
    /// Where it stands, or is on its way to.
    at: Rect,
    /// The same as it moves: the middle, and the size as a part of that.
    x: Animated,
    y: Animated,
    size: Animated,
    seen: Animated,
    button: Animated,
    /// The pointer, seen from the upper left corner, while the button of the mouse is down.
    held: Option<(f32, f32)>,
    leaving: bool,
    /// What was last put on the screen.
    shown: Option<(Rect, f32, f32)>,
    /// And whether that was made with care, or in a hurry on the way.
    fine: bool,
}

fn run(path: &str, motion: Motion, n: usize) -> Result<()> {
    let whole = image::load(path, 0)?;
    let p = cursor();
    let screen = unsafe { MonitorFromPoint(POINT { x: p.0, y: p.1 }, MONITOR_DEFAULTTONEAREST) };
    let (room_now, k) = room(screen).ok_or(E_FAIL)?;
    let h = unsafe {
        let hi = GetModuleHandleW(None)?;
        // Only the first one makes it; the others find it there.
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_SIZEALL)?, ..Default::default() });
        let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        CreateWindowExW(style, CLASS, &HSTRING::from(smooth_core::APP), WS_POPUP, p.0, p.1, 1, 1, None, None, Some(hi.into()), None)?
    };
    unsafe {
        // "Show desktop" leaves it alone.
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
    }
    let at = first((whole.w as f32, whole.h as f32), room_now, k, n);
    let mut f = Float {
        h: id(h),
        motion,
        whole,
        near: None,
        dress: Dress::new(k),
        at,
        x: Animated::new(p.0 as f32),
        y: Animated::new(p.1 as f32),
        size: Animated::new(0.3),
        seen: Animated::new(0.0),
        button: Animated::new(0.0),
        held: None,
        leaving: false,
        shown: None,
        fine: false,
    };
    f.prepare();
    let now = Instant::now();
    f.go(now, motion.panel());
    f.size.go(now, 1.0, motion.panel());
    f.seen.go(now, 1.0, motion.panel());
    f.draw(now)?;
    unsafe {
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        let mut m = MSG::default();
        loop {
            // Nobody touches it and nothing moves: sleep.
            if !f.under_way(Instant::now()) && !GetMessageW(&mut m, None, 0, 0).as_bool() {
                break;
            } else if m.message != 0 {
                DispatchMessageW(&m);
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            m = MSG::default();
            for d in DID.take() {
                f.did(d);
            }
            let now = Instant::now();
            f.draw(now)?;
            if f.leaving && !f.under_way(now) {
                break;
            }
            if f.under_way(now) {
                let _ = DwmFlush();
            }
        }
        let _ = DestroyWindow(h);
    }
    Ok(())
}

impl Float {
    fn under_way(&self, now: Instant) -> bool {
        // The last step is drawn before it sleeps.
        [&self.x, &self.y, &self.size, &self.seen, &self.button].iter().any(|a| !a.settled(now)) || !self.fine || self.shown != Some(self.look(now))
    }
    /// Where it is at this moment, how much of it is seen, and of its button.
    fn look(&self, now: Instant) -> (Rect, f32, f32) {
        let k = self.size.value(now).max(0.05);
        let (w, h) = ((self.at.w * k).round().max(1.0), (self.at.h * k).round().max(1.0));
        let (x, y) = (self.x.value(now) - w / 2.0, self.y.value(now) - h / 2.0);
        let part = |a: &Animated| (a.value(now).between(0.0, 1.0) * 255.0).round() / 255.0;
        (rect(x.round(), y.round(), w, h), part(&self.seen), part(&self.button))
    }
    fn go(&mut self, now: Instant, s: Option<smooth_motion::Spring>) {
        self.x.go(now, self.at.x + self.at.w / 2.0, s);
        self.y.go(now, self.at.y + self.at.h / 2.0, s);
    }
    /// Have the picture ready in about the size it is about to have.
    fn prepare(&mut self) {
        let want = (self.at.w * 1.05).min(self.whole.w as f32);
        let have = self.near.as_ref().unwrap_or(&self.whole).w as f32;
        if have < want || have > want * 2.0 {
            let k = (want / self.whole.w as f32).min(1.0);
            let size = |n: u32| ((n as f32 * k).round() as u32).max(1);
            self.near = if k > 0.6 { None } else { image::scaled(&self.whole, size(self.whole.w), size(self.whole.h)).ok() };
        }
    }
    fn did(&mut self, d: Did) {
        let now = Instant::now();
        let p = cursor();
        let p = (p.0 as f32, p.1 as f32);
        match d {
            _ if self.leaving => {}
            Did::Press => {
                let (r, ..) = self.look(now);
                if self.on_button(r, p) {
                    return self.leave(now);
                }
                self.held = Some((p.0 - r.x, p.1 - r.y));
                unsafe { SetCapture(hwnd(self.h)) };
            }
            Did::Move => {
                self.near_button(now, true);
                if let Some((dx, dy)) = self.held {
                    (self.at.x, self.at.y) = (p.0 - dx, p.1 - dy);
                    self.x.set(self.at.x + self.at.w / 2.0);
                    self.y.set(self.at.y + self.at.h / 2.0);
                }
            }
            Did::Release => {
                if self.held.take().is_some() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    self.come_back(now);
                }
            }
            Did::Leave => self.near_button(now, false),
            Did::Wheel(by, true) => {
                let to = (self.seen.target() + by * 0.1).between(FAINT, 1.0);
                self.seen.go(now, to, self.motion.feedback());
            }
            Did::Wheel(by, false) => {
                let Some((free, k)) = self.room() else { return };
                let (was, size) = (self.look(now).0, (self.whole.w as f32, self.whole.h as f32));
                self.at = zoom(self.at, size, free, k, 1.12f32.powf(by), p);
                // The same size as before, now said as a part of the new one.
                self.size.set(was.w / self.at.w);
                self.size.go(now, 1.0, self.motion.follow());
                self.go(now, self.motion.follow());
                self.held = None;
                self.prepare();
            }
            Did::Close => self.leave(now),
            Did::Screens => {
                if let Some((_, k)) = self.room() {
                    let dpi = unsafe { GetDpiForWindow(hwnd(self.h)) };
                    self.dress = Dress::new(if dpi > 0 { dpi as f32 / 96.0 } else { k });
                    self.shown = None;
                }
                self.come_back(now);
            }
        }
    }
    fn room(&self) -> Option<(Rect, f32)> {
        room(unsafe { MonitorFromWindow(hwnd(self.h), MONITOR_DEFAULTTONEAREST) })
    }
    /// If it was let go where nobody can reach it.
    fn come_back(&mut self, now: Instant) {
        if let Some((free, k)) = self.room() {
            self.at = within(self.at, free, k);
            self.go(now, self.motion.follow());
        }
    }
    fn on_button(&self, r: Rect, p: (f32, f32)) -> bool {
        self.dress.close(r.w, r.h).is_some_and(|(x, y, q)| (p.0 - r.x - x).hypot(p.1 - r.y - y) <= q * 1.2)
    }
    fn near_button(&mut self, now: Instant, on: bool) {
        if (self.button.target() > 0.5) != on {
            self.button.go(now, on as u8 as f32, self.motion.feedback());
        }
        if on {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd(self.h), dwHoverTime: 0 };
            let _ = unsafe { TrackMouseEvent(&mut t) };
        }
    }
    fn leave(&mut self, now: Instant) {
        self.leaving = true;
        self.seen.go(now, 0.0, self.motion.retreat());
        self.size.go(now, 0.92, self.motion.retreat());
    }
    fn draw(&mut self, now: Instant) -> Result<()> {
        let look = self.look(now);
        // It stays like this, so it is worth the time.
        let fine = self.size.settled(now);
        if self.shown == Some(look) && (self.fine || !fine) {
            return Ok(());
        }
        let (r, seen, button) = look;
        // Only somewhere else: nothing to paint.
        if (self.fine || !fine) && self.shown.is_some_and(|s| (s.0.w, s.0.h, s.1, s.2) == (r.w, r.h, seen, button)) {
            unsafe { SetWindowPos(hwnd(self.h), None, r.x as i32, r.y as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)? };
            self.shown = Some(look);
            return Ok(());
        }
        let (w, h) = (r.w as usize, r.h as usize);
        let of = if fine {
            let p = image::scaled(&self.whole, w as u32, h as u32)?;
            Sheet { w, h, bgra: p.bgra }
        } else {
            let near = self.near.as_ref().unwrap_or(&self.whole);
            stretch(&near.bgra, near.w as usize, near.h as usize, w, h)
        };
        put(self.h, &dressed(&of, &Dress { button, ..self.dress }), (r.x as i32, r.y as i32), (seen * 255.0) as u8)?;
        (self.shown, self.fine) = (Some(look), fine);
        Ok(())
    }
}

/// Make this what the window shows, and where.
fn put(h: isize, s: &Sheet, at: (i32, i32), seen: u8) -> Result<()> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s.w as i32, biHeight: -(s.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let done = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).and_then(|b| {
            std::ptr::copy_nonoverlapping(s.bgra.as_ptr(), bits as *mut u8, s.bgra.len());
            let old = SelectObject(dc, b.into());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: seen, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let (to, size, from) = (POINT { x: at.0, y: at.1 }, SIZE { cx: s.w as i32, cy: s.h as i32 }, POINT::default());
            let done = UpdateLayeredWindow(hwnd(h), None, Some(&to), Some(&size), Some(dc), Some(&from), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, old);
            let _ = DeleteObject(b.into());
            done
        });
        let _ = DeleteDC(dc);
        done
    }
}
