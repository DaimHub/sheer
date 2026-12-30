//! Windows of other programs on their way to a new place. They are really moved, in small steps, so what is seen is the
//! window itself. A program that is slow to follow gets fewer steps, and one that hangs arrives at once.
use crate::desk::{put, Place};
use crate::tiles::{in_hand, maximised, minimised};
use crate::util::hwnd;
use smooth_motion::{Animated, Spring};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Left, top, width and height of the whole window, with the edges nobody sees.
type Spot = [i32; 4];

/// A window that changes its size has to paint everything again, so it gets no more than this many steps.
const PAINT: Duration = Duration::from_millis(7);
/// So long a program may take for a step. Then the next one is made without it.
const PATIENCE: Duration = Duration::from_millis(60);
/// A maximised window takes a moment until it is no longer that.
const GRACE: Duration = Duration::from_millis(300);
/// How much smaller a window begins on a screen it was not on before.
const SMALL: f32 = 0.08;

enum Order {
    Go {
        h: isize,
        from: Option<Spot>,
        to: Spot,
        spring: Spring,
    },
    Stop(isize),
    /// Everybody goes to where they are going, at once.
    Land,
}
/// How many orders are under way for a window.
type Under = Arc<Mutex<HashMap<isize, u32>>>;

#[derive(Default)]
pub struct Glide {
    to: Option<Sender<Order>>,
    under: Under,
}
impl Glide {
    /// Is it on its way?
    pub fn moves(&self, h: isize) -> bool {
        self.under.lock().unwrap_or_else(PoisonError::into_inner).contains_key(&h)
    }
    /// Let a window glide to a place, from wherever it is right now. Without a spring it is there at once. `false` when Windows
    /// does not allow it, because the program runs as administrator.
    pub fn go(&mut self, h: isize, to: Spot, spring: Option<Spring>) -> bool {
        let plain = |at| Place { monitor: 0, at, maximised: false, minimised: false };
        let (Some(spring), Some(is), false) = (spring, whole(h), minimised(h)) else {
            self.stop(h);
            return put(h, &plain(to));
        };
        let moves = self.moves(h);
        if is == to && !moves && !maximised(h) {
            return true;
        }
        // On a screen with another scale a window changes its size by itself, which would be a jump on the way.
        let other = scale(is) != scale(to);
        let from = if other { smaller(to) } else { is };
        let fresh = other || maximised(h);
        if fresh && !put(h, &plain(from)) || !fresh && !allowed(h) {
            return false;
        }
        self.send(h, Order::Go { h, from: fresh.then_some(from), to, spring });
        true
    }
    /// It stays where it is.
    pub fn stop(&mut self, h: isize) {
        if self.moves(h) {
            self.send(h, Order::Stop(h));
        }
    }
    /// Everybody stays where they are.
    pub fn halt(&mut self) {
        let all: Vec<isize> = self.under.lock().unwrap_or_else(PoisonError::into_inner).keys().copied().collect();
        all.into_iter().for_each(|h| self.stop(h));
    }
    /// Let everybody arrive, and wait for that, but not for long.
    pub fn land(&mut self) {
        let Some(tx) = &self.to else { return };
        let _ = tx.send(Order::Land);
        for _ in 0..40 {
            if self.under.lock().unwrap_or_else(PoisonError::into_inner).is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn send(&mut self, h: isize, o: Order) {
        *self.under.lock().unwrap_or_else(PoisonError::into_inner).entry(h).or_default() += 1;
        let tx = self.to.get_or_insert_with(|| {
            let (tx, rx) = channel();
            let under = self.under.clone();
            crate::util::thread("glide", move || run(rx, under));
            tx
        });
        if tx.send(o).is_err() {
            // Whoever moves the windows is gone. The next one starts somebody new.
            self.to = None;
            self.under.lock().unwrap_or_else(PoisonError::into_inner).clear();
        }
    }
}

fn whole(h: isize) -> Option<Spot> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd(h), &mut r) }.ok()?;
    Some([r.left, r.top, r.right - r.left, r.bottom - r.top])
}
fn scale([x, y, w, h]: Spot) -> u32 {
    unsafe {
        let m = MonitorFromPoint(POINT { x: x + w / 2, y: y + h / 2 }, MONITOR_DEFAULTTONEAREST);
        let (mut dpi, mut same) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        dpi
    }
}
fn smaller([x, y, w, h]: Spot) -> Spot {
    let (dx, dy) = ((w as f32 * SMALL / 2.0) as i32, (h as f32 * SMALL / 2.0) as i32);
    [x + dx, y + dy, w - 2 * dx, h - 2 * dy]
}
const QUIET: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOZORDER.0 | SWP_NOOWNERZORDER.0 | SWP_NOACTIVATE.0 | SWP_ASYNCWINDOWPOS.0);
fn allowed(h: isize) -> bool {
    unsafe { SetWindowPos(hwnd(h), None, 0, 0, 0, 0, QUIET | SWP_NOMOVE | SWP_NOSIZE) }.is_ok()
}
fn set(h: isize, [x, y, w, hi]: Spot) {
    // Whoever does not want to be moved stays; whoever asked for it finds out.
    let _ = unsafe { SetWindowPos(hwnd(h), None, x, y, w, hi, QUIET) };
}

/// A window under way.
struct Trip {
    h: isize,
    to: Spot,
    /// Its four edges. So two that share a line keep the same distance all the way.
    edges: [Animated; 4],
    began: Instant,
    /// The last step: when, where to, and where it was before.
    told: Instant,
    asked: Spot,
    was: Spot,
}
fn edges([x, y, w, h]: Spot) -> [i32; 4] {
    [x, y, x + w, y + h]
}
impl Trip {
    fn new(h: isize, from: Spot, now: Instant) -> Trip {
        Trip { h, to: from, edges: edges(from).map(|e| Animated::new(e as f32)), began: now, told: now, asked: from, was: from }
    }
    fn go(&mut self, to: Spot, spring: Spring, now: Instant) {
        self.to = to;
        for (e, to) in self.edges.iter_mut().zip(edges(to)) {
            e.go(now, to as f32, Some(spring));
        }
    }
    /// Where it should be, and nothing when it has arrived.
    fn at(&self, now: Instant) -> Option<Spot> {
        let [l, t, r, b] = self.edges.each_ref().map(|e| e.value(now).round() as i32);
        let near = |a: Spot| a.iter().zip(self.to).all(|(a, b)| (a - b).abs() <= 1);
        let at = [l, t, (r - l).max(1), (b - t).max(1)];
        let rests = self.edges.iter().all(|e| e.settled(now) || e.at(now).1.abs() < 12.0);
        (!(near(at) && rests)).then_some(at)
    }
    /// Has it done the last step, or taken long enough?
    fn ready(&self, is: Spot, next: Spot, now: Instant) -> bool {
        let gone = now.saturating_duration_since(self.told);
        let paints = next[2..] != self.asked[2..];
        (is == self.asked || is != self.was || gone > PATIENCE) && (!paints || gone >= PAINT)
    }
    /// The next step. `false` when there is nothing left to do.
    fn step(&mut self, now: Instant) -> bool {
        let (h, w) = (self.h, hwnd(self.h));
        let Some(is) = whole(h) else { return false };
        if minimised(h) || in_hand(h) {
            return false;
        }
        if maximised(h) {
            // Not yet, or once more by the user.
            return now.saturating_duration_since(self.began) < GRACE;
        }
        let next = self.at(now).filter(|_| !unsafe { IsHungAppWindow(w) }.as_bool());
        let Some(next) = next else {
            set(h, self.to);
            return false;
        };
        if next != self.asked && self.ready(is, next, now) {
            set(h, next);
            (self.told, self.asked, self.was) = (now, next, is);
        }
        true
    }
}

fn run(rx: Receiver<Order>, under: Under) {
    let mut trips: Vec<Trip> = vec![];
    let done = |h: isize| {
        let mut u = under.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = u.get_mut(&h) {
            *n -= 1;
            if *n == 0 {
                u.remove(&h);
            }
        }
    };
    let mut last = Instant::now();
    loop {
        let first = if trips.is_empty() {
            let Ok(o) = rx.recv() else { return };
            Some(o)
        } else {
            None
        };
        for o in first.into_iter().chain(rx.try_iter()) {
            let now = Instant::now();
            match o {
                Order::Go { h, from, to, spring } => {
                    let old = trips.iter().position(|t| t.h == h).map(|i| trips.swap_remove(i));
                    let trip = match (old, from) {
                        (Some(t), None) => {
                            // Its order before is part of this one.
                            done(h);
                            Some(t)
                        }
                        (old, from) => {
                            if old.is_some() {
                                done(h);
                            }
                            from.or_else(|| whole(h)).map(|from| Trip::new(h, from, now))
                        }
                    };
                    match trip {
                        Some(mut t) => {
                            t.go(to, spring, now);
                            trips.push(t);
                        }
                        None => done(h),
                    }
                }
                Order::Stop(h) => {
                    if let Some(i) = trips.iter().position(|t| t.h == h) {
                        trips.swap_remove(i);
                        done(h);
                    }
                    done(h);
                }
                Order::Land => {
                    for t in trips.drain(..) {
                        set(t.h, t.to);
                        done(t.h);
                    }
                }
            }
        }
        let now = Instant::now();
        trips.retain_mut(|t| {
            let goes = t.step(now);
            if !goes {
                done(t.h);
            }
            goes
        });
        // With every picture on the screen. Where Windows does not wait for that, we do.
        let _ = unsafe { DwmFlush() };
        if last.elapsed() < Duration::from_millis(2) {
            std::thread::sleep(Duration::from_millis(6));
        }
        last = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::id;
    use windows::core::w;
    const SPRING: Spring = Spring::new(30.0, 1.0);

    #[test]
    fn two_that_share_a_line_keep_their_distance() {
        let t0 = Instant::now();
        let (mut a, mut b) = (Trip::new(1, [0, 0, 1000, 500], t0), Trip::new(2, [1010, 0, 500, 500], t0));
        a.go([0, 0, 700, 500], SPRING, t0);
        b.go([710, 0, 800, 500], SPRING, t0);
        let mut seen = vec![];
        for ms in (0..600).step_by(4) {
            let now = t0 + Duration::from_millis(ms);
            let (Some(x), Some(y)) = (a.at(now), b.at(now)) else { continue };
            assert!((y[0] - (x[0] + x[2]) - 10).abs() <= 1, "{x:?} {y:?}");
            assert_eq!(y[0] + y[2], 1510, "the edge that does not move stays");
            seen.push(y[0]);
        }
        assert!(seen.windows(2).all(|p| p[1] <= p[0]) && seen.len() > 20, "{seen:?}");
        assert_eq!(a.at(t0 + Duration::from_secs(2)), None);
        // On the way it is sent somewhere else: no jump.
        let mid = t0 + Duration::from_millis(40);
        let before = b.at(mid).unwrap();
        b.go([1010, 100, 500, 400], SPRING, mid);
        let after = b.at(mid).unwrap();
        assert!(before.iter().zip(after).all(|(a, b)| (a - b).abs() <= 1), "{before:?} {after:?}");
    }
    #[test]
    fn who_is_slow_gets_fewer_steps() {
        let t0 = Instant::now();
        let mut t = Trip::new(1, [0, 0, 400, 300], t0);
        (t.asked, t.was) = ([50, 0, 400, 300], [0, 0, 400, 300]);
        let at = |ms| t0 + Duration::from_millis(ms);
        let (moved, sized) = ([80, 0, 400, 300], [80, 0, 420, 300]);
        assert!(t.ready(t.asked, moved, at(1)) && !t.ready(t.asked, sized, at(1)) && t.ready(t.asked, sized, at(8)));
        assert!(!t.ready(t.was, moved, at(20)) && t.ready(t.was, moved, at(80)));
        assert!(t.ready([48, 0, 390, 300], moved, at(1)), "it has its own mind, but it has moved");
    }
    #[test]
    fn a_window_glides_to_its_place() {
        unsafe {
            let w = CreateWindowExW(WS_EX_NOACTIVATE, w!("STATIC"), w!("glide"), WS_OVERLAPPEDWINDOW, 50, 60, 400, 300, None, None, None, None).unwrap();
            let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
            let (h, mut g) = (id(w), Glide::default());
            let mut seen = vec![];
            let mut wait = |g: &Glide| {
                for _ in 0..300 {
                    // Asked first: the last step is a message as well, sent before the movement counts as done.
                    let done = !g.moves(h);
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&m);
                    }
                    seen.push(whole(h).unwrap());
                    if done {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(3));
                }
                std::mem::take(&mut seen)
            };
            assert!(g.go(h, [250, 160, 600, 400], Some(SPRING)) && g.moves(h));
            let mut way = wait(&g);
            way.dedup();
            assert_eq!(whole(h), Some([250, 160, 600, 400]));
            assert!(way.len() > 5, "it was seen on the way: {way:?}");
            assert!(g.go(h, [250, 160, 600, 400], Some(SPRING)) && !g.moves(h), "it is there already");
            // Out of the full size, and without a spring.
            let _ = ShowWindow(w, SW_MAXIMIZE);
            wait(&g);
            assert!(g.go(h, [100, 100, 500, 300], Some(SPRING)));
            wait(&g);
            assert!(!maximised(h));
            assert_eq!(whole(h), Some([100, 100, 500, 300]));
            assert!(g.go(h, [60, 60, 300, 300], None));
            wait(&g);
            assert_eq!(whole(h), Some([60, 60, 300, 300]));
            // The program ends: everybody arrives at once.
            assert!(g.go(h, [400, 60, 300, 300], Some(Spring::new(1.0, 1.0))));
            wait_a_little(w);
            g.land();
            wait(&g);
            assert_eq!(whole(h), Some([400, 60, 300, 300]));
            // Or it is stopped, and stays where it is.
            assert!(g.go(h, [60, 60, 300, 300], Some(Spring::new(1.0, 1.0))));
            wait_a_little(w);
            g.halt();
            wait(&g);
            let is = whole(h).unwrap();
            assert!(!g.moves(h) && is[0] > 60 && is[0] <= 400, "{is:?}");
            // One that goes away on the way.
            assert!(g.go(h, [60, 60, 300, 300], Some(SPRING)));
            DestroyWindow(w).unwrap();
            for _ in 0..200 {
                if !g.moves(h) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(!g.moves(h));
            assert!(!g.go(h, [0, 0, 100, 100], Some(SPRING)));
        }
    }
    fn wait_a_little(w: HWND) {
        unsafe {
            let mut m = MSG::default();
            for _ in 0..10 {
                while PeekMessageW(&mut m, Some(w), 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}
