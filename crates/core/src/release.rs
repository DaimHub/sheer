//! New versions: what GitHub says about the newest one, and what is remembered from one run to the next.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::sync::OnceLock;

/// The repository on GitHub that has the source and the releases of this program. The releases of the original would put the
/// original in its place, so that one may never be named here.
pub const SOURCE: &str = "DaimHub/sheer";
/// What this is a modified copy of.
pub const ORIGINAL: &str = "fursonek/smooth";
/// The file of a release that is the program, for this processor. Older copies know the first name only.
const FILE: &str = if cfg!(target_arch = "aarch64") { "sheer-arm64.exe" } else { "sheer.exe" };
/// Nothing this program has a reason to be bigger than.
pub const LARGEST: u64 = 64 << 20;
/// What is new in each version. The text of a release is taken from here as well, so it reads the same before and after an update.
const CHANGES: &str = include_str!("../../../CHANGELOG.md");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);
impl Version {
    /// `0.2.0`, also with a `v` in front. A beta has more after that and is not for everybody, so it is none.
    pub fn parse(s: &str) -> Option<Version> {
        let mut n = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
        let v = Version(n.next()??, n.next()??, n.next()??);
        n.next().is_none().then_some(v)
    }
    /// The one that is running.
    pub fn own() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default()
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Head(String),
    Item(String),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: Vec<Note>,
    /// Where the program can be fetched.
    pub url: String,
    pub size: u64,
    /// SHA-256 in small hexadecimal letters.
    pub sum: String,
    pub page: String,
}

/// The answer of `/repos/…/releases/latest` for the repository that was asked. A release that lacks anything needed to check the
/// file is none, and neither is one that names another place. GitHub writes the name of an account as its owner does, whatever was
/// asked for, and takes no notice of capitals itself.
pub fn read(json: &str, repo: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if ["draft", "prerelease"].iter().any(|k| v.get(k).and_then(Value::as_bool).unwrap_or(false)) {
        return None;
    }
    let file = v.get("assets")?.as_array()?.iter().find(|a| text(a, "name") == FILE)?;
    let digest = text(file, "digest").to_lowercase();
    let r = Release {
        version: Version::parse(&text(&v, "tag_name"))?,
        notes: notes(&text(&v, "body")),
        url: text(file, "browser_download_url"),
        size: file.get("size")?.as_u64()?,
        sum: digest.strip_prefix("sha256:")?.into(),
        page: text(&v, "html_url"),
    };
    let under = |url: &str, place: String| url.get(..place.len()).is_some_and(|s| s.eq_ignore_ascii_case(&place));
    let ours = under(&r.url, format!("https://github.com/{repo}/releases/download/")) && under(&r.page, format!("https://github.com/{repo}/releases/"));
    let whole = r.sum.len() == 64 && r.sum.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=LARGEST).contains(&r.size);
    (ours && whole).then_some(r)
}

/// Which version is spoken of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// The one that is running.
    Own,
    /// One that is newer, or the one that is running if there is none.
    Newest,
}
/// All there is to say about one version. What belongs to another one is never in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown<'a> {
    pub version: Version,
    pub notes: &'a [Note],
    /// Where there is more about it, once GitHub has said that it is there.
    pub page: Option<&'a str>,
}
/// `own` is running and knows its own `notes`. The newest one that is `published` may be newer, the same, or older, as somebody may well
/// have one that never was.
pub fn show<'a>(which: Which, own: Version, notes: &'a [Note], published: Option<&'a Release>) -> Shown<'a> {
    match published {
        Some(r) if which == Which::Newest && r.version > own => Shown { version: r.version, notes: &r.notes, page: Some(&r.page) },
        r => Shown { version: own, notes, page: r.filter(|r| r.version == own).map(|r| r.page.as_str()) },
    }
}
/// What is new in the version that is running. Nothing if nobody has written it down.
pub fn own_notes() -> &'static [Note] {
    static NOTES: OnceLock<Vec<Note>> = OnceLock::new();
    NOTES.get_or_init(|| changes(CHANGES, Version::own()))
}
/// What stands under `v` in a list of changes.
fn changes(md: &str, v: Version) -> Vec<Note> {
    let mut on = false;
    let under = md.lines().filter(|l| match l.strip_prefix("## ") {
        Some(title) => {
            on = title.split_whitespace().next().and_then(Version::parse) == Some(v);
            false
        }
        None => on,
    });
    notes(&under.collect::<Vec<_>>().join("\n"))
}

/// The Markdown of a release as plain lines.
fn notes(md: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    // Whether the next line still belongs to the last one.
    let mut on = false;
    for l in md.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("<!--") {
            on = false;
        } else if l.starts_with('#') {
            v.push(Note::Head(plain(l.trim_start_matches('#'))));
            on = false;
        } else if let Some(t) = l.strip_prefix("- ").or(l.strip_prefix("* ")) {
            v.push(Note::Item(plain(t)));
            on = true;
        } else if let (true, Some(Note::Item(t) | Note::Text(t))) = (on, v.last_mut()) {
            *t = format!("{t} {}", plain(l));
        } else {
            v.push(Note::Text(plain(l)));
            on = true;
        }
    }
    v.retain(|n| !matches!(n, Note::Head(t) | Note::Item(t) | Note::Text(t) if t.is_empty()));
    v.truncate(60);
    v
}
/// Without the signs that make words bold, and with links reduced to their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let Some((b, c)) = rest[a..].find("](").and_then(|b| Some((a + b, a + b + rest[a + b..].find(')')?))) else { break };
        out += &rest[..a];
        out += &rest[a + 1..b];
        rest = &rest[c + 1..];
    }
    out += rest;
    out.replace("**", "").replace('`', "").trim().chars().take(400).collect()
}

/// Kept in `update.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The version that ran last.
    pub ran: String,
    /// The newest one the user was told about.
    pub told: String,
    /// One that did not start and was taken back.
    pub failed: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Updated,
    Failed(String),
}
impl Memory {
    /// Called once at every start: is there something to say about the version now running?
    pub fn begin(&mut self, own: Version) -> Option<News> {
        let was = Version::parse(&std::mem::replace(&mut self.ran, own.to_string()));
        match std::mem::take(&mut self.failed) {
            f if !f.is_empty() => Some(News::Failed(f)),
            _ => was.filter(|w| *w < own).map(|_| News::Updated),
        }
    }
    /// Whether this version has been here before, so that what does not work now is only a matter of time.
    pub fn knows(&self, own: Version) -> bool {
        Version::parse(&self.ran) == Some(own)
    }
    /// Whether this version is still news. It is only once.
    pub fn tell(&mut self, v: Version) -> bool {
        let new = Version::parse(&self.told).is_none_or(|t| t < v);
        if new {
            self.told = v.to_string();
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the releases of these tests are.
    const HERE: &str = "ada/sheer";
    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = published(HERE, FILE);
        change(&mut v);
        read(&v.to_string(), HERE)
    }
    fn published(repo: &str, file: &str) -> Value {
        serde_json::json!({
            "tag_name": "v0.3.0", "draft": false, "prerelease": false, "html_url": format!("https://github.com/{repo}/releases/tag/v0.3.0"),
            "body": "## New\r\n\r\n- **Updates** from the [program](https://x.y/z) itself,\r\n  with `notes`\r\n* Second\r\n\r\nThanks!\r\n",
            "assets": [{
                "name": file, "size": 3000000, "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
                "url": format!("https://api.github.com/repos/{repo}/releases/assets/1"),
                "browser_download_url": format!("https://github.com/{repo}/releases/download/v0.3.0/{file}"),
            }],
        })
    }

    /// The program for the other kind of processor.
    const OTHER: &str = if cfg!(target_arch = "aarch64") { "sheer.exe" } else { "sheer-arm64.exe" };

    #[test]
    fn versions() {
        let v = |s| Version::parse(s);
        assert_eq!(v("v0.2.10"), Some(Version(0, 2, 10)));
        assert!(v("0.2.10") > v("0.2.9") && v("1.0.0") > v("0.99.99"));
        for bad in ["", "v", "1.2", "1.2.3.4", "0.3.0-beta", "1.+2.3", "1.2.99999999999"] {
            assert_eq!(v(bad), None, "{bad}");
        }
        assert_eq!(Version::own().to_string(), env!("CARGO_PKG_VERSION"));
    }
    #[test]
    fn a_release() {
        let r = answer(|_| {}).unwrap();
        assert_eq!((r.version, r.size), (Version(0, 3, 0), 3_000_000));
        assert!(r.sum.starts_with("ba7816bf"));
        assert_eq!(r.notes, [Note::Head("New".into()), Note::Item("Updates from the program itself, with notes".into()), Note::Item("Second".into()), Note::Text("Thanks!".into())]);
    }
    #[test]
    fn each_processor_gets_its_own_file() {
        let r = answer(|v| {
            let mut other = v["assets"][0].clone();
            (other["name"], other["size"]) = (OTHER.into(), 1.into());
            v["assets"].as_array_mut().unwrap().insert(0, other);
        });
        assert_eq!(r.unwrap().size, 3_000_000);
    }
    /// The owner may write the account and the repository with other capitals than this program does, in any of the places.
    #[test]
    fn capitals_make_no_other_repository() {
        for (asked, told) in [("ada/sheer", "Ada/sheer"), ("Ada/sheer", "ada/sheer"), ("ada/sheer", "ADA/Sheer"), (SOURCE, "daimhub/sheer"), ("daimhub/sheer", SOURCE)] {
            let r = read(&published(told, FILE).to_string(), asked).unwrap_or_else(|| panic!("{asked} {told}"));
            assert!(r.url.contains(told), "fetched from where GitHub says");
        }
        assert_eq!(read(&published("Adam/sheer", FILE).to_string(), "ada/sheer"), None);
        assert!(!SOURCE.eq_ignore_ascii_case(ORIGINAL));
        assert_eq!(read(&published("Fursonek/Smooth", FILE).to_string(), SOURCE), None);
    }
    /// Whatever cannot be checked, or comes from somewhere else, is not offered.
    #[test]
    fn not_a_release() {
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["assets"][0]["name"] = OTHER.into()), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = Value::Null), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = "sha256:12".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["size"] = (1u64 << 40).into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "https://github.com/ada/sheer-shell/releases/download/v0.3.0/sheer.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "http://github.com/ada/sheer/releases/download/v0.3.0/sheer.exe".into()), None);
        assert_eq!(read(r#"{"message": "Not Found"}"#, HERE), None);
    }
    /// The original has a program of its own, and this one is never replaced by it: not by what it publishes, whatever its file
    /// is called, and not by an answer that mixes the two.
    #[test]
    fn the_original_never_comes_in() {
        assert_ne!(SOURCE, ORIGINAL);
        assert!(!FILE.contains("smooth"));
        assert_eq!(read(&published(ORIGINAL, "smooth.exe").to_string(), ORIGINAL), None);
        let ways: [fn(&mut Value) -> &mut Value; 2] = [|v| &mut v["html_url"], |v| &mut v["assets"][0]["browser_download_url"]];
        for file in ["smooth.exe", FILE] {
            // Every mix of the two answers but the one that is all ours.
            for mix in 0..1 << ways.len() {
                let (mut ours, mut theirs) = (published(HERE, FILE), published(ORIGINAL, file));
                for (_, at) in ways.iter().enumerate().filter(|(i, _)| mix >> i & 1 == 1) {
                    *at(&mut ours) = at(&mut theirs).clone();
                }
                assert_eq!(read(&ours.to_string(), HERE).is_some(), mix == 0, "{ours}");
            }
        }
    }
    /// What is said about a version is its own, whoever says it: the program, which knows only itself, or GitHub, whose newest may be
    /// older than the one that runs. So whatever is there, nobody reads about another version than the one named above it, or about one
    /// they have left behind.
    #[test]
    fn what_is_new_belongs_to_the_version_above_it() {
        let mut seed = 5u64;
        let mut lot = |n: u32| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as u32 % n
        };
        let mut seen = [0; 5];
        for round in 0..2000 {
            // Close to each other, so that every order comes up. 1.2.1 and 1.2.10 begin alike.
            let mut any = || Version(1 + lot(2), lot(2), [0, 1, 2, 10][lot(4) as usize]);
            let mut listed: Vec<Version> = (0..4).map(|_| any()).collect();
            let own = if any().0 == 1 { listed[0] } else { any() };
            let there = if any().0 == 1 { own } else { any() };
            listed.sort_by(|a, b| b.cmp(a));
            listed.dedup();
            let about = |v: &Version| format!("## {v}\n\nAbout {v}.\n\n### New in {v}\n\n- One of {v}\n- Two of {v},\n  and more of {v}\n\n");
            let md = format!("# Changes\n\nWhat this is.\n\n{}## Before that\n\nOlder ones.\n", listed.iter().map(about).collect::<String>());
            let mine = changes(&md, own);
            assert_eq!(mine.len(), if listed.contains(&own) { 4 } else { 0 }, "round {round}: {own} in {md}");
            let github = (lot(4) > 0).then(|| {
                let mut v = published(HERE, FILE);
                (v["tag_name"], v["html_url"]) = (format!("v{there}").into(), format!("https://github.com/{HERE}/releases/tag/v{there}").into());
                v["body"] = about(&there).split_once('\n').unwrap().1.into();
                read(&v.to_string(), HERE).unwrap()
            });
            for which in [Which::Own, Which::Newest] {
                let s = show(which, own, &mine, github.as_ref());
                let newest = github.as_ref().map_or(own, |r| r.version.max(own));
                assert_eq!(s.version, if which == Which::Own { own } else { newest }, "round {round}: {which:?}, {own} runs, {there} is there");
                for n in s.notes {
                    let (Note::Head(t) | Note::Item(t) | Note::Text(t)) = n;
                    assert!(t.trim_end_matches('.').ends_with(&format!(" {}", s.version)), "round {round}: {t} under {}", s.version);
                }
                assert_eq!(s.notes.is_empty(), s.version == own && !listed.contains(&own), "round {round}: nothing to read only where nobody has written it down");
                let at = format!("https://github.com/{HERE}/releases/tag/v{}", s.version);
                assert_eq!(s.page, github.as_ref().filter(|r| r.version == s.version).map(|_| at.as_str()), "round {round}: a page that is there, and is its own");
            }
            let kind = github.map_or(0, |r| 1 + (r.version.cmp(&own) as i8 + 1) as usize);
            seen[kind] += 1;
            seen[4] += mine.is_empty() as usize;
        }
        assert!(seen.iter().all(|n| *n > 100), "none, older, the same, newer, nothing written down: {seen:?}");
    }
    /// A release takes its text from the list, and the panel knows few signs and has little room.
    #[test]
    fn the_list_of_changes_can_be_shown_as_it_is() {
        assert!(!own_notes().is_empty(), "{} has nothing in the list of changes", Version::own());
        let all: Vec<Version> = CHANGES.lines().filter_map(|l| Version::parse(l.strip_prefix("## ")?)).collect();
        assert!(all.contains(&Version::own()) && all.windows(2).all(|w| w[0] > w[1]), "the newest first, and each only once: {all:?}");
        for v in all {
            for n in changes(CHANGES, v) {
                let (Note::Head(t) | Note::Item(t) | Note::Text(t)) = n;
                assert!(!t.contains(['*', '`', '<']) && !t.contains("]("), "{v}: a sign that would be seen as it is: {t}");
                assert!(t.chars().count() < 400, "{v}: cut off: {t}");
            }
        }
    }
    #[test]
    fn told_once() {
        let mut m = Memory::default();
        assert!(m.tell(Version(0, 3, 0)) && !m.tell(Version(0, 3, 0)) && !m.tell(Version(0, 2, 9)) && m.tell(Version(0, 3, 1)));
    }
    #[test]
    fn after_an_update() {
        let mut m = Memory::default();
        // The very first start is no update.
        assert_eq!(m.begin(Version(0, 2, 0)), None);
        assert_eq!(m.begin(Version(0, 3, 0)), Some(News::Updated));
        assert_eq!(m.begin(Version(0, 3, 0)), None);
        // Back to an old one by hand.
        assert_eq!(m.begin(Version(0, 2, 0)), None);
        m.failed = "0.3.1".into();
        assert_eq!(m.begin(Version(0, 2, 0)), Some(News::Failed("0.3.1".into())));
        assert_eq!(m.begin(Version(0, 2, 0)), None);
    }
    /// Only then is it a matter of time when something does not work.
    #[test]
    fn a_version_is_known_from_its_second_start_on() {
        let mut m = Memory::default();
        let mut before = None;
        for v in [(1, 0, 0), (1, 0, 0), (1, 2, 0), (1, 2, 0), (1, 2, 0), (1, 1, 9), (1, 2, 0), (2, 0, 0)].map(|(a, b, c)| Version(a, b, c)) {
            assert_eq!(m.knows(v), before == Some(v), "{v} after {before:?}");
            m.begin(v);
            before = Some(v);
        }
        m.ran = "?".into();
        assert!(!m.knows(Version(2, 0, 0)));
    }
}
