//! Letters as something to read: a page made for the web becomes lines of text, and what leads somewhere is a link.
use crate::mime::turns;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub text: String,
    /// From which character to which there is an address behind the text.
    pub links: Vec<(usize, usize, String)>,
    /// How many times over somebody else is quoted here.
    pub quoted: usize,
    pub head: bool,
}

/// More than this nobody reads in a small window.
const MOST: usize = 2000;
/// A longer address is only shown in part.
const LONG: usize = 48;

fn web(s: &str) -> bool {
    let starts = |p: &str| s.get(..p.len()).is_some_and(|b| b.eq_ignore_ascii_case(p));
    starts("https://") || starts("http://")
}
/// An address as a page gives it, if it leads to the web. As a browser does it: line ends in it do not count, and spaces
/// are only allowed behind the name of the site.
fn given(url: &str) -> Option<String> {
    let url: String = url.trim().chars().filter(|c| !matches!(c, '\n' | '\r' | '\t')).collect();
    let odd = |c: char| c.is_whitespace() || c.is_control() || turns(c);
    let name = site(&url);
    let good = web(&url) && !name.is_empty() && !name.contains(odd);
    let coded = |c: char| c.to_string().bytes().map(|b| format!("%{b:02X}")).collect();
    good.then(|| url.chars().map(|c| if odd(c) { coded(c) } else { c.to_string() }).collect())
}
/// Where an address leads, without the rest of it: `example.org`.
pub fn site(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |u| u.1);
    let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    let host = host.rsplit('@').next().unwrap_or(host);
    host.strip_prefix("www.").unwrap_or(host)
}
fn shorter(url: &str) -> String {
    if url.chars().count() <= LONG {
        return url.into();
    }
    let rest = url.split_once("://").map_or(url, |u| u.1);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    rest.chars().take(LONG - 8).chain(['…']).collect()
}

/// The lines of a letter that is plain text. `flowed`: a space at the end of a line says that it goes on; `no_space`:
/// and that it is not part of the text.
pub fn plain(text: &str, flowed: bool, no_space: bool) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    // A line that goes on, and how often it is quoted.
    let mut open: Option<(String, usize)> = None;
    for l in text.lines().take(MOST) {
        let mut rest = l;
        let mut quoted = 0;
        while let Some(r) = rest.strip_prefix('>').or_else(|| (quoted > 0).then(|| rest.strip_prefix(" >")).flatten()) {
            (rest, quoted) = (r, quoted + 1);
        }
        if flowed || quoted > 0 {
            rest = rest.strip_prefix(' ').unwrap_or(rest);
        }
        let mut l = match open.take() {
            Some((o, q)) if q == quoted && rest != "-- " => o + rest,
            Some((o, q)) => {
                put(&mut out, &o, q);
                rest.into()
            }
            None => rest.into(),
        };
        if flowed && rest.ends_with(' ') && rest != "-- " {
            if no_space {
                l.pop();
            }
            open = Some((l, quoted));
        } else {
            put(&mut out, &l, quoted);
        }
    }
    if let Some((o, q)) = open {
        put(&mut out, &o, q);
    }
    trim(out)
}
fn put(out: &mut Vec<Line>, text: &str, quoted: usize) {
    let text: String = text.trim_end().chars().filter(|c| !turns(*c) && (*c == '\t' || !c.is_control())).collect();
    let mut l = Line { quoted, ..Default::default() };
    let mut n = 0;
    for (i, word) in text.split(' ').enumerate() {
        if i > 0 {
            l.text.push(' ');
            n += 1;
        }
        let (before, url, after) = address(word);
        let shown = shorter(url);
        for (s, link) in [(before, false), (&*shown, true), (after, false)] {
            let len = s.chars().count();
            if link && len > 0 {
                l.links.push((n, n + len, url.into()));
            }
            l.text.push_str(s);
            n += len;
        }
    }
    out.push(l);
}
/// An address of the web in a word, and what is before and after it.
fn address(word: &str) -> (&str, &str, &str) {
    let Some(from) = ["https://", "http://"].iter().filter_map(|p| word.find(p)).min() else { return (word, "", "") };
    let mut to = word[from..].find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '»' | '“' | '”')).map_or(word.len(), |i| from + i);
    // What ends the sentence is not part of it, nor is what closes a bracket that was open before.
    while let Some(c) = word[from..to].chars().next_back() {
        let url = &word[from..to];
        let odd = |open: char| url.matches(c).count() > url.matches(open).count();
        if !(matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '’' | '*' | '_') || c == ')' && odd('(') || c == ']' && odd('[')) {
            break;
        }
        to -= c.len_utf8();
    }
    if site(&word[from..to]).is_empty() {
        return (word, "", "");
    }
    (&word[..from], &word[from..to], &word[to..])
}
/// The addresses of the web in a text: from which character to which, and where they lead.
pub fn links(text: &str) -> Vec<(usize, usize, String)> {
    let (mut out, mut n) = (vec![], 0);
    for word in text.split_inclusive(char::is_whitespace) {
        let (before, url, _) = address(word);
        if !url.is_empty() {
            let from = n + before.chars().count();
            out.push((from, from + url.chars().count(), url.into()));
        }
        n += word.chars().count();
    }
    out
}
/// Without empty lines at both ends, and never with two of them in a row.
fn trim(v: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    for l in v {
        if !l.text.trim().is_empty() || out.last().is_some_and(|o| !o.text.is_empty()) {
            let empty = l.text.trim().is_empty();
            out.push(if empty { Line { quoted: l.quoted, ..Default::default() } } else { l });
        }
    }
    while out.last().is_some_and(|o| o.text.is_empty()) {
        out.pop();
    }
    out
}

/// What a page is written down into.
#[derive(Default)]
struct Pen {
    out: Vec<Line>,
    now: Line,
    /// Characters in this line.
    n: usize,
    space: bool,
    /// An empty line comes before what follows.
    gap: bool,
    pre: usize,
    /// Where the link that is open began in this line.
    link: Option<(usize, String)>,
    /// The lists that are open: numbered ones know how far they are.
    lists: Vec<Option<u32>>,
    sign: Option<String>,
    quoted: usize,
    head: bool,
}
impl Pen {
    fn write(&mut self, s: &str) {
        for c in s.chars() {
            if self.pre > 0 && c == '\n' {
                self.end(true);
            } else if c.is_whitespace() || c.is_control() {
                self.space |= self.n > 0;
                if self.pre > 0 && self.n == 0 && c == ' ' {
                    self.put(c);
                }
            // Characters without a width only fill up the preview of a letter.
            } else if matches!(c, '\u{200b}' | '\u{ad}' | '\u{34f}' | '\u{2060}' | '\u{180e}') || turns(c) || matches!(c, '\u{200c}' | '\u{200d}') && (self.space || self.n == 0) {
            } else {
                self.put(c);
            }
        }
    }
    fn put(&mut self, c: char) {
        if self.out.len() >= MOST {
            return;
        }
        if self.n == 0 {
            if std::mem::take(&mut self.gap) && self.out.last().is_some_and(|l| !l.text.is_empty()) {
                self.out.push(Line { quoted: self.quoted.min(self.out.last().map_or(0, |l| l.quoted)), ..Default::default() });
            }
            (self.now.quoted, self.now.head) = (self.quoted, self.head);
            if let Some(s) = self.sign.take() {
                self.n = s.chars().count();
                self.now.text = s;
            }
            if let Some(l) = &mut self.link {
                l.0 = self.n;
            }
        } else if self.space {
            self.now.text.push(' ');
            self.n += 1;
            // A link does not begin with the space before it.
            if let Some(l) = self.link.as_mut().filter(|l| l.0 + 1 == self.n) {
                l.0 = self.n;
            }
        }
        self.space = false;
        self.now.text.push(c);
        self.n += 1;
    }
    fn close(&mut self) {
        if let Some((from, url)) = &self.link {
            if self.n > *from {
                self.now.links.push((*from, self.n, url.clone()));
            }
        }
    }
    /// The end of a line. `forced`: also if there is nothing in it.
    fn end(&mut self, forced: bool) {
        self.close();
        if let Some(l) = &mut self.link {
            l.0 = 0;
        }
        self.space = false;
        if self.n > 0 {
            self.out.push(std::mem::take(&mut self.now));
        } else if forced && self.out.last().is_some_and(|l| !l.text.is_empty()) {
            self.gap = true;
        }
        self.n = 0;
    }
    fn block(&mut self) {
        self.end(false);
        self.gap = true;
    }
    fn tag(&mut self, name: &str, open: bool, t: &Tag) {
        match name {
            "br" => self.end(true),
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.block();
                self.head = open && name != "p" && matches!(name, "h1" | "h2" | "h3");
            }
            "ul" | "ol" => {
                self.block();
                // Lists in a list stay close to it.
                self.gap = self.lists.len() <= !open as usize;
                if open {
                    self.lists.push((name == "ol").then_some(0));
                } else {
                    self.lists.pop();
                }
            }
            "li" => {
                self.end(false);
                self.sign = open.then(|| {
                    let deep = "   ".repeat(self.lists.len().saturating_sub(1).min(6));
                    match self.lists.last_mut() {
                        Some(Some(n)) => {
                            *n += 1;
                            format!("{deep}{n}. ")
                        }
                        _ => format!("{deep}• "),
                    }
                });
            }
            "blockquote" => {
                self.block();
                self.quoted = if open { self.quoted + 1 } else { self.quoted.saturating_sub(1) };
            }
            "pre" => {
                self.block();
                self.pre = if open { self.pre + 1 } else { self.pre.saturating_sub(1) };
            }
            "hr" | "table" => self.block(),
            "td" | "th" => self.space |= self.n > 0,
            "div" | "tr" | "section" | "article" | "header" | "footer" | "center" | "address" | "dl" | "dt" | "dd" | "form" | "body" | "main" | "aside" | "figure" | "figcaption" | "title" => {
                self.end(false)
            }
            "a" => {
                self.close();
                let to = open.then(|| t.get("href")).flatten().and_then(|u| given(&u));
                self.link = to.map(|u| (self.n, u));
            }
            // A button is often nothing but a picture.
            "img" if self.link.is_some() => {
                if let Some(alt) = t.get("alt").filter(|a| !a.trim().is_empty()) {
                    self.space |= self.n > 0;
                    self.write(&alt);
                    self.space = true;
                }
            }
            _ => {}
        }
    }
}

/// What stands between `<` and `>`, behind the name.
struct Tag<'a>(&'a str);
impl Tag<'_> {
    fn get(&self, name: &str) -> Option<String> {
        let mut rest = self.0;
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
            if rest.is_empty() {
                return None;
            }
            let end = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
            let key = &rest[..end];
            rest = rest[end..].trim_start();
            let mut value = "";
            if let Some(r) = rest.strip_prefix('=') {
                let r = r.trim_start();
                (value, rest) = match r.chars().next() {
                    Some(q @ ('"' | '\'')) => r[1..].split_once(q).unwrap_or((&r[1..], "")),
                    _ => r.split_at(r.find(char::is_whitespace).unwrap_or(r.len())),
                };
            }
            if key.eq_ignore_ascii_case(name) {
                return Some(entities(value));
            }
        }
    }
    fn hidden(&self) -> bool {
        self.get("hidden").is_some()
            || self.get("style").is_some_and(|s| {
                let s: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
                s.contains("display:none") || s.contains("visibility:hidden")
            })
    }
}
/// The end of a tag: a `>` between quotes is not one.
fn closing(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.bytes().enumerate() {
        match (quote, c) {
            (Some(q), _) if q == c => quote = None,
            (Some(_), _) => {}
            // Only what follows a = is quoted.
            (None, b'"' | b'\'') if s[..i].trim_end().ends_with('=') => quote = Some(c),
            (None, b'>') => return Some(i),
            _ => {}
        }
    }
    None
}
/// These have no end.
const ALONE: [&str; 12] = ["br", "img", "hr", "input", "meta", "link", "area", "base", "col", "source", "wbr", "embed"];

/// The lines of a letter that is a page.
pub fn page(html: &str) -> Vec<Line> {
    let mut pen = Pen::default();
    let mut rest = html;
    // What is not shown, and how deep in it we are.
    let mut skip: Option<(String, usize)> = None;
    while let Some(i) = rest.find('<') {
        if skip.is_none() {
            pen.write(&entities(&rest[..i]));
        }
        rest = &rest[i + 1..];
        if let Some(r) = rest.strip_prefix("!--") {
            rest = r.find("-->").map_or("", |i| &r[i + 3..]);
            continue;
        }
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            if skip.is_none() {
                pen.write("<");
            }
            continue;
        }
        let Some(end) = closing(rest) else { return trim(finish(pen)) };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        let (open, tag) = tag.strip_prefix('/').map_or((true, tag), |t| (false, t));
        let n = tag.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, ':' | '-'))).unwrap_or(tag.len());
        let (name, tag) = (tag[..n].to_ascii_lowercase(), Tag(&tag[n..]));
        if let Some((what, deep)) = &mut skip {
            if name == *what {
                *deep = if open { *deep + 1 } else { *deep - 1 };
                if *deep == 0 {
                    skip = None;
                }
            }
            continue;
        }
        if open && matches!(name.as_str(), "script" | "style" | "title" | "template" | "noscript") {
            // In these a < means nothing.
            let close = format!("</{name}");
            let at = rest.as_bytes().windows(close.len()).position(|w| w.eq_ignore_ascii_case(close.as_bytes()));
            rest = at.map_or("", |i| &rest[i..]);
            continue;
        }
        if open && !ALONE.contains(&name.as_str()) && tag.hidden() {
            skip = Some((name, 1));
            continue;
        }
        pen.tag(&name, open, &tag);
    }
    if skip.is_none() {
        pen.write(&entities(rest));
    }
    trim(finish(pen))
}
fn finish(mut pen: Pen) -> Vec<Line> {
    pen.end(false);
    pen.out
}

/// Signs that a page writes as names, from the no-break space on in the order of Latin-1.
const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
const NAMED: [(&str, char); 44] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("euro", '€'),
    ("hellip", '…'),
    ("rsquo", '’'),
    ("lsquo", '‘'),
    ("sbquo", '‚'),
    ("rdquo", '”'),
    ("ldquo", '“'),
    ("bdquo", '„'),
    ("lsaquo", '‹'),
    ("rsaquo", '›'),
    ("ndash", '–'),
    ("mdash", '—'),
    ("bull", '•'),
    ("trade", '™'),
    ("OElig", 'Œ'),
    ("oelig", 'œ'),
    ("Scaron", 'Š'),
    ("scaron", 'š'),
    ("Yuml", 'Ÿ'),
    ("circ", 'ˆ'),
    ("tilde", '˜'),
    ("dagger", '†'),
    ("Dagger", '‡'),
    ("permil", '‰'),
    ("ensp", ' '),
    ("emsp", ' '),
    ("thinsp", ' '),
    ("zwnj", '\u{200c}'),
    ("zwj", '\u{200d}'),
    ("lrm", '\u{200e}'),
    ("rlm", '\u{200f}'),
    ("larr", '←'),
    ("uarr", '↑'),
    ("rarr", '→'),
    ("darr", '↓'),
    ("harr", '↔'),
    ("minus", '−'),
    ("hearts", '♥'),
    ("check", '✓'),
];
fn entity(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let n = match n.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => n.parse().ok()?,
        };
        // Numbers from an alphabet of Windows are common, though wrong.
        const WINDOWS: &str = "€ ‚ƒ„…†‡ˆ‰Š‹Œ Ž  ‘’“”•–—˜™š›œ žŸ";
        return match n {
            0x80..=0x9f => WINDOWS.chars().nth(n as usize - 0x80),
            0 => None,
            n => char::from_u32(n),
        };
    }
    let latin = || LATIN.split(' ').position(|n| n == name).and_then(|i| char::from_u32(160 + i as u32));
    NAMED.iter().find(|n| n.0 == name).map(|n| n.1).or_else(latin)
}
fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let n = rest.bytes().take(12).take_while(|c| c.is_ascii_alphanumeric() || *c == b'#').count();
        match entity(&rest[..n]) {
            // Some leave out the end of it. In an address `&copy=1` is something else.
            Some(c) if rest[n..].starts_with(';') => {
                out.push(c);
                rest = &rest[n + 1..];
            }
            Some(c) if !rest[n..].starts_with('=') => {
                out.push(c);
                rest = &rest[n..];
            }
            _ => out.push('&'),
        }
    }
    out + rest
}

/// All of it as text, to be copied.
pub fn joined(lines: &[Line]) -> String {
    lines.iter().map(|l| format!("{}{}", "> ".repeat(l.quoted), l.text)).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn texts(v: &[Line]) -> Vec<&str> {
        v.iter().map(|l| l.text.as_str()).collect()
    }
    /// What the links of a line are on, and where they lead.
    fn links(l: &Line) -> Vec<(String, &str)> {
        l.links.iter().map(|(a, b, u)| (l.text.chars().skip(*a).take(b - a).collect(), u.as_str())).collect()
    }

    #[test]
    fn plain_text() {
        let v = plain("\n\nBonjour,\n\n\n\nVoir (https://exemple.test/plan_(1)?a=1&b=2), puis\r\n<http://b.test>.  \nhttp:// et https://. rien\n\n", false, false);
        assert_eq!(texts(&v), ["Bonjour,", "", "Voir (https://exemple.test/plan_(1)?a=1&b=2), puis", "<http://b.test>.", "http:// et https://. rien"]);
        assert_eq!(links(&v[2]), [("https://exemple.test/plan_(1)?a=1&b=2".into(), "https://exemple.test/plan_(1)?a=1&b=2")]);
        assert_eq!(links(&v[3]), [("http://b.test".into(), "http://b.test")]);
        assert!(v[4].links.is_empty());
    }
    #[test]
    fn long_addresses_are_short() {
        let url = format!("https://www.clic.exemple.test/ls/click?upn={}", "x".repeat(300));
        let v = plain(&format!("é : {url}"), false, false);
        assert_eq!(v[0].text, "é : clic.exemple.test/ls/click?upn=xxxxxxxxx…");
        assert_eq!(links(&v[0])[0].1, url);
        assert_eq!(links(&v[0])[0].0, v[0].text[5..]);
    }
    #[test]
    fn links_in_a_message() {
        let at = |s: &str| -> Vec<String> {
            let all: Vec<char> = s.chars().collect();
            let same = |(a, b, url): (usize, usize, String)| {
                assert_eq!(all[a..b].iter().collect::<String>(), url);
                url
            };
            super::links(s).into_iter().map(same).collect()
        };
        assert_eq!(at("Your parcel:\nhttps://a.test/x?y=1. See (https://b.test)!"), ["https://a.test/x?y=1", "https://b.test"]);
        assert_eq!(at("déjà https://a.test"), ["https://a.test"]);
        assert!(at("no link, a.test, http:// ").is_empty());
    }
    #[test]
    fn quotes_and_flowing_lines() {
        let v = plain("Les plans sont joints, \nce qui laisse \nla place.\n\n> On garde \n> le toit ?\n>> Oui.\n> > Non.\n-- \nNoa\n", true, false);
        assert_eq!(texts(&v), ["Les plans sont joints, ce qui laisse la place.", "", "On garde le toit ?", "Oui.", "Non.", "--", "Noa"]);
        assert_eq!(v.iter().map(|l| l.quoted).collect::<Vec<_>>(), [0, 0, 1, 2, 2, 0, 0]);
        assert_eq!(texts(&plain("東 \n京", true, true)), ["東京"]);
        assert_eq!(joined(&v[2..4]), "> On garde le toit ?\n> > Oui.");
    }
    const LETTER: &str = r#"<!doctype html><html><head><title>Gazette</title><style>.a{color:red} p > b {x:y}</style></head>
<body><!-- un commentaire <p>caché</p> --><div style="display:none;max-height:0">Aperçu <div>caché</div> de la lettre</div>
<table><tr><td><img src="https://jardin.test/pixel.gif?u=ada" width=1 height=1 alt=""></td></tr>
<tr><td><h1>Les semis de janvier</h1><p>Il fait froid, mais la serre se&nbsp;réveille&nbsp;:</p>
<ul><li>poireaux d&rsquo;été</li><li>laitues &amp; radis<ol><li>un</li><li>deux</li></ol></li><li>f&egrave;ves (&#8364;&nbsp;3,20)</li></ul>
<p>Lire la suite sur <a href="https://jardin.test/semis?utm_source=lettre&amp;b=2">notre  site</a>.<br>À la semaine prochaine&hellip;</p>
<script>alert("<b>non</b>")</script></td></tr></table></body></html>"#;
    #[test]
    fn a_page() {
        let v = page(LETTER);
        assert_eq!(
            texts(&v),
            [
                "Les semis de janvier",
                "",
                "Il fait froid, mais la serre se réveille :",
                "",
                "• poireaux d’été",
                "• laitues & radis",
                "   1. un",
                "   2. deux",
                "• fèves (€ 3,20)",
                "",
                "Lire la suite sur notre site.",
                "À la semaine prochaine…"
            ]
        );
        assert_eq!(v.iter().map(|l| l.head).filter(|h| *h).count(), 1);
        assert_eq!(links(&v[10]), [("notre site".into(), "https://jardin.test/semis?utm_source=lettre&b=2")]);
    }
    #[test]
    fn links_in_pages() {
        let v = page(
            r#"a <a href="javascript:x()">b</a> <a href='https://x.test'> <img src=x alt="Voir la commande"> </a>c<a href=https://y.test/?a>d<br>e</a> <a href="https://z.test"><img src="z.png"></a>"#,
        );
        assert_eq!(texts(&v), ["a b Voir la commande cd", "e"]);
        assert_eq!(links(&v[0]), [("Voir la commande".into(), "https://x.test"), ("d".into(), "https://y.test/?a")]);
        assert_eq!(links(&v[1]), [("e".into(), "https://y.test/?a")]);
        let v = page("<a href=' HTTPS://x.test/a b\n/c\u{202e}'>a</a> <a href='https://x. test/'>b</a> <a href='https://u@\u{202e}x.test'>c</a>");
        assert_eq!(links(&v[0]), [("a".into(), "HTTPS://x.test/a%20b/c%E2%80%AE")]);
    }
    #[test]
    fn quoted_pages() {
        let v = page("<div>Oui.</div><blockquote><p>Tu viens ?</p><blockquote>Où ?</blockquote></blockquote><pre>un\n  deux\n\ntrois</pre>");
        assert_eq!(texts(&v), ["Oui.", "", "Tu viens ?", "", "Où ?", "", "un", "  deux", "", "trois"]);
        assert_eq!(v.iter().map(|l| l.quoted).collect::<Vec<_>>(), [0, 0, 1, 1, 2, 0, 0, 0, 0, 0]);
    }
    #[test]
    fn odd_pages() {
        assert_eq!(texts(&page("a < b, 1<2 &lt;p&gt; & &amp &copy=1 &nope; &#x41;&#146;&#0;")), ["a < b, 1<2 <p> & & &copy=1 &nope; A’&#0;"]);
        assert_eq!(texts(&page("un <b title=\"a > b\">deux</b> <i")), ["un deux"]);
        assert_eq!(texts(&page("fin <style>p{}")), ["fin"]);
        assert_eq!(texts(&page("<p>a&nbsp;&zwnj;&nbsp;&#847;&zwnj; &nbsp;b</p>👨‍👩‍👧")), ["a b", "", "👨‍👩‍👧"]);
        assert!(page("").is_empty() && plain("", true, true).is_empty() && page("<div hidden>x").is_empty());
    }
    #[test]
    fn nothing_takes_long() {
        let t = std::time::Instant::now();
        for s in ["<", "<a ", "<a \"", "<a href=\"", "&", "<!--", "<div style=\"display:none\">", "<ul><li>", "&#", "<style>", "https://", "(((("] {
            let s = s.repeat(200_000 / s.len());
            let _ = (page(&s), plain(&s, true, true));
        }
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }
    #[test]
    fn where_links_lead() {
        for (url, to) in [("https://www.exemple.test/a?b", "exemple.test"), ("https://banque.test@voleur.test/", "voleur.test"), ("http://a.test:80", "a.test:80"), ("a.test", "a.test")] {
            assert_eq!(site(url), to);
        }
    }
}
