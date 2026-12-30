//! `--measure`: how long the program takes for what it does, and what it does for nothing. The same data every time, a folder
//! of its own (`SHEER_HOME`), beside the taskbar, and nothing is sent or started. What it prints is in milliseconds, and
//! counts only what is done here before Windows has its turn. `tools/measure` runs it and puts two of them side by side.
use crate::app::{App, Run, Tick};
use crate::jobs::Msg;
use crate::render;
use crate::state::*;
use crate::views::{self, topic};
use crate::win::Ev;
use smooth_compose::tally;
use smooth_core::config::{Config, Island};
use smooth_platform::util;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::Win32::System::Threading::*;

static ON: AtomicBool = AtomicBool::new(false);
static WOKE: AtomicU64 = AtomicU64::new(0);
static STAMPS: Mutex<Vec<(&'static str, f64)>> = Mutex::new(vec![]);
static TICKS: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());

/// The start has got this far.
pub fn stamp(name: &'static str) {
    if ON.load(Relaxed) {
        STAMPS.lock().unwrap().push((name, age()));
    }
}
/// The main thread has something to do.
pub fn woke() {
    if ON.load(Relaxed) {
        WOKE.fetch_add(1, Relaxed);
    }
}
pub fn ticked(t: Tick) {
    if ON.load(Relaxed) {
        *TICKS.lock().unwrap().entry(format!("{t:?}")).or_default() += 1;
    }
}

/// What was due since the last look, and how often.
pub fn ticks_since() -> BTreeMap<String, u32> {
    std::mem::take(&mut *TICKS.lock().unwrap())
}

fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
/// How long this process has been there, and how much of the processor it has had, in milliseconds.
fn times() -> (f64, f64) {
    let (mut born, mut x, mut kernel, mut user) = Default::default();
    let now = unsafe {
        let _ = GetProcessTimes(GetCurrentProcess(), &mut born, &mut x, &mut kernel, &mut user);
        GetSystemTimePreciseAsFileTime()
    };
    ((ticks(now).saturating_sub(ticks(born))) as f64 / 1e4, (ticks(kernel) + ticks(user)) as f64 / 1e4)
}
fn age() -> f64 {
    times().0
}
/// Memory of its own and what of it is in use, in megabytes.
fn memory() -> (f64, f64) {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, size_of_val(&m) as u32);
    }
    // Wine only knows the second of them.
    (m.PrivateUsage.max(m.PagefileUsage) as f64 / 1048576.0, m.WorkingSetSize as f64 / 1048576.0)
}

/// What this program itself keeps, without what Windows needs to paint, in megabytes.
#[cfg(feature = "count")]
mod own {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    struct Counts(AtomicUsize);
    unsafe impl GlobalAlloc for Counts {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            self.0.fetch_add(l.size(), Relaxed);
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            self.0.fetch_sub(l.size(), Relaxed);
            unsafe { System.dealloc(p, l) }
        }
    }
    #[global_allocator]
    static ALL: Counts = Counts(AtomicUsize::new(0));
    pub fn memory() -> Vec<f64> {
        vec![ALL.0.load(Relaxed) as f64 / 1048576.0]
    }
}
#[cfg(not(feature = "count"))]
mod own {
    pub fn memory() -> Vec<f64> {
        vec![]
    }
}

/// Where the time goes. Again and again the main thread is stopped for a moment, and who has called whom is written to the file
/// that `SHEER_SAMPLES` names, as places in the modules. `tools/measure/samples.py` puts the names of functions to them.
#[cfg(all(feature = "samples", target_arch = "x86_64"))]
mod samples {
    use std::collections::HashMap;
    use std::io::Write;
    use std::sync::Mutex;
    use std::time::Duration;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::LibraryLoader::*;
    use windows::Win32::System::Threading::*;

    #[repr(align(16))]
    struct Registers(CONTEXT);
    const DEEP: usize = 96;
    static TO: Mutex<Option<std::fs::File>> = Mutex::new(None);

    /// Everything the calling thread does from now on.
    pub fn begin() {
        let Some(f) = std::env::var_os("SHEER_SAMPLES").and_then(|to| std::fs::File::create(to).ok()) else { return };
        *TO.lock().unwrap() = Some(f);
        let mut main = HANDLE::default();
        unsafe { DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(), &mut main, 0, false, DUPLICATE_SAME_ACCESS).unwrap() };
        let main = main.0 as isize;
        std::thread::spawn(move || {
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
            let mut names = HashMap::new();
            loop {
                std::thread::sleep(Duration::from_micros(500));
                // Whoever stops another thread must not ask for memory: that one may have the lock.
                let mut at = [0u64; DEEP];
                let n = unsafe { stack(HANDLE(main as _), &mut at) };
                let line: Vec<String> = at[..n].iter().map(|p| place(*p, &mut names)).collect();
                let Some(f) = &mut *TO.lock().unwrap() else { return };
                let _ = writeln!(f, "{}", line.join(" "));
            }
        });
    }
    pub fn end() {
        TO.lock().unwrap().take();
    }
    unsafe fn stack(of: HANDLE, at: &mut [u64; DEEP]) -> usize {
        unsafe {
            let mut c = Registers(CONTEXT { ContextFlags: CONTEXT_FULL_AMD64, ..Default::default() });
            if SuspendThread(of) == u32::MAX {
                return 0;
            }
            let mut n = 0;
            if GetThreadContext(of, &mut c.0).is_ok() {
                while n < DEEP && c.0.Rip != 0 {
                    at[n] = c.0.Rip;
                    n += 1;
                    let mut base = 0;
                    let f = RtlLookupFunctionEntry(c.0.Rip, &mut base, None);
                    if f.is_null() {
                        // It calls nobody and has kept nothing: what is on top is the way back.
                        if n > 1 {
                            break;
                        }
                        (c.0.Rip, c.0.Rsp) = (*(c.0.Rsp as *const u64), c.0.Rsp + 8);
                        continue;
                    }
                    let (mut data, mut frame) = (std::ptr::null_mut(), 0);
                    RtlVirtualUnwind(RTL_VIRTUAL_UNWIND_HANDLER_TYPE(0), base, c.0.Rip, f, &mut c.0, &mut data, &mut frame, None);
                }
            }
            ResumeThread(of);
            n
        }
    }
    /// The module and how far into it that is.
    fn place(at: u64, names: &mut HashMap<isize, String>) -> String {
        let mut m = HMODULE::default();
        let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        if unsafe { GetModuleHandleExW(how, PCWSTR(at as _), &mut m) }.is_err() {
            return "?+0".into();
        }
        let name = names.entry(m.0 as isize).or_insert_with(|| {
            let mut v = [0u16; 400];
            let n = unsafe { GetModuleFileNameW(Some(m), &mut v) } as usize;
            let whole = String::from_utf16_lossy(&v[..n]);
            whole.rsplit('\\').next().unwrap_or("?").replace(' ', "_").to_lowercase()
        });
        format!("{name}+{:x}", at - m.0 as u64)
    }
}
#[cfg(not(all(feature = "samples", target_arch = "x86_64")))]
mod samples {
    pub fn begin() {}
    pub fn end() {}
}

/// What was found, line by line: what it is, how many times, the middle, the worst.
struct Report(String);
impl Report {
    fn line(&mut self, name: &str, unit: &str, mut v: Vec<f64>) {
        v.sort_by(f64::total_cmp);
        if let (Some(mid), Some(worst)) = (v.get(v.len() / 2), v.last()) {
            self.0 += &format!("{name}\t{unit}\t{}\t{mid:.3}\t{worst:.3}\n", v.len());
        }
    }
    fn write(&self, to: &str, more: bool) {
        use std::io::Write;
        let f = std::fs::OpenOptions::new().create(true).write(true).append(more).truncate(!more).open(to);
        if let Err(e) = f.and_then(|mut f| f.write_all(self.0.as_bytes())) {
            eprintln!("{to}: {e}");
        }
    }
}

/// `start|floor|views|cold|rest|grow file [n]`: `n` is how often each of them is tried, or how many seconds nothing happens.
/// After that `views` and `cold` take the name of the only panel that is wanted, or `bar`.
pub fn run(args: &[String]) -> Result<()> {
    let (what, to) = (args.first().map_or("", |s| s.as_str()), args.get(1).cloned().unwrap_or("measure.txt".into()));
    let n = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(20);
    if std::env::var_os("SHEER_HOME").is_none() {
        // Some of it changes the settings, and they must not be those that somebody uses.
        return Err(windows::core::Error::new(windows::Win32::Foundation::E_INVALIDARG, "SHEER_HOME has to name a folder to do this in"));
    }
    ON.store(true, Relaxed);
    stamp("main");
    samples::begin();
    let how = Run { trial: !args.iter().any(|a| a == "whole"), hands_off: true, ..Run::default() };
    // It is measured beside the one in use, whose taskbar is not its to give back.
    util::set_trial(how.trial);
    let early = crate::ui::early();
    crate::app::ready()?;
    match what {
        "start" => {
            let mut a = App::new(how, early)?;
            stamp("made");
            a.settle();
            stamp("painted");
            let mut r = Report(String::new());
            for (name, at) in STAMPS.lock().unwrap().iter() {
                r.line(&format!("start {name}"), "ms", vec![*at]);
            }
            r.line("start memory", "MB", vec![memory().0]);
            r.line("start memory of our own", "MB", own::memory());
            r.write(&to, true);
        }
        // What Windows alone needs to show one word: whatever the start takes beyond this is ours.
        "floor" => {
            crate::win::register()?;
            let _ = crate::win::host()?;
            let gfx = smooth_compose::Gfx::after(early)?;
            crate::ui::typeface(&gfx.shared, "");
            let l = gfx.layer()?;
            let style = smooth_compose::TextStyle { size: 13.0, weight: 400, align: smooth_compose::Align::Left, color: smooth_core::color::Color::WHITE, wrap: false };
            l.paint(200.0, 40.0, 1.0, |p| p.text("00:00", p.area(), style))?;
            let mut r = Report(String::new());
            r.line("start floor", "ms", vec![age()]);
            r.line("start floor memory", "MB", vec![memory().0]);
            r.write(&to, true);
        }
        "change" => {
            let mut a = App::new(how, early)?;
            let mut r = Report(String::new());
            fill(&mut a);
            ahead(&mut a);
            changes(&mut a, &mut r, n, args.get(3).map(|s| s.as_str()));
            r.write(&to, false);
        }
        "rest" => {
            let mut a = App::new(how, early)?;
            let out = to.clone();
            std::thread::spawn(move || rest(&out, n as u64));
            a.main_loop();
        }
        // Cold: opened before anything could be painted ahead.
        "views" | "cold" => {
            let mut a = App::new(how, early)?;
            views(&mut a, n, what == "views", &to, args.get(3).map(|s| s.as_str()));
        }
        "search" => {
            let mut a = App::new(how, early)?;
            let mut r = Report(String::new());
            fill(&mut a);
            ahead(&mut a);
            keys(&mut a, n, &mut r);
            r.write(&to, false);
        }
        "grow" => {
            let mut a = App::new(how, early)?;
            grow(&mut a, n, &to);
        }
        "storm" => {
            let seed = args.get(3).and_then(|n| n.parse().ok()).unwrap_or(1);
            let mut a = App::new(how, early)?;
            fill(&mut a);
            if let Err(e) = crate::storm::run(&mut a, &panels(), n, seed, &to) {
                eprintln!("{e}");
                util::end(1);
            }
        }
        _ => eprintln!("--measure start|floor|views|search|change|cold|rest|grow file [n], or storm file [n] [seed]"),
    }
    samples::end();
    // Nothing of it is to be kept.
    util::end(0)
}

/// Nothing happens for so many seconds, once everything has calmed down.
fn rest(to: &str, seconds: u64) {
    std::thread::sleep(Duration::from_secs(20));
    let (was, woke) = (times(), WOKE.load(Relaxed));
    TICKS.lock().unwrap().clear();
    std::thread::sleep(Duration::from_secs(seconds));
    let now = times();
    let minutes = (now.0 - was.0) / 60_000.0;
    let mut r = Report(String::new());
    r.line("rest processor per minute", "ms", vec![(now.1 - was.1) / minutes]);
    r.line("rest woke per minute", "", vec![(WOKE.load(Relaxed) - woke) as f64 / minutes]);
    for (name, n) in TICKS.lock().unwrap().iter() {
        r.line(&format!("rest {name} per minute"), "", vec![*n as f64 / minutes]);
    }
    let (own, used) = memory();
    r.line("rest memory", "MB", vec![own]);
    r.line("rest memory in use", "MB", vec![used]);
    r.write(to, true);
    util::end(0);
}

/// All that can be opened, with something in it.
fn panels() -> Vec<(&'static str, What)> {
    use What::*;
    let mut v = vec![
        ("start", Start),
        ("home", Home),
        ("quick", Quick(crate::state::Quick::Main)),
        ("wifi", Quick(crate::state::Quick::Wifi)),
        ("sound", Quick(crate::state::Quick::Sound)),
        ("power", Quick(crate::state::Quick::Power)),
        ("calendar", Calendar),
        ("weather", Weather),
        ("clips", Clips),
        ("memos", Memos),
        ("downloads", Downloads),
        ("mail", Mail),
        ("phone", Phone),
        ("discord", Discord(Pane::Call)),
        ("tiles", Tiles),
        ("desk", Desk),
        ("claude", Widget(smooth_core::config::Island::Ai)),
        ("processor", Widget(smooth_core::config::Island::Cpu)),
        ("switcher", Switcher),
    ];
    v.extend([("settings", Settings(Page::General)), ("settings-look", Settings(Page::Look)), ("settings-bar", Settings(Page::Bar))]);
    v
}

/// What is still held after something was painted or opened again and again.
fn grow(a: &mut App, runs: usize, to: &str) {
    let mut r = Report(String::new());
    fill(a);
    let mut each = |a: &mut App, name: &str, f: &mut dyn FnMut(&mut App)| {
        for _ in 0..3 {
            f(a);
        }
        calm(a, 300);
        let was = memory().0;
        for _ in 0..runs {
            f(a);
        }
        calm(a, 300);
        r.line(&format!("grow {name}"), "MB", vec![(memory().0 - was) / runs as f64]);
    };
    each(a, "bar painted", &mut |a| {
        a.dirty = topic::ALL;
        a.settle();
        pump(a);
    });
    for (name, what) in panels() {
        each(a, name, &mut |a| {
            a.open(what.clone(), None, None);
            a.settle();
            calm(a, 120);
            a.shut(false);
            a.settle();
            calm(a, 260);
        });
    }
    // What comes and goes on them, and all of it at once.
    each(a, "a word is looked for", &mut |a| {
        a.open(What::Start, None, None);
        a.settle();
        for c in "notes".chars() {
            a.input(Ev::Char(c));
            a.settle();
            calm(a, 20);
        }
        a.shut(false);
        a.settle();
        calm(a, 260);
    });
    each(a, "all pages of the settings", &mut |a| {
        for p in Page::ALL {
            a.open(What::Settings(p), None, None);
            a.settle();
            calm(a, 20);
        }
        a.shut(false);
        a.settle();
        calm(a, 260);
    });
    each(a, "other colours", &mut |a| {
        a.restyle();
        a.settle();
        calm(a, 60);
    });
    each(a, "other screens", &mut |a| {
        a.start_over();
        a.settle();
        calm(a, 260);
    });
    r.write(to, false);
}

/// Something to show in every panel.
fn fill(a: &mut App) {
    // The settings are those of the folder, what is in it is made up.
    let cfg = a.st.cfg.clone();
    let mut st = render::full(cfg.look.clone());
    (st.monitor, st.main, st.look, st.cfg) = (a.st.monitor, a.st.main, a.st.look, Config { bar: smooth_core::config::Bar { hidden_apps: vec![], ..cfg.bar.clone() }, ..cfg });
    a.st = st;
    a.look();
    a.dirty = topic::ALL;
    a.settle();
    calm(a, 1500);
}

/// Paint what is painted ahead, as a few seconds after the start, and say how long each of them took.
fn ahead(a: &mut App) -> Vec<f64> {
    let mut each = vec![];
    a.cancel(Tick::Rehearse);
    loop {
        let t = Instant::now();
        a.rehearse();
        if !a.waiting(Tick::Rehearse) {
            return each;
        }
        a.cancel(Tick::Rehearse);
        each.push(ms(t));
        calm(a, 40);
    }
}

/// Every key in the search.
fn keys(a: &mut App, runs: usize, r: &mut Report) {
    let (mut key, mut first, mut find, mut look, mut paint, mut follow) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    tally::count(true);
    for word in ["notes", "paint", "calc", "bar", "wall", "2+2", "son"].iter().cycle().take(runs) {
        a.open(What::Start, None, None);
        a.settle();
        calm(a, 60);
        for (i, c) in word.chars().enumerate() {
            tally::take();
            let t = Instant::now();
            a.input(Ev::Char(c));
            a.settle();
            key.push(ms(t));
            if i == 0 {
                first.extend(key.last());
            }
            let t = tally::take();
            look.push(t.looking);
            paint.push(t.painting);
            let t = Instant::now();
            a.settle();
            follow.push(ms(t));
            let q = a.st.draft(Field::Search).to_string();
            let t = Instant::now();
            std::hint::black_box(crate::search::results(&a.st, &q));
            find.push(ms(t));
        }
        a.shut(false);
        a.settle();
        calm(a, 200);
    }
    tally::count(false);
    r.line("search key", "ms", key);
    r.line("search key that begins it", "ms", first);
    r.line("search key to say what there is", "ms", look);
    r.line("search key to paint it", "ms", paint);
    r.line("search key and the clicks after it", "ms", follow);
    r.line("search results", "ms", find);
}

/// `only`: nothing but this one of them.
fn views(a: &mut App, runs: usize, warm: bool, to: &str, only: Option<&str>) {
    let mut r = Report(String::new());
    fill(a);
    let all: Vec<_> = panels().into_iter().filter(|p| only.is_none_or(|o| o == p.0)).collect();
    r.line("views memory at first", "MB", vec![memory().0]);
    if warm {
        let each = ahead(a);
        r.line("a panel painted ahead", "ms", each);
        r.line("views memory with panels painted ahead", "MB", vec![memory().0]);
    }

    // From the click to the first picture, and back.
    for (name, what) in &all {
        let (mut open, mut shut, mut look, mut paint, mut follow) = (vec![], vec![], vec![], vec![], vec![]);
        tally::count(true);
        for _ in 0..runs {
            tally::take();
            let t = Instant::now();
            a.open(what.clone(), None, None);
            a.settle();
            open.push(ms(t));
            let t = tally::take();
            look.push(t.looking);
            paint.push(t.painting);
            let t = Instant::now();
            a.settle();
            follow.push(ms(t));
            calm(a, 120);
            let t = Instant::now();
            a.shut(false);
            a.settle();
            shut.push(ms(t));
            calm(a, 260);
        }
        r.line(&format!("first {name}"), "ms", open.iter().take(1).copied().collect());
        a.trim();
        calm(a, 60);
        let t = Instant::now();
        a.open(what.clone(), None, None);
        a.settle();
        r.line(&format!("after a rest {name}"), "ms", vec![ms(t)]);
        a.shut(false);
        a.settle();
        calm(a, 260);
        r.line(&format!("open {name}"), "ms", open.into_iter().skip(1).collect());
        r.line(&format!("open {name} to say what there is"), "ms", look.into_iter().skip(1).collect());
        r.line(&format!("open {name} to paint it"), "ms", paint.into_iter().skip(1).collect());
        r.line(&format!("open {name} and the clicks after it"), "ms", follow.into_iter().skip(1).collect());
        r.line(&format!("shut {name}"), "ms", shut);
        tally::count(false);
    }
    r.line("views memory after all were open", "MB", vec![memory().0]);
    r.line("views memory of our own", "MB", own::memory());
    if only.is_none() {
        keys(a, runs, &mut r);
    }
    // The pointer goes along the bar.
    let at = a.screens.first().filter(|_| only.is_none()).and_then(|s| Some((s.input, s.input_bounds, s.scale, s.bar.first()?.1.rect, s.bar.last()?.1.rect)));
    if let Some((h, by, k, first, last)) = at {
        let mut v = vec![];
        for i in 0..runs * 10 {
            let x = first.x + (last.right() - first.x) * i as f32 / (runs * 10) as f32;
            let t = Instant::now();
            a.input(Ev::Move(h, (x * k) as i32 - by.0, (first.cy() * k) as i32 - by.1));
            a.settle();
            v.push(ms(t));
            pump(a);
        }
        r.line("pointer along the bar", "ms", v);
        a.input(Ev::Leave(h));
        a.shut(false);
        a.settle();
        calm(a, 600);
    }

    // The same state again and again. Whatever is painted then is painted for nothing.
    let bits: Vec<u64> = (0..64).map(|i| 1 << i).collect();
    let again = |a: &mut App, r: &mut Report, name: &str, what: &What| {
        let mine = match what {
            What::Island(_) => a.st.cfg.bar.order.iter().fold(0, |t, i| t | views::topics(&a.st, &What::Island(*i))),
            w => views::topics(&a.st, w),
        };
        let mut v = vec![];
        for _ in 0..runs {
            a.dirty = mine;
            let t = Instant::now();
            a.settle();
            v.push(ms(t));
        }
        r.line(&format!("again {name}"), "ms", v);
        tally::count(true);
        a.dirty = topic::ALL;
        a.settle();
        tally::take();
        for b in &bits {
            a.dirty = *b;
            a.settle();
        }
        let t = tally::take();
        tally::count(false);
        r.line(&format!("useless {name} paints"), "", vec![t.paints as f64]);
        r.line(&format!("useless {name} pixels"), "Mpx", vec![t.pixels as f64 / 1e6]);
        r.line(&format!("useless {name} pieces"), "", vec![t.pieces as f64]);
    };
    again(a, &mut r, "bar", &What::Island(Island::Status));
    for (name, what) in &all {
        a.open(what.clone(), None, None);
        a.settle();
        calm(a, 400);
        again(a, &mut r, name, what);
        a.shut(false);
        a.settle();
        calm(a, 260);
    }

    if only.is_none() {
        changes(a, &mut r, runs, None);
    }
    a.shut(false);
    a.settle();
    calm(a, 600);
    let (own, used) = memory();
    r.line("views memory", "MB", vec![own]);
    r.line("views memory in use", "MB", vec![used]);
    r.write(to, false);
}
/// How long it takes to show something new, and how much is painted for it. The switch is one that can be seen on that page.
fn changes(a: &mut App, r: &mut Report, runs: usize, only: Option<&str>) {
    // One minute passes, one switch turns, one letter comes: how much is painted for it.
    tally::count(true);
    let change = |a: &mut App, r: &mut Report, name: &str, f: &mut dyn FnMut(&mut App, usize)| {
        if only.is_some_and(|o| o != name) {
            return;
        }
        let (mut v, mut px, mut same) = (vec![], vec![], vec![]);
        for i in 0..runs {
            tally::take();
            let t = Instant::now();
            f(a, i);
            a.settle();
            v.push(ms(t));
            let t = tally::take();
            px.push(t.pixels as f64 / 1e6);
            same.push(t.paints as f64);
            pump(a);
        }
        r.line(&format!("change {name}"), "ms", v);
        r.line(&format!("change {name} pixels"), "Mpx", px);
        r.line(&format!("change {name} paints"), "", same);
    };
    change(a, r, "a minute", &mut |a, _| {
        a.st.now += 60;
        a.dirty |= topic::CLOCK | topic::AGENDA;
    });
    change(a, r, "a second", &mut |a, _| {
        a.st.now += 1;
        a.dirty |= topic::SECOND;
    });
    // The numbers are other ones each time, so they are painted.
    change(a, r, "the meters", &mut |a, i| {
        let mut s = a.st.stats.clone();
        (s.cpu, s.mem_used) = (0.03 + (i % 7) as f32 * 0.02, s.mem_total / 100 * (30 + i as u64 % 5));
        (s.down, s.up) = (1e5 + i as f64 * 7e4, 3e4 + i as f64 * 2e4);
        s.disks.iter_mut().for_each(|d| d.busy = (i % 9) as f32 * 0.1);
        s.gpus.iter_mut().for_each(|g| g.load = (i % 8) as f32 * 0.1);
        let ask = smooth_platform::stats::Ask { disks: true, disk_activity: true, gpu: true, ..Default::default() };
        a.message(Msg::Stats(s, None, ask));
    });
    change(a, r, "another window", &mut |a, i| {
        a.st.active = [21, 41][i % 2];
        a.dirty |= topic::APPS;
    });
    a.open(What::Quick(Quick::Main), None, None);
    a.settle();
    calm(a, 400);
    change(a, r, "the volume", &mut |a, i| {
        a.st.sound.volume = 0.3 + (i % 20) as f32 * 0.01;
        a.dirty |= topic::SOUND;
    });
    a.shut(false);
    a.open(What::Settings(Page::Bar), None, None);
    a.settle();
    calm(a, 400);
    change(a, r, "a switch", &mut |a, _| {
        a.st.cfg.bar.reserve_space = !a.st.cfg.bar.reserve_space;
        a.dirty |= topic::VIEW;
    });
    tally::count(false);
}
fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
/// Whatever is on its way gets there.
pub fn calm(a: &mut App, time: u64) {
    let until = Instant::now() + Duration::from_millis(time);
    while Instant::now() < until {
        pump(a);
        a.settle();
        std::thread::sleep(Duration::from_millis(4));
    }
}
/// Pictures and beats may come in. Everything else would change what is measured.
fn pump(a: &mut App) {
    crate::win::pump();
    while crate::win::next().is_some() {}
    a.link.awake();
    a.take_in(|m| matches!(m, Msg::Beat | Msg::Icon(..)));
    let _ = util::now();
}
