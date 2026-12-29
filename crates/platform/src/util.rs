//! Small helpers shared by the other modules.
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{SetKernelObjectSecurity, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR};
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}
pub fn id(h: HWND) -> isize {
    h.0 as isize
}
/// Text of a fixed-size, zero-terminated buffer.
pub fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
/// Take over a string allocated by COM.
pub fn take(p: PWSTR) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// `%LOCALAPPDATA%\Sheer`, or `SHEER_HOME` for tests and portable use.
pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("SHEER_HOME") {
        return p.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join(smooth_core::APP)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
const EPOCH: i64 = 11_644_473_600;
/// Seconds of local time for a moment in UTC, daylight saving included.
pub fn to_local(utc: i64) -> i64 {
    unsafe {
        let t = ((utc + EPOCH) * 10_000_000) as u64;
        let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut s, mut l, mut out) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
        if FileTimeToSystemTime(&ft, &mut s).is_err() || SystemTimeToTzSpecificLocalTime(None, &s, &mut l).is_err() || SystemTimeToFileTime(&l, &mut out).is_err() {
            return utc;
        }
        ((out.dwHighDateTime as u64) << 32 | out.dwLowDateTime as u64) as i64 / 10_000_000 - EPOCH
    }
}
pub fn local_now() -> i64 {
    to_local(now())
}

pub fn reg_u32(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
pub fn reg_bytes(root: HKEY, path: &str, name: &str) -> Option<Vec<u8>> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    unsafe {
        let mut n = 0u32;
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, None, Some(&mut n)).ok().ok()?;
        let mut v = vec![0u8; n as usize];
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, Some(v.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        v.truncate(n as usize);
        Some(v)
    }
}
/// The names of the keys under a key.
pub fn reg_keys(root: HKEY, path: &str) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_ok() {
            // No key has a longer name.
            let (mut b, mut n) = ([0u16; 256], 256);
            while RegEnumKeyExW(k, out.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok() {
                out.push(String::from_utf16_lossy(&b[..n as usize]));
                n = 256;
            }
            let _ = RegCloseKey(k);
        }
    }
    out
}
pub fn reg_text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let b = reg_bytes(root, path, name)?;
    Some(text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()))
}
/// Live host backdrop blur requires Windows 11 (build 22000+).
pub fn win11() -> bool {
    reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.parse::<u32>().ok()).is_some_and(|b| b >= 22000)
}
pub fn reg_set_text(root: HKEY, path: &str, name: &str, value: &str) -> Result<()> {
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok() }
}
pub fn reg_set_u32(root: HKEY, path: &str, name: &str, value: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as _), 4).ok() }
}
pub fn reg_delete(root: HKEY, path: &str, name: &str) {
    unsafe {
        let _ = RegDeleteKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name));
    }
}

/// Removes a key and everything in it.
pub fn reg_delete_tree(root: HKEY, path: &str) {
    unsafe {
        let _ = RegDeleteTreeW(root, &HSTRING::from(path));
    }
}
/// The old eight-letter form of a path, which has no spaces; the path itself where there is none.
pub fn short_path(p: &std::path::Path) -> String {
    let mut b = [0u16; 1024];
    let n = unsafe { windows::Win32::Storage::FileSystem::GetShortPathNameW(&HSTRING::from(p.as_os_str()), Some(&mut b)) } as usize;
    let long = p.to_string_lossy();
    if n == 0 || n >= b.len() || !long.contains(' ') {
        long.into_owned()
    } else {
        text(&b[..n])
    }
}

/// Choices the user made in Windows that the shell follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemLook {
    pub dark: bool,
    pub transparency: bool,
    pub animations: bool,
    pub h24: bool,
    /// Whether decimals are written with a comma, as the region settings have it.
    pub comma: bool,
    /// The language Windows is in, one of `i18n::locales`.
    pub language: &'static str,
    /// The accent colour of Windows as `0xrrggbb`. Programs with moving wallpapers can keep it in step with the picture.
    pub accent: Option<u32>,
}
/// The language Windows shows itself in, such as `pl-PL`. The region is set on its own there and says nothing about it.
fn ui_language() -> String {
    language_name(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}
fn language_name(id: u16) -> String {
    let mut name = [0u16; 85];
    unsafe { windows::Win32::Globalization::LCIDToLocaleName(id as u32, Some(&mut name), 0) };
    text(&name)
}
/// The languages of the keyboards the user can switch between.
pub fn typed_languages() -> Vec<String> {
    let mut all = [windows::Win32::UI::Input::KeyboardAndMouse::HKL::default(); 32];
    let n = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList(Some(&mut all)) };
    all.iter().take(n.max(0) as usize).map(|k| language_name(k.0 as usize as u16)).collect()
}
/// That of a new Windows in English.
impl Default for SystemLook {
    fn default() -> SystemLook {
        SystemLook { dark: true, transparency: true, animations: true, h24: true, comma: false, language: "en", accent: None }
    }
}

pub fn system_look() -> SystemLook {
    const P: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    unsafe {
        let mut anim = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
        let region = |name| reg_text(HKEY_CURRENT_USER, r"Control Panel\International", name);
        SystemLook {
            dark: reg_u32(HKEY_CURRENT_USER, P, "SystemUsesLightTheme") != Some(1),
            transparency: reg_u32(HKEY_CURRENT_USER, P, "EnableTransparency") != Some(0),
            animations: anim.as_bool(),
            h24: region("sShortTime").is_none_or(|f| f.contains('H')),
            comma: region("sDecimal").is_some_and(|d| d == ","),
            language: smooth_core::i18n::detect(&ui_language()),
            // Kept as 0xaabbggrr.
            accent: reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM", "AccentColor").map(|c| c.swap_bytes() >> 8),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: isize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub primary: bool,
}
/// All screens together: left, top, width, height.
pub fn desktop() -> [i32; 4] {
    unsafe { [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m)) }
}
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<Monitor>);
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let r = i.monitorInfo.rcMonitor;
                out.push(Monitor {
                    id: m.0 as isize,
                    name: text(&i.szDevice),
                    x: r.left,
                    y: r.top,
                    w: r.right - r.left,
                    h: r.bottom - r.top,
                    scale: dx as f32 / 96.0,
                    primary: i.monitorInfo.dwFlags & 1 != 0,
                });
            }
            true.into()
        }
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| (!m.primary, m.x, m.y));
    v
}
pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}
/// Whether a key was pressed since this was last asked, whoever has the keyboard.
pub fn pressed(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) != 0 }
}
/// The one a window is on, or most of it.
pub fn monitor_of(h: isize) -> isize {
    unsafe { MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST).0 as isize }
}
pub fn monitor_at(x: i32, y: i32) -> isize {
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST).0 as isize }
}

/// Open anything the shell can open: a path, a link, `ms-settings:` pages.
pub fn open(target: &str) -> bool {
    run(target, "", false)
}
pub fn run(target: &str, args: &str, admin: bool) -> bool {
    let dir = std::path::Path::new(target).parent().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    unsafe {
        let r = ShellExecuteW(None, if admin { w!("runas") } else { w!("open") }, &HSTRING::from(target), &HSTRING::from(args), &HSTRING::from(dir), SW_SHOWNORMAL);
        r.0 as isize > 32
    }
}
/// Open a folder in a window of its own, even where Explorer would rather add a tab to one that is open.
pub fn open_beside(folder: &str) -> bool {
    let new = unsafe { ShellExecuteW(None, w!("opennewwindow"), &HSTRING::from(folder), None, None, SW_SHOWNORMAL) };
    new.0 as isize > 32 || open(folder)
}
/// Open a file with the program that changes such files.
pub fn edit(path: &str) -> bool {
    unsafe { ShellExecuteW(None, w!("edit"), &HSTRING::from(path), None, None, SW_SHOWNORMAL).0 as isize > 32 }
}
/// Show a file selected in its folder.
pub fn reveal(path: &str) {
    run("explorer.exe", &format!("/select,\"{path}\""), false);
}

/// Bring a window to the front and give it the keyboard.
pub fn foreground(w: HWND) {
    unsafe {
        // Windows grants the right to do so to whoever sent the last input. While some games run it takes no input from
        // programs; then only the way Alt+Tab goes is open.
        let nothing = [INPUT { r#type: INPUT_MOUSE, ..Default::default() }];
        if SendInput(&nothing, size_of::<INPUT>() as i32) == 1 {
            let _ = SetForegroundWindow(w);
        } else {
            SwitchToThisWindow(w, true);
        }
    }
}

/// End this process, once everything is saved and given back. Nothing may be tidied up after that: in the ordinary way Windows stops
/// the other threads first, and then lets go what this one has kept. Direct2D and Direct3D want their own threads for that, and
/// without them it is a crash, after which the guard starts the program again.
pub fn end(code: i32) -> ! {
    let _ = std::io::Write::flush(&mut std::io::stdout());
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), code as u32);
    }
    std::process::abort()
}

pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).stack_size(512 * 1024).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        f();
    });
    if let Err(e) = r {
        eprintln!("cannot start a thread: {e}");
    }
}

/// The same for something that is needed as long as the program runs. If it goes wrong it begins anew, at first at once and then
/// ever later. When it ends by itself it is over.
pub fn always(name: &str, mut f: impl FnMut() + Send + 'static) {
    thread(name, move || {
        let mut falls = 0;
        loop {
            let began = Instant::now();
            // What it leaves behind is no worse than after an error. `crash.txt` has the reason.
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut f)).is_ok() {
                return;
            }
            falls = if began.elapsed() > Duration::from_secs(900) { 0 } else { falls + 1 };
            std::thread::sleep(Duration::from_millis(100 << falls.min(13)));
        }
    });
}
/// Whoever ends all programs of this name does not get this one: it still has something to do, and leaves by itself. Windows, and
/// who has been given the rights for that, can end it all the same.
pub fn stays() -> bool {
    // Read from left to right: the system may do anything, others anything but that, if they are the user or administrators.
    let who = h!("D:(A;;0x1fffff;;;SY)(D;;0x1;;;WD)(A;;0x1fffff;;;BA)(A;;0x1fffff;;;S-1-3-4)");
    unsafe {
        let mut rule = PSECURITY_DESCRIPTOR::default();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(who, SDDL_REVISION_1, &mut rule, None).is_err() {
            return false;
        }
        let done = SetKernelObjectSecurity(GetCurrentProcess(), DACL_SECURITY_INFORMATION, rule).is_ok();
        LocalFree(Some(HLOCAL(rule.0)));
        done
    }
}

/// Right after signing in, not every service of Windows is there yet. Ask again, less and less often, for about two minutes.
pub(crate) fn patiently<T>(f: impl Fn() -> Result<T>) -> Option<T> {
    [0, 1, 2, 4, 8, 15, 30, 60].into_iter().find_map(|s| {
        std::thread::sleep(std::time::Duration::from_secs(s));
        f().ok()
    })
}

/// An event of Windows, for as long as somebody has it.
pub struct Bell(isize);
impl Bell {
    pub fn new() -> Option<Bell> {
        unsafe { CreateEventW(None, false, false, None) }.ok().map(|h| Bell(h.0 as isize))
    }
    pub fn handle(&self) -> HANDLE {
        HANDLE(self.0 as _)
    }
    pub fn ring(&self) {
        let _ = unsafe { SetEvent(self.handle()) };
    }
    /// Whether it rings within so many milliseconds.
    pub fn wait(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.handle(), ms) == WAIT_OBJECT_0 }
    }
}
impl Drop for Bell {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.handle()) };
    }
}

/// Which of the programs with these file names is running, whoever started it.
pub fn running(names: &[&str]) -> Option<usize> {
    process(names).map(|p| p.0)
}
/// The same, and its number.
pub fn process(names: &[&str]) -> Option<(usize, u32)> {
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        let mut found = None;
        while more && found.is_none() {
            let file = text(&e.szExeFile);
            found = names.iter().position(|n| n.eq_ignore_ascii_case(&file)).map(|i| (i, e.th32ProcessID));
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        found
    }
}

/// Which process has started which. The one above may be over by now, and its number may be somebody else's.
pub fn parents() -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            out.insert(e.th32ProcessID, e.th32ParentProcessID);
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}

/// The programs this one was called by, the nearest one first. Left out are the shells that only passed the call on, and the desktop
/// everything begins with.
pub fn callers() -> Vec<u32> {
    let up = parents();
    let mut all: Vec<u32> = vec![];
    while let Some(p) = up.get(all.last().unwrap_or(&std::process::id())).copied().filter(|p| *p != 0 && !all.contains(p) && all.len() < 16) {
        all.push(p);
    }
    let is = |p: &u32, names: &[&str]| process_path(*p).is_some_and(|f| names.contains(&file_stem(&f).to_lowercase().as_str()));
    let own = |p: &u32| !is(p, &["bash", "sh", "cmd", "powershell", "pwsh", "conhost"]);
    all.into_iter().skip_while(|p| !own(p)).take_while(|p| !is(p, &["explorer"])).collect()
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
/// SHA-256 in small hexadecimal letters; empty if Windows cannot say.
pub fn sha256(b: &[u8]) -> String {
    digest(b).into_iter().flatten().map(|b| format!("{b:02x}")).collect()
}
pub fn digest(b: &[u8]) -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::*;
    let mut sum = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut sum) }.is_ok().then_some(sum)
}
/// Bytes that nobody can guess.
pub fn random() -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::*;
    let mut b = [0u8; 32];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then_some(b)
}
pub fn file_stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Seconds since the last key press or mouse move.
pub fn idle_seconds() -> u32 {
    unsafe {
        let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let _ = GetLastInputInfo(&mut i);
        windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) / 1000
    }
}

pub fn user_name() -> String {
    use windows::Win32::Security::Authentication::Identity::*;
    unsafe {
        let (mut b, mut n) = ([0u16; 256], 256u32);
        if GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) && n > 0 {
            return text(&b);
        }
    }
    std::env::var("USERNAME").unwrap_or_default()
}

pub mod session {
    //! Lock, sleep, sign out, restart, shut down.
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Security::*;
    use windows::Win32::System::Power::*;
    use windows::Win32::System::Shutdown::*;
    use windows::Win32::System::Threading::*;

    pub fn lock() {
        unsafe {
            let _ = LockWorkStation();
        }
    }
    pub fn sign_out() {
        unsafe {
            let _ = ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED);
        }
    }
    fn allow() -> Result<()> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t)?;
            let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut p.Privileges[0].Luid)?;
            p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let r = AdjustTokenPrivileges(t, false, Some(&p), 0, None, None);
            let _ = CloseHandle(t);
            r
        }
    }
    pub fn sleep() {
        let _ = allow();
        std::thread::spawn(|| unsafe { SetSuspendState(false, false, false) });
    }
    pub fn restart() {
        let _ = allow();
        unsafe {
            let _ = ExitWindowsEx(EWX_REBOOT | EWX_RESTARTAPPS, SHTDN_REASON_FLAG_PLANNED);
        }
    }
    pub fn shut_down() {
        let _ = allow();
        unsafe {
            let _ = ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED);
        }
    }
}

/// Hand memory that was freed, but kept at hand by the heaps, back to the system.
pub fn give_back() {
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::SystemServices::*;
    let how = HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, Flags: 0 };
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&how as *const _ as _), size_of_val(&how));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_stays() {
        use super::*;
        use windows::Win32::Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, SE_DEBUG_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES};
        let open = |how| unsafe { OpenProcess(how, false, GetCurrentProcessId()).map(|p| CloseHandle(p)).is_ok() };
        // PowerShell of an administrator hands on the right to open whatever there is. Without that it is a program like any other.
        unsafe {
            let (mut own, mut right) = (HANDLE::default(), TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() });
            LookupPrivilegeValueW(None, SE_DEBUG_NAME, &mut right.Privileges[0].Luid).unwrap();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut own).unwrap();
            AdjustTokenPrivileges(own, false, Some(&right), 0, None, None).unwrap();
            let _ = CloseHandle(own);
        }
        assert!(open(PROCESS_TERMINATE));
        assert!(stays());
        assert!(!open(PROCESS_TERMINATE), "it can be ended like any other");
        assert!(open(PROCESS_SYNCHRONIZE) && open(PROCESS_QUERY_LIMITED_INFORMATION), "it can be waited for");
    }
    #[test]
    fn what_is_always_needed_begins_anew() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut turn = 0;
        super::always("falls", move || {
            turn += 1;
            tx.send(turn).unwrap();
            assert!(turn > 2, "this one is meant to fall");
        });
        // The third time it ends by itself, and there is no fourth.
        assert_eq!(rx.iter().collect::<Vec<_>>(), [1, 2, 3]);
    }
    #[test]
    fn knows_the_language_of_windows() {
        let name = super::ui_language();
        assert!(name.len() >= 2 && name.is_ascii(), "{name}");
    }
    #[test]
    fn finds_running_programs() {
        let own = std::env::current_exe().unwrap();
        let own = own.file_name().unwrap().to_string_lossy().to_uppercase();
        assert_eq!(super::running(&["no such program.exe", &own]), Some(1));
        assert_eq!(super::running(&["no such program.exe"]), None);
    }
    #[test]
    fn sums() {
        assert_eq!(super::sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
