//! Notes: text files in a folder. The folders in it are notebooks. Any program may read and change them, so nothing
//! here counts on being the only one that does.
use crate::i18n::tr;
use crate::pad::{lines, words, Kind};
use crate::search::fold;
use crate::store;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// What is larger is not a note.
const LARGE: u64 = 400_000;
/// How long the name of a file gets, in characters.
const NAME: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Memo {
    pub path: PathBuf,
    /// The notebook it is in; empty for none.
    pub book: String,
    pub text: String,
    /// When the file was last changed.
    pub at: SystemTime,
    /// Whether its lines end as those of most files on Windows do.
    pub crlf: bool,
}

/// The first line that says something, without its mark.
fn title(text: &str) -> Option<&str> {
    text.split('\n').map(|l| words(l).trim()).find(|l| !l.is_empty())
}
impl Memo {
    pub fn title(&self) -> String {
        match title(&self.text) {
            Some(t) => t.chars().take(160).collect(),
            None => self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        }
    }
    /// What comes after the title, as one line.
    pub fn about(&self) -> String {
        let rest = self.text.split('\n').map(|l| words(l).trim()).filter(|l| !l.is_empty()).skip(1);
        rest.take(6).collect::<Vec<_>>().join(" · ").chars().take(200).collect()
    }
    /// How many of its boxes are ticked, and how many there are.
    pub fn boxes(&self) -> (usize, usize) {
        let all: Vec<bool> = lines(&self.text).iter().filter_map(|l| if let Kind::Box(on) = l.kind { Some(on) } else { None }).collect();
        (all.iter().filter(|on| **on).count(), all.len())
    }
    /// Seconds since 1970.
    pub fn secs(&self) -> i64 {
        self.at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
    }
}

/// All notes, the last one that was changed first, and all notebooks.
pub fn read(dir: &Path) -> (Vec<Memo>, Vec<String>) {
    let (mut all, mut books) = (inside(dir, ""), vec![]);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        // Other programs keep things of their own in folders like that.
        if !name.starts_with(['.', '$']) && e.path().is_dir() {
            all.extend(inside(&e.path(), &name));
            books.push(name);
        }
    }
    sort(&mut all);
    books.sort_by_cached_key(|b| b.chars().map(fold).collect::<String>());
    (all, books)
}
fn inside(dir: &Path, book: &str) -> Vec<Memo> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| one(&e.path(), book)).collect()
}
/// One of them, as it is in its file now.
pub fn one(path: &Path, book: &str) -> Option<Memo> {
    let name = path.file_name()?.to_string_lossy();
    let known = path.extension().is_some_and(|e| ["txt", "md"].iter().any(|k| e.eq_ignore_ascii_case(k)));
    let m = std::fs::metadata(path).ok()?;
    if !known || name.starts_with(['.', '~']) || !m.is_file() || m.len() > LARGE {
        return None;
    }
    let text = decode(&std::fs::read(path).ok()?);
    let crlf = text.contains("\r\n") || !text.contains('\n');
    Some(Memo { path: path.into(), book: book.into(), text: text.replace("\r\n", "\n"), at: m.modified().unwrap_or(UNIX_EPOCH), crlf })
}
pub fn sort(all: &mut [Memo]) {
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.path.cmp(&b.path)));
}

/// The text of a file, whichever way it was written.
fn decode(b: &[u8]) -> String {
    let wide = |of: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].as_chunks::<2>().0.iter().map(|c| of(*c)).collect::<Vec<_>>());
    match b {
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        // What older programs write in Western Europe.
        _ => String::from_utf8(b.to_vec()).unwrap_or_else(|_| b.iter().map(|b| western(*b)).collect()),
    }
}
fn western(b: u8) -> char {
    const SIGNS: [char; 32] =
        ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
    if (0x80..0xa0).contains(&b) {
        SIGNS[b as usize - 0x80]
    } else {
        b as char
    }
}

/// Writes a note and says when its file was changed. Whatever goes wrong, the old one stays.
pub fn write(path: &Path, text: &str, crlf: bool) -> io::Result<SystemTime> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let text = if crlf { text.replace('\n', "\r\n") } else { text.into() };
    store::write_by(path, &path.with_file_name(format!(".{name}.tmp")), text.as_bytes())?;
    std::fs::metadata(path)?.modified()
}

/// What the file of a note is called: the same as its first line, as far as Windows allows that.
pub fn name(text: &str) -> String {
    let n = plain(title(text).unwrap_or_default());
    if n.is_empty() {
        tr("Note").into()
    } else {
        n
    }
}
/// A name for a file or a folder; empty when nothing is left of it.
pub fn plain(name: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = n.chars().take(NAME).collect();
    if short.len() < n.len() {
        // Not in the middle of a word, unless it is a very long one.
        if let Some(i) = short.rfind(' ').filter(|i| !n[short.len()..].starts_with(' ') && *i > short.len() / 2) {
            short.truncate(i);
        }
    }
    let short = short.trim_matches(['.', ' ']).to_string();
    let first = short.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let device = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL") || first.len() == 4 && (first.starts_with("COM") || first.starts_with("LPT")) && first.ends_with(|c: char| c.is_ascii_digit());
    if device {
        format!("_{short}")
    } else {
        short
    }
}
/// A place in `dir` for a file with this name, where nothing is yet. `own` may stay where it is.
pub fn free(dir: &Path, name: &str, ending: &str, own: Option<&Path>) -> PathBuf {
    let same = |p: &Path| own.is_some_and(|o| o.to_string_lossy().to_lowercase() == p.to_string_lossy().to_lowercase());
    (1..).map(|n| dir.join(if n == 1 { format!("{name}.{ending}") } else { format!("{name} ({n}).{ending}") })).find(|p| same(p) || !p.exists()).unwrap_or_default()
}
/// Whether a file has its name from this text, so that it can get another one when the text begins differently.
pub fn named_after(path: &Path, text: &str) -> bool {
    let (stem, name) = (path.file_stem().unwrap_or_default().to_string_lossy(), name(text));
    let number = |s: &str| s.strip_prefix(" (").and_then(|s| s.strip_suffix(')')).is_some_and(|n| n.parse::<u32>().is_ok());
    stem.strip_prefix(&name).is_some_and(|rest| rest.is_empty() || number(rest))
}

/// Which ones are in this notebook and have all these words in them; those that have them in their title come first.
pub fn find(all: &[Memo], book: Option<&str>, query: &str) -> Vec<usize> {
    let fold = |s: &str| s.chars().map(fold).collect::<String>();
    let query: Vec<String> = query.split_whitespace().map(fold).collect();
    let within = |s: &str| {
        let s = fold(s);
        query.iter().all(|w| s.contains(w.as_str()))
    };
    let mut v: Vec<usize> = (0..all.len()).filter(|i| book.is_none_or(|b| all[*i].book == b)).collect();
    if !query.is_empty() {
        v.retain(|i| within(&format!("{} {}", all[*i].text, all[*i].book)));
        v.sort_by_cached_key(|i| !within(&all[*i].title()));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn memo(book: &str, text: &str) -> Memo {
        Memo { path: format!("{text}.txt").into(), book: book.into(), text: text.into(), at: UNIX_EPOCH, crlf: true }
    }
    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("memo-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn what_the_list_says() {
        let m = memo("", "\n# Courses \n\n- [x] lait\n- [ ] pain\nle reste");
        assert_eq!((m.title().as_str(), m.about().as_str(), m.boxes()), ("Courses", "lait · pain · le reste", (1, 2)));
        let m = Memo { path: "Notes/Vide.txt".into(), ..memo("", "- [ ] \n") };
        assert_eq!((m.title().as_str(), m.about().as_str()), ("Vide", ""));
    }
    #[test]
    fn names_of_files() {
        assert_eq!(name("# Réunion : lundi 9h/10h ?\nsuite"), "Réunion lundi 9h 10h");
        assert_eq!(name("  \n- [ ] "), "Note");
        assert_eq!(name("con"), "_con");
        assert_eq!(name("COM1.txt"), "_COM1.txt");
        assert_eq!(name("Comptes"), "Comptes");
        assert_eq!(name("Fin..."), "Fin");
        assert_eq!(plain("..\\..\\Windows"), "Windows");
        assert_eq!(plain("/"), "");
        let long = name(&"mot ".repeat(40));
        assert!(long.ends_with("mot") && long.chars().count() <= NAME, "{long}");
        assert_eq!(name(&"é".repeat(99)).chars().count(), NAME);
    }
    #[test]
    fn a_name_belongs_to_a_text() {
        let after = |p: &str, t: &str| named_after(Path::new(p), t);
        assert!(after("x/Courses.txt", "Courses\nlait") && after("x/Courses (12).txt", "# Courses"));
        assert!(!after("x/Courses.txt", "Liste") && !after("x/Courses (b).txt", "Courses") && !after("x/Courses 2.txt", "Courses"));
        assert!(after("Note.txt", ""));
    }
    #[test]
    fn finding() {
        let all = [memo("Maison", "Courses\ndu café"), memo("", "Cafetière\nà détartrer"), memo("Travail", "Budget")];
        assert_eq!(find(&all, None, ""), [0, 1, 2]);
        assert_eq!(find(&all, Some("Maison"), ""), [0]);
        assert_eq!(find(&all, Some(""), ""), [1]);
        // The title counts more.
        assert_eq!(find(&all, None, "CAFE"), [1, 0]);
        assert_eq!(find(&all, None, "cafe du"), [0]);
        assert_eq!(find(&all, None, "travail"), [2]);
        assert!(find(&all, Some("Maison"), "budget").is_empty());
    }
    #[test]
    fn files_and_notebooks() {
        let d = Dir::new("files");
        let p = free(&d.0, "Courses", "txt", None);
        let t = write(&p, "Courses\n- [ ] lait", true).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"Courses\r\n- [ ] lait");
        assert_eq!(one(&p, "").unwrap(), Memo { path: p.clone(), book: String::new(), text: "Courses\n- [ ] lait".into(), at: t, crlf: true });
        assert_eq!(free(&d.0, "Courses", "txt", None), d.0.join("Courses (2).txt"));
        assert_eq!(free(&d.0, "courses", "txt", Some(&p)), d.0.join("courses.txt"));
        // Only what can be a note.
        for (name, text) in [("Été/idées.md", "un\ndeux"), ("Été/photo.jpg", "x"), (".git/a.txt", "x"), ("Maison/b.txt", "b"), (".a.txt.tmp", "x"), ("gros.txt", &"a".repeat(LARGE as usize + 1))]
        {
            std::fs::create_dir_all(d.0.join(name).parent().unwrap()).unwrap();
            std::fs::write(d.0.join(name), text).unwrap();
        }
        let old = std::fs::File::options().write(true).open(d.0.join("Maison/b.txt")).unwrap();
        old.set_modified(UNIX_EPOCH + Duration::from_secs(5)).unwrap();
        let (all, books) = read(&d.0);
        assert_eq!(books, ["Été", "Maison"]);
        let mut names: Vec<_> = all.iter().map(|m| (m.book.as_str(), m.title(), m.crlf)).collect();
        assert_eq!(names.pop(), Some(("Maison", "b".into(), true)));
        names.sort();
        assert_eq!(names, [("", "Courses".into(), true), ("Été", "un".into(), false)]);
        assert_eq!(all.last().unwrap().secs(), 5);
        assert_eq!(read(&d.0.join("nowhere")), (vec![], vec![]));
        // The file that is written first does not stay.
        assert!(!d.0.join(".Courses.txt.tmp").exists());
    }
    #[test]
    fn other_ways_of_writing() {
        assert_eq!(decode("\u{feff}é".as_bytes()), "é");
        assert_eq!(decode(b"\xff\xfea\0\xe9\0"), "aé");
        assert_eq!(decode(b"\xfe\xff\0a\0\xe9"), "aé");
        assert_eq!(decode(b"d\xe9j\xe0 5 \x80"), "déjà 5 €");
        assert_eq!(decode("déjà".as_bytes()), "déjà");
    }
}
