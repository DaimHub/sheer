//! Files on their way from the internet. The folder shows that one of them grows; what it will be called and how large it
//! gets is known to the browser, which writes that down for itself while it works.
use serde_json::Value;
use std::collections::{HashMap, VecDeque};

/// What is put behind the name of a file that is not all there yet.
const PARTS: [&str; 8] = [".crdownload", ".part", ".partial", ".opdownload", ".fdmdownload", ".download", ".!ut", ".!qb"];

/// The same for a file that a phone hands over to us. We know how far it is, so nobody has to watch it grow.
pub const OURS: &str = ".incoming";

/// The last part of a path.
pub fn base(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}
fn stem(name: &str) -> Option<&str> {
    let cut = |p: &str| name.split_at_checked(name.len().checked_sub(p.len())?).filter(|(_, end)| end.eq_ignore_ascii_case(p)).map(|s| s.0);
    // As long as nobody has decided what it will be called, Chromium gives it a number of its own.
    let numbered = |s: &&str| s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() });
    PARTS.iter().find_map(|p| cut(p)).or_else(|| cut(".tmp").filter(numbered))
}
/// Whether a file of this name is still on its way.
pub fn partial(path: &str) -> bool {
    stem(base(path)).is_some_and(|s| !s.is_empty())
}
/// What it will be called, going by its name for now; empty if that says nothing. Firefox puts eight letters of its own
/// before the ending, `film.aB3dE6gH.mp4.part`. Chromium says `Unconfirmed 515283.crdownload`, in the user's language.
pub fn guess(path: &str) -> String {
    let name = base(path);
    let Some(s) = stem(name) else { return name.into() };
    if name.to_ascii_lowercase().ends_with(".tmp") {
        return String::new();
    }
    if !s.contains('.') && s.rsplit_once(' ').is_some_and(|(_, n)| n.len() > 2 && n.bytes().all(|b| b.is_ascii_digit())) {
        return String::new();
    }
    let own = |w: &str| {
        let any = |f: fn(&u8) -> bool| w.as_bytes().iter().any(f);
        w.len() == 8 && w.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) && any(u8::is_ascii_uppercase) && any(u8::is_ascii_lowercase)
    };
    let mut words: Vec<&str> = s.split('.').collect();
    if let Some(i) = [2, 1].iter().filter_map(|back| words.len().checked_sub(*back)).find(|i| *i > 0 && own(words[*i])) {
        words.remove(i);
    }
    words.join(".")
}

/// What a browser knows of a file it fetches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    /// Where it is for now, and where it will be in the end.
    pub part: String,
    pub path: String,
    /// 0 if the other side has not said.
    pub total: u64,
    pub paused: bool,
    /// When all of it was there, in seconds since 1970; 0 before that.
    pub ended: i64,
}

/// What Firefox keeps in `downloads.json`. It writes that a second or two after something has changed.
pub fn firefox(json: &str) -> Vec<Told> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let one = |d: &Value| {
        let at = |k: &str| d["target"][k].as_str().filter(|p| !p.is_empty()).map(String::from);
        Some(Told { part: at("partFilePath")?, path: at("path")?, total: d["totalBytes"].as_u64().unwrap_or(0), paused: d["canceled"] == true, ended: 0 })
    };
    v["list"].as_array().into_iter().flatten().filter_map(one).collect()
}

/// What a browser made of Chromium keeps about its downloads, as far as it has been read. In its history they only turn
/// up once they are over. Before that they are in a LevelDB it shares with other things, and what matters of that is the
/// log to which every change is added.
#[derive(Clone, Debug, Default)]
pub struct Ledger {
    at: usize,
    list: HashMap<Vec<u8>, Told>,
}
impl Ledger {
    /// How much of the log has been read.
    pub fn at(&self) -> usize {
        self.at
    }
    /// Go on reading: `log` is what it says from there on. Returns the downloads something was said about.
    pub fn read(&mut self, log: &[u8]) -> Vec<Told> {
        let mut out: Vec<(Vec<u8>, Told)> = vec![];
        let (records, read) = records(log, self.at);
        self.at += read;
        for (key, value) in records.iter().flat_map(|r| batch(r)) {
            // The number of whoever keeps something there comes first, as in `21_download,` and an id.
            let Some(i) = key.iter().position(|b| *b == b'_').filter(|i| key[i + 1..].starts_with(b"download,")) else { continue };
            let id = &key[i + 1..];
            match value.and_then(download) {
                Some(t) => {
                    out.retain(|o| o.0 != id);
                    out.push((id.into(), t.clone()));
                    self.list.insert(id.into(), t);
                }
                None => {
                    self.list.remove(id);
                }
            }
        }
        out.into_iter().map(|o| o.1).collect()
    }
    /// Those that are not over.
    pub fn going(&self) -> impl Iterator<Item = &Told> {
        self.list.values().filter(|t| t.ended == 0)
    }
}

const BLOCK: usize = 32768;
const HEAD: usize = 7;
/// The records of a LevelDB log, of which `b` is the rest from `at` on, and how much of that they take up. The last one
/// may be half written; it is left for the next time.
fn records(b: &[u8], at: usize) -> (Vec<Vec<u8>>, usize) {
    let (mut out, mut open, mut i, mut read) = (vec![], None::<Vec<u8>>, 0, 0);
    while i < b.len() {
        let room = BLOCK - (at + i) % BLOCK;
        if room < HEAD {
            i += room;
            continue;
        }
        let Some(h) = b.get(i..i + HEAD) else { break };
        let (sum, n, kind) = (u32::from_le_bytes([h[0], h[1], h[2], h[3]]), u16::from_le_bytes([h[4], h[5]]) as usize, h[6]);
        let Some(data) = b.get(i + HEAD..i + HEAD + n) else { break };
        if crc(&b[i + HEAD - 1..i + HEAD + n]) != sum {
            break;
        }
        i += HEAD + n;
        // All of it, or its first, a middle and its last piece.
        match (kind, open.take()) {
            (1, _) => out.push(data.to_vec()),
            (2, _) => open = Some(data.to_vec()),
            (3, Some(o)) => open = Some([&o, data].concat()),
            (4, Some(o)) => out.push([&o, data].concat()),
            _ => {}
        }
        if open.is_none() {
            read = i;
        }
    }
    (out, read)
}
/// CRC-32C, turned and shifted as LevelDB has it.
fn crc(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for x in b {
        c ^= *x as u32;
        for _ in 0..8 {
            c = c >> 1 ^ if c & 1 == 1 { 0x82F6_3B78 } else { 0 };
        }
    }
    (!c).rotate_right(15).wrapping_add(0xA282_EAD8)
}

/// Reads one thing after the other, until there is nothing left or it makes no sense.
struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    /// Seven bits to a byte, the lowest first.
    fn number(&mut self) -> Option<u64> {
        let mut v = 0;
        for i in 0..10 {
            let b = self.take(1)?[0] as u64;
            v |= (b & 127) << (7 * i);
            if b < 128 {
                return Some(v);
            }
        }
        None
    }
    fn piece(&mut self) -> Option<&'a [u8]> {
        let n = self.number()?;
        self.take(usize::try_from(n).ok()?)
    }
    /// The next field of a protocol buffer: which one, its number, or what it holds.
    fn field(&mut self) -> Option<(u64, u64, &'a [u8])> {
        let t = self.number()?;
        let (v, b): (u64, &[u8]) = match t & 7 {
            0 => (self.number()?, &[]),
            1 => (0, self.take(8)?),
            2 => (0, self.piece()?),
            5 => (0, self.take(4)?),
            _ => return None,
        };
        Some((t >> 3, v, b))
    }
}

/// What one record changes: under which key, and to what; nothing if it is gone.
fn batch(record: &[u8]) -> Vec<(&[u8], Option<&[u8]>)> {
    let mut b = Bytes(record);
    let mut out = vec![];
    // The number of the change and how many there are.
    if b.take(12).is_none() {
        return out;
    }
    let mut one = || {
        let there = b.take(1)?[0] == 1;
        let key = b.piece()?;
        Some((key, if there { Some(b.piece()?) } else { None }))
    };
    while let Some(x) = one() {
        out.push(x);
    }
    out
}

/// An entry of Chromium: `DownloadDBEntry`, in it `DownloadInfo`, in that `InProgressInfo`.
fn download(entry: &[u8]) -> Option<Told> {
    let inside = |b: &'_ [u8], n: u64| -> Option<Vec<u8>> {
        let mut b = Bytes(b);
        std::iter::from_fn(|| b.field()).find(|f| f.0 == n).map(|f| f.2.to_vec())
    };
    let info = inside(&inside(entry, 1)?, 4)?;
    let mut b = Bytes(&info);
    let (mut t, mut state, mut end) = (Told::default(), 0, 0i64);
    while let Some((n, v, piece)) = b.field() {
        match n {
            // Unknown is −1.
            10 => t.total = (v as i64).max(0) as u64,
            13 => t.part = pickled(piece),
            14 => t.path = pickled(piece),
            // Milliseconds since 1601.
            17 => end = (v as i64) / 1000 - 11_644_473_600,
            21 => state = v,
            24 => t.paused = v == 1,
            _ => {}
        }
    }
    // Before anybody has decided where it goes there is nothing to say about it.
    if t.part.is_empty() || state == 2 {
        return None;
    }
    if state == 1 {
        t.ended = end.max(1);
    }
    // Broken off, and it can go on from there.
    t.paused |= state == 3;
    Some(t)
}
/// A path the way Chromium packs it: the size of it all, the number of letters, and those. Two bytes for each on Windows,
/// one everywhere else.
fn pickled(b: &[u8]) -> String {
    let mut b = Bytes(b);
    let Some(n) = b.take(4).and_then(|_| b.take(4)).map(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize) else { return String::new() };
    match (n.checked_mul(2).and_then(|n| b.0.get(..n)), b.0.get(..n)) {
        (Some(wide), _) => String::from_utf16_lossy(&wide.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
        (None, Some(b)) => String::from_utf8_lossy(b).into(),
        _ => String::new(),
    }
}

/// Whether opening the file starts something, which nobody should do by a click on what has just come up in the pill.
pub fn starts_something(name: &str) -> bool {
    // Also what is carried out by another program, and disks, which show up as a drive.
    const PROGRAMS: &str = "exe com scr pif cpl msc msi msp msix msixbundle appx appxbundle appinstaller application appref-ms \
        bat cmd ps1 psm1 vbs vbe js jse wsf wsh ws wsc sct hta chm jar jnlp py pyw ahk xll reg inf diagcab \
        lnk url rdp website library-ms search-ms settingcontent-ms iso img vhd vhdx";
    name.rsplit_once('.').is_some_and(|(_, end)| PROGRAMS.split_whitespace().any(|p| p == end.trim_end().to_lowercase()))
}

/// The site a file came from, by the note Windows keeps with it: the page it was on, or else where it was fetched.
pub fn site(note: &str) -> String {
    let after = |k: &str| note.lines().find_map(|l| l.trim().strip_prefix(k)).and_then(|u| u.split_once("://"));
    let host = |u: &str| {
        let u = u.split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("");
        u.split(':').next().unwrap_or("").trim_start_matches("www.").to_string()
    };
    ["ReferrerUrl=", "HostUrl="].iter().filter_map(|k| after(k)).filter(|u| u.0.starts_with("http")).map(|u| host(u.1)).find(|h| h.contains('.')).unwrap_or_default()
}

/// A file on its way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Load {
    /// Where it is for now, and where it will be; empty as long as nobody has said.
    pub part: String,
    pub path: String,
    /// What it is called in the end; empty if that cannot be told yet.
    pub name: String,
    pub done: u64,
    /// 0 if nobody knows.
    pub total: u64,
    /// Bytes in a second, over the last few of them.
    pub speed: u64,
    /// It gets no further at the moment, because the user or the network wants it so.
    pub paused: bool,
    pub waits: bool,
}
/// How much of them is here, 0–1; `None` if that cannot be told for each of them.
pub fn share(l: &[Load]) -> Option<f32> {
    let all: u64 = l.iter().map(|l| l.total).sum();
    let done: u64 = l.iter().map(|l| l.done.min(l.total)).sum();
    (all > 0 && l.iter().all(|l| l.total > 0)).then_some((done as f64 / all as f64) as f32)
}
/// How many seconds they will take.
pub fn left(l: &[Load]) -> Option<u64> {
    let speed: u64 = l.iter().map(|l| l.speed).sum();
    let left: u64 = l.iter().map(|l| l.total.saturating_sub(l.done)).sum();
    (speed > 0 && share(l).is_some()).then(|| left.div_ceil(speed))
}

/// How far back the speed is measured, and how long nothing has to come before it counts as waiting, in milliseconds.
const BACK: u64 = 8000;
const WAIT: u64 = 5000;
/// What was said to be complete is not said again for this long.
const AGAIN: u64 = 60_000;

struct Track {
    load: Load,
    /// When it had how much.
    marks: VecDeque<(u64, u64)>,
    grown: u64,
    /// It has grown while we watched, or it is new. Others may have been lying around for months.
    alive: bool,
}

/// Follows the files on their way, by where they are for now.
#[derive(Default)]
pub struct Watch {
    list: Vec<Track>,
    /// The first look is over.
    begun: bool,
    over: Vec<(String, u64)>,
}
impl Watch {
    /// This is what there is, `now` in milliseconds: where each of them is, and how large. Returns those that were on
    /// their way before and are no longer there. They may be complete, under the name they have in the end.
    pub fn look(&mut self, now: u64, parts: &[(String, u64)], told: &[Told]) -> Vec<Load> {
        let mut gone = vec![];
        self.list.retain_mut(|t| {
            let there = parts.iter().any(|p| p.0 == t.load.part);
            if !there && t.alive {
                gone.push(std::mem::take(&mut t.load));
            }
            there
        });
        for (part, size) in parts {
            let i = self.list.iter().position(|t| t.load.part == *part).unwrap_or_else(|| {
                let load = Load { part: part.clone(), name: guess(part), done: *size, ..Default::default() };
                self.list.push(Track { load, marks: [(now, *size)].into(), grown: now, alive: self.begun });
                self.list.len() - 1
            });
            let t = &mut self.list[i];
            if *size > t.load.done {
                (t.grown, t.alive) = (now, true);
            }
            t.load.done = *size;
            t.marks.push_back((now, *size));
            while t.marks.len() > 2 && t.marks[1].0 + BACK <= now {
                t.marks.pop_front();
            }
            let (from, to) = (t.marks[0], (now, *size));
            let span = to.0.saturating_sub(from.0);
            // Right after the start a second says little, but it is better than nothing.
            if span >= 900 {
                t.load.speed = to.1.saturating_sub(from.1) * 1000 / span;
            }
            if let Some(x) = told.iter().find(|x| x.part == *part) {
                (t.load.total, t.load.paused) = (x.total, x.paused);
                if !x.path.is_empty() && x.path != t.load.path {
                    (t.load.path, t.load.name) = (x.path.clone(), base(&x.path).into());
                }
            }
            t.load.waits = !t.load.paused && now.saturating_sub(t.grown) >= WAIT;
            if t.load.paused || t.load.waits {
                t.load.speed = 0;
            }
        }
        self.begun = true;
        gone
    }
    /// A file has another name now; `true` if that says that it is complete.
    pub fn renamed(&mut self, from: &str, to: &str) -> bool {
        if !partial(from) {
            return false;
        }
        let at = self.list.iter().position(|t| t.load.part == from);
        if partial(to) {
            if let Some(i) = at {
                let l = &mut self.list[i].load;
                l.part = to.into();
                if l.path.is_empty() {
                    l.name = guess(to);
                }
            }
            return false;
        }
        if let Some(i) = at {
            self.list.remove(i);
        }
        true
    }
    /// This one is complete. The folder and the browser may both say so; `true` the first time.
    pub fn complete(&mut self, path: &str, now: u64) -> bool {
        self.over.retain(|o| o.1 + AGAIN > now);
        let new = !self.over.iter().any(|o| o.0 == path);
        if new {
            self.over.push((path.into(), now));
        }
        new
    }
    /// What is on its way, in the order it began.
    pub fn loads(&self) -> Vec<Load> {
        self.list.iter().filter(|t| t.alive).map(|t| t.load.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_for_now() {
        assert!(partial(r"C:\Users\ada\Downloads\film.mp4.crdownload") && partial("a.part") && !partial("part") && !partial(".part") && !partial("film.mp4"));
        assert!(!partial("~WRL0001.tmp") && !partial("5e0f7c1a-92b4-4d3e-8a61-0c9d2b7f4e1ž.tmp"));
        for (now, then) in [
            (r"C:\x\film.mp4.crdownload", "film.mp4"),
            ("archive.fWuLArlr.zip.part", "archive.zip"),
            ("notes.2026.fWuLArlr.tar.part", "notes.2026.tar"),
            ("LICENSE.fWuLArlr.part", "LICENSE"),
            ("bericht.20261228.pdf.part", "bericht.20261228.pdf"),
            ("Unconfirmed 515283.crdownload", ""),
            ("Non confirmé 515283.crdownload", ""),
            ("Chapter 12.crdownload", "Chapter 12"),
            ("photo 2026.jpg.crdownload", "photo 2026.jpg"),
            ("Film.mkv.!qB", "Film.mkv"),
            ("setup.exe.CRDOWNLOAD", "setup.exe"),
            ("5e0f7c1a-92b4-4d3e-8a61-0c9d2b7f4e15.tmp", ""),
        ] {
            assert_eq!(guess(now), then, "{now}");
        }
    }

    #[test]
    fn programs_are_not_opened_by_a_click() {
        assert!(["setup.exe", "photo.jpg.SCR", "tool.PS1", "game.url", "disk.iso"].iter().all(|n| starts_something(n)));
        assert!(["report.pdf", "exe", "notes.exe.txt", "archive.zip"].iter().all(|n| !starts_something(n)));
    }

    #[test]
    fn where_it_came_from() {
        let say = |page: &str, file: &str| site(&format!("[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl={page}\r\nHostUrl={file}\r\n"));
        assert_eq!(say("https://www.example.org/films?x=1", "https://cdn.example.net/a.zip"), "example.org");
        assert_eq!(say("", "https://ada:secret@files.example.net:8080/a.zip"), "files.example.net");
        assert_eq!(say("about:internet", "about:internet"), "");
        assert_eq!((site(""), site("ZoneId=3"), say("https://localhost/", "blob:https://x.y/")), (String::new(), String::new(), String::new()));
    }

    #[test]
    fn firefox_says_what_it_fetches() {
        let json = r#"{"list":[{"source":{"url":"http://127.0.0.1/a.zip"},"target":{"path":"C:\\d\\a.zip","partFilePath":"C:\\d\\a.fWuLArlr.zip.part"},"totalBytes":60000000,"hasPartialData":true},
            {"source":{"url":"x"},"target":{"path":"C:\\d\\b.zip","partFilePath":null}},{"target":{"path":"C:\\d\\c.iso","partFilePath":"C:\\d\\c.iso.part"},"canceled":true}]}"#;
        let a = Told { part: r"C:\d\a.fWuLArlr.zip.part".into(), path: r"C:\d\a.zip".into(), total: 60_000_000, ..Default::default() };
        let c = Told { part: r"C:\d\c.iso.part".into(), path: r"C:\d\c.iso".into(), paused: true, ..Default::default() };
        assert_eq!(firefox(json), [a, c]);
        assert!(firefox("").is_empty() && firefox("[1]").is_empty() && firefox(r#"{"list":7}"#).is_empty());
    }

    // The same as a browser writes it.
    fn number(mut v: u64) -> Vec<u8> {
        let mut out = vec![];
        while v > 127 {
            out.push(v as u8 | 128);
            v >>= 7;
        }
        out.push(v as u8);
        out
    }
    fn piece(b: &[u8]) -> Vec<u8> {
        [number(b.len() as u64), b.to_vec()].concat()
    }
    fn field(n: u64, b: &[u8]) -> Vec<u8> {
        [number(n << 3 | 2), piece(b)].concat()
    }
    fn count(n: u64, v: i64) -> Vec<u8> {
        [number(n << 3), number(v as u64)].concat()
    }
    fn path(p: &str) -> Vec<u8> {
        let mut b: Vec<u8> = p.encode_utf16().flat_map(u16::to_le_bytes).collect();
        b.resize(b.len().next_multiple_of(4), 0);
        [((b.len() + 4) as u32).to_le_bytes().to_vec(), (p.encode_utf16().count() as u32).to_le_bytes().to_vec(), b].concat()
    }
    fn entry(id: &str, t: &Told, state: i64) -> Vec<u8> {
        let end = if t.ended > 0 { (t.ended + 11_644_473_600) * 1000 } else { -1 };
        let info =
            [field(1, b"http://127.0.0.1/"), count(10, t.total as i64), field(13, &path(&t.part)), field(14, &path(&t.path)), count(17, end), count(21, state), count(24, t.paused as i64)].concat();
        field(1, &[field(1, id.as_bytes()), count(2, 3), field(4, &info)].concat())
    }
    fn change(key: &str, value: Option<&[u8]>) -> Vec<u8> {
        [vec![0; 8], vec![1, 0, 0, 0], vec![value.is_some() as u8], piece(key.as_bytes()), value.map(piece).unwrap_or_default()].concat()
    }
    /// Add a record to a log, in pieces where a block ends.
    fn add(log: &mut Vec<u8>, mut r: &[u8]) {
        let mut first = true;
        loop {
            let room = BLOCK - log.len() % BLOCK;
            if room < HEAD {
                log.resize(log.len() + room, 0);
                continue;
            }
            let n = r.len().min(room - HEAD);
            let last = n == r.len();
            let kind = match (first, last) {
                (true, true) => 1,
                (true, false) => 2,
                (false, false) => 3,
                (false, true) => 4,
            };
            let data = [&[kind], &r[..n]].concat();
            log.extend(crc(&data).to_le_bytes());
            log.extend((n as u16).to_le_bytes());
            log.extend(data);
            (r, first) = (&r[n..], false);
            if last {
                return;
            }
        }
    }

    #[test]
    fn the_sum_is_that_of_leveldb() {
        // The check value of CRC-32C.
        assert_eq!(crc(b"123456789"), 0xE306_9283u32.rotate_right(15).wrapping_add(0xA282_EAD8));
    }

    #[test]
    fn chromium_says_what_it_fetches() {
        let part = Told { part: r"C:\Users\ada\Downloads\Unconfirmed 515283.crdownload".into(), path: r"C:\Users\ada\Downloads\Été à Zürich.mp4".into(), total: 60_000_000, ..Default::default() };
        let mut log = vec![];
        add(&mut log, &change("4_IPH_Something", Some(b"else")));
        // At first nobody knows where it goes.
        add(&mut log, &change("21_download,a", Some(&entry("a", &Told::default(), 0))));
        let mut l = Ledger::default();
        assert_eq!((l.read(&log), l.going().count(), l.at()), (vec![], 0, log.len()));

        add(&mut log, &change("21_download,a", Some(&entry("a", &part, 0))));
        assert_eq!(l.read(&log[l.at()..]), std::slice::from_ref(&part));
        assert_eq!(l.going().collect::<Vec<_>>(), [&part]);
        assert!(l.read(&log[l.at()..]).is_empty(), "nothing new");

        // While it is being written, only half of it is there.
        let whole = log.len();
        let on = Told { paused: true, ..part.clone() };
        add(&mut log, &change("21_download,a", Some(&entry("a", &on, 0))));
        for n in whole..log.len() {
            assert!(l.read(&log[l.at()..n]).is_empty() && l.at() == whole);
        }
        assert_eq!(l.read(&log[l.at()..]), [on]);

        let end = Told { part: part.path.clone(), ended: 1_798_433_584, ..part.clone() };
        add(&mut log, &change("21_download,a", Some(&entry("a", &end, 1))));
        add(&mut log, &change("21_download,b", Some(&entry("b", &Told { total: 0, ..part.clone() }, 3))));
        assert_eq!(l.read(&log[l.at()..]), [end, Told { total: 0, paused: true, ..part.clone() }]);
        assert_eq!(l.going().count(), 1);
        add(&mut log, &change("21_download,b", None));
        assert!(l.read(&log[l.at()..]).is_empty() && l.going().count() == 0);

        // A record may go on in the next block, and one that is broken ends it.
        let mut log = vec![];
        add(&mut log, &change("4_IPH_Something", Some(&vec![7; 2 * BLOCK - 40])));
        add(&mut log, &change("21_download,c", Some(&entry("c", &part, 0))));
        let mut l = Ledger::default();
        assert_eq!((l.read(&log), l.at()), (vec![part.clone()], log.len()));
        let mut l = Ledger::default();
        let (a, b) = log.split_at(BLOCK + 5000);
        assert!(l.read(a).is_empty() && l.at() == 0);
        assert_eq!(l.read(&[a, b].concat()), [part]);
        *log.last_mut().unwrap() ^= 1;
        assert!(Ledger::default().read(&log).is_empty());
    }

    #[test]
    fn whatever_the_log_says() {
        let part = Told { part: r"C:\d\Unconfirmed 1.crdownload".into(), path: r"C:\d\film.mp4".into(), total: 60_000_000, ..Default::default() };
        let whole = change("21_download,a", Some(&entry("a", &part, 0)));
        let mut dice = 0x9E37_79B9_7F4A_7C15u64;
        let mut roll = |n: usize| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            (dice % n.max(1) as u64) as usize
        };
        for _ in 0..20_000 {
            // The record is damaged, but its sum is right, so that somebody looks into it.
            let mut r = whole.clone();
            for _ in 0..1 + roll(4) {
                let at = roll(r.len());
                match roll(3) {
                    0 => r[at] = roll(256) as u8,
                    1 => r.truncate(at.max(1)),
                    _ => r.insert(at, [0, 1, 127, 128, 255][roll(5)]),
                }
            }
            let mut log = vec![];
            add(&mut log, &r);
            let mut l = Ledger::default();
            l.read(&log);
            assert_eq!(l.at(), log.len());
            // And here the log itself.
            let at = roll(log.len());
            log[at] ^= 1 << roll(8);
            Ledger::default().read(&log);
        }
    }

    #[test]
    fn a_file_on_its_way() {
        let (part, path) = (r"C:\d\Unconfirmed 515283.crdownload", r"C:\d\film.mp4");
        let told = [Told { part: part.into(), path: path.into(), total: 100_000_000, ..Default::default() }];
        let at = |n: u64| vec![(part.to_string(), n), (r"C:\d\old.zip.part".to_string(), 500)];
        let mut w = Watch::default();
        w.look(0, &at(0)[1..], &[]);
        assert!(w.loads().is_empty(), "it has been lying there");
        w.look(1000, &at(0), &[]);
        assert_eq!(w.loads(), [Load { part: part.into(), ..Default::default() }]);
        for s in 1..=20 {
            assert!(w.look(1000 + s * 1000, &at(s * 5_000_000), &told).is_empty());
        }
        let l = w.loads();
        assert_eq!((l.len(), l[0].name.as_str(), l[0].done, l[0].speed), (1, "film.mp4", 100_000_000, 5_000_000));
        assert_eq!((share(&l), left(&l)), (Some(1.0), Some(0)));
        // It has another name, and is complete.
        assert!(w.renamed(part, path) && w.complete(path, 21_500));
        assert!(!w.complete(path, 22_000), "the browser says so too");
        assert!(w.look(22_000, &at(0)[1..], &[]).is_empty());
        assert!(w.loads().is_empty());
        assert!(w.complete(path, 90_000), "the same file once more");
        // An old one goes on.
        w.look(23_000, &[(r"C:\d\old.zip.part".into(), 900)], &[]);
        assert_eq!(w.loads()[0].name, "old.zip");
        // Nobody has said what it is called now, or it was deleted.
        assert_eq!(w.look(24_000, &[], &[]).iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["old.zip"]);
        assert!(!w.renamed("a.txt", "b.txt") && w.renamed("quick.pdf.part", "quick.pdf"), "too quick to be seen");
    }

    #[test]
    fn slow_and_still() {
        let mut w = Watch::default();
        w.look(0, &[], &[]);
        let mut told = Told { part: "a.part".into(), path: "a".into(), total: 10_000, ..Default::default() };
        let mut look = |now: u64, size: u64, t: &Told| {
            w.look(now, &[("a.part".into(), size)], std::slice::from_ref(t));
            w.loads().remove(0)
        };
        look(1000, 0, &told);
        assert_eq!(look(2000, 1000, &told).speed, 1000);
        // Only the last seconds count.
        for s in 3..=20 {
            look(s * 1000, 1000 + (s - 2) * 100, &told);
        }
        let l = [look(21_000, 2900, &told)];
        assert_eq!((l[0].speed, l[0].waits, left(&l), share(&l)), (100, false, Some(71), Some(0.29)));
        assert!(!look(24_000, 2900, &told).waits);
        let l = look(26_000, 2900, &told);
        assert_eq!((l.speed, l.waits, left(&[l])), (0, true, None));
        assert!(!look(27_000, 3000, &told).waits, "and on it goes");
        told.paused = true;
        let l = look(28_000, 3100, &told);
        assert_eq!((l.speed, l.paused, l.waits), (0, true, false));
        // Together they are known only if each is.
        let some = |done, total, speed| Load { done, total, speed, ..Default::default() };
        assert_eq!((share(&[some(50, 100, 5), some(0, 300, 5)]), left(&[some(50, 100, 5), some(0, 300, 5)])), (Some(0.125), Some(35)));
        assert_eq!((share(&[some(50, 100, 5), some(9, 0, 5)]), left(&[some(50, 100, 5), some(9, 0, 5)])), (None, None));
        assert_eq!((share(&[]), left(&[])), (None, None));
    }
}
