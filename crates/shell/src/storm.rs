//! `--measure storm file [n] [seed]`: clicks, keys, wheels and drags drawn by lot on whatever is open, while what there is to
//! show comes, goes and grows under them. Nothing may fall over, nothing may lose its place, and afterwards everything has to
//! come to rest. The file ends with the last thing that was tried; the same seed tries the same things again.
use crate::app::App;
use crate::render;
use crate::state::*;
use crate::views::topic;
use crate::win::{Button, Ev};
use std::io::Write;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What would reach beyond this program, or wait for an answer in a window of Windows.
pub fn outside(a: &Act) -> bool {
    matches!(
        a,
        Act::Session(_)
            | Act::Quit
            | Act::TakePlace
            | Act::RestartExplorer
            | Act::Uninstall(_)
            | Act::EndTask(_)
            | Act::EndProcess(_)
            | Act::CloseApp(_)
            | Act::CloseWindow(_)
            | Act::App(_)
            | Act::Launch(_)
            | Act::Admin(_)
            | Act::NewWindow(_)
            | Act::Window(_)
            | Act::ShowDesktop
            | Act::Url(_)
            | Act::Reveal(_)
            | Act::Edit(_)
            | Act::ChooseIcon(_)
            | Act::Wallpaper(_)
            | Act::Autostart(_)
            | Act::LookForUpdate
            | Act::Update
            | Act::Memo(OnMemo::Folder | OnMemo::Choose)
            | Act::Download(OnDownload::Folder | OnDownload::Choose | OnDownload::Open(_) | OnDownload::Reveal(_) | OnDownload::Delete(_))
            | Act::Claude(_)
            | Act::Desk(OnDesk::Open | OnDesk::Go(_))
    )
}

/// The same row of numbers for the same seed.
struct Lot(u64);
impl Lot {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n.max(1)
    }
    /// So often out of a hundred times.
    fn often(&mut self, n: usize) -> bool {
        self.below(100) < n
    }
    fn part(&mut self) -> f32 {
        self.below(1000) as f32 / 1000.0
    }
    fn of<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        v.get(self.below(v.len()))
    }
}

/// Somewhere on what is in sight, mostly where a click does something: the window, the point, what it is called.
fn spot(a: &App, lot: &mut Lot) -> Option<(isize, i32, i32, String)> {
    let o = lot.of(&a.screens)?;
    let all: Vec<_> = o.surfaces().collect();
    // There is more to click on what was opened than on the bar.
    let open: Vec<_> = all.iter().filter(|s| !matches!(s.what, What::Island(_) | What::Toast)).collect();
    let s = if lot.often(75) && !open.is_empty() { lot.of(&open)? } else { lot.of(&all)? };
    let r = s.rect;
    let (x, y, name) = match s.page.order().get(lot.below(s.page.order().len())).and_then(|p| Some((s.page.place(*p)?, s.page.spot(*p)?))) {
        Some((at, b)) if lot.often(75) => (r.x + at.cx(), r.y + at.cy(), b.label.clone()),
        _ => (r.x + r.w * lot.part(), r.y + r.h * lot.part(), String::new()),
    };
    Some((o.input, (x * o.scale) as i32 - o.input_bounds.0, (y * o.scale) as i32 - o.input_bounds.1, name))
}

/// What there is to show becomes something else: nothing at all, a day like any other, or far too much.
fn change(a: &mut App, lot: &mut Lot) {
    let mut other = render::full(a.st.cfg.look.clone());
    if lot.often(40) {
        render::swell(&mut other);
    }
    macro_rules! trade {
        ($($f:ident)*) => { $(match lot.below(8) {
            0 => a.st.$f = Default::default(),
            1 | 2 => a.st.$f = std::mem::take(&mut other.$f),
            _ => {}
        })* };
    }
    trade!(apps wins owner tasks order shortcuts track cover sound net battery screens mode plans stats cpu traffic top);
    trade!(notes agents claude code shot volume_of tray weather towns events own todos stash accounts found github update);
    trade!(desks tiles memos downloads mail phone discord recent results sums clips wallpapers timer wifi_ask user);
    if lot.often(10) {
        a.st.now += lot.below(400 * 86_400) as i64;
    }
    a.dirty = topic::ALL;
}

fn key(a: &mut App, lot: &mut Lot) -> String {
    const KEYS: [VIRTUAL_KEY; 16] = [VK_TAB, VK_RETURN, VK_SPACE, VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_DELETE, VK_BACK, VK_ESCAPE, VK_F2, VK_APPS];
    let k = KEYS[lot.below(KEYS.len())];
    a.input(Ev::Key(k.0));
    format!("key {}", k.0)
}

fn step(a: &mut App, lot: &mut Lot, panels: &[(&'static str, What)]) -> String {
    match lot.below(100) {
        0..12 => {
            let (name, what) = &panels[lot.below(panels.len())];
            let on = lot.of(&a.screens).map(|o| o.m.id);
            a.open(what.clone(), on, None);
            format!("open {name}")
        }
        12..58 => {
            let Some((h, x, y, name)) = spot(a, lot) else { return "nothing to click".into() };
            let b = [Button::Left, Button::Left, Button::Left, Button::Left, Button::Right, Button::Middle][lot.below(6)];
            a.input(Ev::Move(h, x, y));
            a.input(Ev::Press(h, b, x, y));
            if lot.often(20) {
                a.settle();
            }
            a.input(Ev::Release(h, b, x, y));
            format!("click {x} {y} {name}")
        }
        58..64 => {
            let Some((h, x, y, name)) = spot(a, lot) else { return "nothing to turn".into() };
            let by = (lot.below(9) as i32 - 4) * 120;
            a.input(Ev::Wheel(h, crate::win::Wheel { delta: by, fine: false }, x, y));
            format!("wheel {by} {x} {y} {name}")
        }
        64..72 => {
            let (Some((h, x, y, name)), Some((_, to_x, to_y, _))) = (spot(a, lot), spot(a, lot)) else { return "nothing to drag".into() };
            a.input(Ev::Move(h, x, y));
            a.input(Ev::Press(h, Button::Left, x, y));
            for i in 1..=6 {
                a.input(Ev::Move(h, x + (to_x - x) * i / 6, y + (to_y - y) * i / 6));
                a.settle();
                crate::win::pump();
            }
            a.input(if lot.often(85) { Ev::Release(h, Button::Left, to_x, to_y) } else { Ev::Lost });
            format!("drag {x} {y} to {to_x} {to_y} {name}")
        }
        72..80 => {
            let c = ['a', 'E', ' ', '2', '+', '=', '%', 'é', 'ß', '日', '🙂', '\u{301}', '9', ':'][lot.below(14)];
            a.input(Ev::Char(c));
            format!("type {c:?}")
        }
        80..88 => key(a, lot),
        88..91 => {
            a.shut(false);
            "shut".into()
        }
        91..97 => {
            change(a, lot);
            "other things to show".into()
        }
        _ => {
            let (name, e) = match lot.below(8) {
                0 => ("screens", Ev::Display),
                1 => ("settings of Windows", Ev::Settings(0)),
                2 => ("dark", Ev::Visible(false)),
                3 => ("bright", Ev::Visible(true)),
                4 => ("awake", Ev::Resumed),
                5 => ("power", Ev::Power),
                6 => ("the pointer is gone", Ev::Lost),
                _ => ("strip", Ev::Strip),
            };
            a.event(e);
            name.into()
        }
    }
}

/// Everything that is in sight has a place that can be painted.
fn sound(a: &App) -> Result<(), String> {
    for o in &a.screens {
        for s in o.surfaces() {
            let r = s.rect;
            if ![r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite()) || r.w < 0.0 || r.h < 0.0 {
                return Err(format!("{:?} is at {r:?}", s.what));
            }
            for p in s.page.order() {
                let Some(r) = s.page.place(p) else { return Err(format!("{:?} has lost {p:?}", s.what)) };
                if ![r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite()) || r.w < 0.0 || r.h < 0.0 {
                    return Err(format!("{:?} has {:?} at {r:?}", s.what, s.page.spot(p).map(|s| &s.label)));
                }
            }
        }
    }
    Ok(())
}

/// One round as in the main loop, only that it never waits.
fn round(a: &mut App) -> Option<Instant> {
    let next = a.settle();
    crate::win::pump();
    a.turn();
    next
}

pub fn run(a: &mut App, panels: &[(&'static str, What)], tries: usize, seed: u64, to: &str) -> Result<(), String> {
    let mut f = std::fs::File::create(to).map_err(|e| format!("{to}: {e}"))?;
    let mut lot = Lot(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut panels = panels.to_vec();
    panels.extend(Page::ALL.iter().map(|p| ("settings", What::Settings(*p))));
    panels.extend((0..3).map(|i| ("welcome", What::Welcome(i))));
    a.run.tame = true;
    for i in 0..tries {
        let _ = write!(f, "{i} ");
        let what = step(a, &mut lot, &panels);
        let _ = writeln!(f, "{what}");
        for _ in 0..1 + lot.below(3) {
            round(a);
        }
        if lot.often(30) {
            std::thread::sleep(Duration::from_millis(lot.below(40) as u64));
            round(a);
        }
        sound(a)?;
    }
    // Everything goes, and then nothing may go on.
    a.event(Ev::Visible(true));
    a.input(Ev::Lost);
    a.shut(false);
    let start = Instant::now();
    let (mut rounds, mut busy) = (0, 0);
    while start.elapsed() < Duration::from_secs(9) {
        let next = round(a);
        let wait = next.map_or(Duration::from_secs(1), |t| t.saturating_duration_since(Instant::now())).max(Duration::from_millis(1)).min(Duration::from_millis(200));
        if start.elapsed() > Duration::from_secs(6) {
            rounds += 1;
            busy += (wait < Duration::from_millis(100)) as u32;
        }
        std::thread::sleep(wait);
    }
    let _ = writeln!(f, "at rest: {busy} of {rounds} looks found something to do");
    (busy < 12).then_some(()).ok_or(format!("it does not come to rest: {busy} of {rounds}"))
}
