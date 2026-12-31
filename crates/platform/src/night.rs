//! The night light of Windows, by way of the record it keeps in the registry. Windows notices a new one at once.
use crate::util::{now, reg_bytes, reg_set_bytes};
use crate::Post;
use smooth_core::night;
use windows::core::HSTRING;
use windows::Win32::System::Registry::{RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET};

const PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";

fn record() -> Option<Vec<u8>> {
    reg_bytes(HKEY_CURRENT_USER, PATH, "Data")
}
/// `None` when night light was never used, or is written down in a way we do not know.
pub fn get() -> Option<bool> {
    night::on(&record()?)
}
pub fn switch(on: bool) {
    // A schedule may have been first.
    if let Some(d) = record().filter(|d| night::on(d) == Some(!on)).and_then(|d| night::switched(&d, on, now() as u64)) {
        let _ = reg_set_bytes(HKEY_CURRENT_USER, PATH, "Data", &d);
    }
}
/// Tell when it goes on or off, which it also does by itself in the evening and in the morning. False if there is no record of it
/// yet, and nothing to listen to.
pub fn watch(changed: Post<()>) -> bool {
    let mut k = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(PATH), None, KEY_NOTIFY, &mut k) }.is_err() {
        return false;
    }
    let k = k.0 as isize;
    crate::util::thread("night light", move || {
        while unsafe { RegNotifyChangeKeyValue(HKEY(k as _), false, REG_NOTIFY_CHANGE_LAST_SET, None, false) }.is_ok() {
            changed(());
        }
    });
    true
}
