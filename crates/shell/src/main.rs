#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod app;
mod ask;
mod claude;
mod clips;
mod desk;
mod discord;
mod downloads;
mod drop;
mod guard;
mod heir;
mod homes;
mod icons;
mod input;
mod install;
mod jobs;
mod keys;
mod layout;
mod mails;
mod measure;
mod memos;
mod overlay;
mod phones;
mod pick;
mod render;
mod ring;
mod search;
mod start;
mod state;
mod storm;
mod surface;
mod take;
mod tiles;
mod todos;
mod ui;
mod uia;
mod update;
mod views;
mod win;

use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "sheer [option]
  (nothing)     start; if a copy is running, open its settings, or take its place if it is another version
  --try         start beside the Windows taskbar: nothing is hidden, no keys are taken
  --quit        end the running copy
  --restore     bring the Windows taskbar and its mouse pointers back
  --install     copy to your programs, with a shortcut
  --uninstall   remove that copy
  --version";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if first == claude::HOOK {
        // Many times a day, and nothing of the rest is needed for it.
        return claude::hook();
    }
    if matches!(first, "--render" | "--measure" | "--help" | "-h" | "/?" | "--version") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let end = |r: windows::core::Result<()>| {
        if let Err(e) = r {
            install::failed(&e);
            util::end(1);
        }
    };
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    smooth_core::i18n::set_language(util::system_look().language);
    match first {
        "" | "--try" => run(first == "--try", arg(1) == install::LISTED),
        install::SIGNED_IN => install::signed_in(),
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                util::end(1);
            }
        }
        "--measure" => {
            if let Err(e) = measure::run(&args[1..]) {
                eprintln!("{e}");
                util::end(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0), arg(2) == "--try"),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0), arg(2) == "--try"),
        "--handover" => update::hand_over(arg(1).parse().unwrap_or(0), arg(2), &args[3.min(args.len())..]),
        "--restore" => guard::restore(),
        "--quit" => {
            // Come back only when it is gone, so that whatever follows can start a new one.
            if let Some(pid) = win::call(win::Call::Quit) {
                guard::ended(pid, Duration::from_secs(10));
            }
        }
        "--install" => end(install::install()),
        "--uninstall" => end(install::uninstall()),
        "--claude-statusline" => install::claude_line(),
        "--version" => println!("{}", smooth_core::says()),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            util::end(2);
        }
    }
    util::end(0)
}

/// `listed`: Windows has started it from its list. Nobody is asking for anything then, if one is there already.
fn run(trial: bool, listed: bool) {
    util::set_trial(trial);
    if !trial {
        heir::succeed();
    }
    if update::take_over(trial) {
        return;
    }
    let since = Instant::now();
    while !guard::alone() {
        if guard::sent() {
            return;
        }
        // One that is about to end no longer answers. Then this one takes its place.
        if win::call(if listed { win::Call::Listed } else { win::Call::Show }).is_some() || since.elapsed() > Duration::from_secs(5) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // The task was quicker than the list, and somebody has ended that one again.
    if listed && desk::been_here() {
        return;
    }
    let early = ui::early();
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("SHEER_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    let other = guard::other();
    let how = app::Run { trial, other, hands_off: var("SHEER_TEST").is_some(), tame: false, listed, screens };
    if !trial && other.is_none() {
        // A copy that did not end properly may have left the taskbar hidden.
        taskbar::give_back(PATIENCE);
    }
    guard::start(trial);
    // Windows would start one with a folder of its own without that folder.
    if var("SHEER_HOME").is_none() {
        util::come_back(if trial { "--try" } else { "" });
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), &text);
        before(p);
        // Our own threads have names, and each does one thing. That one ends then or begins again, and the rest goes on. But there is
        // no way back up through Windows, where that has called one of them.
        if std::thread::current().name().is_none_or(|n| n == "main") || text.contains("cannot unwind") {
            fallen()
        }
    }));
    if let Err(e) = app::start(how, early) {
        guard::give_back(PATIENCE);
        install::failed(&e);
        util::end(1);
    }
}

/// The program cannot go on. What is on its way to the disk still gets there, and Windows gets everything back. Its guard sees how
/// it ended, and starts it again.
fn fallen() -> ! {
    smooth_core::store::finish_writing();
    guard::give_back(PATIENCE);
    util::end(guard::PANIC as i32)
}
