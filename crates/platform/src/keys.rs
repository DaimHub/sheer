//! The keys the shell answers instead of Windows. The hook has a thread to itself: whatever the
//! rest of the program does, typing stays immediate.
use crate::Post;
use smooth_core::config::WinKey;
use smooth_core::keys::{Chord, Does, Held};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// A shortcut, and which one it is if there is a row of them.
    Does(Does, u8),
    /// Alt+Tab pressed; true goes backwards.
    Switch(bool),
    /// Alt released: go to the chosen window.
    SwitchDone,
    /// A key pressed while the switcher is open.
    SwitchKey(u16),
    VolumeUp,
    VolumeDown,
    Mute,
    /// A shortcut that belongs to Windows, but Windows did not get to see it. With Shift?
    Native(u16, bool),
    /// The Windows key is down and nothing else was pressed yet, or no longer. Only told while somebody wants to know.
    Win(bool),
    /// While we listen for a new shortcut: what is held so far, and what was pressed then.
    Holds(Held),
    Heard(Chord),
}

pub static ALT_TAB: AtomicBool = AtomicBool::new(false);
pub static VOLUME: AtomicBool = AtomicBool::new(false);
/// What the Windows key does on its own.
static ALONE: AtomicU8 = AtomicU8::new(0);
static GAME: AtomicBool = AtomicBool::new(false);
/// Whether somebody wants to know how long the Windows key is held.
pub static WATCH_WIN: AtomicBool = AtomicBool::new(false);
/// Something was shown because it was held, and looked at for a while. Then letting go of it is no press on its own.
static LOOKED: AtomicBool = AtomicBool::new(false);
/// The shortcuts that are ours, and a number that goes up when they change. The hook has a copy, so it never has to wait.
static BOUND: Mutex<Vec<(Chord, Does)>> = Mutex::new(vec![]);
static TURN: AtomicU32 = AtomicU32::new(0);
/// Until when we listen for a new shortcut, in milliseconds since the start of Windows. Nothing gets to anybody else then, so
/// it has to end by itself.
static LISTEN: AtomicU64 = AtomicU64::new(0);

/// Answer these from now on.
pub fn bind(all: Vec<(Chord, Does)>, alone: WinKey, game: bool) {
    ALONE.store(alone as u8, Relaxed);
    GAME.store(game, Relaxed);
    let mut now = BOUND.lock().unwrap_or_else(|e| e.into_inner());
    if *now != all {
        *now = all;
        TURN.fetch_add(1, Relaxed);
    }
}
/// Somebody holds the Windows key to look at something.
pub fn looked() {
    LOOKED.store(true, Relaxed);
}
/// Is it still held? Where it was let go of may be out of our sight.
pub fn win_down() -> bool {
    [VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}
/// Tell what is pressed next instead of doing anything with it, for at most so long. With 0 it is over.
pub fn listen(seconds: u64) {
    let now = unsafe { GetTickCount64() };
    LISTEN.store(if seconds == 0 { 0 } else { now + seconds * 1000 }, Relaxed);
}
/// What is printed on a key, as far as that depends on the keyboard.
pub fn name(key: u16) -> Option<String> {
    let c = unsafe { MapVirtualKeyW(key as u32, MAPVK_VK_TO_CHAR) } & 0xFFFF;
    char::from_u32(c).filter(|c| !c.is_control() && *c != ' ').map(|c| c.to_uppercase().collect())
}
/// Does this write something, as on many keyboards Ctrl and Alt do together with some keys?
pub fn writes(c: Chord) -> Option<char> {
    if !c.held.ctrl || !c.held.alt || c.held.win {
        return None;
    }
    let mut keys = [0u8; 256];
    for (on, k) in [(true, VK_CONTROL), (true, VK_MENU), (c.held.shift, VK_SHIFT)] {
        keys[k.0 as usize] = if on { 0x80 } else { 0 };
    }
    let mut out = [0u16; 8];
    // 4: only have a look, without disturbing an accent that waits for its letter.
    let n = unsafe { ToUnicodeEx(c.key as u32, MapVirtualKeyW(c.key as u32, MAPVK_VK_TO_VSC), &keys, &mut out, 4, None) };
    let first = char::decode_utf16(out.iter().copied()).next()?.ok()?;
    (n != 0 && !first.is_control()).then_some(first)
}
/// Has another program asked Windows for these keys? Ours are first all the same.
pub fn wanted(c: Chord) -> bool {
    if c.held.win {
        // Many of these are taken by Windows itself.
        return false;
    }
    let mut held = HOT_KEY_MODIFIERS::default();
    for (on, m) in [(c.held.ctrl, MOD_CONTROL), (c.held.alt, MOD_ALT), (c.held.shift, MOD_SHIFT)] {
        if on {
            held |= m;
        }
    }
    const ID: i32 = 0x504C;
    unsafe {
        match RegisterHotKey(None, ID, held, c.key as u32) {
            Ok(()) => UnregisterHotKey(None, ID).is_err(),
            Err(e) => e.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult(),
        }
    }
}

/// Set by the shell while the window switcher is open.
pub static SWITCHING: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// Tells that thread to put the hook there again.
const AGAIN: u32 = WM_APP;
/// When keys for a screenshot were pressed last, in milliseconds since the start of Windows; 0 for never.
static SNIP: AtomicU64 = AtomicU64::new(0);

/// Seconds since keys for a screenshot were pressed: Print Screen or Win+Shift+S.
pub fn since_snip() -> Option<u64> {
    let t = SNIP.load(Relaxed);
    (t != 0).then(|| unsafe { GetTickCount64() }.saturating_sub(t) / 1000)
}

/// What to do with one key event. No system calls, so it can be tested.
#[derive(Debug)]
struct Machine {
    win: bool,
    /// By a finger, not by a program.
    by_hand: bool,
    /// Windows itself has seen a Win key held during this press.
    win_async: bool,
    /// Hardware timestamp when `win` became true.
    win_at: u32,
    /// Something else was pressed while Win was down, and Windows saw it.
    used: bool,
    /// Something was pressed and we kept it, so Windows thinks Win was pressed alone.
    kept: bool,
    /// See `LOOKED`.
    looked: bool,
    /// Ctrl, Alt or Shift was held too, as at the beginning of a shortcut. Then letting go of Win does not mean Start.
    with: bool,
    alt: bool,
    /// Alt as Windows held it before this event. A remapping tool may swallow the Alt that we saw and send Win instead.
    held_alt: bool,
    shift: bool,
    alt_kept: bool,
    /// Windows does not know that Win is down, see `On::deaf`.
    hidden: bool,
    down: [bool; 256],
    /// Keys whose press never got to Windows.
    eaten: [bool; 256],
    /// The last key of a new shortcut. Its repeats are nobody's business.
    heard: u16,
}
impl Default for Machine {
    fn default() -> Self {
        Self {
            win: false,
            by_hand: false,
            win_async: false,
            win_at: 0,
            used: false,
            kept: false,
            looked: false,
            with: false,
            alt: false,
            held_alt: false,
            shift: false,
            alt_kept: false,
            hidden: false,
            down: [false; 256],
            eaten: [false; 256],
            heard: 0,
        }
    }
}
#[derive(Debug, PartialEq, Default)]
struct Verdict {
    swallow: bool,
    /// Slip a meaningless key in, so that releasing Win or Alt does not count as pressing it alone.
    mask: bool,
    key: Option<Key>,
}
struct On<'a> {
    /// What the Windows key does on its own.
    alone: WinKey,
    /// Only a few keys are ours, and Ctrl or Shift may be held for the game.
    game: bool,
    bound: &'a [(Chord, Does)],
    alt_tab: bool,
    volume: bool,
    switching: bool,
    /// Windows refuses the keys we would slip in. Some games see to that, even while they are minimised. Then the only
    /// way to keep its Start menu closed is not to tell it about Win at all.
    deaf: bool,
}

impl Machine {
    /// Win is held, and nothing has come of it so far.
    fn waiting(&self) -> bool {
        self.win && !self.used && !self.kept && !self.with
    }
    /// Some releases never arrive: after Win+L they go to the lock screen, and a program
    /// running as administrator keeps its keys to itself. Without this the letters typed next
    /// would be taken for shortcuts.
    /// `h` is what Windows sees held.
    fn agree(&mut self, vk: u16, h: Held, now: u32) {
        let win = matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN);
        self.held_alt = h.alt;
        if matches!(VIRTUAL_KEY(vk), VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_SHIFT | VK_LCONTROL | VK_RCONTROL) {
            // These change with this very event.
            return;
        }
        if self.win && !win && self.hidden {
            // Windows is no help here. Long after the last key it was let go of where we could not see it.
            if now.wrapping_sub(self.win_at) >= 5000 {
                (self.win, self.used, self.hidden) = (false, true, false);
                self.down[VK_LWIN.0 as usize] = false;
                self.down[VK_RWIN.0 as usize] = false;
            }
        } else if self.win && !win {
            if h.win {
                self.win_async = true;
            } else if self.win_async || self.used || now.wrapping_sub(self.win_at) >= 2000 {
                self.used = true;
                self.win = false;
                self.win_async = false;
                self.down[VK_LWIN.0 as usize] = false;
                self.down[VK_RWIN.0 as usize] = false;
            }
        }
        self.alt &= h.alt;
        self.shift &= h.shift;
        if !h.ctrl {
            self.down[VK_LCONTROL.0 as usize] = false;
            self.down[VK_RCONTROL.0 as usize] = false;
        }
    }
    /// A release has to go where the press went. If Windows saw one and not the other, the key
    /// would stay down for every program.
    fn step(&mut self, vk: u16, down: bool, on: &On, now: u32, injected: bool) -> Verdict {
        let i = vk as usize & 255;
        if matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN) {
            // Whoever keeps Win back for a moment sends it again while the finger is still on it. Without a finger on it,
            // it is a press like any other: from a remote desktop, or the button of a mouse.
            if injected && (self.win && self.by_hand || !down && !self.down[i]) {
                return Verdict::default();
            }
            if down && !self.win {
                self.by_hand = !injected;
            }
        }
        let was = std::mem::replace(&mut self.down[i], down);
        if self.heard == vk {
            if was && down {
                return Verdict { swallow: true, ..Default::default() };
            }
            self.heard = 0;
        }
        let mut out = self.decide(vk, down, was, injected, on, now);
        if !down {
            out.swallow = std::mem::take(&mut self.eaten[i]);
        } else if !out.swallow {
            self.eaten[i] = false;
        } else if !was {
            self.eaten[i] = true;
        }
        out
    }
    fn decide(&mut self, vk: u16, down: bool, was: bool, injected: bool, on: &On, now: u32) -> Verdict {
        let v = VIRTUAL_KEY(vk);
        let mut out = Verdict::default();
        match v {
            VK_LWIN | VK_RWIN => {
                if down {
                    if !was && !self.win {
                        let with = self.alt || self.shift || self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize];
                        (self.win, self.win_async, self.used, self.with, self.kept, self.win_at) = (true, false, false, with, false, now);
                        self.looked = false;
                        self.hidden = on.deaf && on.alone != WinKey::Windows;
                    }
                    if self.hidden {
                        self.win_at = now;
                        out.swallow = true;
                    }
                } else if !self.down[VK_LWIN.0 as usize] && !self.down[VK_RWIN.0 as usize] {
                    self.win_async = false;
                    self.kept |= std::mem::take(&mut self.looked);
                    let active = std::mem::replace(&mut self.win, false);
                    // Still holding an Alt that came after Win, even one whose press passed for a repeat above.
                    self.used |= self.held_alt && !self.with;
                    // In a game Ctrl or Shift is often held for the game itself.
                    if active && !self.used && (self.kept || on.alone != WinKey::Windows && (on.game || !self.with)) {
                        // Again, for those who hold Win back and give it to Windows only after the other key.
                        out.mask = true;
                        if !self.kept && !self.with && on.alone == WinKey::Start {
                            out.key = Some(START);
                        }
                    }
                }
                return out;
            }
            VK_LMENU | VK_RMENU | VK_MENU => {
                if !down {
                    if on.switching {
                        out.key = Some(Key::SwitchDone);
                    }
                    out.mask = std::mem::take(&mut self.alt_kept);
                }
                self.alt = down;
                // Not for the release or the repeats of an Alt that Windows never saw.
                self.used |= self.win && (self.held_alt || down && (injected || !was));
                return out;
            }
            VK_LSHIFT | VK_RSHIFT | VK_SHIFT => {
                self.shift = down;
                self.with |= self.win && down;
                return out;
            }
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL => {
                self.used |= self.win && down;
                return out;
            }
            _ => {}
        }
        if on.volume && !self.win {
            let k = match v {
                VK_VOLUME_UP => Some(Key::VolumeUp),
                VK_VOLUME_DOWN => Some(Key::VolumeDown),
                VK_VOLUME_MUTE => Some(Key::Mute),
                _ => None,
            };
            if let Some(k) = k {
                return Verdict { swallow: true, mask: false, key: (down && !(was && k == Key::Mute)).then_some(k) };
            }
        }
        if v == VK_TAB && self.alt && !self.win && on.alt_tab {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::Switch(self.shift)) };
        }
        // Ctrl+Esc is the standard Windows fallback for Start; Ctrl+Shift+Esc stays Task Manager.
        if on.alone == WinKey::Start && v == VK_ESCAPE && !self.win && !self.alt && !self.shift && (self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize]) {
            return Verdict { swallow: true, mask: false, key: (down && !was).then_some(START) };
        }
        if on.switching && self.alt {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::SwitchKey(vk)) };
        }
        let held = Held { win: self.win, ctrl: self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize], alt: self.alt, shift: self.shift };
        if let Some(key) = on.bound.iter().find_map(|(c, d)| Some(Key::Does(*d, d.meant(*c, held, vk)?))) {
            // Neither Win nor Alt may count as pressed alone, whichever is let go first.
            self.kept |= self.win;
            self.alt_kept |= self.alt;
            // Holding the keys for the size goes on with it. A window that ran around the screen would be of no use.
            let again = matches!(key, Key::Does(Does::Size, _));
            // At once: under load the release of Win may get to Windows without us.
            return Verdict { swallow: true, mask: self.win && down && !was, key: (down && (again || !was)).then_some(key) };
        }
        if self.win {
            if down {
                self.used = true;
            }
            if self.hidden {
                self.win_at = now;
                let alone = !self.alt && !self.down[VK_LCONTROL.0 as usize] && !self.down[VK_RCONTROL.0 as usize];
                if alone && native(v, self.shift) {
                    return Verdict { swallow: true, mask: false, key: (down && !was).then_some(Key::Native(vk, self.shift)) };
                }
            }
        }
        out
    }

    /// The same while we listen for a new shortcut. Windows sees nothing of it, so none of it may count afterwards.
    fn hear(&mut self, vk: u16, down: bool) -> Verdict {
        let i = vk as usize & 255;
        let was = std::mem::replace(&mut self.down[i], down);
        const HELD: [[VIRTUAL_KEY; 3]; 4] = [[VK_LWIN, VK_RWIN, VK_RWIN], [VK_LCONTROL, VK_RCONTROL, VK_CONTROL], [VK_LMENU, VK_RMENU, VK_MENU], [VK_LSHIFT, VK_RSHIFT, VK_SHIFT]];
        let [win, ctrl, alt, shift] = HELD.map(|keys| keys.iter().any(|k| self.down[k.0 as usize]));
        let held = Held { win, ctrl, alt, shift };
        if HELD.iter().flatten().any(|k| k.0 == vk) {
            let is_win = matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN);
            if down {
                if !was {
                    self.eaten[i] = true;
                    // On its own as long as nothing else comes along.
                    self.with = !is_win || held != Chord::WIN.held;
                }
                return Verdict { swallow: self.eaten[i], mask: false, key: (!was).then_some(Key::Holds(held)) };
            }
            let ours = std::mem::take(&mut self.eaten[i]);
            let alone = is_win && !self.with && held == Held::default();
            return Verdict { swallow: ours, mask: false, key: ours.then_some(if alone { Key::Heard(Chord::WIN) } else { Key::Holds(held) }) };
        }
        if !down {
            return Verdict { swallow: std::mem::take(&mut self.eaten[i]), ..Default::default() };
        }
        if was {
            // It went down before we began to listen.
            return Verdict { swallow: true, ..Default::default() };
        }
        // Letting go of Win now is no shortcut of its own.
        (self.eaten[i], self.heard, self.with) = (true, vk, true);
        Verdict { swallow: true, mask: false, key: Some(Key::Heard(Chord { held, key: vk })) }
    }
}

/// The shortcuts of Windows that the shell can carry out by itself.
fn native(v: VIRTUAL_KEY, shift: bool) -> bool {
    if shift {
        v == VK_S
    } else {
        matches!(v, VK_D | VK_E | VK_G | VK_I | VK_L | VK_M | VK_P | VK_R | VK_UP | VK_DOWN)
    }
}

const START: Key = Key::Does(Does::Start, 0);

#[derive(Default)]
struct Mine {
    machine: Machine,
    post: Option<Post<Key>>,
    /// Our copy of what is bound, and its number.
    bound: Vec<(Chord, Does)>,
    turn: u32,
}
thread_local! {
    static STATE: RefCell<Mine> = RefCell::default();
}

const OURS: usize = 0x534d_4f4f;

/// Windows did not take the last key that we slipped in, see `On::deaf`.
static REFUSED: AtomicBool = AtomicBool::new(false);

/// Whether to try out if Windows takes our keys before it sees Win. Other programs see that key too, and some lose the next
/// letter over it. So only in a game, and outside of one after Windows has refused a key.
fn should_probe(vk: u16, down: bool, win_held: bool, other_held: bool, on: &On, refused: bool) -> bool {
    down && matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN) && !win_held && on.alone != WinKey::Windows && (on.game || refused && !other_held)
}

/// False if Windows did not take it.
fn mask_key() -> bool {
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    let taken = unsafe { SendInput(&[press(NOTHING, false), press(NOTHING, true)], size_of::<INPUT>() as i32) == 2 };
    REFUSED.store(!taken, Relaxed);
    taken
}

fn press(v: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } }
}
/// Press Ctrl+V for the user.
pub fn paste() {
    unsafe {
        SendInput(&[press(VK_CONTROL, false), press(VK_V, false), press(VK_V, true), press(VK_CONTROL, true)], size_of::<INPUT>() as i32);
    }
}
/// Is something held down that would turn Ctrl+V into something else, or Enter, which would repeat?
pub fn busy() -> bool {
    [VK_LWIN, VK_RWIN, VK_SHIFT, VK_CONTROL, VK_MENU, VK_RETURN, VK_V].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                let injected = k.flags.contains(LLKHF_INJECTED);
                let vk = k.vkCode as u16;
                let is = VIRTUAL_KEY(vk);
                let v = STATE.with_borrow_mut(|Mine { machine: m, post, bound, turn }| {
                    let tell = |key: Key| {
                        if let Some(p) = post.as_ref() {
                            p(key);
                        }
                    };
                    let until = LISTEN.load(Relaxed);
                    if until != 0 && GetTickCount64() < until {
                        let v = m.hear(vk, down);
                        if matches!(v.key, Some(Key::Heard(_))) {
                            LISTEN.store(0, Relaxed);
                        }
                        v.key.into_iter().for_each(tell);
                        return v;
                    }
                    let now = TURN.load(Relaxed);
                    if *turn != now {
                        if let Ok(b) = BOUND.try_lock() {
                            (*bound, *turn) = (b.clone(), now);
                        }
                    }
                    let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
                    if is == VK_SNAPSHOT || down && is == VK_S && held(VK_SHIFT) && (held(VK_LWIN) || held(VK_RWIN)) {
                        SNIP.store(GetTickCount64(), Relaxed);
                    }
                    let h = Held { win: held(VK_LWIN) || held(VK_RWIN), alt: held(VK_MENU), shift: held(VK_SHIFT), ctrl: held(VK_CONTROL) };
                    m.agree(vk, h, k.time);
                    let mut on = On {
                        alone: *WinKey::ALL.get(ALONE.load(Relaxed) as usize).unwrap_or(&WinKey::Windows),
                        bound,
                        alt_tab: ALT_TAB.load(Relaxed),
                        volume: VOLUME.load(Relaxed),
                        switching: SWITCHING.load(Relaxed),
                        game: GAME.load(Relaxed),
                        deaf: false,
                    };
                    let other = h.ctrl || h.alt || h.shift || m.alt || m.shift || m.down[VK_LCONTROL.0 as usize] || m.down[VK_RCONTROL.0 as usize];
                    // Tried out before it matters: once Windows has seen Win it is too late.
                    on.deaf = should_probe(vk, down, m.win, other, &on, REFUSED.load(Relaxed)) && !mask_key();
                    if on.switching && !m.alt && !h.alt {
                        // Alt was released where we could not see it.
                        SWITCHING.store(false, Relaxed);
                        tell(Key::SwitchDone);
                    }
                    let (watched, waited) = (WATCH_WIN.load(Relaxed), m.waiting());
                    m.looked |= LOOKED.swap(false, Relaxed);
                    let v = m.step(vk, down, &on, k.time, injected);
                    if m.waiting() != waited && (watched || waited) {
                        tell(Key::Win(!waited));
                    }
                    if v.key == Some(Key::Native(VK_S.0, true)) {
                        SNIP.store(GetTickCount64(), Relaxed);
                    }
                    if let Some(key) = v.key {
                        // Before the shell gets to it, so the next key already goes to the switcher.
                        if matches!(key, Key::Switch(_)) {
                            SWITCHING.store(true, Relaxed);
                        }
                        tell(key);
                    }
                    v
                });
                if v.mask {
                    mask_key();
                }
                if v.swallow {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Install the hook. Does nothing if it is already there.
pub fn start(post: Post<Key>) {
    if THREAD.load(Relaxed) != 0 {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("keys", move || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        STATE.set(Mine { post: Some(post), ..Default::default() });
        let hang = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0).ok();
        let mut h = hang();
        // There is something to write to before anybody knows of us.
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == AGAIN {
                // The new one first, so that no key slips through in between.
                if let Some(old) = hang().and_then(|new| h.replace(new)) {
                    let _ = UnhookWindowsHookEx(old);
                }
            }
        }
        if let Some(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
        THREAD.store(0, Relaxed);
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}
/// Windows takes a hook away without a word if it once did not answer in time, as may happen around standby. So it is put there again
/// whenever somebody comes back to the computer.
pub fn renew() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        let _ = unsafe { PostThreadMessageW(t, AGAIN, WPARAM(0), LPARAM(0)) };
    }
}
/// Remove the hook entirely.
pub fn stop() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        SWITCHING.store(false, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::Config;
    /// What is switched on.
    #[derive(Clone, Copy)]
    struct Set {
        win_only: bool,
        win: bool,
        alt_tab: bool,
        volume: bool,
        clips: bool,
        notes: bool,
        desks: bool,
        own: bool,
        talks: bool,
        tiles: bool,
        tiled: bool,
        switching: bool,
        deaf: bool,
    }
    const ALL: Set =
        Set { win_only: false, win: true, alt_tab: true, volume: true, clips: true, notes: true, desks: true, own: true, talks: false, tiles: true, tiled: false, switching: false, deaf: false };
    impl Set {
        fn bound(self) -> Vec<(Chord, Does)> {
            let mut c = Config::default();
            (c.general.win_key, c.home.notifications) = (self.win, self.notes);
            let on = |d: &Does| match d {
                Does::Clips => self.clips,
                Does::Space => self.desks,
                Does::Mute => self.talks,
                Does::Tile | Does::TileWay => self.tiles,
                Does::Focus | Does::Swap | Does::Size => self.tiles && self.tiled,
                Does::Sums | Does::Todo | Does::Mail | Does::Downloads | Does::Memos | Does::Phone | Does::Call => self.own,
                _ => true,
            };
            Does::ALL.into_iter().filter(on).flat_map(|d| c.chords(d).into_iter().map(move |k| (k, d))).collect()
        }
        fn on(self, bound: &[(Chord, Does)]) -> On<'_> {
            let alone = if self.win || self.win_only { WinKey::Start } else { WinKey::Windows };
            On { alone, game: self.win_only, bound, alt_tab: self.alt_tab, volume: self.volume, switching: self.switching, deaf: self.deaf }
        }
    }
    fn step(m: &mut Machine, vk: u16, down: bool, set: &Set, now: u32, injected: bool) -> Verdict {
        m.step(vk, down, &set.on(&set.bound()), now, injected)
    }
    fn run(m: &mut Machine, set: &Set, keys: &[(u16, bool)]) -> Vec<Verdict> {
        let bound = set.bound();
        keys.iter().map(|k| m.step(k.0, k.1, &set.on(&bound), 0, false)).collect()
    }
    const LWIN: u16 = VK_LWIN.0;
    const ALT: u16 = VK_LMENU.0;
    const TAB: u16 = VK_TAB.0;

    #[test]
    fn win_alone_opens_start_and_hides_it_from_windows() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(START) });
        assert!(v.iter().all(|v| !v.swallow));
    }
    #[test]
    fn held_to_look_at_something_it_opens_nothing() {
        for alone in [Set { ..ALL }, Set { win: false, ..ALL }] {
            let mut m = Machine::default();
            assert!(!m.waiting());
            step(&mut m, LWIN, true, &alone, 0, false);
            assert!(m.waiting());
            m.looked = true;
            step(&mut m, LWIN, true, &alone, 500, false);
            let v = step(&mut m, LWIN, false, &alone, 900, false);
            assert_eq!((v, m.waiting()), (Verdict { swallow: false, mask: true, key: None }, false), "neither ours nor that of Windows");
            // The next time it does what it always does.
            step(&mut m, LWIN, true, &alone, 1000, false);
            let v = step(&mut m, LWIN, false, &alone, 1100, false);
            assert_eq!(v.key, alone.win.then_some(START));
        }
        // Whatever comes along ends it.
        for k in [0x33, VK_E.0, ALT, VK_LCONTROL.0, VK_LSHIFT.0] {
            let mut m = Machine::default();
            run(&mut m, &ALL, &[(LWIN, true), (k, true)]);
            assert!(!m.waiting(), "{k}");
        }
        // Looked at and released where we could not see it: the next press is a press.
        let mut m = Machine { looked: true, ..Default::default() };
        assert_eq!(run(&mut m, &ALL, &[(LWIN, true), (LWIN, false)])[1].key, Some(START));
    }
    #[test]
    fn windows_shortcuts_stay_with_windows() {
        // Win+E, Win+Shift+S
        for keys in [&[(LWIN, true), (0x45, true), (0x45, false), (LWIN, false)][..], &[(LWIN, true), (VK_LSHIFT.0, true), (0x53, true), (0x53, false), (VK_LSHIFT.0, false), (LWIN, false)]] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn game_mode_keeps_win_combinations_native() {
        let on = Set {
            win_only: true,
            win: false,
            alt_tab: false,
            volume: false,
            clips: false,
            notes: false,
            desks: false,
            own: false,
            talks: false,
            tiles: false,
            tiled: false,
            switching: false,
            deaf: false,
        };
        for win in [LWIN, VK_RWIN.0] {
            let press = [(win, true), (win, false)];
            assert_eq!(run(&mut Machine::default(), &on, &press)[1], Verdict { swallow: false, mask: true, key: Some(START) });
            for key in [VK_A.0, VK_S.0, VK_V.0, VK_E.0, VK_1.0] {
                let chord = [(win, true), (key, true), (key, false), (win, false)];
                assert!(run(&mut Machine::default(), &on, &chord).iter().all(|v| *v == Verdict::default()));
            }
        }
        let keys = [(ALT, true), (TAB, true), (TAB, false), (ALT, false), (VK_VOLUME_UP.0, true), (VK_VOLUME_UP.0, false)];
        assert!(run(&mut Machine::default(), &on, &keys).iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn when_windows_takes_no_keys_from_us() {
        for on in [Set { deaf: true, ..ALL }, Set { deaf: true, win_only: true, win: false, clips: false, notes: false, ..ALL }] {
            // On its own: Windows hears nothing of it, so it cannot open its Start either.
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
            assert!(v.iter().all(|v| v.swallow));
            assert_eq!((v[0].key, v[1].key, v[2].key), (None, None, Some(START)));
            // What Windows would do with it is left to the shell, and what nobody can do goes to the game.
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (VK_E.0, true), (VK_E.0, false), (VK_W.0, true), (VK_W.0, false), (LWIN, false), (VK_E.0, true)]);
            assert_eq!((v[1].key, v[1].swallow, v[2].swallow), (Some(Key::Native(VK_E.0, false)), true, true));
            assert!(v[3..5].iter().all(|v| *v == Verdict::default()));
            assert_eq!((v[5].swallow, v[5].key), (true, None), "Start must not open afterwards");
            assert_eq!(v[6], Verdict::default());
        }
        let v = run(&mut Machine::default(), &Set { deaf: true, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!((v[1].key, v[3].key), (Some(Key::Does(Does::App, 3)), None));
        // Win left to Windows stays with Windows, whatever becomes of our keys.
        let v = run(&mut Machine::default(), &Set { deaf: true, win: false, ..ALL }, &[(LWIN, true), (LWIN, false)]);
        assert!(v.iter().all(|v| !v.swallow && v.key.is_none()));
        // Several while it is held, although Windows says that it is not.
        let mut m = Machine::default();
        let on = Set { deaf: true, ..ALL };
        let none = Held { win: false, alt: false, shift: false, ctrl: false };
        let mut at = |vk: u16, down: bool, now: u32| {
            m.agree(vk, none, now);
            step(&mut m, vk, down, &on, now, false)
        };
        at(LWIN, true, 0);
        for t in [1000, 3000, 6000] {
            assert_eq!(at(VK_UP.0, true, t).key, Some(Key::Native(VK_UP.0, false)));
            at(VK_UP.0, false, t + 50);
        }
        assert_eq!(at(VK_E.0, true, 20_000), Verdict::default(), "nobody holds it for that long");
    }
    #[test]
    fn game_switcher_works_with_or_without_start() {
        for win_only in [false, true] {
            let on = Set {
                win_only,
                win: false,
                alt_tab: true,
                volume: false,
                clips: false,
                notes: false,
                desks: false,
                own: false,
                talks: false,
                tiles: false,
                tiled: false,
                switching: false,
                deaf: false,
            };
            let mut m = Machine::default();
            let start = run(&mut m, &on, &[(ALT, true), (TAB, true)]);
            assert_eq!(start[1], Verdict { swallow: true, mask: false, key: Some(Key::Switch(false)) });
            let switching = Set { switching: true, ..on };
            let next = run(&mut m, &switching, &[(TAB, false), (VK_LSHIFT.0, true), (TAB, true), (TAB, false), (VK_LSHIFT.0, false), (ALT, false)]);
            assert!(next[0].swallow);
            assert_eq!(next[2].key, Some(Key::Switch(true)));
            assert_eq!(next[5].key, Some(Key::SwitchDone));
        }
    }
    #[test]
    fn numbered_apps() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x33, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::App, 3)) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
    }
    #[test]
    fn keys_for_sharing_the_screen() {
        const CTRL: u16 = VK_LCONTROL.0;
        const SHIFT: u16 = VK_LSHIFT.0;
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(CTRL, true), (ALT, true), (VK_G.0, true), (VK_G.0, true), (VK_G.0, false), (SHIFT, true), (VK_G.0, true), (VK_G.0, false), (SHIFT, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: false, key: Some(Key::Does(Does::Tile, 0)) });
        assert_eq!(v[3], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert!(v[4].swallow);
        assert_eq!(v[6].key, Some(Key::Does(Does::TileWay, 0)));
        assert!(run(&mut m, &ALL, &[(ALT, false), (CTRL, false)]).iter().all(|v| !v.swallow && v.key.is_none()));
        // Ctrl+G and Alt+G belong to others, and so does everything while the keys are not ours.
        for (on, with) in [(ALL, vec![CTRL]), (ALL, vec![ALT]), (Set { tiles: false, ..ALL }, vec![CTRL, ALT])] {
            let mut m = Machine::default();
            for k in with {
                step(&mut m, k, true, &on, 0, false);
            }
            assert_eq!(run(&mut m, &on, &[(VK_G.0, true)])[0], Verdict::default());
        }
        // The arrows only while there is something to arrange.
        let on = Set { tiled: true, ..ALL };
        let mut m = Machine::default();
        run(&mut m, &on, &[(LWIN, true), (ALT, true)]);
        let v = run(&mut m, &on, &[(VK_LEFT.0, true), (VK_LEFT.0, true), (VK_LEFT.0, false), (SHIFT, true), (VK_DOWN.0, true), (VK_DOWN.0, true), (VK_DOWN.0, false), (VK_LEFT.0, true)]);
        assert_eq!((v[0].key, v[1].key, v[1].swallow, v[2].swallow), (Some(Key::Does(Does::Swap, 0)), None, true, true));
        assert_eq!((v[4].key, v[5].key), (Some(Key::Does(Does::Size, 3)), Some(Key::Does(Does::Size, 3))), "this one goes on");
        assert_eq!(v[7].key, Some(Key::Does(Does::Size, 0)));
        let v = run(&mut m, &on, &[(SHIFT, false), (ALT, false), (LWIN, false)]);
        assert_eq!((v[2].swallow, v[2].key), (false, None), "start must not open afterwards");
        let mut m = Machine::default();
        assert_eq!(run(&mut m, &ALL, &[(LWIN, true), (ALT, true), (VK_LEFT.0, true)])[2], Verdict::default());
        // Without Alt they lead to the window there. Otherwise Windows moves the one in front.
        let v = run(&mut Machine::default(), &on, &[(LWIN, true), (VK_UP.0, true), (VK_UP.0, false), (LWIN, false)]);
        assert_eq!((v[1].key, v[1].swallow, v[3].key), (Some(Key::Does(Does::Focus, 1)), true, None));
        assert_eq!(run(&mut Machine::default(), &ALL, &[(LWIN, true), (VK_UP.0, true)])[1], Verdict::default());
    }
    #[test]
    fn win_alt_and_a_number() {
        // In either order, with and without the Windows key itself.
        for on in [ALL, Set { win: false, ..ALL }] {
            for keys in [[(LWIN, true), (ALT, true)], [(ALT, true), (LWIN, true)]] {
                let mut m = Machine::default();
                run(&mut m, &on, &keys);
                let v = run(&mut m, &on, &[(0x30, true), (0x30, true), (0x30, false), (0x32, true), (0x32, false)]);
                assert_eq!(v[0], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Space, 0)) });
                assert_eq!(v[1], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
                assert!(v[2].swallow);
                assert_eq!(v[3].key, Some(Key::Does(Does::Space, 2)));
                // Neither Start nor the menu of the window in front opens afterwards.
                let v = run(&mut m, &on, &[(ALT, false), (LWIN, false)]);
                assert_eq!(v[0], Verdict { swallow: false, mask: true, key: None });
                assert_eq!((v[1].swallow, v[1].key), (false, None));
            }
        }
        // Otherwise it is the list of an app on the taskbar; with Ctrl or Shift, and with AltGr, it is not ours.
        const CTRL: u16 = VK_LCONTROL.0;
        for (on, with) in [(Set { desks: false, ..ALL }, ALT), (ALL, CTRL), (ALL, VK_LSHIFT.0)] {
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (ALT, true), (with, true), (0x31, true), (0x31, false)]);
            assert!(v.iter().all(|v| *v == Verdict::default()));
        }
        let v = run(&mut Machine::default(), &ALL, &[(ALT, true), (0x31, true), (0x31, false), (ALT, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()), "Alt and a number alone");
    }
    #[test]
    fn win_alt_and_a_letter() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (ALT, true), (0x43, true), (0x43, true), (0x43, false), (0x44, true), (0x44, false), (ALT, false), (LWIN, false)]);
        assert_eq!((&v[2], v[3].key, v[3].swallow, v[4].swallow), (&Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Sums, 0)) }, None, true, true));
        assert_eq!((v[5].key, v[7].mask, v[8].key), (Some(Key::Does(Does::Todo, 0)), true, None), "and neither Start nor a menu opens afterwards");
        // The Game Bar keeps its own, Win+C and Alt+C are somebody else's, and AltGr only writes.
        const CTRL: u16 = VK_LCONTROL.0;
        for keys in [
            &[(LWIN, true), (ALT, true), (0x4D, true)][..],
            &[(LWIN, true), (0x43, true)],
            &[(ALT, true), (0x43, true)],
            &[(LWIN, true), (CTRL, true), (ALT, true), (0x43, true)],
            &[(LWIN, true), (ALT, true), (VK_LSHIFT.0, true), (0x43, true)],
        ] {
            assert_eq!(run(&mut Machine::default(), &ALL, keys).pop(), Some(Verdict::default()));
        }
        assert_eq!(run(&mut Machine::default(), &Set { own: false, ..ALL }, &[(LWIN, true), (ALT, true), (0x43, true)])[2], Verdict::default());
        // Windows and other programs mute the microphone with K, except during a call of ours.
        let k = [(LWIN, true), (ALT, true), (0x4B, true)];
        assert_eq!(run(&mut Machine::default(), &ALL, &k)[2], Verdict::default());
        assert_eq!(run(&mut Machine::default(), &Set { talks: true, ..ALL }, &k)[2].key, Some(Key::Does(Does::Mute, 0)));
        // In a game too, where the others are not ours.
        let game = Set { win_only: true, win: false, own: false, desks: false, tiles: false, clips: false, notes: false, volume: false, talks: true, ..ALL };
        assert_eq!(run(&mut Machine::default(), &game, &k)[2], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Mute, 0)) });
        assert_eq!(run(&mut Machine::default(), &game, &[(LWIN, true), (ALT, true), (0x43, true)])[2], Verdict::default());
    }
    #[test]
    fn win_n_opens_notifications() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x4E, true), (0x4E, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Notifications, 0)) });
        assert!(v[2].swallow);
        assert_eq!(v[3], Verdict { swallow: false, mask: true, key: None });
        // With nothing to show here, it stays with Windows.
        let v = run(&mut Machine::default(), &Set { notes: false, ..ALL }, &[(LWIN, true), (0x4E, true), (0x4E, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn what_was_copied() {
        const V: u16 = 0x56;
        let press = [(LWIN, true), (V, true), (V, true), (V, false), (LWIN, false)];
        // With and without the Windows key itself; neither opens the Start menu of Windows afterwards.
        for on in [ALL, Set { win: false, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &press);
            assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Clips, 0)) });
            assert_eq!((v[2].key, v[2].swallow, v[3].swallow), (None, true, true));
            assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
        }
        // Otherwise the list of Windows opens, and Win+Shift+V is somebody else's.
        for (on, keys) in [(Set { clips: false, ..ALL }, &press[..]), (ALL, &[(LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
        // Nothing else is touched when only this is on.
        let v = run(&mut Machine::default(), &Set { win: false, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn sound_shortcut() {
        const CTRL: u16 = VK_LCONTROL.0;
        const V: u16 = 0x56;
        // Ctrl then Win then V.
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (LWIN, true), (V, true), (V, true), (V, false), (LWIN, false), (CTRL, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Sound, 0)) });
        assert_eq!((v[3].key, v[3].swallow, v[4].swallow), (None, true, true));
        assert_eq!(v[5], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
        // Win then Ctrl then V.
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (CTRL, true), (V, true), (V, false), (CTRL, false), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Sound, 0)) });
        assert!(v[3].swallow);
        // Ctrl+Win+Shift+V and win: false stay with Windows.
        for (on, keys) in [
            (ALL, &[(CTRL, true), (LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false), (VK_LSHIFT.0, false), (LWIN, false), (CTRL, false)][..]),
            (Set { win: false, ..ALL }, &[(CTRL, true), (LWIN, true), (V, true), (V, false), (LWIN, false), (CTRL, false)][..]),
        ] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn alt_tab() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        assert_eq!(v[1].key, Some(Key::Switch(false)));
        let on = Set { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(TAB, false), (0x31, true), (ALT, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::SwitchKey(0x31)) });
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
    }
    #[test]
    fn releases_follow_their_presses() {
        const CTRL: u16 = VK_LCONTROL.0;
        const W: u16 = 0x57;
        let mut m = Machine::default();
        // AltGr is Ctrl and Alt together; W was held before.
        run(&mut m, &ALL, &[(W, true), (CTRL, true), (VK_RMENU.0, true), (TAB, true)]);
        let on = Set { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(W, true), (W, false), (CTRL, false), (TAB, false), (0x31, true), (VK_RMENU.0, false)]);
        assert!(v[0].swallow, "repeats belong to the switcher");
        assert!(!v[1].swallow && !v[2].swallow, "Windows saw these go down");
        assert!(v[3].swallow, "and this one it did not");
        assert!(run(&mut m, &ALL, &[(0x31, false)])[0].swallow, "even when the switcher is gone");
        // Win+3, and Win is let go first: what repeats now is typed.
        let v = run(&mut m, &ALL, &[(LWIN, true), (0x33, true), (LWIN, false), (0x33, true), (0x33, false)]);
        assert!(v[1].swallow && !v[3].swallow && !v[4].swallow);
    }
    #[test]
    fn a_release_that_never_came() {
        let mut m = Machine::default();
        // Win+L; Win is let go on the lock screen.
        run(&mut m, &ALL, &[(LWIN, true), (0x4C, true)]);
        m.agree(0x41, Held { win: false, alt: false, shift: false, ctrl: false }, 100);
        assert_eq!(step(&mut m, 0x41, true, &ALL, 100, false), Verdict::default(), "just the letter a");
    }
    #[test]
    fn deferred_win_and_injected_replay_for_win_space() {
        let no_win = Held { win: false, alt: false, shift: false, ctrl: false };
        let mut m = Machine::default();
        assert_eq!(step(&mut m, LWIN, true, &ALL, 0, false), Verdict::default());
        m.agree(VK_SPACE.0, no_win, 110);
        assert_eq!(step(&mut m, VK_SPACE.0, true, &ALL, 110, false), Verdict::default());
        // A downstream hook (e.g. PowerToys) re-injects Win down.
        assert_eq!(step(&mut m, LWIN, true, &ALL, 110, true), Verdict::default());
        assert_eq!(step(&mut m, LWIN, false, &ALL, 220, false), Verdict::default());
        m.agree(VK_SPACE.0, no_win, 236);
        assert_eq!(step(&mut m, VK_SPACE.0, false, &ALL, 236, false), Verdict::default());
    }
    #[test]
    fn deferred_win_and_injected_replay_for_win_v_passthrough_and_kept() {
        const V: u16 = 0x56;
        let no_win = Held { win: false, alt: false, shift: false, ctrl: false };

        // Passthrough (clips: false): system Win+V opens and releasing Win neither masks nor opens Start.
        let mut m = Machine::default();
        let off = Set { clips: false, ..ALL };
        assert_eq!(step(&mut m, LWIN, true, &off, 0, false), Verdict::default());
        m.agree(V, no_win, 200);
        assert_eq!(step(&mut m, V, true, &off, 200, false), Verdict::default());
        assert_eq!(step(&mut m, LWIN, true, &off, 200, true), Verdict::default());
        assert_eq!(step(&mut m, V, false, &off, 300, false), Verdict::default());
        assert_eq!(step(&mut m, LWIN, false, &off, 360, false), Verdict::default());

        // Kept (clips: true): Win+V is swallowed and emits Key::Does(Does::Clips, 0); releasing Win only masks.
        let mut m = Machine::default();
        assert_eq!(step(&mut m, LWIN, true, &ALL, 0, false), Verdict::default());
        m.agree(V, no_win, 200);
        assert_eq!(step(&mut m, V, true, &ALL, 200, false), Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Clips, 0)) });
        assert_eq!(step(&mut m, LWIN, true, &ALL, 200, true), Verdict::default());
        assert_eq!(step(&mut m, V, false, &ALL, 300, false), Verdict { swallow: true, mask: false, key: None });
        assert_eq!(step(&mut m, LWIN, false, &ALL, 360, false), Verdict { swallow: false, mask: true, key: None });
    }
    #[test]
    fn a_win_key_sent_by_a_program() {
        let mut m = Machine::default();
        let mut sent = |vk, down| step(&mut m, vk, down, &ALL, 0, true);
        assert_eq!(sent(LWIN, true), Verdict::default());
        assert_eq!(sent(LWIN, false), Verdict { swallow: false, mask: true, key: Some(START) });
        sent(LWIN, true);
        assert_eq!(sent(0x56, true), Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::Clips, 0)) });
        sent(0x56, false);
        assert_eq!(sent(LWIN, false), Verdict { swallow: false, mask: true, key: None });
        // The next one is by hand again, and only the finger ends it.
        assert_eq!(step(&mut m, LWIN, true, &ALL, 0, false), Verdict::default());
        assert_eq!(step(&mut m, LWIN, false, &ALL, 0, true), Verdict::default());
        assert_eq!(step(&mut m, LWIN, false, &ALL, 0, false).key, Some(START));
    }
    #[test]
    fn stray_win_release_does_not_open_start() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, false)]);
        assert_eq!(v[0], Verdict::default());
    }
    #[test]
    fn agree_clearing_win_suppresses_start_on_release() {
        let mut m = Machine::default();
        assert_eq!(step(&mut m, LWIN, true, &ALL, 0, false), Verdict::default());
        // After 2s without Windows reporting Win held, agree() clears win and marks used.
        m.agree(VK_SPACE.0, Held { win: false, alt: false, shift: false, ctrl: false }, 2500);
        assert_eq!(step(&mut m, VK_SPACE.0, true, &ALL, 2500, false), Verdict::default());
        assert_eq!(step(&mut m, VK_SPACE.0, false, &ALL, 2510, false), Verdict::default());
        assert_eq!(step(&mut m, LWIN, false, &ALL, 2520, false), Verdict::default());
    }
    #[test]
    fn both_win_keys_held() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(LWIN, true), (VK_RWIN.0, true), (0x33, true), (VK_RWIN.0, false), (LWIN, false)]);
        assert_eq!(v[0], Verdict::default());
        assert_eq!(v[1], Verdict::default());
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::App, 3)) });
        assert_eq!(v[3], Verdict::default());
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
    }
    #[test]
    fn win_release_after_modifiers_or_without_press() {
        const CTRL: u16 = VK_LCONTROL.0;
        const SHIFT: u16 = VK_LSHIFT.0;
        // Modifiers held before Win, or Shift pressed with Win, must not open Start on Win release.
        for keys in [
            &[(CTRL, true), (LWIN, true), (LWIN, false), (CTRL, false)][..],
            &[(ALT, true), (LWIN, true), (LWIN, false), (ALT, false)][..],
            &[(SHIFT, true), (LWIN, true), (LWIN, false), (SHIFT, false)][..],
            &[(LWIN, true), (SHIFT, true), (SHIFT, false), (LWIN, false)][..],
        ] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| !v.swallow && !v.mask && v.key.is_none()));
        }
        // Win+Shift+1 still launches a new window and masks Windows Start on release, in either modifier order.
        for keys in [
            &[(LWIN, true), (SHIFT, true), (0x31, true), (0x31, false), (SHIFT, false), (LWIN, false)][..],
            &[(SHIFT, true), (LWIN, true), (0x31, true), (0x31, false), (LWIN, false), (SHIFT, false)][..],
        ] {
            let v = run(&mut Machine::default(), &ALL, keys);
            assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Does(Does::NewWindow, 1)) });
            let release = v.iter().zip(keys).find(|(_, k)| *k == &(LWIN, false)).unwrap().0;
            assert_eq!(*release, Verdict { swallow: false, mask: true, key: None });
        }
        // Alt was let go where we could not see it, over a program running as administrator.
        let mut m = Machine::default();
        step(&mut m, ALT, true, &ALL, 0, false);
        m.agree(LWIN, Held { win: false, alt: false, shift: false, ctrl: false }, 0);
        assert_eq!(run(&mut m, &ALL, &[(LWIN, true), (LWIN, false)])[1].key, Some(START));
    }
    #[test]
    fn ctrl_esc_opens_start() {
        const CTRL: u16 = VK_LCONTROL.0;
        const ESC: u16 = VK_ESCAPE.0;
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (ESC, true), (ESC, true), (ESC, false), (CTRL, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(START) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert!(v[3].swallow && !v[4].swallow);
        // During a game too, where only Win alone is ours.
        let game = Set { win_only: true, win: false, alt_tab: false, volume: false, ..ALL };
        let press = |keys: &[(u16, bool)]| {
            let mut m = Machine::default();
            keys.iter().map(|k| m.step(k.0, k.1, &game.on(&[]), 0, false)).collect::<Vec<_>>()
        };
        let v = press(&[(CTRL, true), (ESC, true), (ESC, false), (CTRL, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(START) });
        assert!(v[2].swallow && !v[3].swallow);
        assert!(press(&[(CTRL, true), (VK_LSHIFT.0, true), (ESC, true), (ESC, false)]).iter().all(|v| *v == Verdict::default()));
        // Ctrl+Shift+Esc stays Task Manager, and handing Win back to Windows leaves Ctrl+Esc alone.
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (VK_LSHIFT.0, true), (ESC, true), (ESC, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
        let v = run(&mut Machine::default(), &Set { win: false, ..ALL }, &[(CTRL, true), (ESC, true), (ESC, false), (CTRL, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn start_with_other_keys() {
        const SPACE: u16 = VK_SPACE.0;
        let mut c = Config::default();
        c.choose_chord(Does::Start, Chord::parse("alt+space"));
        let bound: Vec<_> = Does::ALL.into_iter().flat_map(|d| c.chords(d).into_iter().map(move |k| (k, d))).collect();
        let press = |alone: WinKey, keys: &[(u16, bool)]| {
            let on = On { alone, game: false, bound: &bound, alt_tab: true, volume: true, switching: false, deaf: false };
            let mut m = Machine::default();
            keys.iter().map(|k| m.step(k.0, k.1, &on, 0, false)).collect::<Vec<_>>()
        };
        let v = press(WinKey::Windows, &[(ALT, true), (SPACE, true), (SPACE, true), (SPACE, false), (ALT, false)]);
        assert_eq!((&v[0], &v[1]), (&Verdict::default(), &Verdict { swallow: true, mask: false, key: Some(START) }));
        assert_eq!((v[2].key, v[2].swallow, v[3].swallow), (None, true, true), "and the menu of the window does not open");
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "nor does Alt alone count");
        // The Windows key goes back to Windows, does the same, or nothing. The others with it stay ours.
        for (alone, mask, key) in [(WinKey::Windows, false, None), (WinKey::Start, true, Some(START)), (WinKey::Nothing, true, None)] {
            assert_eq!(press(alone, &[(LWIN, true), (LWIN, false)])[1], Verdict { swallow: false, mask, key });
            let v = press(alone, &[(LWIN, true), (VK_A.0, true), (VK_A.0, false), (LWIN, false)]);
            assert_eq!((v[1].key, v[3].key, v[3].mask), (Some(Key::Does(Does::Quick, 0)), None, true));
        }
        assert!(press(WinKey::Nothing, &[(SPACE, true), (SPACE, false)]).iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn listening_for_new_keys() {
        const CTRL: u16 = VK_LCONTROL.0;
        const E: u16 = VK_E.0;
        let hear = |m: &mut Machine, keys: &[(u16, bool)]| keys.iter().map(|k| m.hear(k.0, k.1)).collect::<Vec<_>>();
        let held = |win, ctrl, alt| Held { win, ctrl, alt, shift: false };
        let mut m = Machine::default();
        // Enter pressed the button, and is still down.
        step(&mut m, VK_RETURN.0, true, &ALL, 0, false);
        let v = hear(&mut m, &[(VK_RETURN.0, true), (VK_RETURN.0, false), (CTRL, true), (CTRL, true), (ALT, true), (E, true)]);
        assert_eq!((v[0].key, v[0].swallow, v[1].swallow), (None, true, false), "its release goes where the press went");
        assert_eq!((v[2].key, v[3].key, v[4].key), (Some(Key::Holds(held(false, true, false))), None, Some(Key::Holds(held(false, true, true)))));
        assert_eq!(v[5].key, Some(Key::Heard(Chord { held: held(false, true, true), key: E })));
        assert!(v[2..].iter().all(|v| v.swallow));
        // From then on it is over. Nothing of it reaches anybody, and the next letter is a letter again.
        let v = run(&mut m, &ALL, &[(E, true), (E, false), (ALT, false), (CTRL, false), (E, true), (E, false)]);
        assert!(v[..4].iter().all(|v| v.swallow && v.key.is_none()) && v[4..].iter().all(|v| *v == Verdict::default()));
        // The Windows key on its own counts when it is let go, unless something else came along.
        let v = hear(&mut Machine::default(), &[(LWIN, true), (LWIN, false)]);
        assert_eq!((v[0].key, v[1].key), (Some(Key::Holds(held(true, false, false))), Some(Key::Heard(Chord::WIN))));
        for keys in [[(LWIN, true), (ALT, true), (ALT, false), (LWIN, false)], [(ALT, true), (LWIN, true), (LWIN, false), (ALT, false)]] {
            let v = hear(&mut Machine::default(), &keys);
            assert!(v.iter().all(|v| v.swallow && matches!(v.key, Some(Key::Holds(_)))));
            assert_eq!(v[3].key, Some(Key::Holds(Held::default())));
        }
        // Nor when we go on listening, because those keys could not be had.
        let v = hear(&mut Machine::default(), &[(LWIN, true), (E, true), (E, false), (LWIN, false), (LWIN, true), (LWIN, false)]);
        assert_eq!(v.iter().filter_map(|v| v.key).filter(|k| matches!(k, Key::Heard(_))).collect::<Vec<_>>(), [Key::Heard(Chord { held: held(true, false, false), key: E }), Key::Heard(Chord::WIN)]);
        // Whoever stops while keys are held does not open Start with them.
        let mut m = Machine::default();
        hear(&mut m, &[(LWIN, true)]);
        assert_eq!(run(&mut m, &ALL, &[(LWIN, false), (LWIN, true), (LWIN, false)]).pop().unwrap().key, Some(START));
        let mut m = Machine::default();
        hear(&mut m, &[(LWIN, true)]);
        assert_eq!(run(&mut m, &ALL, &[(LWIN, false)])[0], Verdict { swallow: true, ..Default::default() });
    }
    #[test]
    fn keys_another_program_wants() {
        let c = Chord::parse("ctrl+alt+shift+f23").unwrap();
        assert!(!wanted(c));
        let (tx, rx) = std::sync::mpsc::channel();
        let (end, ended) = std::sync::mpsc::channel::<()>();
        // The one who has asked for them is another thread here.
        let other = std::thread::spawn(move || unsafe {
            tx.send(RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_SHIFT, c.key as u32).is_ok()).unwrap();
            let _ = ended.recv();
            let _ = UnregisterHotKey(None, 1);
        });
        assert!(rx.recv().unwrap());
        assert!(wanted(c));
        drop(end);
        other.join().unwrap();
        assert!(!wanted(c), "and asking has not kept them");
        // Without Ctrl and Alt together nothing is written that would be missed.
        assert_eq!((writes(Chord::parse("alt+space").unwrap()), writes(Chord::parse("win+alt+e").unwrap())), (None, None));
    }
    #[test]
    fn ctrl_win_in_either_order_emits_no_mask_or_key() {
        const CTRL: u16 = VK_LCONTROL.0;
        for on in [ALL, Set { win: false, ..ALL }] {
            for keys in [
                &[(LWIN, true), (CTRL, true), (CTRL, false), (LWIN, false)][..],
                &[(LWIN, true), (CTRL, true), (LWIN, false), (CTRL, false)][..],
                &[(CTRL, true), (LWIN, true), (LWIN, false), (CTRL, false)][..],
                &[(CTRL, true), (LWIN, true), (CTRL, false), (LWIN, false)][..],
            ] {
                assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
            }
        }
    }
    #[test]
    fn no_key_is_tried_out_where_windows_takes_them() {
        let game = Set { win_only: true, win: false, ..ALL };
        let off = Set { win: false, ..ALL };
        for win in [LWIN, VK_RWIN.0] {
            // Win+Space on the desktop: nothing extra for the program that is typed into.
            assert!(!should_probe(win, true, false, false, &ALL.on(&[]), false));
            // After a game that is still running refused one.
            assert!(should_probe(win, true, false, false, &ALL.on(&[]), true));
            assert!(!should_probe(win, true, false, true, &ALL.on(&[]), true), "Ctrl+Win belongs to others");
            for refused in [false, true] {
                assert!(should_probe(win, true, false, false, &game.on(&[]), refused));
                assert!(should_probe(win, true, false, true, &game.on(&[]), refused), "Ctrl held for the game");
                assert!(!should_probe(win, true, false, false, &off.on(&[]), refused));
                for on in [&ALL, &game] {
                    assert!(!should_probe(win, true, true, false, &on.on(&[]), refused), "held");
                    assert!(!should_probe(win, false, false, false, &on.on(&[]), refused), "let go");
                }
            }
        }
        for other in [VK_LCONTROL.0, 0x41] {
            assert!(!should_probe(other, true, false, false, &game.on(&[]), true));
        }
    }
    #[test]
    fn win_with_ctrl_held_opens_nothing_in_a_game() {
        let game = Set { win_only: true, win: false, ..ALL };
        let v = run(&mut Machine::default(), &game, &[(VK_LCONTROL.0, true), (LWIN, true), (LWIN, false), (VK_LCONTROL.0, false)]);
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: None });
    }
    #[test]
    fn everything_off_changes_nothing() {
        let off = Set { win: false, alt_tab: false, volume: false, clips: false, notes: false, desks: false, own: false, ..ALL };
        let v = run(&mut Machine::default(), &off, &[(LWIN, true), (0x31, true), (0x56, true), (LWIN, false), (ALT, true), (TAB, true), (ALT, false), (VK_VOLUME_UP.0, true)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }

    // A remapping tool such as PowerToys that swaps Win and Alt, as on a Mac keyboard. A hook installed after the
    // tool's sees the key as it was typed, then what the tool sends in its place, and Windows never learns of the first.
    // The keys on the right may be swapped for the ones on the left, or for each other.
    const SWAPPED: [[(u16, u16); 4]; 2] = [[(LWIN, ALT), (ALT, LWIN), (VK_RWIN.0, ALT), (VK_RMENU.0, LWIN)], [(LWIN, ALT), (ALT, LWIN), (VK_RWIN.0, VK_RMENU.0), (VK_RMENU.0, VK_RWIN.0)]];
    #[derive(Clone, Copy, Debug)]
    enum Order {
        NoRemap,
        OursFirst,
        ToolFirst,
    }
    const BOTH: [Order; 2] = [Order::OursFirst, Order::ToolFirst];
    /// Types the keys; what the shell was told, and how often the Start menu of Windows would open.
    fn type_keys(order: Order, keys: &[(u16, bool)]) -> (Vec<Key>, usize) {
        let [left, same] = SWAPPED.map(|table| type_on(&table, order, keys));
        assert_eq!(left, same, "{order:?} {keys:?}: the right keys swapped for left or for right ones");
        left
    }
    fn type_on(table: &[(u16, u16)], order: Order, keys: &[(u16, bool)]) -> (Vec<Key>, usize) {
        let (mut m, mut system, mut on) = (Machine::default(), [false; 256], ALL);
        let bound = ALL.bound();
        let (mut told, mut alone, mut starts, mut now) = (vec![], false, 0, 0);
        for &(typed, down) in keys {
            now += 10;
            let sent = match order {
                Order::NoRemap => typed,
                _ => table.iter().find(|s| s.0 == typed).map_or(typed, |s| s.1),
            };
            let mut see = |m: &mut Machine, vk: u16, injected: bool, system: &[bool; 256], on: &mut Set| {
                let held = |k: &[VIRTUAL_KEY]| k.iter().any(|k| system[k.0 as usize]);
                m.agree(vk, Held { win: held(&[VK_LWIN, VK_RWIN]), alt: held(&[VK_LMENU, VK_RMENU]), shift: held(&[VK_LSHIFT]), ctrl: held(&[VK_LCONTROL]) }, now);
                let v = m.step(vk, down, &on.on(&bound), now, injected);
                if let Some(k) = v.key {
                    on.switching = matches!(k, Key::Switch(_) | Key::SwitchKey(_));
                    told.push(k);
                }
                v
            };
            if matches!(order, Order::OursFirst) && sent != typed {
                assert!(!see(&mut m, typed, false, &system, &mut on).swallow);
            }
            let v = see(&mut m, sent, sent != typed, &system, &mut on);
            if v.mask {
                alone = false;
            }
            if v.swallow {
                continue;
            }
            if sent == LWIN || sent == VK_RWIN.0 {
                if !down {
                    starts += usize::from(std::mem::take(&mut alone));
                } else if !system[sent as usize] {
                    alone = !system[ALT as usize] && !system[VK_RMENU.0 as usize];
                }
            } else {
                alone = false;
            }
            system[sent as usize] = down;
        }
        (told, starts)
    }
    fn chord(keys: &[u16]) -> Vec<(u16, bool)> {
        keys.iter().map(|k| (*k, true)).chain(keys.iter().rev().map(|k| (*k, false))).collect()
    }
    /// The keys that act as Win once swapped, and those that act as Alt.
    const AS_WIN: [u16; 2] = [ALT, VK_RMENU.0];
    const AS_ALT: [u16; 2] = [LWIN, VK_RWIN.0];

    #[test]
    fn a_remapped_win_key_alone_opens_our_start() {
        for order in BOTH {
            for k in AS_WIN {
                assert_eq!(type_keys(order, &chord(&[k])), (vec![START], 0), "{order:?} {k}");
                // Held long enough to repeat.
                assert_eq!(type_keys(order, &[(k, true), (k, true), (k, true), (k, false)]), (vec![START], 0), "{order:?} {k} held");
            }
        }
    }
    #[test]
    fn shortcuts_with_a_remapped_win_key() {
        for order in BOTH {
            for k in AS_WIN {
                // The remapped key let go after and before the other one.
                for keys in [chord(&[k, 0x31]), vec![(k, true), (0x31, true), (k, false), (0x31, false)]] {
                    assert_eq!(type_keys(order, &keys), (vec![Key::Does(Does::App, 1)], 0), "{order:?} {k}");
                }
                assert_eq!(type_keys(order, &chord(&[k, 0x45])), (vec![], 0), "{order:?} {k} E");
            }
        }
    }
    #[test]
    fn a_win_key_remapped_to_alt() {
        for order in BOTH {
            for k in AS_ALT {
                assert_eq!(type_keys(order, &chord(&[k])), (vec![], 0), "{order:?} {k}");
                assert_eq!(type_keys(order, &chord(&[k, TAB])), (vec![Key::Switch(false), Key::SwitchDone], 0), "{order:?} {k} Tab");
            }
        }
    }
    #[test]
    fn a_press_of_alt_after_a_lost_release_still_counts() {
        let none = Held { win: false, alt: false, shift: false, ctrl: false };
        let alt_held = Held { alt: true, ..none };
        // The Win key after it may be a real one, or one sent by a program, as for a button of a mouse.
        for (deaf, sent) in [(false, false), (false, true), (true, false), (true, true)] {
            for (win, alt) in [(LWIN, ALT), (LWIN, VK_RMENU.0), (VK_RWIN.0, ALT), (VK_RWIN.0, VK_RMENU.0)] {
                let on = Set { deaf, ..ALL };
                let mut m = Machine::default();
                // Let go of where we could not see it, as over a program running as administrator.
                m.agree(alt, none, 0);
                step(&mut m, alt, true, &on, 0, false);
                // Later: Win down, the same Alt down, Win up.
                m.agree(win, none, 5000);
                step(&mut m, win, true, &on, 5000, sent);
                m.agree(alt, none, 5010);
                step(&mut m, alt, true, &on, 5010, false);
                m.agree(win, alt_held, 5020);
                let v = step(&mut m, win, false, &on, 5020, sent);
                assert_eq!((v.key, v.mask), (None, false), "deaf {deaf}, sent {sent}, Win {win}, Alt {alt}");
            }
        }
    }
    #[test]
    fn a_lost_release_does_not_hide_an_alt_that_a_tool_sends() {
        let none = Held { win: false, alt: false, shift: false, ctrl: false };
        let mut m = Machine::default();
        m.agree(ALT, none, 0);
        step(&mut m, ALT, true, &ALL, 0, false);
        // Later the typed Win key, the Alt sent in its place, and Tab.
        m.agree(LWIN, none, 5000);
        step(&mut m, LWIN, true, &ALL, 5000, false);
        m.agree(ALT, none, 5000);
        step(&mut m, ALT, true, &ALL, 5000, true);
        m.agree(TAB, Held { alt: true, ..none }, 5010);
        assert_eq!(step(&mut m, TAB, true, &ALL, 5010, false).key, Some(Key::Switch(false)));
    }
    #[test]
    fn real_win_and_alt_together_open_nothing() {
        // Also when both are remapped: what one key types, the tool sends for the other.
        for order in [Order::NoRemap, Order::OursFirst, Order::ToolFirst] {
            for keys in [[ALT, LWIN], [LWIN, ALT]] {
                let [a, b] = keys;
                assert_eq!(type_keys(order, &chord(&keys)), (vec![], 0), "{order:?} {keys:?}");
                assert_eq!(type_keys(order, &[(a, true), (b, true), (a, false), (b, false)]), (vec![], 0), "{order:?} {keys:?}");
            }
        }
        assert_eq!(type_keys(Order::NoRemap, &chord(&[LWIN])), (vec![START], 0));
    }
}
