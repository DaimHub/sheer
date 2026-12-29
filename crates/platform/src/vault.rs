//! The vault of Windows, where passwords are kept: "Credential Manager" among its settings. What is in there belongs to
//! this user, stays on this computer and is encrypted by Windows.
use windows::core::*;
use windows::Win32::Security::Credentials::*;

/// A password. Its memory is wiped as soon as nobody needs it any more.
pub struct Secret(String);
impl Secret {
    pub fn new(s: String) -> Secret {
        Secret(s)
    }
    pub fn get(&self) -> &str {
        &self.0
    }
    /// Add to it. If there is no room for that, it moves, and what it leaves behind is wiped, too.
    pub fn push(&mut self, s: &str) {
        if self.0.capacity() - self.0.len() < s.len() {
            let mut more = String::with_capacity((self.0.len() + s.len()) * 2);
            more.push_str(&self.0);
            *self = Secret(more);
        }
        self.0.push_str(s);
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        // SAFETY: zeros are valid UTF-8.
        wipe(unsafe { self.0.as_bytes_mut() });
    }
}
fn wipe(b: &mut [u8]) {
    for b in b {
        // SAFETY: it is a reference. Written this way it is not left out for being of no use.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
}

fn target(what: &str) -> HSTRING {
    format!("{}/{what}", smooth_core::APP).into()
}
/// Keep a password for `what`. The name of the user is only there to be read in the vault.
pub fn keep(what: &str, user: &str, key: &Secret) -> Result<()> {
    let (name, user) = (target(what), HSTRING::from(user));
    // As Windows writes it there when somebody types one in.
    let mut b: Vec<u8> = key.get().encode_utf16().flat_map(u16::to_le_bytes).collect();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_ptr() as _),
        UserName: PWSTR(user.as_ptr() as _),
        CredentialBlobSize: b.len() as u32,
        CredentialBlob: b.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    let r = unsafe { CredWriteW(&c, 0) };
    wipe(&mut b);
    r
}
/// What this program has kept here under another name. It stays there, too.
pub fn adopt(was: &str) {
    let (mut n, mut all) = (0, std::ptr::null_mut());
    unsafe {
        if CredEnumerateW(&HSTRING::from(format!("{was}/*")), None, &mut n, &mut all).is_err() {
            return;
        }
        // SAFETY: the vault says how many there are, and how many bytes each has.
        for c in std::slice::from_raw_parts(all, n as usize).iter().map(|c| &**c) {
            let name = c.TargetName.to_string().unwrap_or_default();
            if let (Some(what), CRED_TYPE_GENERIC) = (name.strip_prefix(was).and_then(|n| n.strip_prefix('/')), c.Type) {
                let ours = target(what);
                let _ = CredWriteW(&CREDENTIALW { TargetName: PWSTR(ours.as_ptr() as _), ..*c }, 0);
            }
            if !c.CredentialBlob.is_null() {
                wipe(std::slice::from_raw_parts_mut(c.CredentialBlob, c.CredentialBlobSize as usize));
            }
        }
        CredFree(all as _);
    }
}
pub fn find(what: &str) -> Option<Secret> {
    let mut p = std::ptr::null_mut();
    unsafe {
        CredReadW(&target(what), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        // SAFETY: the vault says how many bytes there are.
        let b = if c.CredentialBlob.is_null() { &mut [] } else { std::slice::from_raw_parts_mut(c.CredentialBlob, c.CredentialBlobSize as usize) };
        let key = char::decode_utf16(b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c))).map(|c| c.unwrap_or('\u{fffd}')).collect();
        wipe(b);
        CredFree(p as _);
        Some(Secret(key))
    }
}
pub fn forget(what: &str) {
    let _ = unsafe { CredDeleteW(&target(what), CRED_TYPE_GENERIC, None) };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_password_is_kept_and_forgotten() {
        let what = format!("test/{}", std::process::id());
        assert!(find(&what).is_none());
        for key in ["clé \"à\" part 🔑", ""] {
            keep(&what, "ada", &Secret::new(key.into())).unwrap();
            assert_eq!(find(&what).unwrap().get(), key);
        }
        forget(&what);
        assert!(find(&what).is_none());
    }
    #[test]
    fn passwords_come_along_to_another_name() {
        // A name of its own for this test, kept the way `keep` does it.
        let (was, what) = (format!("Before{}", std::process::id()), format!("test/along/{}", std::process::id()));
        let (name, mut key) = (HSTRING::from(format!("{was}/{what}")), "clé".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>());
        let c = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_ptr() as _),
            CredentialBlobSize: key.len() as u32,
            CredentialBlob: key.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        unsafe { CredWriteW(&c, 0) }.unwrap();
        adopt(&was);
        assert_eq!(find(&what).unwrap().get(), "clé");
        forget(&what);
        let still = unsafe { CredDeleteW(&name, CRED_TYPE_GENERIC, None) };
        assert!(still.is_ok(), "the other one keeps its own");
    }
}
