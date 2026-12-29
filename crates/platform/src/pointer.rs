//! Our own mouse pointers, or those Windows brings along, in the place of those somebody has chosen in Windows, and giving
//! these back.
//!
//! Windows reads its pointers from files, and which ones is written in the settings of the user. What stands there goes
//! into a note before ours take its place. As long as that note exists it is up to us to give them back: on exit, by the
//! guard process, or on the next start.
use crate::util::{self, data_dir};
use smooth_core::pointer::{file, file_name, Ink, Kind};
use smooth_core::store;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Mutex, PoisonError};
use windows::core::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const PLACE: &str = r"Control Panel\Cursors";
const NOTE: &str = "pointers.json";
const FOLDER: &str = "pointers";

/// What kind of text stood somewhere, and the text. Nothing stands for the pointer that is built into Windows.
type Entry = Option<(u32, String)>;

fn read(place: &str, name: &str) -> Entry {
    let (place, name) = (HSTRING::from(place), HSTRING::from(name));
    let (mut kind, mut n) = (REG_VALUE_TYPE(0), 0u32);
    // As it is written, with `%SystemRoot%` in it.
    let flags = RRF_RT_ANY | RRF_NOEXPAND;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &place, &name, flags, Some(&mut kind), None, Some(&mut n)).ok().ok()?;
        let mut b = vec![0u16; (n as usize).div_ceil(2) + 1];
        n = b.len() as u32 * 2;
        RegGetValueW(HKEY_CURRENT_USER, &place, &name, flags, Some(&mut kind), Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        Some((kind.0, util::text(&b)))
    }
}
fn write(place: &str, name: &str, what: &Entry) {
    let Some((kind, text)) = what else { return util::reg_delete(HKEY_CURRENT_USER, place, name) };
    let b: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(place), &HSTRING::from(name), *kind, Some(b.as_ptr() as _), b.len() as u32 * 2) };
}
fn ours(home: &Path, e: &Entry) -> bool {
    e.as_ref().is_some_and(|e| Path::new(&e.1.to_lowercase()).starts_with(home.join(FOLDER).to_string_lossy().to_lowercase()))
}

/// The ones that Windows brings along, as it writes them down itself.
fn plain(k: Kind) -> Entry {
    let there = |f: &&str| std::env::var_os("SystemRoot").is_some_and(|r| Path::new(&r).join("cursors").join(f).exists());
    Some((REG_EXPAND_SZ.0, k.plain().filter(there).map_or(String::new(), |f| format!(r"%SystemRoot%\cursors\{f}"))))
}
/// Did we put this one there? Those of Windows only count where the note says that they are there because of us.
fn put_there(home: &Path, note: &BTreeMap<String, Entry>, k: Kind, e: &Entry) -> bool {
    ours(home, e) || note.contains_key(PLAIN) && *e == plain(k)
}
/// Stands in the note as long as those of Windows are worn.
const PLAIN: &str = "plain";

/// Without files it is those of Windows.
fn put(place: &str, home: &Path, files: Option<&[(Kind, Vec<u8>)]>) -> std::io::Result<()> {
    let at = |k: Kind| home.join(FOLDER).join(file_name(k));
    for (k, b) in files.unwrap_or_default() {
        // Most of the time they are the same as yesterday.
        if !std::fs::read(at(*k)).is_ok_and(|was| was == *b) {
            store::write_atomic(&at(*k), b)?;
        }
    }
    let mut note: BTreeMap<String, Entry> = store::load(&home.join(NOTE));
    for k in Kind::ALL {
        let now = read(place, k.name());
        // Where one of ours is left from before, the note knows better.
        if !put_there(home, &note, k, &now) {
            note.insert(k.name().into(), now);
        }
    }
    // Both are known while one takes the place of the other.
    let was = note.clone();
    if files.is_none() {
        note.insert(PLAIN.into(), None);
    }
    store::save(&home.join(NOTE), &note)?;
    for k in Kind::ALL {
        write(place, k.name(), &if files.is_some() { Some((REG_SZ.0, at(k).to_string_lossy().into_owned())) } else { plain(k) });
    }
    if files.is_some() && was.contains_key(PLAIN) {
        note.remove(PLAIN);
        store::save(&home.join(NOTE), &note)?;
    }
    Ok(())
}
/// Whether there was anything to give back.
fn back(place: &str, home: &Path) -> bool {
    // Without the note, such as when the whole folder was deleted, it is known that they are ours, but not what was there before.
    if !home.join(NOTE).exists() && !Kind::ALL.iter().any(|k| ours(home, &read(place, k.name()))) {
        return false;
    }
    let note: BTreeMap<String, Entry> = store::load(&home.join(NOTE));
    for k in Kind::ALL {
        // Others may have been chosen in the settings of Windows in the meantime. Those stay.
        if put_there(home, &note, k, &read(place, k.name())) {
            write(place, k.name(), note.get(k.name()).unwrap_or(&None));
        }
    }
    let _ = std::fs::remove_file(home.join(NOTE));
    true
}
/// Windows looks at its settings again.
fn reload() {
    let _ = unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, Default::default()) };
}

/// Counts what was asked for. Only the last of it matters.
static ASKED: AtomicU32 = AtomicU32::new(0);
static ONE: Mutex<()> = Mutex::new(());

/// What is to be there instead of what somebody has chosen in Windows.
#[derive(Clone, Debug, PartialEq)]
pub enum Set {
    /// Those that Windows brings along.
    Plain,
    /// Ours, in these sizes.
    Ours(Ink, Vec<u32>),
}

/// Put these in the place of those that were chosen in Windows, or give those back. A thread does it, as it takes a moment
/// to make them.
pub fn wear(what: Option<Set>) {
    let turn = ASKED.fetch_add(1, SeqCst) + 1;
    util::thread("pointers", move || {
        let files: Option<Option<Vec<_>>> = what.map(|s| match s {
            Set::Plain => None,
            Set::Ours(ink, sizes) => Some(Kind::ALL.iter().map(|k| (*k, file(*k, &sizes, &ink))).collect()),
        });
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        match files {
            _ if ASKED.load(SeqCst) != turn => {}
            Some(f) if put(PLACE, &data_dir(), f.as_deref()).is_ok() => reload(),
            // Better all of those there were than some of each.
            _ => restore(),
        }
    });
}
/// Those there were again, at once and whatever is still being made.
pub fn give_back() {
    ASKED.fetch_add(1, SeqCst);
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    restore();
}
/// The same from any process, as long as the one that wears them has ended.
pub fn restore() {
    if back(PLACE, &data_dir()) {
        reload();
    }
}
pub fn worn() -> bool {
    data_dir().join(NOTE).exists()
}
/// The size chosen in the settings of Windows, for a screen on which nothing is enlarged.
pub fn base() -> u32 {
    util::reg_u32(HKEY_CURRENT_USER, PLACE, "CursorBaseSize").filter(|b| (32..=256).contains(b)).unwrap_or(32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::color::{hue, COAL};
    use smooth_core::pointer::{draw, hot};
    use windows::Win32::Graphics::Gdi::{DeleteObject, GetObjectW, BITMAP};

    fn made(sizes: &[u32]) -> Vec<(Kind, Vec<u8>)> {
        Kind::ALL.iter().map(|k| (*k, file(*k, sizes, &Ink::dark(COAL, hue::SKY)))).collect()
    }

    #[test]
    fn gives_back_what_was_there() {
        const TEST: &str = r"Software\SheerTestPointers";
        let home = std::env::temp_dir().join(format!("sheer-pointers-{}", std::process::id()));
        let old = |name: &str| read(TEST, name);
        let arrow = Some((REG_EXPAND_SZ.0, r"%SystemRoot%\cursors\aero_arrow.cur".to_string()));
        write(TEST, "Arrow", &arrow);
        write(TEST, "Hand", &Some((REG_SZ.0, String::new())));
        let files = made(&[32]);
        assert!(!back(TEST, &home), "nothing to give back yet");

        put(TEST, &home, Some(&files)).unwrap();
        assert!(Kind::ALL.iter().all(|k| ours(&home, &old(k.name()))));
        // Once more, as after a crash: the note must not take ours for what was there.
        put(TEST, &home, Some(&files)).unwrap();
        // Somebody chooses another one in the settings of Windows.
        let other = Some((REG_SZ.0, r"C:\mine\cross.cur".to_string()));
        write(TEST, "Crosshair", &other);
        assert!(back(TEST, &home) && !back(TEST, &home));
        assert_eq!((old("Arrow"), old("Hand"), old("Crosshair"), old("Wait")), (arrow, Some((REG_SZ.0, String::new())), other.clone(), None));

        // From one kind to the other and back, and once more each: what was there first is what comes back.
        let was: Vec<_> = Kind::ALL.iter().map(|k| old(k.name())).collect();
        for own in [false, false, true, true, false, true, false] {
            put(TEST, &home, own.then_some(&files)).unwrap();
            assert!(Kind::ALL.iter().all(|k| if own { ours(&home, &old(k.name())) } else { old(k.name()) == plain(*k) }));
        }
        assert!(back(TEST, &home) && !back(TEST, &home));
        assert_eq!(Kind::ALL.iter().map(|k| old(k.name())).collect::<Vec<_>>(), was);
        // Those of Windows are not taken away from whoever has chosen them there.
        put(TEST, &home, Some(&files)).unwrap();
        write(TEST, "Hand", &plain(Kind::Hand));
        assert!(back(TEST, &home) && old("Hand") == plain(Kind::Hand));
        write(TEST, "Hand", &Some((REG_SZ.0, String::new())));

        // Somebody deletes the folder while they are worn. Then it is those that are built into Windows.
        put(TEST, &home, Some(&files)).unwrap();
        write(TEST, "Crosshair", &other);
        std::fs::remove_file(home.join(NOTE)).unwrap();
        assert!(back(TEST, &home) && !back(TEST, &home));
        assert_eq!((old("Arrow"), old("Hand"), old("Crosshair")), (None, None, other));

        util::reg_delete_tree(HKEY_CURRENT_USER, TEST);
        for (k, _) in files {
            std::fs::remove_file(home.join(FOLDER).join(file_name(k))).unwrap();
        }
        std::fs::remove_dir(home.join(FOLDER)).unwrap();
        std::fs::remove_dir(&home).unwrap();
    }
    #[test]
    fn windows_can_read_them() {
        let p = std::env::temp_dir().join(format!("sheer-pointer-{}.cur", std::process::id()));
        for (k, b) in made(&[32, 48]) {
            std::fs::write(&p, b).unwrap();
            for size in [32, 48] {
                unsafe {
                    let h = LoadImageW(None, &HSTRING::from(p.as_path()), IMAGE_CURSOR, size, size, LR_LOADFROMFILE).unwrap();
                    let mut i = ICONINFO::default();
                    GetIconInfo(HICON(h.0), &mut i).unwrap();
                    let mut b = BITMAP::default();
                    GetObjectW(i.hbmColor.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
                    assert_eq!((b.bmWidth, b.bmHeight, i.fIcon.as_bool()), (size, size, false), "{k:?}");
                    assert_eq!((i.xHotspot, i.yHotspot), hot(k, size as u32), "{k:?}");
                    let _ = DeleteObject(i.hbmColor.into());
                    let _ = DeleteObject(i.hbmMask.into());
                    let px = crate::image::from_hicon(HICON(h.0)).unwrap();
                    // Not one point of it is lost on the way.
                    let want = draw(k, size as u32, &Ink::dark(COAL, hue::SKY), 0.0);
                    let far = px.bgra.iter().zip(&want).skip(3).step_by(4).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                    assert!((px.w, px.h) == (size as u32, size as u32) && far < 3, "{k:?} at {size}: {far}");
                    DestroyCursor(HCURSOR(h.0)).unwrap();
                }
            }
        }
        std::fs::remove_file(&p).unwrap();
    }
}
