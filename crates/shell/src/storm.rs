//! `--measure storm file [n] [seed]`: clicks, keys, wheels and drags drawn by lot on whatever is open, while what there is to
//! show comes, goes and grows under them. It begins with settings drawn by lot. Nothing may fall over, nothing may lose its place,
//! and afterwards everything has to come to rest. The file ends with the last thing that was tried; the same seed tries the same
//! things again.
use crate::app::{App, Tick};
use crate::render;
use crate::state::*;
use crate::views::topic;
use crate::win::{Button, Ev};
use smooth_core::release::Which;
use std::io::Write;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What would reach beyond this program and its own folder, or wait for an answer in a window of Windows. All that a click can mean is
/// named here: a new one does not compile until somebody has decided. What goes over the lines of `Services::alone` may be done.
pub fn outside(a: &Act) -> bool {
    use crate::state::Field as In;
    use Act::*;
    match a {
        // Programs, their windows and their files.
        App(_) | Playing(_) | One(..) | Launch(_) | Admin(_) | Jump(..) | Document(..) | NewWindow(_) | Window(_) | CloseWindow(_) | CloseApp(_) => true,
        EndTask(_) | EndProcess(_) | EndProgram(_) | Uninstall(_) | Join(_) | Agent(_) | NoteOpen(_) | Tray(_) | TrayMenu(_) => true,
        Url(_) | Reveal(_) | Edit(_) | Float(_) | Unlist(_) | Claude(_) => true,
        // Windows itself.
        Session(_) | ShowDesktop | Desktop(_) | NewDesktop | CloseDesktop | TaskView | EmptyRecycleBin | Eject(_) | RestartExplorer => true,
        Keyboard(_) | AllDark(_) | Wallpaper(_) | RunDialog | Terminal(_) | ColorPicker | TakePins | Here => true,
        // A window of Windows asks for a file or a folder.
        ChooseIcon(_) | ChooseTool(_) | KeepSettings | LoadSettings => true,
        // This program as a whole.
        Autostart(_) | Install | LookForUpdate | Update | TakePlace | Quit => true,
        Submit(f) => matches!(f, In::MailAddress | In::MailServer | In::MailUser | In::MailKey),
        Memo(m) => match m {
            OnMemo::Folder | OnMemo::Choose => true,
            OnMemo::Show | OnMemo::Open(_) | OnMemo::New | OnMemo::Write(_) | OnMemo::Tick(_) | OnMemo::Boxes | OnMemo::Delete(_) => false,
            OnMemo::Copy(_) | OnMemo::Book(_) | OnMemo::Move(..) | OnMemo::Name(_) | OnMemo::DropBook(_) => false,
        },
        Download(d) => match d {
            OnDownload::Folder | OnDownload::Choose | OnDownload::Open(_) | OnDownload::Reveal(_) | OnDownload::Delete(_) => true,
            OnDownload::Show | OnDownload::Copy(_) | OnDownload::Seen => false,
        },
        Mail(m) => match m {
            // The password goes from where Windows keeps it.
            OnMail::Drop(_) => true,
            OnMail::Show | OnMail::Only(_) | OnMail::Unread(_) | OnMail::Look | OnMail::Open(_) | OnMail::Seen(..) | OnMail::AllSeen => false,
            OnMail::Move(..) | OnMail::Reply(_) | OnMail::Browse(_) | OnMail::Copy(_) | OnMail::Told | OnMail::Again(_) | OnMail::Stay => false,
        },
        Phone(p) => match p {
            OnPhone::Files | OnPhone::Forget(_) => true,
            OnPhone::Show | OnPhone::Tab(_) | OnPhone::Choose(_) | OnPhone::Open(_) | OnPhone::OpenAt(..) | OnPhone::Write(_) | OnPhone::Older => false,
            OnPhone::Again | OnPhone::Beg | OnPhone::Dismiss(..) | OnPhone::DismissAll | OnPhone::Press(..) | OnPhone::Ring | OnPhone::Silence => false,
            OnPhone::Ignore | OnPhone::Clip | OnPhone::Kept(_) | OnPhone::Send(_) | OnPhone::Stop(_) | OnPhone::Told | OnPhone::Look => false,
            OnPhone::Pair(_) | OnPhone::Answer(..) | OnPhone::Stay => false,
        },
        Discord(d) => match d {
            OnDiscord::Go | OnDiscord::Forget => true,
            OnDiscord::Show | OnDiscord::Mute | OnDiscord::Deafen | OnDiscord::Mic(_) | OnDiscord::Ears(_) | OnDiscord::HangUp => false,
            OnDiscord::Connect | OnDiscord::Stay => false,
        },
        Desk(d) => match d {
            OnDesk::Open | OnDesk::Go(_) => true,
            OnDesk::Show(_) | OnDesk::Pick(_) | OnDesk::Later | OnDesk::Stop | OnDesk::Keep(_) | OnDesk::Forget(_) => false,
        },
        // What is only ours: what there is to see, what was set, and lists that are kept in our folder.
        None | Open(_) | Toggle(_) | Close | Tab(_) | Only(_) | Setting(..) | Set(_) | Slide(_) | Field(_) | Result(_) | Sample | Keys(_) | Tile(_) => false,
        Windows(_) | Pin(_) | Unpin(_) | StartPin(..) | Start(_) | StartTile(_) | EditFolder(_) | Ungroup(_) | Group(..) | MoveOut(..) => false,
        AppFolder(_) | Letter(_) | HideApp(_) | ResetIcon(_) | Hush(..) | Town(_) | Sum(_) | ScreenDay(_) | Forecast(_) => false,
        Timer(_) | Focus | TimerPause | TimerStop | Stopwatch | Snooze | Day(_) | Month | EventDelete(_) => false,
        TodoDone(_) | TodoDelete(_) | Todo(_) | NoteDismiss(_) | NotesDismiss(_) | NotesClear | Unfold(_) => false,
        Paste(_) | StashCopy(_) | StashText(_) | StashPin(_) | StashDelete(_) | StashClear | ShotAway | Peek | Sort(_) | Copy(_) | CopyCode => false,
        // These change something on this computer, and all of them do it over a line that leads nowhere.
        Seek(_) | Media(_) | Output(_) | Mixer | Mute | MuteApp(..) | Quiet(_) | Night(_) | Mode(_) | Plan(_) => false,
        Wifi(_) | RefreshWifi | Bluetooth(_) | Airplane(_) | Hotspot(_) | Vpn(..) | Device(..) | Connect(..) | Network(_) | Disconnect => false,
        ShowPassword | AskForget(_) | Forget(_) => false,
    }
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
    trade!(keyboard virtuals drives players numbers badges attention names);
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

/// On every page of the settings some of what is there is set otherwise. All that follows happens to somebody who has made the
/// program their own.
fn settings(a: &mut App, lot: &mut Lot, f: &mut std::fs::File) -> Result<(), String> {
    for p in Page::ALL {
        for _ in 0..lot.below(6) {
            a.open(What::Settings(p), None, None);
            round(a);
            let of = |s: &crate::surface::Surface| s.page.order().into_iter().filter_map(|p| s.page.spot(p)).map(|s| (s.label.clone(), s.act.clone())).collect::<Vec<_>>();
            let all: Vec<_> = a.screens.iter().flat_map(|o| o.surfaces()).filter(|s| s.what == What::Settings(p)).flat_map(of).collect();
            let all: Vec<_> = all.into_iter().filter(|s| matches!(s.1, Act::Set(_) | Act::Slide(_))).collect();
            let Some((name, act)) = lot.of(&all) else { break };
            let _ = writeln!(f, "set {name}");
            match act {
                Act::Slide(s) => a.slide_to(s, lot.part()),
                act => a.act(act.clone(), a.keyboard()),
            }
            round(a);
            sound(a)?;
        }
    }
    a.shut(false);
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
    panels.extend([Which::Own, Which::Newest].map(|w| ("update", What::Update(w))));
    a.run.tame = true;
    a.to.alone();
    let devices = a.gfx.generation();
    settings(a, &mut lot, &mut f)?;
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
    // The minute brings a lot at once, so it does not fall into the three seconds that count.
    let minute = Duration::from_millis(smooth_core::date::turn(smooth_platform::util::millis(), 60_000));
    let from = if (5.0..9.2).contains(&minute.as_secs_f32()) { minute + Duration::from_secs(2) } else { Duration::from_secs(6) };
    let (mut rounds, mut busy) = (0, 0);
    // Could somebody see how busy the computer is all that time, or nobody at all? A bar can come and go meanwhile, and the numbers find
    // room on it or lose it.
    let (mut seen, mut unseen) = (true, true);
    while start.elapsed() < from + Duration::from_secs(3) {
        let next = round(a);
        let wait = next.map_or(Duration::from_secs(1), |t| t.saturating_duration_since(Instant::now())).max(Duration::from_millis(1)).min(Duration::from_millis(200));
        if start.elapsed() > from {
            rounds += 1;
            busy += (wait < Duration::from_millis(100)) as u32;
            let every = a.measures();
            seen &= every.is_some_and(|ms| ms <= 2000);
            unseen &= every.is_none();
        } else {
            crate::measure::ticks_since();
        }
        std::thread::sleep(wait);
    }
    let ticks = crate::measure::ticks_since();
    let _ = writeln!(f, "at rest: {busy} of {rounds} looks found something to do {ticks:?}");
    // Once more what is done now and then, with all that comes of it.
    for t in [Tick::Minute, Tick::Windows, Tick::Look, Tick::Limits, Tick::Claude, Tick::Desk] {
        a.after(t, 0);
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(700) {
        round(a);
        std::thread::sleep(Duration::from_millis(10));
    }
    // What there is to see is what there is to show: with nothing going on, painting all of it anew has nothing left to do. Only what
    // moves with the time may be a hair behind: the rings of the meters wait for another number, that of a timer for the next second,
    // and how long something is still to go for the next minute.
    smooth_compose::tally::count(true);
    if let Some(t) = &mut a.st.timer {
        t.paused.get_or_insert(Duration::from_secs(90));
    }
    if let Some(t) = &mut a.st.track {
        t.playing = false;
    }
    a.dirty |= topic::STATS | topic::TIMER | topic::MEDIA | topic::CLOCK;
    a.settle();
    // Signs on their way to another place arrive there, and nobody brings any news meanwhile.
    crate::measure::calm(a, 700);
    smooth_compose::tally::take();
    a.dirty = topic::ALL;
    a.settle();
    let left = smooth_compose::tally::take().pixels;
    let _ = writeln!(f, "left to paint: {left} pixels");
    // It helps itself when something cannot be shown, so nobody would see that something is wrong. Where the display is well, this is 0.
    let _ = writeln!(f, "another device was needed {} times", a.gfx.generation() - devices);
    // A hidden bar that has come out looks every 400 ms whether the pointer is still there, and here nobody takes it away.
    let looks = ticks.get("Look").map_or(0, |n| *n.min(&8));
    if left > 0 {
        return Err(format!("{left} pixels were not painted when they should have been"));
    }
    // Every two seconds, even if the numbers never change.
    if seen && !ticks.contains_key("Stats") {
        return Err(format!("nobody measures any more, although it can be seen: {ticks:?}"));
    }
    if unseen && ticks.contains_key("Stats") {
        return Err(format!("it is measured, although nobody can see it: {ticks:?}"));
    }
    (busy < 12 + looks).then_some(()).ok_or(format!("it does not come to rest: {busy} of {rounds}, {ticks:?}"))
}
