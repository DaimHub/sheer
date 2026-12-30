//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::claude::HOOK;
use crate::guard;
use crate::win::{self, call, Call};
use smooth_core::i18n::{pair, tr};
use smooth_core::store::write_atomic;
use smooth_core::APP;
use smooth_platform::{apps, pointer, signin, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Sheer";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

/// The word by which this program knows that Windows has started it from its list.
pub const LISTED: &str = "listed";
/// Started by the task, see `schedule`.
pub const SIGNED_IN: &str = "--signed-in";

/// What stands in that list. Up to 1.2.0 a word it did not know was a mistake, but an empty one the same as none: whoever goes back to one
/// of those still has it started.
fn start_line(exe: &Path) -> String {
    format!("\"{}\" \"\" {LISTED}", exe.display())
}
/// What an entry of the list starts, if that is still there.
fn starts(entry: &str) -> Option<PathBuf> {
    let there = |p: &str| Path::new(p).is_file();
    Some(smooth_core::removal::split(entry, there).0).filter(|p| there(p)).map(PathBuf::from)
}
/// Which copy Windows starts, if any.
fn started() -> Option<PathBuf> {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    util::reg_text(HKEY_CURRENT_USER, RUN, APP).filter(|_| !off).and_then(|e| starts(&e))
}
pub fn autostart() -> bool {
    started().is_some()
}
pub fn set_autostart(on: bool) -> Done {
    let done = list(on);
    schedule(Duration::ZERO);
    done
}
fn list(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &start_line(&exe()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

/// Windows comes to its list only once Explorer has been at rest for a while, and then takes one program after the other. Who comes last
/// may be there half a minute after the taskbar that it is to replace. A task begins in the second in which somebody signs in. But it may
/// be forbidden, and Windows leaves one out now and then. So the list stays what counts: it says whether this program starts at all, where
/// everybody looks for that, and it starts this program if the task has not.
///
/// In `after`, as it takes the service that keeps the tasks a moment to answer.
fn schedule(after: Duration) {
    // Windows would start one with a folder of its own without that folder.
    if std::env::var_os("SHEER_HOME").is_none() {
        util::thread("schedule", move || {
            std::thread::sleep(after);
            scheduled();
        });
    }
}
fn scheduled() {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if !is_started() {
        let _ = signin::remove(APP);
        return;
    }
    let want = signin::Task { program: exe().display().to_string(), arguments: SIGNED_IN.into(), on: true };
    // Whoever has switched it off among the tasks of Windows has a reason for it.
    if signin::get(APP).is_none_or(|t| t.on && t != want) {
        let _ = signin::set(APP, &want, tr("Open Sheer when Windows starts"));
    }
}
/// Whether it is this copy that Windows starts.
fn is_started() -> bool {
    started().is_some_and(|e| e.as_os_str().eq_ignore_ascii_case(exe()))
}
/// The task has started this one. It starts the copy that stays once there is a taskbar to replace, and ends: what a task starts belongs
/// to it, and all that this program starts later would as well.
pub fn signed_in() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if !is_started() {
        // Switched off in the Task Manager, or replaced by another copy, while nobody was there to see it.
        return scheduled();
    }
    let since = Instant::now();
    while !win::there() {
        if taskbar::ready() {
            let _ = guard::send(&exe(), true);
            return;
        }
        // Something is not as usual. The list comes later, when everything has calmed down.
        if since.elapsed() > Duration::from_secs(60) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// This copy may have been moved, or have taken over from one with another name. Whatever the user has set up to call that one calls
/// this one from now on: Windows at the next start, and Claude Code if the file it knows is gone.
pub fn stay() {
    let line = start_line(&exe());
    if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some_and(|s| !s.eq_ignore_ascii_case(&line)) {
        let _ = util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &line);
    }
    schedule(Duration::from_secs(10));
    if let Ok(mut m) = read_settings() {
        if mend(&mut m) {
            let _ = write_settings(m);
        }
    }
}

/// This program goes on under another name than `was`. What Windows and Claude Code call to start it is only corrected: neither is
/// asked to do anything that it did not do before.
pub fn succeed(was: &str) {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, was).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    if util::reg_text(HKEY_CURRENT_USER, RUN, was).is_some() {
        if !off {
            let _ = set_autostart(true);
        }
        util::reg_delete(HKEY_CURRENT_USER, RUN, was);
        util::reg_delete(HKEY_CURRENT_USER, APPROVED, was);
    }
    if let Ok(mut m) = read_settings() {
        if mend_if(&mut m, |p| named(p, was)) {
            let _ = write_settings(m);
        }
    }
}
/// `was.exe`, or that with a number.
fn named(exe: &Path, was: &str) -> bool {
    let name = exe.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    name.strip_prefix(&was.to_lowercase()).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

/// The first start of this copy: whoever has set up Smooth before finds the same settings here. They are copied, so
/// neither program changes those of the other.
pub fn inherit() {
    // A folder chosen by a variable is meant to begin empty.
    if std::env::var_os("SHEER_HOME").is_none() {
        inherit_from(&folder("LOCALAPPDATA", "Smooth"), &util::data_dir());
    }
}
fn inherit_from(theirs: &Path, ours: &Path) {
    let (from, to) = (theirs.join("config.toml"), ours.join("config.toml"));
    if to.exists() {
        return;
    }
    if let Ok(text) = std::fs::read_to_string(from) {
        let _ = std::fs::write(to, smooth_core::config::Config::adopt(&text));
    }
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Sheer")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Sheer.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Sheer is still running")))
}

/// Whether this is the installed copy, and not one that runs from where it was downloaded to.
pub fn installed() -> bool {
    exe() == home().join("sheer.exe")
}
/// Install from inside the running program. A second process does it, as this one has to leave for the installed copy.
pub fn begin() -> Done {
    Command::new(exe()).arg("--install").spawn().map(drop).map_err(wrong)
}
/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("sheer.exe"));
    if from != to {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", smooth_core::release::SOURCE.split('/').next().unwrap_or(APP)),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &start_line(&to))?;
        }
        guard::send(&to, false).map_err(wrong)?;
    }
    Ok(())
}

/// After an update: Windows starts this one from now on, if it does so at all, and shows its version in *Installed apps*.
pub fn refresh() {
    if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
        let _ = util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &start_line(&exe()));
    }
    let to = home().join("sheer.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Sheer from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("sheer.exe");
    if let Some(pid) = call(Call::Quit) {
        guard::ended(pid, Duration::from_secs(10));
    }
    pointer::restore();
    taskbar::restore();
    if claude_undo().and_then(|_| claude_hush()).is_ok() {
        // Both were only there to give the status line back.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    list(false)?;
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    scheduled();
    let _ = std::fs::remove_file(shortcut());
    crate::update::clean_beside(&to);
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("SHEER_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        smooth_core::store::forget(&util::data_dir());
    }
    ask(tr("Sheer has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new(util::system("cmd.exe")).raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("SHEER_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Sheer"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// Whose limits a status line tells. Who has several accounts gives each a folder of its own; the usual one is where every program is sent.
fn claude_account() -> String {
    let usual = util::reg_text(HKEY_CURRENT_USER, "Environment", "CLAUDE_CONFIG_DIR").map_or_else(|| folder("USERPROFILE", ".claude"), PathBuf::from);
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).filter(|d| *d != usual);
    dir.map_or(String::new(), |d| smooth_core::usage::claude_account(&d.to_string_lossy()))
}
/// How the settings of Claude Code were before this program first changed them.
fn before_us(settings: &Path) -> PathBuf {
    settings.with_extension("json.before-sheer")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(pair(tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of this program that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| runs(l, FLAG)))
}
fn runs(line: &str, flag: &str) -> bool {
    line.contains(flag) && copy(line, flag).is_none_or(|p| p.is_file())
}
/// Which copy of this program a command runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy<'a>(line: &'a str, flag: &str) -> Option<&'a Path> {
    let before = line.split_once(flag)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// Has Claude Code ever been used here?
pub fn claude_here() -> bool {
    claude_settings().parent().is_some_and(|d| d.is_dir())
}
/// Its settings as they were before the first change stay beside them.
fn keep_first() -> Result<(), String> {
    let p = claude_settings();
    let copy = before_us(&p);
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    Ok(())
}
/// This program with an option, for whatever shell Claude Code uses: forward slashes work in all of them.
fn command(flag: &str) -> String {
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    format!("{path} {flag}")
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    if !claude_here() {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    keep_first()?;
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), command(FLAG).into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    for (_, f) in smooth_core::store::claude_files(&util::data_dir()) {
        let _ = std::fs::remove_file(f);
    }
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

// Claude Code also calls programs at certain moments, its hooks. That is the documented way to hear that it wants something.

/// Which moments, and what they have to be about. All of them are nearly as old as hooks are: whether a version of Claude Code takes
/// settings that name a moment it does not know is nowhere to be read.
const MOMENTS: [(&str, &str); 6] = [
    ("Notification", "permission_prompt|elicitation_dialog|elicitation_url_dialog|agent_needs_input|quota_auto_resume_stale"),
    ("PreToolUse", "AskUserQuestion|ExitPlanMode"),
    ("PostToolUse", "AskUserQuestion|ExitPlanMode"),
    ("UserPromptSubmit", ""),
    ("Stop", ""),
    ("SessionEnd", ""),
];
type Settings = serde_json::Map<String, serde_json::Value>;

/// Take our hooks out again, along with what only they were in.
fn unhook(m: &mut Settings) {
    let Some(all) = m.get_mut("hooks").and_then(|h| h.as_object_mut()) else { return };
    let ours = |h: &serde_json::Value| h.get("command").and_then(|c| c.as_str()).is_some_and(|c| c.contains(HOOK));
    let had = all.len();
    all.retain(|_, groups| {
        let Some(groups) = groups.as_array_mut() else { return true };
        let had = groups.len();
        groups.retain_mut(|g| {
            let Some(hooks) = g.get_mut("hooks").and_then(|h| h.as_array_mut()) else { return true };
            let had = hooks.len();
            hooks.retain(|h| !ours(h));
            hooks.len() == had || !hooks.is_empty()
        });
        groups.len() == had || !groups.is_empty()
    });
    if all.len() < had && all.is_empty() {
        m.shift_remove("hooks");
    }
}
/// `None` when there is something else where hooks belong.
fn hook(m: &mut Settings, command: &str) -> Option<()> {
    use serde_json::json;
    unhook(m);
    let all = m.entry("hooks").or_insert_with(|| json!({})).as_object_mut()?;
    for (moment, about) in MOMENTS {
        // In the background: Claude does not wait for it, and if it fails nothing is held up.
        let ours = json!([{ "type": "command", "command": command, "async": true, "timeout": 10 }]);
        let group = if about.is_empty() { json!({ "hooks": ours }) } else { json!({ "matcher": about, "hooks": ours }) };
        all.entry(moment).or_insert_with(|| json!([])).as_array_mut()?.push(group);
    }
    Some(())
}
fn hooked(m: &Settings) -> bool {
    let has = |moment: &str| {
        let groups = m.get("hooks")?.get(moment)?.as_array()?;
        let mut all = groups.iter().filter_map(|g| g.get("hooks")?.as_array()).flatten().filter_map(|h| h.get("command")?.as_str());
        all.any(|c| runs(c, HOOK)).then_some(())
    };
    MOMENTS.iter().all(|x| has(x.0).is_some())
}
/// Does Claude Code tell us when it wants something?
pub fn claude_tells() -> bool {
    read_settings().is_ok_and(|m| hooked(&m))
}
/// Let what calls a copy of this program that is gone call this one. `false` when there is nothing of the kind.
fn mend(m: &mut Settings) -> bool {
    mend_if(m, |p| !p.is_file())
}
/// The same for every copy of which `wrong` says so.
fn mend_if(m: &mut Settings, wrong: impl Fn(&Path) -> bool) -> bool {
    let mut mended = false;
    let mut look = |line: &mut serde_json::Value| {
        for flag in [FLAG, HOOK] {
            if line.as_str().and_then(|l| copy(l, flag)).is_some_and(&wrong) {
                *line = command(flag).into();
                mended = true;
            }
        }
    };
    let groups = m.get_mut("hooks").and_then(|h| h.as_object_mut()).into_iter().flat_map(|all| all.values_mut()).filter_map(|g| g.as_array_mut()).flatten();
    groups.filter_map(|g| g.get_mut("hooks")?.as_array_mut()).flatten().filter_map(|h| h.get_mut("command")).for_each(&mut look);
    if let Some(l) = m.get_mut("statusLine").and_then(|l| l.get_mut("command")) {
        look(l);
    }
    mended
}
/// Called only when the user asks for it.
pub fn claude_listen() -> Result<(), String> {
    let mut m = read_settings()?;
    if !claude_here() {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    hook(&mut m, &command(HOOK)).ok_or_else(|| format!("{}: {}", tr("This file cannot be read"), claude_settings().display()))?;
    keep_first()?;
    write_settings(m)
}
/// Take the hooks away, and forget what they told.
pub fn claude_hush() -> Result<(), String> {
    let _ = std::fs::remove_dir_all(crate::claude::folder());
    let was = read_settings()?;
    let mut m = was.clone();
    unhook(&mut m);
    if m == was {
        return Ok(());
    }
    write_settings(m)
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    let file = crate::jobs::claude_file(&claude_account());
    if let Some(note) = smooth_core::usage::claude_note(&std::fs::read_to_string(&file).unwrap_or_default(), &json) {
        let _ = write_atomic(&file, note.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or_else(|| util::system(r"WindowsPowerShell\v1.0\powershell.exe").into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = smooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let what = if ai.count == smooth_core::config::Count::Left { "left" } else { "used" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}% {what}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::{copy, hook, hooked, inherit_from, mend, mend_if, named, start_line, starts, unhook, Settings, FLAG, MOMENTS};
    use std::path::Path;

    #[test]
    fn settings_of_the_original_are_copied_once() {
        let dir = std::env::temp_dir().join(format!("sheer-inherit-{}", std::process::id()));
        let (theirs, ours) = (dir.join("Smooth"), dir.join("Sheer"));
        let _ = std::fs::remove_dir_all(&dir);
        for d in [&theirs, &ours] {
            std::fs::create_dir_all(d).unwrap();
        }
        let read = || std::fs::read_to_string(ours.join("config.toml")).ok();
        inherit_from(&theirs, &ours);
        assert_eq!(read(), None, "nothing to copy, and that is no trouble");
        std::fs::write(theirs.join("config.toml"), "first").unwrap();
        inherit_from(&theirs, &ours);
        assert_eq!(read().as_deref(), Some("first"));
        std::fs::write(theirs.join("config.toml"), "second").unwrap();
        inherit_from(&theirs, &ours);
        assert_eq!(read().as_deref(), Some("first"), "from then on each goes its own way");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn notices_that_the_copy_to_start_is_gone() {
        let here = std::env::current_exe().unwrap().display().to_string();
        for there in [format!("\"{here}\""), here.clone(), format!("\"{here}\" --later"), start_line(Path::new(&here))] {
            assert_eq!(starts(&there).as_deref(), Some(Path::new(&here)), "{there}");
        }
        for gone in [format!("\"{here}.gone.exe\""), String::new(), r#""C:\Nowhere\sheer.exe"#.into(), start_line(Path::new(r"C:\Nowhere\sheer.exe"))] {
            assert_eq!(starts(&gone), None, "{gone}");
        }
    }
    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/sheer.exe --claude-statusline", FLAG), Some(Path::new("C:/Apps/sheer.exe")));
        assert_eq!(copy("\"C:/My Apps/sheer.exe\" --claude-statusline", FLAG), Some(Path::new("C:/My Apps/sheer.exe")));
        for own in [
            "bash -c 'C:/Apps/sheer.exe --claude-statusline | head -1'",
            "& \"C:/Apps/sheer.exe\" --claude-statusline",
            "C:/wrap.exe C:/Apps/sheer.exe --claude-statusline",
            "~/sheer.exe --claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own, FLAG), None, "{own}");
        }
    }

    #[test]
    fn hooks_come_and_go_without_a_trace() {
        let read = |t: &str| serde_json::from_str::<Settings>(t).unwrap();
        // Somebody has hooks already, one of them for the same moment, and one that is empty.
        let theirs = r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}],"PreCompact":[]},"statusLine":{"type":"command","command":"x"}}"#;
        for before in [theirs, "{}", r#"{"hooks":{}}"#] {
            let mut m = read(before);
            // Twice makes no difference, and an older place of this program is forgotten.
            hook(&mut m, "C:/old/sheer.exe --claude-hook").unwrap();
            hook(&mut m, "say --claude-hook").unwrap();
            let text = serde_json::to_string(&m).unwrap();
            assert_eq!((text.matches("--claude-hook").count(), text.contains("C:/old")), (MOMENTS.len(), false), "{before}");
            assert!(hooked(&m));
            assert_eq!(text.contains("say done"), before == theirs, "theirs stays");
            unhook(&mut m);
            assert!(!hooked(&m));
            let empty = before == r#"{"hooks":{}}"#;
            assert_eq!(serde_json::to_string(&m).unwrap(), if empty { "{}" } else { before });
        }
        let mut m = Settings::new();
        hook(&mut m, "C:/nowhere/sheer.exe --claude-hook").unwrap();
        assert!(!hooked(&m), "that copy is gone");
        m.insert("statusLine".into(), read(r#"{"type":"command","command":"C:/nowhere/sheer.exe --claude-statusline"}"#).into());
        assert!(mend(&mut m) && hooked(&m), "this one takes its place");
        assert!(!serde_json::to_string(&m).unwrap().contains("nowhere") && !mend(&mut m));
        hook(&mut m, "C:/there/before-13.exe --claude-hook").unwrap();
        assert!(mend_if(&mut m, |p| named(p, "Before")) && !serde_json::to_string(&m).unwrap().contains("before-13"), "it has another name now");
        assert!(named(Path::new("C:/x/before.exe"), "Before") && !named(Path::new("C:/x/beforehand.exe"), "Before"));
        for theirs in ["{}", theirs, r#"{"hooks":7,"statusLine":"x"}"#, r#"{"hooks":{"Stop":[7,{"hooks":[{"command":"say --claude-hook"}]}]}}"#] {
            let mut m = read(theirs);
            assert!(!mend(&mut m) && m == read(theirs), "{theirs}");
        }
        for odd in [r#"{"hooks":7}"#, r#"{"hooks":{"Stop":"x"}}"#] {
            assert_eq!(hook(&mut read(odd), "x --claude-hook"), None, "better not to touch it");
        }
    }
}
