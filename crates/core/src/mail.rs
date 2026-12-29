//! Letters: what a server tells about them, which of their parts are there to be read, and who runs which mailbox.
use crate::date::Date;
use crate::imap::Value;
use crate::mime::{words, Pages};

/// A letter in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    /// Its number in the mailbox. It keeps that as long as it stays there.
    pub uid: u32,
    /// Empty if nobody says who it is from.
    pub from: String,
    pub address: String,
    pub subject: String,
    /// When it came, in seconds since 1970.
    pub at: i64,
    pub seen: bool,
    /// The name it has all over the world, `<…@…>`.
    pub id: String,
}
impl Letter {
    /// Who it is from, by name if there is one.
    pub fn sender(&self) -> &str {
        if self.from.is_empty() {
            &self.address
        } else {
            &self.from
        }
    }
}

/// Reads what a server says about a letter: `UID`, `FLAGS`, `INTERNALDATE` and `ENVELOPE`.
pub fn letter(said: &Value, pages: Pages) -> Option<Letter> {
    let uid = said.after("UID").number()? as u32;
    let e = said.after("ENVELOPE");
    let (from, address) = person(e.at(2), pages).or_else(|| person(e.at(3), pages)).unwrap_or_default();
    Some(Letter { uid, from, address, subject: words(e.at(1).bytes(), pages), at: time(&said.after("INTERNALDATE").text()).unwrap_or(0), seen: seen(said), id: words(e.at(9).bytes(), pages) })
}
pub fn seen(said: &Value) -> bool {
    said.after("FLAGS").list().iter().any(|f| f.is("\\Seen"))
}
/// The first of these people, by name and address.
fn person(v: &Value, pages: Pages) -> Option<(String, String)> {
    v.list().iter().find_map(|p| {
        let (who, host) = (words(p.at(2).bytes(), pages), words(p.at(3).bytes(), pages));
        // Without a host it is the name of a group. Dovecot has names of its own for what is missing.
        let known = |s: &str| !s.is_empty() && !s.starts_with("MISSING_");
        (known(&who) && known(&host)).then(|| (words(p.at(0).bytes(), pages).trim_matches(['"', '\'']).trim().into(), format!("{who}@{host}")))
    })
}
/// `25-Dec-2026 06:00:18 +0100` in seconds since 1970.
fn time(s: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let mut words = s.split_whitespace();
    let mut day = words.next()?.split('-');
    let (d, m, y) = (day.next()?.parse().ok()?, day.next()?.to_ascii_lowercase(), day.next()?.parse().ok()?);
    let date = Date::new(y, MONTHS.iter().position(|x| *x == m)? as u8 + 1, d);
    let clock = words.next()?.split(':').map(|n| n.parse::<i64>().ok()).collect::<Option<Vec<_>>>()?;
    let zone: i64 = words.next().unwrap_or("+0000").parse().ok()?;
    let [h, min, s] = clock[..] else { return None };
    ((1..=31).contains(&d) && (0..=9999).contains(&y) && [h, min, s].iter().all(|n| (0..=60).contains(n)) && zone.abs() < 2400).then(|| date.at(h * 60 + min) + s - (zone / 100 * 60 + zone % 100) * 60)
}

/// One part of a letter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    /// How the server calls it, `1.2`.
    pub number: String,
    /// `text/plain`
    pub kind: String,
    pub charset: String,
    pub wrapping: String,
    /// Its lines are to be put together again, with the space between them or without.
    pub flowed: bool,
    pub no_space: bool,
    /// So many bytes as it is sent.
    pub size: u64,
    /// The name of the file; it has one if it is not there to be read in the letter.
    pub name: String,
}
impl Part {
    pub fn is_page(&self) -> bool {
        self.kind == "text/html"
    }
    /// About how large it is when it is unwrapped.
    pub fn bytes(&self) -> u64 {
        // Four signs for three bytes, and lines of 76 signs with two for their ends.
        if self.wrapping == "base64" {
            self.size.saturating_mul(57) / 78
        } else {
            self.size
        }
    }
}
/// What of a letter is to be read, and what is attached to it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parts {
    pub text: Vec<Part>,
    pub files: Vec<Part>,
}

/// A text that is shorter than this may only say that there is a page.
const SHORT: u64 = 300;

/// Reads the `BODYSTRUCTURE` of a letter.
pub fn parts(v: &Value, pages: Pages) -> Parts {
    let mut out = Parts::default();
    walk(v, "", pages, &mut out);
    out
}
fn many(v: &Value) -> bool {
    !v.at(0).list().is_empty()
}
fn walk(v: &Value, number: &str, pages: Pages, out: &mut Parts) {
    if !many(v) {
        let p = part(v, if number.is_empty() { "1".into() } else { number.into() }, pages);
        if p.name.is_empty() && matches!(p.kind.as_str(), "text/plain" | "text/html") {
            out.text.push(p);
        } else if !p.name.is_empty() {
            out.files.push(p);
        }
        return;
    }
    let n = v.list().iter().take_while(|p| !p.list().is_empty()).count();
    let below = |i: usize| if number.is_empty() { (i + 1).to_string() } else { format!("{number}.{}", i + 1) };
    let each = |i: usize| {
        let mut p = Parts::default();
        walk(v.at(i), &below(i), pages, &mut p);
        p
    };
    if v.at(n).is("alternative") {
        // The same several times over: as plain text if it says as much as the page, otherwise the last one.
        let all: Vec<Parts> = (0..n).map(each).collect();
        let page: u64 = all.iter().flat_map(|p| &p.text).filter(|t| t.is_page()).map(|t| t.size).sum();
        let plain = all.iter().position(|p| p.text.iter().any(|t| !t.is_page() && t.size > 0 && (t.size >= SHORT || page < 10 * t.size)));
        let best = plain.or_else(|| all.iter().rposition(|p| !p.text.is_empty()));
        for (i, p) in all.into_iter().enumerate() {
            if Some(i) == best {
                out.text.extend(p.text);
            }
            out.files.extend(p.files);
        }
    } else {
        for p in (0..n).map(each) {
            out.text.extend(p.text);
            out.files.extend(p.files);
        }
    }
}
fn part(v: &Value, number: String, pages: Pages) -> Part {
    let word = |v: &Value| v.text().to_ascii_lowercase();
    let kind = format!("{}/{}", word(v.at(0)), word(v.at(1)));
    let about = v.at(2);
    // What follows differs from kind to kind, but this is always a word with a list, or a word alone.
    let how = v.list().iter().skip(7).find(|x| x.at(0).is("attachment") || x.at(0).is("inline"));
    let named = |l: &Value, name: &str| {
        let plain = l.after(name);
        match l.after(&format!("{name}*")) {
            Value::Nil => words(plain.bytes(), pages),
            coded => crate::mime::percent(coded.bytes(), pages),
        }
    };
    let mut name = [how.map(|h| named(h.at(1), "filename")), Some(named(about, "name"))].into_iter().flatten().find(|n| !n.is_empty()).unwrap_or_default();
    if name.is_empty() && (how.is_some_and(|h| h.at(0).is("attachment")) || !kind.starts_with("text/")) {
        name = match kind.as_str() {
            // A letter in a letter goes by its subject.
            "message/rfc822" => format!("{}.eml", words(v.at(7).at(1).bytes(), pages)),
            _ => kind.replace('/', "."),
        };
    }
    let yes = |name: &str, what: &str| about.after(name).is(what);
    Part { number, kind, charset: about.after("charset").text(), wrapping: word(v.at(5)), flowed: yes("format", "flowed"), no_space: yes("delsp", "yes"), size: v.at(6).number().unwrap_or(0), name }
}

/// Who runs a mailbox.
#[derive(Debug, PartialEq)]
pub struct Service {
    pub name: &'static str,
    /// Where it answers.
    pub host: &'static str,
    /// Its pages: the one where a password for a single program is made, and the one with the letters. Either may be missing.
    pub keys: &'static str,
    pub site: &'static str,
    /// It wants to hear only what is before the @.
    pub short: bool,
}
const GMAIL: Service = Service { name: "Gmail", host: "imap.gmail.com", keys: "https://myaccount.google.com/apppasswords", site: "https://mail.google.com/", short: false };
const ICLOUD: Service = Service { name: "iCloud", host: "imap.mail.me.com", keys: "https://account.apple.com/", site: "https://www.icloud.com/mail", short: true };
const YAHOO: Service = Service { name: "Yahoo", host: "imap.mail.yahoo.com", keys: "https://login.yahoo.com/account/security", site: "https://mail.yahoo.com/", short: false };
const AOL: Service = Service { name: "AOL", host: "imap.aol.com", keys: "https://login.aol.com/account/security", site: "https://mail.aol.com/", short: false };
/// It takes no passwords any more, but sends people to a page of its own.
const MICROSOFT: Service = Service { name: "Outlook", host: "", keys: "", site: "https://outlook.live.com/mail/", short: false };
const fn plain(name: &'static str, host: &'static str) -> Service {
    Service { name, host, keys: "", site: "", short: false }
}
/// By what follows the @: a whole name, or how it begins if it ends with a dot.
const BOXES: [(&[&str], Service); 13] = [
    (&["gmail.com", "googlemail.com"], GMAIL),
    (&["icloud.com", "me.com", "mac.com"], ICLOUD),
    (&["yahoo.", "ymail.com", "rocketmail.com"], YAHOO),
    (&["aol.com", "aol.fr"], AOL),
    (&["outlook.", "hotmail.", "live.", "msn.com"], MICROSOFT),
    (&["orange.fr", "wanadoo.fr"], plain("Orange", "imap.orange.fr")),
    (&["free.fr"], plain("Free", "imap.free.fr")),
    (&["sfr.fr", "neuf.fr", "cegetel.net", "club-internet.fr"], plain("SFR", "imap.sfr.fr")),
    (&["laposte.net"], plain("La Poste", "imap.laposte.net")),
    (&["gmx.com", "gmx.fr", "caramail.com", "caramail.fr"], plain("GMX", "imap.gmx.com")),
    (&["gmx.net", "gmx.de"], plain("GMX", "imap.gmx.net")),
    (&["mailo.com", "netcourrier.com"], plain("Mailo", "imap.mailo.com")),
    (&["ik.me"], plain("Infomaniak", "mail.infomaniak.com")),
];
/// Whose machines take in the letters for a name, by how the names of those end.
const TAKERS: [(&str, Service); 6] = [
    (".google.com", GMAIL),
    (".googlemail.com", GMAIL),
    (".outlook.com", MICROSOFT),
    (".icloud.com", ICLOUD),
    (".ovh.net", plain("OVH", "ssl0.ovh.net")),
    (".infomaniak.ch", plain("Infomaniak", "mail.infomaniak.com")),
];

/// What follows the @, if this is an address at all.
pub fn domain(address: &str) -> Option<&str> {
    let (who, host) = address.trim().rsplit_once('@')?;
    let good = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-');
    let plain = !address.trim().contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | ',' | ';' | '"'));
    (plain && !who.is_empty() && host.contains('.') && host.chars().all(good) && !host.starts_with('.') && !host.ends_with('.')).then_some(host)
}
/// Who runs this mailbox, going by its address.
pub fn service(address: &str) -> Option<&'static Service> {
    let host = domain(address)?.to_ascii_lowercase();
    let mut all = BOXES.iter().filter(|b| b.0.iter().any(|n| if n.ends_with('.') { host.starts_with(n) } else { host == *n }));
    all.next().map(|b| &b.1)
}
/// The same, going by the names of the machines that take in the letters.
pub fn taken_by(machines: &[String]) -> Option<&'static Service> {
    let ends = |t: &&(&str, Service)| machines.iter().any(|m| m.trim_end_matches('.').to_ascii_lowercase().ends_with(t.0));
    TAKERS.iter().find(ends).map(|t| &t.1)
}
/// Who runs the machine a mailbox is on.
pub fn at_host(host: &str) -> Option<&'static Service> {
    BOXES.iter().map(|b| &b.1).find(|s| !s.host.is_empty() && s.host.eq_ignore_ascii_case(host))
}

/// What the answer to a letter is about.
pub fn reply(subject: &str) -> String {
    let has = |p: &str| subject.get(..p.len()).is_some_and(|b| b.eq_ignore_ascii_case(p));
    if has("re:") || has("re :") {
        subject.into()
    } else {
        format!("Re: {subject}")
    }
}
/// A password that is made for a single program comes in four groups of four, and is copied like that. It has to go
/// without the gaps.
pub fn closed_up(key: &str) -> Option<String> {
    let parts: Vec<&str> = key.split_whitespace().collect();
    (parts.len() == 4 && parts.iter().all(|p| p.len() == 4 && p.bytes().all(|b| b.is_ascii_alphanumeric()))).then(|| parts.concat())
}
/// The machine and its port in `imap.example.org:993`. Without a number it is the one for letters that are encrypted.
pub fn server(s: &str) -> Option<(String, u16)> {
    let s = s.trim();
    let (host, port) = match s.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().ok().filter(|p| *p > 0)?),
        None => (s, 993),
    };
    let good = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-');
    (!host.is_empty() && host.chars().all(good) && !host.starts_with(['.', '-']) && !host.ends_with('.')).then(|| (host.to_ascii_lowercase(), port))
}
/// The names to sign in with, one after the other: the one that was given, or what the server is known to want.
pub fn users(address: &str, own: &str, host: &str) -> Vec<String> {
    let (address, own) = (address.trim(), own.trim());
    if !own.is_empty() {
        return vec![own.into()];
    }
    let short = at_host(host).is_some_and(|s| s.short).then(|| address.split('@').next().unwrap_or(address).to_string());
    short.into_iter().chain([address.to_string()]).collect()
}

/// What a server is asked to do with a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Bin,
    Archive,
}
/// The folder for that, among what a server says about its folders: `(\HasNoChildren \Trash) "/" "[Gmail]/Corbeille"`.
pub fn folder(all: &[Vec<Value>], what: Place) -> Option<Value> {
    let (signs, names): (&[&str], &[&str]) = match what {
        Place::Bin => (&["\\Trash"], &["trash", "corbeille", "deleted messages", "deleted items", "deleted", "bin", "papierkorb", "éléments supprimés"]),
        // At Gmail everything is in one folder, and what is archived is nowhere else.
        Place::Archive => (&["\\Archive", "\\All"], &["archive", "archives"]),
    };
    let marked = |s: &&str| all.iter().find(|f| f[1].list().iter().any(|x| x.is(s)));
    let named = || {
        all.iter().find(|f| {
            let name = f[3].text().to_lowercase();
            let last = name.rsplit(['/', '.']).next().unwrap_or_default();
            names.contains(&last)
        })
    };
    let all_ok = all.iter().all(|f| f.len() > 3);
    all_ok.then(|| signs.iter().find_map(marked).or_else(named)).flatten().map(|f| f[3].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imap::{Answer, Reader};
    fn pages(_: u32, b: &[u8]) -> Option<String> {
        Some(b.iter().map(|c| *c as char).collect())
    }
    fn said(s: &str) -> Vec<Value> {
        let mut r = Reader::default();
        r.push(s.as_bytes());
        r.push(b"\r\n");
        let Ok(Some(Answer::Data(v))) = r.take() else { panic!("{s}") };
        v
    }
    fn structure(s: &str) -> Parts {
        parts(said(&format!("* 1 FETCH (UID 1 BODYSTRUCTURE {s})"))[2].after("BODYSTRUCTURE"), &pages)
    }

    #[test]
    fn a_letter_in_the_list() {
        let v = said(
            r#"* 4 FETCH (UID 4 FLAGS (\Recent) INTERNALDATE "27-Dec-2026 05:00:18 +0100" RFC822.SIZE 15630 ENVELOPE ("Sun, 27 Dec 2026 04:00:18 +0000" "=?UTF-8?Q?Re=3A_plans_?= =?UTF-8?Q?corrig=C3=A9s?=" (("'Noa Exemple'" NIL "noa" "exemple.test")) NIL NIL NIL NIL NIL NIL "<piece-1@exemple.test>"))"#,
        );
        let l = letter(&v[2], &pages).unwrap();
        let at = Date::new(2026, 12, 27).at(4 * 60) + 18;
        assert_eq!(l, Letter { uid: 4, from: "Noa Exemple".into(), address: "noa@exemple.test".into(), subject: "Re: plans corrigés".into(), at, seen: false, id: "<piece-1@exemple.test>".into() });
        // Nobody and nothing.
        let v = said(
            r#"* 7 FETCH (FLAGS (\Seen) UID 7 INTERNALDATE "hier" ENVELOPE (NIL NIL ((NIL NIL "MISSING_MAILBOX" "MISSING_DOMAIN")) ((NIL NIL "amis" NIL)(NIL NIL "ada" "exemple.test")) NIL NIL NIL NIL NIL NIL))"#,
        );
        assert_eq!(letter(&v[2], &pages).unwrap(), Letter { uid: 7, address: "ada@exemple.test".into(), seen: true, ..Default::default() });
        assert_eq!(letter(&said("* 7 FETCH (FLAGS (x))")[2], &pages), None);
    }
    #[test]
    fn times() {
        let base = Date::new(2026, 12, 25).at(6 * 60) + 18;
        assert_eq!(time("25-Dec-2026 06:00:18 +0000"), Some(base));
        assert_eq!(time(" 5-Dec-2026 06:00:18 -0130"), Some(base - 20 * 86400 + 5400));
        for bad in ["", "25-Dec-2026", "25-Foo-2026 06:00:18 +0000", "25-Dec-2026 06:00 +0000", "99-Dec-2026 06:00:18 +0000", "25-Dec-2026 06:00:99999999999 +0000"] {
            assert_eq!(time(bad), None, "{bad}");
        }
    }
    #[test]
    fn a_plain_letter() {
        let p = structure(r#"("text" "plain" ("charset" "windows-1252") NIL NIL "8bit" 103 6 NIL NIL NIL NIL)"#);
        assert_eq!(p.text, [Part { number: "1".into(), kind: "text/plain".into(), charset: "windows-1252".into(), wrapping: "8bit".into(), size: 103, ..Default::default() }]);
        assert!(p.files.is_empty());
    }
    #[test]
    fn a_letter_with_files() {
        let p = structure(
            r#"((("text" "plain" ("charset" "utf-8" "format" "flowed") NIL NIL "8bit" 206 9 NIL NIL NIL NIL)("text" "html" ("charset" "utf-8") NIL NIL "8bit" 39 0 NIL NIL NIL NIL) "alternative" ("boundary" "dedans") NIL NIL NIL)("application" "pdf" ("name*" "utf-8''plans%20cabane%20%C3%A9t%C3%A9.pdf") NIL NIL "base64" 14034 NIL ("attachment" ("filename*" "utf-8''plans%20cabane%20%C3%A9t%C3%A9.pdf")) NIL NIL)("image" "png" ("name" "=?UTF-8?Q?fen=C3=AAtre.png?=") NIL NIL "base64" 274 NIL ("inline" NIL) NIL NIL) "mixed" ("boundary" "dehors") NIL NIL NIL)"#,
        );
        assert_eq!(p.text.iter().map(|t| (t.number.as_str(), t.flowed)).collect::<Vec<_>>(), [("1.1", true)]);
        assert_eq!(p.files.iter().map(|t| (t.number.as_str(), t.name.as_str(), t.size)).collect::<Vec<_>>(), [("2", "plans cabane été.pdf", 14034), ("3", "fenêtre.png", 274)]);
    }
    #[test]
    fn a_page_where_the_text_says_nothing() {
        let page = |plain: u32| {
            structure(&format!(
                r#"(("text" "plain" ("charset" "utf-8") NIL NIL "7bit" {plain} 1 NIL NIL NIL NIL)(("text" "html" ("charset" "utf-8") NIL NIL "7bit" 900 20 NIL NIL NIL NIL)("image" "gif" ("name" "a.gif") "<a>" NIL "base64" 99 NIL NIL NIL NIL) "related" NIL NIL NIL) "alternative" NIL NIL NIL)"#
            ))
        };
        assert_eq!(page(2).text[0].number, "2.1");
        assert_eq!(page(200).text[0].number, "1");
        assert_eq!(page(200).files.len(), 1);
    }
    #[test]
    fn a_letter_in_a_letter() {
        let p = structure(
            r#"(("text" "plain" ("charset" "us-ascii") NIL NIL "7bit" 22 0 NIL NIL NIL NIL)("message" "rfc822" NIL NIL NIL "7bit" 294 ("Mon, 28 Dec 2026 00:26:58 +0000" "Horaires d'hiver" NIL NIL NIL NIL NIL NIL NIL NIL) (("text" "plain" ("charset" "us-ascii") NIL NIL "7bit" 21 0 NIL NIL NIL NIL)("text" "html" NIL NIL NIL "7bit" 28 0 NIL NIL NIL NIL) "alternative" ("boundary" "yy") NIL NIL NIL) 15 NIL NIL NIL NIL)("text" "calendar" ("charset" "utf-8") NIL NIL "7bit" 21 0 NIL NIL NIL NIL)("application" "octet-stream" NIL NIL NIL "base64" 9 NIL NIL NIL NIL) "mixed" ("boundary" "xx") NIL NIL NIL)"#,
        );
        assert_eq!(p.text.len(), 1);
        assert_eq!(p.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Horaires d'hiver.eml", "application.octet-stream"]);
    }
    #[test]
    fn who_runs_what() {
        let host = |a: &str| service(a).map(|s| s.host);
        assert_eq!(host("Ada@Gmail.com"), Some("imap.gmail.com"));
        assert_eq!(host("ada@yahoo.fr"), Some("imap.mail.yahoo.com"));
        assert_eq!(host("ada@hotmail.fr"), Some(""));
        assert_eq!((host("ada@exemple.test"), host("ada@notgmail.com"), host("ada@")), (None, None, None));
        assert_eq!(taken_by(&["aspmx.l.google.com.".into()]).map(|s| s.name), Some("Gmail"));
        assert_eq!(taken_by(&["mx4.mail.ovh.net".into()]).map(|s| s.host), Some("ssl0.ovh.net"));
        assert_eq!(taken_by(&["exemple-test.mail.protection.outlook.com".into()]).map(|s| s.name), Some("Outlook"));
        assert_eq!(taken_by(&["mx.exemple.test".into()]), None);
        assert_eq!(at_host("IMAP.gmail.com").map(|s| s.name), Some("Gmail"));
        assert_eq!(at_host(""), None);
    }
    #[test]
    fn how_to_sign_in() {
        assert_eq!(server(" IMAP.exemple.test "), Some(("imap.exemple.test".into(), 993)));
        assert_eq!(server("exemple.test:1993"), Some(("exemple.test".into(), 1993)));
        for bad in ["", "a b", "https://exemple.test", "exemple.test:", "exemple.test:0", "exemple.test:99999", ".test", "a@b.test"] {
            assert_eq!(server(bad), None, "{bad}");
        }
        assert_eq!(users("ada@icloud.com", "", "imap.mail.me.com"), ["ada", "ada@icloud.com"]);
        assert_eq!(users(" ada@exemple.test", "", "imap.exemple.test"), ["ada@exemple.test"]);
        assert_eq!(users("ada@icloud.com", " lovelace ", "imap.mail.me.com"), ["lovelace"]);
    }
    #[test]
    fn passwords_with_gaps() {
        assert_eq!(closed_up("abcd efgh ijkl mnop").as_deref(), Some("abcdefghijklmnop"));
        assert_eq!(closed_up(" abcd\u{a0}efgh\u{a0}ijkl\u{a0}mnop\n").as_deref(), Some("abcdefghijklmnop"));
        for own in ["abcdefghijklmnop", "abcd-efgh-ijkl-mnop", "four words pass word", "a horse and a nail", "", "abcd efgh ijkl mnöp"] {
            assert_eq!(closed_up(own), None, "{own}");
        }
    }
    #[test]
    fn answers() {
        assert_eq!(reply("Plans"), "Re: Plans");
        assert_eq!(reply(""), "Re: ");
        assert_eq!(reply("Été"), "Re: Été");
        for s in ["Re: Plans", "RE: Plans", "re : Plans"] {
            assert_eq!(reply(s), s);
        }
    }
    #[test]
    fn addresses() {
        assert_eq!(domain(" ada@exemple.test "), Some("exemple.test"));
        assert_eq!(domain("ada.b+c@mail.exemple.test"), Some("mail.exemple.test"));
        for bad in ["ada", "@exemple.test", "ada@", "ada@test", "ada@.test", "ada@exemple.", "a b@exemple.test", "Ada <ada@exemple.test>", "ada@exemple.test/x", "a@b.test, c@d.test"] {
            assert_eq!(domain(bad), None, "{bad}");
        }
    }
    #[test]
    fn folders() {
        let all: Vec<_> =
            [r#"* LIST (\HasNoChildren) "/" "INBOX""#, r#"* LIST (\HasNoChildren \All) "/" "[Gmail]/Tous les messages""#, r#"* LIST (\HasNoChildren \Trash) "/" "[Gmail]/Corbeille""#].map(said).into();
        assert_eq!(folder(&all, Place::Bin).unwrap().text(), "[Gmail]/Corbeille");
        assert_eq!(folder(&all, Place::Archive).unwrap().text(), "[Gmail]/Tous les messages");
        let all: Vec<_> = [r#"* LIST () "." INBOX"#, r#"* LIST (\Marked) "." INBOX.Trash"#].map(said).into();
        assert_eq!(folder(&all, Place::Bin).unwrap().text(), "INBOX.Trash");
        assert_eq!(folder(&all, Place::Archive), None);
        assert_eq!(folder(&[vec![Value::Nil]], Place::Bin), None);
    }
}
