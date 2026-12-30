//! The calculator inside search: `2*(3+4)`, `sqrt(2)`, `15% of 80`, `80+20%`. It remembers what it was asked.
use serde::{Deserialize, Serialize};

/// Calculations that were done, the last one first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Sums(pub Vec<Sum>);
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sum {
    pub text: String,
    pub is: f64,
}
impl Sums {
    const MOST: usize = 100;
    pub fn keep(&mut self, sum: Sum) {
        self.0.retain(|s| s.text != sum.text);
        self.0.insert(0, sum);
        self.0.truncate(Self::MOST);
    }
    /// Those with these signs in them or in their answer. Spaces do not count.
    pub fn find(&self, signs: &str) -> impl Iterator<Item = &Sum> {
        let plain = |s: &str| s.split_whitespace().collect::<String>().replace(',', ".").to_lowercase();
        let signs = plain(signs);
        self.0.iter().filter(move |s| plain(&s.text).contains(&signs) || show(s.is, false).contains(&signs))
    }
    /// What was typed as a calculation. One that begins with a sign, like `*2`, goes on with the last answer.
    pub fn read(&self, text: &str, comma: bool, points: bool) -> Option<Sum> {
        let text = text.trim().trim_start_matches('=').trim();
        if let Some(is) = eval(text, comma, points) {
            return Some(Sum { text: text.into(), is });
        }
        // A plus and many digits is a telephone number.
        let more = text.starts_with(['-', '*', '/', '^', '×', '÷', '²', '³']) || text.starts_with('+') && text.chars().filter(char::is_ascii_digit).count() < 8;
        let last = self.0.first().filter(|_| more)?;
        // The answer has a point before its decimals, whatever the user writes.
        let begun = format!("({:?})", last.is);
        let is = eval(&format!("{}{text}", if comma { begun.replace('.', ",") } else { begun }), comma, points)?;
        Some(Sum { text: format!("{}{text}", show(last.is, comma)), is })
    }
}

use crate::date::Date;

/// `comma`: the user writes decimals with one, so `1,500` is one and a half. Everybody else means fifteen hundred.
/// `points`: and thousands with points. Where they are parted by spaces, as in Polish or French, `1.500` is one and a half too.
pub fn eval(src: &str, comma: bool, points: bool) -> Option<f64> {
    work_out(src, comma, points, false)
}
/// The same where a bare number is one too, such as in front of a unit.
pub fn value(src: &str, comma: bool, points: bool) -> Option<f64> {
    work_out(src, comma, points, true)
}
fn work_out(src: &str, comma: bool, points: bool, bare: bool) -> Option<f64> {
    let s = crate::quickadd::narrow(src);
    let s = s.trim().trim_end_matches('=');
    // Names of functions and of mean the same with capitals.
    let s = s.to_lowercase();
    let s = match (comma, points) {
        (false, _) => ungroup(&s, ',', '.'),
        (true, true) => ungroup(&s, '.', ','),
        (true, false) => s,
    };
    let s = s.replace(',', ".").replace('×', "*").replace('÷', "/").replace('²', "^2").replace('³', "^3");
    let s = times(&parts(&s));
    if !s.chars().any(|c| c.is_ascii_digit() || c == 'e') && !s.contains("pi") {
        return None;
    }
    let whole: String = s.split_whitespace().collect();
    // A bare number is not a calculation, and neither is `2027-02-01`.
    if !bare && (whole == "e" || whole.parse::<f64>().is_ok()) || whole.len() == 10 && Date::parse(&whole).is_some() || !spaced(&s) {
        return None;
    }
    let mut p = P { c: whole.chars().collect(), i: 0, depth: 0 };
    let v = p.sum()?;
    (p.i == p.c.len() && v.is_finite()).then_some(v)
}

/// Between a part and the whole, `15% of 80` or `80 的 15%`, in all languages.
const OF: &[&str] =
    &["of", "de", "di", "z", "ze", "von", "van", "af", "av", "od", "no", "nuo", "din", "dari", "của", "του", "από", "от", "од", "від", "من", "از", "का", "की", "के", "এর", "ของ", "の", "的", "의"];
/// `15% of 80` → `15%*80`, also where words are not kept apart, and `%15` → `15%`, as Turkish writes it.
fn parts(s: &str) -> String {
    let number = |c: char| c.is_ascii_digit() || c == '.';
    let ends = |s: &str| s.trim_end().ends_with(|c: char| number(c) || matches!(c, '%' | ')'));
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let word = rest.find(|c: char| !c.is_alphabetic() && !joins(c)).unwrap_or(rest.len());
        let digits = rest[c.len_utf8()..].find(|c| !number(c)).map_or(rest.len(), |i| i + c.len_utf8());
        if c == '%' && digits > 1 && !ends(&out) {
            out += &rest[1..digits];
            out.push('%');
            rest = &rest[digits..];
        } else if word > 0 {
            let behind = rest[word..].trim_start().starts_with(|c: char| c.is_alphanumeric() || matches!(c, '.' | '(' | '%'));
            out += if OF.contains(&&rest[..word]) && ends(&out) && behind { "*" } else { &rest[..word] };
            rest = &rest[word..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}
/// The signs above and below the letters of Hindi, Bengali and Thai belong to the word.
fn joins(c: char) -> bool {
    matches!(c, '\u{901}'..='\u{94d}' | '\u{981}'..='\u{9cd}' | '\u{e31}'..='\u{e4e}')
}

/// `3 x 4` → `3 * 4`. Anywhere else an x is a letter.
fn times(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let near = |mut it: Box<dyn Iterator<Item = &char> + '_>| it.find(|c| !c.is_whitespace()).copied();
    let is = |i: usize| {
        let (before, after) = (near(Box::new(c[..i].iter().rev())), near(Box::new(c[i + 1..].iter())));
        // `0x10` is a number of another kind.
        let hex = i > 0 && c[i - 1] == '0' && !(i > 1 && (c[i - 2].is_ascii_digit() || c[i - 2] == '.'));
        matches!(c[i], 'x' | 'X') && !hex && before.is_some_and(|b| b.is_ascii_digit() || matches!(b, ')' | '%')) && after.is_some_and(|a| a.is_ascii_digit() || matches!(a, '(' | '.'))
    };
    (0..c.len()).map(|i| if is(i) { '*' } else { c[i] }).collect()
}

/// `5,000` → `5000`. What is not grouped in thousands stays as it is: `1,5`, `0,500`. `part` stands between the thousands,
/// `point` before the decimals.
fn ungroup(s: &str, part: char, point: char) -> String {
    let number = |c: char| c.is_ascii_digit() || matches!(c, ',' | '.');
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(number) {
        let (before, from) = rest.split_at(at);
        let (n, after) = from.split_at(from.find(|c| !number(c)).unwrap_or(from.len()));
        let whole = n.split(point).next().unwrap_or("");
        let groups: Vec<&str> = whole.split(part).collect();
        let grouped = match groups[..] {
            [first, ref more @ ..] => !more.is_empty() && (1..=3).contains(&first.len()) && !first.starts_with('0') && more.iter().all(|g| g.len() == 3),
            _ => false,
        };
        out += before;
        out += &if grouped { whole.replace(part, "") + &n[whole.len()..] } else { n.to_string() };
        rest = after;
    }
    out + rest
}

/// Between two digits a space can only part thousands: `10 000`, but not `2 3`.
fn spaced(s: &str) -> bool {
    let other = |c: char| !c.is_ascii_digit() && c != '.';
    let words: Vec<&str> = s.split_whitespace().collect();
    words.windows(2).all(|w| {
        let (a, b) = (w[0].rsplit(other).next().unwrap_or(""), w[1].split(other).next().unwrap_or(""));
        a.is_empty() || b.is_empty() || a.len() <= 3 && !a.contains('.') && b.split('.').next().is_some_and(|b| b.len() == 3)
    })
}

/// `comma`: the same as for `eval`, so that a result can be typed or pasted again.
pub fn show(v: f64, comma: bool) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = if v.abs() < 1e-6 {
        // Too many zeros to count, or nothing at all with ten decimals.
        let s = format!("{v:.6e}");
        let (n, power) = s.split_once('e').unwrap_or((&s, "0"));
        format!("{}e{power}", n.trim_end_matches('0').trim_end_matches('.'))
    } else {
        // A computer keeps some fifteen digits. What a large number has behind them is noise: `45000.55*12` is `540006.6`.
        let decimals = (14 - v.abs().log10().floor() as i32).clamp(1, 10) as usize;
        format!("{v:.decimals$}").trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if comma {
        s.replace('.', ",")
    } else {
        s
    }
}

struct P {
    c: Vec<char>,
    i: usize,
    depth: u32,
}

impl P {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        let ok = self.peek() == Some(c);
        self.i += ok as usize;
        ok
    }
    fn sum(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let mut from = self.i;
        let mut v = self.product()?;
        // As long as there are only percentages they add up by themselves: `5%+5%` is `10%`.
        let mut of_nothing = self.percentage(from);
        let mut largest = v.abs();
        loop {
            let sign = if self.eat('+') {
                1.0
            } else if self.eat('-') {
                -1.0
            } else {
                self.depth -= 1;
                return v.is_finite().then_some(v);
            };
            from = self.i;
            let mut by = self.product()?;
            // `100+10%` is ten percent more, as on every pocket calculator.
            if !self.percentage(from) {
                of_nothing = false;
            } else if !of_nothing {
                by *= v;
            }
            largest = largest.max(by.abs());
            v += sign * by;
            // `1-0.9-0.1` is a hair below zero, only because computers count in halves.
            if v.abs() < largest * 1e-14 {
                // What comes next is compared with nothing: `5-5+1/10^15`.
                (v, largest) = (0.0, 0.0);
            }
        }
    }
    /// Whether what was read since `from` is only a number with `%`.
    fn percentage(&self, from: usize) -> bool {
        matches!(&self.c[from..self.i], [n @ .., '%'] if n.first().is_some_and(|c| "0123456789.".contains(*c)) && n.iter().all(|c| "0123456789.e+-".contains(*c)))
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        loop {
            if self.eat('*') {
                v *= self.unary()?
            } else if self.eat('/') {
                v /= self.unary()?
            } else if self.peek() == Some('(') {
                v *= self.unary()?
            } else {
                return v.is_finite().then_some(v);
            }
        }
    }
    fn unary(&mut self) -> Option<f64> {
        let mut neg = false;
        while let Some(c @ ('-' | '+')) = self.peek() {
            neg ^= c == '-';
            self.i += 1;
        }
        let v = self.power()?;
        Some(if neg { -v } else { v })
    }
    fn power(&mut self) -> Option<f64> {
        let mut b = self.atom().filter(|v| v.is_finite())?;
        while self.eat('%') {
            b /= 100.0;
        }
        if self.eat('^') {
            self.depth += 1;
            if self.depth > 64 {
                return None;
            }
            b = b.powf(self.unary()?);
            self.depth -= 1;
        }
        b.is_finite().then_some(b)
    }
    fn atom(&mut self) -> Option<f64> {
        if self.eat('(') {
            let v = self.sum()?;
            return self.eat(')').then_some(v);
        }
        let s = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            self.i += 1;
        }
        if self.i > s {
            // `1.25e-7`, as very small results are shown. Without a number behind it the `e` is a mistake, and so is all of it.
            if self.eat('e') {
                self.i += matches!(self.peek(), Some('+' | '-')) as usize;
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.i += 1;
                }
            }
            return self.c[s..self.i].iter().collect::<String>().parse().ok();
        }
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        let name: String = self.c[s..self.i].iter().collect();
        match name.as_str() {
            "pi" => return Some(std::f64::consts::PI),
            "e" => return Some(std::f64::consts::E),
            _ => {}
        }
        if !self.eat('(') {
            return None;
        }
        let v = self.sum()?;
        if !self.eat(')') {
            return None;
        }
        // The sine of pi is nothing, but pi has more digits than fit here.
        let round = |v: f64| if v.abs() < 1e-15 { 0.0 } else { v };
        Some(match name.as_str() {
            "sqrt" => v.sqrt(),
            "sin" => round(v.sin()),
            "cos" => round(v.cos()),
            "tan" => round(v.tan()),
            "ln" => v.ln(),
            "log" => v.log10(),
            "abs" => v.abs(),
            "round" => v.round(),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let ok = |s: &str, v: &str| assert_eq!(eval(s, false, false).map(|v| show(v, false)).as_deref(), Some(v), "{s}");
        ok("2*(3+4)", "14");
        ok("2+3*4-1", "13");
        ok("-2^2", "-4");
        ok("15% of 80", "12");
        ok("۱۲+۳", "15");
        ok("٢٫٥*٢", "5");
        ok("1,5 * 2", "3");
        ok("0.1+0.2", "0.3");
        ok("sqrt(2)*10", "14.1421356237");
        ok("2(3)", "6");
        for (s, v) in [("100+10%", "110"), ("80-25%", "60"), ("100+10%+10%", "121"), ("5%+5%", "0.1"), ("100+10%*2", "100.2"), ("100+(10%)", "100.1"), ("2*(50+10%)", "110")] {
            ok(s, v);
        }
        for (s, v) in [
            ("1/10^12", "1e-12"),
            ("-1/8000000", "-1.25e-7"),
            ("1/1000000", "0.000001"),
            ("100.1-100-0.1", "0"),
            ("(0.1+0.2-0.3)*10", "0"),
            ("cos(pi/2)", "0"),
            ("5-5+1/10^15", "1e-15"),
            ("0*5", "0"),
            ("0*-5", "0"),
        ] {
            ok(s, v);
        }
        for bad in ["42", "disc", "3+", "1/0", "c++", "2026-", "x64", "2027-02-01"] {
            assert_eq!(eval(bad, false, false), None, "{bad}");
        }
        assert_eq!(eval(&"(".repeat(100_000), false, false), None);
        assert_eq!(eval(&"2^".repeat(100_000), false, false), None);
        ok("2^3^2", "512");
        ok("1-0.9-0.1", "0");
        ok("-sin(pi)", "0");
        ok("ln(e)", "1");
        ok("e*e", "7.3890560989");
        assert_eq!(eval("e", false, false), None);
        ok("10 000 * 2", "20000");
        ok("1 000 000.5+1", "1000001.5");
        ok(" 2 * ( 3 + 4 ) ", "14");
        ok("Sqrt(16)", "4");
        ok("PI-pi", "0");
        ok("15% OF 80", "12");
        for bad in ["7 11", "2026 12", "10 000", "2 3*4", "4*2 3", "1.5 000+1", "1000 000+1"] {
            assert_eq!(eval(bad, false, false), None, "{bad}");
        }
    }
    #[test]
    fn invalid_intermediate_results_cannot_become_answers() {
        for bad in ["1/(1/0)", "sqrt(-1)^0", "1/ln(0)", "1/(10^400)", "1/(10^200*10^200)"] {
            assert_eq!(eval(bad, false, false), None, "{bad}");
        }
        assert_eq!(eval("1/(1/2)", false, false), Some(2.0));
        assert_eq!(eval("(-1)^0", false, false), Some(1.0));
    }
    #[test]
    fn scientific_results_can_be_reused() {
        for comma in [false, true] {
            let v = eval("1/8000000", comma, comma).unwrap();
            let shown = show(v, comma);
            assert_eq!(eval(&format!("{shown}*1"), comma, comma), Some(v), "{shown}");
            assert_eq!(eval("1E-7*1e7", comma, comma), Some(1.0));
            assert_eq!(eval("2e+3+1", comma, comma), Some(2001.0));
            assert_eq!(eval("100+1e1%", comma, comma), Some(110.0));
            assert_eq!(eval("100-2.5e1%", comma, comma), Some(75.0));
            assert_eq!(eval("1e1%+1e1%", comma, comma), Some(0.2));
            assert_eq!(eval("100+-5%", comma, comma), Some(99.95));
            assert_eq!(eval("e*e", comma, comma), Some(std::f64::consts::E.powi(2)));
            for bad in ["1e", "1e+", "1e2", "1e309*0", "1e+*2"] {
                assert_eq!(eval(bad, comma, comma), None, "{bad}");
            }
        }
    }
    #[test]
    fn as_people_write_it() {
        for (s, v) in [
            ("80+20%", "96"),
            ("80 - 25 %", "60"),
            ("(100+50)-10%", "135"),
            ("100+20%*2", "100.4"),
            ("20%+5", "5.2"),
            ("3 x 4", "12"),
            ("3x4+1", "13"),
            ("(1+2)x(3+4)", "21"),
            ("50% x 80", "40"),
            ("10x10", "100"),
            ("5²+1", "26"),
            ("2³", "8"),
            ("15% de 80", "12"),
        ] {
            assert_eq!(eval(s, false, false).map(|v| show(v, false)).as_deref(), Some(v), "{s}");
        }
        for bad in ["x64", "4x", "0x1f", "0x10", "5x5 speakers", "max", "²"] {
            assert_eq!(eval(bad, false, false), None, "{bad}");
        }
        assert_eq!((show(0.5, true), show(0.5, false), show(12.0, true)), ("0,5".into(), "0.5".into(), "12".into()));
    }
    #[test]
    fn parts_of_a_whole() {
        for (s, v) in [
            ("15% von 80", "12"),
            ("1/2 of 80", "40"),
            ("15% of sqrt(16)", "0.6"),
            ("(10+5)% of 80", "12"),
            ("80の15%", "12"),
            ("80의 15%", "12"),
            ("80 का 15%", "12"),
            ("۱۵٪ از ۸۰", "12"),
            ("%15 × 80", "12"),
            ("80+%20", "96"),
            ("%5+%5", "0.1"),
            ("15% of 80 of 2", "24"),
        ] {
            assert_eq!(eval(s, false, false).map(|v| show(v, false)).as_deref(), Some(v), "{s}");
        }
        for bad in ["of 80", "15% of", "80 %20", "8 do 10", "de", "%", "15% on 80", "%a", "15%of%80of"] {
            assert_eq!(eval(bad, false, false), None, "{bad}");
        }
    }
    /// What the search shows as an example can be typed like that.
    #[test]
    fn the_examples_of_every_language_are_right() {
        for l in crate::i18n::locales() {
            let text = l.text("15% of 80, 80+20%, 2*(3+4)");
            for comma in [false, true] {
                let all: Vec<_> = text.split([',', '،', '、']).map(|s| eval(s, comma, comma)).collect();
                assert_eq!(all, [Some(12.0), Some(96.0), Some(14.0)], "{}: {text}", l.code);
            }
        }
    }
    #[test]
    fn it_remembers() {
        let mut all = Sums::default();
        assert_eq!(all.read("*2", false, false), None, "there is nothing to go on with");
        for t in ["=1/3", "2*(3+4)", "80+20%", "2*(3+4)"] {
            let sum = all.read(t, false, false).unwrap();
            all.keep(sum);
        }
        assert_eq!(all.0.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["2*(3+4)", "80+20%", "1/3"]);
        let go = |all: &Sums, t: &str, comma| all.read(t, comma, comma).map(|s| (s.text, show(s.is, false)));
        assert_eq!(go(&all, "*2", false), Some(("14*2".into(), "28".into())));
        assert_eq!(go(&all, "= -4", false), Some(("14-4".into(), "10".into())));
        assert_eq!(go(&all, "²", false), Some(("14²".into(), "196".into())));
        for none in ["*", "+ chat", "", "=", "/home", "*.txt", "+33 612 345 678"] {
            assert_eq!(go(&all, none, false), None, "{none}");
        }
        // The whole answer goes on, not what is shown of it.
        all.0.retain(|s| s.text == "1/3");
        assert_eq!(go(&all, "*3", true), Some(("0,3333333333*3".into(), "1".into())));
        assert_eq!((all.find("1 /").count(), all.find("0,33").count(), all.find("7").count(), all.find("").count()), (1, 1, 0, 1));
        // A file of its own, and nothing but a list.
        let text = serde_json::to_string(&all).unwrap();
        assert_eq!((&text[..2], serde_json::from_str::<Sums>(&text).unwrap()), ("[{", all.clone()));
        for i in 0..300 {
            all.keep(Sum { text: format!("{i}+1"), is: 0.0 });
        }
        assert_eq!((all.0.len(), all.0[0].text.as_str()), (100, "299+1"));
    }
    #[test]
    fn commas() {
        for (s, point, comma) in [
            ("5,000+500", "5500", "505"),
            ("1,234.56*2", "2469.12", ""),
            ("1,000,000+1", "1000001", ""),
            ("1,00,000+1", "", ""),
            ("(2,000+1)*1,000", "2001000", "3"),
            ("1,5 * 2", "3", "3"),
            ("0,500*2", "1", "1"),
            ("1,5000*2", "3", "3"),
            ("1.234,500*2", "", "2469"),
            ("1.000*3", "3", "3000"),
            ("1.234.567+1", "", "1234568"),
            ("0.500*2", "1", "1"),
            ("1.5*2", "3", "3"),
            ("1.00.000+1", "", ""),
            (",500*2", "1", "1"),
        ] {
            assert_eq!(eval(s, false, false).map(|v| show(v, false)).unwrap_or_default(), point, "{s}");
            assert_eq!(eval(s, true, true).map(|v| show(v, false)).unwrap_or_default(), comma, "{s} where decimals have a comma");
        }
        for (s, v) in [("3.141*2", 6.282), ("1.500*2", 3.0), ("1,5*2", 3.0)] {
            assert_eq!(eval(s, true, false), Some(v), "{s} where spaces part thousands");
        }
    }
    #[test]
    fn large_results_have_no_digits_that_nobody_calculated() {
        for (s, v) in [
            ("45000.55*12", "540006.6"),
            ("1234567.89*2", "2469135.78"),
            ("999999.99*1.2", "1199999.988"),
            ("-650000.1*3", "-1950000.3"),
            ("12345678.25+1", "12345679.25"),
            ("1000000/3", "333333.333333333"),
            ("10/3", "3.3333333333"),
            ("10^15+0.5", "1000000000000000.5"),
        ] {
            assert_eq!(eval(s, false, false).map(|v| show(v, false)).as_deref(), Some(v), "{s}");
        }
    }
    #[test]
    fn a_result_is_written_like_what_was_typed() {
        for (s, point, comma) in [("3/2", "1.5", "1,5"), ("-1/4", "-0.25", "-0,25"), ("1/8+1000", "1000.125", "1000,125"), ("2*3", "6", "6"), ("1/8000000", "1.25e-7", "1,25e-7")] {
            assert_eq!(eval(s, false, false).map(|v| show(v, false)).as_deref(), Some(point), "{s}");
            let shown = eval(s, true, true).map(|v| show(v, true)).unwrap();
            assert_eq!(shown, comma, "{s} where decimals have a comma");
            assert!(eval(&format!("{shown}*1"), true, true) == eval(s, true, true), "{shown} can be used again");
        }
    }
}
