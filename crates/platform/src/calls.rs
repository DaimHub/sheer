//! The call in Discord by way of its window. The buttons in it are found and pressed as a screen reader does it, so nobody has
//! to let us in, neither Discord nor the user. Nothing else in there is looked at but what the room is called.
use crate::discord::{Ask, Event, Line, Now, Way};
use crate::util::{file_stem, id, process_path};
use crate::{wins, Post};
use smooth_core::call::{Button, Call, Shows};
use std::collections::HashMap;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How often to look during a call, while one is about to begin, and at any other time, in milliseconds.
const CALL: u32 = 500;
const SOON: u32 = 300;
const ELSE: u32 = 2000;
/// A call that is about to begin does so within this time.
const BEGINS: Duration = Duration::from_secs(10);
/// It has this long to answer, in milliseconds.
const PATIENCE: u32 = 2000;

/// The program itself, and those with what is yet to come.
const PROGRAMS: [&str; 4] = ["discord", "discordptb", "discordcanary", "discorddevelopment"];
pub fn is_discord(exe: &str) -> bool {
    PROGRAMS.contains(&file_stem(exe).to_lowercase().as_str())
}

/// What the buttons and the name of the room are called where nobody sees it, whatever language Discord is in.
const MUTE: &str = "user-panel-mute";
const DEAF: &str = "user-panel-deafen";
const LEAVE: &str = "rtc-disconnect";
const ROOM: &str = "rtc-channel";
/// Before 2.0 it was a web page in a window. There the buttons only have the names that are read out, here in English and French.
const PAGE: &str = "Chrome_WidgetWin_1";
const NAMES: [(&str, &[&str]); 3] = [(MUTE, &["Mute", "Rendre muet"]), (DEAF, &["Deafen", "Mettre en sourdine"]), (LEAVE, &["Disconnect", "Déconnecter", "Se déconnecter"])];

/// Keeps up with a call as long as Discord has the microphone. `fresh` if it has only just taken it.
pub fn start(fresh: bool, post: Post<Event>) -> Option<Line> {
    let (line, k) = Line::new()?;
    crate::util::always("calls", move || {
        let Ok(eyes) = Eyes::new() else { return };
        let (mut call, mut window, mut told, begins) = (Call::new(fresh), None, None, Instant::now() + BEGINS);
        while !k.over.load(SeqCst) {
            let shows = eyes.look(&mut window);
            let h = window.as_ref().map(|w: &Window| w.h);
            let seen = h.is_some_and(in_sight);
            let mut lost = call.look(shows, seen, Instant::now());
            // Only now is it known what there is to press.
            while let Ok(a) = k.asks.try_recv() {
                let b = match &a {
                    Ask::Set(wish) => call.takes(wish),
                    Ask::HangUp => call.room.as_ref().map(|_| Button::Leave),
                    Ask::In => None,
                };
                match b {
                    Some(b) if window.as_ref().is_some_and(|w| w.press(b)) => call.pressed(b, Instant::now()),
                    Some(_) => lost = true,
                    None => {}
                }
            }
            let now = Now { way: Way::Window(h.map_or(0, id)), old: !seen, voice: call.voice.clone(), room: call.room.clone(), ..Default::default() };
            if k.over.load(SeqCst) {
                return;
            }
            if told.as_ref() != Some(&now) {
                told = Some(now.clone());
                post(Event::Now(Box::new(now)));
            }
            if lost {
                post(Event::Not(String::new()));
            }
            k.bell.wait(match () {
                _ if call.room.is_some() => CALL,
                _ if Instant::now() < begins => SOON,
                _ => ELSE,
            });
        }
    });
    Some(line)
}

/// Whether anything of it is to be seen. Others may lie on it, so a few points of it are asked for.
fn in_sight(h: HWND) -> bool {
    let mut r = RECT::default();
    !wins::hidden(h)
        && unsafe { GetWindowRect(h, &mut r) }.is_ok()
        && (0..9).any(|i| {
            let at = POINT { x: r.left + (r.right - r.left) * (1 + i % 3 * 2) / 6, y: r.top + (r.bottom - r.top) * (1 + i / 3 * 2) / 6 };
            unsafe { GetAncestor(WindowFromPoint(at), GA_ROOT) == h }
        })
}
/// Its windows, front to back, without those that are only there for Windows.
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    }
    let mut whose = HashMap::new();
    all.retain(|h| {
        // Also right while it is minimised.
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let r = unsafe { GetWindowPlacement(*h, &mut p) }.map_or(RECT::default(), |_| p.rcNormalPosition);
        r.right - r.left >= 300 && r.bottom - r.top >= 200 && *whose.entry(wins::pid(*h)).or_insert_with_key(|p| process_path(*p).is_some_and(|exe| is_discord(&exe)))
    });
    all
}

/// The window with the buttons. They are kept, as asking them again is a lot cheaper than looking for them.
struct Window {
    h: HWND,
    root: IUIAutomationElement,
    mute: IUIAutomationTogglePattern,
    deaf: IUIAutomationTogglePattern,
    /// Only there during a call, and next to it is where that is.
    leave: Option<IUIAutomationElement>,
    room: Option<IUIAutomationElement>,
    /// The way out was looked for the last time, not only kept.
    sure: bool,
}
impl Window {
    fn press(&self, b: Button) -> bool {
        unsafe {
            match b {
                Button::Mute => self.mute.Toggle().is_ok(),
                Button::Deaf => self.deaf.Toggle().is_ok(),
                Button::Leave => self.leave.as_ref().is_some_and(|l| l.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()).is_ok()),
            }
        }
    }
}
struct Eyes(IUIAutomation2);
impl Eyes {
    fn new() -> Result<Eyes> {
        unsafe {
            let a: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            // Otherwise a press brings Discord to the front, even over a game.
            a.SetAutoSetFocus(false)?;
            a.SetConnectionTimeout(PATIENCE)?;
            a.SetTransactionTimeout(PATIENCE)?;
            Ok(Eyes(a))
        }
    }
    fn seek(&self, w: HWND, root: &IUIAutomationElement, what: &str) -> Option<IUIAutomationElement> {
        let is = |p, v: &str| unsafe { self.0.CreatePropertyCondition(p, &VARIANT::from(v)) };
        unsafe {
            if wins::class(w) != PAGE {
                return root.FindFirst(TreeScope_Descendants, &is(UIA_AutomationIdPropertyId, what).ok()?).ok();
            }
            let button = self.0.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
            let named = |n: &&str| root.FindFirst(TreeScope_Descendants, &self.0.CreateAndCondition(&button, &is(UIA_NamePropertyId, n).ok()?).ok()?).ok();
            NAMES.iter().find(|n| n.0 == what)?.1.iter().find_map(named)
        }
    }
    fn open(&self, h: HWND) -> Option<Window> {
        let root = unsafe { self.0.ElementFromHandle(h) }.ok()?;
        let switch = |what| unsafe { self.seek(h, &root, what)?.GetCurrentPatternAs(UIA_TogglePatternId) }.ok();
        let (mute, deaf) = (switch(MUTE)?, switch(DEAF)?);
        Some(Window { h, root, mute, deaf, leave: None, room: None, sure: false })
    }
    fn read(&self, w: &mut Window) -> Result<Shows> {
        let on = |t: &IUIAutomationTogglePattern| unsafe { t.CurrentToggleState() }.map(|s| s == ToggleState_On);
        let (mute, deaf) = (on(&w.mute)?, on(&w.deaf)?);
        // What has gone may go on answering, so every other time it is looked for anew.
        w.sure = !w.sure || w.leave.is_none();
        if w.sure {
            w.leave = self.seek(w.h, &w.root, LEAVE);
        }
        if w.leave.is_none() {
            w.room = None;
            return Ok(Shows { mute, deaf, room: None });
        }
        let name = |r: &Option<IUIAutomationElement>| unsafe { r.as_ref()?.CurrentName() }.ok().map(|n| n.to_string());
        let room = name(&w.room).or_else(|| {
            w.room = self.seek(w.h, &w.root, ROOM);
            name(&w.room)
        });
        Ok(Shows { mute, deaf, room: Some(room.unwrap_or_default()) })
    }
    /// What it shows, if there is one with these buttons. Where something of it has been made anew it is looked for once more.
    fn look(&self, w: &mut Option<Window>) -> Option<Shows> {
        for _ in 0..2 {
            if w.is_none() {
                *w = windows().into_iter().find_map(|h| self.open(h));
            }
            if let Ok(s) = self.read(w.as_mut()?) {
                return Some(s);
            }
            *w = None;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_known_by_its_program() {
        for p in [r"C:\Users\Ada\AppData\Local\Discord\phoenix-2.0.102170\Discord.exe", r"C:\Discord\app-1.0.9212\DISCORD.EXE", r"D:\DiscordPTB\DiscordPTB.exe", "DiscordCanary.exe"] {
            assert!(is_discord(p), "{p}");
        }
        for p in ["", r"C:\Discord\Update.exe", r"C:\Discord.exe\other.exe", "NotDiscord.exe", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm"] {
            assert!(!is_discord(p), "{p}");
        }
    }
}
