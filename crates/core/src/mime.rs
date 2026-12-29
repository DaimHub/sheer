//! How letters are packed: words in their headers, what their parts are wrapped in, and the letters of other alphabets.

/// Turns text of a code page of Windows into ours. `None`: there is no such page.
pub type Pages<'a> = &'a dyn Fn(u32, &[u8]) -> Option<String>;

/// Western Europe, and what a letter is written in that does not say so.
const WEST: u32 = 1252;

/// The code page of an alphabet, by the name it has in letters.
fn page(name: &str) -> Option<u32> {
    let n: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    let after = |s: &str| n.strip_prefix(s)?.parse::<u32>().ok();
    Some(match n.as_str() {
        // Quotes and the euro of Windows are found in letters that promise there are none.
        "iso88591" | "latin1" | "l1" => WEST,
        "iso88598i" => 38598,
        "koi8r" => 20866,
        "koi8u" => 21866,
        "gb2312" | "gb231280" | "gbk" | "xgbk" => 936,
        "hzgb2312" => 52936,
        "gb18030" => 54936,
        "big5" | "big5hkscs" => 950,
        "shiftjis" | "sjis" | "xsjis" | "windows31j" | "ms932" => 932,
        "eucjp" | "xeucjp" => 51932,
        "iso2022jp" => 50220,
        "iso2022kr" => 50225,
        "euckr" | "ksc56011987" | "ksc5601" | "uhc" => 949,
        "tis620" => 874,
        "utf7" => 65000,
        "macintosh" | "xmacroman" => 10000,
        _ => match after("iso8859") {
            Some(part @ (2..=9 | 13 | 15)) => 28590 + part,
            _ => after("windows").or(after("cp")).or(after("ibm")).filter(|p| (400..=1258).contains(p))?,
        },
    })
}

/// The text in these bytes, which are said to be in this alphabet.
pub fn text(b: &[u8], charset: &str, pages: Pages) -> String {
    let utf8 = charset.trim().eq_ignore_ascii_case("utf-8") || charset.trim().eq_ignore_ascii_case("utf8");
    if utf8 {
        return String::from_utf8_lossy(b).into_owned();
    }
    if let Some(t) = page(charset).and_then(|p| pages(p, b)) {
        return t;
    }
    match std::str::from_utf8(b) {
        Ok(t) => t.into(),
        Err(_) => pages(WEST, b).unwrap_or_else(|| String::from_utf8_lossy(b).into_owned()),
    }
}

/// Without what would only garble it: control characters, and those that turn the direction of writing around.
pub fn clean(s: &str) -> String {
    let mut out = String::new();
    for w in s.split(|c: char| c.is_whitespace() || c.is_control()) {
        let w: String = w.chars().filter(|c| !turns(*c)).collect();
        if !w.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&w);
        }
    }
    out
}
/// A name such as `invoice[turn]fdp.exe` would be read as `invoiceexe.pdf`.
pub fn turns(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{feff}')
}

/// A header as people read it: `=?utf-8?Q?=C3=A9t=C3=A9?=` is `été`.
pub fn words(b: &[u8], pages: Pages) -> String {
    let mut out = String::new();
    // What is in one alphabet is put together first: some programs cut in the middle of a character.
    let mut open: Option<(String, Vec<u8>)> = None;
    let close = |open: &mut Option<(String, Vec<u8>)>, out: &mut String| {
        if let Some((charset, bytes)) = open.take() {
            out.push_str(&text(&bytes, &charset, pages));
        }
    };
    let (mut i, mut from) = (0, 0);
    while i < b.len() {
        let Some((charset, bytes, n)) = b[i..].starts_with(b"=?").then(|| word(&b[i..])).flatten() else {
            i += 1;
            continue;
        };
        let between = &b[from..i];
        // Space between two of them only serves to break the line.
        if open.is_none() || !between.iter().all(u8::is_ascii_whitespace) {
            close(&mut open, &mut out);
            out.push_str(&text(between, "", pages));
        }
        match &mut open {
            Some(o) if o.0 == charset => o.1.extend(bytes),
            _ => {
                close(&mut open, &mut out);
                open = Some((charset, bytes));
            }
        }
        i += n;
        from = i;
    }
    close(&mut open, &mut out);
    out.push_str(&text(&b[from..], "", pages));
    clean(&out)
}
/// One `=?charset?B?…?=` at the start: its alphabet, what is in it, and how long it is.
fn word(b: &[u8]) -> Option<(String, Vec<u8>, usize)> {
    let head = b[2..].iter().take(60).position(|c| *c == b'?')? + 2;
    let charset = std::str::from_utf8(&b[2..head]).ok()?;
    // A language may follow it.
    let charset = charset.split('*').next()?.to_ascii_lowercase();
    let (kind, rest) = (b.get(head + 1)?.to_ascii_uppercase(), b.get(head + 3..)?);
    if charset.is_empty() || b.get(head + 2) != Some(&b'?') {
        return None;
    }
    let n = rest.windows(2).take(2000).position(|w| w == b"?=")?;
    let bytes = match kind {
        b'B' => base64(&rest[..n]),
        b'Q' => {
            let spaced: Vec<u8> = rest[..n].iter().map(|c| if *c == b'_' { b' ' } else { *c }).collect();
            quoted(&spaced)
        }
        _ => return None,
    };
    Some((charset, bytes, head + 3 + n + 2))
}

/// A name as it is written beside a file (RFC 2231): `utf-8''fen%C3%AAtre.png`.
pub fn percent(b: &[u8], pages: Pages) -> String {
    let mut parts = b.splitn(3, |c| *c == b'\'');
    let (Some(charset), Some(_), Some(rest)) = (parts.next(), parts.next(), parts.next()) else { return words(b, pages) };
    let hex = |c: Option<&u8>| (*c? as char).to_digit(16);
    let (mut out, mut i) = (vec![], 0);
    while i < rest.len() {
        match (rest[i], hex(rest.get(i + 1)), hex(rest.get(i + 2))) {
            (b'%', Some(h), Some(l)) => {
                out.push((h << 4 | l) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    clean(&text(&out, &String::from_utf8_lossy(charset), pages))
}

/// What was wrapped in this way.
pub fn unpack(b: &[u8], wrapping: &str) -> Vec<u8> {
    match wrapping.trim().to_ascii_lowercase().as_str() {
        "base64" => base64(b),
        "quoted-printable" => quoted(b),
        _ => b.into(),
    }
}
/// Whatever does not belong there is passed over.
pub fn base64(b: &[u8]) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (Vec::with_capacity(b.len() / 4 * 3), 0u32, 0);
    for c in b {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            // Here it ends, unless several of them have been put one behind the other.
            b'=' => {
                n = 0;
                continue;
            }
            _ => continue,
        };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}
pub fn to_base64(b: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { SIGNS[(v >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
fn quoted(b: &[u8]) -> Vec<u8> {
    let hex = |c: Option<&u8>| (*c? as char).to_digit(16);
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] != b'=' {
            out.push(b[i]);
            i += 1;
        } else if let (Some(h), Some(l)) = (hex(b.get(i + 1)), hex(b.get(i + 2))) {
            out.push((h << 4 | l) as u8);
            i += 3;
        } else {
            // At the end of a line it says that the line goes on.
            let blank = b[i + 1..].iter().take_while(|c| matches!(c, b' ' | b'\t' | b'\r')).count();
            match b.get(i + 1 + blank) {
                Some(b'\n') => i += blank + 2,
                None => break,
                _ => {
                    out.push(b'=');
                    i += 1;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Two pages are enough here.
    fn pages(page: u32, b: &[u8]) -> Option<String> {
        match page {
            1252 => Some(
                b.iter()
                    .map(|c| match c {
                        0x80 => '€',
                        0x92 => '’',
                        0x93 => '“',
                        0x94 => '”',
                        c => *c as char,
                    })
                    .collect(),
            ),
            50220 => Some(format!("[{}]", b.len())),
            _ => None,
        }
    }
    fn read(s: &str) -> String {
        words(s.as_bytes(), &pages)
    }

    #[test]
    fn headers() {
        assert_eq!(read("=?UTF-8?Q?D=C3=A9jeuner_de_jeudi?="), "Déjeuner de jeudi");
        assert_eq!(read("=?utf-8?B?8J+MsSBMZXMgc2VtaXMgZGUgamFudmllcg==?="), "🌱 Les semis de janvier");
        assert_eq!(read("=?UTF-8?Q?Re=3A_plans_de_la_cabane_=28version_?= =?UTF-8?Q?corrig=C3=A9e=29?="), "Re: plans de la cabane (version corrigée)");
        assert_eq!(read("Tr: horaires"), "Tr: horaires");
        assert_eq!(read("  un\r\n titre\tplié "), "un titre plié");
        assert_eq!(read("avant =?iso-8859-1*fr?q?=E9t=E9?= après"), "avant été après");
    }
    #[test]
    fn a_character_may_be_cut_in_two() {
        assert_eq!(read("=?UTF-8?B?VW5lIHRyw6hzIGw=?= =?UTF-8?B?b25ndWUgbGlnbmU=?= =?UTF-8?B?IHF1aSBkw6k=?= =?UTF-8?B?Ym9yZGU=?="), "Une très longue ligne qui déborde");
        // The second byte of the é is in the next word.
        let cut = format!("=?utf-8?B?{}?=\r\n =?utf-8?B?{}?=", to_base64(b"d\xc3"), to_base64(b"\xa9j\xc3\xa0"));
        assert_eq!(read(&cut), "déjà");
    }
    #[test]
    fn what_is_not_a_word_stays() {
        assert_eq!(words(b"\xe9\xe8 brut =?UTF-8?Q?=C3=A9t=C3?= =?inconnu?Q?abc?= =?UTF-8?X?rien?=", &pages), "éè brut ét\u{fffd}abc =?UTF-8?X?rien?=");
        for s in ["=?", "=?utf-8", "=?utf-8?Q", "=?utf-8?Q?", "=?utf-8?Q?abc", "=????=", "=?=?="] {
            assert_eq!(read(s), s);
        }
    }
    #[test]
    fn names_of_files() {
        assert_eq!(percent(b"utf-8''plans%20cabane%20%C3%A9t%C3%A9.pdf", &pages), "plans cabane été.pdf");
        assert_eq!(percent(b"iso-8859-1'fr'%E9t%E9%2", &pages), "été%2");
        assert_eq!(percent(b"tel quel.pdf", &pages), "tel quel.pdf");
    }
    #[test]
    fn names_do_not_turn_around() {
        assert_eq!(clean("facture\u{202e}fdp.exe\u{0}\n"), "facturefdp.exe");
    }
    #[test]
    fn alphabets() {
        assert_eq!(text(b"1\xa0240 \x80 pose comprise. L\x92\xe9quipe", "windows-1252", &pages), "1\u{a0}240 € pose comprise. L’équipe");
        assert_eq!(text(b"\x93ici\x94", "ISO-8859-1", &pages), "“ici”");
        // Not said, or not true.
        assert_eq!(text("déjà".as_bytes(), "us-ascii", &pages), "déjà");
        assert_eq!(text(b"d\xe9j\xe0", "", &pages), "déjà");
        assert_eq!(text(b"1234567", "ISO-2022-JP", &pages), "[7]");
        let all = [("iso-8859-15", 28605), ("ISO_8859-2", 28592), ("koi8-r", 20866), ("Windows-1251", 1251), ("cp1250", 1250), ("Shift_JIS", 932), ("ks_c_5601-1987", 949), ("GB18030", 54936)];
        for (name, number) in all {
            assert_eq!(page(name), Some(number), "{name}");
        }
        assert_eq!((page("us-ascii"), page("x-unknown"), page("iso-8859-99"), page("cp9")), (None, None, None, None));
    }
    #[test]
    fn wrappings() {
        for n in 0..40u8 {
            let b: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            let s = to_base64(&b);
            assert_eq!(base64(s.as_bytes()), b);
            assert_eq!(s.len() % 4, 0);
        }
        assert_eq!(to_base64(b"\0ada@localhost\0secret"), "AGFkYUBsb2NhbGhvc3QAc2VjcmV0");
        assert_eq!(unpack(b"Qm9u\r\nam91cg==", "Base64"), b"Bonjour");
        assert_eq!(unpack(b"Qm9u\r\nam9", "base64"), b"Bonjo");
        assert_eq!(unpack(b"un=20=\r\ndeux=  \r\ntrois =3D 3 = 4 =", "quoted-printable"), b"un deuxtrois = 3 = 4 ");
        assert_eq!(unpack(b"tel =3D quel", "8bit"), b"tel =3D quel");
    }
}
