//! Ranking for Start and Alt+Tab: accent-blind, forgiving, and fast enough to run on every key.
use std::collections::HashMap;

pub fn fold(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'ą' | 'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ă' => 'a',
        'ć' | 'ç' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'ę' | 'é' | 'è' | 'ê' | 'ë' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ł' | 'ľ' | 'ĺ' => 'l',
        'ń' | 'ñ' | 'ň' => 'n',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ő' => 'o',
        'ř' | 'ŕ' => 'r',
        'ś' | 'š' | 'ß' | 'ș' | 'ş' => 's',
        'ť' | 'ț' | 'ţ' => 't',
        'ú' | 'ù' | 'û' | 'ü' | 'ů' | 'ű' => 'u',
        'ź' | 'ż' | 'ž' => 'z',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// Which letters are in a text, one bit each. Several share a bit, so it can only tell that one is missing.
fn letters(s: &[char]) -> u64 {
    s.iter().fold(0, |m, &c| m | 1 << (c as u32 % 64))
}

/// What is typed, made ready once for all names.
pub struct Query(Vec<Word>);
struct Word {
    low: Vec<char>,
    letters: u64,
}
impl Query {
    pub fn new(query: &str) -> Query {
        let word = |w: &str| {
            let low: Vec<char> = w.chars().map(fold).collect();
            Word { letters: letters(&low), low }
        };
        Query(query.split_whitespace().map(word).collect())
    }
}

/// A name, made ready to be looked through on every key.
pub struct Name {
    low: Vec<char>,
    /// Where words begin in it, and the letters there.
    starts: Vec<u32>,
    initials: Vec<char>,
    letters: u64,
}
impl Name {
    pub fn new(name: &str) -> Name {
        let name: Vec<char> = name.chars().collect();
        let low: Vec<char> = name.iter().map(|&c| fold(c)).collect();
        let start = |i: usize| i == 0 || !low[i - 1].is_alphanumeric() || (name[i].is_uppercase() && name[i - 1].is_lowercase()) || (low[i].is_ascii_digit() && !low[i - 1].is_ascii_digit());
        let starts: Vec<u32> = (0..low.len()).filter(|&i| start(i)).map(|i| i as u32).collect();
        let initials = starts.iter().map(|&i| low[i as usize]).filter(|c| c.is_alphanumeric()).collect();
        Name { letters: letters(&low), starts, initials, low }
    }
    /// Higher is better; `None` when it does not match. Every word of the query must match somewhere.
    pub fn score(&self, query: &Query) -> Option<i32> {
        // Whatever way a word matches, all of its letters are there.
        if query.0.is_empty() || query.0.iter().any(|w| w.letters & !self.letters != 0) {
            return None;
        }
        let total = query.0.iter().map(|w| self.word(&w.low)).sum::<Option<i32>>()?;
        Some(total - (self.low.len() as i32) / 4)
    }
    fn starts_at(&self, i: usize) -> bool {
        self.starts.binary_search(&(i as u32)).is_ok()
    }
    fn word(&self, q: &[char]) -> Option<i32> {
        let (low, n) = (&self.low[..], q.len());
        if n > low.len() {
            return None;
        }
        let mut best: Option<i32> = None;
        for i in 0..=low.len() - n {
            if low[i] == q[0] && low[i..i + n] == *q {
                let s = if i == 0 && n == low.len() {
                    1000
                } else if i == 0 {
                    800
                } else if self.starts_at(i) {
                    600
                } else {
                    300 - i.min(40) as i32
                };
                best = best.max(Some(s + n as i32 * 4));
            }
        }
        if best.is_some() {
            return best;
        }
        // Initials: "vsc" finds Visual Studio Code.
        if n >= 2 && self.initials.starts_with(q) {
            return Some(500 + n as i32 * 4);
        }
        // Letters in order, starting at a word, without big holes.
        if n < 3 {
            return None;
        }
        self.starts
            .iter()
            .map(|&i| i as usize)
            .filter(|&i| low[i] == q[0])
            .filter_map(|s| {
                let (mut at, mut gaps) = (s, 0i32);
                for &c in &q[1..] {
                    let next = low[at + 1..].iter().position(|&x| x == c)?;
                    gaps += next as i32;
                    at += next + 1;
                }
                (gaps <= n as i32).then_some(200 - gaps * 15)
            })
            .max()
    }
}

/// For a single name. Whoever asks for many of them again and again has `Names`.
pub fn score(query: &str, name: &str) -> Option<i32> {
    Name::new(name).score(&Query::new(query))
}

/// The names that were looked through before, so that a key only compares.
#[derive(Default)]
pub struct Names(HashMap<Box<str>, Name>);
impl Names {
    /// More than all apps, commands and windows there are. Titles come and go, so it begins again at some point.
    const ROOM: usize = 4096;
    pub fn score(&mut self, query: &Query, name: &str) -> Option<i32> {
        if let Some(n) = self.0.get(name) {
            return n.score(query);
        }
        if self.0.len() >= Self::ROOM {
            self.0.clear();
        }
        self.0.entry(name.into()).or_insert_with(|| Name::new(name)).score(query)
    }
}

/// `yt lofi` and friends. Returns the label and the address.
pub fn shortcut(query: &str) -> Option<(&'static str, String)> {
    let (key, rest) = query.trim().split_once(' ')?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let (name, base) = match key.to_lowercase().as_str() {
        "yt" => ("YouTube", "https://www.youtube.com/results?search_query="),
        "gh" => ("GitHub", "https://github.com/search?q="),
        "wiki" | "w" => ("Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
        "maps" => ("Google Maps", "https://www.google.com/maps/search/"),
        "so" => ("Stack Overflow", "https://stackoverflow.com/search?q="),
        "crates" => ("crates.io", "https://crates.io/search?q="),
        _ => return None,
    };
    Some((name, format!("{base}{}", encode(rest))))
}

pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `example.com/x` typed into search is an address, `file.txt` is not.
pub fn as_url(q: &str) -> Option<String> {
    let q = q.trim();
    if q.contains(char::is_whitespace) {
        return None;
    }
    if ["https://", "http://"].iter().any(|s| q.get(..s.len()).is_some_and(|b| b.eq_ignore_ascii_case(s))) {
        return (q.len() > 10).then(|| q.to_string());
    }
    let host = q.split(['/', '?', '#']).next()?;
    let (host, port) = host.split_once(':').unwrap_or((host, "443"));
    let tld = host.rsplit('.').next()?.to_ascii_lowercase();
    let known = ["com", "org", "net", "io", "dev", "pl", "eu", "de", "uk", "app", "ai", "gg", "tv", "me", "co", "gov", "edu", "xyz", "rs"];
    (host.contains('.') && !host.starts_with('.') && !host.contains('@') && port.parse::<u16>().is_ok() && known.contains(&tld.as_str())).then(|| format!("https://{q}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn best<'a>(q: &str, names: &[&'a str]) -> Option<&'a str> {
        names.iter().filter_map(|n| score(q, n).map(|s| (s, *n))).max_by_key(|x| x.0).map(|x| x.1)
    }
    #[test]
    fn ranks() {
        let apps = ["Visual Studio Code", "Discord", "Disk Cleanup", "Microsoft Edge", "Settings", "Źródło", "Paint 3D", "Notepad++", "Steam"];
        assert_eq!(best("disc", &apps), Some("Discord"));
        assert_eq!(best("vsc", &apps), Some("Visual Studio Code"));
        assert_eq!(best("code", &apps), Some("Visual Studio Code"));
        assert_eq!(best("zrodlo", &apps), Some("Źródło"));
        assert_eq!(best("edge mic", &apps), Some("Microsoft Edge"));
        assert_eq!(best("dscrd", &apps), Some("Discord"));
        assert_eq!(best("qqq", &apps), None);
        assert_eq!(best("", &apps), None);
        assert!(score("steam", "Steam") > score("steam", "Steam Support Center"));
    }
    /// How it was done before names were kept: slower, and easy to see through.
    fn plain(query: &str, name: &str) -> Option<i32> {
        let name: Vec<char> = name.chars().collect();
        let low: Vec<char> = name.iter().map(|&c| fold(c)).collect();
        let start = |i: usize| i == 0 || !low[i - 1].is_alphanumeric() || (name[i].is_uppercase() && name[i - 1].is_lowercase()) || (low[i].is_ascii_digit() && !low[i - 1].is_ascii_digit());
        let word = |q: Vec<char>| -> Option<i32> {
            let n = q.len();
            let at = |i: usize| match i {
                0 if n == low.len() => 1000,
                0 => 800,
                i if start(i) => 600,
                i => 300 - i.min(40) as i32,
            };
            if let Some(s) = (0..low.len()).filter(|&i| low[i..].starts_with(&q)).map(at).max() {
                return Some(s + n as i32 * 4);
            }
            let initials: Vec<char> = (0..low.len()).filter(|&i| low[i].is_alphanumeric() && start(i)).map(|i| low[i]).collect();
            if n >= 2 && initials.starts_with(&q) {
                return Some(500 + n as i32 * 4);
            }
            let from = |s: usize| {
                let mut at = s;
                for c in &q[1..] {
                    at += 1 + low[at + 1..].iter().position(|x| x == c)?;
                }
                let gaps = at - s + 1 - n;
                (gaps <= n).then_some(200 - gaps as i32 * 15)
            };
            (0..low.len()).filter(|&i| n >= 3 && low[i] == q[0] && start(i)).filter_map(from).max()
        };
        let words: Vec<i32> = query.split_whitespace().map(|w| word(w.chars().map(fold).collect())).collect::<Option<_>>()?;
        (!words.is_empty()).then(|| words.iter().sum::<i32>() - low.len() as i32 / 4)
    }
    #[test]
    fn names_that_are_kept_match_as_before() {
        let mut seed = 7u64;
        let mut any = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let signs: Vec<char> = "aabbcdeé éÉ  AB12.-ŹźßДдж漢🎉\u{301}".chars().collect();
        let mut text = |most: usize| (0..any(most + 1)).map(|_| signs[any(signs.len())]).collect::<String>();
        let (mut names, mut found) = (Names::default(), 0);
        for _ in 0..40_000 {
            let (query, name) = (text(5), text(14));
            let should = plain(&query, &name);
            assert_eq!(score(&query, &name), should, "{query:?} in {name:?}");
            for _ in 0..2 {
                assert_eq!(names.score(&Query::new(&query), &name), should, "{query:?} in {name:?}, kept");
            }
            found += should.is_some() as usize;
        }
        assert!(found > 1000 && names.0.len() <= Names::ROOM);
    }
    #[test]
    fn accents_need_not_be_typed() {
        for (typed, name) in
            [("priklad", "Příklad"), ("tazky", "Ťažký"), ("dabel", "Ďábel"), ("lubica", "Ľubica"), ("erzsebet furdo", "Erzsébet Fürdő"), ("stiri tari", "Știri Țări"), ("dorde", "Đorđe")]
        {
            assert!(score(typed, name).is_some(), "{typed}");
            assert_eq!(score(typed, name), score(name, name), "{typed}");
        }
    }
    #[test]
    fn urls_and_shortcuts() {
        assert_eq!(as_url("github.com/x").as_deref(), Some("https://github.com/x"));
        assert_eq!(as_url("notes.txt"), None);
        assert_eq!(as_url("hello world.com"), None);
        for q in ["GITHUB.COM", "example.com:8443/x", "example.com?q=a.b", "example.com#top"] {
            assert_eq!(as_url(q), Some(format!("https://{q}")));
        }
        assert_eq!(as_url("HTTPS://Example.com").as_deref(), Some("HTTPS://Example.com"));
        for q in ["ola@example.com", "example.com:x", "example.com:", "example.com:99999", "notes.txt?a.com", ".com:80", "https://"] {
            assert_eq!(as_url(q), None, "{q}");
        }
        assert_eq!(shortcut("yt lo fi").unwrap().1, "https://www.youtube.com/results?search_query=lo%20fi");
        assert_eq!(encode("zażółć"), "za%C5%BC%C3%B3%C5%82%C4%87");
    }
}
