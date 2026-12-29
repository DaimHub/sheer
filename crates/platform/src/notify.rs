//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::util::Bell;
use crate::Post;
use smooth_core::looks::{Asks, Looks, Soon};
use smooth_core::toast::{face, lines, link, Face};
use std::collections::HashSet;
use std::ffi::CStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{WaitForMultipleObjects, INFINITE};
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
    /// Something may have been written.
    Changed,
    /// The end of it. Without this it goes on, even when nobody can ask for anything any more.
    Stop,
}

/// How long to wait before looking again when there is something to wait for, and when there is not.
const TURN: Duration = Duration::from_millis(1500);
const IDLE: Duration = Duration::from_secs(60);

/// Windows counts tenths of a microsecond since 1601.
const SECOND: i64 = 10_000_000;
const EPOCH: i64 = 11_644_473_600;

/// The list that Windows itself keeps.
fn database() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
type Stamp = (u64, SystemTime);
type Mark = (Stamp, Option<Stamp>, [u8; 48]);
/// Changes whenever a notification comes or goes, and costs next to nothing to ask for. The time in the
/// folder lags behind, only an open file tells the real one.
fn stamp() -> Option<Mark> {
    mark(&database()?)
}
fn mark(db: &Path) -> Option<Mark> {
    let of = |p: PathBuf| {
        let m = File::open(p).ok()?.metadata().ok()?;
        Some((m.len(), m.modified().ok()?))
    };
    // Even that may lag behind, as may the size once the second file is written from its beginning again. A third one
    // begins with a number that counts everything that is ever written.
    let mut count = [0; 48];
    let _ = File::open(db.with_extension("db-shm")).and_then(|mut f| f.read_exact(&mut count));
    // New entries go to a second file first, which is not always there.
    Some((of(db.into())?, of(db.with_extension("db-wal")), count))
}

/// Read them from the list that Windows itself keeps. Asking for it makes Windows write that list anew, many megabytes
/// when it is long, and the official way to the words of a notification brings some builds of Windows 11 down, along with
/// whoever asked, as soon as there are three of them. It also leaves out the pictures. `None` when the list cannot be
/// read or looks different than expected. `known` are those from the last time.
fn read(known: &[Note]) -> Option<Vec<Note>> {
    notes(&Db::open(&database()?)?, crate::util::now(), crate::privacy::boot() as i64, known)
}
fn notes(db: &Db, now: i64, booted: i64, known: &[Note]) -> Option<Vec<Note>> {
    // One that has run out stays there for a while. Some are only good until Windows starts anew.
    const ALL: &CStr = c"SELECT n.Id, n.Payload, h.PrimaryId, n.ArrivalTime, CASE WHEN n.ExpiresOnReboot IN (1, 'TRUE') THEN n.BootId END FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'toast' AND (coalesce(n.ExpiryTime, 0) = 0 OR n.ExpiryTime > ?1)";
    let mut out = vec![];
    for row in db.rows(ALL, (now + EPOCH) * SECOND)? {
        let [id, xml, sender, at, boot] = <[String; 5]>::try_from(row).ok()?;
        // The clock may have been set a little since then.
        if boot.parse::<i64>().is_ok_and(|b| b != 0 && b.saturating_add(300 * SECOND) < booted) {
            continue;
        }
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: id.parse().ok()?,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / SECOND - EPOCH,
            face: face(&xml),
            link: link(&xml),
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / SECOND - EPOCH,
        face: None,
        link: None,
    })
}

/// Removing or clearing a notification through the listener does not always take: Windows keeps handing
/// the same ones back, so they would reappear. We remember the ids the user got rid of and leave them out
/// until Windows drops them for good. `present` are the ids it lists now.
fn still_gone(gone: &mut HashSet<u32>, present: &[u32]) {
    // Once Windows forgets one, so do we, so a later notification may reuse its id.
    gone.retain(|id| present.contains(id));
}

/// Rings when Windows shows something of its own, as its banners are.
static BANNER: LazyLock<Option<Bell>> = LazyLock::new(Bell::new);
/// One of the windows Windows draws itself has come up. It may be the banner of a notification.
pub(crate) fn banner() {
    if let Some(b) = &*BANNER {
        b.ring();
    }
}
/// Here Windows writes down for every program when it last had something to say.
const SENDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";

/// A key of the registry that rings when anything below it is written.
struct Key(HKEY, Bell);
impl Key {
    fn open(place: &str) -> Option<Key> {
        let mut k = HKEY::default();
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(place), None, KEY_NOTIFY, &mut k) }.ok().ok()?;
        let Some(b) = Bell::new() else {
            let _ = unsafe { RegCloseKey(k) };
            return None;
        };
        let k = Key(k, b);
        k.arm().then_some(k)
    }
    /// It rings once.
    fn arm(&self) -> bool {
        unsafe { RegNotifyChangeKeyValue(self.0, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(self.1.handle()), true) }.is_ok()
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Windows tells when something is written to the folder of the list, so nobody has to go and see. But it does so only
/// once the file has reached the disk, which takes it seconds. What it writes in the registry, and its own banner, tell the
/// same at once. If the folder tells nothing, this is a clock.
fn watch(tx: Sender<Cmd>) {
    crate::util::thread("notifications-watch", move || unsafe {
        let what = FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_FILE_NAME;
        let mut folder = database().and_then(|p| FindFirstChangeNotificationW(&HSTRING::from(p.parent()?.as_os_str()), false, what).ok());
        let mut senders = Key::open(SENDERS);
        loop {
            let of = [folder, senders.as_ref().map(|k| k.1.handle()), BANNER.as_ref().map(Bell::handle)];
            let all: Vec<(usize, HANDLE)> = of.into_iter().enumerate().filter_map(|(i, h)| Some((i, h?))).collect();
            let told = if all.is_empty() {
                std::thread::sleep(TURN);
                None
            } else {
                let r = WaitForMultipleObjects(&all.iter().map(|h| h.1).collect::<Vec<_>>(), false, if folder.is_some() { INFINITE } else { TURN.as_millis() as u32 });
                all.get(r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize).map(|h| h.0)
            };
            match told {
                Some(0) => {
                    if let Some(h) = folder.take_if(|h| FindNextChangeNotification(*h).is_err()) {
                        let _ = FindCloseChangeNotification(h);
                    }
                }
                Some(1) => drop(senders.take_if(|k| !k.arm())),
                _ => {}
            }
            if tx.send(Cmd::Changed).is_err() {
                break;
            }
            // One notification is dozens of writes within a second.
            std::thread::sleep(Duration::from_millis(150));
        }
        if let Some(h) = folder {
            let _ = FindCloseChangeNotification(h);
        }
    });
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let _ = tx.send(Cmd::Look);
    watch(tx.clone());
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        let mut denied = !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join()));
        if denied {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // Since when it cannot be read, and when to ask Windows instead.
        let (mut late, mut asks): (Option<Instant>, _) = (None, Asks::default());
        let mut seen: Option<HashSet<u32>> = None;
        // The ones the user removed or cleared, kept out until Windows stops listing them.
        let mut gone: HashSet<u32> = HashSet::new();
        let (mut looks, mut soon, mut before) = (Looks::default(), Soon::default(), Instant::now());
        loop {
            // The change event only works for packaged apps, so see whether something was written. Now and then look
            // anyway: some run out.
            let turn = if looks.quiet() { IDLE.saturating_sub(before.elapsed()) } else { TURN };
            match rx.recv_timeout(soon.wait(Instant::now()).map_or(turn, |s| s.min(turn))) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                    gone.insert(id);
                    looks.again();
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                    gone.extend(last.iter().map(|n| n.id));
                    looks.again();
                }
                Ok(Cmd::Look) => looks.again(),
                // It may be written a moment after that.
                Ok(Cmd::Changed) => soon.told(Instant::now()),
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Cmd::Stop) | Err(_) => break,
            }
            soon.looked(Instant::now());
            if before.elapsed() >= IDLE {
                looks.again();
            }
            // Before the look: what is written during it counts for the next one.
            if !looks.due(stamp()) {
                continue;
            }
            before = Instant::now();
            let access = l.GetAccessStatus();
            if !allowed(access.clone()) {
                // It can be taken back at any time. No answer is not a no.
                if access.is_ok() && !std::mem::replace(&mut denied, true) {
                    post(Event::Denied);
                }
                looks.again();
                continue;
            }
            let (ids, mut now): (Vec<u32>, Vec<Note>) = match read(&last) {
                Some(v) => {
                    late = None;
                    (v.iter().map(|n| n.id).collect(), v)
                }
                // Windows may be busy with it.
                None if late.get_or_insert_with(Instant::now).elapsed() < 5 * TURN => {
                    looks.again();
                    continue;
                }
                None => {
                    let mark = stamp();
                    if asks.due(mark, Instant::now()) {
                        let list = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join());
                        asks.asked(Instant::now(), list.is_ok());
                        // To see how it was left.
                        looks.again();
                        let Ok(list) = list else { continue };
                        ((&list).into_iter().filter_map(|n| n.Id().ok()).collect(), list.into_iter().filter_map(|n| ask(&n).ok()).collect())
                    } else if seen.is_some() {
                        if !asks.knows(&mark) {
                            looks.again();
                        }
                        // Still the same, except for what the user got rid of.
                        (last.iter().map(|n| n.id).chain(gone.iter().copied()).collect(), last.clone())
                    } else {
                        looks.again();
                        continue;
                    }
                }
            };
            still_gone(&mut gone, &ids);
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            // Leave out the ones the user got rid of, so a closed panel stays cleared.
            now.retain(|n| !gone.contains(&n.id));
            now.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            seen = Some(ids);
            // Even if there is nothing, now that it may be read.
            if std::mem::take(&mut denied) || now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_current_toasts_are_read() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        assert!(notes(&db, 0, 0, &[]).is_none(), "a list that looks different is not an empty one");
        for sql in [
            c"CREATE TEMP TABLE NotificationHandler (RecordId, PrimaryId)",
            c"CREATE TEMP TABLE Notification (Id, HandlerId, Type, Payload, ExpiryTime, ArrivalTime, ExpiresOnReboot, BootId)",
            c"INSERT INTO NotificationHandler VALUES (1, 'Some.App')",
            c"INSERT INTO Notification SELECT column1, 1, column2, '<toast><visual><binding><text>Hi</text><text>there</text></binding></visual></toast>', (column3 + 11644473600) * 10000000, (900 + 11644473600) * 10000000, column4, column5 * 10000000
              FROM (VALUES (1, 'toast', 1001, 0, 100), (2, 'toast', 1000, 0, 500), (3, 'toast', -11644473600, 1, 500), (4, 'toast', NULL, 'TRUE', 0), (5, 'badge', 1001, 0, 500),
                            (6, 'toast', NULL, 1, 100), (7, 'toast', NULL, 'TRUE', 100), (8, 'toast', NULL, 1, 450))",
        ] {
            db.rows(sql, 0).unwrap();
        }
        let known = Note { id: 9, app: "Some app".into(), aumid: "Some.App".into(), title: String::new(), body: String::new(), at: 0, face: None, link: None };
        let all = notes(&db, 1000, 500 * SECOND, std::slice::from_ref(&known)).unwrap();
        assert_eq!(all.iter().map(|n| n.id).collect::<Vec<_>>(), [1, 3, 4, 8], "2 has run out, 5 is no toast, 6 and 7 are from before the restart");
        assert_eq!(all[0], Note { id: 1, title: "Hi".into(), body: "there".into(), at: 900, ..known });
    }

    #[test]
    fn whatever_is_written_changes_the_mark() {
        let home = std::env::temp_dir().join(format!("sheer-notes-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let db = home.join("list.db");
        assert!(mark(&db).is_none());
        std::fs::write(&db, "list").unwrap();
        let alone = mark(&db).unwrap();
        assert_eq!(mark(&db), Some(alone));
        std::fs::write(home.join("list.db-wal"), "new").unwrap();
        let mut last = mark(&db).unwrap();
        assert_ne!(last, alone);
        // The second file is as long and as old as before, as far as Windows says.
        for n in 1..5u8 {
            std::fs::write(home.join("list.db-shm"), [n; 136]).unwrap();
            let now = mark(&db).unwrap();
            assert!(now != last && (now.0, now.1) == (last.0, last.1));
            last = now;
        }
        std::fs::remove_dir_all(&home).unwrap();
    }
    #[test]
    fn a_sender_that_says_something_rings() {
        const TEST: &str = r"Software\SheerTestSenders";
        let at = format!(r"{TEST}\Some.App");
        crate::util::reg_set_u32(HKEY_CURRENT_USER, &at, "LastNotificationAddedTime", 1).unwrap();
        let k = Key::open(TEST).unwrap();
        assert!(!k.1.wait(0));
        for n in 2..5 {
            crate::util::reg_set_u32(HKEY_CURRENT_USER, &at, "LastNotificationAddedTime", n).unwrap();
            assert!(k.1.wait(2000), "what is written below it counts");
            assert!(k.arm() && !k.1.wait(0));
        }
        drop(k);
        crate::util::reg_delete_tree(HKEY_CURRENT_USER, TEST);
        assert!(Key::open(TEST).is_none());
    }

    #[test]
    fn cleared_notifications_stay_gone_until_windows_drops_them() {
        // The user cleared while 1, 2 and 3 were listed.
        let mut gone = HashSet::from([1, 2, 3]);
        // Windows keeps handing the same ones back: still left out, so the reopened panel is empty.
        still_gone(&mut gone, &[3, 2, 1]);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        // Windows finally drops 2: forgotten, the other two stay out.
        still_gone(&mut gone, &[1, 3]);
        assert_eq!(gone, HashSet::from([1, 3]));
        // A genuinely new notification is not held back.
        still_gone(&mut gone, &[1, 3, 4]);
        assert!(!gone.contains(&4));
        // Once they all leave, nothing is remembered and an id may be reused.
        still_gone(&mut gone, &[]);
        assert!(gone.is_empty());
    }

    #[test]
    fn one_removed_notification_does_not_come_back() {
        // The user dismissed 7 while 7 and 8 were listed.
        let mut gone = HashSet::from([7]);
        still_gone(&mut gone, &[7, 8]);
        assert!(gone.contains(&7), "held back while Windows still lists it");
        still_gone(&mut gone, &[8]);
        assert!(gone.is_empty(), "forgotten once Windows drops it");
    }
}
