//! Small helpers shared by the other modules.
use smooth_core::color::{rgb, Contrast};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{SetKernelObjectSecurity, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR};
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Recovery::{RegisterApplicationRestart, RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetSystemDirectoryW, GetSystemWindowsDirectoryW};
use windows::Win32::System::Threading::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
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
/// What Windows does with a message that is not for us. Without a window it may mean all there are, and wait for good for one that never
/// answers, so then nothing is done.
pub fn by_default(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if h.is_invalid() {
        LRESULT(0)
    } else {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
}
/// Text of a fixed-size, zero-terminated buffer.
pub fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
/// A file that another program keeps. Nobody promises how long it is, and one that is far too long is as good as none.
pub fn read(path: impl AsRef<Path>) -> Option<String> {
    read_up_to(path.as_ref(), 8 << 20)
}
fn read_up_to(path: &Path, most: u64) -> Option<String> {
    let mut b = vec![];
    std::fs::File::open(path).ok()?.take(most + 1).read_to_end(&mut b).ok()?;
    (b.len() as u64 <= most).then(|| String::from_utf8_lossy(&b).into_owned())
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

/// Somebody only tries this program out (`--try`). It hides nothing of Windows then, so whatever is out of sight belongs to another copy
/// beside it, and is not its to give back.
static TRIAL: AtomicBool = AtomicBool::new(false);
pub fn set_trial(on: bool) {
    TRIAL.store(on, Ordering::SeqCst);
}
pub fn on_trial() -> bool {
    TRIAL.load(Ordering::SeqCst)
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
    (millis() / 1000) as i64
}
/// The same with what has passed of the second.
pub fn millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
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
    Some(utf16(&reg_bytes(root, path, name)?))
}
/// Text the way Windows keeps it, up to the first zero.
pub fn utf16(b: &[u8]) -> String {
    text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
}
/// Which Windows this is.
/// Live host backdrop blur requires Windows 11 (build 22000+).
pub fn win11() -> bool {
    build() >= 22000
}
/// Which Windows this is.
pub fn build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.parse().ok()).unwrap_or(0))
}
/// Whether glass can show the windows behind it. Windows 10 needs a call without documentation for that, see `see_behind`.
pub fn live_glass() -> bool {
    win11() || build() >= 19041 && !BLIND.load(Ordering::Relaxed)
}
/// Set when that call has failed.
static BLIND: AtomicBool = AtomicBool::new(false);
/// Let a new window of Windows 10 show what is behind it. Has to come before anything is drawn there. Says whether it worked.
pub fn see_behind(h: isize) -> bool {
    #[repr(C)]
    struct Accent {
        state: i32,
        flags: u32,
        colour: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        which: u32,
        data: *mut Accent,
        size: usize,
    }
    type Set = unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL;
    // WCA_ACCENT_POLICY and ACCENT_ENABLE_HOSTBACKDROP.
    let mut accent = Accent { state: 5, flags: 0, colour: 0, animation: 0 };
    let mut what = Attribute { which: 19, data: &mut accent, size: size_of::<Accent>() };
    let ok = !win11()
        && live_glass()
        && unsafe {
            let set = GetModuleHandleW(w!("user32.dll")).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute")));
            set.is_some_and(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Set>(f)(hwnd(h), &mut what).as_bool())
        };
    BLIND.store(!ok, Ordering::Relaxed);
    ok
}
pub fn reg_set_text(root: HKEY, path: &str, name: &str, value: &str) -> Result<()> {
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok() }
}
pub fn reg_set_u32(root: HKEY, path: &str, name: &str, value: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as _), 4).ok() }
}
pub fn reg_set_bytes(root: HKEY, path: &str, name: &str, value: &[u8]) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_BINARY.0, Some(value.as_ptr() as _), value.len() as u32).ok() }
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

/// What the region settings of Windows say about something, with the changes the user made to them.
fn region(what: u32) -> String {
    let mut b = [0u16; 80];
    unsafe { GetLocaleInfoEx(PCWSTR::null(), what, Some(&mut b)) };
    text(&b)
}
/// The first of the ten digits Windows writes the numbers of a language with, if that is the one of the region. Arabic has
/// others in Egypt than in Morocco.
pub fn zero_digit(language: &str) -> Option<char> {
    if region(LOCALE_SISO639LANGNAME) != language {
        return None;
    }
    let plain = region(LOCALE_IDIGITSUBSTITUTION) == "1";
    region(LOCALE_SNATIVEDIGITS).chars().next().map(|c| if plain { '0' } else { c })
}

/// The day a week begins with where the user is: 0 = Monday … 6 = Sunday.
pub fn first_day() -> usize {
    region(LOCALE_IFIRSTDAYOFWEEK).parse().unwrap_or(0)
}

/// A date the way Windows writes it on its own taskbar, with the changes the user made to that.
pub fn short_date(d: smooth_core::date::Date) -> String {
    let day = SYSTEMTIME { wYear: d.y as u16, wMonth: d.m as u16, wDay: d.d as u16, ..Default::default() };
    let mut b = [0u16; 128];
    unsafe { GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(&day), PCWSTR::null(), Some(&mut b), PCWSTR::null()) };
    text(&b)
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
    /// Whether points part the thousands of a number there.
    pub points: bool,
    /// The language Windows is in, one of `i18n::locales`.
    pub language: &'static str,
    /// The accent colour of Windows as `0xrrggbb`. Programs with moving wallpapers can keep it in step with the picture.
    pub accent: Option<u32>,
}
/// The language Windows shows itself in, such as `pl-PL`. The region is set on its own there and says nothing about it.
fn ui_language() -> String {
    language_name(unsafe { GetUserDefaultUILanguage() })
}
fn language_name(id: u16) -> String {
    let mut name = [0u16; 85];
    unsafe { LCIDToLocaleName(id as u32, Some(&mut name), 0) };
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
        SystemLook { dark: true, transparency: true, animations: true, h24: true, comma: false, points: false, language: "en", accent: None }
    }
}

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Whether Windows and the apps are dark, and not only one of them.
pub fn all_dark() -> bool {
    ["SystemUsesLightTheme", "AppsUseLightTheme"].iter().all(|v| reg_u32(HKEY_CURRENT_USER, PERSONALIZE, v) == Some(0))
}
/// Make Windows and the apps dark or light, and tell them. That waits for each of them, so it needs a thread.
pub fn set_all_dark(dark: bool) {
    for v in ["SystemUsesLightTheme", "AppsUseLightTheme"] {
        let _ = reg_set_u32(HKEY_CURRENT_USER, PERSONALIZE, v, !dark as u32);
    }
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, 1000, None) };
}

/// The colours of the contrast theme, while one is on.
pub fn contrast() -> Option<Contrast> {
    unsafe {
        let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as _), Default::default()).ok()?;
        // Kept as 0x00bbggrr.
        let c = |i| rgb(GetSysColor(i).swap_bytes() >> 8);
        h.dwFlags.contains(HCF_HIGHCONTRASTON).then(|| Contrast {
            window: c(COLOR_WINDOW),
            text: c(COLOR_WINDOWTEXT),
            highlight: c(COLOR_HIGHLIGHT),
            highlight_text: c(COLOR_HIGHLIGHTTEXT),
            link: c(COLOR_HOTLIGHT),
        })
    }
}
pub fn system_look() -> SystemLook {
    unsafe {
        let mut anim = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
        let region = |name| reg_text(HKEY_CURRENT_USER, r"Control Panel\International", name);
        SystemLook {
            dark: reg_u32(HKEY_CURRENT_USER, PERSONALIZE, "SystemUsesLightTheme") != Some(1),
            transparency: reg_u32(HKEY_CURRENT_USER, PERSONALIZE, "EnableTransparency") != Some(0),
            animations: anim.as_bool(),
            h24: region("sShortTime").is_none_or(|f| f.contains('H')),
            comma: region("sDecimal").is_some_and(|d| d == ","),
            points: region("sThousand").is_some_and(|d| d == "."),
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
/// What a monitor is called.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorName {
    /// Names the device and where it is plugged in. Unlike `Monitor::name` it survives a restart.
    pub path: String,
    /// The one it gives itself. Empty when it does not, as with many built-in ones.
    pub label: String,
}
/// By `Monitor::name`. Those that Windows says nothing about are missing.
pub fn monitor_names() -> HashMap<String, MonitorName> {
    let mut out = HashMap::new();
    unsafe {
        let mut paths = vec![];
        // One may be plugged in between the two calls.
        for _ in 0..3 {
            let (mut np, mut nm) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
                return out;
            }
            paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            let e = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None);
            paths.truncate(if e.is_ok() { np as usize } else { 0 });
            if e != ERROR_INSUFFICIENT_BUFFER {
                break;
            }
        }
        for p in &paths {
            let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            s.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            s.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            (s.header.adapterId, s.header.id) = (p.sourceInfo.adapterId, p.sourceInfo.id);
            let mut t = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            t.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            t.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            (t.header.adapterId, t.header.id) = (p.targetInfo.adapterId, p.targetInfo.id);
            if DisplayConfigGetDeviceInfo(&mut s.header) == 0 && DisplayConfigGetDeviceInfo(&mut t.header) == 0 {
                let path = text(&t.monitorDevicePath);
                if !path.is_empty() {
                    // Of two that show the same picture the first speaks for both.
                    out.entry(text(&s.viewGdiDeviceName)).or_insert(MonitorName { path, label: text(&t.monitorFriendlyDeviceName).trim().to_owned() });
                }
            }
        }
    }
    out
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
        // Asked without a window of ours in front, Windows takes it for something in the background, and its question
        // waits minimized on the taskbar that is out of sight.
        let owner = admin.then(|| GetForegroundWindow()).filter(|w| crate::wins::pid(*w) == GetCurrentProcessId());
        let r = ShellExecuteW(owner, if admin { w!("runas") } else { w!("open") }, &HSTRING::from(target), &HSTRING::from(args), &HSTRING::from(dir), SW_SHOWNORMAL);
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
/// The full path of a program that comes with Windows. By its name alone Windows would look next to our own file first,
/// and that may still be in the folder for downloads.
pub fn system(name: &str) -> String {
    let mut b = [0u16; 260];
    unsafe { GetSystemDirectoryW(Some(&mut b)) };
    format!("{}\\{name}", text(&b))
}
/// Explorer is the one that lies elsewhere.
pub fn explorer() -> String {
    let mut b = [0u16; 260];
    unsafe { GetSystemWindowsDirectoryW(Some(&mut b)) };
    format!("{}\\explorer.exe", text(&b))
}
/// What Win+E opens: Explorer, or the folder of the user where another program has put itself in charge of folders.
pub fn files() -> String {
    let taken = |class: &str| reg_text(HKEY_CLASSES_ROOT, &format!(r"{class}\shell\open\command"), "").is_some_and(|c| !by_explorer(&c));
    let home = std::env::var("USERPROFILE").ok().filter(|p| Path::new(p).is_dir());
    home.filter(|_| taken("Folder") || taken("Directory")).unwrap_or_else(explorer)
}
fn by_explorer(command: &str) -> bool {
    let program = smooth_core::removal::split(command, |p| Path::new(p).is_file()).0.to_lowercase();
    program.is_empty() || program.rsplit(['\\', '/']).next() == Some("explorer.exe")
}
/// Show a file selected in its folder.
pub fn reveal(path: &str) {
    run(&explorer(), &format!("/select,\"{path}\""), false);
}

/// Windows asks before it does this, and says so when it did not work. Blocks, as `recycle` does.
pub fn empty_recycle_bin() {
    for_dialogs();
    unsafe {
        let _ = SHEmptyRecycleBinW(None, None, 0);
    }
}
/// Move files where they can be brought back from. Windows asks whatever it asks in Explorer, above all before they are
/// gone for good, as on many a stick or network drive. `false` if they are still there.
pub fn recycle(files: &[String]) -> bool {
    if files.is_empty() || !files.iter().all(|f| can_go(f)) {
        return false;
    }
    for_dialogs();
    // An empty one ends the list.
    let list: Vec<u16> = files.iter().flat_map(|f| f.encode_utf16().chain([0])).chain([0]).collect();
    let flags = FOF_ALLOWUNDO | FOF_WANTNUKEWARNING;
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(list.as_ptr()), fFlags: flags.0 as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}
/// Not a whole drive, and nothing that would be looked for in the folder we happen to be in.
fn can_go(file: &str) -> bool {
    let p = Path::new(file);
    p.is_absolute() && p.file_name().is_some()
}
/// The dialogs of Windows want a thread of the old kind.
fn for_dialogs() {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

/// Bring a window to the front and give it the keyboard.
pub fn foreground(w: HWND) {
    unsafe {
        // Windows grants the right to do so to whoever sent the last input. While some games run it takes no input from
        // programs; then only the way Alt+Tab goes is open.
        let nothing = [INPUT { r#type: INPUT_MOUSE, ..Default::default() }];
        if SendInput(&nothing, size_of::<INPUT>() as i32) == 1 {
            let _ = SetForegroundWindow(w);
        } else if !SetForegroundWindow(w).as_bool() {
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

/// When this program has to make way for an installer or for a new version from the Store, Windows starts it again afterwards, with these
/// arguments, if it has been there for a minute. After a crash that is up to the guard, and at the start of Windows up to the user.
pub fn come_back(args: &str) {
    let _ = unsafe { RegisterApplicationRestart(&HSTRING::from(args), RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT) };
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
/// When a process has begun, if it is still running.
pub fn started(pid: u32) -> Option<SystemTime> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut from, mut to, mut kernel, mut user) = Default::default();
        let r = GetProcessTimes(p, &mut from, &mut to, &mut kernel, &mut user);
        // Somebody may still hold on to one that has ended.
        let mut code = 0;
        let ended = GetExitCodeProcess(p, &mut code).is_err() || code != STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(p);
        r.ok()?;
        if ended {
            return None;
        }
        let t = (from.dwHighDateTime as u64) << 32 | from.dwLowDateTime as u64;
        UNIX_EPOCH.checked_add(std::time::Duration::from_nanos(t.checked_sub(EPOCH as u64 * 10_000_000)? * 100))
    }
}
/// A process, the one that started it, and so on. Ends before Explorer, which starts most programs and
/// has windows of its own.
pub fn ancestry(pid: u32) -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut all = std::collections::HashMap::new();
    unsafe {
        if let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                if !text(&e.szExeFile).eq_ignore_ascii_case("explorer.exe") {
                    all.insert(e.th32ProcessID, e.th32ParentProcessID);
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
    }
    // Numbers are used again, so this could go in circles: each is taken out.
    let (mut out, mut at) = (vec![], pid);
    while let Some(parent) = all.remove(&at) {
        out.push(at);
        at = parent;
    }
    out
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

/// The picture of the account, if one was ever chosen. Windows keeps it as files of several sizes.
pub fn account_picture() -> Option<String> {
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{}", own_sid()?);
    ["Image192", "Image208", "Image240", "Image448", "Image96"].into_iter().filter_map(|n| reg_text(HKEY_LOCAL_MACHINE, &key, n)).find(|p| Path::new(p).is_file())
}
/// The number of the account, the way the registry writes it.
pub fn own_sid() -> Option<String> {
    use windows::Win32::Security::*;
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        // As long as the longest one there can be.
        let mut b = [0u64; 16];
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut 0);
        let _ = CloseHandle(t);
        r.ok()?;
        let sid = (*(b.as_ptr() as *const TOKEN_USER)).User.Sid;
        let who = (*GetSidIdentifierAuthority(sid)).Value.iter().fold(0, |n, b| n << 8 | *b as u64);
        let parts = (0..*GetSidSubAuthorityCount(sid) as u32).map(|i| *GetSidSubAuthority(sid, i));
        Some(parts.fold(format!("S-1-{who}"), |s, p| format!("{s}-{p}")))
    }
}

pub mod session {
    //! Lock, sleep, hibernate, sign out, restart, shut down.
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Security::*;
    use windows::Win32::System::Power::*;
    use windows::Win32::System::Shutdown::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    const HIBERFILE_REDUCED: u8 = 1;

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
    /// Whether the computer sleeps in Modern Standby. Such a one refuses to be suspended: it sleeps as soon as its screens
    /// are off.
    fn modern_standby() -> bool {
        let mut can = SYSTEM_POWER_CAPABILITIES::default();
        unsafe { GetPwrCapabilities(&mut can) && can.AoAc && !can.SystemS3 }
    }
    pub fn sleep() {
        let _ = allow();
        std::thread::spawn(|| unsafe {
            if !modern_standby() {
                SetSuspendState(false, false, false);
                return;
            }
            // The hand is still on the mouse, and moving it would switch the screens on again.
            std::thread::sleep(std::time::Duration::from_millis(700));
            // Any window that leaves the answer to Windows will do.
            if let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) {
                SendMessageW(h, WM_SYSCOMMAND, Some(WPARAM(SC_MONITORPOWER as usize)), Some(LPARAM(2)));
                let _ = DestroyWindow(h);
            }
        });
    }
    pub fn hibernate() {
        let _ = allow();
        std::thread::spawn(|| unsafe { SetSuspendState(true, false, false) });
    }
    /// Whether Windows can do it, and nobody has taken it out of the power menu of Windows.
    pub fn can_hibernate() -> bool {
        const MENU: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FlyoutMenuSettings";
        let mut c = SYSTEM_POWER_CAPABILITIES::default();
        // The small file is only good for a fast start.
        let able = unsafe { GetPwrCapabilities(&mut c) } && c.SystemS4 && c.HiberFilePresent && c.HiberFileType != HIBERFILE_REDUCED;
        able && super::reg_u32(super::HKEY_LOCAL_MACHINE, MENU, "ShowHibernateOption") != Some(0)
    }
    /// With `recovery`, Windows shows its recovery options before it starts again.
    pub fn restart(recovery: bool) {
        let _ = allow();
        let how = EWX_REBOOT | EWX_RESTARTAPPS;
        unsafe {
            let _ = ExitWindowsEx(if recovery { how | EWX_BOOTOPTIONS } else { how }, SHTDN_REASON_FLAG_PLANNED);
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
    fn no_whole_drive_goes_to_the_recycle_bin() {
        assert!([r"C:\a.txt", r"D:\Old things\", r"\\server\share\a.txt"].iter().all(|f| super::can_go(f)));
        assert!(![r"D:\", "D:", r"\\server\share", r"\\server\share\", "a.txt", r"\a.txt", r"D:\a\..", ""].iter().any(|f| super::can_go(f)));
    }
    #[test]
    fn a_file_that_is_too_long_is_not_read() {
        let p = std::env::temp_dir().join(format!("smooth-read-{}", std::process::id()));
        std::fs::write(&p, "12345").unwrap();
        assert_eq!((super::read_up_to(&p, 5).as_deref(), super::read_up_to(&p, 4)), (Some("12345"), None));
        std::fs::remove_file(&p).unwrap();
        assert_eq!(super::read(&p), None);
    }
    #[test]
    fn the_number_of_the_account_is_the_one_in_the_registry() {
        let sid = super::own_sid().unwrap();
        assert!(!super::reg_keys(super::HKEY_USERS, &sid).is_empty());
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
    fn programs_of_windows_are_where_they_should_be() {
        for f in ["cmd.exe", "taskmgr.exe", "DisplaySwitch.exe", r"WindowsPowerShell\v1.0\powershell.exe"].map(super::system).into_iter().chain([super::explorer()]) {
            assert!(std::path::Path::new(&f).is_absolute() && std::path::Path::new(&f).is_file(), "{f}");
        }
    }
    #[test]
    fn folders_may_belong_to_another_program() {
        for ours in [r"%SystemRoot%\Explorer.exe", r#""C:\Windows\explorer.exe" /root,"%1""#, "explorer.exe", ""] {
            assert!(super::by_explorer(ours), "{ours}");
        }
        for other in [r#""C:\Program Files\Arke\arke.exe" "%1""#, r#"D:\Apps\arke.exe "%1""#] {
            assert!(!super::by_explorer(other), "{other}");
        }
    }
    #[test]
    fn sums() {
        assert_eq!(super::sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
