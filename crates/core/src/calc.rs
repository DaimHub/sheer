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
        self.0.iter().filter(move |s| plain(&s.text).contains(&signs) || show(s.is).contains(&signs))
    }
    /// What was typed as a calculation. One that begins with a sign, like `*2`, goes on with the last answer.
    pub fn read(&self, text: &str, comma: bool) -> Option<Sum> {
        let text = text.trim().trim_start_matches('=').trim();
        if let Some(is) = eval(text, comma) {
            return Some(Sum { text: text.into(), is });
        }
        // A plus and many digits is a telephone number.
        let more = text.starts_with(['-', '*', '/', '^', '×', '÷', '²', '³']) || text.starts_with('+') && text.chars().filter(char::is_ascii_digit).count() < 8;
        let last = self.0.first().filter(|_| more)?;
        let is = eval(&format!("({:?}){text}", last.is), comma)?;
        Some(Sum { text: format!("{}{text}", show_in(last.is, comma)), is })
    }
}

/// `comma`: the user writes decimals with one, so `1,500` is one and a half. Everybody else means fifteen hundred.
pub fn eval(src: &str, comma: bool) -> Option<f64> {
    work_out(src, comma, false)
}
/// The same where a bare number is one too, such as in front of a unit.
pub fn value(src: &str, comma: bool) -> Option<f64> {
    work_out(src, comma, true)
}
fn work_out(src: &str, comma: bool, bare: bool) -> Option<f64> {
    let s = src.trim().trim_end_matches('=');
    let s = if comma { s.to_string() } else { ungroup(s) };
    let s = s.replace(',', ".").replace('×', "*").replace('÷', "/").replace(" of ", "*").replace(" z ", "*").replace(" de ", "*").replace('²', "^2").replace('³', "^3");
    let s = times(&s);
    if !s.chars().any(|c| c.is_ascii_digit()) && !s.contains("pi") {
        return None;
    }
    let whole: String = s.split_whitespace().collect();
    // A bare number is not a calculation.
    if !bare && whole.parse::<f64>().is_ok() || !spaced(&s) {
        return None;
    }
    let mut p = P { c: whole.chars().collect(), i: 0, depth: 0 };
    let v = p.sum()?;
    (p.i == p.c.len() && v.is_finite()).then_some(v)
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

/// `5,000` → `5000`. What is not grouped in thousands stays as it is: `1,5`, `0,500`.
fn ungroup(s: &str) -> String {
    let number = |c: char| c.is_ascii_digit() || matches!(c, ',' | '.');
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(number) {
        let (before, from) = rest.split_at(at);
        let (n, after) = from.split_at(from.find(|c| !number(c)).unwrap_or(from.len()));
        let whole = n.split('.').next().unwrap_or("");
        let groups: Vec<&str> = whole.split(',').collect();
        let grouped = match groups[..] {
            [first, ref more @ ..] => !more.is_empty() && (1..=3).contains(&first.len()) && !first.starts_with('0') && more.iter().all(|g| g.len() == 3),
            _ => false,
        };
        out += before;
        out += &if grouped { whole.replace(',', "") + &n[whole.len()..] } else { n.to_string() };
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

pub fn show(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{v:.10}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    // What rounds away to nothing has no sign either: `1-0.9-0.1` is a hair below zero.
    if s == "-0" { "0" } else { s }.to_string()
}

/// The same with the decimal sign of the user.
pub fn show_in(v: f64, comma: bool) -> String {
    let s = show(v);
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
        let mut v = self.product()?;
        loop {
            if self.eat('+') {
                v += self.share(v)?
            } else if self.eat('-') {
                v -= self.share(v)?
            } else {
                self.depth -= 1;
                return Some(v);
            }
        }
    }
    /// What is added to `whole`, or taken away. `80+20%` means a fifth of the eighty.
    fn share(&mut self, whole: f64) -> Option<f64> {
        let from = self.i;
        let v = self.product()?;
        let part = self.c[from..self.i].split_last().is_some_and(|(last, n)| *last == '%' && n.iter().all(|c| c.is_ascii_digit() || *c == '.'));
        Some(if part { whole * v } else { v })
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
                return Some(v);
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
        let mut b = self.atom()?;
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
        Some(b)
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
        Some(match name.as_str() {
            "sqrt" => v.sqrt(),
            "sin" => v.sin(),
            "cos" => v.cos(),
            "tan" => v.tan(),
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
        let ok = |s: &str, v: &str| assert_eq!(eval(s, false).map(show).as_deref(), Some(v), "{s}");
        ok("2*(3+4)", "14");
        ok("2+3*4-1", "13");
        ok("-2^2", "-4");
        ok("15% of 80", "12");
        ok("1,5 * 2", "3");
        ok("0.1+0.2", "0.3");
        ok("sqrt(2)*10", "14.1421356237");
        ok("2(3)", "6");
        for bad in ["42", "disc", "3+", "1/0", "c++", "2026-", "x64"] {
            assert_eq!(eval(bad, false), None, "{bad}");
        }
        assert_eq!(eval(&"(".repeat(100_000), false), None);
        assert_eq!(eval(&"2^".repeat(100_000), false), None);
        ok("2^3^2", "512");
        ok("1-0.9-0.1", "0");
        ok("-sin(pi)", "0");
        ok("10 000 * 2", "20000");
        ok("1 000 000.5+1", "1000001.5");
        ok(" 2 * ( 3 + 4 ) ", "14");
        for bad in ["7 11", "2026 12", "10 000", "2 3*4", "4*2 3", "1.5 000+1", "1000 000+1"] {
            assert_eq!(eval(bad, false), None, "{bad}");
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
            assert_eq!(eval(s, false).map(show).as_deref(), Some(v), "{s}");
        }
        for bad in ["x64", "4x", "0x1f", "0x10", "5x5 speakers", "max", "²"] {
            assert_eq!(eval(bad, false), None, "{bad}");
        }
        assert_eq!((show_in(0.5, true), show_in(0.5, false), show_in(12.0, true)), ("0,5".into(), "0.5".into(), "12".into()));
    }
    #[test]
    fn it_remembers() {
        let mut all = Sums::default();
        assert_eq!(all.read("*2", false), None, "there is nothing to go on with");
        for t in ["=1/3", "2*(3+4)", "80+20%", "2*(3+4)"] {
            let sum = all.read(t, false).unwrap();
            all.keep(sum);
        }
        assert_eq!(all.0.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["2*(3+4)", "80+20%", "1/3"]);
        let go = |all: &Sums, t: &str, comma| all.read(t, comma).map(|s| (s.text, show(s.is)));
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
            ("1.234,500*2", "", ""),
            (",500*2", "1", "1"),
        ] {
            assert_eq!(eval(s, false).map(show).unwrap_or_default(), point, "{s}");
            assert_eq!(eval(s, true).map(show).unwrap_or_default(), comma, "{s} where decimals have a comma");
        }
    }
}
